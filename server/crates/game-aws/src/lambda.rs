//! Turns Lambda events into router requests. One binary serves every route: API Gateway websocket
//! events carry their route key, and SQS events (the delayed disconnect queue) carry a session id.

use game_core::{GameError, Request, Result};
use serde_json::Value;

pub fn requests_from_event(event: &Value) -> Result<Vec<Request>> {
    if let Some(records) = event.get("Records").and_then(Value::as_array) {
        // EventBridge "Disconnected" events, delayed by the SQS queue.
        return records
            .iter()
            .map(|record| {
                let body = record
                    .get("body")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("SQS record without a body"))?;
                let message: Value = serde_json::from_str(body)
                    .map_err(|e| bad(&format!("SQS body isn't JSON: {e}")))?;
                tracing::info!(%message);
                let session_id = message["detail"]["session_id"]
                    .as_str()
                    .ok_or_else(|| bad("no detail.session_id"))?;
                Ok(Request::session_timeout(session_id))
            })
            .collect();
    }

    let context = event
        .get("requestContext")
        .ok_or_else(|| bad("not a websocket or SQS event"))?;
    let route = context
        .get("routeKey")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("no routeKey"))?;
    let connection_id = context
        .get("connectionId")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("no connectionId"))?;
    let body = event
        .get("body")
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(vec![Request::Websocket {
        route: route.to_string(),
        connection_id: connection_id.to_string(),
        body,
    }])
}

fn bad(why: &str) -> GameError {
    GameError::BadRequest(why.to_string())
}
