//! The nightly job and the full replay, on a made-up fortnight.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use async_trait::async_trait;
use game_core::progress::{Fact, GameWrite, Stats, Total};
use game_core::{GameError, Result};
use history_replay::archive::Archive;
use history_replay::job::{JOB, full, last_day, nightly};
use history_replay::table::Table;
use serde_json::json;

#[derive(Default)]
struct Files(BTreeMap<String, Vec<GameWrite>>);

#[async_trait]
impl Archive for Files {
    async fn days(&self) -> Result<Vec<String>> {
        Ok(self.0.keys().cloned().collect())
    }
    async fn day(&self, date: &str) -> Result<Vec<GameWrite>> {
        Ok(self.0.get(date).cloned().unwrap_or_default())
    }
}

#[derive(Default)]
struct Saved {
    totals: Mutex<HashMap<String, Total>>,
    rounds: Vec<Fact>,
    /// Saves left before it breaks.
    breaks_after: Mutex<Option<usize>>,
}

#[async_trait]
impl Table for Saved {
    async fn total(&self, account_id: &str) -> Result<Option<Total>> {
        Ok(self.totals.lock().unwrap().get(account_id).cloned())
    }
    async fn save(&self, account_id: &str, total: &Total, only_newer: bool) -> Result<()> {
        if let Some(left) = self.breaks_after.lock().unwrap().as_mut() {
            if *left == 0 {
                return Err(GameError::Infrastructure("broken".into()));
            }
            *left -= 1;
        }
        let mut totals = self.totals.lock().unwrap();
        let has = totals.get(account_id).map(|t| &t.latest_processed_date);
        if !only_newer || has.is_none_or(|d| *d < total.latest_processed_date) {
            totals.insert(account_id.into(), total.clone());
        }
        Ok(())
    }
    async fn rounds_on(&self, date: &str) -> Result<Vec<Fact>> {
        let on = self.rounds.iter().filter(|f| f.date() == date);
        Ok(on.cloned().collect())
    }
}

impl Saved {
    fn totals(&self) -> BTreeMap<String, Total> {
        self.totals.lock().unwrap().clone().into_iter().collect()
    }
    fn rounds_played(&self, account: &str) -> i64 {
        self.totals.lock().unwrap()[account]
            .progress
            .get("rounds_played")
    }
}

/// Joe beats Pete every time.
fn write(at: &str, game: &str, finished: bool, wins: i64) -> GameWrite {
    let outcome = |o: &str| {
        if finished {
            o.to_string()
        } else {
            String::new()
        }
    };
    let seat = |name: &str, wins: i64, o: &str| {
        json!({"id": name, "account_id": name, "finished": finished, "win_counter": wins,
               "outcome": outcome(o), "rolls": []})
    };
    serde_json::from_value(json!({
        "id": game, "modified_at": at, "version": 1, "round_finished": finished,
        "players": [seat("joe", wins, "WINNER"), seat("pete", 0, "SIP_DRINK")],
    }))
    .unwrap()
}

const DAYS: i64 = 14;
fn day(n: i64) -> String {
    format!("2026-12-{n:02}")
}

/// One round in the middle of each day, and one across each midnight.
fn fortnight() -> Files {
    let mut files = Files::default();
    let mut add = |d: i64, time: &str, game: &str, finished, wins| {
        if d <= DAYS {
            let w = write(&format!("{} {time}", day(d)), game, finished, wins);
            files.0.entry(day(d)).or_default().push(w);
        }
    };
    for d in 1..=DAYS {
        add(d, "10:00:00.000001", "NOON", false, d - 1);
        add(d, "10:01:00.000001", "NOON", true, d);
        add(d, "23:59:00.000001", "LATE", false, d - 1);
        add(d + 1, "00:01:00.000001", "LATE", true, d);
    }
    files
}

#[tokio::test]
async fn nightly_from_any_day_ends_up_where_a_full_replay_does() {
    let files = fortnight();
    let whole = Saved::default();
    full(&files, Some(&whole), &day(DAYS)).await.unwrap();
    assert_eq!(whole.rounds_played("joe"), 2 * DAYS - 1);
    for start in 1..DAYS {
        let saved = Saved::default();
        full(&files, Some(&saved), &day(start)).await.unwrap();
        for until in start + 1..=DAYS {
            nightly(&files, &saved, &day(until)).await.unwrap();
        }
        assert_eq!(saved.totals(), whole.totals(), "from day {start}");
    }
}

