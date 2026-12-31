//! Achievements as they're earned, and which looks a player may wear.

use serde_json::{Value, json};

use super::{Services, notify_connections};
use crate::models::{GameState, Look};
use crate::progress::achievements::{
    ACHIEVEMENTS, Achievement, STARTER_MAT, STARTER_SKIN, Unlocks, newly_earned, wearable,
};
use crate::progress::{Fact, Progress, Stats};

/// `look`, with starters in place of what this account hasn't unlocked. If their stats can't be read they
/// keep what they asked for: a look isn't worth stopping a game for.
pub async fn allowed(services: &Services, account: Option<&str>, look: Look) -> Look {
    if look.skins.iter().all(|s| s == STARTER_SKIN) && look.mat == STARTER_MAT {
        return look;
    }
    let progress = match account {
        None => Progress::default(),
        Some(a) => match services.store.get_stats(a).await {
            Ok(stats) => stats.progress(),
            Err(e) => {
                tracing::error!(%e, "couldn't check a look: allowed");
                return look;
            }
        },
    };
    wearable(&look, &progress)
}

/// Tells each player what the round they just finished unlocked, and nobody else. The round is already
/// saved, so a failure is only logged: the unlock still shows the next time they look.
pub async fn tell(services: &Services, game: &GameState, rounds: &[Fact]) {
    for round in rounds.iter().filter(|r| r.played.is_some()) {
        let after = match services.store.get_stats(&round.account_id).await {
            Ok(stats) => stats,
            Err(e) => {
                tracing::error!(%e, "couldn't check for unlocks");
                continue;
            }
        };
        let key = round.sort_key();
        let others = after.rounds.iter().filter(|r| r.sort_key() != key);
        let before = Stats {
            total: after.total.clone(),
            rounds: others.cloned().collect(),
        };
        let new = newly_earned(&before.progress(), &after.progress());
        if new.is_empty() {
            continue;
        }
        let account = Some(&round.account_id);
        let theirs = game
            .players
            .iter()
            .filter(|p| p.account_id.as_ref() == account);
        let to: Vec<String> = theirs.filter_map(|p| p.connection_id.clone()).collect();
        let data = json!({"achievements": new.into_iter().map(entry).collect::<Vec<_>>()});
        notify_connections(services, &to, "unlocked", Some(data), None, None).await;
    }
}

fn entry(a: &Achievement) -> Value {
    let mut entry = json!({"id": a.id, "title": a.title, "how": a.how, "need": a.need});
    match a.unlocks {
        Unlocks::Skin(id) => entry["skin"] = json!(id),
        Unlocks::Mat(id) => entry["mat"] = json!(id),
    }
    entry
}

/// Every achievement and how far along it is. A secret one is left out until it's earned.
pub fn list(progress: &Progress) -> Vec<Value> {
    let shown = |a: &&Achievement| !a.is_secret() || a.earned(progress);
    let with_count = |a: &Achievement| {
        let mut entry = entry(a);
        entry["have"] = json!(a.have(progress));
        entry
    };
    ACHIEVEMENTS.iter().filter(shown).map(with_count).collect()
}
