mod common;

use common::{User, World};
use game_core::GameError;
use game_core::models::{ConnectionStatus, SessionAction, public_player_id};
use game_core::store::Store;
use serde_json::json;

#[tokio::test]
async fn when_user_disconnects_it_is_removed_without_an_event() {
    let world = World::new();
    let connection_id = world.connect().await;
    world.disconnect(&connection_id).await.unwrap();

    assert!(matches!(
        world.store.get_connection(&connection_id).await,
        Err(GameError::ConnectionNotFound(_))
    ));
    assert!(world.events.events("Websocket").is_empty());
}

#[tokio::test]
async fn when_user_requests_a_session_id() {
    let world = World::new();
    let connection_id = world.connect().await;
    let session_id = world.get_session(&connection_id).await;

    // it creates the session and binds the connection to it
    assert_eq!(
        world.session(&session_id).await.connection_id,
        connection_id
    );
    assert_eq!(
        world
            .store
            .get_connection(&connection_id)
            .await
            .unwrap()
            .session_id,
        Some(session_id.clone())
    );

    // it tells the client its secret and public ids, and nothing else
    let all = world.notifier.messages(&connection_id);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["action"], "getSession");
    assert_eq!(all[0]["data"], json!(session_id));
    assert_eq!(all[0]["playerId"], json!(public_player_id(&session_id)));
}

#[tokio::test]
async fn when_user_asks_for_their_session_again_they_get_the_same_one() {
    let world = World::new();
    let connection_id = world.connect().await;
    let first = world.get_session(&connection_id).await;
    let second = world.get_session(&connection_id).await;
    assert_eq!(first, second);
    assert_eq!(world.messages(&connection_id, "getSession").len(), 2);
}

#[tokio::test]
async fn when_user_sets_an_invalid_session() {
    let world = World::new();
    let connection_id = world.connect().await;
    world.set_session(&connection_id, "badSessionId").await;

    let replies = world.messages(&connection_id, "setSession");
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0]["error"], "Invalid session ID");
    assert_eq!(
        world
            .store
            .get_connection(&connection_id)
            .await
            .unwrap()
            .session_id,
        None
    );
}

#[tokio::test]
async fn when_user_reconnects_with_their_session() {
    let world = World::new();
    let user = User::named(&world, "AVERAGE_JOE").await;
    let game_id = world.create_game(&user.connection_id).await;
    world.disconnect(&user.connection_id).await.unwrap();
    assert_eq!(
        world.game(&game_id).await.players[0].connection_status,
        ConnectionStatus::PendingTimeout
    );

    let new_connection = world.connect().await;
    world.set_session(&new_connection, &user.session_id).await;

    let session = world.session(&user.session_id).await;
    assert_eq!(session.connection_id, new_connection);
    assert_eq!(session.modified_action, SessionAction::Reconnected);
    assert_eq!(
        world
            .store
            .get_connection(&new_connection)
            .await
            .unwrap()
            .session_id,
        Some(user.session_id.clone())
    );
    assert_eq!(
        world.game(&game_id).await.players[0].connection_status,
        ConnectionStatus::Connected
    );

    // getSession first, then the game state
    let actions: Vec<_> = world
        .notifier
        .messages(&new_connection)
        .iter()
        .map(|m| m["action"].clone())
        .collect();
    assert_eq!(actions, vec![json!("getSession"), json!("gameState")]);

    // a timeout that fires afterwards leaves them alone
    world.time_out(&user.session_id).await;
    assert!(world.store.get_session(&user.session_id).await.is_ok());
}
