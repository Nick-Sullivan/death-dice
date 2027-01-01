//! In-process implementations: used by the tests and by the local server.
//!
//! `get` returns a copy and `commit` checks versions, so local play has the same all-or-nothing,
//! optimistic-locking behaviour as DynamoDB.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

use async_trait::async_trait;
use rand::Rng;
use serde_json::Value;

use crate::error::{GameError, Result};
use crate::models::{GameState, SessionItem, WebsocketConnectionItem};
use crate::progress::{Fact, Stats, Total};
use crate::store::{ClientNotifier, EventPublisher, Store, WriteOp};

#[derive(Default)]
struct Tables {
    games: HashMap<String, GameState>,
    sessions: HashMap<String, SessionItem>,
    connections: HashMap<String, WebsocketConnectionItem>,
    /// Account id, then the round's sort key.
    rounds: HashMap<String, BTreeMap<String, Fact>>,
    totals: HashMap<String, Total>,
    deletions: BTreeSet<String>,
}

#[derive(Default)]
pub struct MemoryStore {
    tables: Mutex<Tables>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Saves an account's total from history, as the replay does in DynamoDB.
    pub fn put_total(&self, account_id: &str, total: Total) {
        let mut t = self.tables.lock().unwrap();
        t.totals.insert(account_id.to_string(), total);
    }

    /// The accounts asked to be deleted. Nothing here deletes them.
    pub fn deletions(&self) -> Vec<String> {
        let t = self.tables.lock().unwrap();
        t.deletions.iter().cloned().collect()
    }
}

fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(GameError::TransactionCanceled)
    }
}

#[async_trait]
impl Store for MemoryStore {
    async fn get_game(&self, id: &str) -> Result<GameState> {
        let t = self.tables.lock().unwrap();
        t.games
            .get(id)
            .cloned()
            .ok_or_else(|| GameError::GameNotFound(id.to_string()))
    }

    async fn get_session(&self, id: &str) -> Result<SessionItem> {
        let t = self.tables.lock().unwrap();
        t.sessions
            .get(id)
            .cloned()
            .ok_or_else(|| GameError::SessionNotFound(id.to_string()))
    }

    async fn get_connection(&self, connection_id: &str) -> Result<WebsocketConnectionItem> {
        let t = self.tables.lock().unwrap();
        t.connections
            .get(connection_id)
            .cloned()
            .ok_or_else(|| GameError::ConnectionNotFound(connection_id.to_string()))
    }

    async fn get_stats(&self, account_id: &str) -> Result<Stats> {
        let t = self.tables.lock().unwrap();
        let rounds = t.rounds.get(account_id);
        Ok(Stats {
            total: t.totals.get(account_id).cloned(),
            rounds: rounds
                .into_iter()
                .flat_map(|r| r.values().cloned())
                .collect(),
        })
    }

