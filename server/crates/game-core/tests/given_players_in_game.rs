//! Players and spectators carry their connection id in the game item, so the game state can be sent
//! without reading everyone's session.
mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use async_trait::async_trait;
use common::{TwoPlayerGame, User, World, player};
use game_core::Result;
use game_core::models::{GameState, SessionItem, WebsocketConnectionItem};
use game_core::store::{Store, WriteOp};

#[tokio::test]
async fn players_carry_their_connection_ids() {
    let t = TwoPlayerGame::new().await;
    let g = t.game().await;
    assert_eq!(
        player(&g, &t.a.session_id).connection_id.as_deref(),
        Some(t.a.connection_id.as_str())
    );
    assert_eq!(
        player(&g, &t.b.session_id).connection_id.as_deref(),
        Some(t.b.connection_id.as_str())
    );
}

#[tokio::test]
async fn the_connection_id_moves_between_players_and_spectators() {
    let t = TwoPlayerGame::new().await;
    t.world.start_spectating(&t.b.connection_id).await;
    let g = t.game().await;
    assert_eq!(
        g.spectators[0].connection_id.as_deref(),
        Some(t.b.connection_id.as_str())
    );

    t.world.stop_spectating(&t.b.connection_id).await;
    let g = t.game().await;
    assert_eq!(
        player(&g, &t.b.session_id).connection_id.as_deref(),
        Some(t.b.connection_id.as_str())
    );
}

#[tokio::test]
async fn reconnecting_moves_the_player_to_the_new_connection() {
    let t = TwoPlayerGame::new().await;
    t.world.disconnect(&t.a.connection_id).await.unwrap();
    let new_connection = t.world.connect().await;
    t.world.set_session(&new_connection, &t.a.session_id).await;

    let g = t.game().await;
    assert_eq!(
        player(&g, &t.a.session_id).connection_id.as_deref(),
        Some(new_connection.as_str())
    );
    t.world.clear(&new_connection);
    t.world.new_round(&t.b.connection_id).await;
    assert_eq!(t.world.messages(&new_connection, "gameState").len(), 1);
}

#[tokio::test]
async fn a_spectator_reconnecting_moves_too() {
    let t = TwoPlayerGame::new().await;
    t.world.start_spectating(&t.b.connection_id).await;
    t.world.disconnect(&t.b.connection_id).await.unwrap();
    let new_connection = t.world.connect().await;
    t.world.set_session(&new_connection, &t.b.session_id).await;
    assert_eq!(
        t.game().await.spectators[0].connection_id.as_deref(),
        Some(new_connection.as_str())
    );
}

/// Counts session reads, to show that sending the game state doesn't need them.
struct CountingStore {
    inner: Arc<dyn Store>,
    session_reads: AtomicU32,
}

#[async_trait]
impl Store for CountingStore {
    async fn get_stats(&self, id: &str) -> Result<game_core::progress::Stats> {
        self.inner.get_stats(id).await
    }
    async fn get_game(&self, id: &str) -> Result<GameState> {
        self.inner.get_game(id).await
    }
    async fn get_session(&self, id: &str) -> Result<SessionItem> {
        self.session_reads.fetch_add(1, Ordering::Relaxed);
        self.inner.get_session(id).await
    }
    async fn get_connection(&self, connection_id: &str) -> Result<WebsocketConnectionItem> {
        self.inner.get_connection(connection_id).await
    }
    async fn new_game_id(&self) -> Result<String> {
        self.inner.new_game_id().await
    }
    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()> {
        self.inner.commit(ops).await
    }
}

