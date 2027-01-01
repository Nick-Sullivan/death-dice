//! A TV or laptop in the game: it sees everything and is never a player.

mod common;

use std::sync::Arc;

use common::{TwoPlayerGame, User, World, player};
use game_core::account::TrustEveryone;
use game_core::progress::Total;
use serde_json::{Value, json};

/// A big screen started the game, and nobody has joined yet.
async fn screen_first(world: &World) -> (User, String) {
    let tv = User::new(world).await;
    let id = world
        .create_game_with(&tv.connection_id, json!({"screen": true}))
        .await;
    (tv, id)
}

/// Two players are in a game and a big screen has joined it.
async fn screen_joined() -> (TwoPlayerGame, User) {
    let t = TwoPlayerGame::new().await;
    let tv = User::new(&t.world).await;
    t.world.join_as_screen(&tv.connection_id, &t.game_id).await;
    (t, tv)
}

fn last_state(world: &World, user: &User) -> Value {
    let states = world.messages(&user.connection_id, "gameState");
    states.last().expect("a game state")["data"].clone()
}

#[tokio::test]
async fn when_it_starts_a_game_players_join_and_play_a_round() {
    let world = World::new();
    let (tv, id) = screen_first(&world).await;
    assert!(world.game(&id).await.players.is_empty());
    assert_eq!(last_state(&world, &tv)["gameId"], json!(id));
    world.new_round(&tv.connection_id).await;
    assert_eq!(world.game(&id).await.round_id, 0, "nobody to play it");

    let joe = User::named(&world, "AVERAGE_JOE").await;
    let lucky = User::named(&world, "LUCKY_JOE").await;
    world.join_game(&joe.connection_id, &id).await;
    world.join_game(&lucky.connection_id, &id).await;
    world.new_round(&joe.connection_id).await;
    world.roll(&joe.connection_id).await;
    world.roll(&lucky.connection_id).await;
    world.clear(&tv.connection_id);
    world.roll(&lucky.connection_id).await;

    let game = world.game(&id).await;
    assert!(game.round_finished, "the screen isn't waited for");
    assert_eq!(player(&game, &lucky.session_id).win_counter, 1);
    assert!(
        last_state(&world, &tv)["throw"].is_object(),
        "it can play the throw back"
    );
}

#[tokio::test]
async fn when_it_joins_mid_round_the_round_carries_on_without_it() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.world.roll(&t.a.connection_id).await;
    let tv = User::new(&t.world).await;
    t.world.join_as_screen(&tv.connection_id, &t.game_id).await;
    t.world.roll(&t.b.connection_id).await;
    assert!(t.game().await.round_finished);

    t.world.new_round(&t.a.connection_id).await;
    let game = t.game().await;
    assert_eq!((game.players.len(), game.spectators.len()), (2, 1));
}

#[tokio::test]
async fn when_its_in_the_game_everyone_is_told_what_it_is() {
    let (t, tv) = screen_joined().await;
    t.world.start_spectating(&t.b.connection_id).await;
    let state = last_state(&t.world, &t.a);
    let spectators = state["spectators"].as_array().unwrap();
    let screen = spectators.iter().find(|s| s["screen"] == json!(true));
    assert_eq!(screen.unwrap()["nickname"], json!("Big screen"));
    let person = spectators
        .iter()
        .find(|s| s["nickname"] == json!("ABOVE_AVERAGE_JOE"));
    assert!(person.unwrap().get("screen").is_none());
    assert_eq!(last_state(&t.world, &tv), state);
}

#[tokio::test]
async fn when_it_tries_to_play_nothing_changes() {
    let (t, tv) = screen_joined().await;
    t.world.new_round(&t.a.connection_id).await;
    let before = t.game().await.version;
    t.world.roll(&tv.connection_id).await;
    t.world.im_back(&tv.connection_id).await;
    t.world.stop_spectating(&tv.connection_id).await;
    assert_eq!(t.game().await.version, before);
}

#[tokio::test]
async fn when_every_player_leaves_the_game_waits_for_more() {
    // Before the round, and in the middle of one
    for mid_round in [false, true] {
        let world = World::new();
        let (tv, id) = screen_first(&world).await;
        let joe = User::named(&world, "AVERAGE_JOE").await;
        world.join_game(&joe.connection_id, &id).await;
        if mid_round {
            world.new_round(&joe.connection_id).await;
        }
        let leave = world.send(&joe.connection_id, "destroySession", json!({}));
        leave.await.unwrap();
        assert!(world.game(&id).await.players.is_empty());

        let pete = User::named(&world, "AVERAGE_PETE").await;
        world.join_game(&pete.connection_id, &id).await;
        let rounds = world.game(&id).await.round_id;
        world.new_round(&pete.connection_id).await;
        assert_eq!(world.game(&id).await.round_id, rounds + 1);

        for user in [&pete, &tv] {
            let leave = world.send(&user.connection_id, "destroySession", json!({}));
            leave.await.unwrap();
        }
        assert!(world.store_game_missing(&id).await);
    }
}

#[tokio::test]
async fn when_it_drops_it_can_come_back_but_not_after_a_minute() {
    let (t, tv) = screen_joined().await;
    t.world.disconnect(&tv.connection_id).await.unwrap();
    let again = t.world.connect().await;
    t.world.set_session(&again, &tv.session_id).await;
    let game = t.game().await;
    assert!(game.spectators[0].screen);
    assert_eq!(game.spectators[0].connection_id.as_deref(), Some(&*again));

    t.world.disconnect(&again).await.unwrap();
    t.world.time_out(&tv.session_id).await;
    let game = t.game().await;
    assert!(game.spectators.is_empty());
    assert_eq!(game.players.len(), 2);
}

#[tokio::test]
async fn when_a_logged_in_session_is_the_screen_its_account_isnt_watching() {
    let world = World::with_accounts(Arc::new(TrustEveryone));
    let tv = User::new(&world).await;
    let me = json!({"nickname": "Joe", "idToken": "joe"});
    world
        .send(&tv.connection_id, "setNickname", me)
        .await
        .unwrap();
    world.store.put_total("joe", Total::default());
    let id = world
        .create_game_with(&tv.connection_id, json!({"screen": true}))
        .await;
    assert_eq!(world.game(&id).await.spectators[0].account_id, None);
}
