//! One throw, simulated to rest. A port of `simulate`, `throwDice`, `restFlat` and `trimStill` from
//! website2's `js/lib/dicegeo.js` and `js/lib/table.js`, on Rapier instead of cannon.js.
//!
//! Everything happens in one player's tray: x from -TRAY_W/2 to TRAY_W/2 (left to right on screen),
//! z from -TRAY_D/2 to TRAY_D/2 (top to bottom), y up from the felt. Every phone draws the tray
//! scaled to fit that player's area, so the same numbers look the same everywhere.

use rapier3d::prelude::*;

use crate::shapes::{Q, V3, dot, qbetween, qmul, qnorm, qrot, shape, slerp, up_slot};

/// The tray's width and depth, in table units: about the size of your own area on a typical phone.
pub const TRAY_W: f64 = 8.4;
pub const TRAY_D: f64 = 10.6;
/// Steps per second of the simulation. Frames are sent at half that (`HZ`).
const STEP_HZ: usize = 60;
pub const HZ: usize = 30;

/// A die's place: [x, y, z, qx, qy, qz, qw], tray coordinates.
pub type Pose = [f64; 7];

/// Where and how hard the phone threw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    /// 0..1: how hard (shake strength, how long the button was held, or how fast the fling).
    pub intensity: f64,
    /// Let go at the very top of the strength sweep: thrown way up, near-rubber bounce.
    pub perfect: bool,
    /// A fling: where the finger let go and which way it was moving.
    pub aim: Option<Aim>,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            intensity: 0.6,
            perfect: false,
            aim: None,
        }
    }
}

/// `fx`, `fz`: where the finger let go, as fractions of the tray (0..1, left to right and top to
/// bottom). `dx`, `dz`: the direction it was flicked, a unit vector on the felt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    pub fx: f64,
    pub fz: f64,
    pub dx: f64,
    pub dz: f64,
}

