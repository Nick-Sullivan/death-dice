//! Games and sessions share one DynamoDB table (keyed by `id`); websocket connections have their own
//! (keyed by `connection_id`). Writes go through `TransactWriteItems`.
//! Every write is conditional on the version read earlier (see `WriteOp`).

use std::collections::HashSet;

use async_trait::async_trait;
use aws_sdk_dynamodb::Client;
use aws_sdk_dynamodb::types::{AttributeValue, Delete, Put, TransactWriteItem};
use game_core::models::{GameState, SessionItem, WebsocketConnectionItem};
use game_core::store::{Store, WriteOp};
use game_core::{GameError, Result};

use crate::attr::{item_from_sdk, item_to_sdk};

pub struct DynamoStore {
    client: Client,
    /// The `PROJECT` table: games and sessions.
    table: String,
    /// The `WEBSOCKET_TABLE_NAME` table.
    websocket_table: String,
}

impl DynamoStore {
    pub fn new(client: Client, table: String, websocket_table: String) -> Self {
        Self {
            client,
            table,
            websocket_table,
        }
    }

    async fn get(
        &self,
        table: &str,
        key: &str,
        value: &str,
    ) -> Result<Option<game_core::attr::Item>> {
        let out = self
            .client
            .get_item()
            .table_name(table)
            .key(key, AttributeValue::S(value.to_string()))
            .send()
            .await
            .map_err(|e| {
                GameError::Infrastructure(format!(
                    "get_item {table}: {}",
                    aws_sdk_dynamodb::error::DisplayErrorContext(e)
                ))
            })?;
        out.item().map(item_from_sdk).transpose()
    }
}

/// A game code is 4 characters; anything else can't exist, so don't ask DynamoDB.
pub fn is_valid_game_id(id: &str) -> bool {
    id.chars().count() == 4
}

fn version(v: i64) -> AttributeValue {
    AttributeValue::N(v.to_string())
}

fn put(
    table: &str,
    item: game_core::attr::Item,
    condition: &str,
    expected_version: Option<i64>,
) -> TransactWriteItem {
    let mut p = Put::builder()
        .table_name(table)
        .set_item(Some(item_to_sdk(&item)))
        .condition_expression(condition);
    if let Some(v) = expected_version {
        p = p.expression_attribute_values(":v", version(v));
    }
    TransactWriteItem::builder()
        .put(p.build().expect("table, item and condition are set"))
        .build()
}

fn delete(table: &str, key: &str, value: &str, expected_version: i64) -> TransactWriteItem {
    let condition = format!("attribute_exists({key}) AND version = :v");
    let d = Delete::builder()
        .table_name(table)
        .key(key, AttributeValue::S(value.to_string()))
        .condition_expression(condition)
        .expression_attribute_values(":v", version(expected_version))
        .build()
        .expect("table, key and condition are set");
    TransactWriteItem::builder().delete(d).build()
}

/// The DynamoDB request for each write, with its condition expression.
pub fn transact_item(op: &WriteOp, table: &str, websocket_table: &str) -> TransactWriteItem {
    const EXISTS_AT_VERSION: &str = "attribute_exists(id) AND version = :v";
    match op {
        WriteOp::CreateGame(g) => put(table, g.to_item(), "attribute_not_exists(id)", None),
        WriteOp::PutGame {
            item,
            expected_version,
        } => put(
            table,
            item.to_item(),
            EXISTS_AT_VERSION,
            Some(*expected_version),
        ),
        WriteOp::DeleteGame {
            id,
            expected_version,
        } => delete(table, "id", id, *expected_version),
        WriteOp::CreateSession(s) => put(table, s.to_item(), "attribute_not_exists(id)", None),
        WriteOp::PutSession {
            item,
            expected_version,
        } => put(
            table,
            item.to_item(),
            EXISTS_AT_VERSION,
            Some(*expected_version),
        ),
        WriteOp::DeleteSession {
            id,
            expected_version,
        } => delete(table, "id", id, *expected_version),
        // (The table is keyed by connection_id, so this always passes.)
        WriteOp::CreateConnection(c) => put(
            websocket_table,
            c.to_item(),
            "attribute_not_exists(id)",
            None,
        ),
        WriteOp::PutConnection {
            item,
            expected_version,
        } => put(
            websocket_table,
            item.to_item(),
            "attribute_exists(connection_id) AND version = :v",
            Some(*expected_version),
        ),
        WriteOp::DeleteConnection {
            connection_id,
            expected_version,
        } => delete(
            websocket_table,
            "connection_id",
            connection_id,
            *expected_version,
        ),
    }
}

#[async_trait]
impl Store for DynamoStore {
    async fn get_game(&self, id: &str) -> Result<GameState> {
        if !is_valid_game_id(id) {
            return Err(GameError::GameNotFound(id.to_string()));
        }
        match self.get(&self.table, "id", id).await? {
            Some(item) => GameState::from_item(&item),
            None => Err(GameError::GameNotFound(id.to_string())),
        }
    }

    async fn get_session(&self, id: &str) -> Result<SessionItem> {
        match self.get(&self.table, "id", id).await? {
            Some(item) => SessionItem::from_item(&item),
            None => Err(GameError::SessionNotFound(id.to_string())),
        }
    }

    async fn get_connection(&self, connection_id: &str) -> Result<WebsocketConnectionItem> {
        match self
            .get(&self.websocket_table, "connection_id", connection_id)
            .await?
        {
            Some(item) => WebsocketConnectionItem::from_item(&item),
            None => Err(GameError::ConnectionNotFound(connection_id.to_string())),
        }
    }

    /// One page of ids from a scan, then random codes until one isn't taken.
    /// (The conditional create still stops a collision with anything past the first page.)
    async fn create_unique_game_id(&self) -> Result<String> {
        let out = self
            .client
            .scan()
            .table_name(&self.table)
            .projection_expression("id")
            .send()
            .await
            .map_err(|e| {
                GameError::Infrastructure(format!(
                    "scan: {}",
                    aws_sdk_dynamodb::error::DisplayErrorContext(e)
                ))
            })?;
        let existing: HashSet<String> = out
            .items()
            .iter()
            .filter_map(|i| i.get("id").and_then(|v| v.as_s().ok()).cloned())
            .collect();
        loop {
            let id = random_code();
            if !existing.contains(&id) {
                return Ok(id);
            }
        }
    }

    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()> {
        if ops.is_empty() {
            return Ok(());
        }
        let items: Vec<TransactWriteItem> = ops
            .iter()
            .map(|op| transact_item(op, &self.table, &self.websocket_table))
            .collect();
        match self
            .client
            .transact_write_items()
            .set_transact_items(Some(items))
            .send()
            .await
        {
            Ok(_) => Ok(()),
            Err(e)
                if e.as_service_error()
                    .is_some_and(|se| se.is_transaction_canceled_exception()) =>
            {
                Err(GameError::TransactionCanceled)
            }
            Err(e) => Err(GameError::Infrastructure(format!(
                "transact_write_items: {}",
                aws_sdk_dynamodb::error::DisplayErrorContext(e)
            ))),
        }
    }
}

/// Four random upper-case letters.
fn random_code() -> String {
    use rand::Rng;
    let mut rng = rand::rng();
    (0..4)
        .map(|_| rng.random_range(b'A'..=b'Z') as char)
        .collect()
}
