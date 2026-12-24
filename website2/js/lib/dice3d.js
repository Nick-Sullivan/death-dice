// Three.js meshes for the dice, with pixel-art face textures.
import * as THREE from '../../vendor/three.module.min.js';
import { SHAPES } from './dicegeo.js';

export const SKINS = [
  { id: 'ivory', name: 'Ivory', f: '#fff6e0', p: '#1b1b1b', e: '#8c7f62' },
  { id: 'red-white', name: 'Hot Streak', f: '#d8303a', p: '#ffffff', e: '#5c0a10', by: 'streak3' },
  { id: 'red-yellow', name: 'Heatwave', f: '#d8303a', p: '#ffd23a', e: '#5c0a10', by: 'streak5' },
  { id: 'red-black', name: 'Inferno', f: '#d8303a', p: '#140606', e: '#5c0a10', by: 'streak8' },
  { id: 'green-black', name: 'Four Play', f: '#3fae3a', p: '#0e1f0c', e: '#14400f', by: 'fourKind' },
  { id: 'yellow-black', name: 'Eleven Gold', f: '#f2c94c', p: '#1b1b1b', e: '#8a5d10', by: 'eleven11' },
  { id: 'yellow-red', name: 'Eleven Royale', f: '#f2c94c', p: '#c8101a', e: '#8a5d10', by: 'eleven111' },
  { id: 'black-white', name: 'Snake Pit', f: '#1e1e22', p: '#ffffff', e: '#000000', by: 'snake10' },
  { id: 'black-yellow', name: 'Viper', f: '#1e1e22', p: '#ffd23a', e: '#000000', by: 'snake50' },
  { id: 'black-green', name: 'King Cobra', f: '#1e1e22', p: '#4dff5a', e: '#000000', by: 'snake100', anim: 'pulse', glow: '#d4ffbf' },
  { id: 'white-blue', name: 'Bath Time', f: '#f7f7f2', p: '#1f5fd6', e: '#7d8a95', by: 'threes3' },
  { id: 'sky-white', name: 'Rinse', f: '#8fd3ff', p: '#ffffff', e: '#2a6a9a', by: 'threes33' },
  { id: 'sky-navy', name: 'Deep Clean', f: '#8fd3ff', p: '#0b2f7a', e: '#2a6a9a', by: 'threes99' },
  { id: 'centurion', name: 'Centurion', f: '#6a2bb8', p: '#ffd23a', e: '#2a0a52', by: 'wins100' },
  { id: 'emperor', name: 'Emperor', f: '#6a2bb8', p: '#ffffff', e: '#2a0a52', by: 'wins500', anim: 'sparkle' },
  { id: 'chrome', name: 'Chrome Legend', f: '#c9ced6', p: '#14161a', e: '#5a6069', by: 'wins1000', anim: 'shimmer' },
  { id: 'lager', name: 'Bottoms Up', f: '#e8a020', p: '#fff7d6', e: '#7a4a08', by: 'finish25' },
  { id: 'stout', name: 'Last Call', f: '#2e1a0c', p: '#f3e6c4', e: '#0e0602', by: 'finish100', anim: 'bubbles' },
  { id: 'cannonball', name: 'Cannonball', f: '#19b3a6', p: '#ffffff', e: '#0a4a45', by: 'pool3' },
  { id: 'abyss', name: 'The Abyss', f: '#0e3b6e', p: '#7fe0ff', e: '#04152a', by: 'pool10', anim: 'bubbles' },
  { id: 'trouble', name: 'Double Trouble', f: '#ff7a1a', p: '#141414', e: '#7a3008', by: 'dual25' },
  { id: 'faceplant', name: 'Faceplant', f: '#8a6440', p: '#f6e8cc', e: '#3a2412', by: 'head25' },
  { id: 'bigspender', name: 'Big Spender', f: '#2f9e4f', p: '#ffe14a', e: '#0f4a20', by: 'wish10' },
  { id: 'quantum', name: 'Quantum', f: '#ff4fd8', p: '#ffffff', e: '#7a0a62', by: 'cockring20' },
  { id: 'clover', name: 'Lucky Clover', f: '#8fe33c', p: '#ffffff', e: '#2c5a10', by: 'dontLose25' },
  { id: 'unbreakable', name: 'Unbreakable', f: '#101010', p: '#ff3a1a', e: '#5c0a04', by: 'streak10', anim: 'ember' },
  { id: 'reaper', name: 'Grim Reaper', f: '#2a0a3a', p: '#e8e8e8', e: '#000000', by: 'reaper', anim: 'pulse', glow: '#c27bff' },
  // perfect throws
  { id: 'sweetspot', name: 'Sweet Spot', f: '#ffffff', p: '#ff8a00', e: '#c96a00', by: 'perfect100', anim: 'shimmer' },
  { id: 'hattrick', name: 'Hat Trick', f: '#111a3a', p: '#ffffff', e: '#000000', by: 'perfectRow3', anim: 'sparkle' },
  { id: 'deathblow', name: 'Deathblow', f: '#120606', p: '#ff2a2a', e: '#000000', by: 'perfectDeath', anim: 'ember' },
  { id: 'elevenses', name: 'Elevenses', f: '#0d3b2e', p: '#ffd23a', e: '#04140f', by: 'elevenAs11', anim: 'shimmer' },
  { id: 'tonup', name: 'Ton Up', f: '#7a0f14', p: '#ffd23a', e: '#2a0406', by: 'total100', anim: 'pulse', glow: '#fff3b0' },
  { id: 'firingsquad', name: 'Firing Squad', f: '#2b2f1e', p: '#ffd23a', e: '#0d0f08', by: 'allPerfect', anim: 'shimmer' },
  // CARNAGE MODE unlocks
  { id: 'ion', name: 'Ion Storm', f: '#1a1030', p: '#ff3a5a', e: '#5a0a1a', by: 'zap25', anim: 'pulse', glow: '#ff3a5a' },
  { id: 'agent', name: 'Double Agent', f: '#2b2b2b', p: '#ff4fd8', e: '#000000', by: 'traitor10' },
  { id: 'demolition', name: 'Demolition Crew', f: '#ffb300', p: '#141414', e: '#5a3a00', by: 'wrecked100' },
  { id: 'splash', name: 'Making a Splash', f: '#8fd3ff', p: '#0b2f7a', e: '#2a6a9a', by: 'threes333', hidden: true, splash: true, anim: 'bubbles' },
];
export const DEATH_SKIN = { id: 'death', f: '#3a0a0e', p: '#ffe14a', e: '#ff2a1a' };   // hot yellow numbers: readable on the dark red
export const skinOf = (id) => SKINS.find((s) => s.id === id) || SKINS[0];

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const norm = (a) => { const l = Math.hypot(...a); return a.map((x) => x / l); };

