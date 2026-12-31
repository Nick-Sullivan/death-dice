//! Bug reports: the page uploads each one (a picture, a message and its log) straight to storage, because
//! they're far bigger than a websocket message can be. All this does is hand out somewhere to put it.

use async_trait::async_trait;
use serde_json::json;

use super::{Services, notify_connections};
use crate::error::{GameError, Result};
use crate::models::public_player_id;

pub const MAX_BYTES: i64 = 8 * 1024 * 1024;

/// Where bug reports are kept.
#[async_trait]
pub trait BugReports: Send + Sync {
    /// A URL that takes one PUT of exactly this many bytes, for the next few minutes.
    async fn upload_url(&self, name: &str, bytes: i64) -> Result<String>;
}

/// Keeps none.
pub struct NoBugReports;

#[async_trait]
impl BugReports for NoBugReports {
    async fn upload_url(&self, _name: &str, _bytes: i64) -> Result<String> {
        Err(GameError::Infrastructure(
            "bug reports aren't set up".into(),
        ))
    }
}

/// Sends this connection a URL to upload its bug report to. The name says when, and which player: the same
/// id as `player` in the server's logs.
pub async fn report_bug(
    services: &Services,
    session_id: &str,
    connection_id: &str,
    bytes: i64,
) -> Result<()> {
    let to = [connection_id.to_string()];
    if !(1..=MAX_BYTES).contains(&bytes) {
        let error = Some("That report is too big to send.");
        notify_connections(services, &to, "reportBug", None, error, None).await;
        return Ok(());
    }
    let name = format!(
        "{}-{}-{}.json",
        chrono::Utc::now().format("%Y%m%dT%H%M%SZ"),
        public_player_id(session_id),
        &uuid::Uuid::new_v4().simple().to_string()[..8],
    );
    let url = services.bugs.upload_url(&name, bytes).await?;
    let data = Some(json!({"url": url}));
    notify_connections(services, &to, "reportBug", data, None, None).await;
    Ok(())
}
