//! Publishes events to the default EventBridge bus, as `<project>.<source>`.

use async_trait::async_trait;
use aws_sdk_eventbridge::Client;
use aws_sdk_eventbridge::types::PutEventsRequestEntry;
use game_core::store::EventPublisher;
use game_core::{GameError, Result};
use serde_json::Value;

pub struct EventBridgePublisher {
    client: Client,
    project: String,
}

impl EventBridgePublisher {
    pub fn new(client: Client, project: String) -> Self {
        Self { client, project }
    }
}

pub fn entry(
    project: &str,
    source: &str,
    detail_type: &str,
    detail: &Value,
) -> PutEventsRequestEntry {
    PutEventsRequestEntry::builder()
        .source(format!("{project}.{source}"))
        .detail_type(detail_type)
        .detail(game_core::wire_json::to_string(detail))
        .set_resources(Some(vec![]))
        .build()
}

#[async_trait]
impl EventPublisher for EventBridgePublisher {
    async fn publish(&self, source: &str, detail_type: &str, detail: Value) -> Result<()> {
        let out = self
            .client
            .put_events()
            .entries(entry(&self.project, source, detail_type, &detail))
            .send()
            .await
            .map_err(|e| {
                GameError::Infrastructure(format!(
                    "put_events: {}",
                    aws_sdk_eventbridge::error::DisplayErrorContext(e)
                ))
            })?;
        if out.failed_entry_count() > 0 {
            tracing::warn!(
                "event {source}/{detail_type} was not accepted: {:?}",
                out.entries()
            );
        }
        Ok(())
    }
}
