// Classic pixel fire (the Doom PSX fire): heat rises from the bottom row and cools.
const PALETTE = [
  [7, 7, 7], [31, 7, 7], [47, 15, 7], [71, 15, 7], [87, 23, 7], [103, 31, 7], [119, 31, 7], [143, 39, 7], [159, 47, 7], [175, 63, 7],
  [191, 71, 7], [199, 71, 7], [223, 79, 7], [223, 87, 7], [223, 87, 7], [215, 95, 7], [215, 95, 7], [215, 103, 15], [207, 111, 15],
  [207, 119, 15], [207, 127, 15], [207, 135, 23], [199, 135, 23], [199, 143, 23], [199, 151, 31], [191, 159, 31], [191, 159, 31],
  [191, 167, 39], [191, 167, 39], [191, 175, 47], [183, 175, 47], [183, 183, 47], [183, 183, 55], [207, 207, 111], [223, 223, 159],
  [239, 239, 199], [255, 255, 255],
];
const TOP = PALETTE.length - 1;

export class Fire {
  constructor(w, h) {
    this.w = w; this.h = h;
    this.heat = new Uint8Array(w * h);
    this.canvas = document.createElement('canvas'); this.canvas.width = w; this.canvas.height = h;
    this.g = this.canvas.getContext('2d');
    this.img = this.g.createImageData(w, h);
    this.acc = 0;
  }
  /** strength 0..1 sets how hot the source row is. */
  step(dt, strength = 1) {
    this.acc += dt; if (this.acc < 1 / 30) return false; this.acc = 0;
    const { w, h, heat } = this;
    const src = Math.round(TOP * Math.min(1, strength));
    for (let x = 0; x < w; x++) heat[(h - 1) * w + x] = Math.random() < 0.85 ? src : src >> 1;
    for (let y = 1; y < h; y++) for (let x = 0; x < w; x++) {
      const i = y * w + x, v = heat[i];
      if (!v) { heat[i - w] = 0; continue; }
      const r = Math.random() * 3.99 | 0, dst = i - w - r + 1;
      if (dst >= 0) heat[dst] = Math.max(0, v - (r & 1));
    }
    const d = this.img.data;
    for (let i = 0; i < w * h; i++) {
      const c = PALETTE[heat[i]];
      d[i * 4] = c[0]; d[i * 4 + 1] = c[1]; d[i * 4 + 2] = c[2]; d[i * 4 + 3] = Math.min(255, heat[i] * 11);
    }
    this.g.putImageData(this.img, 0, 0);
    return true;
  }
}

/**
 * Cartoon pixel flames like a sprite sheet: tall licking tongues in crisp colour bands
 * (cream at the base, then yellow, orange, red), with a few sparks flicking off the tips.
 * Same interface as Fire: step(dt, strength) redraws the canvas.
 */
const BANDS = [[0.2, '#fff3c4'], [0.42, '#ffe02e'], [0.64, '#ffa61a'], [0.84, '#ff5a10'], [1.01, '#e61e0a']];
export class Flames {
  constructor(w, h) {
    this.w = w; this.h = h; this.t = Math.random() * 9; this.acc = 0;
    this.canvas = document.createElement('canvas'); this.canvas.width = w; this.canvas.height = h;
    this.g = this.canvas.getContext('2d');
    this.sparks = [];
    this.jit = Array.from({ length: w * h }, () => (Math.random() - 0.5) * 0.09);
  }
  step(dt, strength = 1) {
    this.acc += dt; if (this.acc < 1 / 12) return false;   // choppy, sprite-like frame rate
    this.t += this.acc; this.acc = 0;
    const { w, h, g, t } = this;
    g.clearRect(0, 0, w, h);
    const n = Math.round(w / 16), tongues = [];
    for (let j = 0; j < n; j++) {
      const c = (j + 0.5) * (w / n) + Math.sin(t * 2.1 + j * 2.7) * 2.5;
      const peak = h * strength * (0.62 + 0.34 * Math.abs(Math.sin(t * 2.9 + j * 1.9)) + 0.12 * Math.sin(t * 7 + j));
      tongues.push([c, peak, 8 + 2 * Math.sin(t * 1.3 + j)]);
    }
    const col = [];
    for (let x = 0; x < w; x++) {
      let hh = h * strength * 0.3;
      for (const [c, peak, half] of tongues) {
        for (const cc of [c, c - w, c + w]) {   // wrap so strips tile seamlessly
          const d = Math.abs(x - cc) / half;
          if (d < 1) hh = Math.max(hh, peak * Math.pow(1 - d, 1.2));
        }
      }
      col.push(Math.min(h, hh));
    }
    for (let x = 0; x < w; x++) {
      const hh = col[x];
      for (let y = 0; y < hh; y++) {
        const r = y / hh + this.jit[y * w + x] * (y > 1 ? 1 : 0);
        g.fillStyle = (BANDS.find((b) => r < b[0]) || BANDS[4])[1];
        const sway = Math.round(Math.sin(t * 6 + y * 0.35 + x * 0.21) * (y / h) * 3);   // tips lick sideways
        g.fillRect((x + sway + w) % w, h - 1 - y, 1, 1);
      }
    }
    // sparks flick off the tips and drift up
    if (Math.random() < 0.9 * strength) { const x = Math.random() * w | 0; this.sparks.push([x, h - col[x] - 1, Math.random() < 0.5 ? '#ff5a10' : '#e61e0a', 3 + Math.random() * 4 | 0]); }
    this.sparks = this.sparks.filter((s) => { s[1] -= 1 + Math.random(); s[3]--; return s[3] > 0 && s[1] > 0; });
    for (const [x, y, c] of this.sparks) { g.fillStyle = c; g.fillRect(x, y | 0, 1, 1); }
    return true;
  }
}