const PIPS = { 1: [[0, 0]], 2: [[-.5, .5], [.5, -.5]], 3: [[-.5, .5], [0, 0], [.5, -.5]], 4: [[-.5, .5], [.5, .5], [-.5, -.5], [.5, -.5]],
  5: [[-.5, .5], [.5, .5], [0, 0], [-.5, -.5], [.5, -.5]], 6: [[-.5, .55], [.5, .55], [-.5, 0], [.5, 0], [-.5, -.55], [.5, -.55]] };

const FONT = '"Press Start 2P", "Courier New", monospace';
/** A round pixel dot (drawn on a 2px grid) with a 2px shadow on its lower right. */
function pip(g, cx, cy, r, col, shade) {
  const R = Math.round(r / 2) * 2;
  for (const [dx, dy, c] of [[2, 2, shade], [0, 0, col]]) {
    g.fillStyle = c;
    for (let y = -R; y < R; y += 2) for (let x = -R; x < R; x += 2) {
      if ((x + 1) ** 2 + (y + 1) ** 2 <= R * R) g.fillRect(Math.round(cx + x + dx), Math.round(cy + y + dy), 2, 2);
    }
  }
}
const CELL = 96;   // texture pixels per face: sharp numbers, still drawn as chunky pixels

function label(type, v) {
  if (type === 'D10Percentile') return String(v).padStart(2, '0');
  return String(v);
}