/// A die already lying in the tray: an obstacle this throw bounces off.
#[derive(Debug, Clone, PartialEq)]
pub struct Still {
    pub die: String,
    pub pose: Pose,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Throw {
    /// `HZ` frames a second, one pose per thrown die in each. The last frame is where they rest.
    pub frames: Vec<Vec<Pose>>,
    /// Dice hitting something: (frame, strength 0..1), at most one a frame, for the click sounds.
    pub hits: Vec<(usize, f64)>,
    /// The slot of each die that ended up on top: the face the decided value is painted on.
    pub slots: Vec<usize>,
}

impl Throw {
    /// Where each thrown die came to rest.
    pub fn rest(&self) -> &[Pose] {
        self.frames.last().map(Vec::as_slice).unwrap_or(&[])
    }
}

/// The tray's walls, as the browser's `bounds()` would give them.
#[derive(Debug, Clone, Copy)]
struct Zone {
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
}

const ZONE: Zone = Zone {
    x0: -TRAY_W / 2.0,
    x1: TRAY_W / 2.0,
    z0: -TRAY_D / 2.0,
    z1: TRAY_D / 2.0,
};

/// mulberry32, as in dicegeo.js: a small seeded generator, so the same seed gives the same throw.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Throws `dice` (die types, e.g. `["D6", "D6", "D4"]`) into a tray that already holds `still`.
/// The same arguments always give the same throw.
pub fn throw_dice(dice: &[&str], still: &[Still], inputs: &Inputs, seed: u32) -> Throw {
    let inputs = clamp_inputs(inputs);
    // Retry a few seeds until every die lands flat on the felt (no stacking or leaning)
    let mut first = None;
    for k in 0..6u32 {
        let run = simulate(
            dice,
            still,
            &inputs,
            seed.wrapping_add(k.wrapping_mul(7919)),
        );
        if run.tidy {
            return finish(run, dice, still);
        }
        first.get_or_insert(run);
    }
    finish(first.expect("ran at least once"), dice, still)
}

fn clamp_inputs(i: &Inputs) -> Inputs {
    let fin = |v: f64, lo: f64, hi: f64, or: f64| if v.is_finite() { v.clamp(lo, hi) } else { or };
    Inputs {
        intensity: fin(i.intensity, 0.0, 1.0, 0.6),
        perfect: i.perfect,
        aim: i.aim.map(|a| {
            let (dx, dz) = (fin(a.dx, -1.0, 1.0, 0.0), fin(a.dz, -1.0, 1.0, -1.0));
            let l = dx.hypot(dz);
            let (dx, dz) = if l > 1e-6 {
                (dx / l, dz / l)
            } else {
                (0.0, -1.0)
            };
            Aim {
                fx: fin(a.fx, 0.0, 1.0, 0.5),
                fz: fin(a.fz, 0.0, 1.0, 0.9),
                dx,
                dz,
            }
        }),
    }
}

struct Run {
    frames: Vec<Vec<Pose>>,
    hits: Vec<(usize, f64)>,
    tidy: bool,
}

fn v3(v: Vector) -> V3 {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}
fn vec(v: V3) -> Vector {
    Vector::new(v[0] as f32, v[1] as f32, v[2] as f32)
}
fn hull(die: &str) -> Vec<Vector> {
    shape(die).vertices.iter().map(|v| vec(*v)).collect()
}

fn simulate(dice: &[&str], still: &[Still], inputs: &Inputs, seed: u32) -> Run {
    let Inputs {
        intensity,
        perfect,
        aim,
    } = *inputs;
    let max_seconds = if perfect { 9 } else { 6 };
    let mut rand = Rng(seed);
    let mut world = PhysicsWorld::new();
    world.gravity = Vector::new(0.0, -32.0, 0.0);
    world.integration_parameters.dt = 1.0 / STEP_HZ as f32;

    // power: 0 up to 70% strength, rising to 1 at full strength. A full-power throw goes higher and bounces more.
    let power = ((intensity - 0.7) / 0.3).clamp(0.0, 1.0);
    let friction = 0.25;
    let restitution = if perfect { 0.82 } else { 0.38 + 0.3 * power } as f32;
    let material = |c: ColliderBuilder| c.friction(friction).restitution(restitution);

    // the felt and four walls
    let z = ZONE;
    for (normal, at) in [
        (Vector::Y, Vector::ZERO),
        (Vector::X, Vector::new(z.x0 as f32, 0.0, 0.0)),
        (-Vector::X, Vector::new(z.x1 as f32, 0.0, 0.0)),
        (Vector::Z, Vector::new(0.0, 0.0, z.z0 as f32)),
        (-Vector::Z, Vector::new(0.0, 0.0, z.z1 as f32)),
    ] {
        let wall =
            ColliderBuilder::halfspace(rapier3d::na::Unit::new_unchecked(normal)).translation(at);
        world.insert_collider(material(wall), None);
    }
    for s in still {
        let p = s.pose;
        let pose = Pose3::from_parts(
            vec([p[0], p[1], p[2]]),
            Rotation::from_xyzw(p[3] as f32, p[4] as f32, p[5] as f32, p[6] as f32).normalize(),
        );
        let body = world.insert_body(RigidBodyBuilder::fixed().pose(pose));
        let collider = ColliderBuilder::convex_hull(&hull(&s.die)).expect("dice are convex");
        world.insert_collider(material(collider), Some(body));
    }

    // cannon.js damps by (1 - d) per second; Rapier by 1 / (1 + d·dt) per step. This matches its 0.12.
    let damping = -(1.0f32 - 0.12).ln();
    let (cx, w, depth) = ((z.x0 + z.x1) / 2.0, z.x1 - z.x0, z.z1 - z.z0);
    let n = dice.len() as f64;
    let bodies: Vec<RigidBodyHandle> = dice
        .iter()
        .enumerate()
        .map(|(i, die)| {
            let i = i as f64;
            let spread = if aim.is_some() {
                (i - (n - 1.0) / 2.0) * 0.7
            } else {
                (i - (n - 1.0) / 2.0) * 0.9
            };
            let (start_x, start_z) = match aim {
                Some(a) => (
                    z.x0 + a.fx * w,
                    (z.z0 + a.fz * depth).clamp(z.z0 + 1.2, z.z1 - 0.9),
                ),
                None => (cx, z.z1 - 0.9),
            };
            let jitter = (rand.next() - 0.5) * w * if aim.is_some() { 0.08 } else { 0.3 };
            let x = (start_x + spread + jitter).clamp(z.x0 + 0.5, z.x1 - 0.5);
            let y = 1.2 + 1.5 * intensity + rand.next() * 0.6;
            let q = qnorm([
                rand.next() - 0.5,
                rand.next() - 0.5,
                rand.next() - 0.5,
                rand.next() - 0.5,
            ]);
            let speed = (5.0 + 16.0 * intensity) * if perfect { 1.7 } else { 1.0 };
            let lift = 1.0
                + 5.0 * intensity * rand.next()
                + 8.0 * power * (0.7 + 0.3 * rand.next())
                + if perfect {
                    16.0 + 6.0 * rand.next()
                } else {
                    0.0
                };
            let reach = (depth / 3.0).min(1.0);
            let velocity = match aim {
                Some(a) => [
                    speed * a.dx + (rand.next() - 0.5) * 1.5,
                    lift,
                    speed * a.dz * (0.85 + 0.15 * rand.next()) * reach,
                ],
                None => [
                    (rand.next() - 0.5) * speed * 0.5,
                    lift,
                    -speed * (0.6 + 0.4 * rand.next()) * reach,
                ],
            };
            let spin = (8.0 + 30.0 * intensity) * if perfect { 1.8 } else { 1.0 };
            let spin = [0, 1, 2].map(|_| (rand.next() - 0.5) * 2.0 * spin);
            let pose = Pose3::from_parts(
                vec([x, y, start_z]),
                Rotation::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32),
            );
            let body = RigidBodyBuilder::dynamic()
                .pose(pose)
                .linvel(vec(velocity))
                .angvel(vec(spin))
                .linear_damping(damping)
                .angular_damping(damping)
                .can_sleep(false)
                .ccd_enabled(true);
            let body = world.insert_body(body);
            let collider = ColliderBuilder::convex_hull(&hull(die))
                .expect("dice are convex")
                .mass(1.0);
            world.insert_collider(material(collider), Some(body));
            body
        })
        .collect();

