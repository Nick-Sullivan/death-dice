//! What the game does in response to each request: one function per action, grouped by what it
//! changes (`websocket`, `session`, `game_state`), `progress` for an account's stats, `unlocks` for achievements, and `bugs` for bug reports. The rules live in `crate::rules`.

pub mod account;
pub mod bugs;
pub mod game_state;
pub mod progress;
pub mod session;
pub mod unlocks;
pub mod websocket;

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use bugs::{BugReports, NoBugReports};
use rand::Rng;
use serde_json::{Map, Value, json};

use crate::account::{AccountVerifier, NoAccounts};
use crate::error::{GameError, Result};
use crate::models::{GameState, public_player_id};
use crate::store::{AfterCommit, ClientNotifier, EventPublisher, Store, Transaction, WriteOp};
use crate::timing::{self, TimedNotifier, TimedStore};

/// Settings read once at startup (environment variables in the Lambda).
#[derive(Debug, Clone)]
pub struct Config {
    /// Nicknames in `rules::SPECIAL_NAMES` get fixed dice. Stage and tests only.
    pub rigged_dice_enabled: bool,
    /// How long a disconnected player keeps their seat before their session is destroyed.
    pub disconnect_timeout_secs: i64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rigged_dice_enabled: false,
            disconnect_timeout_secs: 60,
        }
    }
}

/// Picks a random index below `n`.
pub type Picker = Arc<dyn Fn(usize) -> usize + Send + Sync>;

pub fn random_picker() -> Picker {
    Arc::new(|n| rand::rng().random_range(0..n))
}

/// Everything the services need. Built once per process and shared by every request.
#[derive(Clone)]
pub struct Services {
    pub store: Arc<dyn Store>,
    pub notifier: Arc<dyn ClientNotifier>,
    pub events: Arc<dyn EventPublisher>,
    pub config: Config,
    /// Chooses dice faces; tests replace it to force values.
    pub pick: Picker,
    /// Checks the ID token sent with `setNickname`. Nobody is verified unless this is replaced.
    pub accounts: Arc<dyn AccountVerifier>,
    /// Keeps bug reports. None are kept unless this is replaced.
    pub bugs: Arc<dyn BugReports>,
}

impl Services {
    pub fn new(
        store: Arc<dyn Store>,
        notifier: Arc<dyn ClientNotifier>,
        events: Arc<dyn EventPublisher>,
        config: Config,
    ) -> Self {
        Self {
            store: Arc::new(TimedStore(store)),
            notifier: Arc::new(TimedNotifier(notifier)),
            events,
            config,
            pick: random_picker(),
            accounts: Arc::new(NoAccounts),
            bugs: Arc::new(NoBugReports),
        }
    }

    /// Writes the transaction, then runs its after-commit work. If it finished a round, players then hear
    /// what they unlocked. An empty transaction writes nothing and runs nothing.
    pub async fn commit(&self, tx: Transaction) -> Result<()> {
        if tx.ops.is_empty() {
            return Ok(());
        }
        let mut rounds = vec![];
        let mut finished = None;
        if tx.ops.iter().any(|op| matches!(op, WriteOp::PutRound(_))) {
            for op in &tx.ops {
                match op {
                    WriteOp::PutRound(fact) => rounds.push(fact.clone()),
                    WriteOp::PutGame { item, .. } => finished = Some(item.clone()),
                    _ => {}
                }
            }
        }
        self.store.commit(tx.ops).await?;
        for after in tx.after {
            match after {
                AfterCommit::NotifyGameState(game) => notify_game_state(self, &game).await?,
                AfterCommit::NotifyThrow(game, throw) => {
                    notify_game_state_with(self, &game, Some(throw)).await?
                }
                AfterCommit::Notify {
                    connection_ids,
                    message,
                } => self.notifier.send(&connection_ids, &message).await,
            }
        }
        if let Some(game) = finished {
            unlocks::tell(self, &game, &rounds).await;
        }
        Ok(())
    }
}

