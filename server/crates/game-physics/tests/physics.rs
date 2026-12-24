use std::time::Instant;

use game_physics::codec::{decode_frames, decode_rest, encode_frames, encode_rest};
use game_physics::shapes::{DIE_TYPES, shape, up_slot};
use game_physics::{Aim, Inputs, Still, TRAY_D, TRAY_W, throw_dice};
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
