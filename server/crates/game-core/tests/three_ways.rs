//! Random games counted live, day by day, and by a full replay: always the same answer.

mod common;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use game_core::account::TrustEveryone;
use game_core::memory::{MemoryStore, RecordingNotifier, RecordingPublisher};
use game_core::models::{GameState, SessionItem, WebsocketConnectionItem};
use game_core::progress::replay::{Replay, count};
use game_core::progress::{Fact, GameWrite, Progress, Stats, Total};
use game_core::store::{Store, WriteOp};
use game_core::{Config, Request, Result, Router, Services};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde_json::{Value, json};

/// Keeps every version of every game, as the DynamoDB stream does, and every round saved for stats.
#[derive(Default)]
struct History {
    store: MemoryStore,
    writes: Mutex<Vec<Value>>,
    rounds: Mutex<Vec<Fact>>,
}

fn saved(event: &str, g: &GameState) -> Value {
    let mut v = json!(g);
    v["meta_event_type"] = json!(event);
    v
}

#[async_trait]
impl Store for History {
    async fn get_game(&self, id: &str) -> Result<GameState> {
        self.store.get_game(id).await
    }
    async fn get_session(&self, id: &str) -> Result<SessionItem> {
        self.store.get_session(id).await
    }
    async fn get_connection(&self, id: &str) -> Result<WebsocketConnectionItem> {
        self.store.get_connection(id).await
    }
    async fn get_stats(&self, account_id: &str) -> Result<Stats> {
        self.store.get_stats(account_id).await
    }
    async fn new_game_id(&self) -> Result<String> {
        self.store.new_game_id().await
    }
    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()> {
        let mut writes = vec![];
        let mut rounds = vec![];
        for op in &ops {
            match op {
                WriteOp::CreateGame(g) => writes.push(saved("INSERT", g)),
                WriteOp::PutGame { item, .. } => writes.push(saved("MODIFY", item)),
                WriteOp::DeleteGame { id, .. } => {
                    writes.push(saved("REMOVE", &self.store.get_game(id).await?))
                }
                WriteOp::PutRound(f) => rounds.push(f.clone()),
                _ => {}
            }
        }
        self.store.commit(ops).await?;
        self.writes.lock().unwrap().extend(writes);
        self.rounds.lock().unwrap().extend(rounds);
        Ok(())
    }
}

struct Table {
    router: Router,
    history: Arc<History>,
    phones: Vec<String>,
}

impl Table {
    async fn send(&self, phone: usize, action: &str, data: Value) {
        let body = json!({"action": action, "data": data}).to_string();
        let request = Request::message(&self.phones[phone], &body);
        // Someone who isn't in a game gets an error for trying to roll: nothing to count
        let _ = self.router.handle(request).await;
    }

    /// Four phones: three logged in and one not.
    async fn new(seed: u64) -> Self {
        let history = Arc::new(History::default());
        let mut services = Services::new(
            history.clone(),
            Arc::new(RecordingNotifier::new()),
            Arc::new(RecordingPublisher::new()),
            Config::default(),
        );
        let dice = Mutex::new(StdRng::seed_from_u64(seed));
        services.pick = Arc::new(move |n| dice.lock().unwrap().random_range(0..n));
        services.accounts = Arc::new(TrustEveryone);
        let mut table = Self {
            router: Router::new(services),
            history,
            phones: vec![],
        };
        for (i, account) in ["joe", "pete", "greg", ""].into_iter().enumerate() {
            let phone = format!("phone-{i}");
            table.router.handle(Request::connect(&phone)).await.unwrap();
            table.phones.push(phone);
            table.send(i, "getSession", json!({})).await;
            let me = json!({"nickname": format!("Player {i}"), "idToken": account});
            table.send(i, "setNickname", me).await;
        }
        table
    }

    fn code(&self) -> Option<String> {
        let writes = self.history.writes.lock().unwrap();
        let last = writes.last()?;
        (last["meta_event_type"] != "REMOVE").then(|| last["id"].as_str().unwrap().to_string())
    }

