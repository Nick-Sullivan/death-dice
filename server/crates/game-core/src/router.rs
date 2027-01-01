//! The one entry point for every request, whatever carried it: an API Gateway websocket event in the
//! Lambda, a frame on a local websocket, or a test. Routes by the same keys API Gateway uses
//! (`$connect`, `$disconnect`, or the body's `action`).

use serde_json::Value;

use crate::error::{GameError, Result};
use crate::models::public_player_id;
use crate::services::{Services, account, bugs, game_state, progress, session, websocket};
use crate::timing::{self, ms};

/// Every websocket route. API Gateway drops an action it has no route for, so each of these must also be in
/// `routes` in `terraform/modules/game_lambdas/main.tf` (`tests/routes.rs` checks).
pub const ROUTES: &[&str] = &[
    "$connect",
    "$disconnect",
    "heartbeat",
    "getSession",
    "setSession",
    "destroySession",
    "setNickname",
    "setLook",
    "createGame",
    "joinGame",
    "newRound",
    "rollDice",
    "startSpectating",
    "stopSpectating",
    "imBack",
    "kick",
    "subOut",
    "drank",
    "getProgress",
    "reportBug",
    "deleteAccount",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// A websocket request. `route` is the API Gateway route key: `$connect`, `$disconnect`, or an action.
    Websocket {
        route: String,
        connection_id: String,
        body: Option<String>,
    },
    /// The disconnect timeout has passed for this session (an SQS message in AWS).
    SessionTimeout { session_id: String },
}

impl Request {
    pub fn connect(connection_id: &str) -> Self {
        Self::Websocket {
            route: "$connect".into(),
            connection_id: connection_id.into(),
            body: None,
        }
    }

    pub fn disconnect(connection_id: &str) -> Self {
        Self::Websocket {
            route: "$disconnect".into(),
            connection_id: connection_id.into(),
            body: None,
        }
    }

    /// A message from a client, routed by its `action` like API Gateway's `$request.body.action`.
    pub fn message(connection_id: &str, body: &str) -> Self {
        let route = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|v| v.get("action").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();
        Self::Websocket {
            route,
            connection_id: connection_id.into(),
            body: Some(body.into()),
        }
    }

    pub fn session_timeout(session_id: &str) -> Self {
        Self::SessionTimeout {
            session_id: session_id.into(),
        }
    }
}

/// The status code a request ends with. API Gateway has no route responses configured, so clients never see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// The connection has no session, so there's nobody to act for.
    Forbidden,
    /// No route matched (only possible locally: API Gateway only invokes known routes).
    NotFound,
}

impl Status {
    pub fn code(self) -> u16 {
        match self {
            Status::Ok => 200,
            Status::Forbidden => 403,
            Status::NotFound => 404,
        }
    }
}

#[derive(Clone)]
pub struct Router {
    pub services: Services,
}

impl Router {
    pub fn new(services: Services) -> Self {
        Self { services }
    }

    /// Handles one request and logs one line saying how it went and where the time went.
    pub async fn handle(&self, request: Request) -> Result<Status> {
        let (route, connection_id) = match &request {
            Request::SessionTimeout { .. } => ("sessionTimeout".to_string(), String::new()),
            Request::Websocket {
                route,
                connection_id,
                ..
            } => (route.clone(), connection_id.clone()),
        };
        let start = std::time::Instant::now();
        let (result, stats, cold) = timing::measure(self.route(request)).await;
        let status = match &result {
            Ok(s) => s.code().to_string(),
            Err(_) => "error".to_string(),
        };
        let error = result.as_ref().err().map(ToString::to_string);
        tracing::info!(
            route = route.as_str(),
            status = status.as_str(),
            error = error.as_deref(),
            cold,
            total_ms = ms(start.elapsed()),
            store_ms = ms(stats.store),
            store_calls = stats.store_calls,
            notify_ms = ms(stats.notify),
            sim_ms = ms(stats.sim),
            recipients = stats.recipients,
            retries = stats.retries,
            connection_id = connection_id.as_str(),
            player = stats.player.as_deref(),
            "request"
        );
        result
    }

