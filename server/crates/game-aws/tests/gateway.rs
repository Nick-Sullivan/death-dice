//! Posting to clients: every connection gets its message even when some have gone or fail.

use aws_sdk_apigatewaymanagement::Client;
use aws_sdk_apigatewaymanagement::operation::post_to_connection::{
    PostToConnectionError, PostToConnectionOutput,
};
use aws_sdk_apigatewaymanagement::types::error::{ForbiddenException, GoneException};
use aws_smithy_mocks::{RuleMode, mock, mock_client};
use game_aws::gateway::GatewayNotifier;
use game_core::store::ClientNotifier;
use serde_json::json;

#[tokio::test]
async fn every_connection_is_posted_to_even_when_some_fail() {
    let fine = mock!(Client::post_to_connection)
        .match_requests(|r| r.connection_id() == Some("fine"))
        .then_output(|| PostToConnectionOutput::builder().build());
    let gone = mock!(Client::post_to_connection)
        .match_requests(|r| r.connection_id() == Some("gone"))
        .then_error(|| PostToConnectionError::GoneException(GoneException::builder().build()));
    let broken = mock!(Client::post_to_connection)
        .match_requests(|r| r.connection_id() == Some("broken"))
        .then_error(|| {
            PostToConnectionError::ForbiddenException(ForbiddenException::builder().build())
        });
    let client = mock_client!(
        aws_sdk_apigatewaymanagement,
        RuleMode::MatchAny,
        [&fine, &gone, &broken]
    );

    let ids = ["gone", "broken", "fine"].map(String::from);
    GatewayNotifier::new(client)
        .send(&ids, &json!({"action": "gameState"}))
        .await;

    assert_eq!(fine.num_calls(), 1);
    assert_eq!(gone.num_calls(), 1);
    assert_eq!(broken.num_calls(), 1);
}
