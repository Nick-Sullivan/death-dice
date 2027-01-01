//! Deleting an account. The server only takes the request: a daily job (`lambda/history`'s `delete_accounts`)
//! does it, and keeps checking for a week, because the last games take a few days to reach history.

use serde_json::json;

use super::{Services, notify_connections};
use crate::error::Result;
use crate::store::WriteOp;

/// `account` has to be the one just proved by an ID token, never the one they're playing as.
pub async fn request_deletion(
    services: &Services,
    connection_id: &str,
    account: Option<String>,
) -> Result<()> {
    let to = [connection_id.to_string()];
    let Some(account_id) = account else {
        let error = Some("You need to be logged in to delete your account.");
        notify_connections(services, &to, "deleteAccount", None, error, None).await;
        return Ok(());
    };
    let request = WriteOp::RequestDeletion { account_id };
    services.store.commit(vec![request]).await?;
    notify_connections(services, &to, "deleteAccount", Some(json!({})), None, None).await;
    Ok(())
}
