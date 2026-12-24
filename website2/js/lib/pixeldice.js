// Pixel-art dice for the buttons: a true isometric cube (2:1 pixel lines) drawn
// pixel by pixel on a small grid, then shown scaled up with crisp pixels.
const N = 48;
const P = { T: [24, 3], L: [4, 13], R: [44, 13], C: [24, 23], Lb: [4, 35], Rb: [44, 35], Cb: [24, 45] };
const FACES = {
  top: { o: P.L, a: [P.T[0] - P.L[0], P.T[1] - P.L[1]], b: [P.C[0] - P.L[0], P.C[1] - P.L[1]], poly: [P.T, P.R, P.C, P.L] },
  left: { o: P.L, a: [P.C[0] - P.L[0], P.C[1] - P.L[1]], b: [P.Lb[0] - P.L[0], P.Lb[1] - P.L[1]], poly: [P.L, P.C, P.Cb, P.Lb] },
  right: { o: P.C, a: [P.R[0] - P.C[0], P.R[1] - P.C[1]], b: [P.Cb[0] - P.C[0], P.Cb[1] - P.C[1]], poly: [P.C, P.R, P.Rb, P.Cb] },
};
const LAYOUT = {
  1: [[0.5, 0.5]], 2: [[0.27, 0.27], [0.73, 0.73]], 3: [[0.25, 0.25], [0.5, 0.5], [0.75, 0.75]],
  4: [[0.27, 0.27], [0.73, 0.27], [0.27, 0.73], [0.73, 0.73]], 5: [[0.25, 0.25], [0.75, 0.25], [0.5, 0.5], [0.25, 0.75], [0.75, 0.75]],
  6: [[0.27, 0.22], [0.73, 0.22], [0.27, 0.5], [0.73, 0.5], [0.27, 0.78], [0.73, 0.78]],
};

function inPoly(x, y, poly) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i], [xj, yj] = poly[j];
    if ((yi > y) !== (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
// pixel -> (u, v) on a face
function uv(f, x, y) {
  const [ax, ay] = f.a, [bx, by] = f.b, dx = x - f.o[0], dy = y - f.o[1], det = ax * by - ay * bx;
  return [(dx * by - dy * bx) / det, (ax * dy - ay * dx) / det];
}

/**
 * colors: { top, left, right, outline, pip, shine }
 * faces: { top: pips|0, left: pips|0, right: pips|0 }; icon(face, u, v) can paint extra pixels.
 */
export function pixelDie(colors, faces, icon) { return pixelDieCanvas(colors, faces, icon).toDataURL('image/png'); }
function pixelDieCanvas(colors, faces, icon) {
  const cv = document.createElement('canvas'); cv.width = N; cv.height = N;
  const g = cv.getContext('2d');
  const owner = (x, y) => { for (const k of ['top', 'left', 'right']) if (inPoly(x + 0.5, y + 0.5, FACES[k].poly)) return k; return null; };
  const grid = [];
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) grid[y * N + x] = owner(x, y);
  const at = (x, y) => (x < 0 || y < 0 || x >= N || y >= N ? null : grid[y * N + x]);
  // soft shadow on the ground
  g.fillStyle = 'rgba(0,0,0,.35)';
  for (let y = 40; y < 48; y++) for (let x = 6; x < 46; x++) { const dx = (x - 26) / 20, dy = (y - 44) / 3.6; if (dx * dx + dy * dy < 1 && !at(x, y)) g.fillRect(x, y, 1, 1); }
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const f = at(x, y); if (!f) continue;
    const nb = [at(x - 1, y), at(x + 1, y), at(x, y - 1), at(x, y + 1)];
    let c = colors[f];
    const [u, v] = uv(FACES[f], x + 0.5, y + 0.5);
    if (nb.some((n) => !n)) c = colors.outline;                       // silhouette
    else if (nb.some((n) => n && n !== f)) c = colors.edge || colors.outline;   // edges between faces
    else {
      // shading: lighter near the top-left of each face, a highlight along the top face's back edges
      if (f === 'top' && (u > 0.9 || v < 0.08)) c = colors.shine;
      const pips = faces[f];
      // pips with a dark rim so they read on light and dark faces
      if (pips) for (const [pu, pv] of LAYOUT[pips]) { const du = (u - pu) / 0.12, dv = (v - pv) / 0.12, r2 = du * du + dv * dv; if (r2 < 1) c = du + dv < -0.7 ? '#ffffff' : colors.pip; else if (r2 < 1.7) c = colors.edge || colors.outline; }
      const ic = icon?.(f, u, v); if (ic) c = colors[ic] || ic;
    }
    g.fillStyle = c; g.fillRect(x, y, 1, 1);
  }
  return cv;
}

export const DIE_BUTTONS = {
  roll: pixelDie({ top: '#ff5a64', left: '#e0303c', right: '#a8141f', outline: '#2a0307', edge: '#7a0a14', pip: '#fff7ea', shine: '#ffb3b8' }, { top: 5, left: 3, right: 6 }),
  next: pixelDie({ top: '#6fb6ff', left: '#2f78e8', right: '#1546a8', outline: '#04122e', edge: '#0d2f73', pip: '#fff7ea', shine: '#c4e2ff' }, { top: 1, left: 2, right: 3 }),
  back: pixelDie({ top: '#ffe27a', left: '#f0b52a', right: '#b07a0c', outline: '#2a1a00', edge: '#7a5206', pip: '#3a2400', shine: '#fff4c2' }, { top: 4, left: 1, right: 6 }),
};