#[tokio::test]
async fn missed_nights_are_caught_up_and_a_day_is_never_added_twice() {
    let files = fortnight();
    let saved = Saved::default();
    full(&files, Some(&saved), &day(3)).await.unwrap();
    let report = nightly(&files, &saved, &day(7)).await.unwrap();
    assert_eq!(report.days, [day(4), day(5), day(6), day(7)]);
    assert_eq!(saved.rounds_played("pete"), 13);
    let again = nightly(&files, &saved, &day(7)).await.unwrap();
    assert!(again.days.is_empty());
    // The job forgot how far it got, but the totals know
    let job = Total {
        latest_processed_date: day(3),
        ..Total::default()
    };
    saved.save(JOB, &job, false).await.unwrap();
    nightly(&files, &saved, &day(7)).await.unwrap();
    assert_eq!(saved.rounds_played("pete"), 13);
}

#[tokio::test]
async fn a_run_that_breaks_anywhere_is_finished_by_the_next() {
    let files = fortnight();
    let whole = Saved::default();
    full(&files, Some(&whole), &day(6)).await.unwrap();
    for saves in 0..9 {
        let saved = Saved::default();
        full(&files, Some(&saved), &day(3)).await.unwrap();
        *saved.breaks_after.lock().unwrap() = Some(saves);
        assert!(nightly(&files, &saved, &day(6)).await.is_err(), "{saves}");
        *saved.breaks_after.lock().unwrap() = None;
        nightly(&files, &saved, &day(6)).await.unwrap();
        assert_eq!(saved.totals(), whole.totals(), "broke after {saves}");
    }
}

#[tokio::test]
async fn a_day_without_files_is_passed_over() {
    let mut files = fortnight();
    files.0.remove(&day(5));
    let saved = Saved::default();
    full(&files, Some(&saved), &day(4)).await.unwrap();
    let report = nightly(&files, &saved, &day(6)).await.unwrap();
    assert_eq!(report.days, [day(5), day(6)]);
    assert_eq!(saved.totals()[JOB].latest_processed_date, day(6));
}

#[tokio::test]
async fn nightly_does_nothing_before_the_first_full_replay() {
    let saved = Saved::default();
    let report = nightly(&fortnight(), &saved, &day(7)).await.unwrap();
    assert!(report.days.is_empty() && saved.totals().is_empty());
}

#[tokio::test]
async fn a_dry_run_counts_and_saves_nothing() {
    let report = full(&fortnight(), None, &day(2)).await.unwrap();
    assert_eq!(report.counts["joe"]["rounds_played"], 3);
}

#[tokio::test]
async fn progress_is_the_same_before_and_after_a_job_runs_mid_game() {
    let files = fortnight();
    let live = Saved::default();
    full(&files, Some(&live), &day(DAYS)).await.unwrap();
    let all = live.totals()["joe"].progress.clone();

    // Joe's own rows, as the game saved them
    let mut replay = game_core::progress::replay::Replay::default();
    let rounds: Vec<Fact> = files
        .0
        .values()
        .flat_map(|w| replay.day(w.clone()))
        .filter(|f| f.account_id == "joe")
        .collect();
    let saved = Saved::default();
    full(&files, Some(&saved), &day(5)).await.unwrap();
    for until in 5..=12 {
        nightly(&files, &saved, &day(until)).await.unwrap();
        let stats = Stats {
            total: saved.totals().get("joe").cloned(),
            rounds: rounds.clone(),
        };
        assert_eq!(stats.progress(), all, "after the night of day {until}");
    }
}

#[tokio::test]
async fn rounds_that_history_or_the_game_lost_are_reported() {
    let files = fortnight();
    let mut replay = game_core::progress::replay::Replay::default();
    replay.day(files.0[&day(3)].clone());
    let mut rounds = replay.day(files.0[&day(4)].clone());
    let saved = |rounds: Vec<Fact>| Saved {
        rounds,
        ..Saved::default()
    };
    let good = saved(rounds.clone());
    full(&files, Some(&good), &day(3)).await.unwrap();
    let report = nightly(&files, &good, &day(4)).await.unwrap();
    assert!(report.mismatches.is_empty());

    let dropped = rounds.pop().unwrap();
    let mut extra = rounds[0].clone();
    extra.game_id = "GONE".into();
    rounds.push(extra.clone());
    let bad = saved(rounds);
    full(&files, Some(&bad), &day(3)).await.unwrap();
    let report = nightly(&files, &bad, &day(4)).await.unwrap();
    assert!(report.mismatches[&dropped.account_id].contains(&dropped.sort_key()));
    assert!(report.mismatches[&extra.account_id].contains(&extra.sort_key()));
}

#[test]
fn it_stops_two_days_ago() {
    assert_eq!(last_day("2027-01-01".parse().unwrap()), "2026-12-30");
}
