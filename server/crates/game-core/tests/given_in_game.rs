//! A player in a game: before, during and after a round.
mod common;

use common::{TwoPlayerGame, first_roll_values, player};
use game_core::models::{GameAction, RollResultNote};

#[tokio::test]
async fn given_round_finished_when_user_starts_round() {
    let t = TwoPlayerGame::new().await;
    t.clear_messages();
    t.world.new_round(&t.a.connection_id).await;

    let game = t.game().await;
    assert_eq!(game.modified_action, GameAction::NewRound);
    assert_eq!(game.modified_by, t.a.session_id);
    assert!(!game.round_finished);
    assert_eq!(game.round_id, 1);
    for p in &game.players {
        assert_eq!(p.outcome, RollResultNote::None);
        assert!(!p.finished);
        assert!(p.rolls.is_empty());
    }
    assert_eq!(t.world.messages(&t.a.connection_id, "gameState").len(), 1);
}

#[tokio::test]
async fn given_round_in_progress_a_new_round_does_nothing() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    let before = t.game().await.version;
    t.world.new_round(&t.b.connection_id).await;
    assert_eq!(t.game().await.version, before);
}

#[tokio::test]
async fn given_round_started_when_rolling_dice() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.clear_messages();
    t.world.roll(&t.a.connection_id).await;

    let game = t.game().await;
    assert_eq!(game.modified_action, GameAction::RollDice);
    assert_eq!(game.modified_by, t.a.session_id);
    assert!(!game.round_finished);
    assert_eq!(game.players.len(), 2);
    let p = player(&game, &t.a.session_id);
    assert_eq!(p.outcome, RollResultNote::None);
    assert!(p.finished);
    assert_eq!(first_roll_values(p), vec![1, 2]);

    assert_eq!(t.world.messages(&t.a.connection_id, "gameState").len(), 1);
    assert_eq!(t.world.messages(&t.b.connection_id, "gameState").len(), 1);
}

#[tokio::test]
async fn given_turn_finished_rolling_again_does_nothing() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.world.roll(&t.a.connection_id).await;
    let before = t.game().await.version;
    t.world.roll(&t.a.connection_id).await;
    assert_eq!(t.game().await.version, before);
}

#[tokio::test]
async fn given_during_round_when_user_rolls_dice_to_finish_round() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.world.roll(&t.a.connection_id).await;
    t.clear_messages();
    t.world.roll(&t.b.connection_id).await;

    let game = t.game().await;
    assert_eq!(game.modified_action, GameAction::RollDice);
    assert!(game.round_finished);
    assert_eq!(game.players.len(), 2);

    let winner = player(&game, &t.b.session_id);
    assert_eq!(winner.outcome, RollResultNote::Winner);
    assert!(winner.finished);
    assert_eq!(first_roll_values(winner), vec![5, 4]);
    assert_eq!(winner.win_counter, 1);

    let loser = player(&game, &t.a.session_id);
    assert_eq!(loser.outcome, RollResultNote::SipDrink);
    assert!(loser.finished);
    assert_eq!(first_roll_values(loser), vec![1, 2]);
    assert_eq!(loser.win_counter, 0);

    assert_eq!(t.world.messages(&t.a.connection_id, "gameState").len(), 1);
    assert_eq!(t.world.messages(&t.b.connection_id, "gameState").len(), 1);
}

/// New round, B rolls, then A starts spectating.
async fn a_spectates_after_b_rolls() -> TwoPlayerGame {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.clear_messages();
    t.world.roll(&t.b.connection_id).await;
    t.clear_messages();
    t.world.start_spectating(&t.a.connection_id).await;
    t
}

#[tokio::test]
async fn given_during_round_when_user_starts_spectating() {
    let t = a_spectates_after_b_rolls().await;
    let game = t.game().await;
    assert_eq!(game.modified_action, GameAction::StartSpectating);
    assert_eq!(game.modified_by, t.a.session_id);
    assert_eq!(game.players.len(), 1);
    assert_eq!(game.spectators.len(), 1);
    // B had already finished, so the round ends now
    assert!(game.round_finished);
    assert_eq!(t.world.messages(&t.b.connection_id, "gameState").len(), 1);
    assert_eq!(t.world.messages(&t.a.connection_id, "gameState").len(), 1);
}

#[tokio::test]
async fn given_during_round_when_user_stops_spectating() {
    let t = a_spectates_after_b_rolls().await;
    t.clear_messages();
    t.world.stop_spectating(&t.a.connection_id).await;

    let game = t.game().await;
    assert_eq!(game.modified_action, GameAction::StopSpectating);
    assert_eq!(game.modified_by, t.a.session_id);
    assert_eq!(game.spectators.len(), 0);
    assert_eq!(game.players.len(), 2);
    assert!(game.round_finished, "it doesn't start a new round");
    assert_eq!(t.world.messages(&t.b.connection_id, "gameState").len(), 1);
    assert_eq!(t.world.messages(&t.a.connection_id, "gameState").len(), 1);
}
