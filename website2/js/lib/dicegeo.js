// Dice shapes and physics, independent of rendering so it can be tested in Node.
// Each die: vertices, faces (CCW from outside), and "slots" (directions that can
// end up pointing up, each carrying a value). For the d4 the slots are vertices
// (you read the number at the top point); for every other die they are faces.

const PHI = (1 + Math.sqrt(5)) / 2;

const RAW = {
  D4: [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]],
  D6: [-1, 1].flatMap((x) => [-1, 1].flatMap((y) => [-1, 1].map((z) => [x, y, z]))),
  D8: [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]],
  D10: (() => {
    const a = 0.105, c36 = Math.cos(Math.PI / 5), h = a * (1 + c36) / (1 - c36);
    const v = [[0, h, 0], [0, -h, 0]];
    for (let k = 0; k < 5; k++) {
      const t = (k * 72) * Math.PI / 180, u = (k * 72 + 36) * Math.PI / 180;
      v.push([Math.cos(t), a, Math.sin(t)], [Math.cos(u), -a, Math.sin(u)]);
    }
    return v;
  })(),
  D12: [
    ...[-1, 1].flatMap((x) => [-1, 1].flatMap((y) => [-1, 1].map((z) => [x, y, z]))),
    ...[-1, 1].flatMap((a) => [-1, 1].flatMap((b) => [[0, a / PHI, b * PHI], [a / PHI, b * PHI, 0], [b * PHI, 0, a / PHI]])),
  ],
  D20: [-1, 1].flatMap((a) => [-1, 1].flatMap((b) => [[0, a, b * PHI], [a, b * PHI, 0], [b * PHI, 0, a]])),
};
RAW.D10Percentile = RAW.D10;

// Rough visual size (circumradius) so different dice look about the same size.
const SIZE = Object.fromEntries(Object.entries({ D4: 0.95, D6: 0.78, D8: 0.85, D10: 0.82, D10Percentile: 0.82, D12: 0.85, D20: 0.9 }).map(([k, v]) => [k, v * 1.3]));

export const VALUES = {
  D4: [1, 2, 3, 4], D6: [1, 2, 3, 4, 5, 6], D8: [1, 2, 3, 4, 5, 6, 7, 8],
  D10: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], D12: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
  D20: Array.from({ length: 20 }, (_, i) => i + 1), D10Percentile: [0, 10, 20, 30, 40, 50, 60, 70, 80, 90],
};

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const len = (a) => Math.hypot(a[0], a[1], a[2]);
const norm = (a) => { const l = len(a); return [a[0] / l, a[1] / l, a[2] / l]; };

// Find the faces of a convex point set: planes through 3 points with every other point behind.
function hullFaces(V) {
  const faces = new Map(), eps = 1e-6 * 10;
  for (let i = 0; i < V.length; i++) for (let j = i + 1; j < V.length; j++) for (let k = j + 1; k < V.length; k++) {
    let n = cross(sub(V[j], V[i]), sub(V[k], V[i]));
    if (len(n) < 1e-9) continue;
    n = norm(n);
    let d = dot(n, V[i]), pos = 0, neg = 0;
    for (const p of V) { const s = dot(n, p) - d; if (s > eps) pos++; else if (s < -eps) neg++; }
    if (pos && neg) continue;
    if (pos) { n = n.map((x) => -x); d = -d; }
    const on = V.map((p, idx) => [p, idx]).filter(([p]) => Math.abs(dot(n, p) - d) <= eps).map(([, idx]) => idx);
    const key = on.slice().sort((a, b) => a - b).join(',');
    if (faces.has(key)) continue;
    // order counter-clockwise seen from outside
    const c = on.reduce((acc, idx) => [acc[0] + V[idx][0] / on.length, acc[1] + V[idx][1] / on.length, acc[2] + V[idx][2] / on.length], [0, 0, 0]);
    const u = norm(sub(V[on[0]], c)), w = cross(n, u);
    on.sort((a, b) => {
      const pa = sub(V[a], c), pb = sub(V[b], c);
      return Math.atan2(dot(pa, w), dot(pa, u)) - Math.atan2(dot(pb, w), dot(pb, u));
    });
    faces.set(key, { idx: on, normal: n });
  }
  return [...faces.values()];
}

