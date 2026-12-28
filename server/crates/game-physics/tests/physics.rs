use std::time::Instant;

use game_physics::codec::{decode_frames, decode_rest, encode_frames, encode_rest};
use game_physics::shapes::{DIE_TYPES, qrot, shape, up_slot};
use game_physics::{Aim, ELEV, FAR_MARGIN, Inputs, Still, TRAY_D, TRAY_W, Throw, throw_dice};
use serde_json::Value;

/// The browser paints labels by slot index, so the slots must match its shapes exactly, in order.
#[test]
fn the_shapes_match_the_browsers() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/shapes.json")).expect("valid fixture");
    for die in DIE_TYPES {
        let want = &fixture[die];
        let got = shape(die);
        assert!(
            (want["radius"].as_f64().unwrap() - got.radius).abs() < 1e-12,
            "{die} radius"
        );
        let close = |a: &Value, b: &[[f64; 3]], what: &str| {
            let a = a.as_array().unwrap();
            assert_eq!(a.len(), b.len(), "{die} {what} count");
            for (x, y) in a.iter().zip(b) {
                for k in 0..3 {
                    assert!(
                        (x[k].as_f64().unwrap() - y[k]).abs() < 1e-9,
                        "{die} {what}: {x} vs {y:?}"
                    );
                }
            }
        };
        close(&want["vertices"], &got.vertices, "vertices");
        close(&want["slots"], &got.slots, "slots");
    }
}

#[test]
fn the_same_throw_gives_the_same_frames() {
    let inputs = Inputs {
        intensity: 0.8,
        perfect: false,
        aim: Some(Aim {
            fx: 0.3,
            fz: 0.8,
            dx: 0.4,
            dz: -0.9,
        }),
    };
    let a = throw_dice(&["D6", "D6", "D8"], &[], &inputs, 42);
    let b = throw_dice(&["D6", "D6", "D8"], &[], &inputs, 42);
    assert_eq!(encode_frames(&a.frames), encode_frames(&b.frames));
    assert_eq!(a.slots, b.slots);
    let c = throw_dice(&["D6", "D6", "D8"], &[], &inputs, 43);
    assert_ne!(
        encode_frames(&a.frames),
        encode_frames(&c.frames),
        "another seed, another throw"
    );
}

/// Every die must come to rest flat on the felt, inside the tray, clear of the others, with the slot
/// we report actually on top.
#[test]
fn every_die_lands_flat_inside_the_tray() {
    let throws = [
        vec!["D6", "D6"],
        vec!["D6"],
        vec!["D6", "D6", "D4"],
        vec!["D6", "D6", "D8"],
        vec!["D6", "D6", "D10"],
        vec!["D6", "D6", "D12"],
        vec!["D6", "D6", "D20"],
        vec!["D6", "D6", "D10Percentile"],
    ];
    let strengths = [
        Inputs {
            intensity: 0.15,
            ..Inputs::default()
        },
        Inputs::default(),
        Inputs {
            intensity: 1.0,
            ..Inputs::default()
        },
        Inputs {
            intensity: 1.0,
            perfect: true,
            aim: None,
        },
        Inputs {
            intensity: 0.7,
            perfect: false,
            aim: Some(Aim {
                fx: 0.9,
                fz: 0.2,
                dx: -1.0,
                dz: -0.3,
            }),
        },
    ];
    for dice in &throws {
        for inputs in &strengths {
            for seed in 0..6u32 {
                // a second throw lands among the first one's dice
                let first = throw_dice(&["D6", "D6"], &[], inputs, seed * 1000);
                let still: Vec<Still> = first
                    .rest()
                    .iter()
                    .map(|p| Still {
                        die: "D6".into(),
                        pose: *p,
                    })
                    .collect();
                let t = throw_dice(dice, &still, inputs, seed);
                let rest = t.rest();
                let mut placed: Vec<([f64; 7], f64)> = still
                    .iter()
                    .map(|s| (s.pose, shape(&s.die).radius))
                    .collect();
                for (i, die) in dice.iter().enumerate() {
                    let p = rest[i];
                    let s = shape(die);
                    let (slot, flatness) = up_slot(die, [p[3], p[4], p[5], p[6]]);
                    let ctx = format!("{dice:?} {inputs:?} seed {seed} die {i}: {p:?}");
                    assert_eq!(slot, t.slots[i], "{ctx}: reported slot is on top");
                    assert!(flatness > 0.99, "{ctx}: flat ({flatness})");
                    assert!(p[1] < s.radius * 1.05, "{ctx}: on the felt");
                    assert!(
                        p[0].abs() < TRAY_W / 2.0 && p[2].abs() < TRAY_D / 2.0,
                        "{ctx}: in the tray"
                    );
                    for (o, r) in &placed {
                        let gap = (p[0] - o[0]).hypot(p[2] - o[2]);
                        assert!(
                            gap > (s.radius + r) * 0.5,
                            "{ctx}: not inside another die ({gap})"
                        );
                    }
                    placed.push((p, s.radius));
                }
            }
        }
    }
}

