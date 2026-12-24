//! The gameState message carries each player's dice grouped by throw (`rolls`), the round number
//! (`round.id`), where the dice rest (`rest`), and after a roll the throw itself (`throw`) for every
//! phone to play back.
mod common;

use common::{User, World};
use game_core::models::public_player_id;
use serde_json::{Value, json};

/// The last gameState this connection was sent.
fn last_state(world: &World, connection_id: &str) -> Value {
    world
        .messages(connection_id, "gameState")
        .pop()
        .expect("a gameState")["data"]
        .clone()
}

fn rolls_of(state: &Value, user: &User) -> Value {
    let id = public_player_id(&user.session_id);
    state["players"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == json!(id))
        .unwrap()["rolls"]
        .clone()
}

fn values(rolls: &Value) -> Vec<Vec<i64>> {
    rolls
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .map(|d| d["value"].as_i64().unwrap())
                .collect()
        })
        .collect()
}

#[tokio::test]
async fn when_players_roll_the_state_groups_their_dice_by_throw() {
    let world = World::new();
    // DUAL throws a pair (2,2), then one die at a time (2, 2) until it settles; AVERAGE_JOE throws once (1,2).
    let dual = User::named(&world, "DUAL").await;
    let joe = User::named(&world, "AVERAGE_JOE").await;
    let game_id = world.create_game(&dual.connection_id).await;
    world.join_game(&joe.connection_id, &game_id).await;
    world.new_round(&dual.connection_id).await;

    let state = last_state(&world, &joe.connection_id);
    assert_eq!(state["round"], json!({"id": 1, "complete": false}));
    assert_eq!(rolls_of(&state, &dual), json!([]));

    world.roll(&dual.connection_id).await;
    let state = last_state(&world, &joe.connection_id);
    assert_eq!(values(&rolls_of(&state, &dual)), vec![vec![2, 2]]);
    let first = &rolls_of(&state, &dual)[0][0];
    assert_eq!(first["id"], "D6");
    assert_eq!(first["is_death_dice"], false);

    world.roll(&dual.connection_id).await;
    world.roll(&dual.connection_id).await;
    world.roll(&joe.connection_id).await;
    let state = last_state(&world, &dual.connection_id);
    assert_eq!(
        values(&rolls_of(&state, &dual)),
        vec![vec![2, 2], vec![2], vec![2]]
    );
    assert_eq!(values(&rolls_of(&state, &joe)), vec![vec![1, 2]]);
    assert_eq!(state["round"], json!({"id": 1, "complete": true}));
}

#[tokio::test]
async fn when_a_new_round_starts_the_round_id_goes_up() {
    let world = World::new();
    let joe = User::named(&world, "AVERAGE_JOE").await;
    world.create_game(&joe.connection_id).await;
    assert_eq!(last_state(&world, &joe.connection_id)["round"]["id"], 0);

    world.new_round(&joe.connection_id).await;
    assert_eq!(last_state(&world, &joe.connection_id)["round"]["id"], 1);
    world.roll(&joe.connection_id).await;
    world.new_round(&joe.connection_id).await;
    let state = last_state(&world, &joe.connection_id);
    assert_eq!(state["round"], json!({"id": 2, "complete": false}));
    assert_eq!(rolls_of(&state, &joe), json!([]));
}

fn player_state<'a>(state: &'a Value, user: &User) -> &'a Value {
    let id = public_player_id(&user.session_id);
    state["players"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == json!(id))
        .unwrap()
}

fn rest_of(state: &Value, user: &User) -> Vec<([f64; 7], usize)> {
    let text = player_state(state, user)["rest"].as_str().expect("rest");
    game_physics::codec::decode_rest(text).expect("valid rest")
}

