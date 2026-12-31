//! The achievements list: when each is earned, and that website2 has a look for each and no others.

use std::collections::BTreeSet;

use game_core::progress::Progress;
use game_core::progress::achievements::{
    ACHIEVEMENTS, STARTER_MAT, STARTER_SKIN, Unlocks, newly_earned,
};

/// Looks for CARNAGE MODE, which isn't in the game yet. Nobody can have them.
const CARNAGE: [&str; 5] = [
    "zap25",
    "traitor10",
    "wrecked100",
    "matRicochet",
    "matGroundZero",
];

fn with(counter: &str, n: i64) -> Progress {
    let mut p = Progress::default();
    p.counts.insert(counter.into(), n);
    p
}

#[test]
fn each_is_earned_on_its_target_and_not_one_short() {
    for a in ACHIEVEMENTS {
        for c in a.counters {
            let (short, there) = (with(c, a.need - 1), with(c, a.need));
            assert!(!a.earned(&short) && a.earned(&there), "{}", a.id);
            assert!(newly_earned(&short, &there).contains(&a), "{}", a.id);
            let past = with(c, a.need + 1);
            assert!(!newly_earned(&there, &past).contains(&a), "{}", a.id);
            assert_eq!(a.have(&past), a.need, "{}", a.id);
        }
    }
}

#[test]
fn ties_and_losses_are_both_drinks() {
    let sip = ACHIEVEMENTS.iter().find(|a| a.id == "matSip").unwrap();
    let mut p = with("outcome_sip_drink", 100);
    p.counts.insert("outcome_tie".into(), 50);
    assert!(sip.earned(&p));
}

/// (look id, achievement id) for each look in one of website2's files; no achievement for a starter.
fn looks(file: &str) -> Vec<(String, Option<String>)> {
    let path = format!(
        "{}/../../../website2/js/lib/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let js = std::fs::read_to_string(path).unwrap();
    let list = js
        .split("= [\n")
        .nth(1)
        .unwrap()
        .split("\n];")
        .next()
        .unwrap();
    let field = |s: &str, name: &str| {
        let rest = s.split(&format!("{name}: '")).nth(1)?;
        Some(rest.split('\'').next().unwrap().to_string())
    };
    let lines = list.lines().filter(|l| l.contains(" name: '"));
    lines
        .map(|l| (field(l, "id").unwrap(), field(l, "by")))
        .collect()
}

#[test]
fn website2_has_a_look_for_every_achievement() {
    for (file, starter, is_skin) in [
        ("dice3d.js", STARTER_SKIN, true),
        ("mats.js", STARTER_MAT, false),
    ] {
        let looks = looks(file);
        let free: Vec<_> = looks.iter().filter(|(_, by)| by.is_none()).collect();
        assert_eq!(free, [&(starter.to_string(), None)], "{file}");
        let theirs: BTreeSet<(String, String)> = looks
            .into_iter()
            .filter_map(|(id, by)| Some((id, by?)))
            .filter(|(_, by)| !CARNAGE.contains(&by.as_str()))
            .collect();
        let ours: BTreeSet<(String, String)> = ACHIEVEMENTS
            .iter()
            .filter_map(|a| match a.unlocks {
                Unlocks::Skin(id) if is_skin => Some((id.into(), a.id.into())),
                Unlocks::Mat(id) if !is_skin => Some((id.into(), a.id.into())),
                _ => None,
            })
            .collect();
        assert_eq!(ours, theirs, "{file}");
    }
}

/// A counter nothing counts would never be earned.
#[test]
fn every_counter_is_one_that_gets_counted() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/counting.rs");
    let tested = std::fs::read_to_string(path).unwrap();
    let models = include_str!("../src/models.rs");
    let source = include_str!("../src/progress/count.rs");
    for c in ACHIEVEMENTS.iter().flat_map(|a| a.counters) {
        let plain = format!("\"{c}\"");
        if let Some(outcome) = c.strip_prefix("outcome_") {
            let result = format!("\"{}\"", outcome.to_uppercase());
            assert!(models.contains(&result), "{c}: no such result");
            continue;
        }
        let built = c.starts_with("streak_");
        assert!(built || source.contains(&plain), "{c} isn't counted");
        assert!(tested.contains(&plain), "{c} has no counting test");
    }
}
