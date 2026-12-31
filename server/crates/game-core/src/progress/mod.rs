//! What each account has done: stats, and the counters achievements are earned from.
//!
//! A finished round becomes one `Fact` per account (`facts`), and `Progress::apply` counts it (`count`).
//! The game server counts rounds live from the rows it saves; the history replay (`replay`) counts them
//! from S3. Both go through this code, so they can't come to different answers.
//! `achievements` are worked out from the counts.

pub mod achievements;
pub mod count;
pub mod facts;
pub mod replay;

pub use count::{Progress, Stats, Total};
pub use facts::{Fact, GameWrite, round_facts};
