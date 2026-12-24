//! angus's house rules: others on 11 don't lose to Mr Eleven, any two 8s are cockring hands, and a
//! shower or a finished drink sits you out until you say you're back.

mod common;

use common::{User, World, player};
use game_core::models::{GameState, RollResultNote};
use serde_json::Value;

/// A game with these rigged players, in this seat order, the first one hosting.
async fn game_of(names: &[&str]) -> (World, Vec<User>, String) {
    let world = World::new();
    let mut users = vec![];
    for name in names {
        users.push(User::named(&world, name).await);
    }
    let game_id = world.create_game(&users[0].connection_id).await;
    for u in &users[1..] {
        world.join_game(&u.connection_id, &game_id).await;
    }
    (world, users, game_id)
}

/// Starts a round, and everyone at the table rolls until their turn is over.
async fn play_round(world: &World, users: &[User], game_id: &str) -> GameState {
    world.new_round(&users[0].connection_id).await;
    for u in users {
        for _ in 0..6 {
            let game = world.game(game_id).await;
            match game.players.iter().find(|p| p.id == u.session_id) {
                Some(p) if !p.finished && !game.round_finished => {
                    world.roll(&u.connection_id).await
                }
                _ => break,
            }
        }
    }
    world.game(game_id).await
}

fn spectator<'a>(
    game: &'a GameState,
    session_id: &str,
) -> Option<&'a game_core::models::Spectator> {
    game.spectators.iter().find(|s| s.id == session_id)
}

#[tokio::test]
async fn when_mr_eleven_rolls_11_others_on_11_dont_lose() {
    // MR_ELEVEN and ELEVEN_TOO roll 11, LUCKY_JOE 6,6 then 5 (17)
    let (world, users, game_id) = game_of(&["MR_ELEVEN", "ELEVEN_TOO", "LUCKY_JOE"]).await;
    let first = play_round(&world, &users, &game_id).await;
    assert_eq!(
        first.mr_eleven, users[0].session_id,
        "first on 11 takes the title"
    );

    let game = play_round(&world, &users, &game_id).await;
    let p = |u: &User| player(&game, &u.session_id).clone();
    assert_eq!(p(&users[0]).outcome, RollResultNote::Winner);
    assert_eq!(
        p(&users[1]).outcome,
        RollResultNote::DontLose,
        "on 11 too, though 17 was higher"
    );
    assert_eq!(p(&users[2]).outcome, RollResultNote::SipDrink);
    assert_eq!(p(&users[1]).win_counter, 0, "no win either");
    assert_eq!(p(&users[2]).win_counter, 0, "17 still loses to Mr Eleven");
}

