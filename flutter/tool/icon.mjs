// Draws the app icon, the loading screen picture and the Play Store icon: `node tool/icon.mjs`.
// One small 3D scene (a pint and two dice on a table) is ray-marched onto a 108x108 pixel grid, one
// pixel per dp of Android's adaptive icon, so the objects share a camera, a light and a table.
// The middle 72x72 is what a launcher shows; keep everything that matters inside its circle.
import fs from 'node:fs';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

const N = 108, VISIBLE = 72, SAMPLES = 3;
const RES = fileURLToPath(new URL('../android/app/src/main/res/', import.meta.url));

// ---- the scene, in centimetres: x right, y up, z towards the camera ----
const EYE = [0, 19, 33], TARGET = [0, 4.1, 0], FOCAL = 134, LIGHT = norm([-0.62, 1, 0.5]);
const MUG = { x: 0.5, z: -1.7, r: 4.1, h: 9.4 };
const DIE = 3.2, PIP = 0.25, TABLE_BACK = -13;
const DICE = [
  { x: -1.7, z: 6.1, rot: 0.8, pips: { top: 2, right: 4, left: 3, front: 1, back: 6 }, top: '#ff5a64', lit: '#e0303c', dark: '#a8141f', pip: '#fff7ea', edge: '#ffb3b8' },
  { x: -5.4, z: 3.4, rot: 0.66, pips: { top: 1, right: 5, left: 2, front: 3, back: 4 }, top: '#fffaf0', lit: '#ecdcb6', dark: '#c0a878', pip: '#b7212a', edge: '#ffffff' },
];
const WALL = ['#1f7a45', '#185f37', '#0f4426'], PLANKS = ['#9a5c2a', '#8d5224', '#a3642f', '#935728'];
const OUTLINE = '#1b0d06', SHADOW = '#1a0a04', GAP = '#4a2610';
// the head: blobs melted together, [x, y above the rim, z, radius]; the last two are the drip
const FOAM = [[0, 0.1, 0, 3.3], [-2.7, 0.1, 0.5, 1.6], [2.7, 0.1, 0.5, 1.6], [-1.6, 0, 2.6, 1.6], [1.4, 0, 2.7, 1.6], [0, 0.1, -2.6, 1.7],
  [-0.5, 0.5, 0.2, 2.6], [1.4, 0.3, -0.2, 2.1], [1.7, -1.2, 3.05, 0.95], [1.7, -2.2, 3.2, 0.75]];
const BUBBLES = [[-1, 6.5], [2, 5.2], [0.3, 4.2], [-2.4, 3.4], [3.2, 7], [1.5, 2.4]];
const PIPS = {
  1: [[0, 0]], 2: [[-0.45, -0.45], [0.45, 0.45]], 3: [[-0.5, -0.5], [0, 0], [0.5, 0.5]],
  4: [[-0.45, -0.45], [0.45, -0.45], [-0.45, 0.45], [0.45, 0.45]], 5: [[-0.5, -0.5], [0.5, -0.5], [0, 0], [-0.5, 0.5], [0.5, 0.5]],
  6: [[-0.45, -0.55], [0.45, -0.55], [-0.45, 0], [0.45, 0], [-0.45, 0.55], [0.45, 0.55]],
};
const DITHER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

