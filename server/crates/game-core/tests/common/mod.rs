//! Test harness: a game backend with in-memory stores, driven through the `Router` exactly as a
//! client would drive it, plus the common starting states.
#![allow(dead_code)]

use std::sync::Arc;

use game_core::account::{AccountVerifier, NoAccounts};
use game_core::memory::{MemoryStore, RecordingNotifier, RecordingPublisher};
use game_core::models::{GameState, Player, SessionItem};
use game_core::store::{Store, WriteOp};
use game_core::{Config, Request, Result, Router, Services, Status};
use serde_json::{Value, json};

pub struct World {
    pub router: Router,
    pub store: Arc<MemoryStore>,
    pub notifier: Arc<RecordingNotifier>,
    pub events: Arc<RecordingPublisher>,
}

impl World {
    /// Rigged dice on (the nicknames in `rules::SPECIAL_NAMES` roll fixed values) and no disconnect
    /// grace period.
    pub fn new() -> Self {
        Self::with_accounts(Arc::new(NoAccounts))
    }

    /// Like `new`, with `accounts` checking the ID tokens sent with `setNickname`.
    pub fn with_accounts(accounts: Arc<dyn AccountVerifier>) -> Self {
        let store = Arc::new(MemoryStore::new());
        let notifier = Arc::new(RecordingNotifier::new());
        let events = Arc::new(RecordingPublisher::new());
        let config = Config {
            rigged_dice_enabled: true,
            disconnect_timeout_secs: 0,
        };
        let mut services = Services::new(store.clone(), notifier.clone(), events.clone(), config);
        services.accounts = accounts;
        Self {
            router: Router::new(services),
            store,
            notifier,
            events,
        }
    }

    pub async fn send(&self, connection_id: &str, action: &str, data: Value) -> Result<Status> {
        let body = json!({"action": action, "data": data}).to_string();
        self.router
            .handle(Request::message(connection_id, &body))
            .await
    }

    async fn ok(&self, connection_id: &str, action: &str, data: Value) {
        let status = self.send(connection_id, action, data).await.unwrap();
        assert_eq!(status, Status::Ok, "{action} from {connection_id}");
    }

    // --- Requests ---

