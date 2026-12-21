//! DynamoDB's TTL deletes items a day after their last write (`expires_at`). Every write pushes it
//! out, and a player coming back to a game that has gone is sent home instead of hitting an error.

mod common;

use chrono::Utc;
use common::{TwoPlayerGame, User, World};
use game_core::GameError;
use game_core::models::{GameState, SessionItem, WebsocketConnectionItem};
use game_core::store::{ITEM_LIFETIME_SECS, Store, WriteOp};
use serde_json::json;

fn assert_expires_in_a_day(expires_at: Option<i64>, what: &str) {
    let expected = Utc::now().timestamp() + ITEM_LIFETIME_SECS;
    let at = expires_at.unwrap_or_else(|| panic!("{what} has no expires_at"));
    assert!(
        (expected - 5..=expected).contains(&at),
        "{what}: {at} vs {expected}"
    );
}

#[tokio::test]
async fn when_items_are_written_they_expire_a_day_later() {
    let t = TwoPlayerGame::new().await;
    t.world.roll(&t.a.connection_id).await;

    assert_expires_in_a_day(t.game().await.expires_at, "game");
    assert_expires_in_a_day(t.world.session(&t.a.session_id).await.expires_at, "session");
    let connection = t
        .world
        .store
        .get_connection(&t.a.connection_id)
        .await
        .unwrap();
    assert_expires_in_a_day(connection.expires_at, "connection");
}

#[tokio::test]
async fn when_an_item_is_rewritten_its_expiry_moves_out() {
    let t = TwoPlayerGame::new().await;
    let mut game = t.game().await;
    game.expires_at = Some(1); // as if written long ago
    let version = game.version;
    game.version += 1;
    t.world
        .store
        .commit(vec![WriteOp::PutGame {
            item: game,
            expected_version: version,
        }])
        .await
        .unwrap();

    t.world.roll(&t.a.connection_id).await;
    assert_expires_in_a_day(t.game().await.expires_at, "game");
}

#[test]
fn expires_at_is_a_number_attribute_and_old_items_have_none() {
    let mut session = SessionItem::new("session-1", "conn-1");
    let old = session.to_item();
    assert!(!old.contains_key("expires_at"), "not written when unset");
    assert_eq!(SessionItem::from_item(&old).unwrap().expires_at, None);

    session.expires_at = Some(1_766_300_000);
    let item = session.to_item();
    assert_eq!(item["expires_at"], game_core::attr::Attr::n(1_766_300_000));
    let read = SessionItem::from_item(&item).unwrap();
    assert_eq!(read.expires_at, Some(1_766_300_000));

    let mut connection = WebsocketConnectionItem::new("conn-1");
    connection.expires_at = Some(7);
    let read = WebsocketConnectionItem::from_item(&connection.to_item()).unwrap();
    assert_eq!(read.expires_at, Some(7));
}

#[test]
fn expires_at_round_trips_on_a_game() {
    let json = include_str!("fixtures/items.json");
    let fixtures: serde_json::Value = serde_json::from_str(json).unwrap();
    let mut game: GameState =
        serde_json::from_value(fixtures["games"][0]["domain"].clone()).unwrap();
    assert_eq!(game.expires_at, None);
    game.expires_at = Some(42);
    assert_eq!(GameState::from_item(&game.to_item()).unwrap(), game);
}

/// `a` drops out of a game, which then expires before they come back.
async fn reconnect_after_expiry(
    expire: impl AsyncFnOnce(&TwoPlayerGame),
) -> (TwoPlayerGame, String) {
    let t = TwoPlayerGame::new().await;
    t.world.disconnect(&t.a.connection_id).await.unwrap();
    expire(&t).await;

    let connection = t.world.connect().await;
    t.world.set_session(&connection, &t.a.session_id).await;
    (t, connection)
}

#[tokio::test]
async fn when_a_player_reconnects_to_an_expired_game() {
    let (t, connection) =
        reconnect_after_expiry(async |t| t.world.expire_game(&t.game_id).await).await;

    // Reconnected, with no game to go back to
    let session = t.world.session(&t.a.session_id).await;
    assert_eq!(session.game_id, None);
    assert_eq!(session.connection_id, connection);
    let replies = t.world.messages(&connection, "getSession");
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0]["data"], json!(t.a.session_id));
    assert!(t.world.messages(&connection, "gameState").is_empty());
    assert!(
        t.world.messages(&connection, "setSession").is_empty(),
        "no error"
    );

    // And can start again
    let game_id = t.world.create_game(&connection).await;
    assert_eq!(
        t.world.session(&t.a.session_id).await.game_id,
        Some(game_id)
    );
}

#[tokio::test]
async fn when_a_player_reconnects_after_their_game_code_was_reused() {
    let (t, connection) = reconnect_after_expiry(async |t| {
        // A stranger's new game gets the old code
        let stranger = User::named(&t.world, "Stranger").await;
        let theirs = t.world.create_game(&stranger.connection_id).await;
        let mut reused = t.world.game(&theirs).await;
        t.world.expire_game(&t.game_id).await;
        reused.id = t.game_id.clone();
        t.world
            .store
            .commit(vec![WriteOp::CreateGame(reused)])
            .await
            .unwrap();
    })
    .await;

    assert_eq!(t.world.session(&t.a.session_id).await.game_id, None);
    let game = t.game().await;
    assert_eq!(game.version, 0, "the stranger's game is untouched");
    assert!(t.world.messages(&connection, "gameState").is_empty());
}

#[tokio::test]
async fn when_a_session_times_out_after_its_game_expired() {
    let t = TwoPlayerGame::new().await;
    t.world.disconnect(&t.a.connection_id).await.unwrap();
    t.world.expire_game(&t.game_id).await;

    t.world.time_out(&t.a.session_id).await;
    assert!(t.world.store_session_missing(&t.a.session_id).await);
}

#[tokio::test]
async fn when_a_player_disconnects_after_their_game_expired() {
    let t = TwoPlayerGame::new().await;
    t.world.expire_game(&t.game_id).await;

    t.world.disconnect(&t.a.connection_id).await.unwrap();
    assert!(matches!(
        t.world.store.get_connection(&t.a.connection_id).await,
        Err(GameError::ConnectionNotFound(_))
    ));
}

#[tokio::test]
async fn when_a_player_leaves_a_reused_game_code_they_are_not_in() {
    let world = World::new();
    let a = User::named(&world, "AVERAGE_JOE").await;
    let old = world.create_game(&a.connection_id).await;
    world.expire_game(&old).await;
    // A stranger alone in a new game with the old code
    let stranger = User::named(&world, "Stranger").await;
    let theirs = world.create_game(&stranger.connection_id).await;
    let mut reused = world.game(&theirs).await;
    reused.id = old.clone();
    world
        .store
        .commit(vec![WriteOp::CreateGame(reused)])
        .await
        .unwrap();

    // a still thinks they're in `old`; leaving it must not delete the stranger's game
    world
        .send(&a.connection_id, "destroySession", json!({}))
        .await
        .unwrap();
    assert!(!world.store_game_missing(&old).await);
    assert_eq!(world.game(&old).await.players.len(), 1);
}
