//! Storage and messaging interfaces. `memory` implements them in-process (tests, local server);
//! the `game-aws` crate implements them with DynamoDB, API Gateway and EventBridge.

use async_trait::async_trait;
use chrono::Utc;
use serde_json::Value;

use crate::error::Result;
use crate::models::{GameState, SessionItem, WebsocketConnectionItem};
use crate::progress::{Fact, GameWrite, Stats, round_facts};

/// One write in a transaction. Every write is conditional:
/// creates need the item to be absent, puts and deletes need the version read earlier.
#[derive(Debug, Clone, PartialEq)]
pub enum WriteOp {
    CreateGame(GameState),
    PutGame {
        item: GameState,
        expected_version: i64,
    },
    DeleteGame {
        id: String,
        expected_version: i64,
    },
    CreateSession(SessionItem),
    PutSession {
        item: SessionItem,
        expected_version: i64,
    },
    DeleteSession {
        id: String,
        expected_version: i64,
    },
    /// The condition is `attribute_not_exists(id)` on a table keyed by `connection_id`, which always
    /// passes, so creating a connection overwrites any old one with the same id.
    CreateConnection(WebsocketConnectionItem),
    PutConnection {
        item: WebsocketConnectionItem,
        expected_version: i64,
    },
    DeleteConnection {
        connection_id: String,
        expected_version: i64,
    },
    /// A finished round, for one account's stats. Its key is the round's, so writing it again changes nothing.
    PutRound(Fact),
    /// Someone asked for their account to be deleted. Asking again changes nothing but the time.
    RequestDeletion {
        account_id: String,
    },
}

/// Work to do only once the transaction has been written.
#[derive(Debug, Clone, PartialEq)]
pub enum AfterCommit {
    NotifyGameState(GameState),
    /// The game's state, with the throw that changed it.
    NotifyThrow(GameState, Value),
    Notify {
        connection_ids: Vec<String>,
        message: Value,
    },
}

/// Writes collected during a request, committed together (DynamoDB `TransactWriteItems`).
///
/// The helpers bump `version` and `modified_at`, and push `expires_at` out, on the caller's copy.
/// How long an item outlives its last write before DynamoDB's TTL may delete it. Anything in use
/// is rewritten far more often: API Gateway closes a websocket after 10 idle minutes.
pub const ITEM_LIFETIME_SECS: i64 = 24 * 60 * 60;

fn expiry() -> Option<i64> {
    Some(Utc::now().timestamp() + ITEM_LIFETIME_SECS)
}

#[derive(Debug, Default)]
pub struct Transaction {
    pub ops: Vec<WriteOp>,
    pub after: Vec<AfterCommit>,
}

impl Transaction {
    pub const MAX_ITEMS: usize = 100;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn create_game(&mut self, game: &mut GameState) {
        game.version = 0;
        game.modified_at = Utc::now();
        game.expires_at = expiry();
        self.ops.push(WriteOp::CreateGame(game.clone()));
    }

    pub fn put_game(&mut self, game: &mut GameState) {
        game.version += 1;
        game.modified_at = Utc::now();
        game.expires_at = expiry();
        self.ops.push(WriteOp::PutGame {
            item: game.clone(),
            expected_version: game.version - 1,
        });
    }

    /// `put_game` for a change that may have finished the round: also saves what the round counts for, in
    /// the same transaction. `before` is the game as it was read.
    pub fn put_game_and_round(&mut self, before: &GameWrite, game: &mut GameState) {
        self.put_game(game);
        let facts = round_facts(before, &GameWrite::from(&*game));
        self.ops.extend(facts.into_iter().map(WriteOp::PutRound));
    }

    pub fn delete_game(&mut self, game: &GameState) {
        self.ops.push(WriteOp::DeleteGame {
            id: game.id.clone(),
            expected_version: game.version,
        });
    }

    pub fn create_session(&mut self, session: &mut SessionItem) {
        session.version = 0;
        session.modified_at = Utc::now();
        session.expires_at = expiry();
        self.ops.push(WriteOp::CreateSession(session.clone()));
    }

    pub fn put_session(&mut self, session: &mut SessionItem) {
        session.version += 1;
        session.modified_at = Utc::now();
        session.expires_at = expiry();
        self.ops.push(WriteOp::PutSession {
            item: session.clone(),
            expected_version: session.version - 1,
        });
    }

    pub fn delete_session(&mut self, session: &SessionItem) {
        self.ops.push(WriteOp::DeleteSession {
            id: session.id.clone(),
            expected_version: session.version,
        });
    }

    pub fn create_connection(&mut self, connection: &mut WebsocketConnectionItem) {
        connection.version = 0;
        connection.modified_at = Utc::now();
        connection.expires_at = expiry();
        self.ops.push(WriteOp::CreateConnection(connection.clone()));
    }

    pub fn put_connection(&mut self, connection: &mut WebsocketConnectionItem) {
        connection.version += 1;
        connection.modified_at = Utc::now();
        connection.expires_at = expiry();
        self.ops.push(WriteOp::PutConnection {
            item: connection.clone(),
            expected_version: connection.version - 1,
        });
    }

    pub fn delete_connection(&mut self, connection: &WebsocketConnectionItem) {
        self.ops.push(WriteOp::DeleteConnection {
            connection_id: connection.connection_id.clone(),
            expected_version: connection.version,
        });
    }

    pub fn then(&mut self, after: AfterCommit) {
        self.after.push(after);
    }

    /// Drops everything, so committing does nothing.
    pub fn clear(&mut self) {
        self.ops.clear();
        self.after.clear();
    }
}

/// Games and sessions (one DynamoDB table) and websocket connections (another).
#[async_trait]
pub trait Store: Send + Sync {
    async fn get_game(&self, id: &str) -> Result<GameState>;
    async fn get_session(&self, id: &str) -> Result<SessionItem>;
    async fn get_connection(&self, connection_id: &str) -> Result<WebsocketConnectionItem>;
    /// What's saved for an account's stats. An account that has never played has nothing, not an error.
    async fn get_stats(&self, account_id: &str) -> Result<Stats>;
    /// A random 4-letter code for a new game. It may already be taken: creating the game is
    /// conditional, so a taken code fails the transaction and `with_retry` tries a new one.
    async fn new_game_id(&self) -> Result<String>;
    /// Applies every write or none. Fails with `GameError::TransactionCanceled` if a condition fails.
    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()>;
}

/// Sends messages to websocket connections (API Gateway `post_to_connection`).
#[async_trait]
pub trait ClientNotifier: Send + Sync {
    /// Connections that have gone away are skipped; other failures are logged, never raised,
    /// because the game state is already saved and the other players should still hear about it.
    async fn send(&self, connection_ids: &[String], message: &Value);
}

/// Publishes events (EventBridge). `source` is prefixed with the project name by the AWS implementation.
#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, source: &str, detail_type: &str, detail: Value) -> Result<()>;
}
