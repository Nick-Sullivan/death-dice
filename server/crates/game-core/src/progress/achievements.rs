//! The achievements, and the dice skins and mats they unlock.
//!
//! Nothing stores that one was earned: it's worked out from the counters, so the two can't disagree. To add
//! one, add a line here and its look in website2 (`by` in `dice3d.js` or `mats.js`, checked by
//! `tests/achievements.rs`). A new counter also needs a full replay to count past games.

use Unlocks::{Mat, Skin};

use super::Progress;
use crate::models::Look;

pub const STARTER_SKIN: &str = "ivory";
pub const STARTER_MAT: &str = "classic";
/// Its look isn't shown at all until it's earned.
const SECRET: &str = "threes333";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlocks {
    Skin(&'static str),
    Mat(&'static str),
}

#[derive(Debug, PartialEq)]
pub struct Achievement {
    pub id: &'static str,
    pub title: &'static str,
    pub how: &'static str,
    /// The counters (`Progress::counts`) that add up towards it, and how many it takes.
    pub counters: &'static [&'static str],
    pub need: i64,
    pub unlocks: Unlocks,
}

const fn earn(
    id: &'static str,
    title: &'static str,
    how: &'static str,
    counters: &'static [&'static str],
    need: i64,
    unlocks: Unlocks,
) -> Achievement {
    Achievement {
        id,
        title,
        how,
        counters,
        need,
        unlocks,
    }
}

#[rustfmt::skip]
pub const ACHIEVEMENTS: &[Achievement] = &[
    earn("streak3", "On a roll", "Win 3 rounds in a row, 10 times", &["streak_3"], 10, Skin("red-white")),
    earn("streak5", "Heating up", "Win 5 rounds in a row, 10 times", &["streak_5"], 10, Skin("red-yellow")),
    earn("streak8", "Unstoppable", "Win 8 rounds in a row, 10 times", &["streak_8"], 10, Skin("red-black")),
    earn("fourKind", "Four of a kind", "Roll four of a kind (1s don't count) 40 times", &["four_of_a_kind"], 40, Skin("green-black")),
    earn("eleven11", "Eleven out of ten", "Become Mr Eleven 11 times", &["became_mr_eleven"], 11, Skin("yellow-black")),
    earn("eleven111", "The one and only", "Become Mr Eleven 111 times", &["became_mr_eleven"], 111, Skin("yellow-red")),
    earn("snake10", "Snake charmer", "Roll snake eyes 10 times", &["snake_eyes"], 10, Skin("black-white")),
    earn("snake50", "Snake pit", "Roll snake eyes 50 times", &["snake_eyes"], 50, Skin("black-yellow")),
    earn("snake100", "King cobra", "Roll snake eyes 100 times", &["snake_eyes"], 100, Skin("black-green")),
    earn("threes3", "Squeaky clean", "Roll three 3s 3 times", &["outcome_shower"], 3, Skin("white-blue")),
    earn("threes33", "Rinse and repeat", "Roll three 3s 33 times", &["outcome_shower"], 33, Skin("sky-white")),
    earn("threes99", "Deep clean", "Roll three 3s 33 times, 3 times over (99 in total)", &["outcome_shower"], 99, Skin("sky-navy")),
    earn("threes333", "Making a splash", "Roll three 3s 333 times", &["outcome_shower"], 333, Skin("splash")),
    earn("wins100", "Centurion", "Win 100 rounds", &["outcome_winner"], 100, Skin("centurion")),
    earn("wins500", "Emperor", "Win 500 rounds", &["outcome_winner"], 500, Skin("emperor")),
    earn("wins1000", "Living legend", "Win 1,000 rounds", &["outcome_winner"], 1000, Skin("chrome")),
    earn("finish25", "Bottoms up", "Finish your drink 25 times", &["outcome_finish_drink"], 25, Skin("lager")),
    earn("finish100", "Last call", "Finish your drink 100 times", &["outcome_finish_drink"], 100, Skin("stout")),
    earn("pool3", "Cannonball", "Roll six 6s 3 times", &["outcome_pool"], 3, Skin("cannonball")),
    earn("pool10", "Into the abyss", "Roll six 6s 10 times", &["outcome_pool"], 10, Skin("abyss")),
    earn("dual25", "Double trouble", "Roll four 2s 25 times", &["outcome_dual_wield"], 25, Skin("trouble")),
    earn("head25", "Faceplant", "Roll four 4s 25 times", &["outcome_head_on_table"], 25, Skin("faceplant")),
    earn("wish10", "Big spender", "Roll five 5s 10 times", &["outcome_wish_purchase"], 10, Skin("bigspender")),
    earn("cockring20", "Quantum entangled", "Get cockring hands 20 times", &["outcome_cockring_hands"], 20, Skin("quantum")),
    earn("dontLose25", "Lucky clover", "Get \"You don't lose\" 25 times", &["outcome_dont_lose"], 25, Skin("clover")),
    earn("streak10", "Unbreakable", "Win 10 rounds in a row", &["streak_10"], 1, Skin("unbreakable")),
    earn("reaper", "Grim reaper", "Win 15 in a row and hold the percentile death dice, 3 times", &["held_percentile"], 3, Skin("reaper")),
    earn("perfect100", "Sweet spot", "Throw 100 perfect throws (let go right at the top of the strength bar)", &["perfect_throws"], 100, Skin("sweetspot")),
    earn("perfectRow3", "Hat trick", "Throw 3 perfect throws in a row", &["perfect_3_in_a_row"], 1, Skin("hattrick")),
    earn("perfectDeath", "Kiss of death", "Throw 10 perfect throws while holding the death dice", &["perfect_death_throws"], 10, Skin("deathblow")),
    earn("elevenAs11", "Elevens all the way down", "Roll 11 while you are Mr Eleven, 11 times", &["eleven_as_mr_eleven"], 11, Skin("elevenses")),
    earn("total100", "Triple digits", "Roll a total of 100 or more in a round (you need the percentile death dice)", &["total_100"], 1, Skin("tonup")),
    earn("allPerfect", "Firing squad", "A round of 4 or more players where every one of you throws a perfect throw", &["all_perfect_rounds"], 1, Skin("firingsquad")),
    earn("matVelvet", "Royalty", "Win 50 rounds", &["outcome_winner"], 50, Mat("velvet")),
    earn("matHighRoller", "High roller", "Play 500 rounds", &["rounds_played"], 500, Mat("highroller")),
    earn("matBloodMoon", "Blood moon", "Finish your drink 50 times", &["outcome_finish_drink"], 50, Mat("bloodmoon")),
    earn("matSnakeskin", "Shed your skin", "Roll snake eyes 25 times", &["snake_eyes"], 25, Mat("snakeskin")),
    earn("matPoolside", "Pool party", "Roll six 6s 5 times", &["outcome_pool"], 5, Mat("poolside")),
    earn("matNeonGrid", "Neon nights", "Win 10 rounds in a row, 3 times", &["streak_10"], 3, Mat("neongrid")),
    earn("matHellfire", "Hellfire", "Hold the d12 death dice or better 10 times", &["held_d12"], 10, Mat("hellfire")),
    earn("matGold", "Midas touch", "Become Mr Eleven 50 times", &["became_mr_eleven"], 50, Mat("gold")),
    earn("matMatte", "Five alive", "Throw 5 perfect throws in a row", &["perfect_5_in_a_row"], 1, Mat("matte")),
    earn("matLager", "Brewed for snakes", "Roll snake eyes 15 times", &["snake_eyes"], 15, Mat("lager")),
    earn("matEnergy", "Fully charged", "Become Mr Eleven 15 times", &["became_mr_eleven"], 15, Mat("energy")),
    earn("matDeathCo", "Company man", "Win 25 rounds", &["outcome_winner"], 25, Mat("deathco")),
    earn("matSoda", "Pop culture", "Play 200 rounds", &["rounds_played"], 200, Mat("soda")),
    earn("matBargain", "Shopaholic", "Roll five 5s 3 times", &["outcome_wish_purchase"], 3, Mat("bargain")),
    earn("matSip", "It happens", "Drink 150 times", &["outcome_sip_drink", "outcome_tie"], 150, Mat("sip")),
    earn("matTide", "Riding the tide", "Roll six 6s 15 times", &["outcome_pool"], 15, Mat("tide")),
    earn("matStill", "Still waters", "Roll three 3s 50 times", &["outcome_shower"], 50, Mat("still")),
    earn("matGrove", "Seasoned", "Play 2,000 rounds", &["rounds_played"], 2000, Mat("grove")),
    earn("matSnow", "Snowballing", "Win 20 rounds in a row", &["streak_20"], 1, Mat("snow")),
    earn("matBrick", "Brick by brick", "Roll four of a kind 100 times", &["four_of_a_kind"], 100, Mat("brickfall")),
    earn("matStars", "Written in the stars", "Win 250 rounds", &["outcome_winner"], 250, Mat("stars")),
];

