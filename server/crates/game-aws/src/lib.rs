//! AWS implementations of the game's interfaces, and the Lambda event adapter.
//!
//! - `dynamo::DynamoStore`: games and sessions in the `PROJECT` table, connections in `WEBSOCKET_TABLE_NAME`.
//! - `gateway::GatewayNotifier`: API Gateway `post_to_connection`.
//! - `events::EventBridgePublisher`: EventBridge `PutEvents` on the default bus.
//! - `lambda::requests_from_event`: API Gateway websocket and SQS events → `Request`s.

pub mod account;
pub mod attr;
pub mod dynamo;
pub mod events;
pub mod gateway;
pub mod lambda;
