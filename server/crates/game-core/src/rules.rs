//! The game rules: which dice to roll, how a player's rolls are judged, and how a round is decided.
//! `tests/recorded.rs` checks them against thousands of recorded rounds in `tests/fixtures/rules.json`.

use crate::error::{GameError, Result};
use crate::models::{Dice, GameState, Roll, RollResult, RollResultNote, RollResultType};

/// Nicknames that get fixed dice, so automated tests can force every outcome. Only used when
/// `rigged_dice_enabled` is on (stage and tests, never production).
pub const SPECIAL_NAMES: &[(&str, &[i64])] = &[
    ("SNAKE_EYES", &[1, 1, 1]),
    ("SNAKE_EYES_SAFE", &[1, 1, 6]),
    ("DUAL", &[2, 2, 2, 2]),
    ("DUAL_SPECIAL", &[2, 2, 3, 2, 2]),
    ("SHOWER", &[3, 3, 3]),
    ("HEAD", &[4, 4, 4, 4, 4]),
    ("WISH", &[5, 5, 5, 5, 5]),
    ("POOL", &[6, 6, 6, 6, 6, 6]),
    ("MR_ELEVEN", &[6, 5]),
    ("ELEVEN_TOO", &[5, 6]),
    ("AVERAGE_JOE", &[1, 2, 1]),
    ("AVERAGE_PETE", &[1, 2, 2]),
    ("AVERAGE_GREG", &[1, 2, 3]),
    ("ABOVE_AVERAGE_JOE", &[5, 4, 4, 5]),
    ("LUCKY_JOE", &[6, 6, 5]),
    ("QUANTAM_COCKRING1", &[5, 3]),
    ("QUANTAM_COCKRING2", &[3, 5]),
];

/// The faces of each die type.
pub fn faces(die: &str) -> &'static [i64] {
    match die {
        "D4" => &[1, 2, 3, 4],
        "D6" => &[1, 2, 3, 4, 5, 6],
        "D8" => &[1, 2, 3, 4, 5, 6, 7, 8],
        "D10" => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        "D12" => &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
        "D20" => &[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
        ],
        "D10Percentile" => &[0, 10, 20, 30, 40, 50, 60, 70, 80, 90],
        _ => &[],
    }
}

/// Picks a random index below `n`. Injected so tests can control the dice.
pub type Picker<'a> = &'a (dyn Fn(usize) -> usize + Send + Sync);

fn roll_die(die: &str, is_death_dice: bool, pick: Picker) -> Dice {
    let f = faces(die);
    Dice::new(die, f[pick(f.len()).min(f.len() - 1)], is_death_dice)
}

/// The death die for a win streak, or None below 3 wins.
pub fn death_dice_type(win_counter: i64) -> Option<&'static str> {
    match win_counter {
        i64::MIN..=2 => None,
        3 | 4 => Some("D4"),
        5 | 6 => Some("D6"),
        7 | 8 => Some("D8"),
        9 | 10 => Some("D10"),
        11 | 12 => Some("D12"),
        13 | 14 => Some("D20"),
        _ => Some("D10Percentile"),
    }
}

/// Two D6 on a turn's first roll, one D6 after; the death die joins the first roll only.
pub fn decide_dice_values(
    prev_rolls: &[Roll],
    win_counter: i64,
    player_name: Option<&str>,
    rigged_dice_enabled: bool,
    pick: Picker,
) -> Result<Roll> {
    let mut roll = Roll {
        dice: if prev_rolls.is_empty() {
            vec![roll_die("D6", false, pick), roll_die("D6", false, pick)]
        } else {
            vec![roll_die("D6", false, pick)]
        },
        perfect: false,
    };

    if win_counter >= 3 && prev_rolls.is_empty() {
        let die = death_dice_type(win_counter).expect("3 or more wins has a death die");
        roll.dice.push(roll_die(die, true, pick));
    }

    let special = player_name.and_then(|name| SPECIAL_NAMES.iter().find(|(n, _)| *n == name));
    if let (Some((name, values)), true) = (special, rigged_dice_enabled) {
        // Every die so far (earlier rolls included) takes the next fixed value.
        let total_dice = prev_rolls.iter().map(|r| r.dice.len()).sum::<usize>() + roll.dice.len();
        if total_dice > values.len() {
            return Err(GameError::Invalid(format!(
                "rigged dice for {name} ran out of values"
            )));
        }
        let skip = prev_rolls.iter().map(|r| r.dice.len()).sum::<usize>();
        for (d, v) in roll.dice.iter_mut().zip(&values[skip..]) {
            d.value = *v;
        }
    }

    Ok(roll)
}

