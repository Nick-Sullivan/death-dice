// Shake-to-roll. Measures how hard the phone is shaken and turns that into a
// throw intensity from 0 to 1 when the shake stops.
export class Shake {
  constructor({ onThrow, onLevel }) {
    this.onThrow = onThrow; this.onLevel = onLevel || (() => {});
    this.enabled = false; this.state = 'idle'; this.peak = 0; this.quietSince = 0; this.started = 0; this.cool = 0;
    this.g = null;
    this.listener = (e) => this.motion(e);
  }
  get supported() { return typeof window.DeviceMotionEvent !== 'undefined' && ('ontouchstart' in window || navigator.maxTouchPoints > 0); }
  get needsPermission() { return typeof DeviceMotionEvent?.requestPermission === 'function'; }

  /** Shakes are really arriving. */
  get on() { return this.enabled && !!this.seen; }

  disable() {
    removeEventListener('devicemotion', this.listener);
    this.enabled = false; this.state = 'idle'; this.onLevel(0);
  }

  /** Resolves to whether shakes are arriving. Browsers that ask for permission only do it from a tap. Their
   *  answer isn't taken as final: Chrome says 'prompt' outside a tap, but may send the readings anyway. */
  async enable() {
    if (!this.supported) return false;
    if (!this.enabled) addEventListener('devicemotion', this.listener);
    this.enabled = true;
    let allowed = true;
    if (this.needsPermission) {
      try { allowed = await DeviceMotionEvent.requestPermission() === 'granted'; } catch { allowed = false; }
    }
    // Phones send motion readings many times a second. If none arrive, the sensor is blocked (an embedded
    // page, like an artifact viewer, may not be allowed the motion sensor at all).
    const got = this.seen || await new Promise((res) => { (this.waiters ||= []).push(res); setTimeout(() => res(!!this.seen), 1500); });
    this.blocked = allowed && !got;
    return this.on;
  }

  motion(e) {
    if (!this.seen && (e.acceleration?.x != null || e.accelerationIncludingGravity?.x != null)) { this.seen = true; (this.waiters || []).forEach((r) => r(true)); this.waiters = []; }
    let x, y, z;
    const a = e.acceleration;
    if (a && a.x != null) { x = a.x; y = a.y; z = a.z; }
    else {
      const ag = e.accelerationIncludingGravity; if (!ag || ag.x == null) return;
      // remove gravity with a simple low-pass estimate
      this.g = this.g ? this.g.map((v, i) => v * 0.85 + [ag.x, ag.y, ag.z][i] * 0.15) : [ag.x, ag.y, ag.z];
      x = ag.x - this.g[0]; y = ag.y - this.g[1]; z = ag.z - this.g[2];
    }
    const m = Math.hypot(x, y, z), now = performance.now();
    if (now < this.cool) return;
    const START = 13, STOP = 6, MAX = 42;
    if (this.state === 'idle') {
      if (m > START) { this.state = 'shaking'; this.peak = m; this.started = now; this.quietSince = 0; }
      return;
    }
    this.peak = Math.max(this.peak, m);
    const level = Math.min(1, (this.peak - START) / (MAX - START));
    this.onLevel(level);
    if (m < STOP) { this.quietSince ||= now; } else this.quietSince = 0;
    if ((this.quietSince && now - this.quietSince > 220) || now - this.started > 1600) {
      this.state = 'idle'; this.cool = now + 900;
      this.onLevel(0);
      this.onThrow(Math.max(0.1, level));
    }
  }
}