/// Retries a read-modify-write when a conditional write loses a race:
/// up to 30 attempts, with a short jittered pause so competing writers don't collide again.
pub async fn with_retry<T, F, Fut>(mut attempt: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T>>,
{
    const MAX_ATTEMPTS: u32 = 30;
    let mut attempts = 0;
    loop {
        attempts += 1;
        match attempt().await {
            Err(GameError::TransactionCanceled) if attempts < MAX_ATTEMPTS => {
                timing::record(|s| s.retries += 1);
                // Capped at 50ms per wait (at most ~1.5s total) to stay well inside the Lambda timeout.
                let cap = (0.01 * attempts as f64).min(0.05);
                let wait = rand::rng().random_range(0.0..=cap);
                tokio::time::sleep(Duration::from_secs_f64(wait)).await;
            }
            other => return other,
        }
    }
}

/// Whether a message field is worth sending: not null, false, 0, or an empty string, list or object.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// A message to clients: `{action, data?, error?, playerId?}`, leaving out empty fields.
pub fn message(
    action: &str,
    data: Option<Value>,
    error: Option<&str>,
    player_id: Option<String>,
) -> Value {
    let mut m = Map::new();
    if !action.is_empty() {
        m.insert("action".into(), json!(action));
    }
    if let Some(d) = data.filter(truthy) {
        m.insert("data".into(), d);
    }
    if let Some(e) = error.filter(|e| !e.is_empty()) {
        m.insert("error".into(), json!(e));
    }
    if let Some(p) = player_id.filter(|p| !p.is_empty()) {
        m.insert("playerId".into(), json!(p));
    }
    Value::Object(m)
}

pub async fn notify_connections(
    services: &Services,
    connection_ids: &[String],
    action: &str,
    data: Option<Value>,
    error: Option<&str>,
    player_id: Option<String>,
) {
    let msg = message(action, data, error, player_id);
    services.notifier.send(connection_ids, &msg).await;
}

/// Sends a message to the current connection of each session.
/// The `gameState` message everyone in a game receives. Only public player ids are ever included:
/// session ids are secrets that would let others act as that player.
pub fn game_state_message(game: &GameState) -> Value {
    let mask = |id: &str, nickname: &Option<String>| -> Value {
        if id == game.mr_eleven {
            json!("Mr Eleven")
        } else {
            json!(nickname)
        }
    };

    let mut players: Vec<Value> = game
        .players
        .iter()
        .map(|p| {
            let mut entry = Map::new();
            entry.insert("id".into(), json!(public_player_id(&p.id)));
            entry.insert("nickname".into(), mask(&p.id, &p.nickname));
            entry.insert("turnFinished".into(), json!(p.finished));
            entry.insert("winCount".into(), json!(p.win_counter));
            entry.insert("rollResult".into(), json!(p.outcome.as_str()));
            entry.insert(
                "connectionStatus".into(),
                json!(p.connection_status.as_str()),
            );
            if !p.rolls.is_empty() {
                // All of a player's rolls combined into one list, as a JSON string (what clients expect).
                let dice: Vec<Value> = p
                    .rolls
                    .iter()
                    .flat_map(|r| &r.dice)
                    .map(|d| json!(d))
                    .collect();
                entry.insert("rollTotal".into(), json!(crate::rules::total(&p.rolls)));
                entry.insert(
                    "diceValue".into(),
                    json!(crate::wire_json::to_string(&Value::Array(dice))),
                );
            }
            // The same dice grouped by throw, as JSON. The angus client needs the grouping
            // (a first throw of a pair, snake eyes); older clients ignore it.
            entry.insert(
                "rolls".into(),
                Value::Array(p.rolls.iter().map(|r| json!(r.dice)).collect()),
            );
            // Where those dice rest (game_physics::codec), so a phone that arrives late puts them there too
            if let Some(rest) = &p.rest {
                entry.insert("rest".into(), json!(rest));
            }
            if let Some(look) = &p.look {
                entry.insert("skins".into(), json!(look.skins));
                entry.insert("mat".into(), json!(look.mat));
            }
            // Only when they apply: older clients ignore both
            if let Some(drink) = p.drink {
                entry.insert("drink".into(), json!(drink.as_str()));
            }
            if p.subbing_out {
                entry.insert("subbingOut".into(), json!(true));
            }
            Value::Object(entry)
        })
        .collect();
    players.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));

    let spectators: Vec<Value> = game
        .spectators
        .iter()
        .map(|s| {
            let mut entry =
                json!({"id": public_player_id(&s.id), "nickname": mask(&s.id, &s.nickname)});
            // Only when they apply: older clients ignore them all
            if let Some(reason) = s.benched {
                entry["benched"] = json!(reason.as_str());
            }
            if s.returning {
                entry["returning"] = json!(true);
            }
            if s.kicked {
                entry["kicked"] = json!(true);
            }
            if s.screen {
                entry["screen"] = json!(true);
            }
            entry
        })
        .collect();

    json!({
        "gameId": game.id,
        "players": players,
        "spectators": spectators,
        // `id` tells a new round from a resent state of the same one.
        "round": {"id": game.round_id, "complete": game.round_finished},
        // The version this state was saved as. Messages can arrive out of order (two rolls at
        // once), so clients ignore any with a lower version than one they've already shown.
        "version": game.version,
    })
}

/// Everyone in the game (players, then spectators) receives the new state.
pub fn game_state_recipients(game: &GameState) -> Vec<String> {
    game.players
        .iter()
        .map(|p| p.id.clone())
        .chain(game.spectators.iter().map(|s| s.id.clone()))
        .collect()
}

/// Sends the game state to everyone in the game. Connection ids come from the game item itself;
/// only people saved before it stored them need a session read.
pub async fn notify_game_state(services: &Services, game: &GameState) -> Result<()> {
    notify_game_state_with(services, game, None).await
}

/// The game's state to everyone in it, with the throw that just happened (if any) for them to play.
pub async fn notify_game_state_with(
    services: &Services,
    game: &GameState,
    throw: Option<Value>,
) -> Result<()> {
    let people = game
        .players
        .iter()
        .map(|p| (&p.id, &p.connection_id))
        .chain(game.spectators.iter().map(|s| (&s.id, &s.connection_id)));
    let mut connection_ids = vec![];
    for (session_id, connection_id) in people {
        match connection_id {
            Some(id) => connection_ids.push(id.clone()),
            None => match services.store.get_session(session_id).await {
                Ok(session) => connection_ids.push(session.connection_id),
                // Their session has gone, so there's nobody to tell
                Err(GameError::SessionNotFound(_)) => {}
                Err(e) => return Err(e),
            },
        }
    }
    let mut message = game_state_message(game);
    if let (Some(throw), Value::Object(m)) = (throw, &mut message) {
        m.insert("throw".into(), throw);
    }
    notify_connections(
        services,
        &connection_ids,
        "gameState",
        Some(message),
        None,
        None,
    )
    .await;
    Ok(())
}
