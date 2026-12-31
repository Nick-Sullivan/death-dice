//! What each counter counts, on rounds worked out by hand. The live server, the nightly job and the full
//! replay all share this code, so comparing them with each other could never show it's wrong.

use game_core::models::Dice;
use game_core::progress::facts::{Played, Seat, Throw, Watcher};
use game_core::progress::{Fact, GameWrite, Progress, round_facts};

fn die(id: &str, value: i64) -> Dice {
    Dice::new(id, value, false)
}
fn throw(values: &[i64]) -> Throw {
    let dice = values.iter().map(|v| die("D6", *v)).collect();
    Throw {
        dice,
        perfect: None,
    }
}
fn perfect(values: &[i64]) -> Throw {
    Throw {
        perfect: Some(true),
        ..throw(values)
    }
}
fn with_death(mut t: Throw, id: &str, value: i64) -> Throw {
    t.dice.push(Dice::new(id, value, true));
    t
}

/// An ordinary lost round: a 1 and a 2.
fn lost() -> Played {
    Played {
        outcome: "SIP_DRINK".into(),
        won: false,
        win_counter: 0,
        throws: vec![throw(&[1, 2])],
        was_eleven: false,
        is_eleven: false,
        all_perfect: false,
    }
}
fn threw(throws: Vec<Throw>) -> Played {
    Played { throws, ..lost() }
}
/// The win that brings the game's own streak to `n`.
fn won(n: i64) -> Played {
    Played {
        outcome: "WINNER".into(),
        won: true,
        win_counter: n,
        ..lost()
    }
}
fn fact(i: usize, played: Option<Played>) -> Fact {
    Fact {
        account_id: "joe".into(),
        game_id: "ABCD".into(),
        at: format!("2026-12-01 10:{:02}:{:02}.000000", i / 60, i % 60),
        played,
    }
}
fn after(rounds: Vec<Played>) -> Progress {
    let mut p = Progress::default();
    for (i, r) in rounds.into_iter().enumerate() {
        p.apply(&fact(i, Some(r)));
    }
    p
}
fn counted(key: &str, rounds: Vec<Played>) -> i64 {
    after(rounds).get(key)
}

#[test]
fn an_ordinary_round_counts_only_the_basics() {
    let p = after(vec![lost()]);
    let expected = [
        ("dice_rolled", 1),
        ("games_played", 1),
        ("outcome_sip_drink", 1),
        ("rounds_played", 1),
    ];
    assert_eq!(p.counts, expected.map(|(k, v)| (k.to_string(), v)).into());
}

#[test]
fn rolls_are_throws_and_every_outcome_has_its_own_count() {
    let outcomes = [
        "WINNER",
        "SIP_DRINK",
        "TIE",
        "FINISH_DRINK",
        "POOL",
        "SHOWER",
        "DUAL_WIELD",
        "HEAD_ON_TABLE",
        "WISH_PURCHASE",
        "COCKRING_HANDS",
        "DONT_LOSE",
    ];
    let round = |o: &&str| Played {
        outcome: o.to_string(),
        ..threw(vec![throw(&[2, 2]), throw(&[5])])
    };
    let p = after(outcomes.iter().map(round).collect());
    for o in outcomes {
        assert_eq!(p.get(&format!("outcome_{}", o.to_lowercase())), 1, "{o}");
    }
    assert_eq!(p.get("rounds_played"), 11);
    assert_eq!(p.get("dice_rolled"), 22);
}

#[test]
fn a_game_counts_once_a_day() {
    let mut p = Progress::default();
    let mut play = |at: &str, game: &str| {
        p.apply(&Fact {
            at: format!("{at}.000000"),
            game_id: game.into(),
            ..fact(0, Some(lost()))
        });
        p.get("games_played")
    };
    assert_eq!(play("2026-12-01 10:00:00", "ABCD"), 1);
    assert_eq!(play("2026-12-01 10:01:00", "ABCD"), 1);
    assert_eq!(play("2026-12-01 10:02:00", "WXYZ"), 2);
    assert_eq!(play("2026-12-01 10:03:00", "ABCD"), 2);
    assert_eq!(play("2026-12-02 10:00:00", "ABCD"), 3);
}

#[test]
fn watching_counts_apart() {
    let mut p = Progress::default();
    p.apply(&fact(0, None));
    assert_eq!(p.counts, [("rounds_spectated".to_string(), 1)].into());
}

