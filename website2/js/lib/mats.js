// Player mats: unlockable looks for your area of the table. Everyone at the table sees them.
// Each mat paints one repeating tile (pixel art) that's laid over your area; `tile` is its size in table units.

const rnd = (seed) => () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
const speckle = (g, w, h, cols, n, seed) => { const r = rnd(seed); for (let i = 0; i < n; i++) { g.fillStyle = cols[i % cols.length]; g.fillRect(r() * w | 0, r() * h | 0, 1, 1); } };

const hash = (a, b) => { const x = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return x - Math.floor(x); };
const ellipse = (g, x, y, rx, ry, c) => { g.fillStyle = c; for (let dy = -Math.round(ry); dy <= Math.round(ry); dy++) { const hw = Math.round(rx * Math.sqrt(Math.max(0, 1 - (dy / ry) ** 2))); g.fillRect(Math.round(x) - hw, Math.round(y) + dy, hw * 2 + 1, 1); } };
const text = (g, s, x, y, size, c) => { g.font = `${size}px "Press Start 2P", monospace`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = 'rgba(0,0,0,.45)'; g.fillText(s, Math.round(x) + 1, Math.round(y) + 1); g.fillStyle = c; g.fillText(s, Math.round(x), Math.round(y)); };
const PIPS = { 1: [[0, 0]], 4: [[-1, -1], [1, -1], [-1, 1], [1, 1]], 5: [[-1, -1], [1, -1], [0, 0], [-1, 1], [1, 1]], 6: [[-1, -1], [1, -1], [-1, 0], [1, 0], [-1, 1], [1, 1]] };
const pxDie = (g, x, y, s, n, face = '#ffffff', pipc = '#141212') => {
  g.fillStyle = '#141212'; g.fillRect(x - 1, y - 1, s + 2, s + 2); g.fillStyle = face; g.fillRect(x, y, s, s);
  g.fillStyle = n === 1 ? '#c8101a' : pipc; const q = s * 0.28;
  for (const [a, b] of PIPS[n]) g.fillRect(Math.round(x + s / 2 + a * q - 1), Math.round(y + s / 2 + b * q - 1), n === 1 ? 3 : 2, n === 1 ? 3 : 2);
};