// ---- animated faces for the hardest skins ----
const hash = (a, b) => { const x = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return x - Math.floor(x); };
const mixHex = (a, b, t) => { const p = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)); const A = p(a), B = p(b); return `rgb(${A.map((v, i) => Math.round(v + (B[i] - v) * t)).join(',')})`; };
function underFx(g, skin, t, fi, ox, oy, R) {
  if (skin.anim === 'bubbles') {
    // little bubbles drifting up the face
    for (let i = 0; i < 6; i++) {
      const sp = 0.25 + hash(i, fi) * 0.35, y = oy + R - ((t * sp * R * 1.2 + hash(fi, i) * 2 * R) % (2 * R)), x = ox - R * 0.8 + hash(i, fi + 3) * R * 1.6 + Math.sin(t * 2 + i) * 3;
      g.fillStyle = 'rgba(255,255,255,.28)'; g.fillRect(Math.round(x / 2) * 2, Math.round(y / 2) * 2, 4, 4);
      g.fillStyle = 'rgba(255,255,255,.5)'; g.fillRect(Math.round(x / 2) * 2, Math.round(y / 2) * 2, 2, 2);
    }
  }
}
function overFx(g, skin, t, fi, ox, oy, R) {
  if (skin.anim === 'shimmer') {
    // a bright band sweeping diagonally across the face every couple of seconds
    const ph = ((t * 0.55 + fi * 0.17) % 2.2) - 0.6, c = ox - R + ph * 2 * R;
    for (let k = -R; k <= R; k += 2) { g.fillStyle = 'rgba(255,255,255,.45)'; g.fillRect(Math.round(c + k * 0.6 - 6), Math.round(oy + k), 6, 2); g.fillStyle = 'rgba(255,255,255,.2)'; g.fillRect(Math.round(c + k * 0.6 - 12), Math.round(oy + k), 6, 2); }
  } else if (skin.anim === 'sparkle') {
    // twinkling gold sparkles that hop around every quarter second
    const step = Math.floor(t * 4);
    for (let i = 0; i < 3; i++) {
      const x = ox - R * 0.8 + hash(step + i * 7, fi) * R * 1.6, y = oy - R * 0.8 + hash(fi, step + i * 13) * R * 1.6, a = 1 - ((t * 4) % 1);
      g.fillStyle = `rgba(255,236,150,${a.toFixed(2)})`;
      g.fillRect(Math.round(x), Math.round(y) - 4, 2, 10); g.fillRect(Math.round(x) - 4, Math.round(y), 10, 2);
      g.fillStyle = `rgba(255,255,255,${a.toFixed(2)})`; g.fillRect(Math.round(x), Math.round(y), 2, 2);
    }
  }
}
function pipFx(skin, t, fi, k) {
  if (skin.anim === 'ember') {
    // each pip flickers like a coal
    const f = 0.5 + 0.5 * Math.sin(t * 9 + k * 2.3 + fi) * Math.sin(t * 5.3 + k);
    return mixHex(skin.p, '#ffd23a', Math.max(0, f));
  }
  if (skin.anim === 'pulse') return mixHex(skin.p, skin.glow || '#ffffff', 0.5 + 0.5 * Math.sin(t * 2.4 + fi * 0.4));
  return skin.p;
}