    let pose_of = |world: &PhysicsWorld, h: RigidBodyHandle| -> Pose {
        let b = &world.bodies[h];
        let (t, r) = (b.translation(), b.rotation());
        [
            f64::from(t.x),
            f64::from(t.y),
            f64::from(t.z),
            f64::from(r.x),
            f64::from(r.y),
            f64::from(r.z),
            f64::from(r.w),
        ]
    };
    let gravity_dv = v3(world.gravity * world.integration_parameters.dt);
    let mut frames = vec![];
    let mut hits = vec![];
    let mut calm = 0;
    let mut before: Vec<V3> = bodies
        .iter()
        .map(|&h| v3(world.bodies[h].linvel()))
        .collect();
    for f in 0..max_seconds * STEP_HZ {
        world.step();
        frames.push(bodies.iter().map(|&h| pose_of(&world, h)).collect());
        // A sudden change of velocity (beyond gravity's) is a die hitting something. A bounce changes the
        // velocity by about 1.4x the speed it hit at, which is what cannon.js reported.
        let mut impact = 0.0f64;
        let mut moving = false;
        for (k, &h) in bodies.iter().enumerate() {
            let b = &world.bodies[h];
            let v = v3(b.linvel());
            let dv = [0, 1, 2].map(|i| v[i] - before[k][i] - gravity_dv[i]);
            impact = impact.max(dot(dv, dv).sqrt() / 1.4);
            before[k] = v;
            moving |= b.linvel().length() > 0.12 || b.angvel().length() > 0.25;
        }
        if impact > 1.2 {
            hits.push((f, (impact / 14.0).min(1.0)));
        }
        calm = if moving { 0 } else { calm + 1 };
        if calm > 10 {
            break;
        }
    }
    let last = frames.last().expect("at least one step");
    let tidy = dice.iter().zip(last).all(|(die, p): (&&str, &Pose)| {
        let (_, flatness) = up_slot(die, [p[3], p[4], p[5], p[6]]);
        flatness > 0.9
            && p[1] < shape(die).radius * 1.05
            && p[0] > z.x0
            && p[0] < z.x1
            && p[2] > z.z0
            && p[2] < z.z1
    });
    Run { frames, hits, tidy }
}

/// Settle any leaning die flat, trim the stillness off the end, and drop to `HZ` frames a second.
fn finish(mut run: Run, dice: &[&str], still: &[Still]) -> Throw {
    rest_flat(&mut run.frames, dice, still);
    trim_still(&mut run.frames);
    let step = STEP_HZ / HZ;
    let last = run.frames.len() - 1;
    let frames: Vec<Vec<Pose>> = run
        .frames
        .iter()
        .enumerate()
        .filter(|(i, _)| i % step == 0 || *i == last)
        .map(|(_, f)| f.clone())
        .collect();
    let hits = run
        .hits
        .into_iter()
        .filter(|&(f, _)| f <= last)
        .map(|(f, s)| (f / step, s))
        .collect();
    let rest = frames.last().expect("at least one frame");
    let slots = dice
        .iter()
        .zip(rest)
        .map(|(die, p)| up_slot(die, [p[3], p[4], p[5], p[6]]).0)
        .collect();
    Throw {
        frames,
        hits,
        slots,
    }
}

