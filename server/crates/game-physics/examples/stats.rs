//! `cargo run -p game-physics --release --example stats`: how throws come out, for tuning.
use game_physics::codec::encode_frames;
use game_physics::{HZ, Inputs, throw_dice};

fn main() {
    for (name, inputs) in [
        (
            "soft",
            Inputs {
                intensity: 0.2,
                ..Inputs::default()
            },
        ),
        ("default", Inputs::default()),
        (
            "hard",
            Inputs {
                intensity: 1.0,
                ..Inputs::default()
            },
        ),
        (
            "perfect",
            Inputs {
                intensity: 1.0,
                perfect: true,
                aim: None,
            },
        ),
    ] {
        let (mut secs, mut bytes, mut hits, mut max_y) = (vec![], vec![], 0, 0f64);
        for seed in 0..50 {
            let t = throw_dice(&["D6", "D6"], &[], &inputs, seed);
            secs.push(t.frames.len() as f64 / HZ as f64);
            bytes.push(encode_frames(&t.frames).len());
            hits += t.hits.len();
            for f in &t.frames {
                for p in f {
                    max_y = max_y.max(p[1]);
                }
            }
        }
        secs.sort_by(f64::total_cmp);
        bytes.sort();
        println!(
            "{name:8} seconds p50 {:.2} max {:.2} | bytes p50 {} max {} | hits/throw {:.1} | peak height {:.1}",
            secs[25],
            secs[49],
            bytes[25],
            bytes[49],
            hits as f64 / 50.0,
            max_y
        );
    }
}