    async fn play(&self, rng: &mut StdRng, steps: usize) {
        self.send(0, "createGame", json!({})).await;
        for _ in 0..steps {
            let phone = rng.random_range(0..4);
            let (action, data) = match rng.random_range(0..100) {
                0..70 => ("rollDice", json!({"perfect": rng.random_bool(0.5)})),
                70..88 => ("newRound", json!({})),
                88..90 => ("subOut", json!({})),
                90..95 => ("imBack", json!({})),
                95 => ("startSpectating", json!({})),
                96 => ("createGame", json!({})),
                _ => match self.code() {
                    Some(code) => ("joinGame", json!({"gameId": code})),
                    None => ("createGame", json!({})),
                },
            };
            self.send(phone, action, data).await;
        }
    }
}

/// Spreads what was just played over a week, giving the game writes and the saved rounds the same times.
fn over_a_week(history: &History) -> (BTreeMap<String, Vec<GameWrite>>, Vec<Fact>) {
    let mut writes = history.writes.lock().unwrap().clone();
    let mut rounds = history.rounds.lock().unwrap().clone();
    let mut times: Vec<String> = writes
        .iter()
        .map(|w| w["modified_at"].as_str().unwrap().to_string())
        .collect();
    times.sort();
    times.dedup();
    let step = 7 * 24 * 3600 / times.len();
    let spread: BTreeMap<String, String> = times
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let s = i * step;
            let (day, h, m) = (1 + s / 86400, s / 3600 % 24, s / 60 % 60);
            let new = format!("2026-12-{day:02} {h:02}:{m:02}:{:02}.{i:06}", s % 60);
            (t.clone(), new)
        })
        .collect();
    let mut days: BTreeMap<String, Vec<GameWrite>> = BTreeMap::new();
    for w in &mut writes {
        w["modified_at"] = json!(spread[w["modified_at"].as_str().unwrap()]);
        let day = w["modified_at"].as_str().unwrap()[..10].to_string();
        let write: GameWrite = serde_json::from_value(w.clone()).unwrap();
        days.entry(day).or_default().push(write);
    }
    for f in &mut rounds {
        f.at = spread[&f.at].clone();
    }
    (days, rounds)
}

fn live(rounds: &[Fact], account: &str, total: Option<Total>) -> Progress {
    let rounds = rounds.iter().filter(|f| f.account_id == account).cloned();
    Stats {
        total,
        rounds: rounds.collect(),
    }
    .progress()
}

#[tokio::test]
async fn live_nightly_and_full_replay_agree_wherever_the_total_stops() {
    let mut finished = 0;
    for seed in 0..12 {
        let mut rng = StdRng::seed_from_u64(seed);
        let table = Table::new(seed).await;
        table.play(&mut rng, 900).await;
        let (days, rounds) = over_a_week(&table.history);
        assert!(days.len() >= 6, "seed {seed}: {} days", days.len());
        finished += rounds.len();

        let mut replay = Replay::default();
        let mut full: BTreeMap<String, Progress> = BTreeMap::new();
        let mut nightly: BTreeMap<String, Progress> = BTreeMap::new();
        let mut yesterday: Vec<GameWrite> = vec![];
        for (day, writes) in &days {
            // Stored twice and out of order, as history can be
            let mut messy = writes.clone();
            messy.extend(writes.iter().step_by(3).cloned());
            messy.reverse();
            count(&mut full, &replay.day(messy.clone()));

            // The nightly job starts knowing only the saved totals and the day before
            let mut tonight = Replay::default();
            tonight.day(yesterday);
            let text = serde_json::to_string(&nightly).unwrap();
            nightly = serde_json::from_str(&text).unwrap();
            count(&mut nightly, &tonight.day(messy.clone()));
            yesterday = messy;
            assert_eq!(nightly, full, "seed {seed}, {day}");

            for account in ["joe", "pete", "greg"] {
                let total = full.get(account).map(|p| Total {
                    latest_processed_date: day.clone(),
                    progress: p.clone(),
                });
                assert_eq!(
                    live(&rounds, account, total),
                    live(&rounds, account, None),
                    "seed {seed}: {account}, with a total up to {day}"
                );
            }
        }
        for account in ["joe", "pete", "greg"] {
            let replayed = full.get(account).cloned().unwrap_or_default();
            assert_eq!(live(&rounds, account, None), replayed, "seed {seed}");
        }
        assert!(!full.contains_key(""), "nobody without an account");
    }
    assert!(finished > 500, "only {finished} rounds: not much of a test");
}
