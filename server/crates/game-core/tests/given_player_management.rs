//! Kicking, subbing out, finishing a drink, and changing your name mid-game.

mod common;

use common::{TwoPlayerGame, User, World, player};
use game_core::models::{GameState, RollResultNote, Spectator, public_player_id};
use serde_json::Value;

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

/// This user rolls until their turn is over.
async fn finish_turn(world: &World, user: &User, game_id: &str) {
    for _ in 0..6 {
        if player(&world.game(game_id).await, &user.session_id).finished {
            return;
        }
        world.roll(&user.connection_id).await;
    }
    panic!("never finished rolling");
}

fn seated(game: &GameState, user: &User) -> bool {
    game.players.iter().any(|p| p.id == user.session_id)
}

fn watching<'a>(game: &'a GameState, user: &User) -> &'a Spectator {
    let found = game.spectators.iter().find(|s| s.id == user.session_id);
    found.expect("a spectator")
}

fn public(user: &User) -> String {
    public_player_id(&user.session_id)
}

/// The last game state this user was sent.
fn last_state(world: &World, user: &User) -> Value {
    let mut sent = world.messages(&user.connection_id, "gameState");
    sent.pop().expect("a gameState")["data"].clone()
}

// --- Kicking ---

#[tokio::test]
async fn when_the_last_unfinished_player_is_kicked_the_round_ends() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    finish_turn(&t.world, &t.b, &t.game_id).await;
    assert!(!t.game().await.round_finished);

    t.world.kick(&t.b.connection_id, &public(&t.a)).await;
    let game = t.game().await;
    assert!(game.round_finished);
    assert_eq!(
        player(&game, &t.b.session_id).outcome,
        RollResultNote::Winner
    );
    assert!(watching(&game, &t.a).kicked);
    let sent = last_state(&t.world, &t.a);
    assert_eq!(sent["spectators"][0]["kicked"], true, "they're told");
}

#[tokio::test]
async fn when_a_spectator_kicks_a_player_it_works() {
    let t = TwoPlayerGame::new().await;
    t.world.start_spectating(&t.a.connection_id).await;
    t.world.kick(&t.a.connection_id, &public(&t.b)).await;
    let game = t.game().await;
    assert!(game.players.is_empty());
    assert!(watching(&game, &t.b).kicked && !watching(&game, &t.a).kicked);
}

#[tokio::test]
async fn when_a_kick_has_no_one_to_kick_nothing_changes() {
    let t = TwoPlayerGame::new().await;
    let outsider = User::named(&t.world, "Outsider").await;
    let before = t.game().await.version;

    t.world.kick(&t.a.connection_id, &public(&t.a)).await;
    t.world.kick(&t.a.connection_id, "nobody").await;
    t.world.kick(&t.a.connection_id, &t.b.session_id).await;
    t.world.kick(&outsider.connection_id, &public(&t.b)).await;
    assert_eq!(t.game().await.version, before);

    t.world.kick(&t.a.connection_id, &public(&t.b)).await;
    t.world.kick(&t.a.connection_id, &public(&t.b)).await;
    assert_eq!(t.game().await.version, before + 1, "the second is too late");
}

#[tokio::test]
async fn when_a_kicked_player_says_im_back_they_play_next_round() {
    let t = TwoPlayerGame::new().await;
    t.world.kick(&t.a.connection_id, &public(&t.b)).await;
    t.world.im_back(&t.b.connection_id).await;
    t.world.new_round(&t.a.connection_id).await;
    let game = t.game().await;
    assert!(seated(&game, &t.b) && game.spectators.is_empty());
}

#[tokio::test]
async fn when_a_disconnected_player_is_kicked_they_still_time_out() {
    let t = TwoPlayerGame::new().await;
    t.world.disconnect(&t.b.connection_id).await.unwrap();
    t.world.kick(&t.a.connection_id, &public(&t.b)).await;
    t.world.time_out(&t.b.session_id).await;
    assert!(t.game().await.spectators.is_empty());
    assert!(t.world.store_session_missing(&t.b.session_id).await);
}

// --- Subbing out ---

#[tokio::test]
async fn when_subbing_out_before_rolling_they_leave_at_once() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    finish_turn(&t.world, &t.b, &t.game_id).await;
    t.world.sub_out(&t.a.connection_id).await;
    let game = t.game().await;
    assert!(!seated(&game, &t.a) && game.round_finished);
    assert!(!watching(&game, &t.a).kicked);
}

#[tokio::test]
async fn when_subbing_out_after_rolling_the_round_counts_and_they_miss_the_next() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    finish_turn(&t.world, &t.a, &t.game_id).await;
    t.world.sub_out(&t.a.connection_id).await;
    let version = t.game().await.version;
    t.world.sub_out(&t.a.connection_id).await;
    assert_eq!(t.game().await.version, version, "asking twice is once");
    let sent = last_state(&t.world, &t.b);
    let flags = sent["players"].as_array().unwrap().iter();
    assert_eq!(flags.filter(|p| p["subbingOut"] == true).count(), 1);

    finish_turn(&t.world, &t.b, &t.game_id).await;
    let game = t.game().await;
    assert_eq!(
        player(&game, &t.a.session_id).outcome,
        RollResultNote::SipDrink
    );
    t.world.new_round(&t.b.connection_id).await;
    let game = t.game().await;
    assert!(!seated(&game, &t.a) && seated(&game, &t.b));
}