#[test]
fn streaks_count_when_they_get_there() {
    let wins = |n| (1..=n).map(won).collect::<Vec<_>>();
    for (key, n) in [
        ("streak_3", 3),
        ("streak_5", 5),
        ("streak_8", 8),
        ("streak_10", 10),
        ("held_d12", 11),
        ("held_percentile", 15),
        ("streak_20", 20),
    ] {
        assert_eq!(counted(key, wins(n - 1)), 0, "{key}: one short");
        assert_eq!(counted(key, wins(n)), 1, "{key}");
        assert_eq!(counted(key, wins(n + 1)), 1, "{key}: once a streak");
        let twice = [wins(n), vec![lost()], wins(n)].concat();
        assert_eq!(counted(key, twice), 2, "{key}: again after losing");
    }
}

#[test]
fn best_streak_survives_a_loss_and_a_smaller_one() {
    let rounds = vec![won(1), won(2), lost(), won(1)];
    assert_eq!(counted("best_streak", rounds), 2);
}

#[test]
fn not_losing_keeps_a_streak_going() {
    let safe = Played {
        outcome: "DONT_LOSE".into(),
        win_counter: 2,
        ..lost()
    };
    let rounds = vec![won(1), won(2), safe, won(3)];
    assert_eq!(counted("streak_3", rounds), 1);
}

#[test]
fn wins_from_rounds_that_dont_count_cant_build_a_streak() {
    // Nine wins alone, then one against somebody
    assert_eq!(counted("best_streak", vec![won(10)]), 1);
    // Two wins, then a new game, where the streak starts again
    assert_eq!(counted("best_streak", vec![won(1), won(2), won(1)]), 2);
    assert_eq!(counted("streak_3", vec![won(1), won(2), won(1)]), 0);
}

#[test]
fn snake_eyes_are_two_ones_in_the_first_throw() {
    let snake = |t: Vec<Throw>| counted("snake_eyes", vec![threw(t)]);
    assert_eq!(snake(vec![throw(&[1, 1]), throw(&[5])]), 1);
    assert_eq!(snake(vec![throw(&[1, 2]), throw(&[1])]), 0);
    let death_one = with_death(throw(&[1, 2]), "D4", 1);
    assert_eq!(snake(vec![death_one]), 0, "the death die is no help");
}

#[test]
fn four_of_a_kind_leaves_out_ones_and_the_death_die() {
    let four = |t: Vec<Throw>| counted("four_of_a_kind", vec![threw(t)]);
    for v in 2..=6 {
        let pair = || throw(&[v, v]);
        assert_eq!(four(vec![pair(), throw(&[v]), throw(&[v])]), 1, "four {v}s");
        assert_eq!(four(vec![pair(), throw(&[v])]), 0, "three {v}s");
    }
    assert_eq!(four(vec![throw(&[1, 1]), throw(&[1]), throw(&[1])]), 0);
    let death = with_death(throw(&[4, 4]), "D6", 4);
    assert_eq!(four(vec![death, throw(&[4])]), 0);
}

#[test]
fn becoming_mr_eleven_and_defending_it() {
    let round = |was, is, throws| Played {
        was_eleven: was,
        is_eleven: is,
        ..threw(throws)
    };
    let eleven = || vec![throw(&[6, 5])];
    let p = after(vec![round(false, true, eleven())]);
    assert_eq!(p.get("became_mr_eleven"), 1);
    assert_eq!(p.get("eleven_as_mr_eleven"), 0);
    let p = after(vec![round(true, true, eleven())]);
    assert_eq!(p.get("became_mr_eleven"), 0);
    assert_eq!(p.get("eleven_as_mr_eleven"), 1);
    let kept = after(vec![round(true, true, vec![throw(&[6, 4])])]);
    assert_eq!(kept.get("eleven_as_mr_eleven"), 0);
    let missed = after(vec![round(false, false, eleven())]);
    assert_eq!(missed.get("became_mr_eleven"), 0);
}

#[test]
fn a_hundred_needs_the_death_die_and_the_highest_is_kept() {
    let round = |id, v| threw(vec![with_death(throw(&[6, 4]), id, v)]);
    assert_eq!(counted("total_100", vec![round("D10Percentile", 90)]), 1);
    assert_eq!(counted("total_100", vec![round("D10Percentile", 80)]), 0);
    let dice = ["D4", "D6", "D8", "D10", "D12", "D20", "D10Percentile"];
    for (i, id) in dice.into_iter().enumerate() {
        let rounds = vec![round(id, 4), round("D4", 4)];
        assert_eq!(counted("highest_death_die", rounds), i as i64 + 1, "{id}");
    }
}

