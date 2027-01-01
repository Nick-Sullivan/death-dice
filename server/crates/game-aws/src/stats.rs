//! The stats table: `account_id` and `sk`. An account has one `total` item, written by the history replay,
//! and a `round#<time>#<game>` item for each round it finished lately, written by the game. The contents are
//! JSON in `value`, so a new counter needs no change here. Requests to delete an account are here too, all under
//! `#delete`.

use std::collections::HashMap;

use aws_sdk_dynamodb::Client;
use aws_sdk_dynamodb::error::DisplayErrorContext;
use aws_sdk_dynamodb::types::{AttributeValue, Put, TransactWriteItem};
use game_core::progress::{Fact, Stats, Total};
use game_core::{GameError, Result};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub const TOTAL: &str = "total";
/// Every request to delete an account, with the account as `sk`. No account can have this name. The daily
/// job reads them (`lambda/history/layer/python/account_deletion.py`).
pub const DELETIONS: &str = "#delete";
pub const DATE: &str = "latest_processed_date";
/// How long a round is kept. The replay normally has it in the total within three days; the rest is for
/// when the replay has been failing.
const ROUND_LIFETIME_SECS: i64 = 30 * 24 * 60 * 60;

type Item = HashMap<String, AttributeValue>;

fn s(v: impl Into<String>) -> AttributeValue {
    AttributeValue::S(v.into())
}

fn failed(what: &str, e: impl std::error::Error) -> GameError {
    GameError::Infrastructure(format!("{what}: {}", DisplayErrorContext(e)))
}

fn to_json(v: &impl Serialize) -> AttributeValue {
    s(serde_json::to_string(v).expect("plain data is always JSON"))
}

fn value<T: DeserializeOwned>(item: &Item) -> Result<T> {
    let text = item.get("value").and_then(|v| v.as_s().ok());
    let text = text.ok_or_else(|| GameError::Invalid("stats: an item has no value".into()))?;
    serde_json::from_str(text).map_err(|e| GameError::Invalid(format!("stats: {e}")))
}

/// Unconditional: the key is the round's, so a repeat replaces it with the same thing.
pub fn put_round(table: &str, fact: &Fact) -> TransactWriteItem {
    let expires = chrono::Utc::now().timestamp() + ROUND_LIFETIME_SECS;
    let put = Put::builder()
        .table_name(table)
        .item("account_id", s(&fact.account_id))
        .item("sk", s(fact.sort_key()))
        .item("value", to_json(fact))
        .item("expires_at", AttributeValue::N(expires.to_string()))
        .build()
        .expect("table and item are set");
    TransactWriteItem::builder().put(put).build()
}

pub fn request_deletion(table: &str, account_id: &str) -> TransactWriteItem {
    let now = chrono::Utc::now().timestamp();
    let put = Put::builder()
        .table_name(table)
        .item("account_id", s(DELETIONS))
        .item("sk", s(account_id))
        .item("requested_at", AttributeValue::N(now.to_string()))
        .build()
        .expect("table and item are set");
    TransactWriteItem::builder().put(put).build()
}

/// Splits an account's items into its total and its rounds, which the sort key has in time order.
fn stats_from(items: &[Item]) -> Result<Stats> {
    let mut stats = Stats::default();
    for item in items {
        match item.get("sk").and_then(|v| v.as_s().ok()) {
            Some(sk) if sk == TOTAL => stats.total = Some(value(item)?),
            _ => stats.rounds.push(value(item)?),
        }
    }
    Ok(stats)
}

/// Reads straight after a write must see it, so these reads are consistent.
pub async fn get(client: &Client, table: &str, account_id: &str) -> Result<Stats> {
    let items = client
        .query()
        .table_name(table)
        .consistent_read(true)
        .key_condition_expression("account_id = :a")
        .expression_attribute_values(":a", s(account_id))
        .into_paginator()
        .items()
        .send()
        .collect::<std::result::Result<Vec<Item>, _>>()
        .await
        .map_err(|e| failed("query stats", e))?;
    stats_from(&items)
}

pub async fn get_total(client: &Client, table: &str, account_id: &str) -> Result<Option<Total>> {
    let out = client
        .get_item()
        .table_name(table)
        .key("account_id", s(account_id))
        .key("sk", s(TOTAL))
        .consistent_read(true)
        .send()
        .await
        .map_err(|e| failed("get total", e))?;
    out.item().map(value).transpose()
}

/// Saves an account's total and its date together. With `only_newer`, a total that already has that day is
/// left alone, so no day can be added twice.
pub async fn put_total(
    client: &Client,
    table: &str,
    account_id: &str,
    total: &Total,
    only_newer: bool,
) -> Result<()> {
    let mut put = client
        .put_item()
        .table_name(table)
        .item("account_id", s(account_id))
        .item("sk", s(TOTAL))
        .item(DATE, s(&total.latest_processed_date))
        .item("value", to_json(total));
    if only_newer {
        put = put
            .condition_expression(format!("attribute_not_exists({DATE}) OR {DATE} < :date"))
            .expression_attribute_values(":date", s(&total.latest_processed_date));
    }
    match put.send().await {
        Ok(_) => Ok(()),
        Err(e)
            if e.as_service_error()
                .is_some_and(|e| e.is_conditional_check_failed_exception()) =>
        {
            Ok(())
        }
        Err(e) => Err(failed("put total", e)),
    }
}

/// Every round the game saved for one day, whoever played it.
pub async fn rounds_on(client: &Client, table: &str, date: &str) -> Result<Vec<Fact>> {
    let items = client
        .scan()
        .table_name(table)
        .filter_expression("begins_with(sk, :day)")
        .expression_attribute_values(":day", s(format!("round#{date}")))
        .into_paginator()
        .items()
        .send()
        .collect::<std::result::Result<Vec<Item>, _>>()
        .await
        .map_err(|e| failed("scan stats", e))?;
    items.iter().map(value).collect()
}