fn values_of(rolls: &[Roll]) -> Vec<i64> {
    rolls.iter().flat_map(|r| r.values()).collect()
}

fn count(values: &[i64], v: i64) -> usize {
    values.iter().filter(|x| **x == v).count()
}

pub fn total(rolls: &[Roll]) -> i64 {
    rolls.iter().flat_map(|r| r.values()).sum()
}

/// The most frequent value; on a tie, the one seen first.
fn most_common(values: &[i64]) -> (i64, usize) {
    let mut seen: Vec<(i64, usize)> = vec![];
    for v in values {
        match seen.iter_mut().find(|(x, _)| x == v) {
            Some((_, n)) => *n += 1,
            None => seen.push((*v, 1)),
        }
    }
    let mut best = seen[0];
    for s in &seen[1..] {
        if s.1 > best.1 {
            best = *s;
        }
    }
    best
}

pub fn is_turn_finished(rolls: &[Roll]) -> bool {
    let Some(first) = rolls.first() else {
        return false;
    };
    let first_values: Vec<i64> = first.values().collect();
    if first_values.is_empty() {
        return true;
    }
    let (duplicate_value, duplicate_count) = most_common(&first_values);
    if duplicate_count < 2 {
        return true;
    }
    let mut combined = vec![duplicate_value; duplicate_count];
    combined.extend(values_of(&rolls[1..]));
    !combined.iter().all(|v| *v == combined[0])
}

fn ones_in_first_roll(rolls: &[Roll]) -> usize {
    rolls
        .first()
        .map(|r| r.values().filter(|v| *v == 1).count())
        .unwrap_or(0)
}

fn second_roll_first_value(rolls: &[Roll]) -> Option<i64> {
    rolls.get(1).and_then(|r| r.dice.first()).map(|d| d.value)
}

fn is_snake_eyes_fail(rolls: &[Roll]) -> bool {
    let ones = ones_in_first_roll(rolls);
    if rolls.is_empty() || ones < 2 {
        return false;
    }
    if ones == 3 {
        return true;
    }
    matches!(second_roll_first_value(rolls), Some(1..=3))
}

fn is_snake_eyes_safe(rolls: &[Roll]) -> bool {
    let ones = ones_in_first_roll(rolls);
    if rolls.is_empty() || ones < 2 || ones == 3 {
        return false;
    }
    matches!(second_roll_first_value(rolls), Some(4..=6))
}

fn is_instant_loss(note: RollResultNote) -> bool {
    matches!(
        note,
        RollResultNote::FinishDrink
            | RollResultNote::Pool
            | RollResultNote::SipDrink
            | RollResultNote::Shower
            | RollResultNote::DualWield
    )
}