export const MATS = [
  { id: 'classic', name: 'Classic Felt', rim: '#e2b65b' },
  {
    // flat, no-shine charcoal with the faintest grain: nothing to look at but the dice
    id: 'matte', name: 'Matte Black', rim: '#8a8a8a', by: 'matMatte', tile: 1.0,
    draw(g, w, h) { g.fillStyle = '#1c1c1e'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#19191b', '#202022', '#1e1e20'], 1100, 61); },
  },
  {
    id: 'velvet', name: 'Royal Velvet', rim: '#ffd34d', by: 'matVelvet', tile: 1.2,
    draw(g, w, h) { g.fillStyle = '#4a1670'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#3d1060', '#5a2184', '#562080'], 1300, 7); },
  },
  {
    id: 'highroller', name: 'High Roller', rim: '#f2c94c', by: 'matHighRoller', tile: 1.6,
    draw(g, w, h) {
      g.fillStyle = '#0f2150'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#0c1b44', '#142a60'], 900, 3);
      // gold diamond lattice
      g.fillStyle = '#c9a040';
      for (let i = 0; i < w; i++) { g.fillRect(i, (i * h / w) | 0, 1, 1); g.fillRect(i, (h - 1 - i * h / w) | 0, 1, 1); }
      g.fillStyle = '#f2d77a'; g.fillRect(w / 2 - 1, h / 2 - 1, 2, 2); g.fillRect(0, 0, 1, 1);
    },
  },
  {
    id: 'bloodmoon', name: 'Blood Moon', rim: '#ff3a2a', by: 'matBloodMoon', tile: 1.4,
    draw(g, w, h) {
      g.fillStyle = '#4a0a10'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#3a060b', '#5c0e16', '#1e0306'], 1400, 11);
      // drips
      const r = rnd(5); g.fillStyle = '#7a0f18';
      for (let i = 0; i < 6; i++) { const x = r() * w | 0, len = 4 + r() * 14 | 0; g.fillRect(x, 0, 2, len); g.fillRect(x, len, 2, 2); }
    },
  },
  {
    id: 'snakeskin', name: 'Snakeskin', rim: '#e3d27a', by: 'matSnakeskin', tile: 0.9,
    draw(g, w, h) {
      g.fillStyle = '#3f4a1a'; g.fillRect(0, 0, w, h);
      // overlapping scales
      const s = 8;
      for (let y = -s; y < h + s; y += s / 2) for (let x = -s; x < w + s; x += s) {
        const ox = (y / (s / 2)) % 2 ? s / 2 : 0;
        for (let dy = 0; dy < s / 2 + 1; dy++) for (let dx = 0; dx < s; dx++) {
          const u = (dx - s / 2 + 0.5) / (s / 2), v = dy / (s / 2 + 1);
          if (u * u + v * v > 1) continue;
          const px = (x + dx + ox + w) % w, py = (y + dy + h) % h;
          g.fillStyle = u * u + v * v > 0.7 ? '#20240c' : v < 0.35 ? '#6f7d30' : '#4f5c22';
          g.fillRect(px | 0, py | 0, 1, 1);
        }
      }
      g.fillStyle = '#e3d27a'; for (let x = 0; x < w; x += 16) g.fillRect(x + 6, h / 2, 2, 1);
    },
  },
  {
    id: 'poolside', name: 'Poolside', rim: '#bfe8ff', by: 'matPoolside', tile: 1.0,
    draw(g, w, h) {
      g.fillStyle = '#1d8fd0'; g.fillRect(0, 0, w, h);
      g.fillStyle = '#2aa3e4'; g.fillRect(1, 1, w / 2 - 2, h / 2 - 2); g.fillRect(w / 2 + 1, h / 2 + 1, w / 2 - 2, h / 2 - 2);
      g.fillStyle = '#e8f6ff'; g.fillRect(0, 0, w, 1); g.fillRect(0, h / 2, w, 1); g.fillRect(0, 0, 1, h); g.fillRect(w / 2, 0, 1, h);   // grout
      // caustic squiggles
      g.fillStyle = '#9fdcff';
      for (let i = 0; i < w; i++) { const y = (h * 0.3 + Math.sin(i * 0.4) * 3) | 0; if (i % 3) g.fillRect(i, y, 1, 1); const y2 = (h * 0.78 + Math.sin(i * 0.33 + 2) * 3) | 0; if (i % 4) g.fillRect(i, y2, 1, 1); }
    },
  },
  {
    id: 'neongrid', name: 'Neon Grid', rim: '#ff2bd6', by: 'matNeonGrid', tile: 1.0,
    draw(g, w, h) {
      g.fillStyle = '#0d0420'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#160a33', '#0a0318'], 400, 13);
      g.fillStyle = '#ff2bd6'; g.fillRect(0, 0, w, 1); g.fillRect(0, h / 2, w, 1);
      g.fillStyle = '#2be4ff'; g.fillRect(0, 0, 1, h); g.fillRect(w / 2, 0, 1, h);
      g.fillStyle = '#ffffff'; g.fillRect(0, 0, 1, 1); g.fillRect(w / 2, h / 2, 1, 1);
    },
  },
  {
    id: 'hellfire', name: 'Hellfire', rim: '#ff7a1a', by: 'matHellfire', tile: 1.3,
    draw(g, w, h) {
      g.fillStyle = '#1a1210'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#241815', '#120c0a'], 900, 17);
      // glowing cracks
      const r = rnd(9);
      for (let k = 0; k < 5; k++) {
        let x = r() * w, y = r() * h;
        for (let s = 0; s < 22; s++) { g.fillStyle = s % 5 ? '#ff5a10' : '#ffe02e'; g.fillRect((x + w) % w | 0, (y + h) % h | 0, 1, 1); x += r() * 2 - 0.6; y += r() * 2 - 1; }
      }
      speckle(g, w, h, ['#ff8a1a', '#ffd23a'], 30, 23);
    },
  },
  {
    id: 'gold', name: 'Solid Gold', rim: '#fff3b0', by: 'matGold', tile: 1.2,
    draw(g, w, h) {
      g.fillStyle = '#c9a032'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#b88f28', '#dcb446', '#a88024'], 1200, 19);
      g.fillStyle = '#fff3b0'; for (let i = 0; i < 10; i++) g.fillRect((i * 13) % w, (i * 29) % h, 1, 1);
      g.fillStyle = '#f2d77a'; for (let i = 0; i < w; i += 2) g.fillRect(i, (i * 0.5) | 0, 1, 1);
    },
  },
  // ---- brand-style mats: made-up brands, merch-style logos in the middle of the mat ----
  {
    id: 'lager', name: 'Snake Eyes Lager', rim: '#e8d49a', by: 'matLager', tile: 1.2,
    draw(g, w, h) { g.fillStyle = '#1d3b22'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#18321c', '#234629'], 1000, 31); },
    logo(g, W, H) {
      ellipse(g, W / 2, H / 2, W * 0.46, H * 0.44, '#e8d49a'); ellipse(g, W / 2, H / 2, W * 0.42, H * 0.39, '#a3161e');
      pxDie(g, W / 2 - 17, H / 2 - 9, 14, 1); pxDie(g, W / 2 + 3, H / 2 - 9, 14, 1);
      text(g, 'SNAKE EYES', W / 2, H * 0.24, 8, '#e8d49a'); text(g, 'LAGER', W / 2, H * 0.76, 10, '#e8d49a'); text(g, 'EST. 1111', W / 2, H * 0.9, 5, '#e8d49a');
    },
  },
  {
    id: 'energy', name: 'Eleven Energy', rim: '#7dff3a', by: 'matEnergy', tile: 1.0,
    draw(g, w, h) { g.fillStyle = '#121414'; g.fillRect(0, 0, w, h); g.fillStyle = '#1b2a14'; for (let i = -h; i < w; i += 16) for (let y = 0; y < h; y++) g.fillRect((i + y + w) % w, y, 4, 1); },
    logo(g, W, H) {
      g.fillStyle = '#7dff3a';
      const bolt = [[0.55, 0.06], [0.3, 0.52], [0.48, 0.52], [0.4, 0.94], [0.72, 0.4], [0.53, 0.4], [0.66, 0.06]];
      g.beginPath(); bolt.forEach(([x, y], i) => (i ? g.lineTo(x * W, y * H * 0.7) : g.moveTo(x * W, y * H * 0.7))); g.closePath(); g.fill();
      text(g, 'XI', W / 2, H * 0.36, 12, '#121414');
      text(g, 'ELEVEN', W / 2, H * 0.8, 10, '#7dff3a'); text(g, 'ENERGY', W / 2, H * 0.93, 7, '#ffffff');
    },
  },
  {
    id: 'deathco', name: 'Death Dice Co.', rim: '#d9d9d9', by: 'matDeathCo', tile: 1.1,
    draw(g, w, h) { g.fillStyle = '#141212'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#1c1a1a', '#0c0b0b'], 1200, 37); },
    logo(g, W, H) {
      // a skull with dice for eyes
      const cx = W / 2, cy = H * 0.4;
      ellipse(g, cx, cy, W * 0.2, H * 0.26, '#e8e2d4'); g.fillStyle = '#e8e2d4'; g.fillRect(cx - W * 0.11, cy + H * 0.12, W * 0.22, H * 0.16);
      pxDie(g, cx - 13, cy - 7, 10, 6, '#141212', '#e8e2d4'); pxDie(g, cx + 3, cy - 7, 10, 5, '#141212', '#e8e2d4');
      g.fillStyle = '#141212'; for (let i = -2; i <= 2; i++) g.fillRect(cx + i * 4 - 1, cy + H * 0.18, 2, H * 0.08);
      text(g, 'DEATH DICE CO.', cx, H * 0.82, 7, '#e8e2d4'); text(g, 'EST. 2019', cx, H * 0.93, 5, '#9a948a');
    },
  },
  {
    id: 'soda', name: 'Doubles Soda', rim: '#ff5a5a', by: 'matSoda', tile: 0.8,
    draw(g, w, h) { g.fillStyle = '#f4ead2'; g.fillRect(0, 0, w, h); g.fillStyle = '#e6574f'; for (let y = 4; y < h; y += 16) for (let x = (y / 16) % 2 ? 12 : 4; x < w; x += 16) g.fillRect(x, y, 3, 3); },
    logo(g, W, H) {
      // a bottle cap
      const cx = W / 2, cy = H / 2, R = Math.min(W, H) * 0.46;
      for (let a = 0; a < 24; a++) { const t = (a / 24) * Math.PI * 2; ellipse(g, cx + Math.cos(t) * R * 0.93, cy + Math.sin(t) * R * 0.93, R * 0.12, R * 0.12, '#2b4f9e'); }
      ellipse(g, cx, cy, R * 0.92, R * 0.92, '#2b4f9e'); ellipse(g, cx, cy, R * 0.78, R * 0.78, '#e6574f'); ellipse(g, cx, cy, R * 0.66, R * 0.66, '#f4ead2');
      pxDie(g, cx - 16, cy - 14, 13, 4); pxDie(g, cx + 3, cy - 14, 13, 4);
      text(g, 'DOUBLES', cx, cy + R * 0.32, 7, '#2b4f9e'); text(g, 'SODA', cx, cy + R * 0.52, 6, '#e6574f');
    },
  },
  {
    id: 'bargain', name: 'Bargain Bin', rim: '#ffd23a', by: 'matBargain', tile: 1.0,
    draw(g, w, h) { g.fillStyle = '#e24f8a'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#d4447d', '#ee6299'], 700, 41); },
    logo(g, W, H) {
      const cx = W / 2;
      g.fillStyle = '#7a4a08'; g.fillRect(cx - 9, H * 0.08, 3, 10); g.fillRect(cx + 6, H * 0.08, 3, 10); g.fillRect(cx - 9, H * 0.08, 18, 3);   // handle
      g.fillStyle = '#ffd23a'; g.fillRect(cx - W * 0.22, H * 0.2, W * 0.44, H * 0.46); g.fillStyle = '#e0a810'; g.fillRect(cx - W * 0.22, H * 0.6, W * 0.44, H * 0.06);
      text(g, '$', cx, H * 0.43, 16, '#e24f8a');
      text(g, 'BARGAIN', cx, H * 0.78, 9, '#ffffff'); text(g, 'BIN', cx, H * 0.92, 7, '#ffd23a');
    },
  },
  {
    id: 'sip', name: 'Sip Happens', rim: '#ffcf5a', by: 'matSip', tile: 1.2,
    draw(g, w, h) { g.fillStyle = '#6b3d1f'; g.fillRect(0, 0, w, h); for (let y = 0; y < h; y += 2) { g.fillStyle = y % 8 ? '#62381c' : '#7a4724'; g.fillRect(0, y, w, 1); } speckle(g, w, h, ['#4a2812'], 60, 43); },
    logo(g, W, H) {
      const cx = W / 2;
      // a frothy mug
      g.fillStyle = '#ffcf5a'; g.fillRect(cx - 12, H * 0.22, 24, H * 0.36); g.fillStyle = '#ffffff'; g.fillRect(cx - 13, H * 0.14, 26, 7); g.fillRect(cx - 9, H * 0.1, 6, 4); g.fillRect(cx + 2, H * 0.1, 8, 4);
      g.fillStyle = '#ffcf5a'; g.fillRect(cx + 12, H * 0.28, 6, 3); g.fillRect(cx + 15, H * 0.28, 3, 12); g.fillRect(cx + 12, H * 0.28 + 10, 6, 3);
      g.fillStyle = '#e0a020'; g.fillRect(cx - 12, H * 0.5, 24, 3);
      g.fillStyle = '#2a160a'; g.fillRect(cx - W * 0.42, H * 0.64, W * 0.84, H * 0.16);   // banner
      text(g, 'SIP HAPPENS', cx, H * 0.72, 8, '#ffcf5a'); text(g, 'BREWING CO.', cx, H * 0.9, 6, '#ffffff');
    },
  },
  // ---- animated mats: the hardest to get ----
  {
    id: 'tide', name: 'Rolling Tide', rim: '#bff6ff', by: 'matTide', tile: 1.0,
    anim(g, w, h, t) {
      for (let y = 0; y < h; y += 8) for (let x = 0; x < w; x += 8) {
        const wv = Math.sin(t * 2.2 - (x + y) * (Math.PI * 2 / 64)), b = 0.5 + 0.5 * wv;
        g.fillStyle = `rgb(${18 + b * 40 | 0},${110 + b * 70 | 0},${150 + b * 60 | 0})`; g.fillRect(x, y, 8, 8);
        g.fillStyle = `rgba(255,255,255,${(0.08 + 0.3 * Math.max(0, wv)).toFixed(2)})`; g.fillRect(x, y, 8, 1); g.fillRect(x, y, 1, 8);
        g.fillStyle = 'rgba(0,30,50,.35)'; g.fillRect(x, y + 7, 8, 1); g.fillRect(x + 7, y, 1, 8);
      }
    },
  },
  {
    id: 'still', name: 'Still Waters', rim: '#9fdcff', by: 'matStill', tile: 1.4,
    anim(g, w, h, t) {
      g.fillStyle = '#0c3556'; g.fillRect(0, 0, w, h);
      for (let k = 0; k < 4; k++) for (let x = 0; x < w; x++) {
        const y = (k * 16 + 6 + Math.sin(x * (Math.PI * 2 / 64) * 2 + t * 1.3 + k) * 2.5 + t * 3) % h;
        g.fillStyle = k % 2 ? 'rgba(159,220,255,.35)' : 'rgba(110,190,240,.3)'; g.fillRect(x, y | 0, 1, 1);
      }
      g.fillStyle = 'rgba(255,255,255,.5)'; const sx = (t * 6) % w; g.fillRect(sx | 0, 20, 2, 1); g.fillRect((sx + 30) % w | 0, 48, 2, 1);
    },
  },
  {
    id: 'grove', name: 'Autumn Grove', rim: '#ff9a3a', by: 'matGrove', tile: 1.2,
    anim(g, w, h, t) {
      g.fillStyle = '#2e3a1a'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#27311a', '#36432a'], 500, 47);
      const cols = ['#d9541e', '#f0a020', '#b8321a', '#e8c23a'];
      for (let i = 0; i < 22; i++) {
        const drift = i % 5 === 0 ? t * 4 : 0;   // a few leaves blow across
        const rust = Math.sin(t * 7 + i * 1.7) > 0.6 ? 1 : 0;   // the rest rustle on the spot
        const x = ((hash(i, 1) * w + drift + rust) % w + w) % w | 0, y = hash(i, 2) * h | 0;
        g.fillStyle = cols[i % 4]; g.fillRect(x, y, 3, 2); g.fillRect(x + 1, y - 1 + rust, 1, 1);
        g.fillStyle = '#6a2a0c'; g.fillRect(x + (rust ? 2 : 0), y + 2, 1, 1);
      }
    },
  },
  {
    id: 'snow', name: 'First Snow', rim: '#ffffff', by: 'matSnow', tile: 1.3,
    anim(g, w, h, t) {
      g.fillStyle = '#16244a'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#1a2a54', '#121e3e'], 600, 53);
      for (let i = 0; i < 26; i++) {
        const sp = 6 + hash(i, 3) * 8, x = (hash(i, 4) * w + Math.sin(t * 1.5 + i) * 2 + w) % w, y = (hash(i, 5) * h + t * sp) % h;
        g.fillStyle = i % 3 ? '#ffffff' : '#bcd4ff'; g.fillRect(x | 0, y | 0, i % 4 ? 1 : 2, i % 4 ? 1 : 2);
      }
    },
  },
  {
    id: 'brickfall', name: 'Brickfall', rim: '#ffb07a', by: 'matBrick', tile: 1.0,
    anim(g, w, h, t) {
      g.fillStyle = '#3a2a24'; g.fillRect(0, 0, w, h);
      const off = (t * 10) % 16;
      for (let r = -1; r < 5; r++) {
        const y = r * 16 + off, row = ((r - Math.floor(t * 10 / 16)) % 4 + 4) % 4;
        for (let c = 0; c < 3; c++) {
          const x = c * 32 + (row % 2 ? 16 : 0), shade = hash(row, c);
          g.fillStyle = shade > 0.66 ? '#a84a2e' : shade > 0.33 ? '#b85a34' : '#9a3f26';
          g.fillRect((x % w), y | 0, 30, 14); if (x + 30 > w) g.fillRect(0, y | 0, x + 30 - w, 14);
          g.fillStyle = 'rgba(255,200,160,.25)'; g.fillRect(x % w, y | 0, 30, 1);
        }
      }
    },
  },
  {
    id: 'stars', name: 'Starfield', rim: '#c8b4ff', by: 'matStars', tile: 1.5,
    anim(g, w, h, t) {
      g.fillStyle = '#0b0718'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#140c2a', '#08050f'], 400, 59);
      for (let i = 0; i < 20; i++) {
        const x = (hash(i, 6) * w + t * 2) % w, y = (hash(i, 7) * h + t * 1) % h, tw = 0.5 + 0.5 * Math.sin(t * (2 + hash(i, 8) * 3) + i);
        g.fillStyle = `rgba(${i % 3 ? '255,255,255' : '200,180,255'},${(0.3 + 0.7 * tw).toFixed(2)})`; g.fillRect(x | 0, y | 0, 1, 1);
        if (tw > 0.85 && i % 4 === 0) { g.fillRect((x | 0) - 1, y | 0, 3, 1); g.fillRect(x | 0, (y | 0) - 1, 1, 3); }
      }
    },
  },
  // ---- CARNAGE MODE unlocks ----
  {
    id: 'ricochet', name: 'Ricochet', rim: '#7fe0ff', by: 'matRicochet', tile: 1.0,
    draw(g, w, h) {
      g.fillStyle = '#071a26'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#0b2433', '#04111a'], 300, 71);
      // a force-field hex lattice, with one red laser streak bouncing through it
      g.fillStyle = '#1f6f8f';
      for (let y = 0; y < h; y += 8) for (let x = (y / 8) % 2 ? 4 : 0; x < w; x += 8) { g.fillRect(x, y, 4, 1); g.fillRect(x + 4, y + 1, 1, 3); }
      g.fillStyle = '#ff3a4a';
      for (let i = 0; i < w; i++) { const y = i < w / 2 ? (h * 0.2 + i * 0.6) : (h * 0.2 + (w - i) * 0.6); g.fillRect(i, y | 0, 1, 1); }
      g.fillStyle = '#ffd0d4'; g.fillRect(w / 2 - 1, (h * 0.2 + w * 0.3) | 0, 2, 2);
    },
  },
  {
    id: 'groundzero', name: 'Ground Zero', rim: '#ff6a10', by: 'matGroundZero', tile: 1.3,
    anim(g, w, h, t) {
      g.fillStyle = '#2a1a10'; g.fillRect(0, 0, w, h); speckle(g, w, h, ['#3a2416', '#1e1208'], 400, 83);
      // cracked, scorched ground with lava glowing in the cracks
      const glow = 0.55 + 0.45 * Math.sin(t * 2.2);
      const cracks = [[[4, 10], [18, 16], [26, 30], [40, 34], [60, 50]], [[50, 4], [44, 18], [52, 28], [40, 34]], [[10, 60], [20, 46], [26, 30]], [[62, 20], [52, 28]]];
      for (const c of cracks) for (let i = 1; i < c.length; i++) {
        const [x0, y0] = c[i - 1], [x1, y1] = c[i], n = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0));
        for (let k = 0; k <= n; k++) {
          const x = (x0 + (x1 - x0) * k / n) * w / 64, y = (y0 + (y1 - y0) * k / n) * h / 64;
          g.fillStyle = `rgba(255,${(90 + 80 * glow) | 0},16,${(0.6 + 0.4 * glow).toFixed(2)})`; g.fillRect(x | 0, y | 0, 1, 1);
          g.fillStyle = 'rgba(255,60,0,.25)'; g.fillRect((x | 0) - 1, y | 0, 3, 1);
        }
      }
    },
  },
];
export const matOf = (id) => MATS.find((m) => m.id === id) || MATS[0];

/** A 64x64 canvas of the mat's tile. */
export function matCanvas(id, size = 64) {
  const m = matOf(id), cv = document.createElement('canvas'); cv.width = cv.height = size;
  const g = cv.getContext('2d');
  if (m.anim) m.anim(g, size, size, 0);
  else if (m.draw) m.draw(g, size, size);
  else { g.fillStyle = '#1f7a45'; g.fillRect(0, 0, size, size); speckle(g, size, size, ['#1b6e3e', '#24864c'], 1100, 1); }
  return cv;
}
/** Little preview for menus. */
export function matSwatch(id, px = 44) {
  const src = matCanvas(id), cv = document.createElement('canvas'); cv.width = cv.height = 32;
  const g = cv.getContext('2d'); g.drawImage(src, 0, 0, 32, 32);
  if (matOf(id).logo) { const lc = document.createElement('canvas'); lc.width = 96; lc.height = 72; matOf(id).logo(lc.getContext('2d'), 96, 72); g.drawImage(lc, 2, 6, 28, 21); }
  g.strokeStyle = matOf(id).rim; g.lineWidth = 2; g.strokeRect(1, 1, 30, 30);
  return `<img class="matsw" src="${cv.toDataURL()}" width="${px}" height="${px}" alt="">`;
}

/** Repaint an animated mat's tile at time t (seconds). Returns false for still mats. */
export function animateMat(id, cv, t) { const m = matOf(id); if (!m.anim) return false; m.anim(cv.getContext('2d'), cv.width, cv.height, t); return true; }

/**
 * The top layer of a special mat, sized to the player's area: the brand logo (if any) in the middle and a
 * stitched, embroidered border all the way round, like a trading-card-game play mat.
 */
export function matOverlay(id, wUnits, dUnits, ppu = 32, mine = true) {
  const m = matOf(id), W = Math.round(wUnits * ppu), H = Math.round(dUnits * ppu);
  const cv = document.createElement('canvas'); cv.width = W; cv.height = H;
  const g = cv.getContext('2d'); g.imageSmoothingEnabled = false;
  if (m.logo) {
    const lc = document.createElement('canvas'); lc.width = 96; lc.height = 72;
    m.logo(lc.getContext('2d'), 96, 72);
    // as big as fits (whole or half steps keep the pixels square); yours sits mid-area, others' up top, clear of the score
    const sc = Math.max(0.5, Math.floor(Math.min(W * (mine ? 0.6 : 0.9) / 96, H * 0.36 / 72) * 2) / 2);
    g.globalAlpha = 0.92; g.drawImage(lc, Math.round(W / 2 - 48 * sc), Math.round(H * (mine ? 0.56 : 0.27) - 36 * sc), Math.round(96 * sc), Math.round(72 * sc)); g.globalAlpha = 1;
  }
  // embroidered edge: a dark binding, an overlocked stitch running round it, and a fine inner stitch line
  const b = Math.max(5, Math.round(ppu * 0.16)), rim = m.rim, dark = '#120c08';
  g.fillStyle = dark; g.fillRect(0, 0, W, b); g.fillRect(0, H - b, W, b); g.fillRect(0, 0, b, H); g.fillRect(W - b, 0, b, H);
  g.fillStyle = rim;
  for (let x = 0; x < W; x += 3) { for (const y0 of [1, H - b + 1]) for (let k = 0; k < b - 2; k++) if ((x + k) % 6 < 2) g.fillRect(x + (k >> 1), y0 + k, 1, 1); }
  for (let y = 0; y < H; y += 3) { for (const x0 of [1, W - b + 1]) for (let k = 0; k < b - 2; k++) if ((y + k) % 6 < 2) g.fillRect(x0 + k, y + (k >> 1), 1, 1); }
  g.globalAlpha = 0.7;
  for (let x = b + 3; x < W - b - 3; x += 5) { g.fillRect(x, b + 2, 3, 1); g.fillRect(x, H - b - 3, 3, 1); }
  for (let y = b + 3; y < H - b - 3; y += 5) { g.fillRect(b + 2, y, 1, 3); g.fillRect(W - b - 3, y, 1, 3); }
  g.globalAlpha = 1;
  return cv;
}
