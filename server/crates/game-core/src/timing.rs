//! Per-request timing: where a request's time went, logged as one line when it finishes.
//!
//! The figures live in a task-local, so concurrent requests (the local server runs many at once)
//! never mix. Store and notifier calls are timed by wrappers that `Services::new` puts around the
//! real implementations, so service code doesn't have to measure anything itself.

use std::cell::RefCell;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::Value;

use crate::error::Result;
use crate::models::{GameState, SessionItem, WebsocketConnectionItem};
use crate::progress::Stats;
use crate::store::{ClientNotifier, Store, WriteOp};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RequestStats {
    /// Time spent waiting on the store (reads and commits).
    pub store: Duration,
    pub store_calls: u32,
    /// Time spent sending messages to clients.
    pub notify: Duration,
    /// Connections messaged, counting each message separately.
    pub recipients: usize,
    /// Time spent simulating dice throws.
    pub sim: Duration,
    /// Conditional writes that lost a race and were retried.
    pub retries: u32,
    /// The public id of the player the request acted for, if any (never the session id).
    pub player: Option<String>,
}

tokio::task_local! {
    static STATS: RefCell<RequestStats>;
}

static FIRST_REQUEST_DONE: AtomicBool = AtomicBool::new(false);

/// Runs a request, collecting its stats. Also says whether it was this process's first request:
/// in Lambda, that's the one that paid for the cold start.
pub async fn measure<F: Future>(request: F) -> (F::Output, RequestStats, bool) {
    let cold = !FIRST_REQUEST_DONE.swap(true, Ordering::Relaxed);
    STATS
        .scope(RefCell::new(RequestStats::default()), async {
            let out = request.await;
            (out, STATS.with(|s| s.borrow().clone()), cold)
        })
        .await
}

/// Updates the current request's stats. Does nothing outside `measure` (e.g. in unit tests).
pub fn record(update: impl FnOnce(&mut RequestStats)) {
    let _ = STATS.try_with(|s| update(&mut s.borrow_mut()));
}

/// Milliseconds with one decimal, for log fields.
pub fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 10_000.0).round() / 10.0
}

async fn timed<T>(f: impl Future<Output = T>) -> (T, Duration) {
    let start = Instant::now();
    let out = f.await;
    (out, start.elapsed())
}

/// Counts and times every store call.
pub struct TimedStore(pub Arc<dyn Store>);

impl TimedStore {
    async fn time<T>(&self, f: impl Future<Output = T>) -> T {
        let (out, d) = timed(f).await;
        record(|s| {
            s.store += d;
            s.store_calls += 1;
        });
        out
    }
}

#[async_trait]
impl Store for TimedStore {
    async fn get_game(&self, id: &str) -> Result<GameState> {
        self.time(self.0.get_game(id)).await
    }
    async fn get_session(&self, id: &str) -> Result<SessionItem> {
        self.time(self.0.get_session(id)).await
    }
    async fn get_connection(&self, connection_id: &str) -> Result<WebsocketConnectionItem> {
        self.time(self.0.get_connection(connection_id)).await
    }
    async fn get_stats(&self, account_id: &str) -> Result<Stats> {
        self.time(self.0.get_stats(account_id)).await
    }
    async fn new_game_id(&self) -> Result<String> {
        self.time(self.0.new_game_id()).await
    }
    async fn commit(&self, ops: Vec<WriteOp>) -> Result<()> {
        self.time(self.0.commit(ops)).await
    }
}

/// Times every send and counts its recipients.
pub struct TimedNotifier(pub Arc<dyn ClientNotifier>);

#[async_trait]
impl ClientNotifier for TimedNotifier {
    async fn send(&self, connection_ids: &[String], message: &Value) {
        let ((), d) = timed(self.0.send(connection_ids, message)).await;
        record(|s| {
            s.notify += d;
            s.recipients += connection_ids.len();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn records_only_inside_measure_and_keeps_requests_apart() {
        record(|s| s.retries += 1); // outside: ignored, no panic
        let a = measure(async { record(|s| s.retries += 2) });
        let b = measure(async { record(|s| s.store_calls += 5) });
        let ((_, a, _), (_, b, _)) = tokio::join!(a, b);
        assert_eq!((a.retries, a.store_calls), (2, 0));
        assert_eq!((b.retries, b.store_calls), (0, 5));
    }

    #[test]
    fn ms_rounds_to_a_tenth() {
        assert_eq!(ms(Duration::from_micros(12_345)), 12.3);
    }
}
