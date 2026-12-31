//! Sessions: a player's identity across reconnects (nickname, account, which game they're in).

use chrono::Utc;
use serde_json::{Map, Value, json};

use super::{Services, game_state, notify_connections, unlocks, with_retry};
use crate::error::{GameError, Result};
use crate::models::{Look, SessionAction, SessionItem, public_player_id};
use crate::store::Transaction;

/// Adds a new session to the transaction and returns its id (a random UUID, kept secret by the client).
pub fn create_session(connection_id: &str, tx: &mut Transaction) -> String {
    let session_id = uuid::Uuid::new_v4().to_string();
    let mut session = SessionItem::new(&session_id, connection_id);
    tx.create_session(&mut session);
    session_id
}

pub fn is_valid_nickname(name: &str) -> bool {
    const INVALID_NAMES: [&str; 4] = ["MR ELEVEN", "MRELEVEN", "MR 11", "MR11"];
    let length = name.chars().count();
    (2..=69).contains(&length)
        && !INVALID_NAMES.contains(&name.to_uppercase().trim())
        && !name.contains(['<', '>']) // no HTML tags; clients must still escape
}

/// Their name (and account and look) from now on, in the game they're in too. The reply has the look they
/// got: anything they haven't unlocked becomes the starter.
pub async fn set_nickname(
    services: &Services,
    session_id: &str,
    account_id: Option<String>,
    nickname: &str,
    look: Option<Look>,
) -> Result<()> {
    if !is_valid_nickname(nickname) {
        let session = services.store.get_session(session_id).await?;
        notify_connections(
            services,
            &[session.connection_id],
            "setNickname",
            None,
            Some("Invalid nickname"),
            None,
        )
        .await;
        return Ok(());
    }

    let look = match look {
        Some(look) => Some(unlocks::allowed(services, account_id.as_deref(), look).await),
        None => None,
    };
    let session = with_retry(|| async {
        let mut session = services.store.get_session(session_id).await?;
        // They dropped while this was on its way. Saving it would cancel their disconnect timeout.
        if session.modified_action == SessionAction::PendingTimeout {
            return Ok(None);
        }
        let mut tx = Transaction::new();
        if let Some(game_id) = session.game_id.as_deref().filter(|g| !g.is_empty()) {
            game_state::change_nickname(services, session_id, game_id, nickname, &mut tx).await?;
        }
        session.nickname = Some(nickname.to_string());
        session.account_id = account_id.clone();
        // Clients that can't pick a look send none: keep any there is
        session.look = look.clone().or(session.look);
        session.modified_action = SessionAction::SetNickname;
        tx.put_session(&mut session);
        services.commit(tx).await?;
        Ok(Some(session))
    })
    .await?;
    let Some(session) = session else {
        return Ok(());
    };

    let mut data = json!({
        "nickname": session.nickname,
        "playerId": public_player_id(&session.id),
        "loggedIn": session.account_id.is_some(),
    });
    if let Some(look) = &session.look {
        data["skins"] = json!(look.skins);
        data["mat"] = json!(look.mat);
    }
    let to = [session.connection_id];
    notify_connections(services, &to, "setNickname", Some(data), None, None).await;
    Ok(())
}

/// The look in a request's data (`{skins: [id, id], mat: id}`), or None if there isn't a usable one.
pub fn look_in(data: &Map<String, Value>) -> Option<Look> {
    let skins = data.get("skins")?.as_array()?;
    let [a, b] = skins.as_slice() else {
        return None;
    };
    Look::new([a.as_str()?, b.as_str()?], data.get("mat")?.as_str()?)
}

