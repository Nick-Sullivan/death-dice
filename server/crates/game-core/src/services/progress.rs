//! An account's stats and achievements, for the page to show.

use serde_json::json;

use super::{Services, notify_connections, unlocks};
use crate::error::Result;
use crate::progress::Progress;

/// Sends this connection its account's counts. `account` is the one just proved by an ID token; without
/// one it's the account they're playing as. Someone who isn't logged in has no counts, and gets
/// the achievements to see what there is.
pub async fn send_progress(
    services: &Services,
    session_id: &str,
    connection_id: &str,
    account: Option<String>,
) -> Result<()> {
    let account = match account {
        Some(a) => Some(a),
        None => services.store.get_session(session_id).await?.account_id,
    };
    let logged_in = account.is_some();
    let progress = match account {
        Some(a) => services.store.get_stats(&a).await?.progress(),
        None => Progress::default(),
    };
    let data = json!({
        "counts": progress.counts,
        "achievements": unlocks::list(&progress),
        "loggedIn": logged_in,
    });
    let to = [connection_id.to_string()];
    notify_connections(services, &to, "getProgress", Some(data), None, None).await;
    Ok(())
}