export const SHAPES = {};
for (const [type, raw] of Object.entries(RAW)) {
  const r = Math.max(...raw.map(len)), s = SIZE[type] / r;
  const vertices = raw.map((p) => p.map((x) => x * s));
  const faces = hullFaces(vertices);
  const slots = type === 'D4'
    ? vertices.map((v) => norm(v))
    : faces.map((f) => f.normal);
  SHAPES[type] = { type, vertices, faces, slots, radius: SIZE[type] };
}

// Small seeded PRNG so a roll can be replayed.
export function rng(seed) {
  let a = seed >>> 0;
  return () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
}

// Which slot points up for a body orientation q = {x,y,z,w}.
export function upSlot(type, q) {
  // rotate world up (0,1,0) into body space: conj(q) * up
  const { x, y, z, w } = q;
  const ix = -x, iy = -y, iz = -z;
  // v' = q^-1 * v * q for v=(0,1,0)
  const vx = 0, vy = 1, vz = 0;
  const tx = 2 * (iy * vz - iz * vy), ty = 2 * (iz * vx - ix * vz), tz = 2 * (ix * vy - iy * vx);
  const local = [vx + w * tx + (iy * tz - iz * ty), vy + w * ty + (iz * tx - ix * tz), vz + w * tz + (ix * ty - iy * tx)];
  let best = 0, bestDot = -2;
  SHAPES[type].slots.forEach((s, i) => { const d = dot(s, local); if (d > bestDot) { bestDot = d; best = i; } });
  return { slot: best, flatness: bestDot };
}

/**
 * Simulate one throw into a zone. Returns recorded frames for playback.
 * zone: {x0,x1,z0,z1}; still: [{type,p:[x,y,z],q:{x,y,z,w}}]; dice: [type...]
 * intensity 0..1 (how hard the phone was shaken).
 */
/** A force field's wall: a ring of tall thin panels round (x, z) with radius R. */
export function fenceBodies(CANNON, { x, z, R, h = 3.2 }, material) {
  const n = 28, out = [], half = (Math.PI * R / n) * 1.08;
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2, b = new CANNON.Body({ mass: 0, material });
    b.addShape(new CANNON.Box(new CANNON.Vec3(half, h / 2, 0.06)));
    b.position.set(x + Math.cos(a) * R, h / 2, z + Math.sin(a) * R);
    b.quaternion.setFromAxisAngle(new CANNON.Vec3(0, 1, 0), -a + Math.PI / 2);
    out.push(b);
  }
  return out;
}

