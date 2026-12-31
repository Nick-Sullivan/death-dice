//! In Lambda: "Transformation complete" events run the nightly job, and `{"mode": "full"}` a full replay
//! (with `"dry_run": true`, one that saves nothing).
//!
//! Anywhere else it's a dry run of the full replay, printing each account's counts as JSON:
//!
//!   history-replay <bucket, or a folder with a copy of it>

use game_core::Result;
use history_replay::archive::{Archive, FolderArchive, S3Archive};
use history_replay::job::{Report, full, last_day, nightly};
use history_replay::table::DynamoTable;
use lambda_runtime::{Error, LambdaEvent, service_fn};
use serde_json::Value;

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| panic!("environment variable {key} is not set"))
}

async fn s3(bucket: String) -> Result<S3Archive> {
    let aws = aws_config::load_from_env().await;
    S3Archive::new(aws_sdk_s3::Client::new(&aws), bucket).await
}

fn until() -> String {
    last_day(chrono::Utc::now().date_naive())
}

async fn run(event: Value) -> Result<Report> {
    let aws = aws_config::load_from_env().await;
    let archive = s3(env("BUCKET_NAME")).await?;
    let table = DynamoTable {
        client: aws_sdk_dynamodb::Client::new(&aws),
        name: env("STATS_TABLE_NAME"),
    };
    if event["mode"] != "full" {
        return nightly(&archive, &table, &until()).await;
    }
    let dry_run = event["dry_run"] == true;
    full(&archive, (!dry_run).then_some(&table as _), &until()).await
}

#[tokio::main]
async fn main() -> std::result::Result<(), Error> {
    if std::env::var("AWS_LAMBDA_RUNTIME_API").is_err() {
        let from = std::env::args()
            .nth(1)
            .ok_or("usage: history-replay <bucket or folder>")?;
        let archive: Box<dyn Archive> = if std::path::Path::new(&from).is_dir() {
            Box::new(FolderArchive(from.into()))
        } else {
            Box::new(s3(from).await?)
        };
        let report = full(archive.as_ref(), None, &until()).await?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    tracing_subscriber::fmt()
        .json()
        .flatten_event(true)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .without_time() // CloudWatch adds its own
        .init();
    lambda_runtime::run(service_fn(|event: LambdaEvent<Value>| async move {
        let report = run(event.payload)
            .await
            .map_err(|e| Error::from(e.to_string()))?;
        tracing::info!(days = ?report.days, rounds = report.rounds, "counted");
        Ok::<Value, Error>(serde_json::to_value(report)?)
    }))
    .await
}
