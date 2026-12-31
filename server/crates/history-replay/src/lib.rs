//! Counts the game history in S3 into each account's `total` in the stats table.
//!
//! - `job`: the two ways to run it, nightly and full.
//! - `archive`: where history is read from (S3, or a folder).
//! - `table`: where totals are saved (DynamoDB).
//! - `file`: one Parquet file → the game versions in it.

pub mod archive;
pub mod file;
pub mod job;
pub mod table;