export function simulate(CANNON, { zone, still = [], dice, intensity = 0.5, seed = 1, maxSeconds = 6, from = 'bottom', stagger = 0, gentle = false, aim = null, fences = [], perfect = false }) {
  if (gentle) return settleGently(CANNON, { zone, still, dice, seed });
  if (perfect) maxSeconds = Math.max(maxSeconds, 9);   // (a perfect throw takes a while to come back down)
  const dir = from === 'top' ? 1 : -1;   // dice travel up the screen (-z) or down it (+z)
  const rand = rng(seed);
  const world = new CANNON.World();
  world.gravity.set(0, -32, 0);
  world.allowSleep = false;
  world.broadphase = new CANNON.NaiveBroadphase();
  world.solver.iterations = 12;
  const mat = new CANNON.Material('dice');
  // power: 0 up to 70% strength, rising to 1 at full strength. A full-power throw goes higher and bounces more.
  const power = Math.max(0, Math.min(1, (intensity - 0.7) / 0.3));
  // a pixel-perfect throw (let go right at the top of the strength sweep): way over the top, near-rubber bounce
  world.addContactMaterial(new CANNON.ContactMaterial(mat, mat, { friction: 0.25, restitution: perfect ? 0.82 : 0.38 + 0.3 * power }));

  const floor = new CANNON.Body({ mass: 0, material: mat });
  floor.addShape(new CANNON.Plane());
  floor.quaternion.setFromAxisAngle(new CANNON.Vec3(1, 0, 0), -Math.PI / 2);
  world.addBody(floor);
  const wall = (pos, axis, angle) => {
    const b = new CANNON.Body({ mass: 0, material: mat });
    b.addShape(new CANNON.Plane());
    b.position.set(...pos);
    b.quaternion.setFromAxisAngle(new CANNON.Vec3(...axis), angle);
    world.addBody(b);
  };
  wall([zone.x0, 0, 0], [0, 1, 0], Math.PI / 2);
  wall([zone.x1, 0, 0], [0, 1, 0], -Math.PI / 2);
  wall([0, 0, zone.z0], [0, 1, 0], 0);
  wall([0, 0, zone.z1], [0, 1, 0], Math.PI);

  const shapeOf = (type) => {
    const S = SHAPES[type];
    return new CANNON.ConvexPolyhedron(S.vertices.map((v) => new CANNON.Vec3(...v)), S.faces.map((f) => f.idx.slice()));
  };
  // force fields on the table: round walls the throw has to bounce off
  for (const f of fences) for (const b of fenceBodies(CANNON, f, mat)) world.addBody(b);
  for (const s of still) {
    const b = new CANNON.Body({ mass: 0, material: mat });
    b.addShape(shapeOf(s.type));
    b.position.set(...s.p); b.quaternion.set(s.q.x, s.q.y, s.q.z, s.q.w);
    world.addBody(b);
  }

  const cx = (zone.x0 + zone.x1) / 2, w = zone.x1 - zone.x0, dpt = zone.z1 - zone.z0;
  let impact = 0;
  const bodies = dice.map((type, i) => {
    const b = new CANNON.Body({ mass: 1, material: mat, linearDamping: 0.12, angularDamping: 0.12 });
    b.addShape(shapeOf(type));
    const spread = aim ? (i - (dice.length - 1) / 2) * 0.7 : stagger ? (i % 2 ? 0.55 : -0.55) * Math.min(1, w / 3) : (i - (dice.length - 1) / 2) * 0.9;
    const startX = aim ? zone.x0 + aim.fx * w : cx, startZ = aim ? Math.min(zone.z1 - 0.9, Math.max(zone.z0 + 1.2, zone.z0 + aim.fz * dpt)) : (dir < 0 ? zone.z1 - 0.9 : zone.z0 + 0.9);
    b.position.set(Math.min(zone.x1 - 0.5, Math.max(zone.x0 + 0.5, startX + spread + (rand() - 0.5) * w * (aim ? 0.08 : 0.3))), 1.2 + 1.5 * intensity + rand() * 0.6, startZ);
    const q = new CANNON.Quaternion(rand() - 0.5, rand() - 0.5, rand() - 0.5, rand() - 0.5); q.normalize();
    b.quaternion.copy(q);
    // when staggered, the first die goes furthest and each later one stops shorter, so none lands on another
    const speed = (stagger ? (9 + 12 * intensity) * (1 + (dice.length - 1 - i) * 0.45) : 5 + 16 * intensity) * (perfect ? 1.7 : 1);
    // staggered throws travel down the length of a narrow area instead of bouncing between its sides
    const lift = 1 + 5 * intensity * rand() + 8 * power * (0.7 + 0.3 * rand()) + (perfect ? 16 + 6 * rand() : 0);   // full power: thrown up high, so it comes down bouncing
    if (aim) b.velocity.set(speed * aim.dx + (rand() - 0.5) * 1.5, lift, speed * aim.dz * (0.85 + 0.15 * rand()) * Math.min(1, dpt / 3));
    else b.velocity.set((rand() - 0.5) * speed * (stagger ? 0.12 : 0.5), lift, dir * speed * (0.6 + 0.4 * rand()) * Math.min(1, dpt / 3));
    const spin = (8 + 30 * intensity) * (perfect ? 1.8 : 1);
    b.angularVelocity.set((rand() - 0.5) * 2 * spin, (rand() - 0.5) * 2 * spin, (rand() - 0.5) * 2 * spin);
    b.addEventListener('collide', (e) => { const v = Math.abs(e.contact.getImpactVelocityAlongNormal()); if (v > impact) impact = v; });
    b.spawnAt = i * stagger;
    if (!b.spawnAt) world.addBody(b);
    return b;
  });

  const frames = [], hits = [];
  const dt = 1 / 60, max = maxSeconds * 60;
  let calm = 0;
  const lastSpawn = Math.max(...bodies.map((b) => b.spawnAt));
  for (let f = 0; f < max; f++) {
    impact = 0;
    for (const b of bodies) if (b.spawnAt && b.spawnAt === f) world.addBody(b);
    world.step(dt);
    // a die not thrown yet is parked out of sight under the table
    frames.push(bodies.map((b) => (f < b.spawnAt ? [b.position.x, -40, b.position.z, 0, 0, 0, 1] : [b.position.x, b.position.y, b.position.z, b.quaternion.x, b.quaternion.y, b.quaternion.z, b.quaternion.w])));
    if (impact > 1.2) hits.push([f, Math.min(1, impact / 14)]);
    const moving = f < lastSpawn || bodies.some((b) => b.velocity.norm() > 0.12 || b.angularVelocity.norm() > 0.25);
    calm = moving ? 0 : calm + 1;
    if (calm > 10) break;
  }
  const last = frames[frames.length - 1];
  const landed = dice.map((type, i) => upSlot(type, { x: last[i][3], y: last[i][4], z: last[i][5], w: last[i][6] }));
  const tidy = dice.every((type, i) => landed[i].flatness > 0.9 && last[i][1] < SHAPES[type].radius * 1.05
    && last[i][0] > zone.x0 && last[i][0] < zone.x1 && last[i][2] > zone.z0 && last[i][2] < zone.z1);
  return { frames, hits, landed, tidy };
}