/// The server simulates every throw once: everyone gets the same frames to play, and the resting
/// poses are kept with the game, so a phone that arrives later puts the dice in the same places.
#[tokio::test]
async fn when_a_player_rolls_everyone_gets_the_same_throw_to_play() {
    let world = World::new();
    // LUCKY_JOE throws 6,6 then 5
    let lucky = User::named(&world, "LUCKY_JOE").await;
    let joe = User::named(&world, "AVERAGE_JOE").await;
    let game_id = world.create_game(&lucky.connection_id).await;
    world.join_game(&joe.connection_id, &game_id).await;
    world.new_round(&lucky.connection_id).await;

    let flick = json!({"intensity": 0.9, "perfect": false, "aim": {"fx": 0.5, "fz": 0.9, "dx": 0.2, "dz": -1}});
    world
        .send(&lucky.connection_id, "rollDice", flick)
        .await
        .unwrap();
    let mine = last_state(&world, &lucky.connection_id);
    let theirs = last_state(&world, &joe.connection_id);
    assert_eq!(
        mine["throw"], theirs["throw"],
        "the same throw on every phone"
    );
    let throw = &mine["throw"];
    assert_eq!(throw["pid"], json!(public_player_id(&lucky.session_id)));
    assert_eq!(throw["count"], 1);
    assert_eq!(throw["hz"], 30);
    assert_eq!(throw["intensity"], 0.9);
    let slots: Vec<usize> = serde_json::from_value(throw["slots"].clone()).unwrap();
    assert_eq!(slots.len(), 2);
    let frames = game_physics::codec::decode_frames(throw["frames"].as_str().unwrap(), 2).unwrap();
    assert!(frames.len() > 5, "the dice travel");
    let rest = rest_of(&mine, &lucky);
    assert_eq!(rest.iter().map(|r| r.1).collect::<Vec<_>>(), slots);
    for (r, f) in rest.iter().zip(frames.last().unwrap()) {
        for k in 0..7 {
            assert!(
                (r.0[k] - f[k]).abs() < 0.01,
                "they rest where the frames end"
            );
        }
    }

    // doubles: a follow-up throw lands among the first two, which stay put
    world.roll(&lucky.connection_id).await;
    let state = last_state(&world, &joe.connection_id);
    assert_eq!(state["throw"]["count"], 2);
    assert_eq!(
        state["throw"]["intensity"], 0.6,
        "no data: an ordinary throw"
    );
    let after = rest_of(&state, &lucky);
    assert_eq!(after.len(), 3);
    assert_eq!(after[..2], rest[..], "the first two dice didn't move");

    // a state that isn't a roll carries no throw, but still the resting dice
    world.new_round(&joe.connection_id).await; // (the round isn't over: nothing happens)
    world.roll(&joe.connection_id).await;
    let state = last_state(&world, &lucky.connection_id);
    assert_eq!(
        state["throw"]["pid"],
        json!(public_player_id(&joe.session_id))
    );
    assert_eq!(rest_of(&state, &lucky).len(), 3);
}

#[tokio::test]
async fn when_a_new_round_starts_the_dice_are_cleared_away() {
    let world = World::new();
    let joe = User::named(&world, "AVERAGE_JOE").await;
    let game_id = world.create_game(&joe.connection_id).await;
    world.new_round(&joe.connection_id).await;
    world.roll(&joe.connection_id).await;
    let stored = world.game(&game_id).await;
    assert!(stored.players[0].rest.is_some(), "kept with the game");

    world.new_round(&joe.connection_id).await;
    let state = last_state(&world, &joe.connection_id);
    assert!(player_state(&state, &joe).get("rest").is_none());
    assert!(state.get("throw").is_none());
    assert_eq!(world.game(&game_id).await.players[0].rest, None);
}

#[tokio::test]
async fn when_a_throw_comes_with_odd_data_it_is_an_ordinary_throw() {
    let world = World::new();
    let joe = User::named(&world, "AVERAGE_JOE").await;
    world.create_game(&joe.connection_id).await;
    world.new_round(&joe.connection_id).await;
    let odd = json!({"intensity": "lots", "aim": {"fx": 9}, "perfect": "yes"});
    world
        .send(&joe.connection_id, "rollDice", odd)
        .await
        .unwrap();
    let throw = &last_state(&world, &joe.connection_id)["throw"];
    assert_eq!(throw["intensity"], 0.6);
    assert_eq!(throw["perfect"], false);
    assert_eq!(
        values(&rolls_of(&last_state(&world, &joe.connection_id), &joe)),
        vec![vec![1, 2]]
    );
}