// Pixel-art shower head (for the three-3s shower): a chrome pipe coming down and a round rose with holes.
export const SHOWER_HEAD = (() => {
  const W = 40, H = 30, cv = document.createElement('canvas'); cv.width = W; cv.height = H;
  const g = cv.getContext('2d'), px = (x, y, c) => { g.fillStyle = c; g.fillRect(x, y, 1, 1); };
  const chrome = ['#5b6670', '#9aa7b2', '#d8e2ea', '#ffffff', '#c4ced6', '#7d8a95'];
  // pipe down from the top, bending left into the head
  for (let y = 0; y < 12; y++) for (let x = 24; x < 30; x++) px(x, y, chrome[x - 24]);
  for (let y = 10; y < 16; y++) for (let x = 18; x < 30; x++) px(x, y, chrome[Math.min(5, y - 10)]);
  // the rose: a wide dome with a flat face full of holes
  for (let y = 14; y < 26; y++) for (let x = 4; x < 36; x++) {
    const dx = (x - 19.5) / 16, dy = (y - 26) / 11;
    if (dx * dx + dy * dy > 1 || y > 25) continue;
    const edge = dx * dx + dy * dy > 0.8;
    px(x, y, edge ? '#4a545d' : chrome[Math.min(5, Math.max(0, Math.round((y - 14) / 2)))]);
  }
  for (let x = 4; x < 36; x++) { px(x, 25, '#3a434b'); px(x, 26, '#6f7b85'); }
  for (let x = 6; x < 34; x += 3) px(x, 26, '#1d242a');           // holes
  for (let x = 2; x < 38; x++) px(x, 27, x % 2 ? '#7fd4ff' : '#4fb3ff');   // first drops
  return cv.toDataURL('image/png');
})();

/** Button die in a dice skin's colours ({f: face, p: pips, e: edge}). */
const hexMix = (a, b, t) => { const p = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)); const A = p(a), B = p(b); return '#' + A.map((v, i) => Math.round(v + (B[i] - v) * t).toString(16).padStart(2, '0')).join(''); };
const skinColors = (skin) => { const f = skin.f; return { top: hexMix(f, '#ffffff', 0.18), left: f, right: hexMix(f, '#000000', 0.32), outline: hexMix(skin.e, '#000000', 0.6), edge: skin.e, pip: skin.p, shine: hexMix(f, '#ffffff', 0.6) }; };
/** Your two dice snugly together (die 2 tucked in behind die 1), each in its own skin. */
export function pairButton(skinA, skinB, facesA, facesB) {
  const W = 74, H = 62, cv = document.createElement('canvas'); cv.width = W; cv.height = H;
  const g = cv.getContext('2d');
  g.drawImage(pixelDieCanvas(skinColors(skinB), facesB), 24, 0);
  g.drawImage(pixelDieCanvas(skinColors(skinA), facesA), 2, 13);
  return cv.toDataURL('image/png');
}
export function skinButton(skin, faces) {
  const f = skin.f;
  return pixelDie({ top: hexMix(f, '#ffffff', 0.18), left: f, right: hexMix(f, '#000000', 0.32), outline: hexMix(skin.e, '#000000', 0.6), edge: skin.e, pip: skin.p, shine: hexMix(f, '#ffffff', 0.6) }, faces);
}
export function blueButton(faces) {
  return pixelDie({ top: '#6fb6ff', left: '#2f78e8', right: '#1546a8', outline: '#04122e', edge: '#0d2f73', pip: '#fff7ea', shine: '#c4e2ff' }, faces);
}
/** Three faces that can really be seen together on a die: none of them opposite another (opposites add to 7). */
export function randomFaces() {
  const top = 1 + Math.floor(Math.random() * 6);
  const left = [1, 2, 3, 4, 5, 6].filter((v) => v !== top && v !== 7 - top)[Math.floor(Math.random() * 4)];
  const opts = [1, 2, 3, 4, 5, 6].filter((v) => ![top, 7 - top, left, 7 - left].includes(v));
  return { top, left, right: opts[Math.floor(Math.random() * opts.length)] };
}

/** An empty beer mug (tap it once your drink's finished). */
export const BEER_MUG = (() => {
  const W = 26, H = 28, cv = document.createElement('canvas'); cv.width = W; cv.height = H;
  const g = cv.getContext('2d'), r = (x, y, w, h, c) => { g.fillStyle = c; g.fillRect(x, y, w, h); };
  r(3, 26, 18, 2, 'rgba(0,0,0,.35)');                       // shadow
  r(2, 4, 17, 22, '#0b0705');                               // outline
  r(3, 5, 15, 20, '#cfe6f2');                               // glass
  r(4, 6, 3, 18, '#ffffff'); r(8, 6, 1, 18, '#eaf6fc');      // shine
  r(14, 6, 3, 18, '#a9c9da');                               // shade
  for (const x of [5, 9, 13]) r(x, 8, 1, 15, '#b6d4e3');     // facets
  r(3, 22, 15, 3, '#e9c25a'); r(3, 21, 15, 1, '#f6dd8a');   // last drop in the bottom
  r(2, 3, 17, 2, '#0b0705'); r(3, 3, 15, 1, '#ffffff');     // rim
  r(4, 5, 2, 1, '#fffbe8'); r(11, 5, 3, 1, '#fffbe8');      // foam remnants
  r(19, 8, 6, 2, '#0b0705'); r(19, 19, 6, 2, '#0b0705'); r(23, 8, 2, 13, '#0b0705');   // handle
  r(19, 10, 4, 1, '#cfe6f2'); r(19, 18, 4, 1, '#a9c9da'); r(22, 10, 1, 9, '#cfe6f2');
  return cv.toDataURL('image/png');
})();