/**
 * Other players' dice: they really rolled on their own phones, so here we only need the same numbers.
 * Each die drops onto its own clear patch of felt with a short tumble and heavy damping, so they settle quickly
 * and never stack.
 */
function settleGently(CANNON, { zone, still, dice, seed }) {
  const rand = rng(seed);
  const world = new CANNON.World();
  world.gravity.set(0, -40, 0); world.broadphase = new CANNON.NaiveBroadphase(); world.solver.iterations = 10;
  const mat = new CANNON.Material('dice');
  world.addContactMaterial(new CANNON.ContactMaterial(mat, mat, { friction: 0.5, restitution: 0.15 }));
  const floor = new CANNON.Body({ mass: 0, material: mat }); floor.addShape(new CANNON.Plane());
  floor.quaternion.setFromAxisAngle(new CANNON.Vec3(1, 0, 0), -Math.PI / 2); world.addBody(floor);
  for (const [pos, ang] of [[[zone.x0, 0, 0], Math.PI / 2], [[zone.x1, 0, 0], -Math.PI / 2], [[0, 0, zone.z0], 0], [[0, 0, zone.z1], Math.PI]]) {
    const wb = new CANNON.Body({ mass: 0, material: mat }); wb.addShape(new CANNON.Plane()); wb.position.set(...pos);
    wb.quaternion.setFromAxisAngle(new CANNON.Vec3(0, 1, 0), ang); world.addBody(wb);
  }
  const shapeOf = (type) => { const S = SHAPES[type]; return new CANNON.ConvexPolyhedron(S.vertices.map((v) => new CANNON.Vec3(...v)), S.faces.map((f) => f.idx.slice())); };
  const taken = still.map((s) => [s.p[0], s.p[2]]);
  for (const s of still) { const b = new CANNON.Body({ mass: 0, material: mat }); b.addShape(shapeOf(s.type)); b.position.set(...s.p); b.quaternion.set(s.q.x, s.q.y, s.q.z, s.q.w); world.addBody(b); }
  // pick a spot for each die as far as possible from the dice already there
  const m = Math.min(0.6, (zone.x1 - zone.x0) / 2 - 0.05), spots = [];
  for (let gx = 0; gx <= 4; gx++) for (let gz = 0; gz <= 10; gz++)
    spots.push([zone.x0 + m + (zone.x1 - zone.x0 - 2 * m) * gx / 4, zone.z0 + m * 0.6 + (zone.z1 - zone.z0 - 1.6 * m) * gz / 10]);
  const bodies = dice.map((type, i) => {
    let best = spots[0], bestD = -1;
    for (const p of spots) {
      const d = taken.length ? Math.min(...taken.map((t) => Math.hypot(t[0] - p[0], t[1] - p[1]))) : 9 + rand();
      const score = d + rand() * 0.25;
      if (score > bestD) { bestD = score; best = p; }
    }
    taken.push(best);
    const b = new CANNON.Body({ mass: 1, material: mat, linearDamping: 0.45, angularDamping: 0.5 });
    b.addShape(shapeOf(type));
    b.position.set(best[0], 1.4 + rand() * 0.3, best[1] - 0.35);
    const q = new CANNON.Quaternion(rand() - 0.5, rand() - 0.5, rand() - 0.5, rand() - 0.5); q.normalize(); b.quaternion.copy(q);
    b.velocity.set((rand() - 0.5) * 0.6, -3, 1.2);
    b.angularVelocity.set((rand() - 0.5) * 14, (rand() - 0.5) * 6, (rand() - 0.5) * 14);
    b.spawnAt = i * 7;
    return b;
  });
  const frames = [], hits = [], dt = 1 / 60;
  let calm = 0, impact = 0;
  for (const b of bodies) b.addEventListener('collide', (e) => { const v = Math.abs(e.contact.getImpactVelocityAlongNormal()); if (v > impact) impact = v; });
  const lastSpawn = Math.max(...bodies.map((b) => b.spawnAt));
  for (let f = 0; f < 240; f++) {
    impact = 0;
    for (const b of bodies) if (b.spawnAt === f) world.addBody(b);
    world.step(dt);
    frames.push(bodies.map((b) => (f < b.spawnAt ? [b.position.x, -40, b.position.z, 0, 0, 0, 1] : [b.position.x, b.position.y, b.position.z, b.quaternion.x, b.quaternion.y, b.quaternion.z, b.quaternion.w])));
    if (impact > 1.2) hits.push([f, Math.min(0.6, impact / 14)]);
    const moving = f < lastSpawn || bodies.some((b) => b.velocity.norm() > 0.15 || b.angularVelocity.norm() > 0.3);
    calm = moving ? 0 : calm + 1;
    if (calm > 6) break;
  }
  const last = frames[frames.length - 1];
  const landed = dice.map((type, i) => upSlot(type, { x: last[i][3], y: last[i][4], z: last[i][5], w: last[i][6] }));
  const tidy = dice.every((type, i) => landed[i].flatness > 0.9 && last[i][1] < SHAPES[type].radius * 1.05
    && last[i][0] > zone.x0 && last[i][0] < zone.x1 && last[i][2] > zone.z0 && last[i][2] < zone.z1);
  return { frames, hits, landed, tidy };
}

