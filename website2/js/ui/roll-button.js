// The Roll button. Hold it to charge (let go at the top of the sweep for a perfect throw), or pick the dice
// up: they hang from your finger and fly the way you fling them. Space works too, like holding the button.

import { HeldDice } from '../lib/buttondice.js';
import { clamp } from './dom.js';
import { TRAY } from '../lib/tray.js';

const CHARGE_PERIOD = 1400, PERFECT_WINDOW_MS = 17;
export const CHARGE_PERFECT = 1 - (PERFECT_WINDOW_MS / 2) * 2 / CHARGE_PERIOD;
/** 0 → 1 → 0 over each period since t0. */
const chargeAt = (t0) => { const k = ((performance.now() - t0) % CHARGE_PERIOD) / CHARGE_PERIOD; return 1 - Math.abs(1 - 2 * k); };

export class RollButton {
  /**
   * button: the Roll button. table: the Table. me(): your id. canRoll(): may you throw now.
   * dice(): the dice you're about to throw ({ id, death, skin }). onRoll(intensity, { aim, perfect }).
   */
  constructor({ button, table, me, canRoll, dice, onRoll }) {
    Object.assign(this, { button, table, me, canRoll, dice, onRoll });
    this.held = new HeldDice(); this.charging = 0; this.drag = null;
    this.bar = button.querySelector('.charge'); this.fill = button.querySelector('.charge i');
    this.bar.style.setProperty('--perfect', `${((1 - CHARGE_PERFECT) * 100).toFixed(2)}%`);

    button.addEventListener('pointerdown', (e) => this.down(e));
    button.addEventListener('pointermove', (e) => this.move(e));
    button.addEventListener('pointerup', () => this.release());
    button.addEventListener('lostpointercapture', () => { if (this.charging) this.release(); });
    button.addEventListener('pointercancel', () => { this.charging = 0; this.endDrag(); this.showCharge(0); });
    button.addEventListener('click', (e) => { if (e.detail === 0 && canRoll()) onRoll(0.55, {}); });   // keyboard Enter
    addEventListener('keydown', (e) => {
      if (e.code !== 'Space' || e.repeat || e.target.matches('input') || !canRoll()) return;
      this.charging = performance.now(); button.classList.add('charging'); e.preventDefault();
    });
    addEventListener('keyup', (e) => { if (e.code === 'Space') this.release(); });
  }

  get active() { return !!this.charging || this.held.active || !!this.drag; }

  /** Every frame: the charge bar follows the sweep. */
  frame() { if (this.charging && !this.drag?.on) this.showCharge(chargeAt(this.charging)); }

  /** Screen pixels per table unit where your dice land, so the dice in your hand match the ones on the felt. */
  unitPx() {
    const t = this.table, a = t.trayScreenOf(this.me(), 0, 0), b = t.trayScreenOf(this.me(), 1, 0);
    return a && b ? Math.max(20, Math.hypot(b.x - a.x, b.y - a.y)) : 40;
  }

  down(e) {
    if (!this.canRoll()) return;
    this.charging = performance.now();
    this.button.classList.add('charging'); this.button.setPointerCapture?.(e.pointerId); e.preventDefault();
    this.drag = { x0: e.clientX, y0: e.clientY, on: false, pts: [[e.clientX, e.clientY, performance.now()]] };
    try {
      this.held.pick(this.dice(), this.unitPx(), this.table.pix || 2);
      this.held.move(e.clientX, e.clientY);
      this.button.classList.add('picked');
    } catch (err) { console.warn(err); }
  }

  move(e) {
    const d = this.drag;
    if (!d || !this.charging) return;
    const now = performance.now();
    d.pts.push([e.clientX, e.clientY, now]);
    while (d.pts.length > 2 && now - d.pts[0][2] > 120) d.pts.shift();
    if (!d.on && Math.hypot(e.clientX - d.x0, e.clientY - d.y0) > 14) { d.on = true; this.showCharge(0); this.button.classList.add('lifted'); }
    this.held.move(e.clientX, e.clientY);
  }

  endDrag() { this.held.drop(); this.waiting = false; this.button.classList.remove('lifted', 'picked'); this.drag = null; }
  /** The throw's gone to the server: the dice stay where your finger left them until drop(). */
  letGo() { this.waiting = this.held.active; this.button.classList.remove('lifted', 'picked'); this.drag = null; }
  /** The throw arrived (or never will): the dice in your hand go. */
  drop() { if (this.waiting) this.endDrag(); }

  release() {
    if (!this.charging) return;
    const level = chargeAt(this.charging), d = this.drag;
    this.charging = 0; this.button.classList.remove('charging'); this.showCharge(0);
    if (d?.on) {
      // a fling: the speed and direction of the last ~120 ms of movement
      const a = d.pts[0], b = d.pts[d.pts.length - 1], ms = Math.max(16, b[2] - a[2]);
      const vx = (b[0] - a[0]) / ms * 1000, vy = (b[1] - a[1]) / ms * 1000, speed = Math.hypot(vx, vy);
      // where you let go, as a fraction of your tray (the server throws from there)
      const t = this.table, me = this.me();
      const tl = t.trayScreenOf(me, TRAY.x0, TRAY.z0), br = t.trayScreenOf(me, TRAY.x1, TRAY.z1);
      const fx = tl && br ? clamp((b[0] - tl.x) / (br.x - tl.x), 0.1, 0.9) : 0.5, fz = tl && br ? clamp((b[1] - tl.y) / (br.y - tl.y), 0.15, 0.95) : 0.9;
      // a gentle let-go just drops the dice; a flick sends them the way you flicked
      let dx = 0, dz = -1;
      if (speed > 250) { dx = vx / speed; dz = vy / speed; if (dz > -0.25) dz = -0.25; const l = Math.hypot(dx, dz); dx /= l; dz /= l; }
      this.letGo();
      this.onRoll(clamp(0.15 + speed / (innerHeight * 3.2), 0.15, 1), { aim: { fx, fz, dx, dz } });
      return;
    }
    this.letGo();
    if (level >= CHARGE_PERFECT) { this.onRoll(1, { perfect: true }); return; }   // let go right at the top of the sweep
    this.onRoll(0.3 + 0.7 * clamp(level, 0, 1), {});
  }

  /** Cancel any press in progress (the button vanished under your finger). */
  reset() { this.charging = 0; this.endDrag(); this.button.classList.remove('charging'); this.showCharge(0); }

  showCharge(level) {
    this.fill.style.width = `${(level * 100).toFixed(1)}%`;
    this.bar.classList.toggle('show', level > 0); this.bar.classList.toggle('max', level >= CHARGE_PERFECT);
  }
}