function dot(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
function norm(a) { const l = Math.hypot(...a); return a.map((v) => v / l); }
function cross(a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; }
const along = (p, d, t) => p.map((v, i) => v + d[i] * t);
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const mix = (a, b, t) => { const B = rgb(b); return '#' + rgb(a).map((v, i) => Math.round(v + (B[i] - v) * t).toString(16).padStart(2, '0')).join(''); };
const smoothMin = (a, b, k) => { const h = Math.max(k - Math.abs(a - b), 0) / k; return Math.min(a, b) - h * h * k / 4; };
// a point in a die's own axes, where its faces are at -1 and 1
const inDie = (die, p) => {
  const c = Math.cos(die.rot), s = Math.sin(die.rot), x = p[0] - die.x, z = p[2] - die.z, half = DIE / 2;
  return [(x * c - z * s) / half, (p[1] - half) / half, (x * s + z * c) / half];
};

// ---- how far a point is from each object ----
const DISTANCE = {
  mug(p) {
    const a = Math.hypot(p[0] - MUG.x, p[2] - MUG.z) - MUG.r, b = Math.abs(p[1] - MUG.h / 2) - MUG.h / 2;
    return Math.min(Math.max(a, b), 0) + Math.hypot(Math.max(a, 0), Math.max(b, 0));
  },
  foam(p) {
    let d = 99;
    for (const [x, y, z, r] of FOAM) d = smoothMin(d, Math.hypot(p[0] - MUG.x - x * 1.12, p[1] - MUG.h - y, p[2] - MUG.z - z * 1.12) - r, 1.5);
    return d;
  },
  handle(p) {
    const x = p[0] - MUG.x - MUG.r + 0.2, qx = Math.abs(x) - 2, qy = Math.abs(p[1] - MUG.h / 2) - 2;
    if (x < -0.4) return 9;
    const ring = Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - 0.8;
    return Math.max(Math.abs(ring) - 0.55, Math.abs(p[2] - MUG.z) - 0.6);
  },
};
DICE.forEach((die, i) => {
  DISTANCE['die' + i] = (p) => {
    const q = inDie(die, p).map((v) => (Math.abs(v) - 1) * DIE / 2 + 0.18);
    return Math.hypot(...q.map((v) => Math.max(v, 0))) + Math.min(Math.max(...q), 0) - 0.18;
  };
});
function hit(from, dir, max) {
  for (let i = 0, t = 0.02; i < 160 && t < max; i++) {
    const p = along(from, dir, t);
    let near = 99, name;
    for (const k in DISTANCE) { const d = DISTANCE[k](p); if (d < near) { near = d; name = k; } }
    if (near < 0.008) return { t, name };
    t += near * 0.85;
  }
  return null;
}
const normalAt = (name, p) => norm([0, 1, 2].map((i) => {
  const a = [...p], b = [...p]; a[i] += 0.02; b[i] -= 0.02;
  return DISTANCE[name](a) - DISTANCE[name](b);
}));

// ---- what one ray sees: { part, colour, depth } ----
const forward = norm(TARGET.map((v, i) => v - EYE[i])), right = norm(cross(forward, [0, 1, 0])), up = cross(right, forward);
const seen = (part, colour, depth) => ({ part, colour, depth });
function look(x, y) {
  const dir = norm(forward.map((v, i) => v + right[i] * (x - N / 2) / FOCAL - up[i] * (y - N / 2) / FOCAL));
  const h = hit(EYE, dir, 90);
  if (!h) return lookAtRoom(x, y, dir);
  const p = along(EYE, dir, h.t), n = normalAt(h.name, p);
  const lit = !hit(along(p, n, 0.06), LIGHT, 30), light = Math.max(0, dot(n, LIGHT)) * (lit ? 1 : 0.35);
  if (h.name === 'foam') return seen('foam', light > 0.68 ? '#fffbe8' : light > 0.42 ? '#f6e6b8' : light > 0.18 ? '#e8cf94' : '#c9a765', h.t);
  if (h.name === 'handle') return seen('handle', light > 0.6 ? '#ffffff' : light > 0.3 ? '#cfe6f2' : '#8fb4c8', h.t);
  if (h.name === 'mug') return seen('mug', beer(p, n, lit), h.t);
  const die = DICE[+h.name[3]], l = inDie(die, p), size = l.map(Math.abs), axis = size.indexOf(Math.max(...size));
  const face = axis === 1 ? 'top' : axis === 0 ? (l[0] > 0 ? 'right' : 'left') : (l[2] > 0 ? 'front' : 'back');
  const [u, v] = axis === 1 ? [l[0], l[2]] : axis === 0 ? [l[2], l[1]] : [l[0], l[1]];
  let c = face === 'top' ? die.top : light > 0.42 ? die.lit : die.dark;
  if (!lit && face === 'top') c = mix(c, '#3a0a08', 0.4);
  if ((PIPS[die.pips[face]] || []).some(([a, b]) => Math.hypot(u - a, v - b) < PIP)) c = die.pip;
  return seen(h.name + face, c, h.t);
}
function beer(p, n, lit) {
  const side = dot(norm([n[0], 0, n[2]]), right), y = p[1];    // -1 at the glass's left edge, 1 at its right
  if (n[1] > 0.7) return '#f2a81d';
  if (y < 1) return Math.abs(side) > 0.75 ? '#8fb4c8' : y < 0.5 ? '#a9c9da' : '#cfe6f2';
  if (Math.abs(side) > 0.9) return side < 0 ? '#e6f3fa' : '#8fb4c8';
  if (side > -0.74 && side < -0.62 && y < MUG.h - 1.5) return '#fff0b8';
  let c = side < -0.45 ? '#ffd257' : side > 0.62 ? '#c97a10' : side > 0.42 ? '#dd9114' : '#f2a81d';
  if (BUBBLES.some(([a, b]) => Math.abs(side * 9 - a) < 0.45 && Math.abs(y - b) < 0.24)) c = '#fff3c4';
  return !lit && y > MUG.h - 1.6 ? mix(c, '#7a3c04', 0.3) : c;
}
function lookAtRoom(x, y, dir) {
  const t = -EYE[1] / dir[1], p = along(EYE, dir, t);
  if (dir[1] >= 0 || p[2] <= TABLE_BACK) {
    const wallY = EYE[1] + dir[1] * (TABLE_BACK - EYE[2]) / dir[2];
    if (wallY < 0.45) return seen('table', '#c58546', 88);      // light on the table's back edge
    if (wallY < 0.9) return seen('table', '#2a1408', 88);
    const shade = Math.hypot(x - 54, y - 34) / 17 + (DITHER[(Math.floor(y) % 4) * 4 + Math.floor(x) % 4] / 16 - 0.5) * 0.7;
    return seen('table', WALL[Math.max(0, Math.min(2, Math.round(shade)))], 89);
  }
  const q = p[0] / 3.6 + 20.35, plank = Math.floor(q);
  let c = PLANKS[plank % 4];
  if (q - plank < 0.07) c = GAP;
  else if (Math.sin(p[2] * 1.3 + plank * 7 + Math.sin(p[0] * 4) * 0.8) * Math.sin(p[0] * 9 + plank) > 0.72) c = mix(c, GAP, 0.28);
  c = mix(c, '#3b200e', Math.max(0, Math.min(0.5, (Math.hypot(p[0], p[2] - 2) - 6) / 18)));
  p[1] = 0.02;
  if (hit(p, LIGHT, 40)) c = mix(c, SHADOW, 0.62);
  else if (Object.values(DISTANCE).some((d) => d(p) < 0.35)) c = mix(c, SHADOW, 0.5);    // where things touch the table
  return seen('table', c, t);
}

// ---- pictures ----
class Picture {
  constructor(size) { this.size = size; this.data = new Uint8Array(size * size * 4); }
  set(x, y, colour) { this.data.set([...colour, 255].slice(0, 4), (y * this.size + x) * 4); }
  get(x, y) { const i = (y * this.size + x) * 4; return this.data.subarray(i, i + 4); }
  middle(size) {
    const out = new Picture(size), o = (this.size - size) / 2;
    for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) out.set(x, y, this.get(x + o, y + o));
    return out;
  }
  /** Any size: whole multiples keep hard pixels, others blend only where a pixel edge falls inside one. */
  scale(size) {
    const out = new Picture(size), k = this.size / size;
    for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
      const sum = [0, 0, 0], x1 = (x + 1) * k, y1 = (y + 1) * k;
      for (let j = Math.floor(y * k); j < y1 - 1e-9; j++) for (let i = Math.floor(x * k); i < x1 - 1e-9; i++) {
        const w = (Math.min(i + 1, x1) - Math.max(i, x * k)) * (Math.min(j + 1, y1) - Math.max(j, y * k)) / (k * k), c = this.get(i, j);
        for (let n = 0; n < 3; n++) sum[n] += c[n] * w;
      }
      out.set(x, y, sum.map(Math.round));
    }
    return out;
  }
  /** Clears the corners, in steps of `step` so they stay pixelated. */
  round(radius, step = 1) {
    const cells = this.size / step, r = radius * cells;
    for (let y = 0; y < this.size; y++) for (let x = 0; x < this.size; x++) {
      const [dx, dy] = [x, y].map((v) => { const c = Math.floor(v / step) + 0.5; return Math.max(r - c, c - (cells - r), 0); });
      if (Math.hypot(dx, dy) > r) this.data.fill(0, (y * this.size + x) * 4, (y * this.size + x) * 4 + 4);
    }
    return this;
  }
  save(file) {
    const row = this.size * 4, raw = Buffer.alloc((row + 1) * this.size), head = Buffer.alloc(13);
    for (let y = 0; y < this.size; y++) raw.set(this.data.subarray(y * row, (y + 1) * row), y * (row + 1) + 1);
    head.writeUInt32BE(this.size, 0); head.writeUInt32BE(this.size, 4); head[8] = 8; head[9] = 6;    // 8-bit RGBA
    const chunk = (type, data) => {
      const body = Buffer.concat([Buffer.from(type), data]), out = Buffer.alloc(body.length + 8);
      out.writeUInt32BE(data.length, 0); body.copy(out, 4); out.writeUInt32BE(crc32(body), body.length + 4);
      return out;
    };
    fs.writeFileSync(file, Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]));
  }
}
function crc32(bytes) {
  let c = ~0;
  for (const b of bytes) { c ^= b; for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1; }
  return ~c >>> 0;
}

