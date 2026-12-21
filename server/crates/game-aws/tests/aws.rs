//! The AWS adapter: DynamoDB requests and their conditions, attribute
//! conversion, Lambda event mapping, and message/event formatting.

use aws_sdk_dynamodb::types::{AttributeValue, TransactWriteItem};
use game_aws::attr::{from_sdk, item_from_sdk, item_to_sdk};
use game_aws::dynamo::{is_valid_game_id, transact_item};
use game_aws::events::entry;
use game_aws::gateway::GatewayNotifier;
use game_aws::lambda::requests_from_event;
use game_core::Request;
use game_core::attr::Item;
use game_core::models::{GameState, SessionItem, WebsocketConnectionItem};
use game_core::store::Transaction;
use serde_json::{Value, json};

const TABLE: &str = "MockTable";
const WS_TABLE: &str = "MockWebsocketTable";

fn fixture_items(kind: &str) -> Vec<Item> {
    let path = format!(
        "{}/../game-core/tests/fixtures/items.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    all[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| serde_json::from_value(c["item"].clone()).unwrap())
        .collect()
}

fn game() -> GameState {
    GameState::from_item(&fixture_items("games")[1]).unwrap()
}

fn session() -> SessionItem {
    SessionItem::from_item(&fixture_items("sessions")[1]).unwrap()
}

fn connection() -> WebsocketConnectionItem {
    WebsocketConnectionItem::from_item(&fixture_items("connections")[1]).unwrap()
}

/// (table, condition, :v) of a transaction item
fn summary(item: &TransactWriteItem) -> (String, String, Option<String>) {
    if let Some(p) = item.put() {
        let v = p
            .expression_attribute_values()
            .and_then(|m| m.get(":v"))
            .map(|v| v.as_n().unwrap().clone());
        return (
            p.table_name().to_string(),
            p.condition_expression().unwrap().to_string(),
            v,
        );
    }
    let d = item.delete().unwrap();
    let v = d
        .expression_attribute_values()
        .and_then(|m| m.get(":v"))
        .map(|v| v.as_n().unwrap().clone());
    (
        d.table_name().to_string(),
        d.condition_expression().unwrap().to_string(),
        v,
    )
}

fn only_op(tx: &Transaction) -> TransactWriteItem {
    assert_eq!(tx.ops.len(), 1);
    transact_item(&tx.ops[0], TABLE, WS_TABLE)
}

#[test]
fn game_writes_are_versioned_conditional_requests() {
    let mut g = game();
    g.version = 2;

    let mut tx = Transaction::new();
    tx.create_game(&mut g);
    assert_eq!(g.version, 0);
    let item = only_op(&tx);
    assert_eq!(
        summary(&item),
        (TABLE.into(), "attribute_not_exists(id)".into(), None)
    );
    assert_eq!(
        item_from_sdk(item.put().unwrap().item()).unwrap(),
        g.to_item()
    );

    g.version = 2;
    let mut tx = Transaction::new();
    tx.put_game(&mut g);
    assert_eq!(g.version, 3, "set bumps the version");
    assert_eq!(
        summary(&only_op(&tx)),
        (
            TABLE.into(),
            "attribute_exists(id) AND version = :v".into(),
            Some("2".into())
        )
    );

    g.version = 2;
    let mut tx = Transaction::new();
    tx.delete_game(&g);
    let item = only_op(&tx);
    assert_eq!(
        summary(&item),
        (
            TABLE.into(),
            "attribute_exists(id) AND version = :v".into(),
            Some("2".into())
        )
    );
    assert_eq!(
        item.delete().unwrap().key().get("id"),
        Some(&AttributeValue::S(g.id.clone()))
    );
}

#[test]
fn session_writes_are_versioned_conditional_requests() {
    let mut s = session();
    let mut tx = Transaction::new();
    tx.create_session(&mut s);
    assert_eq!(
        summary(&only_op(&tx)),
        (TABLE.into(), "attribute_not_exists(id)".into(), None)
    );

    s.version = 2;
    let mut tx = Transaction::new();
    tx.put_session(&mut s);
    assert_eq!(
        summary(&only_op(&tx)),
        (
            TABLE.into(),
            "attribute_exists(id) AND version = :v".into(),
            Some("2".into())
        )
    );

    s.version = 2;
    let mut tx = Transaction::new();
    tx.delete_session(&s);
    assert_eq!(
        summary(&only_op(&tx)),
        (
            TABLE.into(),
            "attribute_exists(id) AND version = :v".into(),
            Some("2".into())
        )
    );
}

#[test]
fn connection_writes_are_conditional_requests() {
    let mut c = connection();
    let mut tx = Transaction::new();
    tx.create_connection(&mut c);
    assert_eq!(
        summary(&only_op(&tx)),
        (WS_TABLE.into(), "attribute_not_exists(id)".into(), None)
    );

    c.version = 2;
    let mut tx = Transaction::new();
    tx.put_connection(&mut c);
    assert_eq!(
        summary(&only_op(&tx)),
        (
            WS_TABLE.into(),
            "attribute_exists(connection_id) AND version = :v".into(),
            Some("2".into())
        )
    );

    c.version = 2;
    let mut tx = Transaction::new();
    tx.delete_connection(&c);
    let item = only_op(&tx);
    assert_eq!(
        summary(&item),
        (
            WS_TABLE.into(),
            "attribute_exists(connection_id) AND version = :v".into(),
            Some("2".into())
        )
    );
    assert_eq!(
        item.delete().unwrap().key().get("connection_id"),
        Some(&AttributeValue::S(c.connection_id.clone()))
    );
}

#[test]
fn stored_items_survive_the_sdk_conversion() {
    for kind in ["games", "sessions", "connections"] {
        for item in fixture_items(kind) {
            assert_eq!(item_from_sdk(&item_to_sdk(&item)).unwrap(), item);
        }
    }
    assert!(from_sdk(&AttributeValue::Ss(vec!["x".into()])).is_err());
}

#[test]
fn game_codes_are_four_characters() {
    assert!(is_valid_game_id("ABCD"));
    assert!(!is_valid_game_id("badGameId"));
    assert!(!is_valid_game_id(""));
}

#[test]
fn websocket_events_become_requests() {
    let event = json!({
        "requestContext": {"routeKey": "rollDice", "connectionId": "abc=", "eventType": "MESSAGE"},
        "body": "{\"action\":\"rollDice\",\"data\":{}}",
        "isBase64Encoded": false
    });
    assert_eq!(
        requests_from_event(&event).unwrap(),
        vec![Request::Websocket {
            route: "rollDice".into(),
            connection_id: "abc=".into(),
            body: Some("{\"action\":\"rollDice\",\"data\":{}}".into()),
        }]
    );

    let connect =
        json!({"requestContext": {"routeKey": "$connect", "connectionId": "abc="}, "headers": {}});
    assert_eq!(
        requests_from_event(&connect).unwrap(),
        vec![Request::connect("abc=")]
    );
}

#[test]
fn sqs_events_become_session_timeouts() {
    let detail = json!({
        "source": "death-dice-stage.Websocket",
        "detail-type": "Disconnected",
        "detail": {"connection_id": "abc=", "session_id": "5650893e-6bd8-45ad-baab-041f5e9c81c6"}
    });
    let event = json!({"Records": [{"messageId": "1", "body": detail.to_string(), "eventSource": "aws:sqs"}]});
    assert_eq!(
        requests_from_event(&event).unwrap(),
        vec![Request::session_timeout(
            "5650893e-6bd8-45ad-baab-041f5e9c81c6"
        )]
    );
}

#[test]
fn unknown_events_are_errors() {
    assert!(requests_from_event(&json!({"hello": "world"})).is_err());
    assert!(requests_from_event(&json!({"Records": [{"body": "not json"}]})).is_err());
}

#[test]
fn the_management_endpoint_is_https() {
    assert_eq!(
        GatewayNotifier::endpoint(
            "wss://abc123.execute-api.ap-southeast-2.amazonaws.com/production"
        ),
        "https://abc123.execute-api.ap-southeast-2.amazonaws.com/production"
    );
}

#[test]
fn events_use_the_project_source_and_wire_json_detail() {
    let e = entry(
        "death-dice-stage",
        "GameCreated",
        "Game created",
        &json!({"game_id": "ABCD"}),
    );
    assert_eq!(e.source(), Some("death-dice-stage.GameCreated"));
    assert_eq!(e.detail_type(), Some("Game created"));
    assert_eq!(e.detail(), Some(r#"{"game_id": "ABCD"}"#));
    assert_eq!(e.resources(), &[] as &[String]);
}
