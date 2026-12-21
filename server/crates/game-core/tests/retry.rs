//! `with_retry`: retries lost races, gives up after 30 attempts, and passes other errors straight through.

use std::sync::atomic::{AtomicU32, Ordering};

use game_core::GameError;
use game_core::services::with_retry;

#[tokio::test(start_paused = true)]
async fn it_retries_after_a_conflict() {
    let attempts = AtomicU32::new(0);
    let result = with_retry(|| async {
        let n = attempts.fetch_add(1, Ordering::SeqCst) + 1;
        if n < 3 {
            Err(GameError::TransactionCanceled)
        } else {
            Ok(n)
        }
    })
    .await;
    assert_eq!(result, Ok(3));
}

#[tokio::test(start_paused = true)]
async fn it_gives_up_after_30_attempts() {
    let attempts = AtomicU32::new(0);
    let result: game_core::Result<()> = with_retry(|| async {
        attempts.fetch_add(1, Ordering::SeqCst);
        Err(GameError::TransactionCanceled)
    })
    .await;
    assert_eq!(result, Err(GameError::TransactionCanceled));
    assert_eq!(attempts.load(Ordering::SeqCst), 30);
}

#[tokio::test(start_paused = true)]
async fn other_errors_are_not_retried() {
    let attempts = AtomicU32::new(0);
    let result: game_core::Result<()> = with_retry(|| async {
        attempts.fetch_add(1, Ordering::SeqCst);
        Err(GameError::GameNotFound("X".into()))
    })
    .await;
    assert_eq!(result, Err(GameError::GameNotFound("X".into())));
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
}
