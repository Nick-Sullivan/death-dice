//! The game Lambda. Every route (and the disconnect-timeout SQS queue) runs this same binary.

use std::sync::Arc;

use game_aws::dynamo::DynamoStore;
use game_aws::events::EventBridgePublisher;
use game_aws::gateway::GatewayNotifier;
use game_aws::lambda::requests_from_event;
use game_core::{Config, Router, Services};
use lambda_runtime::{Error, LambdaEvent, service_fn};
use serde_json::{Value, json};

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| panic!("environment variable {key} is not set"))
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with_ansi(false)
        .without_time() // CloudWatch adds its own
        .init();

    let aws = aws_config::load_from_env().await;
    let project = env("PROJECT");
    let gateway = aws_sdk_apigatewaymanagement::config::Builder::from(&aws)
        .endpoint_url(GatewayNotifier::endpoint(&env("GATEWAY_URL")))
        .build();

    let config = Config {
        rigged_dice_enabled: std::env::var("RIGGED_DICE_ENABLED").as_deref() == Ok("true"),
        disconnect_timeout_secs: env("DISCONNECT_TIMEOUT")
            .parse()
            .expect("DISCONNECT_TIMEOUT is a number"),
    };
    let services = Services::new(
        Arc::new(DynamoStore::new(
            aws_sdk_dynamodb::Client::new(&aws),
            project.clone(),
            env("WEBSOCKET_TABLE_NAME"),
        )),
        Arc::new(GatewayNotifier::new(
            aws_sdk_apigatewaymanagement::Client::from_conf(gateway),
        )),
        Arc::new(EventBridgePublisher::new(
            aws_sdk_eventbridge::Client::new(&aws),
            project,
        )),
        config,
    );
    let router = Router::new(services);

    lambda_runtime::run(service_fn(|event: LambdaEvent<Value>| {
        let router = router.clone();
        async move {
            let mut code = 200;
            for request in requests_from_event(&event.payload)? {
                // An error fails the invocation.
                code = router.handle(request).await?.code();
            }
            Ok::<Value, Error>(json!({"statusCode": code}))
        }
    }))
    .await
}