#[test]
fn frames_stay_small_enough_to_send() {
    let perfect = Inputs {
        intensity: 1.0,
        perfect: true,
        aim: None,
    };
    let mut largest = 0;
    for seed in 0..20 {
        let t = throw_dice(&["D6", "D6", "D20"], &[], &perfect, seed);
        let text = encode_frames(&t.frames);
        largest = largest.max(text.len());
        // and they decode back to within the quantisation
        let back = decode_frames(&text, 3).expect("decodes");
        assert_eq!(back.len(), t.frames.len());
        for (a, b) in back.iter().flatten().zip(t.frames.iter().flatten()) {
            for k in 0..7 {
                assert!((a[k] - b[k]).abs() < 2e-3, "{a:?} vs {b:?}");
            }
        }
    }
    // API Gateway allows 128 KB a message and bills per 32 KB
    assert!(largest < 24_000, "a perfect throw is {largest} bytes");
}

#[test]
fn rest_round_trips() {
    let t = throw_dice(&["D6", "D6", "D4"], &[], &Inputs::default(), 7);
    let rest: Vec<_> = t
        .rest()
        .iter()
        .copied()
        .zip(t.slots.iter().copied())
        .collect();
    let back = decode_rest(&encode_rest(&rest)).expect("decodes");
    assert_eq!(back.len(), 3);
    for ((a, sa), (b, sb)) in back.iter().zip(&rest) {
        assert_eq!(sa, sb);
        for k in 0..7 {
            assert!((a[k] - b[k]).abs() < 2e-3);
        }
    }
    assert_eq!(decode_rest("not base64!"), None);
}

#[test]
fn a_throw_is_quick() {
    let start = Instant::now();
    let n = 20;
    for seed in 0..n {
        throw_dice(
            &["D6", "D6", "D12"],
            &[],
            &Inputs {
                intensity: 0.9,
                ..Inputs::default()
            },
            seed,
        );
    }
    let each = start.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
    println!("{each:.1} ms a throw");
    // generous: debug builds are many times slower than the release Lambda
    assert!(
        each < if cfg!(debug_assertions) { 500.0 } else { 20.0 },
        "{each:.1} ms a throw"
    );
}

// --- What a player sees ---

/// How far past the tray the other edges of the area are drawn: `bounds` in table.js.
const MARGIN: f64 = 0.05;
/// A gap any bigger can be seen: an area can be 4 times as wide as the tray, and the gap grows with it.
const LIMIT: f64 = 0.15;

/// How far a die is drawn from the left, right, far and near edges of the area.
fn edge_gaps(p: &[f64; 7], die: &str) -> [f64; 4] {
    let mut gaps = [f64::MAX; 4];
    for v in &shape(die).vertices {
        let c = qrot([p[3], p[4], p[5], p[6]], *v);
        let (x, z) = (p[0] + c[0], p[2] + c[2] - (p[1] + c[1]) / ELEV.tan());
        let corner = [
            x + TRAY_W / 2.0 + MARGIN,
            TRAY_W / 2.0 + MARGIN - x,
            z + TRAY_D / 2.0 + FAR_MARGIN,
            TRAY_D / 2.0 + MARGIN - z,
        ];
        gaps = std::array::from_fn(|i| gaps[i].min(corner[i]));
    }
    gaps
}

