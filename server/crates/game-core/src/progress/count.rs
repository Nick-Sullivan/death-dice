//! Counting facts into stats and achievement counters.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::facts::{Fact, Played};

/// The death dice, smallest first: `highest_death_die` is a position in here, from 1.
const DEATH_DICE: [&str; 7] = ["D4", "D6", "D8", "D10", "D12", "D20", "D10Percentile"];

/// Everything counted for one account. The runs are kept too, so counting can stop on one day and carry
/// on from the next.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub counts: BTreeMap<String, i64>,
    /// Rounds won in a row, counting only rounds that count.
    win_run: i64,
    /// Perfect throws in a row.
    perfect_run: i64,
    /// The games played on `games_date`: each counts once a day.
    games: Vec<String>,
    games_date: String,
}

impl Progress {
    pub fn get(&self, key: &str) -> i64 {
        self.counts.get(key).copied().unwrap_or(0)
    }
    fn add(&mut self, key: &str, n: i64) {
        if n != 0 {
            *self.counts.entry(key.to_string()).or_default() += n;
        }
    }
    fn count_if(&mut self, happened: bool, key: &str) {
        self.add(key, i64::from(happened));
    }
    fn at_least(&mut self, key: &str, n: i64) {
        if n > self.get(key) {
            self.counts.insert(key.to_string(), n);
        }
    }

    /// Counts one round. Facts must arrive in time order, each once.
    pub fn apply(&mut self, fact: &Fact) {
        let Some(p) = &fact.played else {
            self.add("rounds_spectated", 1);
            return;
        };
        if self.games_date != fact.date() {
            self.games_date = fact.date().to_string();
            self.games.clear();
        }
        if !self.games.contains(&fact.game_id) {
            self.games.push(fact.game_id.clone());
            self.add("games_played", 1);
        }
        self.add("rounds_played", 1);
        self.add(&format!("outcome_{}", p.outcome.to_lowercase()), 1);
        self.add("dice_rolled", p.throws.len() as i64);
        self.wins(p);
        self.dice(p);
        self.perfects(p);
    }

    fn wins(&mut self, p: &Played) {
        // Never longer than the game's own streak, which starts again when you join a game
        self.win_run = (self.win_run + i64::from(p.won)).min(p.win_counter);
        if !p.won {
            return;
        }
        let run = self.win_run;
        self.at_least("best_streak", run);
        for n in [3, 5, 8, 10, 20] {
            self.count_if(run == n, &format!("streak_{n}"));
        }
        self.count_if(run == 11, "held_d12"); // 11 wins in a row brings out the d12 death die
        self.count_if(run == 15, "held_percentile");
    }

    fn dice(&mut self, p: &Played) {
        let normal = |t: &super::facts::Throw| -> Vec<i64> {
            let own = t.dice.iter().filter(|d| !d.is_death_dice);
            own.map(|d| d.value).collect()
        };
        let first = p.throws.first().map(normal).unwrap_or_default();
        self.count_if(first.iter().filter(|v| **v == 1).count() >= 2, "snake_eyes");
        let all: Vec<i64> = p.throws.iter().flat_map(normal).collect();
        let four = (2..=6).any(|v| all.iter().filter(|x| **x == v).count() >= 4);
        self.count_if(four, "four_of_a_kind");

        let dice = || p.throws.iter().flat_map(|t| &t.dice);
        let total: i64 = dice().map(|d| d.value).sum();
        self.count_if(total >= 100, "total_100");
        self.count_if(p.is_eleven && !p.was_eleven, "became_mr_eleven");
        self.count_if(
            p.is_eleven && p.was_eleven && total == 11,
            "eleven_as_mr_eleven",
        );
        let tier = |id: &str| {
            DEATH_DICE
                .iter()
                .position(|d| *d == id)
                .map_or(0, |i| i + 1)
        };
        let highest = dice()
            .filter(|d| d.is_death_dice)
            .map(|d| tier(&d.id))
            .max();
        self.at_least("highest_death_die", highest.unwrap_or(0) as i64);
    }

    fn perfects(&mut self, p: &Played) {
        for t in &p.throws {
            if !t.is_perfect() {
                self.perfect_run = 0;
                continue;
            }
            self.perfect_run += 1;
            self.add("perfect_throws", 1);
            self.count_if(
                t.dice.iter().any(|d| d.is_death_dice),
                "perfect_death_throws",
            );
            self.count_if(self.perfect_run % 3 == 0, "perfect_3_in_a_row");
            self.count_if(self.perfect_run == 5, "perfect_5_in_a_row");
        }
        self.count_if(p.all_perfect, "all_perfect_rounds");
    }
}

/// An account's counts from history.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Total {
    /// The last day of history included, `YYYY-MM-DD` in UTC.
    pub latest_processed_date: String,
    pub progress: Progress,
}

/// What's saved for an account: the total from history, and its recent rounds as they were played.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub total: Option<Total>,
    /// In time order. Some may be in the total already.
    pub rounds: Vec<Fact>,
}

impl Stats {
    /// The total, plus the rounds since. Rounds the total already has are skipped.
    pub fn progress(&self) -> Progress {
        let (done, mut progress) = match &self.total {
            Some(t) => (t.latest_processed_date.as_str(), t.progress.clone()),
            None => ("", Progress::default()),
        };
        for fact in self.rounds.iter().filter(|f| f.date() > done) {
            progress.apply(fact);
        }
        progress
    }
}