impl Achievement {
    /// How far along it is, up to `need`.
    pub fn have(&self, progress: &Progress) -> i64 {
        let count: i64 = self.counters.iter().map(|c| progress.get(c)).sum();
        count.min(self.need)
    }
    pub fn earned(&self, progress: &Progress) -> bool {
        self.have(progress) >= self.need
    }
    pub fn is_secret(&self) -> bool {
        self.id == SECRET
    }
}

/// What the round between these two earned.
pub fn newly_earned(before: &Progress, after: &Progress) -> Vec<&'static Achievement> {
    let new = |a: &&Achievement| a.earned(after) && !a.earned(before);
    ACHIEVEMENTS.iter().filter(new).collect()
}

/// The look, with the starter in place of anything they haven't unlocked.
pub fn wearable(look: &Look, progress: &Progress) -> Look {
    let earned = |a: &Achievement| a.earned(progress);
    let skin = |id: &str| {
        let mut all = ACHIEVEMENTS.iter();
        let open = all.any(|a| matches!(a.unlocks, Skin(s) if s == id) && earned(a));
        String::from(if open { id } else { STARTER_SKIN })
    };
    let mat = |id: &str| {
        let mut all = ACHIEVEMENTS.iter();
        let open = all.any(|a| matches!(a.unlocks, Mat(m) if m == id) && earned(a));
        String::from(if open { id } else { STARTER_MAT })
    };
    Look {
        skins: [skin(&look.skins[0]), skin(&look.skins[1])],
        mat: mat(&look.mat),
    }
}