function draw() {
  // each pixel takes the commonest colour among its samples, so edges stay hard
  const pixels = [];
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const votes = new Map();
    for (let j = 0; j < SAMPLES; j++) for (let i = 0; i < SAMPLES; i++) {
      const s = look(x + (i + 0.5) / SAMPLES, y + (j + 0.5) / SAMPLES), key = s.part + s.colour, vote = votes.get(key) || { n: 0, s };
      vote.n++; votes.set(key, vote);
    }
    pixels.push([...votes.values()].sort((a, b) => b.n - a.n)[0].s);
  }
  const object = (s) => (s.part.startsWith('die') ? s.part.slice(0, 4) : s.part);
  const at = (x, y) => pixels[Math.min(N - 1, Math.max(0, y)) * N + Math.min(N - 1, Math.max(0, x))];
  const out = new Picture(N);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const s = at(x, y), near = [at(x + 1, y), at(x - 1, y), at(x, y + 1), at(x, y - 1)];
    let c = s.colour;
    // a dark line round each object, drawn on the nearer one; a light one along a die's top edges
    if (s.part !== 'table' && near.some((q) => object(q) !== object(s) && q.depth > s.depth - 0.3 && !(s.part === 'mug' && q.part === 'handle'))) c = OUTLINE;
    else if (s.part.endsWith('top') && near.some((q) => object(q) === object(s) && q.part !== s.part)) c = DICE[+s.part[3]].edge;
    out.set(x, y, rgb(c));
  }
  return out;
}

const icon = draw(), shown = icon.middle(VISIBLE);
for (const [name, density] of Object.entries({ mdpi: 1, hdpi: 1.5, xhdpi: 2, xxhdpi: 3, xxxhdpi: 4 })) {
  icon.scale(108 * density).save(`${RES}drawable-${name}/ic_launcher_foreground.png`);
  shown.scale(48 * density).round(0.18).save(`${RES}mipmap-${name}/ic_launcher.png`);    // Android 7, which has no adaptive icons
  shown.scale(144 * density).round(0.18, 2 * density).save(`${RES}drawable-${name}/splash.png`);
}
const night = new Picture(1); night.set(0, 0, rgb('#1a0f08'));    // website2's page colour
for (const dir of ['drawable', 'drawable-v21']) night.save(`${RES}${dir}/background.png`);
shown.scale(512).save(fileURLToPath(new URL('play-store-icon.png', import.meta.url)));    // uploaded by hand in the Play Console
