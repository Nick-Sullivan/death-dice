//! Sends messages to clients through the API Gateway management API.

use async_trait::async_trait;
use aws_sdk_apigatewaymanagement::Client;
use aws_sdk_apigatewaymanagement::primitives::Blob;
use game_core::store::ClientNotifier;
use serde_json::Value;

pub struct GatewayNotifier {
    client: Client,
}

impl GatewayNotifier {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    /// The management API endpoint for a websocket URL: `wss://...` → `https://...`.
    pub fn endpoint(gateway_url: &str) -> String {
        gateway_url.replacen("wss", "https", 1)
    }
}

#[async_trait]
impl ClientNotifier for GatewayNotifier {
    async fn send(&self, connection_ids: &[String], message: &Value) {
        let data = Blob::new(game_core::wire_json::to_string(message));
        // All at once: each post is a network round trip, and nobody should wait for the others.
        let posts = connection_ids.iter().map(|connection_id| {
            self.client
                .post_to_connection()
                .connection_id(connection_id)
                .data(data.clone())
                .send()
        });
        let results = futures::future::join_all(posts).await;
        for (connection_id, result) in connection_ids.iter().zip(results) {
            match result {
                Ok(_) => {}
                // The client has gone; it'll get the latest state when it reconnects.
                Err(e)
                    if e.as_service_error()
                        .is_some_and(|se| se.is_gone_exception()) => {}
                // The game state is already saved, so keep notifying the other players
                Err(e) => tracing::warn!(
                    "Failed to notify connection {connection_id}: {}",
                    aws_sdk_apigatewaymanagement::error::DisplayErrorContext(e)
                ),
            }
        }
    }
}