    async fn new_game_id(&self) -> Result<String> {
        let t = self.tables.lock().unwrap();
        let mut rng = rand::rng();
        loop {
            let id: String = (0..4)
                .map(|_| rng.random_range(b'A'..=b'Z') as char)
                .collect();
            if !t.games.contains_key(&id) {
                return Ok(id);
            }
        }
    }

    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()> {
        if ops.len() > crate::store::Transaction::MAX_ITEMS {
            return Err(GameError::Invalid(
                "too many writes for a transaction".into(),
            ));
        }
        let mut t = self.tables.lock().unwrap();

        // DynamoDB refuses two writes to the same item in one transaction.
        let mut keys = HashSet::new();
        for op in &ops {
            let key = match op {
                WriteOp::CreateGame(g) | WriteOp::PutGame { item: g, .. } => {
                    format!("game:{}", g.id)
                }
                WriteOp::DeleteGame { id, .. } => format!("game:{id}"),
                WriteOp::CreateSession(s) | WriteOp::PutSession { item: s, .. } => {
                    format!("game:{}", s.id)
                }
                WriteOp::DeleteSession { id, .. } => format!("game:{id}"),
                WriteOp::CreateConnection(c) | WriteOp::PutConnection { item: c, .. } => {
                    format!("ws:{}", c.connection_id)
                }
                WriteOp::DeleteConnection { connection_id, .. } => format!("ws:{connection_id}"),
                WriteOp::PutRound(f) => format!("stats:{}:{}", f.account_id, f.sort_key()),
                WriteOp::RequestDeletion { account_id } => format!("deletion:{account_id}"),
            };
            if !keys.insert(key.clone()) {
                return Err(GameError::Invalid(format!(
                    "two writes to {key} in one transaction"
                )));
            }
        }

        // Check every condition before applying anything: all or nothing.
        for op in &ops {
            match op {
                WriteOp::CreateGame(g) => {
                    check(!t.games.contains_key(&g.id) && !t.sessions.contains_key(&g.id))?
                }
                WriteOp::PutGame {
                    item,
                    expected_version,
                } => check(
                    t.games
                        .get(&item.id)
                        .is_some_and(|g| g.version == *expected_version),
                )?,
                WriteOp::DeleteGame {
                    id,
                    expected_version,
                } => check(
                    t.games
                        .get(id)
                        .is_some_and(|g| g.version == *expected_version),
                )?,
                WriteOp::CreateSession(s) => {
                    check(!t.sessions.contains_key(&s.id) && !t.games.contains_key(&s.id))?
                }
                WriteOp::PutSession {
                    item,
                    expected_version,
                } => check(
                    t.sessions
                        .get(&item.id)
                        .is_some_and(|s| s.version == *expected_version),
                )?,
                WriteOp::DeleteSession {
                    id,
                    expected_version,
                } => check(
                    t.sessions
                        .get(id)
                        .is_some_and(|s| s.version == *expected_version),
                )?,
                WriteOp::CreateConnection(_)
                | WriteOp::PutRound(_)
                | WriteOp::RequestDeletion { .. } => {}
                WriteOp::PutConnection {
                    item,
                    expected_version,
                } => check(
                    t.connections
                        .get(&item.connection_id)
                        .is_some_and(|c| c.version == *expected_version),
                )?,
                WriteOp::DeleteConnection {
                    connection_id,
                    expected_version,
                } => check(
                    t.connections
                        .get(connection_id)
                        .is_some_and(|c| c.version == *expected_version),
                )?,
            }
        }

        for op in ops {
            match op {
                WriteOp::CreateGame(g) | WriteOp::PutGame { item: g, .. } => {
                    t.games.insert(g.id.clone(), g);
                }
                WriteOp::DeleteGame { id, .. } => {
                    t.games.remove(&id);
                }
                WriteOp::CreateSession(s) | WriteOp::PutSession { item: s, .. } => {
                    t.sessions.insert(s.id.clone(), s);
                }
                WriteOp::DeleteSession { id, .. } => {
                    t.sessions.remove(&id);
                }
                WriteOp::CreateConnection(c) | WriteOp::PutConnection { item: c, .. } => {
                    t.connections.insert(c.connection_id.clone(), c);
                }
                WriteOp::DeleteConnection { connection_id, .. } => {
                    t.connections.remove(&connection_id);
                }
                WriteOp::PutRound(f) => {
                    let rounds = t.rounds.entry(f.account_id.clone()).or_default();
                    rounds.insert(f.sort_key(), f);
                }
                WriteOp::RequestDeletion { account_id } => {
                    t.deletions.insert(account_id);
                }
            }
        }
        Ok(())
    }
}

/// Keeps every message, per connection, for tests to inspect.
#[derive(Default)]
pub struct RecordingNotifier {
    messages: Mutex<HashMap<String, Vec<Value>>>,
}

impl RecordingNotifier {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn messages(&self, connection_id: &str) -> Vec<Value> {
        self.messages
            .lock()
            .unwrap()
            .get(connection_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Messages to a connection with the given `action`.
    pub fn with_action(&self, connection_id: &str, action: &str) -> Vec<Value> {
        self.messages(connection_id)
            .into_iter()
            .filter(|m| m["action"] == action)
            .collect()
    }

    pub fn clear(&self, connection_id: &str) {
        self.messages.lock().unwrap().remove(connection_id);
    }
}

#[async_trait]
impl ClientNotifier for RecordingNotifier {
    async fn send(&self, connection_ids: &[String], message: &Value) {
        let mut m = self.messages.lock().unwrap();
        for id in connection_ids {
            m.entry(id.clone()).or_default().push(message.clone());
        }
    }
}

/// Keeps every event, per source, for tests to inspect.
#[derive(Default)]
pub struct RecordingPublisher {
    events: Mutex<HashMap<String, Vec<Value>>>,
}

impl RecordingPublisher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self, source: &str) -> Vec<Value> {
        self.events
            .lock()
            .unwrap()
            .get(source)
            .cloned()
            .unwrap_or_default()
    }
}

#[async_trait]
impl EventPublisher for RecordingPublisher {
    async fn publish(&self, source: &str, _detail_type: &str, detail: Value) -> Result<()> {
        self.events
            .lock()
            .unwrap()
            .entry(source.to_string())
            .or_default()
            .push(detail);
        Ok(())
    }
}
