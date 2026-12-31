//! What happened to each account in a finished round.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::models::{Dice, GameState, format_time};

/// Fewer players than this and the round counts for nothing: alone, you win nearly every one.
const MIN_PLAYERS: usize = 2;
/// "Every one of you throws a perfect throw" needs a proper table.
const FIRING_SQUAD: usize = 4;

/// One saved version of a game, with only what counting needs. It's read from the live game and from
/// history files going back to 2023, so fields those may lack are optional.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GameWrite {
    pub id: String,
    pub modified_at: String,
    #[serde(default)]
    pub version: Option<i64>,
    #[serde(default)]
    pub meta_event_type: Option<String>,
    #[serde(default)]
    pub round_finished: Option<bool>,
    /// The player id holding the title.
    #[serde(default)]
    pub mr_eleven: Option<String>,
    #[serde(default)]
    pub players: Option<Vec<Seat>>,
    #[serde(default)]
    pub spectators: Option<Vec<Watcher>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Seat {
    pub id: String,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub finished: Option<bool>,
    #[serde(default)]
    pub win_counter: Option<i64>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub rolls: Option<Vec<Throw>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Watcher {
    #[serde(default)]
    pub account_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Throw {
    pub dice: Vec<Dice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perfect: Option<bool>,
}

impl Throw {
    pub fn is_perfect(&self) -> bool {
        self.perfect == Some(true)
    }
}

impl From<&GameState> for GameWrite {
    fn from(g: &GameState) -> Self {
        Self {
            id: g.id.clone(),
            modified_at: format_time(&g.modified_at),
            version: Some(g.version),
            meta_event_type: None,
            round_finished: Some(g.round_finished),
            mr_eleven: Some(g.mr_eleven.clone()),
            players: Some(
                g.players
                    .iter()
                    .map(|p| Seat {
                        id: p.id.clone(),
                        account_id: p.account_id.clone(),
                        finished: Some(p.finished),
                        win_counter: Some(p.win_counter),
                        outcome: Some(p.outcome.as_str().to_string()),
                        rolls: Some(
                            p.rolls
                                .iter()
                                .map(|r| Throw {
                                    dice: r.dice.clone(),
                                    perfect: r.perfect.then_some(true),
                                })
                                .collect(),
                        ),
                    })
                    .collect(),
            ),
            spectators: Some(
                g.spectators
                    .iter()
                    .map(|s| Watcher {
                        account_id: s.account_id.clone(),
                    })
                    .collect(),
            ),
        }
    }
}

impl GameWrite {
    fn holder(&self) -> Option<&str> {
        self.mr_eleven.as_deref().filter(|id| !id.is_empty())
    }
    fn seats(&self) -> &[Seat] {
        self.players.as_deref().unwrap_or_default()
    }
}

/// One finished round, for one account. These are facts rather than counts, so a new counter can use them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub account_id: String,
    pub game_id: String,
    /// When the round finished: the game item's `modified_at`, in UTC.
    pub at: String,
    /// How it went, or None if they only watched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played: Option<Played>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Played {
    pub outcome: String,
    /// The win streak grew.
    pub won: bool,
    /// The win streak after the round.
    pub win_counter: i64,
    pub throws: Vec<Throw>,
    /// They were Mr Eleven going into the end of the round, and after it.
    pub was_eleven: bool,
    pub is_eleven: bool,
    /// Four or more played, and every one of them threw a perfect throw.
    pub all_perfect: bool,
}

impl Fact {
    /// The UTC day it counts on, `YYYY-MM-DD`, as history's `date_id`.
    pub fn date(&self) -> &str {
        self.at.get(..10).unwrap_or(&self.at)
    }
    /// Unique per account, and in time order.
    pub fn sort_key(&self) -> String {
        format!("round#{}#{}", self.at, self.game_id)
    }
}

/// What each account did, if this write is the one that finished a round. `before` is the version it
/// replaced. An account in the game twice (two phones) counts once, and playing beats watching.
pub fn round_facts(before: &GameWrite, after: &GameWrite) -> Vec<Fact> {
    if before.round_finished != Some(false) || after.round_finished != Some(true) {
        return vec![];
    }
    let played: Vec<&Seat> = after
        .seats()
        .iter()
        .filter(|s| s.finished == Some(true) && s.outcome.as_deref().is_some_and(|o| !o.is_empty()))
        .collect();
    if played.len() < MIN_PLAYERS {
        return vec![];
    }
    let perfect = |s: &&Seat| s.rolls.iter().flatten().any(Throw::is_perfect);
    let all_perfect = played.len() >= FIRING_SQUAD && played.iter().all(perfect);

    let mut seen = HashSet::new();
    let mut facts = vec![];
    let mut add = |account: &Option<String>, how: Option<Played>| {
        let Some(account) = account.as_ref().filter(|a| !a.is_empty()) else {
            return;
        };
        if seen.insert(account.clone()) {
            facts.push(Fact {
                account_id: account.clone(),
                game_id: after.id.clone(),
                at: after.modified_at.clone(),
                played: how,
            });
        }
    };
    for s in played {
        let win_counter = s.win_counter.unwrap_or(0);
        let wins_before = before
            .seats()
            .iter()
            .find(|b| b.id == s.id)
            .and_then(|b| b.win_counter)
            .unwrap_or(0);
        add(
            &s.account_id,
            Some(Played {
                outcome: s.outcome.clone().unwrap_or_default(),
                won: win_counter > wins_before,
                win_counter,
                throws: s.rolls.clone().unwrap_or_default(),
                was_eleven: before.holder() == Some(&s.id),
                is_eleven: after.holder() == Some(&s.id),
                all_perfect,
            }),
        );
    }
    for s in after.spectators.iter().flatten() {
        add(&s.account_id, None);
    }
    facts
}