/** Simulate, retrying a few seeds until every die lands flat on the felt (no stacking or leaning). */
export function throwDice(CANNON, opts) {
  let best;
  for (let k = 0; k < 6; k++) {
    const r = simulate(CANNON, { ...opts, seed: (opts.seed || 1) + k * 7919 });
    if (r.tidy) return restFlat(r, opts);
    best ||= r;
  }
  return restFlat(best, opts);
}

// --- small quaternion helpers ([x,y,z,w]) ---
const qmul = (a, b) => [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
  a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
const qrot = (q, v) => { const p = qmul(qmul(q, [v[0], v[1], v[2], 0]), [-q[0], -q[1], -q[2], q[3]]); return [p[0], p[1], p[2]]; };
const qnorm = (q) => { const l = Math.hypot(...q) || 1; return q.map((v) => v / l); };
function qbetween(a, b) {   // shortest rotation taking unit vector a onto unit vector b
  const d = dot(a, b);
  if (d < -0.9999) return [1, 0, 0, 0];
  const c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  return qnorm([c[0], c[1], c[2], 1 + d]);
}
function slerp(a, b, t) {
  let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
  if (d < 0) { b = b.map((v) => -v); d = -d; }
  if (d > 0.9995) return qnorm(a.map((v, i) => v + (b[i] - v) * t));
  const th = Math.acos(d), s0 = Math.sin((1 - t) * th) / Math.sin(th), s1 = Math.sin(t * th) / Math.sin(th);
  return a.map((v, i) => v * s0 + b[i] * s1);
}

/**
 * Any die left leaning (against a wall, on another die, or balanced on an edge) is eased down onto its
 * nearest face over a few extra frames, so every die always ends flat on the felt and readable.
 */
function restFlat(r, { dice, zone }) {
  const last = r.frames[r.frames.length - 1], fix = [];
  dice.forEach((type, i) => {
    const p = last[i], q = [p[3], p[4], p[5], p[6]], S = SHAPES[type];
    const { slot } = upSlot(type, { x: q[0], y: q[1], z: q[2], w: q[3] });
    const up = qrot(q, S.slots[slot]);
    const target = qnorm(qmul(qbetween(up, [0, 1, 0]), q));
    const rest = -Math.min(...S.vertices.map((v) => qrot(target, v)[1]));
    let x = p[0], z = p[2];
    // a die that was propped on another one slides off it
    for (let j = 0; j < last.length; j++) {
      if (j === i || (fix[j] && j < i)) continue;
      const o = fix[j] ? fix[j].pos : last[j], dx = x - o[0], dz = z - o[2], dist = Math.hypot(dx, dz), need = S.radius * 1.25;
      if (dist < need && (p[1] > rest + 0.05 || j < i)) { const k = need / (dist || 1); x = o[0] + (dist ? dx : 1) * k; z = o[2] + (dist ? dz : 0) * k; }
    }
    if (zone) { const m = S.radius * 0.75; x = Math.min(zone.x1 - m, Math.max(zone.x0 + m, x)); z = Math.min(zone.z1 - m, Math.max(zone.z0 + m, z)); }
    const off = Math.abs(p[1] - rest) > 0.02 || Math.abs(x - p[0]) > 0.01 || Math.abs(z - p[2]) > 0.01 || dot(up, [0, 1, 0]) < 0.999;
    fix[i] = off ? { q, target, pos: [x, rest, z], from: p } : null;
  });
  if (!fix.some(Boolean)) return r;
  const n = 12;
  for (let k = 1; k <= n; k++) {
    const t = k / n, e = t * t * (3 - 2 * t);
    r.frames.push(last.map((p, i) => {
      const f = fix[i]; if (!f) return p;
      const qq = slerp(f.q, f.target, e);
      return [p[0] + (f.pos[0] - p[0]) * e, p[1] + (f.pos[1] - p[1]) * e, p[2] + (f.pos[2] - p[2]) * e, ...qq];
    }));
  }
  r.landed = dice.map((type, i) => { const p = r.frames.at(-1)[i]; return upSlot(type, { x: p[3], y: p[4], z: p[5], w: p[6] }); });
  return r;
}

/** Give each slot a label so that the slot that landed up shows the wanted value. */
export function labelsFor(type, landedSlot, wanted) {
  const labels = VALUES[type].slice(0, SHAPES[type].slots.length);
  const j = labels.indexOf(wanted), k = landedSlot;
  if (j >= 0 && j !== k) [labels[j], labels[k]] = [labels[k], labels[j]];
  return labels;
}
