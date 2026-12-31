//! Where history is read from: `data/table=Game/date_id=YYYY-MM-DD/*.parquet`, in S3 or a folder.

use std::collections::BTreeMap;
use std::path::PathBuf;

use async_trait::async_trait;
use bytes::Bytes;
use game_core::progress::GameWrite;
use game_core::{GameError, Result};

use crate::file::game_writes;

const GAMES: &str = "data/table=Game/";

#[async_trait]
pub trait Archive: Send + Sync {
    /// The days there are files for, in order.
    async fn days(&self) -> Result<Vec<String>>;
    /// Everything written to games that day. Nothing, for a day without files.
    async fn day(&self, date: &str) -> Result<Vec<GameWrite>>;
}

fn failed(what: &str, e: impl std::fmt::Debug) -> GameError {
    GameError::Infrastructure(format!("{what}: {e:?}"))
}

pub struct S3Archive {
    client: aws_sdk_s3::Client,
    bucket: String,
    /// Each day's files.
    files: BTreeMap<String, Vec<String>>,
}

impl S3Archive {
    /// Lists the bucket once, up front.
    pub async fn new(client: aws_sdk_s3::Client, bucket: String) -> Result<Self> {
        let mut files: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut pages = client
            .list_objects_v2()
            .bucket(&bucket)
            .prefix(GAMES)
            .into_paginator()
            .send();
        while let Some(page) = pages.next().await {
            for object in page.map_err(|e| failed("list history", e))?.contents() {
                let key = object.key().unwrap_or_default();
                let date = key
                    .strip_prefix(GAMES)
                    .and_then(|k| k.strip_prefix("date_id="))
                    .and_then(|k| k.split_once('/'));
                if let Some((date, name)) = date
                    && name.ends_with(".parquet")
                {
                    files.entry(date.into()).or_default().push(key.into());
                }
            }
        }
        Ok(Self {
            client,
            bucket,
            files,
        })
    }

    async fn read(&self, key: &str) -> Result<Bytes> {
        let object = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|e| failed(key, e))?;
        let body = object.body.collect().await.map_err(|e| failed(key, e))?;
        Ok(body.into_bytes())
    }
}

#[async_trait]
impl Archive for S3Archive {
    async fn days(&self) -> Result<Vec<String>> {
        Ok(self.files.keys().cloned().collect())
    }

    async fn day(&self, date: &str) -> Result<Vec<GameWrite>> {
        let mut writes = vec![];
        for key in self.files.get(date).into_iter().flatten() {
            let rows = game_writes(self.read(key).await?);
            writes.extend(rows.map_err(|e| GameError::Invalid(format!("{key}: {e}")))?);
        }
        Ok(writes)
    }
}

/// A copy of the bucket on disk.
pub struct FolderArchive(pub PathBuf);

#[async_trait]
impl Archive for FolderArchive {
    async fn days(&self) -> Result<Vec<String>> {
        let entries =
            std::fs::read_dir(self.0.join(GAMES)).map_err(|e| failed("read the folder", e))?;
        let mut days: Vec<String> = entries
            .filter_map(|e| {
                let name = e.ok()?.file_name().into_string().ok()?;
                name.strip_prefix("date_id=").map(str::to_string)
            })
            .collect();
        days.sort();
        Ok(days)
    }

    async fn day(&self, date: &str) -> Result<Vec<GameWrite>> {
        let folder = self.0.join(GAMES).join(format!("date_id={date}"));
        if !folder.exists() {
            return Ok(vec![]);
        }
        let mut writes = vec![];
        for entry in std::fs::read_dir(folder).map_err(|e| failed(date, e))? {
            let path = entry.map_err(|e| failed(date, e))?.path();
            if path.extension().is_some_and(|e| e == "parquet") {
                let file = std::fs::read(&path).map_err(|e| failed(date, e))?;
                writes.extend(game_writes(file.into())?);
            }
        }
        Ok(writes)
    }
}