    async fn route(&self, request: Request) -> Result<Status> {
        let s = &self.services;
        let (route, connection_id, body) = match request {
            Request::SessionTimeout { session_id } => {
                timing::record(|st| st.player = Some(public_player_id(&session_id)));
                session::check_session_timeout(s, &session_id).await?;
                return Ok(Status::Ok);
            }
            Request::Websocket {
                route,
                connection_id,
                body,
            } => (route, connection_id, body),
        };
        let cid = connection_id.as_str();
        if !ROUTES.contains(&route.as_str()) {
            return Ok(Status::NotFound);
        }

        match route.as_str() {
            "$connect" => {
                websocket::create_connection(s, cid).await?;
            }
            "$disconnect" => websocket::destroy_connection(s, cid).await?,
            "heartbeat" => {}
            "getSession" => {
                if websocket::get_session_id(s, cid).await?.is_none() {
                    websocket::create_session_id(s, cid).await?;
                }
            }
            "setSession" => {
                let data = data(&body)?;
                let session_id = data.get("sessionId").and_then(Value::as_str);
                websocket::set_session_id(s, cid, session_id).await?;
            }
            // Everything else acts on the session bound to this connection, never a sessionId in the body.
            "destroySession" | "setNickname" | "setLook" | "createGame" | "joinGame"
            | "newRound" | "rollDice" | "startSpectating" | "stopSpectating" | "imBack"
            | "kick" | "subOut" | "drank" | "getProgress" | "reportBug" | "deleteAccount" => {
                let data = match route.as_str() {
                    "setNickname" | "setLook" | "joinGame" | "kick" | "reportBug"
                    | "deleteAccount" => Some(data(&body)?),
                    // optional: the website and the app send none
                    "createGame" | "rollDice" | "getProgress" => data(&body).ok(),
                    _ => None,
                };
                let Some(session_id) = websocket::lookup_session_id(s, cid).await else {
                    return Ok(Status::Forbidden);
                };
                let sid = session_id.as_str();
                timing::record(|st| st.player = Some(public_player_id(sid)));
                match route.as_str() {
                    "destroySession" => session::destroy_session(s, sid).await?,
                    "setNickname" => {
                        let data = data.unwrap_or_default();
                        let nickname = required_str(&data, "nickname")?;
                        let account_id = account_in(s, &data);
                        let claimed = data.get("accountId").and_then(Value::as_str);
                        if account_id.is_none() && claimed.is_some_and(|a| !a.is_empty()) {
                            tracing::info!(
                                player = public_player_id(sid).as_str(),
                                "accountId without a valid idToken: playing anonymously"
                            );
                        }
                        session::set_nickname(
                            s,
                            sid,
                            account_id,
                            nickname,
                            session::look_in(&data),
                        )
                        .await?;
                    }
                    "setLook" => match session::look_in(&data.unwrap_or_default()) {
                        Some(look) => session::set_look(s, sid, look).await?,
                        None => tracing::info!("setLook without a usable look: ignored"),
                    },
                    "createGame" => {
                        game_state::create_game(s, sid, is_screen(data.as_ref())).await?;
                    }
                    "joinGame" => {
                        let data = data.unwrap_or_default();
                        let game_id = required_str(&data, "gameId")?.to_uppercase();
                        game_state::join_game(s, sid, &game_id, is_screen(Some(&data))).await?;
                    }
                    "newRound" => game_state::new_round(s, sid).await?,
                    "rollDice" => {
                        let inputs = game_state::throw_inputs(data.as_ref());
                        game_state::roll_dice(s, sid, inputs).await?
                    }
                    "startSpectating" => game_state::start_spectating(s, sid).await?,
                    "stopSpectating" => game_state::stop_spectating(s, sid).await?,
                    "imBack" => game_state::im_back(s, sid).await?,
                    "kick" => {
                        let data = data.unwrap_or_default();
                        game_state::kick(s, sid, required_str(&data, "playerId")?).await?
                    }
                    "subOut" => game_state::sub_out(s, sid).await?,
                    "drank" => game_state::drank(s, sid).await?,
                    "getProgress" => {
                        let account = data.and_then(|d| account_in(s, &d));
                        progress::send_progress(s, sid, cid, account).await?
                    }
                    "reportBug" => {
                        let data = data.unwrap_or_default();
                        let bytes = data.get("bytes").and_then(Value::as_i64).unwrap_or(0);
                        bugs::report_bug(s, sid, cid, bytes).await?
                    }
                    "deleteAccount" => {
                        let account = account_in(s, &data.unwrap_or_default());
                        account::request_deletion(s, cid, account).await?
                    }
                    _ => unreachable!(),
                }
            }
            _ => return Ok(Status::NotFound),
        }
        Ok(Status::Ok)
    }
}

/// The account proved by a request's `idToken`, if it has a good one.
fn account_in(s: &Services, data: &serde_json::Map<String, Value>) -> Option<String> {
    let token = data.get("idToken")?.as_str()?;
    s.accounts.verify(token)
}

/// Whether whoever is creating or joining a game is a big screen (`screen: true`) rather than a player.
fn is_screen(data: Option<&serde_json::Map<String, Value>>) -> bool {
    data.and_then(|d| d.get("screen")) == Some(&Value::Bool(true))
}

/// The request body's `data` object.
fn data(body: &Option<String>) -> Result<serde_json::Map<String, Value>> {
    let body = body
        .as_deref()
        .ok_or_else(|| GameError::BadRequest("missing body".into()))?;
    let v: Value = serde_json::from_str(body)
        .map_err(|e| GameError::BadRequest(format!("invalid JSON: {e}")))?;
    match v.get("data") {
        Some(Value::Object(m)) => Ok(m.clone()),
        _ => Err(GameError::BadRequest("missing 'data'".into())),
    }
}

fn required_str<'a>(data: &'a serde_json::Map<String, Value>, key: &str) -> Result<&'a str> {
    data.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| GameError::BadRequest(format!("missing '{key}'")))
}