#[tokio::test]
async fn when_everyone_subs_out_no_round_starts_until_someone_is_back() {
    let t = TwoPlayerGame::new().await;
    t.world.sub_out(&t.a.connection_id).await;
    t.world.sub_out(&t.b.connection_id).await;
    let before = t.game().await;
    assert!(before.players.is_empty());
    t.world.new_round(&t.a.connection_id).await;
    assert_eq!(t.game().await.version, before.version);

    t.world.im_back(&t.b.connection_id).await;
    t.world.new_round(&t.a.connection_id).await;
    let game = t.game().await;
    assert!(seated(&game, &t.b) && !game.round_finished);
}

#[tokio::test]
async fn when_everyone_subs_out_after_rolling_they_all_stay() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.world.roll(&t.a.connection_id).await;
    t.world.sub_out(&t.a.connection_id).await;
    t.world.kick(&t.a.connection_id, &public(&t.b)).await;
    t.world.new_round(&t.a.connection_id).await;
    let game = t.game().await;
    assert!(!player(&game, &t.a.session_id).subbing_out);
    assert!(!game.round_finished);
}

// --- The mug ---

#[tokio::test]
async fn when_a_roll_owes_a_drink_it_lasts_until_they_drank_it() {
    for (name, owed) in [
        ("DUAL", RollResultNote::DualWield),
        ("HEAD", RollResultNote::HeadOnTable),
    ] {
        let (world, users, game_id) = game_of(&[name, "AVERAGE_JOE"]).await;
        let drink = async || player(&world.game(&game_id).await, &users[0].session_id).drink;
        world.new_round(&users[0].connection_id).await;
        finish_turn(&world, &users[0], &game_id).await;
        assert_eq!(drink().await, Some(owed));

        // Drunk before the round is over: the end of the round doesn't bring it back
        world.drank(&users[0].connection_id).await;
        finish_turn(&world, &users[1], &game_id).await;
        let game = world.game(&game_id).await;
        assert!(game.round_finished);
        assert_eq!(player(&game, &users[0].session_id).outcome, owed);
        assert_eq!(drink().await, None);

        // Not drunk: it's still owed next round, and everyone sees it
        world.new_round(&users[0].connection_id).await;
        finish_turn(&world, &users[0], &game_id).await;
        finish_turn(&world, &users[1], &game_id).await;
        world.new_round(&users[0].connection_id).await;
        assert_eq!(drink().await, Some(owed));
        let sent = last_state(&world, &users[1]);
        let drinks = sent["players"].as_array().unwrap().iter();
        assert_eq!(drinks.filter(|p| p["drink"] == owed.as_str()).count(), 1);
    }
}

#[tokio::test]
async fn when_cockring_hands_are_called_both_owe_a_drink() {
    let (world, users, game_id) = game_of(&["QUANTAM_COCKRING1", "QUANTAM_COCKRING2"]).await;
    world.new_round(&users[0].connection_id).await;
    finish_turn(&world, &users[0], &game_id).await;
    let game = world.game(&game_id).await;
    assert_eq!(player(&game, &users[0].session_id).drink, None, "not yet");
    finish_turn(&world, &users[1], &game_id).await;

    world.drank(&users[0].connection_id).await;
    let game = world.game(&game_id).await;
    assert_eq!(player(&game, &users[0].session_id).drink, None);
    assert_eq!(
        player(&game, &users[1].session_id).drink,
        Some(RollResultNote::CockringHands)
    );
    let before = game.version;
    world.drank(&users[0].connection_id).await;
    assert_eq!(world.game(&game_id).await.version, before);
}

// --- Changing your name ---

#[tokio::test]
async fn when_renaming_in_a_game_everyone_sees_it() {
    let t = TwoPlayerGame::new().await;
    t.world.start_spectating(&t.b.connection_id).await;
    t.world.set_nickname(&t.a.connection_id, "New A").await;
    t.world.set_nickname(&t.b.connection_id, "New B").await;
    for u in [&t.a, &t.b] {
        let sent = last_state(&t.world, u);
        assert_eq!(sent["players"][0]["nickname"], "New A");
        assert_eq!(sent["spectators"][0]["nickname"], "New B");
    }
    let session = t.world.session(&t.a.session_id).await;
    assert_eq!(session.nickname.as_deref(), Some("New A"));
}

#[tokio::test]
async fn when_the_name_is_the_same_or_invalid_the_game_is_left_alone() {
    let t = TwoPlayerGame::new().await;
    let before = t.game().await.version;
    t.world.clear(&t.a.connection_id);
    t.world
        .set_nickname(&t.a.connection_id, "AVERAGE_JOE")
        .await;
    t.world.set_nickname(&t.a.connection_id, "Mr Eleven").await;
    assert_eq!(t.game().await.version, before);
    let replies = t.world.messages(&t.a.connection_id, "setNickname");
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[1]["error"], "Invalid nickname");
}

#[tokio::test]
async fn when_mr_eleven_renames_they_are_still_shown_as_mr_eleven() {
    let (world, users, game_id) = game_of(&["MR_ELEVEN"]).await;
    world.new_round(&users[0].connection_id).await;
    finish_turn(&world, &users[0], &game_id).await;
    world.set_nickname(&users[0].connection_id, "Hidden").await;
    let game = world.game(&game_id).await;
    assert_eq!(game.players[0].nickname.as_deref(), Some("Hidden"));
    let sent = last_state(&world, &users[0]);
    assert_eq!(sent["players"][0]["nickname"], "Mr Eleven");
}