    pub async fn connect(&self) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.router.handle(Request::connect(&id)).await.unwrap();
        id
    }

    pub async fn disconnect(&self, connection_id: &str) -> Result<Status> {
        self.router.handle(Request::disconnect(connection_id)).await
    }

    /// `getSession`: creates a session for the connection and returns its (secret) id.
    pub async fn get_session(&self, connection_id: &str) -> String {
        self.ok(connection_id, "getSession", json!({})).await;
        self.store
            .get_connection(connection_id)
            .await
            .unwrap()
            .session_id
            .unwrap()
    }

    pub async fn set_session(&self, connection_id: &str, session_id: &str) {
        self.ok(
            connection_id,
            "setSession",
            json!({"sessionId": session_id}),
        )
        .await;
    }

    pub async fn set_nickname(&self, connection_id: &str, nickname: &str) {
        self.ok(
            connection_id,
            "setNickname",
            json!({"nickname": nickname, "accountId": ""}),
        )
        .await;
    }

    pub async fn create_game(&self, connection_id: &str) -> String {
        self.create_game_with(connection_id, json!({})).await
    }

    pub async fn create_game_with(&self, connection_id: &str, data: Value) -> String {
        self.ok(connection_id, "createGame", data).await;
        let session_id = self
            .store
            .get_connection(connection_id)
            .await
            .unwrap()
            .session_id
            .unwrap();
        self.session(&session_id).await.game_id.unwrap()
    }

    pub async fn join_game(&self, connection_id: &str, game_id: &str) {
        self.ok(connection_id, "joinGame", json!({"gameId": game_id}))
            .await;
    }

    pub async fn join_as_screen(&self, connection_id: &str, game_id: &str) {
        let data = json!({"gameId": game_id, "screen": true});
        self.ok(connection_id, "joinGame", data).await;
    }

    pub async fn new_round(&self, connection_id: &str) {
        self.ok(connection_id, "newRound", json!({})).await;
    }

    pub async fn roll(&self, connection_id: &str) {
        self.ok(connection_id, "rollDice", json!({})).await;
    }

    pub async fn start_spectating(&self, connection_id: &str) {
        self.ok(connection_id, "startSpectating", json!({})).await;
    }

    pub async fn stop_spectating(&self, connection_id: &str) {
        self.ok(connection_id, "stopSpectating", json!({})).await;
    }

    pub async fn im_back(&self, connection_id: &str) {
        self.ok(connection_id, "imBack", json!({})).await;
    }

    pub async fn kick(&self, connection_id: &str, player_id: &str) {
        self.ok(connection_id, "kick", json!({"playerId": player_id}))
            .await;
    }

    pub async fn sub_out(&self, connection_id: &str) {
        self.ok(connection_id, "subOut", json!({})).await;
    }

    pub async fn drank(&self, connection_id: &str) {
        self.ok(connection_id, "drank", json!({})).await;
    }

    pub async fn time_out(&self, session_id: &str) {
        self.router
            .handle(Request::session_timeout(session_id))
            .await
            .unwrap();
    }

    /// Deletes the game behind the server's back, as DynamoDB's TTL does.
    pub async fn expire_game(&self, game_id: &str) {
        let game = self.game(game_id).await;
        self.store
            .commit(vec![WriteOp::DeleteGame {
                id: game.id,
                expected_version: game.version,
            }])
            .await
            .unwrap();
    }

    // --- Looking at the results ---

    pub async fn game(&self, game_id: &str) -> GameState {
        self.store.get_game(game_id).await.unwrap()
    }

    pub async fn session(&self, session_id: &str) -> SessionItem {
        self.store.get_session(session_id).await.unwrap()
    }

    pub async fn store_session_missing(&self, session_id: &str) -> bool {
        matches!(
            self.store.get_session(session_id).await,
            Err(game_core::GameError::SessionNotFound(_))
        )
    }

    pub async fn store_game_missing(&self, game_id: &str) -> bool {
        matches!(
            self.store.get_game(game_id).await,
            Err(game_core::GameError::GameNotFound(_))
        )
    }

    pub fn messages(&self, connection_id: &str, action: &str) -> Vec<Value> {
        self.notifier.with_action(connection_id, action)
    }

    pub fn clear(&self, connection_id: &str) {
        self.notifier.clear(connection_id);
    }
}

pub fn player<'a>(game: &'a GameState, session_id: &str) -> &'a Player {
    game.players
        .iter()
        .find(|p| p.id == session_id)
        .expect("player in game")
}

pub fn first_roll_values(p: &Player) -> Vec<i64> {
    p.rolls[0].values().collect()
}

/// One connected user with a session.
pub struct User {
    pub connection_id: String,
    pub session_id: String,
}

impl User {
    pub async fn new(world: &World) -> Self {
        let connection_id = world.connect().await;
        let session_id = world.get_session(&connection_id).await;
        Self {
            connection_id,
            session_id,
        }
    }

    pub async fn named(world: &World, nickname: &str) -> Self {
        let user = Self::new(world).await;
        world.set_nickname(&user.connection_id, nickname).await;
        user
    }
}

/// `AVERAGE_JOE` (rolls 1,2) created a game and `ABOVE_AVERAGE_JOE` (rolls 5,4) joined it
pub struct TwoPlayerGame {
    pub world: World,
    pub a: User,
    pub b: User,
    pub game_id: String,
}

impl TwoPlayerGame {
    pub async fn new() -> Self {
        let world = World::new();
        let a = User::named(&world, "AVERAGE_JOE").await;
        let b = User::named(&world, "ABOVE_AVERAGE_JOE").await;
        let game_id = world.create_game(&a.connection_id).await;
        world.join_game(&b.connection_id, &game_id).await;
        Self {
            world,
            a,
            b,
            game_id,
        }
    }

    pub async fn game(&self) -> GameState {
        self.world.game(&self.game_id).await
    }

    pub fn clear_messages(&self) {
        self.world.clear(&self.a.connection_id);
        self.world.clear(&self.b.connection_id);
    }
}
