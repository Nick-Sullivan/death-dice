//! B knows A's session id (the old broadcast leaked it) and sends it in requests from B's connection.
//!
//! The server must act on the session bound to the connection, never the one in the body.
mod common;

use common::{TwoPlayerGame, player};
use game_core::Status;
use game_core::models::public_player_id;
use serde_json::json;

async fn game() -> TwoPlayerGame {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t
}

#[tokio::test]
async fn rolling_as_someone_else_rolls_for_yourself() {
    let t = game().await;
    t.world
        .send(
            &t.b.connection_id,
            "rollDice",
            json!({"sessionId": t.a.session_id}),
        )
        .await
        .unwrap();
    let g = t.game().await;
    assert!(player(&g, &t.a.session_id).rolls.is_empty());
    assert!(!player(&g, &t.b.session_id).rolls.is_empty());
}

#[tokio::test]
async fn cannot_rename_someone_else() {
    let t = game().await;
    t.world
        .send(
            &t.b.connection_id,
            "setNickname",
            json!({"sessionId": t.a.session_id, "nickname": "Hacked"}),
        )
        .await
        .unwrap();
    assert_eq!(
        t.world.session(&t.a.session_id).await.nickname.as_deref(),
        Some("AVERAGE_JOE")
    );
    assert_eq!(
        t.world.session(&t.b.session_id).await.nickname.as_deref(),
        Some("Hacked")
    );
}

#[tokio::test]
async fn cannot_make_someone_else_spectate() {
    let t = game().await;
    t.world
        .send(
            &t.b.connection_id,
            "startSpectating",
            json!({"sessionId": t.a.session_id}),
        )
        .await
        .unwrap();
    let g = t.game().await;
    assert_eq!(
        g.players.iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
        vec![t.a.session_id.clone()]
    );
    assert_eq!(
        g.spectators
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>(),
        vec![t.b.session_id.clone()]
    );
}

#[tokio::test]
async fn cannot_destroy_someone_elses_session() {
    let t = game().await;
    t.world
        .send(
            &t.b.connection_id,
            "destroySession",
            json!({"sessionId": t.a.session_id}),
        )
        .await
        .unwrap();
    assert!(!t.world.store_session_missing(&t.a.session_id).await);
}

#[tokio::test]
async fn a_connection_without_a_session_is_refused() {
    let t = game().await;
    let before = t.game().await.version;
    let status = t
        .world
        .send(
            "unknown-connection",
            "rollDice",
            json!({"sessionId": t.a.session_id}),
        )
        .await
        .unwrap();
    assert_eq!(status, Status::Forbidden);
    assert_eq!(status.code(), 403);
    assert_eq!(t.game().await.version, before);
}

#[tokio::test]
async fn the_game_state_shows_public_ids_only() {
    let t = game().await;
    t.world.clear(&t.a.connection_id);
    t.world.roll(&t.a.connection_id).await;

    let states: Vec<_> = t
        .world
        .messages(&t.a.connection_id, "gameState")
        .into_iter()
        .map(|m| m["data"].clone())
        .collect();
    let mut ids = vec![];
    for s in &states {
        for p in s["players"]
            .as_array()
            .unwrap()
            .iter()
            .chain(s["spectators"].as_array().unwrap())
        {
            ids.push(p["id"].as_str().unwrap().to_string());
        }
    }
    ids.sort();
    ids.dedup();
    let mut expected = vec![
        public_player_id(&t.a.session_id),
        public_player_id(&t.b.session_id),
    ];
    expected.sort();
    assert_eq!(ids, expected);
    let text = serde_json::to_string(&states).unwrap();
    assert!(!text.contains(&t.a.session_id));
    assert!(!text.contains(&t.b.session_id));
}
