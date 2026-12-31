//! Where totals are saved.

use async_trait::async_trait;
use game_aws::stats;
use game_core::Result;
use game_core::progress::{Fact, Total};

#[async_trait]
pub trait Table: Send + Sync {
    async fn total(&self, account_id: &str) -> Result<Option<Total>>;
    /// With `only_newer`, does nothing if the saved total already has that day.
    async fn save(&self, account_id: &str, total: &Total, only_newer: bool) -> Result<()>;
    /// The rounds the game saved that day.
    async fn rounds_on(&self, date: &str) -> Result<Vec<Fact>>;
}

pub struct DynamoTable {
    pub client: aws_sdk_dynamodb::Client,
    pub name: String,
}

#[async_trait]
impl Table for DynamoTable {
    async fn total(&self, account_id: &str) -> Result<Option<Total>> {
        stats::get_total(&self.client, &self.name, account_id).await
    }
    async fn save(&self, account_id: &str, total: &Total, only_newer: bool) -> Result<()> {
        stats::put_total(&self.client, &self.name, account_id, total, only_newer).await
    }
    async fn rounds_on(&self, date: &str) -> Result<Vec<Fact>> {
        stats::rounds_on(&self.client, &self.name, date).await
    }
}
