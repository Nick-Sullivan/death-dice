//! The gameState message carries each player's dice grouped by throw (`rolls`) and the round
//! number (`round.id`), which the angus client needs to animate throws and spot a new round.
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