/// Any die left leaning (against a wall, on another die, or balanced on an edge) is eased down onto
/// its nearest face over a few extra frames, so every die always ends flat on the felt and readable.
fn rest_flat(frames: &mut Vec<Vec<Pose>>, dice: &[&str], still: &[Still]) {
    let last = frames.last().expect("at least one frame").clone();
    let z = ZONE;
    struct Fix {
        q: Q,
        target: Q,
        pos: V3,
    }
    let mut fix: Vec<Option<Fix>> = vec![];
    for (i, die) in dice.iter().enumerate() {
        let p = last[i];
        let q = [p[3], p[4], p[5], p[6]];
        let s = shape(die);
        let (slot, _) = up_slot(die, q);
        let up = qrot(q, s.slots[slot]);
        let target = qnorm(qmul(qbetween(up, [0.0, 1.0, 0.0]), q));
        let rest = -s
            .vertices
            .iter()
            .map(|v| qrot(target, *v)[1])
            .fold(f64::INFINITY, f64::min);
        let (mut x, mut zz) = (p[0], p[2]);
        // a die that was propped on another one slides off it (the still dice from earlier throws included)
        let others = last
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(j, o)| match fix.get(j) {
                Some(Some(f)) => (f.pos[0], f.pos[2], true),
                _ => (o[0], o[2], j < i),
            })
            .chain(still.iter().map(|s| (s.pose[0], s.pose[2], true)));
        for (ox, oz, settled) in others.collect::<Vec<_>>() {
            let (dx, dz) = (x - ox, zz - oz);
            let dist = dx.hypot(dz);
            let need = s.radius * 1.25;
            if dist < need && (p[1] > rest + 0.05 || settled) {
                let k = need / if dist > 0.0 { dist } else { 1.0 };
                x = ox + if dist > 0.0 { dx } else { 1.0 } * k;
                zz = oz + if dist > 0.0 { dz } else { 0.0 } * k;
            }
        }
        let m = s.radius * 0.75;
        x = x.clamp(z.x0 + m, z.x1 - m);
        zz = zz.clamp(z.z0 + m, z.z1 - m);
        let off = (p[1] - rest).abs() > 0.02
            || (x - p[0]).abs() > 0.01
            || (zz - p[2]).abs() > 0.01
            || dot(up, [0.0, 1.0, 0.0]) < 0.999;
        fix.push(off.then_some(Fix {
            q,
            target,
            pos: [x, rest, zz],
        }));
    }
    if fix.iter().all(Option::is_none) {
        return;
    }
    let n = 12;
    for k in 1..=n {
        let t = f64::from(k) / f64::from(n);
        let e = t * t * (3.0 - 2.0 * t);
        frames.push(
            last.iter()
                .zip(&fix)
                .map(|(p, f)| match f {
                    None => *p,
                    Some(f) => {
                        let q = slerp(f.q, f.target, e);
                        [
                            p[0] + (f.pos[0] - p[0]) * e,
                            p[1] + (f.pos[1] - p[1]) * e,
                            p[2] + (f.pos[2] - p[2]) * e,
                            q[0],
                            q[1],
                            q[2],
                            q[3],
                        ]
                    }
                })
                .collect(),
        );
    }
}

/// The dice are still for a while before the rest test passes. End a few frames after the last visible
/// movement, on the true final pose, so the result shows as soon as the dice look still.
fn trim_still(frames: &mut Vec<Vec<Pose>>) {
    let mut last = 0;
    for i in 1..frames.len() {
        let moved = frames[i].iter().zip(&frames[i - 1]).any(|(d, p)| {
            (d[0] - p[0]).hypot(d[1] - p[1]).hypot(d[2] - p[2]) > 0.01
                || (d[3] * p[3] + d[4] * p[4] + d[5] * p[5] + d[6] * p[6]).abs() < 0.99998
        });
        if moved {
            last = i;
        }
    }
    let end = frames.len().min(last + 4);
    if end < frames.len() {
        let fin = frames.last().expect("at least one frame").clone();
        frames.truncate(end);
        frames[end - 1] = fin;
    }
}
