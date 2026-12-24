//! The dice shapes, ported from website2's `js/lib/dicegeo.js` (`RAW`, `SIZE`, `hullFaces`, `SHAPES`).
//!
//! The browser paints a die's labels by slot index, so the slots here must come out in exactly the
//! same order as the browser's: the hull is found the same way, visiting point triples in the same
//! order. `tests/shapes.rs` checks the result against a dump of the browser's shapes.

use std::collections::HashMap;
use std::sync::OnceLock;

pub type V3 = [f64; 3];

pub struct Shape {
    pub vertices: Vec<V3>,
    /// The directions that can end up pointing up, each carrying one value: face normals, or for
    /// the d4 the vertex directions (you read the number at the top point).
    pub slots: Vec<V3>,
    /// Circumradius: the visual size, roughly equal across die types.
    pub radius: f64,
}

pub const DIE_TYPES: [&str; 7] = ["D4", "D6", "D8", "D10", "D12", "D20", "D10Percentile"];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V3) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn norm(a: V3) -> V3 {
    let l = len(a);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn raw(die: &str) -> Vec<V3> {
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let signs = [-1.0, 1.0];
    match die {
        "D4" => vec![
            [1.0, 1.0, 1.0],
            [1.0, -1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
        ],
        "D6" => signs
            .iter()
            .flat_map(|&x| signs.iter().flat_map(move |&y| signs.map(|z| [x, y, z])))
            .collect(),
        "D8" => vec![
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ],
        "D10" | "D10Percentile" => {
            let a = 0.105;
            let c36 = (std::f64::consts::PI / 5.0).cos();
            let h = a * (1.0 + c36) / (1.0 - c36);
            let mut v = vec![[0.0, h, 0.0], [0.0, -h, 0.0]];
            for k in 0..5 {
                let t = (k as f64 * 72.0) * std::f64::consts::PI / 180.0;
                let u = (k as f64 * 72.0 + 36.0) * std::f64::consts::PI / 180.0;
                v.push([t.cos(), a, t.sin()]);
                v.push([u.cos(), -a, u.sin()]);
            }
            v
        }
        "D12" => {
            let mut v: Vec<V3> = signs
                .iter()
                .flat_map(|&x| signs.iter().flat_map(move |&y| signs.map(|z| [x, y, z])))
                .collect();
            for a in signs {
                for b in signs {
                    v.push([0.0, a / phi, b * phi]);
                    v.push([a / phi, b * phi, 0.0]);
                    v.push([b * phi, 0.0, a / phi]);
                }
            }
            v
        }
        "D20" => {
            let mut v = vec![];
            for a in signs {
                for b in signs {
                    v.push([0.0, a, b * phi]);
                    v.push([a, b * phi, 0.0]);
                    v.push([b * phi, 0.0, a]);
                }
            }
            v
        }
        _ => panic!("unknown die {die}"),
    }
}

fn size(die: &str) -> f64 {
    1.3 * match die {
        "D4" => 0.95,
        "D6" => 0.78,
        "D8" => 0.85,
        "D10" | "D10Percentile" => 0.82,
        "D12" => 0.85,
        "D20" => 0.9,
        _ => panic!("unknown die {die}"),
    }
}

/// The outward normals of a convex point set's faces, in the order the browser's `hullFaces` finds them.
fn hull_normals(v: &[V3]) -> Vec<V3> {
    let eps = 1e-5;
    let mut seen: Vec<Vec<usize>> = vec![];
    let mut normals = vec![];
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            for k in j + 1..v.len() {
                let n = cross(sub(v[j], v[i]), sub(v[k], v[i]));
                if len(n) < 1e-9 {
                    continue;
                }
                let mut n = norm(n);
                let mut d = dot(n, v[i]);
                let (mut pos, mut neg) = (0, 0);
                for p in v {
                    let s = dot(n, *p) - d;
                    if s > eps {
                        pos += 1;
                    } else if s < -eps {
                        neg += 1;
                    }
                }
                if pos > 0 && neg > 0 {
                    continue;
                }
                if pos > 0 {
                    n = [-n[0], -n[1], -n[2]];
                    d = -d;
                }
                let on: Vec<usize> = (0..v.len())
                    .filter(|&idx| (dot(n, v[idx]) - d).abs() <= eps)
                    .collect();
                if seen.contains(&on) {
                    continue;
                }
                seen.push(on);
                normals.push(n);
            }
        }
    }
    normals
}

fn build(die: &str) -> Shape {
    let raw = raw(die);
    let r = raw.iter().map(|p| len(*p)).fold(0.0, f64::max);
    let s = size(die) / r;
    let vertices: Vec<V3> = raw.iter().map(|p| p.map(|x| x * s)).collect();
    let slots = if die == "D4" {
        vertices.iter().map(|v| norm(*v)).collect()
    } else {
        hull_normals(&vertices)
    };
    Shape {
        vertices,
        slots,
        radius: size(die),
    }
}

/// The shape of a die type (`D4` … `D20`, `D10Percentile`). Panics on an unknown type.
pub fn shape(die: &str) -> &'static Shape {
    static SHAPES: OnceLock<HashMap<&'static str, Shape>> = OnceLock::new();
    SHAPES
        .get_or_init(|| DIE_TYPES.iter().map(|&t| (t, build(t))).collect())
        .get(die)
        .unwrap_or_else(|| panic!("unknown die {die}"))
}

/// The slot pointing most nearly up for a body orientation `q` = [x, y, z, w], and how nearly
/// (1 = exactly flat).
pub fn up_slot(die: &str, q: [f64; 4]) -> (usize, f64) {
    // world up (0, 1, 0) rotated into the body's frame: conj(q) * up * q
    let local = qrot([-q[0], -q[1], -q[2], q[3]], [0.0, 1.0, 0.0]);
    let mut best = (0, -2.0);
    for (i, s) in shape(die).slots.iter().enumerate() {
        let d = dot(*s, local);
        if d > best.1 {
            best = (i, d);
        }
    }
    best
}

// --- quaternion helpers ([x, y, z, w]), as in dicegeo.js ---
pub(crate) type Q = [f64; 4];

pub(crate) fn qmul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
pub(crate) fn qrot(q: Q, v: V3) -> V3 {
    let p = qmul(
        qmul(q, [v[0], v[1], v[2], 0.0]),
        [-q[0], -q[1], -q[2], q[3]],
    );
    [p[0], p[1], p[2]]
}
pub(crate) fn qnorm(q: Q) -> Q {
    let l = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    let l = if l == 0.0 { 1.0 } else { l };
    q.map(|v| v / l)
}
/// The shortest rotation taking unit vector `a` onto unit vector `b`.
pub(crate) fn qbetween(a: V3, b: V3) -> Q {
    let d = dot(a, b);
    if d < -0.9999 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let c = cross(a, b);
    qnorm([c[0], c[1], c[2], 1.0 + d])
}
pub(crate) fn slerp(a: Q, b: Q, t: f64) -> Q {
    let mut b = b;
    let mut d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if d < 0.0 {
        b = b.map(|v| -v);
        d = -d;
    }
    if d > 0.9995 {
        return qnorm([0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t));
    }
    let th = d.acos();
    let (s0, s1) = (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin());
    [0, 1, 2, 3].map(|i| a[i] * s0 + b[i] * s1)
}
