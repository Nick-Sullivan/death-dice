//! Which dice get rolled, and rigged dice. (Judging is checked against recorded rounds in recorded.rs.)

use game_core::models::{Dice, Roll};
use game_core::rules::decide_dice_values;

fn ids(roll: &Roll) -> Vec<&str> {
    roll.dice.iter().map(|d| d.id.as_str()).collect()
}

fn d6s(values: &[i64]) -> Roll {
    Roll {
        dice: values.iter().map(|v| Dice::new("D6", *v, false)).collect(),
        perfect: false,
    }
}

const ALWAYS_ONE: &(dyn Fn(usize) -> usize + Send + Sync) = &|_| 0; // index 0 = value 1

#[test]
fn it_uses_the_correct_dice() {
    let cases: [(&[Roll], i64, &[&str], &str); 4] = [
        (&[], 0, &["D6", "D6"], "first roll"),
        (&[], 4, &["D6", "D6", "D4"], "first roll with death dice"),
        (&[Roll::default()], 0, &["D6"], "second roll"),
        (
            &[Roll::default()],
            12,
            &["D6"],
            "second roll with death dice",
        ),
    ];
    for (prev, wins, expected, id) in cases {
        let roll = decide_dice_values(prev, wins, Some(""), false, ALWAYS_ONE).unwrap();
        assert_eq!(ids(&roll), expected, "{id}");
    }
    let roll = decide_dice_values(&[], 4, None, false, ALWAYS_ONE).unwrap();
    assert!(roll.dice[2].is_death_dice && !roll.dice[0].is_death_dice);
}

#[test]
fn it_is_consistent_with_special_names() {
    let roll = decide_dice_values(
        &[d6s(&[1, 1, 1])],
        0,
        Some("ABOVE_AVERAGE_JOE"),
        true,
        ALWAYS_ONE,
    )
    .unwrap();
    assert_eq!(roll.values().collect::<Vec<_>>(), vec![5]);
}

#[test]
fn rigged_names_get_rigged_dice_when_enabled() {
    let roll = decide_dice_values(&[], 0, Some("DUAL"), true, ALWAYS_ONE).unwrap();
    assert_eq!(roll.values().collect::<Vec<_>>(), vec![2, 2]);
}

#[test]
fn rigged_names_get_random_dice_when_disabled() {
    let roll = decide_dice_values(&[], 0, Some("DUAL"), false, ALWAYS_ONE).unwrap();
    assert_eq!(roll.values().collect::<Vec<_>>(), vec![1, 1]);
}

#[test]
fn rigged_dice_that_run_out_are_an_error() {
    // A rigged name can only roll as many dice as it has values.
    assert!(decide_dice_values(&[d6s(&[6, 5])], 0, Some("MR_ELEVEN"), true, ALWAYS_ONE).is_err());
}

#[test]
fn random_dice_land_on_real_faces() {
    let picker = game_core::services::random_picker();
    for wins in 0..20 {
        let roll = decide_dice_values(&[], wins, None, false, &*picker).unwrap();
        for d in &roll.dice {
            assert!(game_core::rules::faces(&d.id).contains(&d.value), "{d:?}");
        }
    }
}
