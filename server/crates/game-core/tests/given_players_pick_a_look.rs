//! Dice skins and mats: picked before joining (sent with `setNickname`) or mid-game (`setLook`), and
//! shown to everyone at the table.

mod common;

use common::{TwoPlayerGame, User, World, player};
use game_core::Status;
use game_core::models::{Look, public_player_id};
use serde_json::{Value, json};

fn look(first: &str, second: &str, mat: &str) -> Look {
    Look::new([first, second], mat).unwrap()
}

async fn named_with(world: &World, nickname: &str, extra: Value) -> User {
    let user = User::new(world).await;
    let mut data = json!({"nickname": nickname});
    data.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    world
        .send(&user.connection_id, "setNickname", data)
        .await
        .unwrap();
    user
}

async fn set_look(world: &World, user: &User, data: Value) {
    let status = world
        .send(&user.connection_id, "setLook", data)
        .await
        .unwrap();
    assert_eq!(status, Status::Ok);
}

/// `who`'s skins and mat in the last game state `to` was sent.
fn seen(world: &World, to: &User, who: &User) -> (Value, Value) {
    let state = world
        .messages(&to.connection_id, "gameState")
        .pop()
        .unwrap();
    let id = public_player_id(&who.session_id);
    let players = state["data"]["players"].as_array().unwrap();
    let p = players.iter().find(|p| p["id"] == id.as_str()).unwrap();
    (p["skins"].clone(), p["mat"].clone())
}

#[tokio::test]
async fn when_joining_everyone_sees_the_look_they_picked() {
    let world = World::new();
    let picked = json!({"skins": ["chrome", "red-white"], "mat": "tide"});
    let host = named_with(&world, "Host", picked).await;
    let plain = named_with(&world, "Plain", json!({})).await;
    let game_id = world.create_game(&host.connection_id).await;
    world.join_game(&plain.connection_id, &game_id).await;

    assert_eq!(
        seen(&world, &plain, &host),
        (json!(["chrome", "red-white"]), json!("tide"))
    );
    assert_eq!(
        seen(&world, &host, &plain),
        (Value::Null, Value::Null),
        "nothing is sent for a client that can't pick"
    );
}

#[tokio::test]
async fn when_changing_look_mid_round_everyone_sees_it_and_the_round_carries_on() {
    let g = TwoPlayerGame::new().await;
    g.world.new_round(&g.a.connection_id).await;
    g.world.roll(&g.a.connection_id).await;
    let before = g.game().await;
    g.clear_messages();

    let picked = json!({"skins": ["stout", "stout"], "mat": "gold"});
    set_look(&g.world, &g.a, picked.clone()).await;

    let expected = (json!(["stout", "stout"]), json!("gold"));
    assert_eq!(seen(&g.world, &g.a, &g.a), expected);
    assert_eq!(seen(&g.world, &g.b, &g.a), expected);
    let after = g.game().await;
    let (was, now) = (
        player(&before, &g.a.session_id),
        player(&after, &g.a.session_id),
    );
    assert_eq!((&was.rolls, &was.rest), (&now.rolls, &now.rest));
    assert_eq!(after.round_id, before.round_id);

    // The same look again changes nothing, so nobody is told
    g.clear_messages();
    set_look(&g.world, &g.a, picked).await;
    assert_eq!(g.game().await.version, after.version);
    assert!(g.world.messages(&g.b.connection_id, "gameState").is_empty());
}

#[tokio::test]
async fn when_changing_look_outside_a_game_the_next_game_has_it() {
    let world = World::new();
    let user = User::named(&world, "Solo").await;
    set_look(
        &world,
        &user,
        json!({"skins": ["ion", "ion"], "mat": "snow"}),
    )
    .await;
    let game_id = world.create_game(&user.connection_id).await;
    let game = world.game(&game_id).await;
    assert_eq!(
        player(&game, &user.session_id).look,
        Some(look("ion", "ion", "snow"))
    );
}

#[tokio::test]
async fn when_benched_the_look_is_kept_and_can_change() {
    let world = World::new();
    let picked = json!({"skins": ["ion", "agent"], "mat": "snow"});
    let shower = named_with(&world, "SHOWER", picked).await;
    let joe = User::named(&world, "AVERAGE_JOE").await;
    let game_id = world.create_game(&shower.connection_id).await;
    world.join_game(&joe.connection_id, &game_id).await;
    world.new_round(&joe.connection_id).await;
    world.roll(&shower.connection_id).await;
    world.roll(&shower.connection_id).await;
    world.roll(&joe.connection_id).await;
    world.new_round(&joe.connection_id).await;

    let game = world.game(&game_id).await;
    assert_eq!(game.spectators[0].look, Some(look("ion", "agent", "snow")));
    set_look(
        &world,
        &shower,
        json!({"skins": ["ion", "ion"], "mat": "snow"}),
    )
    .await;

    world.im_back(&shower.connection_id).await;
    world.roll(&joe.connection_id).await;
    world.new_round(&joe.connection_id).await;
    let game = world.game(&game_id).await;
    assert_eq!(
        player(&game, &shower.session_id).look,
        Some(look("ion", "ion", "snow"))
    );
}

#[tokio::test]
async fn when_watching_then_playing_again_the_look_is_kept() {
    let g = TwoPlayerGame::new().await;
    set_look(
        &g.world,
        &g.b,
        json!({"skins": ["ion", "ion"], "mat": "snow"}),
    )
    .await;
    g.world.start_spectating(&g.b.connection_id).await;
    g.world.stop_spectating(&g.b.connection_id).await;
    assert_eq!(
        player(&g.game().await, &g.b.session_id).look,
        Some(look("ion", "ion", "snow"))
    );
}

#[tokio::test]
async fn when_reconnecting_the_look_is_kept() {
    let g = TwoPlayerGame::new().await;
    set_look(
        &g.world,
        &g.b,
        json!({"skins": ["ion", "ion"], "mat": "snow"}),
    )
    .await;
    g.world.disconnect(&g.b.connection_id).await.unwrap();
    let again = g.world.connect().await;
    g.world.set_session(&again, &g.b.session_id).await;
    // A client that sends no look (an older page) doesn't clear it either
    g.world.set_nickname(&again, "Back").await;

    let expected = Some(look("ion", "ion", "snow"));
    assert_eq!(player(&g.game().await, &g.b.session_id).look, expected);
    assert_eq!(g.world.session(&g.b.session_id).await.look, expected);
}

#[tokio::test]
async fn when_the_look_is_not_usable_it_is_ignored() {
    let g = TwoPlayerGame::new().await;
    let before = g.game().await;
    for bad in [
        json!({}),
        json!({"skins": ["ion"], "mat": "snow"}),
        json!({"skins": ["ion", "ion", "ion"], "mat": "snow"}),
        json!({"skins": ["ion", 3], "mat": "snow"}),
        json!({"skins": ["ion", "ion"]}),
        json!({"skins": ["ion", ""], "mat": "snow"}),
        json!({"skins": ["ion", "<b>"], "mat": "snow"}),
        json!({"skins": ["ion", "ion"], "mat": "a".repeat(25)}),
    ] {
        set_look(&g.world, &g.a, bad).await;
    }
    assert_eq!(g.game().await, before);

    // and it never stops you setting a name
    let user = named_with(&g.world, "Fine", json!({"skins": "ion", "mat": 1})).await;
    let session = g.world.session(&user.session_id).await;
    assert_eq!(session.nickname.as_deref(), Some("Fine"));
    assert_eq!(session.look, None);
}
