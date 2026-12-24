//! Compact encodings for the wire and the game item: little-endian int16s in base64.
//!
//! A pose is 7 int16s: x, y, z in 1/500ths of a table unit (±65 units: a perfect throw goes up about 45), then the quaternion's
//! x, y, z, w scaled by 32767. `throw` frames are the poses of every thrown die, frame after frame;
//! `rest` is each die's resting pose followed by one int16 for its top slot.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::sim::Pose;

const POS: f64 = 500.0;
const ROT: f64 = 32767.0;

fn put(out: &mut Vec<u8>, v: f64) {
    let v = v.round().clamp(-32768.0, 32767.0) as i16;
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_pose(out: &mut Vec<u8>, p: &Pose) {
    for (i, v) in p.iter().enumerate() {
        put(out, v * if i < 3 { POS } else { ROT });
    }
}

fn values(text: &str) -> Option<Vec<f64>> {
    let bytes = STANDARD.decode(text).ok()?;
    if bytes.len() % 2 != 0 {
        return None;
    }
    Some(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| f64::from(i16::from_le_bytes(*c)))
            .collect(),
    )
}

fn pose(v: &[f64]) -> Pose {
    std::array::from_fn(|i| v[i] / if i < 3 { POS } else { ROT })
}

/// Every frame's poses, one after another.
pub fn encode_frames(frames: &[Vec<Pose>]) -> String {
    let mut out = vec![];
    for p in frames.iter().flatten() {
        put_pose(&mut out, p);
    }
    STANDARD.encode(out)
}

/// The inverse of [`encode_frames`], given how many dice each frame holds.
pub fn decode_frames(text: &str, dice: usize) -> Option<Vec<Vec<Pose>>> {
    let v = values(text)?;
    if dice == 0 || v.len() % (7 * dice) != 0 {
        return None;
    }
    Some(
        v.chunks_exact(7 * dice)
            .map(|f| f.as_chunks::<7>().0.iter().map(|p| pose(p)).collect())
            .collect(),
    )
}

/// Each die's resting pose and top slot.
pub fn encode_rest(rest: &[(Pose, usize)]) -> String {
    let mut out = vec![];
    for (p, slot) in rest {
        put_pose(&mut out, p);
        put(&mut out, *slot as f64);
    }
    STANDARD.encode(out)
}

/// The inverse of [`encode_rest`]. None if it isn't one.
pub fn decode_rest(text: &str) -> Option<Vec<(Pose, usize)>> {
    let v = values(text)?;
    if v.len() % 8 != 0 {
        return None;
    }
    Some(
        v.as_chunks::<8>()
            .0
            .iter()
            .map(|c| (pose(c), c[7].max(0.0) as usize))
            .collect(),
    )
}
