//! Websocket connections and which session each one belongs to.

use serde_json::json;

use super::{Services, notify_connections, session, with_retry};
use crate::error::{GameError, Result};
use crate::models::{WebsocketConnectionItem, public_player_id};
use crate::store::{AfterCommit, Transaction};

pub async fn create_connection(
    services: &Services,
    connection_id: &str,
) -> Result<WebsocketConnectionItem> {
    let mut connection = WebsocketConnectionItem::new(connection_id);
    let mut tx = Transaction::new();
    tx.create_connection(&mut connection);
    services.commit(tx).await?;
    Ok(connection)
}

/// Gives the connection a brand new session, and tells the client its secret and public ids.
pub async fn create_session_id(services: &Services, connection_id: &str) -> Result<String> {
    let session_id = with_retry(|| async {
        let mut connection = services.store.get_connection(connection_id).await?;
        let mut tx = Transaction::new();
        let session_id = session::create_session(connection_id, &mut tx);
        connection.session_id = Some(session_id.clone());
        tx.put_connection(&mut connection);
        services.commit(tx).await?;
        Ok(session_id)
    })
    .await?;

    send_session(services, connection_id, &session_id).await;
    Ok(session_id)
}

/// The connection's session id, if it has one; the client is reminded of it.
pub async fn get_session_id(services: &Services, connection_id: &str) -> Result<Option<String>> {
    let connection = services.store.get_connection(connection_id).await?;
    let session_id = connection.session_id.filter(|s| !s.is_empty());
    if let Some(id) = &session_id {
        send_session(services, connection_id, id).await;
    }
    Ok(session_id)
}

/// The session bound to a websocket connection, without replying.
///
/// Requests act on this, never on a sessionId sent in the request body: anyone can type someone
/// else's id, but only the client holding the connection can send from it.
pub async fn lookup_session_id(services: &Services, connection_id: &str) -> Option<String> {
    match services.store.get_connection(connection_id).await {
        Ok(c) => c.session_id.filter(|s| !s.is_empty()),
        Err(_) => None,
    }
}

/// Reconnects this connection to an existing session (the one request that trusts a session id from
/// the client: proving you hold it is the whole point).
pub async fn set_session_id(
    services: &Services,
    connection_id: &str,
    session_id: Option<&str>,
) -> Result<()> {
    with_retry(|| async {
        let mut connection = services.store.get_connection(connection_id).await?;
        connection.session_id = session_id.map(str::to_string);

        let mut tx = Transaction::new();
        // Registered first so the client hears getSession before the game state.
        let id = session_id.unwrap_or_default();
        tx.then(AfterCommit::Notify {
            connection_ids: vec![connection_id.to_string()],
            message: super::message(
                "getSession",
                Some(json!(id)),
                None,
                Some(public_player_id(id)),
            ),
        });
        let reconnected = match session_id {
            Some(id) => {
                session::mark_session_as_connected(services, connection_id, id, &mut tx).await
            }
            None => Err(GameError::SessionNotFound(String::new())),
        };
        match reconnected {
            Err(GameError::SessionNotFound(_)) => {
                notify_connections(
                    services,
                    &[connection_id.to_string()],
                    "setSession",
                    None,
                    Some("Invalid session ID"),
                    None,
                )
                .await;
                return Ok(());
            }
            other => other?,
        }
        tx.put_connection(&mut connection);
        services.commit(tx).await
    })
    .await
}

/// The websocket closed: forget the connection, and start the session's countdown to removal.
pub async fn destroy_connection(services: &Services, connection_id: &str) -> Result<()> {
    let session_id = with_retry(|| async {
        let connection = services.store.get_connection(connection_id).await?;
        let mut tx = Transaction::new();
        tx.delete_connection(&connection);
        let mut session_id = connection.session_id.clone().filter(|s| !s.is_empty());
        if let Some(id) = &session_id {
            match session::mark_session_as_pending(services, id, &mut tx).await {
                // destroySession (or the TTL) got there first: only the connection is left
                Err(GameError::SessionNotFound(_)) => session_id = None,
                other => other?,
            }
        }
        services.commit(tx).await?;
        Ok(session_id)
    })
    .await?;

    if let Some(session_id) = session_id {
        services
            .events
            .publish(
                "Websocket",
                "Disconnected",
                json!({"connection_id": connection_id, "session_id": session_id}),
            )
            .await?;
    }
    Ok(())
}

async fn send_session(services: &Services, connection_id: &str, session_id: &str) {
    notify_connections(
        services,
        &[connection_id.to_string()],
        "getSession",
        Some(json!(session_id)),
        None,
        Some(public_player_id(session_id)),
    )
    .await;
}