#[tokio::test]
async fn a_roll_in_a_big_game_reads_only_the_rollers_session() {
    let mut world = World::new();
    let users = [
        "AVERAGE_JOE",
        "AVERAGE_PETE",
        "SHOWER",
        "LUCKY_JOE",
        "ABOVE_AVERAGE_JOE",
        "MR_ELEVEN",
    ];
    let mut connections = vec![];
    for name in users {
        connections.push(User::named(&world, name).await.connection_id);
    }
    let game_id = world.create_game(&connections[0]).await;
    for c in &connections[1..] {
        world.join_game(c, &game_id).await;
    }
    world.new_round(&connections[0]).await;
    for c in &connections {
        world.clear(c);
    }

    let counting = Arc::new(CountingStore {
        inner: world.router.services.store.clone(),
        session_reads: AtomicU32::new(0),
    });
    world.router.services.store = counting.clone();
    world.roll(&connections[0]).await;

    assert_eq!(counting.session_reads.load(Ordering::Relaxed), 1);
    for c in &connections {
        assert_eq!(
            world.messages(c, "gameState").len(),
            1,
            "{c} heard the roll"
        );
    }
}

#[tokio::test]
async fn a_game_saved_without_connection_ids_still_reaches_everyone() {
    let t = TwoPlayerGame::new().await;
    // What an item written before connection ids were stored looks like
    let mut old = t.game().await;
    for p in old.players.iter_mut() {
        p.connection_id = None;
    }
    let expected_version = old.version;
    old.version += 1;
    t.world
        .store
        .commit(vec![WriteOp::PutGame {
            item: old,
            expected_version,
        }])
        .await
        .unwrap();
    t.clear_messages();

    t.world.new_round(&t.a.connection_id).await;
    assert_eq!(t.world.messages(&t.a.connection_id, "gameState").len(), 1);
    assert_eq!(t.world.messages(&t.b.connection_id, "gameState").len(), 1);
}

/// Offers a code that's already taken, then whatever the real store picks.
struct TakenCodeFirst {
    inner: Arc<dyn Store>,
    taken: std::sync::Mutex<Option<String>>,
}

#[async_trait]
impl Store for TakenCodeFirst {
    async fn get_stats(&self, id: &str) -> Result<game_core::progress::Stats> {
        self.inner.get_stats(id).await
    }
    async fn get_game(&self, id: &str) -> Result<GameState> {
        self.inner.get_game(id).await
    }
    async fn get_session(&self, id: &str) -> Result<SessionItem> {
        self.inner.get_session(id).await
    }
    async fn get_connection(&self, connection_id: &str) -> Result<WebsocketConnectionItem> {
        self.inner.get_connection(connection_id).await
    }
    async fn new_game_id(&self) -> Result<String> {
        let taken = self.taken.lock().unwrap().take();
        match taken {
            Some(id) => Ok(id),
            None => self.inner.new_game_id().await,
        }
    }
    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()> {
        self.inner.commit(ops).await
    }
}

#[tokio::test]
async fn a_taken_game_code_is_retried_with_a_new_one() {
    let mut t = TwoPlayerGame::new().await;
    let c = User::new(&t.world).await;
    t.world.router.services.store = Arc::new(TakenCodeFirst {
        inner: t.world.router.services.store.clone(),
        taken: std::sync::Mutex::new(Some(t.game_id.clone())),
    });

    let new_game = t.world.create_game(&c.connection_id).await;
    assert_ne!(new_game, t.game_id);
    // The existing game is untouched
    assert_eq!(t.game().await.players.len(), 2);
}

#[tokio::test]
async fn every_game_state_carries_the_version_it_was_saved_as() {
    let t = TwoPlayerGame::new().await;
    let mut seen = vec![];
    for step in 0..3 {
        t.clear_messages();
        match step {
            0 => t.world.new_round(&t.a.connection_id).await,
            1 => t.world.roll(&t.a.connection_id).await,
            _ => t.world.roll(&t.b.connection_id).await,
        }
        let message = t.world.messages(&t.b.connection_id, "gameState").remove(0);
        let version = message["data"]["version"].as_i64().unwrap();
        assert_eq!(version, t.game().await.version);
        seen.push(version);
    }
    assert!(seen.windows(2).all(|w| w[0] < w[1]), "{seen:?} rises");
}
