mod common;

use std::sync::Arc;

use common::{User, World};
use game_core::account::AccountVerifier;
use game_core::models::{GameAction, SessionAction, public_player_id};
use game_core::services::session::is_valid_nickname;
use serde_json::json;

#[tokio::test]
async fn when_user_creates_game() {
    let world = World::new();
    let user = User::new(&world).await;
    let game_id = world.create_game(&user.connection_id).await;

    let game = world.game(&game_id).await;
    assert_eq!(game.id.len(), 4);
    assert_eq!(game.modified_action, GameAction::CreateGame);
    assert_eq!(
        world.session(&user.session_id).await.modified_action,
        SessionAction::JoinGame
    );

    let events: Vec<_> = world
        .events
        .events("GameCreated")
        .into_iter()
        .filter(|e| e["game_id"] == game_id)
        .collect();
    assert_eq!(events.len(), 1);

    let joined = world.messages(&user.connection_id, "joinGame");
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0]["data"], json!(game_id));
}

#[tokio::test]
async fn when_user_disconnects() {
    let world = World::new();
    let user = User::new(&world).await;
    world.disconnect(&user.connection_id).await.unwrap();

    assert_eq!(
        world.session(&user.session_id).await.modified_action,
        SessionAction::PendingTimeout
    );
    let events: Vec<_> = world
        .events
        .events("Websocket")
        .into_iter()
        .filter(|e| e["connection_id"] == json!(user.connection_id))
        .collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["session_id"], json!(user.session_id));
}

#[tokio::test]
async fn when_user_joins_another_game() {
    let world = World::new();
    let user = User::new(&world).await;
    // Game A: this user plus a second player
    let second = User::new(&world).await;
    let game_a = world.create_game(&second.connection_id).await;
    world.join_game(&user.connection_id, &game_a).await;
    // Game B: hosted by a third player
    let third = User::new(&world).await;
    let game_b = world.create_game(&third.connection_id).await;
    // This user moves to game B
    world.join_game(&user.connection_id, &game_b).await;

    assert!(
        world
            .game(&game_b)
            .await
            .players
            .iter()
            .any(|p| p.id == user.session_id)
    );
    let a = world.game(&game_a).await;
    assert!(!a.players.iter().any(|p| p.id == user.session_id));
    assert_eq!(a.players.len(), 1);
    assert_eq!(world.session(&user.session_id).await.game_id, Some(game_b));
}

#[tokio::test]
async fn when_user_joins_game() {
    let world = World::new();
    let user = User::new(&world).await;
    let other = User::new(&world).await;
    let game_id = world.create_game(&other.connection_id).await;
    world.clear(&user.connection_id);
    world.clear(&other.connection_id);

    world.join_game(&user.connection_id, &game_id).await;

    assert_eq!(
        world.game(&game_id).await.modified_action,
        GameAction::JoinGame
    );
    assert_eq!(
        world.session(&user.session_id).await.modified_action,
        SessionAction::JoinGame
    );

    let actions: Vec<_> = world
        .notifier
        .messages(&user.connection_id)
        .iter()
        .map(|m| m["action"].clone())
        .collect();
    assert_eq!(actions, vec![json!("joinGame"), json!("gameState")]);
    assert_eq!(world.messages(&other.connection_id, "gameState").len(), 1);
}

#[tokio::test]
async fn when_user_joins_game_with_a_lowercase_code() {
    let world = World::new();
    let user = User::new(&world).await;
    let other = User::new(&world).await;
    let game_id = world.create_game(&other.connection_id).await;
    world
        .join_game(&user.connection_id, &game_id.to_lowercase())
        .await;
    assert_eq!(world.game(&game_id).await.players.len(), 2);
}

#[tokio::test]
async fn when_user_joins_game_twice() {
    let world = World::new();
    let user = User::new(&world).await;
    let second = User::new(&world).await;
    let game_id = world.create_game(&second.connection_id).await;
    world.join_game(&user.connection_id, &game_id).await;
    world.join_game(&user.connection_id, &game_id).await;

    let game = world.game(&game_id).await;
    assert_eq!(
        game.players
            .iter()
            .filter(|p| p.id == user.session_id)
            .count(),
        1
    );
    assert_eq!(game.players.len(), 2);
}

#[tokio::test]
async fn when_user_joins_invalid_game() {
    let world = World::new();
    let user = User::new(&world).await;
    world.clear(&user.connection_id);
    world.join_game(&user.connection_id, "badGameId").await;

    let replies = world.messages(&user.connection_id, "joinGame");
    assert_eq!(replies.len(), 1);
    // The code is upper-cased on the way in.
    assert_eq!(replies[0]["error"], "Unable to join game: BADGAMEID");
}

#[tokio::test]
async fn when_user_sets_invalid_nickname() {
    let world = World::new();
    let user = User::new(&world).await;
    world.clear(&user.connection_id);
    world.set_nickname(&user.connection_id, "").await;

    let replies = world.messages(&user.connection_id, "setNickname");
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0]["error"], "Invalid nickname");
    assert_eq!(world.session(&user.session_id).await.nickname, None);
}

