// HTML drawn over each player's area of the table: their score in a circle, stamps ("DRINK"), and the
// shower, cash and uh-oh effects. place() keeps them over the right area every frame.

import { esc } from './dom.js';
import { SHOWER_HEAD } from '../lib/pixeldice.js';

// Chunky pixel digits for the score circles (5x7, drawn bold), scaled up with crisp pixels.
const DIGITS = {
  0: ['01110', '10001', '10011', '10101', '11001', '10001', '01110'], 1: ['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
  2: ['01110', '10001', '00001', '00010', '00100', '01000', '11111'], 3: ['11110', '00001', '00001', '01110', '00001', '00001', '11110'],
  4: ['00010', '00110', '01010', '10010', '11111', '00010', '00010'], 5: ['11111', '10000', '10000', '11110', '00001', '00001', '11110'],
  6: ['00110', '01000', '10000', '11110', '10001', '10001', '01110'], 7: ['11111', '00001', '00010', '00100', '01000', '01000', '01000'],
  8: ['01110', '10001', '10001', '01110', '10001', '10001', '01110'], 9: ['01110', '10001', '10001', '01111', '00001', '00010', '01100'],
};

function pixelNumber(text) {
  const cw = 7, cv = document.createElement('canvas');
  cv.width = text.length * cw; cv.height = 9; cv.className = 'pxnum';
  const g = cv.getContext('2d');
  const draw = (dx, dy, colour) => {
    g.fillStyle = colour;
    [...text].forEach((ch, k) => (DIGITS[ch] || []).forEach((row, y) => [...row].forEach((bit, x) => {
      if (bit === '1') g.fillRect(k * cw + x + dx, y + dy, 2, 1);   // 2 wide: bold strokes
    })));
  };
  draw(1, 1, 'rgba(0,0,0,.28)');   // drop shadow
  draw(0, 0, '#140c05');
  cv.style.width = `calc(${Math.min(0.76, 0.42 * text.length)} * 100%)`;
  return cv;
}

export class Labels {
  constructor(table, root) {
    this.table = table; this.root = root;
    this.scores = new Map(); this.effects = new Map();   // pid -> element; effects keyed `${kind}:${pid}`
  }

  /** A player's total in a circle; result: '' while the round is on, else 'win' | 'lose'. */
  score(pid, total, { result = '', title = '' } = {}) {
    let el = this.scores.get(pid);
    if (!el) { el = document.createElement('div'); el.className = 'score'; this.root.appendChild(el); this.scores.set(pid, el); }
    el.hidden = false;
    const text = String(total);
    if (el.dataset.n !== text) { el.dataset.n = text; el.replaceChildren(pixelNumber(text)); el.setAttribute('aria-label', text); }
    el.classList.toggle('win', result === 'win'); el.classList.toggle('lose', result === 'lose');
    el.title = title;
  }
  hideScore(pid) { const el = this.scores.get(pid); if (el) el.hidden = true; }

  /** Something that happened to one player, stamped across their area with a flash for a few seconds. */
  stamp(pid, text, colour = '#ff2a2a') {
    if (!this.table.order.includes(pid)) return false;
    const el = this.effect('stamp', pid, `<b>${esc(text)}</b>`);
    el.style.setProperty('--c', colour);
    this.table.flash(pid, colour);
    setTimeout(() => this.remove('stamp', pid, el), 2600);
    return true;
  }
  /** Three 3s: a shower over their area until the next round. */
  shower(pid) { this.effect('shower', pid, `<div class="water"></div><div class="rain"></div><img class="head" alt="" src="${SHOWER_HEAD}">`); }
  /** Five 5s: dollar signs all over their area until the next round. */
  cash(pid) {
    this.effect('cash', pid, Array.from({ length: 26 }, (_, i) => `<b style="left:${(Math.random() * 92).toFixed(1)}%;top:${(Math.random() * 90).toFixed(1)}%;animation-delay:${(i * 0.12 + Math.random() * 0.2).toFixed(2)}s;--s:${(0.8 + Math.random() * 0.9).toFixed(2)}">$</b>`).join(''));
  }
  /** Uh oh: a red glow pulses round each of these players' areas. */
  uhoh(pids) {
    for (const key of [...this.effects.keys()]) if (key.startsWith('uhoh-zone:') && !pids.includes(key.slice(10))) this.remove('uhoh-zone', key.slice(10));
    for (const pid of pids) this.effect('uhoh-zone', pid, '');
  }
  has(kind, pid) { return this.effects.has(`${kind}:${pid}`); }

  effect(kind, pid, html) {
    const key = `${kind}:${pid}`;
    if (this.effects.has(key) && kind !== 'stamp') return this.effects.get(key);
    this.effects.get(key)?.remove();
    const el = document.createElement('div'); el.className = kind; el.innerHTML = html;
    this.root.appendChild(el); this.effects.set(key, el);
    return el;
  }
  remove(kind, pid, only) {
    const key = `${kind}:${pid}`, el = this.effects.get(key);
    if (!el || (only && el !== only)) return;
    el.remove(); this.effects.delete(key);
  }

  /** The new round: showers, cash and glows go. */
  clearEffects() { for (const [key, el] of this.effects) if (!key.startsWith('stamp:')) { el.remove(); this.effects.delete(key); } }
  /** Forget everyone (leaving the game). */
  clear() { for (const el of [...this.scores.values(), ...this.effects.values()]) el.remove(); this.scores.clear(); this.effects.clear(); }

  /** Every frame: keep each label over its area. me: your id (your circle is smaller than opponents'). */
  place(me) {
    const t = this.table;
    for (const [key, el] of this.effects) {
      const pid = key.slice(key.indexOf(':') + 1), z = t.zoneSize(pid);
      if (!z) { el.remove(); this.effects.delete(key); continue; }
      const a = t.screenOf(pid, -z.w / 2, -z.d / 2 + z.band), b = t.screenOf(pid, z.w / 2, z.d / 2);
      if (!a || !b) continue;
      Object.assign(el.style, { left: `${Math.round(a.x)}px`, top: `${Math.round(a.y)}px`, width: `${Math.round(b.x - a.x)}px`, height: `${Math.round(b.y - a.y)}px` });
      if (key.startsWith('stamp:')) {   // one word a line if need be, sized so the longest word fits
        const words = el.textContent.split(' '), longest = Math.max(...words.map((w) => w.length));
        el.style.fontSize = `${Math.round(Math.max(10, Math.min((b.x - a.x) / (longest * 1.05 + 1.2), (b.y - a.y) / (words.length * 1.4 + 1), 72)))}px`;
      }
    }
    for (const [pid, el] of this.scores) {
      const z = t.zoneSize(pid);
      if (!z || el.hidden) continue;
      const c = t.screenOf(pid, 0, 0), a = t.screenOf(pid, -z.w / 2, 0), b = t.screenOf(pid, z.w / 2, 0);
      if (!c || !a || !b) continue;
      const zw = b.x - a.x, top = t.screenOf(pid, 0, -z.d / 2 + z.band), bot = t.screenOf(pid, 0, z.d / 2);
      const zh = top && bot ? bot.y - top.y : zw, mine = pid === me;
      const size = Math.round(Math.max(56, Math.min(zw * (mine ? 0.5 : 0.8), zh * (mine ? 0.36 : 0.42), 260)));
      if (el.dataset.size !== String(size)) {
        el.dataset.size = size;
        Object.assign(el.style, { width: `${size}px`, height: `${size}px`, fontSize: `${Math.round(size * 0.46)}px`, borderWidth: `${Math.max(3, Math.round(size / 22))}px` });
      }
      el.style.transform = `translate(${Math.round(c.x - el.offsetWidth / 2)}px,${Math.round(c.y - el.offsetHeight / 2)}px)`;
    }
  }
}