/// The result for one player from their own rolls, or NONEs if it depends on the other players.
pub fn calculate_individual_result(rolls: &[Roll], is_mr_eleven: bool) -> RollResult {
    let values = values_of(rolls);
    let c = |v| count(&values, v);
    let mut result = RollResult {
        note: RollResultNote::None,
        kind: RollResultType::None,
        turn_finished: is_turn_finished(rolls),
    };

    let instant = if is_snake_eyes_fail(rolls) {
        Some(RollResultNote::FinishDrink)
    } else if is_snake_eyes_safe(rolls) {
        Some(RollResultNote::SipDrink)
    } else if c(3) >= 3 {
        Some(RollResultNote::Shower)
    } else if c(6) >= 6 {
        Some(RollResultNote::Pool)
    } else if c(2) >= 4 {
        Some(RollResultNote::DualWield)
    } else if c(4) >= 4 {
        Some(RollResultNote::HeadOnTable)
    } else if c(5) >= 5 {
        Some(RollResultNote::WishPurchase)
    } else {
        None
    };

    match instant {
        Some(note) => {
            result.note = note;
            result.turn_finished = true;
        }
        None if result.turn_finished && is_mr_eleven && values.iter().sum::<i64>() == 11 => {
            result.note = RollResultNote::Winner;
            result.kind = RollResultType::Winner;
        }
        None => {}
    }

    if !result.turn_finished {
        let uh_oh = (!rolls.is_empty() && ones_in_first_roll(rolls) == 2)
            || c(2) == 3
            || c(6) == 5
            || c(4) == 3
            || c(5) == 4
            || c(3) == 2;
        if uh_oh {
            result.note = RollResultNote::UhOh;
        }
    }

    if is_instant_loss(result.note) {
        result.kind = RollResultType::Loser;
    }
    result
}