#[tokio::test]
async fn when_dont_lose_is_sent_clients_get_its_name() {
    let (world, users, game_id) = game_of(&["MR_ELEVEN", "ELEVEN_TOO"]).await;
    play_round(&world, &users, &game_id).await;
    world.clear(&users[1].connection_id);
    play_round(&world, &users, &game_id).await;
    let last = world
        .messages(&users[1].connection_id, "gameState")
        .pop()
        .unwrap()["data"]
        .clone();
    let outcomes: Vec<&Value> = last["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["rollResult"])
        .collect();
    assert!(
        outcomes.contains(&&Value::from("DONT_LOSE")),
        "{outcomes:?}"
    );
}

#[tokio::test]
async fn when_two_players_end_on_8_they_get_cockring_hands() {
    // Both QUANTAM_COCKRINGs roll 8, ABOVE_AVERAGE_JOE 9: 8 isn't the top score
    let (world, users, game_id) = game_of(&[
        "QUANTAM_COCKRING1",
        "QUANTAM_COCKRING2",
        "ABOVE_AVERAGE_JOE",
    ])
    .await;
    let game = play_round(&world, &users, &game_id).await;
    for u in &users[..2] {
        assert_eq!(
            player(&game, &u.session_id).outcome,
            RollResultNote::CockringHands
        );
    }
    assert_eq!(
        player(&game, &users[2].session_id).outcome,
        RollResultNote::Winner
    );
    assert_eq!(player(&game, &users[2].session_id).win_counter, 1);
}

#[tokio::test]
async fn when_one_player_ends_on_8_it_is_just_a_drink() {
    let (world, users, game_id) = game_of(&["QUANTAM_COCKRING1", "ABOVE_AVERAGE_JOE"]).await;
    let game = play_round(&world, &users, &game_id).await;
    assert_eq!(
        player(&game, &users[0].session_id).outcome,
        RollResultNote::SipDrink
    );
}

#[tokio::test]
async fn when_a_showered_player_starts_a_new_round_they_are_benched() {
    let (world, users, game_id) = game_of(&["SHOWER", "AVERAGE_JOE"]).await;
    let game = play_round(&world, &users, &game_id).await;
    assert_eq!(
        player(&game, &users[0].session_id).outcome,
        RollResultNote::Shower
    );
    assert!(
        game.players.iter().any(|p| p.id == users[0].session_id),
        "on the table until the next round"
    );

    world.clear(&users[1].connection_id);
    world.new_round(&users[1].connection_id).await;
    let game = world.game(&game_id).await;
    assert!(game.players.iter().all(|p| p.id != users[0].session_id));
    assert_eq!(
        spectator(&game, &users[0].session_id).unwrap().benched,
        Some(RollResultNote::Shower)
    );

    let sent = world
        .messages(&users[1].connection_id, "gameState")
        .pop()
        .unwrap()["data"]
        .clone();
    assert_eq!(sent["spectators"][0]["benched"], "SHOWER");
    assert!(sent["spectators"][0].get("returning").is_none());
}

#[tokio::test]
async fn when_a_benched_player_says_im_back_they_play_next_round() {
    let (world, users, game_id) = game_of(&["SHOWER", "AVERAGE_JOE"]).await;
    play_round(&world, &users, &game_id).await;
    world.new_round(&users[1].connection_id).await;

    world.im_back(&users[0].connection_id).await;
    let game = world.game(&game_id).await;
    assert!(spectator(&game, &users[0].session_id).unwrap().returning);
    let before = game.version;
    world.roll(&users[0].connection_id).await;
    world.im_back(&users[0].connection_id).await;
    assert_eq!(
        world.game(&game_id).await.version,
        before,
        "can't roll this round; asking twice changes nothing"
    );

    world.roll(&users[1].connection_id).await;
    world.roll(&users[1].connection_id).await;
    assert!(world.game(&game_id).await.round_finished);
    world.new_round(&users[1].connection_id).await;
    let game = world.game(&game_id).await;
    assert!(game.spectators.is_empty());
    let back = player(&game, &users[0].session_id);
    assert!(back.rolls.is_empty() && !back.finished);
}

#[tokio::test]
async fn when_a_drink_is_finished_they_are_benched_too() {
    let (world, users, game_id) = game_of(&["SNAKE_EYES", "AVERAGE_JOE"]).await;
    let game = play_round(&world, &users, &game_id).await;
    assert_eq!(
        player(&game, &users[0].session_id).outcome,
        RollResultNote::FinishDrink
    );
    world.new_round(&users[1].connection_id).await;
    let game = world.game(&game_id).await;
    assert_eq!(
        spectator(&game, &users[0].session_id).unwrap().benched,
        Some(RollResultNote::FinishDrink)
    );
}

#[tokio::test]
async fn when_everyone_would_be_benched_nobody_is() {
    let (world, users, game_id) = game_of(&["SHOWER"]).await;
    play_round(&world, &users, &game_id).await;
    world.new_round(&users[0].connection_id).await;
    let game = world.game(&game_id).await;
    assert_eq!(game.players.len(), 1);
    assert!(game.spectators.is_empty());
}

#[tokio::test]
async fn when_someone_just_watching_says_im_back_they_play_next_round() {
    let (world, users, game_id) = game_of(&["AVERAGE_JOE", "ABOVE_AVERAGE_JOE"]).await;
    world.start_spectating(&users[0].connection_id).await;
    world.im_back(&users[0].connection_id).await;
    let game = world.game(&game_id).await;
    assert_eq!(
        spectator(&game, &users[0].session_id).unwrap().benched,
        None
    );
    play_round(&world, &users[1..], &game_id).await;
    let game = world.game(&game_id).await;
    assert!(game.players.iter().any(|p| p.id == users[0].session_id));
}

#[tokio::test]
async fn when_a_player_says_im_back_nothing_changes() {
    let (world, users, game_id) = game_of(&["AVERAGE_JOE", "ABOVE_AVERAGE_JOE"]).await;
    let before = world.game(&game_id).await.version;
    world.im_back(&users[0].connection_id).await;
    assert_eq!(world.game(&game_id).await.version, before);
}