/// Every time a die turns back in a throw: how far the die was drawn from the edge it turned back from (positive is
/// short of the edge, negative is past it), or None if it came off another die. A spinning die that lands
/// can kick back the other way a little, wherever it is: those are counted apart (the second number).
fn bounces(t: &Throw, die: &str, still: &[Still]) -> (Vec<Option<f64>>, usize) {
    let (mut out, mut kicks) = (vec![], 0);
    for f in 1..t.frames.len() - 1 {
        for d in 0..t.frames[f].len() {
            let speed = |a: usize, k: usize| {
                (t.frames[a + 1][d][k] - t.frames[a][d][k]) * game_physics::HZ as f64
            };
            // (x is across the screen, z is down it)
            for k in [0, 2] {
                let (before, after) = (speed(f - 1, k), speed(f, k));
                if before * after > 0.0 || before.abs() < 1.5 || after.abs() < 1.5 {
                    continue;
                }
                // (the touch itself may be between two frames)
                let near_die = (f - 1..=f + 1).any(|f| {
                    let (p, frame) = (&t.frames[f][d], &t.frames[f]);
                    let others = frame.iter().enumerate().filter(|(i, _)| *i != d);
                    others
                        .map(|(_, o)| o)
                        .chain(still.iter().map(|s| &s.pose))
                        .any(|o| (0..3).map(|i| (p[i] - o[i]).powi(2)).sum::<f64>().sqrt() < 2.4)
                });
                // Which edge it turned back from, and the ones a spinning die could be turned by, rubbing along
                let (own, others) = match (k, before > 0.0) {
                    (0, false) => (0, [2, 3]),
                    (0, true) => (1, [2, 3]),
                    (_, false) => (2, [0, 1]),
                    (_, true) => (3, [0, 1]),
                };
                // (a corner can touch the frame before or after)
                let closest = |edge: usize| {
                    (f - 1..=f + 1)
                        .map(|f| edge_gaps(&t.frames[f][d], die)[edge])
                        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                        .expect("three frames")
                };
                let rubbed = others.map(closest).into_iter().find(|g| g.abs() <= LIMIT);
                let gap = rubbed
                    .filter(|_| closest(own) > LIMIT)
                    .unwrap_or(closest(own));
                let landing = (f - 1..=f + 1).any(|f| t.frames[f][d][1] < 1.2);
                if !near_die && gap > LIMIT && landing && before.abs().max(after.abs()) < 8.0 {
                    kicks += 1;
                    continue;
                }
                out.push((!near_die).then_some(gap));
            }
        }
    }
    (out, kicks)
}

#[test]
fn every_bounce_is_seen_at_an_edge() {
    let fling = Aim {
        fx: 0.5,
        fz: 0.8,
        dx: 0.3,
        dz: -0.95,
    };
    let sideways = Aim {
        fx: 0.2,
        fz: 0.6,
        dx: 0.95,
        dz: -0.3,
    };
    let mut bad = vec![];
    for (name, intensity, perfect, aim) in [
        ("tap", 0.3, false, None),
        ("hold", 0.6, false, None),
        ("full hold", 1.0, false, None),
        ("perfect", 1.0, true, None),
        ("fling", 0.6, false, Some(fling)),
        ("hard fling", 1.0, false, Some(fling)),
        ("side fling", 1.0, false, Some(sideways)),
    ] {
        let inputs = Inputs {
            intensity,
            perfect,
            aim,
        };
        let (mut gaps, mut off_dice, mut kicked) = (vec![], 0, 0);
        for seed in 0..400 {
            let first = throw_dice(&["D6", "D6"], &[], &inputs, seed);
            let still: Vec<Still> = first
                .rest()
                .iter()
                .map(|p| Still {
                    die: "D6".into(),
                    pose: *p,
                })
                .collect();
            let second = throw_dice(&["D6"], &still, &inputs, seed + 1000);
            let (a, b) = (bounces(&first, "D6", &[]), bounces(&second, "D6", &still));
            kicked += a.1 + b.1;
            for b in a.0.into_iter().chain(b.0) {
                match b {
                    Some(gap) => gaps.push(gap),
                    None => off_dice += 1,
                }
            }
        }
        gaps.sort_by(f64::total_cmp);
        let wrong = gaps.iter().filter(|g| g.abs() > LIMIT).count();
        let at = |q: f64| gaps[((gaps.len() - 1) as f64 * q) as usize];
        println!(
            "{name:10} {} bounces ({off_dice} more off dice, {kicked} landing kicks): {wrong} not at an edge; gap min {:.2}, p5 {:.2}, p50 {:.2}, p95 {:.2}, max {:.2}",
            gaps.len(),
            at(0.0),
            at(0.05),
            at(0.5),
            at(0.95),
            at(1.0)
        );
        if wrong > 0 || kicked * 200 > gaps.len() {
            bad.push(format!(
                "{name}: {wrong} of {}, and {kicked} landing kicks",
                gaps.len()
            ));
        }
    }
    assert!(bad.is_empty(), "bounces seen away from any edge: {bad:?}");
}