#[test]
fn nickname_validation() {
    let cases = [
        ("Roib", true, "normal"),
        ("", false, "too short"),
        (&"1".repeat(70), false, "too long"),
        (&"1".repeat(69), true, "longest allowed"),
        ("Mr Eleven", false, "protected word"),
        ("Mr Eleven ", false, "protected word with space"),
        ("mr11", false, "protected word, lower case"),
        ("<script>alert(1)</script>", false, "html script tag"),
        ("<b>x</b>", false, "html tag"),
        ("Rob > Tom", false, "angle bracket"),
        ("Tom & Jerry", true, "ampersand is fine"),
        ("O'Brien", true, "apostrophe is fine"),
        ("Åå", true, "two characters, four bytes"),
    ];
    for (name, expected, id) in cases {
        assert_eq!(is_valid_nickname(name), expected, "{id}");
    }
}

#[tokio::test]
async fn when_user_sets_nickname() {
    let world = World::new();
    let user = User::new(&world).await;
    world.clear(&user.connection_id);
    world.set_nickname(&user.connection_id, "a nickname").await;

    let session = world.session(&user.session_id).await;
    assert_eq!(session.nickname.as_deref(), Some("a nickname"));
    assert_eq!(session.modified_action, SessionAction::SetNickname);

    let replies = world.messages(&user.connection_id, "setNickname");
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0]["data"]["nickname"], "a nickname");
    // The public id, never the session id (which would let others impersonate us)
    assert_eq!(
        replies[0]["data"]["playerId"],
        json!(public_player_id(&user.session_id))
    );
    assert_ne!(replies[0]["data"]["playerId"], json!(user.session_id));
}

#[tokio::test]
async fn when_user_destroys_their_session() {
    let world = World::new();
    let user = User::new(&world).await;
    let game_id = world.create_game(&user.connection_id).await;
    world
        .send(&user.connection_id, "destroySession", json!({}))
        .await
        .unwrap();

    assert!(world.store_session_missing(&user.session_id).await);
    assert!(world.store_game_missing(&game_id).await);
    let replies = world.messages(&user.connection_id, "destroySession");
    assert_eq!(replies[0]["data"], json!(user.session_id));
}

#[tokio::test]
async fn when_user_disconnects_after_destroying_their_session() {
    let world = World::new();
    let user = User::new(&world).await;
    world
        .send(&user.connection_id, "destroySession", json!({}))
        .await
        .unwrap();
    world.disconnect(&user.connection_id).await.unwrap();

    assert!(world.store_session_missing(&user.session_id).await);
    let disconnected: Vec<_> = world
        .events
        .events("Websocket")
        .into_iter()
        .filter(|e| e["connection_id"] == json!(user.connection_id))
        .collect();
    assert!(
        disconnected.is_empty(),
        "no timeout for a session that's gone"
    );
}

/// Knows one good token, for the account `real-account`.
struct OneToken;

impl AccountVerifier for OneToken {
    fn verify(&self, id_token: &str) -> Option<String> {
        (id_token == "good-token").then(|| "real-account".to_string())
    }
}

async fn nickname_with(data: serde_json::Value) -> Option<String> {
    let world = World::with_accounts(Arc::new(OneToken));
    let user = User::new(&world).await;
    world
        .send(&user.connection_id, "setNickname", data)
        .await
        .unwrap();
    let session = world.session(&user.session_id).await;
    assert_eq!(
        session.nickname.as_deref(),
        Some("Nick"),
        "nickname is always set"
    );
    session.account_id
}

#[tokio::test]
async fn when_user_sets_nickname_with_a_valid_token() {
    let account = nickname_with(json!({"nickname": "Nick", "idToken": "good-token"})).await;
    assert_eq!(account.as_deref(), Some("real-account"));
}

#[tokio::test]
async fn when_user_sets_nickname_with_a_token_and_someone_elses_account_id() {
    // The token decides the account; the claimed accountId is ignored
    let account = nickname_with(
        json!({"nickname": "Nick", "idToken": "good-token", "accountId": "someone-else"}),
    )
    .await;
    assert_eq!(account.as_deref(), Some("real-account"));
}

#[tokio::test]
async fn when_user_sets_nickname_with_an_account_id_and_no_token() {
    let account = nickname_with(json!({"nickname": "Nick", "accountId": "someone-else"})).await;
    assert_eq!(account, None, "plays anonymously");
}

#[tokio::test]
async fn when_user_sets_nickname_with_an_invalid_token() {
    let account = nickname_with(
        json!({"nickname": "Nick", "idToken": "forged", "accountId": "real-account"}),
    )
    .await;
    assert_eq!(account, None, "plays anonymously");
}

#[tokio::test]
async fn when_user_sets_nickname_on_a_server_that_verifies_nobody() {
    let world = World::new();
    let user = User::new(&world).await;
    world
        .send(
            &user.connection_id,
            "setNickname",
            json!({"nickname": "Nick", "idToken": "good-token"}),
        )
        .await
        .unwrap();
    assert_eq!(world.session(&user.session_id).await.account_id, None);
}
