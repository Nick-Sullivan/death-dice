//! Disconnects, reconnects and session timeouts: alone, in a game, and after a finished round.
mod common;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use common::{TwoPlayerGame, User, World, player};
use game_core::models::{GameState, RollResultNote, SessionItem, WebsocketConnectionItem};
use game_core::store::{Store, WriteOp};
use game_core::{Config, Result};

#[tokio::test]
async fn given_session_is_pending_timeout_when_timing_out_it_destroys_the_session() {
    let world = World::new();
    let user = User::new(&world).await;
    world.disconnect(&user.connection_id).await.unwrap();
    world.time_out(&user.session_id).await;
    assert!(world.store_session_missing(&user.session_id).await);
}

/// Answers the next session read with a copy taken earlier, then reads the real store: what a
/// second timeout for the same session sees when the first destroys it in between.
struct StaleSessionOnce {
    inner: Arc<dyn Store>,
    stale: Mutex<Option<SessionItem>>,
}

#[async_trait]
impl Store for StaleSessionOnce {
    async fn get_game(&self, id: &str) -> Result<GameState> {
        self.inner.get_game(id).await
    }
    async fn get_session(&self, id: &str) -> Result<SessionItem> {
        let stale = self.stale.lock().unwrap().take();
        match stale {
            Some(s) => Ok(s),
            None => self.inner.get_session(id).await,
        }
    }
    async fn get_connection(&self, connection_id: &str) -> Result<WebsocketConnectionItem> {
        self.inner.get_connection(connection_id).await
    }
    async fn get_stats(&self, id: &str) -> Result<game_core::progress::Stats> {
        self.inner.get_stats(id).await
    }
    async fn new_game_id(&self) -> Result<String> {
        self.inner.new_game_id().await
    }
    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()> {
        self.inner.commit(ops).await
    }
}

#[tokio::test]
async fn given_session_destroyed_by_another_timeout_a_second_timeout_succeeds() {
    let mut world = World::new();
    let user = User::new(&world).await;
    world.disconnect(&user.connection_id).await.unwrap();
    let pending = world.session(&user.session_id).await;
    world.time_out(&user.session_id).await;
    assert!(world.store_session_missing(&user.session_id).await);

    world.router.services.store = Arc::new(StaleSessionOnce {
        inner: world.router.services.store.clone(),
        stale: Mutex::new(Some(pending)),
    });
    world.time_out(&user.session_id).await; // unwraps: must not fail
}

#[tokio::test]
async fn given_connected_session_a_timeout_does_nothing() {
    let world = World::new();
    let user = User::new(&world).await;
    world.time_out(&user.session_id).await;
    assert!(!world.store_session_missing(&user.session_id).await);
}

#[tokio::test]
async fn given_timeout_not_reached_the_session_stays() {
    let mut world = World::new();
    world.router.services.config = Config {
        disconnect_timeout_secs: 60,
        ..world.router.services.config.clone()
    };
    let user = User::new(&world).await;
    world.disconnect(&user.connection_id).await.unwrap();
    world.time_out(&user.session_id).await;
    assert!(!world.store_session_missing(&user.session_id).await);
}

#[tokio::test]
async fn given_multiplayer_game_when_session_times_out() {
    let t = TwoPlayerGame::new().await;
    t.world.disconnect(&t.a.connection_id).await.unwrap();
    t.clear_messages();
    t.world.time_out(&t.a.session_id).await;

    assert!(t.world.store_session_missing(&t.a.session_id).await);
    assert_eq!(t.world.messages(&t.b.connection_id, "gameState").len(), 1);
    let game = t.game().await;
    assert_eq!(game.players.len(), 1);
    assert!(game.round_finished);
}

#[tokio::test]
async fn given_solo_game_when_session_times_out_the_game_is_destroyed() {
    let world = World::new();
    let user = User::new(&world).await;
    let game_id = world.create_game(&user.connection_id).await;
    world.disconnect(&user.connection_id).await.unwrap();
    world.time_out(&user.session_id).await;

    assert!(world.store_session_missing(&user.session_id).await);
    assert!(world.store_game_missing(&game_id).await);
}

#[tokio::test]
async fn given_round_finished_when_loser_times_out_the_round_isnt_counted_again() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.world.roll(&t.a.connection_id).await; // AVERAGE_JOE: 1,2 = 3, loses
    t.world.roll(&t.b.connection_id).await; // ABOVE_AVERAGE_JOE: 5,4 = 9, wins
    t.world.disconnect(&t.a.connection_id).await.unwrap();
    t.world.time_out(&t.a.session_id).await;

    assert_eq!(player(&t.game().await, &t.b.session_id).win_counter, 1);
}

#[tokio::test]
async fn given_round_in_progress_when_the_last_roller_times_out_the_round_finishes() {
    let t = TwoPlayerGame::new().await;
    t.world.new_round(&t.a.connection_id).await;
    t.world.roll(&t.b.connection_id).await;
    t.world.disconnect(&t.a.connection_id).await.unwrap();
    t.world.time_out(&t.a.session_id).await;

    let game = t.game().await;
    assert!(game.round_finished);
    assert_eq!(
        player(&game, &t.b.session_id).outcome,
        RollResultNote::Winner
    );
}

#[tokio::test]
async fn given_mr_eleven_when_he_rolls_eleven_again() {
    let world = World::new();
    let a = User::named(&world, "MR_ELEVEN").await; // rigged to roll 6,5
    let b = User::named(&world, "AVERAGE_JOE").await;
    let game_id = world.create_game(&a.connection_id).await;
    world.join_game(&b.connection_id, &game_id).await;
    world.new_round(&a.connection_id).await;
    world.roll(&a.connection_id).await;
    world.roll(&b.connection_id).await; // round 1 finishes, MR_ELEVEN becomes Mr Eleven
    world.new_round(&a.connection_id).await;
    world.roll(&a.connection_id).await; // round 2, the other player hasn't rolled yet

    let game = world.game(&game_id).await;
    assert_eq!(
        game.mr_eleven, a.session_id,
        "Mr Eleven is tracked by player id"
    );
    assert_eq!(
        player(&game, &a.session_id).outcome,
        RollResultNote::Winner,
        "he wins immediately"
    );

    // Everyone sees "Mr Eleven" instead of his nickname
    let state = world.messages(&b.connection_id, "gameState").pop().unwrap();
    let names: Vec<_> = state["data"]["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["nickname"].clone())
        .collect();
    assert!(names.contains(&serde_json::json!("Mr Eleven")));
    assert!(!names.contains(&serde_json::json!("MR_ELEVEN")));
}