/// Judges a whole round. `player_rolls` is in seat order; results come back in the same order.
/// Returns each player's result and who is Mr Eleven afterwards.
pub fn calculate_group_result(
    player_rolls: &[(String, Vec<Roll>)],
    mr_eleven: &str,
) -> Result<(Vec<(String, RollResult)>, String)> {
    let totals: Vec<(String, i64)> = player_rolls
        .iter()
        .map(|(p, r)| (p.clone(), total(r)))
        .collect();
    let total_of = |p: &str| totals.iter().find(|(id, _)| id == p).map(|(_, t)| *t);

    let mut contenders: Vec<(String, RollResult)> = player_rolls
        .iter()
        .map(|(p, rolls)| {
            (
                p.clone(),
                calculate_individual_result(rolls, p == mr_eleven),
            )
        })
        .collect();
    let mut decided: Vec<(String, RollResult)> = vec![];

    if !contenders.iter().all(|(_, r)| r.turn_finished) {
        return Err(GameError::Invalid(
            "judged a round before every turn was finished".into(),
        ));
    }

    // Instant losers can't win.
    let (losers, rest): (Vec<_>, Vec<_>) = contenders
        .into_iter()
        .partition(|(_, r)| r.kind == RollResultType::Loser);
    decided.extend(losers);
    contenders = rest;

    let contender_max =
        |c: &[(String, RollResult)]| c.iter().filter_map(|(p, _)| total_of(p)).max();

    // Three-way tie: nobody wins, and the round re-opens.
    if contenders.len() == 3 {
        let max = contender_max(&contenders);
        if contenders
            .iter()
            .filter(|(p, _)| total_of(p) == max)
            .count()
            == 3
        {
            for (_, r) in contenders.iter_mut() {
                if r.note == RollResultNote::None {
                    r.note = RollResultNote::ThreeWayTie;
                }
                r.kind = RollResultType::NoChange;
                r.turn_finished = false;
            }
            decided.append(&mut contenders);
        }
    }

    // Mr Eleven rolled 11: he wins, everyone else drinks. House rule: anyone else on 11 doesn't lose
    // (no win, no drink), even if someone rolled higher.
    if contenders.iter().any(|(p, _)| p == mr_eleven) && total_of(mr_eleven) == Some(11) {
        for (p, r) in contenders.iter_mut() {
            if p == mr_eleven {
                r.note = RollResultNote::Winner;
                r.kind = RollResultType::Winner;
            } else if total_of(p) == Some(11) {
                r.note = RollResultNote::DontLose;
                r.kind = RollResultType::NoChange;
            } else if r.note == RollResultNote::None {
                r.note = RollResultNote::SipDrink;
                r.kind = RollResultType::Loser;
            } else {
                r.kind = RollResultType::Loser;
            }
        }
        decided.append(&mut contenders);
    }

    // A tie for the top score: everyone left loses (cockring hands if it's on 8).
    if !contenders.is_empty() {
        let max = contender_max(&contenders);
        if contenders
            .iter()
            .filter(|(p, _)| total_of(p) == max)
            .count()
            > 1
        {
            for (p, r) in contenders.iter_mut() {
                if r.note == RollResultNote::None {
                    r.note = if max == Some(8) && total_of(p) == Some(8) {
                        RollResultNote::CockringHands
                    } else {
                        RollResultNote::Tie
                    };
                }
                r.kind = RollResultType::Loser;
            }
            decided.append(&mut contenders);
        }
    }

    // Highest score wins, the rest drink.
    if !contenders.is_empty() {
        let max = contender_max(&contenders);
        for (p, r) in contenders.iter_mut() {
            if total_of(p) == max {
                r.kind = RollResultType::Winner;
                if r.note == RollResultNote::None {
                    r.note = RollResultNote::Winner;
                }
            } else {
                r.kind = RollResultType::Loser;
                if r.note == RollResultNote::None {
                    r.note = RollResultNote::SipDrink;
                }
            }
        }
        decided.append(&mut contenders);
    }

    // House rule: any two (or more) players on 8 are cockring hands together, whether or not 8 was the
    // top score. A bigger call on the same player (snake eyes, a shower...) still wins out.
    let on_8 = totals.iter().filter(|(_, t)| *t == 8).count();
    if on_8 >= 2 {
        for (p, r) in decided.iter_mut() {
            if total_of(p) == Some(8)
                && matches!(
                    r.note,
                    RollResultNote::None | RollResultNote::SipDrink | RollResultNote::Tie
                )
            {
                r.note = RollResultNote::CockringHands;
            }
        }
    }

    // Mr Eleven keeps the title by rolling 11; otherwise the first player on 11 takes it.
    let new_mr_eleven = if total_of(mr_eleven) == Some(11) {
        mr_eleven.to_string()
    } else {
        totals
            .iter()
            .find(|(_, t)| *t == 11)
            .map(|(p, _)| p.clone())
            .unwrap_or_else(|| mr_eleven.to_string())
    };

    // Back to seat order.
    let mut ordered = vec![];
    for (p, _) in player_rolls {
        if let Some(i) = decided.iter().position(|(id, _)| id == p) {
            ordered.push(decided.remove(i));
        }
    }
    Ok((ordered, new_mr_eleven))
}

/// Applies the round's results to the game: outcomes, win streaks, Mr Eleven, and drinks owed for
/// cockring hands (the other drinks are owed from the roll itself).
pub fn finish_round(game: &mut GameState) -> Result<()> {
    let player_rolls: Vec<(String, Vec<Roll>)> = game
        .players
        .iter()
        .map(|p| (p.id.clone(), p.rolls.clone()))
        .collect();
    let (results, mr_eleven) = calculate_group_result(&player_rolls, &game.mr_eleven)?;

    game.round_finished = results.iter().all(|(_, r)| r.turn_finished);
    game.mr_eleven = mr_eleven;

    for player in game.players.iter_mut() {
        let Some((_, r)) = results.iter().find(|(id, _)| *id == player.id) else {
            return Err(GameError::Invalid(format!(
                "no result for player {}",
                player.id
            )));
        };
        player.outcome = r.note;
        player.finished = r.turn_finished;
        if !game.round_finished {
            continue;
        }
        if r.note == RollResultNote::CockringHands {
            player.drink = Some(r.note);
        }
        match r.kind {
            RollResultType::Winner => player.win_counter += 1,
            RollResultType::Loser => player.win_counter = 0,
            _ => {}
        }
    }
    Ok(())
}
