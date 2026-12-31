//! The two ways to run it.
//!
//! - `nightly` adds each day it hasn't done yet to the saved totals.
//! - `full` counts all of history again from nothing: at launch, for an achievement that needs past games,
//!   or to repair the totals.
//!
//! Both stop two days ago, when that day's history has surely arrived. The game's own rows cover the
//! rest, so neither cares whether anyone is playing.

use std::collections::BTreeMap;

use chrono::{Days, NaiveDate};
use futures::{StreamExt, TryStreamExt, stream};
use game_core::progress::replay::{Replay, count};
use game_core::progress::{Fact, Progress, Total};
use game_core::{GameError, Result};
use serde::Serialize;

use crate::archive::Archive;
use crate::table::Table;

/// The total whose date says how far the job itself has got. No account can have this name.
pub const JOB: &str = "#job";
/// Days read ahead of the one being counted.
const READ_AHEAD: usize = 16;

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Report {
    /// The days counted.
    pub days: Vec<String>,
    pub rounds: usize,
    /// Rounds that the game and history disagree about, by account.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub mismatches: BTreeMap<String, Vec<String>>,
    /// Each account's counts, from a full replay.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub counts: BTreeMap<String, BTreeMap<String, i64>>,
}

/// The last day whose history has surely arrived.
pub fn last_day(today: NaiveDate) -> String {
    (today - Days::new(2)).to_string()
}

fn after(day: &str, n: i64) -> Result<String> {
    let date: NaiveDate = day
        .parse()
        .map_err(|e| GameError::Invalid(format!("'{day}' isn't a day: {e}")))?;
    Ok((date + chrono::Duration::days(n)).to_string())
}

/// Counts everything up to and including `until`. Only looks if there's no table to save to.
pub async fn full(archive: &dyn Archive, table: Option<&dyn Table>, until: &str) -> Result<Report> {
    let mut days = archive.days().await?;
    days.retain(|d| d.as_str() <= until);
    let mut report = Report::default();
    let mut replay = Replay::default();
    let mut progress: BTreeMap<String, Progress> = BTreeMap::new();
    let mut reads = stream::iter(days)
        .map(|day| async move { Ok::<_, GameError>((archive.day(&day).await?, day)) })
        .buffered(READ_AHEAD);
    while let Some((writes, day)) = reads.try_next().await? {
        let facts = replay.day(writes);
        count(&mut progress, &facts);
        report.rounds += facts.len();
        report.days.push(day);
    }
    if let Some(table) = table {
        for (account, progress) in &progress {
            let total = Total {
                latest_processed_date: until.to_string(),
                progress: progress.clone(),
            };
            table.save(account, &total, false).await?;
        }
        table.save(JOB, &done(until), false).await?;
    }
    report.counts = progress.into_iter().map(|(a, p)| (a, p.counts)).collect();
    Ok(report)
}

fn done(day: &str) -> Total {
    Total {
        latest_processed_date: day.to_string(),
        progress: Progress::default(),
    }
}

/// Adds the days since the last run, up to and including `until`. Stopping halfway is safe: an account
/// that already has a day skips it next time.
pub async fn nightly(archive: &dyn Archive, table: &dyn Table, until: &str) -> Result<Report> {
    let mut report = Report::default();
    let Some(job) = table.total(JOB).await? else {
        // Totals that began today would never get the days before
        tracing::warn!("no totals yet: run a full replay first");
        return Ok(report);
    };
    let mut day = after(&job.latest_processed_date, 1)?;
    if day.as_str() > until {
        return Ok(report);
    }
    let mut replay = Replay::default();
    replay.day(archive.day(&job.latest_processed_date).await?); // for rounds that crossed midnight
    while day.as_str() <= until {
        let facts = replay.day(archive.day(&day).await?);
        add_day(table, &day, &facts).await?;
        table.save(JOB, &done(&day), true).await?;
        let live = table.rounds_on(&day).await?;
        for (account, rounds) in mismatches(&facts, &live) {
            tracing::warn!(account, day, ?rounds, "the game and its history disagree");
            report.mismatches.entry(account).or_default().extend(rounds);
        }
        report.rounds += facts.len();
        let next = after(&day, 1)?;
        report.days.push(std::mem::replace(&mut day, next));
    }
    Ok(report)
}

async fn add_day(table: &dyn Table, day: &str, facts: &[Fact]) -> Result<()> {
    let mut by_account: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
    for f in facts {
        by_account.entry(&f.account_id).or_default().push(f);
    }
    for (account, facts) in by_account {
        let mut total = table.total(account).await?.unwrap_or_default();
        if total.latest_processed_date.as_str() >= day {
            continue;
        }
        for f in facts {
            total.progress.apply(f);
        }
        total.latest_processed_date = day.to_string();
        table.save(account, &total, true).await?;
    }
    Ok(())
}

/// Rounds in only one of the two, or different in each, by account.
fn mismatches(history: &[Fact], live: &[Fact]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let missing = |from: &[Fact], f: &Fact| !from.contains(f);
    let lost = live.iter().filter(|f| missing(history, f));
    for f in lost.chain(history.iter().filter(|f| missing(live, f))) {
        let rounds = out.entry(f.account_id.clone()).or_default();
        if !rounds.contains(&f.sort_key()) {
            rounds.push(f.sort_key());
        }
    }
    out
}