/** Build a die mesh. labels[i] is the value shown on slot i (face, or vertex for the d4). */
export function createDie(type, labels, skin, death = false) {
  const S = SHAPES[type];
  const cols = Math.ceil(Math.sqrt(S.faces.length)), rows = Math.ceil(S.faces.length / cols);
  const cv = document.createElement('canvas'); cv.width = cols * CELL; cv.height = rows * CELL;
  const g = cv.getContext('2d'); g.imageSmoothingEnabled = false;

  const pos = [], nor = [], uv = [], faces = [];
  S.faces.forEach((face, fi) => {
    const P = face.idx.map((i) => S.vertices[i]);
    const c = P.reduce((a, p) => [a[0] + p[0] / P.length, a[1] + p[1] / P.length, a[2] + p[2] / P.length], [0, 0, 0]);
    const n = face.normal;
    // In-face axes: for 4-sided faces line up with an edge so pips sit square.
    const u = norm(type === 'D6' ? sub(P[1], P[0]) : sub(P[0], c));
    const w = cross(n, u);
    const loc = P.map((p) => [dot(sub(p, c), u), dot(sub(p, c), w)]);
    // d10 kites are lopsided about their centre: frame them by their bounding box so they fill the cell
    const kite = type === 'D10' || type === 'D10Percentile';
    const ca = kite ? (Math.min(...loc.map((l) => l[0])) + Math.max(...loc.map((l) => l[0]))) / 2 : 0, cb = kite ? (Math.min(...loc.map((l) => l[1])) + Math.max(...loc.map((l) => l[1]))) / 2 : 0;
    const ext = Math.max(...loc.map(([a, b]) => Math.max(Math.abs(a - ca), Math.abs(b - cb))));
    const sc = (CELL * 0.46) / ext;
    const ox = (fi % cols) * CELL + CELL / 2, oy = Math.floor(fi / cols) * CELL + CELL / 2;
    const px = loc.map(([a, b]) => [ox + (a - ca) * sc, oy - (b - cb) * sc]);
    faces.push({ face, fi, px, ox, oy, ext, sc });
    // triangles (fan) with matching UVs
    for (let k = 1; k < P.length - 1; k++) {
      for (const j of [0, k, k + 1]) {
        pos.push(...P[j]); nor.push(...n);
        uv.push(px[j][0] / cv.width, 1 - px[j][1] / cv.height);
      }
    }
  });

  /** Paint every face. t (seconds) drives the animated skins; pipCol(k) can recolour individual pips. */
  const paint = (t = 0) => {
    g.fillStyle = skin.e; g.fillRect(0, 0, cv.width, cv.height);
    for (const { face, fi, px, ox, oy, ext, sc } of faces) {
      const outline = () => { g.beginPath(); px.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y))); g.closePath(); };
      g.fillStyle = skin.f; outline(); g.fill();
      g.strokeStyle = skin.e; g.lineWidth = 7; g.stroke();
      g.fillStyle = 'rgba(255,255,255,.18)';
      g.fillRect(Math.round(ox - CELL * 0.18), Math.round(oy - CELL * 0.3), 9, 4);
      // effects under the pips
      if (skin.anim) { g.save(); outline(); g.clip(); underFx(g, skin, t, fi, ox, oy, ext * sc); g.restore(); }
      const pc = (k) => (skin.anim ? pipFx(skin, t, fi, k) : skin.p);
      g.fillStyle = pc(0); g.textAlign = 'center'; g.textBaseline = 'middle';
      if (type === 'D4') {
        face.idx.forEach((vi, k) => {
          const [x, y] = px[k], tx = ox + (x - ox) * 0.55, ty = oy + (y - oy) * 0.55;
          g.save(); g.translate(tx, ty); g.rotate(Math.atan2(x - ox, -(y - oy)));
          g.font = `17px ${FONT}`; g.fillText(label(type, labels[vi]), 0, 0); g.restore();
        });
      } else {
        const v = labels[fi];
        if (type === 'D6') {
          // round pixel pips, small and well apart so a 5 never reads as an X or a 6 as two bars
          const r = v === 1 ? 10 : 6.5, half = ext * sc * 0.66;
          PIPS[v].forEach(([a, b], k) => pip(g, ox + a * half, oy - b * half, r, pc(k), skin.e));
        } else if (type === 'D10' || type === 'D10Percentile') {
          // Kite-shaped faces: the number stands upright pointing at the long tip (like a real d10), in the
          // wide part of the face, sized to its width so it never runs over the edges.
          const mx = px.reduce((t, q) => t + q[0], 0) / 4, my = px.reduce((t, q) => t + q[1], 0) / 4;
          const d = px.map(([x, y]) => Math.hypot(x - mx, y - my)), ia = d.indexOf(Math.max(...d));   // the long tip
          const A = px[ia], S1 = px[(ia + 1) % 4], S2 = px[(ia + 3) % 4], mid = [(S1[0] + S2[0]) / 2, (S1[1] + S2[1]) / 2];
          const cx = mid[0] + (A[0] - mid[0]) * 0.33, cy = mid[1] + (A[1] - mid[1]) * 0.33, wide = Math.hypot(S1[0] - S2[0], S1[1] - S2[1]);
          const tt = label(type, v), size = Math.max(12, Math.round(wide * (tt.length > 1 ? 0.24 : 0.36) / 2) * 2);
          g.save(); g.translate(cx, cy); g.rotate(Math.atan2(A[0] - cx, -(A[1] - cy)));
          g.font = `${size}px ${FONT}`;
          g.fillStyle = '#000'; g.fillText(tt, 2, 2);   // pixel drop shadow
          g.fillStyle = pc(0); g.fillText(tt, 0, 0);
          if (tt === '6' || tt === '9') g.fillRect(-size * 0.4, size * 0.62, size * 0.8, 3);
          g.restore();
        } else {
          const tri = type === 'D20' || type === 'D8';
          const tt = label(type, v), size = tt.length > 1 ? (tri ? 17 : 24) : (tri ? 26 : 36);
          g.font = `${size}px ${FONT}`;
          g.fillStyle = '#000'; g.fillText(tt, ox + 2, oy + 3 + (tri ? -ext * sc * 0.08 : 0));   // pixel drop shadow (black: an edge-coloured one smears into the number)
          g.fillStyle = pc(0);
          const dy = type === 'D8' || type === 'D20' ? -ext * sc * 0.08 : 0;
          g.fillText(tt, ox, oy + dy);
          if ((tt === '6' || tt === '9')) g.fillRect(ox - size * 0.4, oy + dy + size * 0.62, size * 0.8, 4);
        }
      }
      if (skin.anim) { g.save(); outline(); g.clip(); overFx(g, skin, t, fi, ox, oy, ext * sc); g.restore(); }
    }
  };
  paint(0);

  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  geo.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
  geo.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  const tex = new THREE.CanvasTexture(cv);
  // crisp up close; filtered (not dropped) when the die is small on screen, so pips and digits stay readable
  // crisp pixels at every size: nearest sampling, but from a shrunken copy when the die is small so pips never drop out
  tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.NearestMipmapNearestFilter; tex.generateMipmaps = true;
  tex.colorSpace = THREE.SRGBColorSpace;
  const mat = new THREE.MeshLambertMaterial({ map: tex, flatShading: true });
  if (death) { mat.emissive = new THREE.Color('#5a0800'); }
  const mesh = new THREE.Mesh(geo, mat);
  mesh.castShadow = true; mesh.receiveShadow = true;
  // a dark, crisp outline on every edge so the dice read cleanly against any felt or mat
  const edges = new THREE.LineSegments(new THREE.EdgesGeometry(geo, 10), new THREE.LineBasicMaterial({ color: death ? '#ff3a1a' : new THREE.Color(skin.e).lerp(new THREE.Color('#000000'), 0.55) }));
  const group = new THREE.Group(); group.add(mesh, edges);
  if (skin.anim) group.userData.animate = (t) => { paint(t); tex.needsUpdate = true; };
  group.userData.dispose = () => { geo.dispose(); tex.dispose(); mat.dispose(); edges.geometry.dispose(); edges.material.dispose(); };
  return group;
}

/** Small 2D preview of a skin, for menus. */
export function skinSwatch(skin, size = 48) {
  return `<svg viewBox="0 0 12 12" width="${size}" height="${size}" shape-rendering="crispEdges" aria-hidden="true">
    <rect x="1" y="1" width="10" height="10" fill="${skin.e}"/><rect x="2" y="2" width="8" height="8" fill="${skin.f}"/>
    <rect x="3" y="3" width="2" height="2" fill="${skin.p}"/><rect x="7" y="3" width="2" height="2" fill="${skin.p}"/>
    <rect x="5" y="5" width="2" height="2" fill="${skin.p}"/><rect x="3" y="7" width="2" height="2" fill="${skin.p}"/><rect x="7" y="7" width="2" height="2" fill="${skin.p}"/></svg>`;
}