/// New dice or a new mat: kept for the next game, and shown to everyone in this one. Anything they haven't
/// unlocked becomes the starter.
pub async fn set_look(services: &Services, session_id: &str, look: Look) -> Result<()> {
    with_retry(|| async {
        let mut session = services.store.get_session(session_id).await?;
        // They dropped while this was on its way. Saving it would cancel their disconnect timeout.
        if session.modified_action == SessionAction::PendingTimeout {
            return Ok(());
        }
        let look = unlocks::allowed(services, session.account_id.as_deref(), look.clone()).await;
        let mut tx = Transaction::new();
        if let Some(game_id) = session.game_id.as_deref().filter(|g| !g.is_empty()) {
            game_state::change_look(services, session_id, game_id, &look, &mut tx).await?;
        }
        if session.look.as_ref() != Some(&look) {
            session.look = Some(look);
            session.modified_action = SessionAction::SetLook;
            tx.put_session(&mut session);
        }
        services.commit(tx).await
    })
    .await
}

pub async fn destroy_session(services: &Services, session_id: &str) -> Result<()> {
    let session = with_retry(|| async {
        let mut tx = Transaction::new();
        let session = services.store.get_session(session_id).await?;
        tx.delete_session(&session);
        if let Some(game_id) = session.game_id.as_deref().filter(|g| !g.is_empty()) {
            game_state::leave_game(services, session_id, game_id, &mut tx).await?;
        }
        services.commit(tx).await?;
        Ok(session)
    })
    .await?;

    notify_connections(
        services,
        std::slice::from_ref(&session.connection_id),
        "destroySession",
        Some(json!(session.id)),
        None,
        None,
    )
    .await;
    Ok(())
}

/// The websocket came back: point the session at the new connection.
pub async fn mark_session_as_connected(
    services: &Services,
    connection_id: &str,
    session_id: &str,
    tx: &mut Transaction,
) -> Result<()> {
    let mut session = services.store.get_session(session_id).await?;
    session.modified_action = SessionAction::Reconnected;
    session.connection_id = connection_id.to_string();
    if let Some(game_id) = session.game_id.clone().filter(|g| !g.is_empty()) {
        let in_game =
            game_state::mark_player_as_connected(services, session_id, connection_id, &game_id, tx)
                .await?;
        if !in_game {
            // The game expired (or its code was reused): back to the home screen, not an error
            session.game_id = None;
        }
    }
    tx.put_session(&mut session);
    Ok(())
}

/// The websocket closed: the session waits for a reconnect, then times out.
pub async fn mark_session_as_pending(
    services: &Services,
    session_id: &str,
    tx: &mut Transaction,
) -> Result<()> {
    let mut session = services.store.get_session(session_id).await?;
    session.modified_action = SessionAction::PendingTimeout;
    tx.put_session(&mut session);
    if let Some(game_id) = session.game_id.as_deref().filter(|g| !g.is_empty()) {
        game_state::mark_player_as_pending(services, session_id, game_id, tx).await?;
    }
    Ok(())
}

/// Runs after the disconnect timeout: destroys the session if it never reconnected.
pub async fn check_session_timeout(services: &Services, session_id: &str) -> Result<()> {
    let destroy = with_retry(|| async {
        let session = match services.store.get_session(session_id).await {
            Ok(s) => s,
            Err(GameError::SessionNotFound(_)) => return Ok(false),
            Err(e) => return Err(e),
        };
        if session.modified_action != SessionAction::PendingTimeout {
            return Ok(false);
        }
        let seconds_since_disconnected = (Utc::now() - session.modified_at).as_seconds_f64();
        tracing::info!(
            seconds_since_disconnected,
            seconds_timeout = services.config.disconnect_timeout_secs
        );
        Ok(seconds_since_disconnected >= services.config.disconnect_timeout_secs as f64)
    })
    .await?;

    if destroy {
        match destroy_session(services, session_id).await {
            // Another timeout for the same session got there first (SQS can deliver one per
            // disconnect, and delivers at least once). It's gone, which is what we wanted.
            Err(GameError::SessionNotFound(_)) => {}
            other => other?,
        }
    }
    Ok(())
}
