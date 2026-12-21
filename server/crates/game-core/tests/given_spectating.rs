mod common;

use common::TwoPlayerGame;
use game_core::models::SessionAction;

async fn a_is_spectating() -> TwoPlayerGame {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.world.roll(&t.b.connection_id).await;
    t.world.start_spectating(&t.a.connection_id).await;
    t
}

#[tokio::test]
async fn when_spectator_disconnects_they_stay_a_spectator() {
    let t = a_is_spectating().await;
    t.world.disconnect(&t.a.connection_id).await.unwrap();

    assert_eq!(
        t.world.session(&t.a.session_id).await.modified_action,
        SessionAction::PendingTimeout
    );
    assert!(
        t.game()
            .await
            .spectators
            .iter()
            .any(|s| s.id == t.a.session_id)
    );
}

#[tokio::test]
async fn when_spectator_rolls_dice_nothing_changes() {
    let t = a_is_spectating().await;
    let before = t.game().await.version;
    t.world.roll(&t.a.connection_id).await;
    assert_eq!(t.game().await.version, before);
}

#[tokio::test]
async fn when_spectator_times_out_they_leave() {
    let t = a_is_spectating().await;
    t.world.disconnect(&t.a.connection_id).await.unwrap();
    t.world.time_out(&t.a.session_id).await;
    let game = t.game().await;
    assert!(game.spectators.is_empty());
    assert_eq!(game.players.len(), 1);
}