#[test]
fn perfect_throws_in_a_row_run_across_rounds() {
    let p = |n| vec![threw(vec![perfect(&[1, 2]); n])];
    assert_eq!(counted("perfect_throws", p(4)), 4);
    assert_eq!(counted("perfect_3_in_a_row", p(2)), 0);
    assert_eq!(counted("perfect_3_in_a_row", p(5)), 1);
    assert_eq!(counted("perfect_3_in_a_row", p(6)), 2, "every three");
    assert_eq!(counted("perfect_5_in_a_row", p(4)), 0);
    assert_eq!(counted("perfect_5_in_a_row", p(10)), 1, "only the fifth");
    assert_eq!(counted("perfect_3_in_a_row", [p(2), p(1)].concat()), 1);
    let broken = [p(2), vec![lost()], p(1)].concat();
    assert_eq!(counted("perfect_3_in_a_row", broken), 0);
}

#[test]
fn perfect_throws_with_the_death_die() {
    let death = threw(vec![with_death(perfect(&[2, 2]), "D4", 3), perfect(&[5])]);
    assert_eq!(counted("perfect_death_throws", vec![death]), 1);
}

fn seat(id: &str, outcome: &str, wins: i64, throws: Vec<Throw>) -> Seat {
    Seat {
        id: id.into(),
        account_id: Some(format!("acc-{id}")),
        finished: Some(!outcome.is_empty()),
        win_counter: Some(wins),
        outcome: Some(outcome.into()),
        rolls: Some(throws),
    }
}
fn write(finished: bool, eleven: &str, players: Vec<Seat>) -> GameWrite {
    GameWrite {
        id: "ABCD".into(),
        modified_at: "2026-12-01 10:00:00.000000".into(),
        version: Some(1),
        meta_event_type: None,
        round_finished: Some(finished),
        mr_eleven: Some(eleven.into()),
        players: Some(players),
        spectators: None,
    }
}
fn open(eleven: &str) -> GameWrite {
    let seats = vec![seat("a", "", 2, vec![]), seat("b", "", 0, vec![])];
    write(false, eleven, seats)
}
fn done(eleven: &str) -> GameWrite {
    let a = seat("a", "WINNER", 3, vec![throw(&[6, 5])]);
    write(true, eleven, vec![a, seat("b", "SIP_DRINK", 0, vec![])])
}
fn played(facts: &[Fact], i: usize) -> &Played {
    facts[i].played.as_ref().expect("they played")
}

#[test]
fn only_the_write_that_ends_a_round_has_facts() {
    let facts = round_facts(&open("b"), &done("a"));
    assert_eq!(facts.len(), 2);
    let (a, b) = (played(&facts, 0), played(&facts, 1));
    assert!(a.won && a.is_eleven && !a.was_eleven);
    assert!(!b.won && b.was_eleven && !b.is_eleven);
    assert!(round_facts(&open(""), &open("")).is_empty());
    assert!(round_facts(&done(""), &done("")).is_empty(), "already over");
}

#[test]
fn nobody_holds_the_title_at_first() {
    let facts = round_facts(&open(""), &done(""));
    assert!(!played(&facts, 0).is_eleven && !played(&facts, 1).was_eleven);
}

#[test]
fn a_round_alone_counts_for_nothing_even_with_someone_watching() {
    let mut end = write(true, "", vec![seat("a", "WINNER", 3, vec![])]);
    end.spectators = Some(vec![Watcher {
        account_id: Some("w".into()),
    }]);
    assert!(round_facts(&open(""), &end).is_empty());
}

#[test]
fn someone_in_the_game_twice_counts_once_and_nobody_without_an_account() {
    let mut end = done("");
    end.players.as_mut().unwrap()[1].account_id = None;
    let joe = Some("acc-a".to_string());
    end.spectators = Some(vec![
        Watcher { account_id: joe },
        Watcher { account_id: None },
    ]);
    let facts = round_facts(&open(""), &end);
    assert_eq!(facts.len(), 1);
    assert_eq!(played(&facts, 0).outcome, "WINNER");
}

#[test]
fn a_firing_squad_is_four_or_more_with_a_perfect_throw_each() {
    let table = |throws: Vec<Throw>| {
        let seats = throws.into_iter().enumerate();
        let seats = seats.map(|(i, t)| seat(&i.to_string(), "TIE", 0, vec![t]));
        let end = write(true, "", seats.collect());
        played(&round_facts(&open(""), &end), 0).all_perfect
    };
    assert!(table(vec![perfect(&[1, 2]); 4]));
    assert!(!table(vec![perfect(&[1, 2]); 3]));
    let mut one_missed = vec![perfect(&[1, 2]); 4];
    one_missed[2] = throw(&[1, 2]);
    assert!(!table(one_missed));
    assert_eq!(
        counted(
            "all_perfect_rounds",
            vec![Played {
                all_perfect: true,
                ..lost()
            }]
        ),
        1
    );
}
