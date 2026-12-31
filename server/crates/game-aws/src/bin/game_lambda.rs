//! The game Lambda. Every route (and the disconnect-timeout SQS queue) runs this same binary.

use std::sync::Arc;

use game_aws::account::CognitoVerifier;
use game_aws::bugs::S3BugReports;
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
    // One JSON object per line, fields at the top level, so CloudWatch Logs Insights can query
    // them directly (e.g. `stats pct(total_ms, 95) by route`). The function's log format is JSON.
    tracing_subscriber::fmt()
        .json()
        .flatten_event(true)
        .with_current_span(false)
        .with_span_list(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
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
    let mut services = Services::new(
        Arc::new(DynamoStore::new(
            aws_sdk_dynamodb::Client::new(&aws),
            project.clone(),
            env("WEBSOCKET_TABLE_NAME"),
            env("STATS_TABLE_NAME"),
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
    services.accounts = Arc::new(
        CognitoVerifier::new(
            &env("COGNITO_JWKS"),
            &env("COGNITO_USER_POOL_ID"),
            &env("COGNITO_CLIENT_ID"),
        )
        .expect("the COGNITO_* variables describe the user pool"),
    );
    services.bugs = Arc::new(S3BugReports::new(
        aws_sdk_s3::Client::new(&aws),
        env("BUG_REPORTS_BUCKET"),
    ));
    let router = Router::new(services);

    lambda_runtime::run(service_fn(|event: LambdaEvent<Value>| {
        let router = router.clone();
        async move {
            let mut code = 200;
            for request in requests_from_event(&event.payload)? {
                // An error fails the invocation. Its message (never the debug form, which could hold
                // a session id) is what the runtime logs; the router has already logged the request.
                code = router
                    .handle(request)
                    .await
                    .map_err(|e| Error::from(e.to_string()))?
                    .code();
            }
            Ok::<Value, Error>(json!({"statusCode": code}))
        }
    }))
    .await
}
