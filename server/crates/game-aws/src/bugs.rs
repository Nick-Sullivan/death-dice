//! Bug reports go straight from the page to a private S3 bucket, with a signed URL.

use std::time::Duration;

use async_trait::async_trait;
use aws_sdk_s3::Client;
use aws_sdk_s3::presigning::PresigningConfig;
use game_core::services::bugs::BugReports;
use game_core::{GameError, Result};

const EXPIRES: Duration = Duration::from_secs(5 * 60);

pub struct S3BugReports {
    client: Client,
    bucket: String,
}

impl S3BugReports {
    pub fn new(client: Client, bucket: String) -> Self {
        Self { client, bucket }
    }
}

#[async_trait]
impl BugReports for S3BugReports {
    /// Signing makes no request. The length is signed too, so S3 refuses a bigger upload.
    async fn upload_url(&self, name: &str, bytes: i64) -> Result<String> {
        let failed = |e: String| GameError::Infrastructure(format!("signing a bug report: {e}"));
        let config = PresigningConfig::expires_in(EXPIRES).map_err(|e| failed(e.to_string()))?;
        let request = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(name)
            .content_length(bytes)
            .presigned(config)
            .await
            .map_err(|e| failed(e.to_string()))?;
        Ok(request.uri().to_string())
    }
}
