//! Finding finished rounds in the game history: every version of every game, a day at a time.

use std::collections::{BTreeMap, HashMap};

use super::count::Progress;
use super::facts::{Fact, GameWrite, round_facts};

/// Reads days in order, remembering each game's last version, so a round that crosses midnight is found.
#[derive(Default)]
pub struct Replay {
    last: HashMap<String, GameWrite>,
}

impl Replay {
    /// The rounds that finished in this day's writes, in time order. The writes can be in any order and
    /// can repeat: a retried history job can store one twice, but the copy finds the round already over.
    pub fn day(&mut self, mut writes: Vec<GameWrite>) -> Vec<Fact> {
        // A delete carries the time of the version it deleted, so it goes after it
        let removed = |w: &GameWrite| w.meta_event_type.as_deref() == Some("REMOVE");
        writes.sort_by(|a, b| {
            let key = |w: &GameWrite| (w.version, removed(w));
            a.modified_at.cmp(&b.modified_at).then(key(a).cmp(&key(b)))
        });
        let mut facts = vec![];
        for write in writes {
            // The game has gone. Its code can be used again, by a game that has nothing to do with it
            if removed(&write) {
                self.last.remove(&write.id);
                continue;
            }
            if let Some(before) = self.last.get(&write.id) {
                facts.extend(round_facts(before, &write));
            }
            self.last.insert(write.id.clone(), write);
        }
        facts
    }
}

/// Adds facts to each account's progress.
pub fn count(progress: &mut BTreeMap<String, Progress>, facts: &[Fact]) {
    for fact in facts {
        let mine = progress.entry(fact.account_id.clone()).or_default();
        mine.apply(fact);
    }
}
