// Sounds: synthesised dice clatter, and the original can-crack recordings for a new round.
export class Sound {
  /** cracks: [{ url, w: weight, vol }] - one is picked at random (by weight) at the start of each round. */
  constructor(cracks = []) {
    this.on = true; this.cracks = cracks.map((c) => (typeof c === 'string' ? { url: c, w: 1, vol: 1 } : c)); this.ctx = null; this.buffers = []; this.lastHit = 0;
    // Browsers only allow sound after a user gesture, and on touch screens only the end of a tap
    // counts (pointerup/touchend/click), not pointerdown. The listeners stay for the whole session: iOS
    // suspends ("interrupted") the audio whenever the phone locks, the app is switched, a call or
    // notification comes in, and only a later tap may start it again.
    const unlock = () => this.wake(true);
    ['pointerup', 'touchend', 'click', 'keydown'].forEach((e) => addEventListener(e, unlock, true));
    document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'visible') this.wake(false); });
    addEventListener('pageshow', () => this.wake(false));
  }
  init() {
    if (this.ctx) return;
    try {
      this.ctx = new (window.AudioContext || window.webkitAudioContext)();
      this.stuck = 0;
      this.cracks.forEach((_, i) => this.load(i));
    } catch {}
  }
  /** Get the audio running again. gesture: called from inside a tap, where browsers allow it. */
  wake(gesture) {
    if (gesture) this.init();
    const c = this.ctx;
    if (!c || c.state === 'running') return;
    // iOS sometimes leaves a context stuck after an interruption: resume() never takes. If it is still
    // not running on a later tap, swap in a fresh context (the decoded recordings carry over).
    if (gesture && this.stuck && performance.now() - this.stuck > 400) {
      try { c.close(); } catch {}
      this.ctx = null; this.hitNoise = null; this.init();
      this.ctx?.resume?.().catch(() => {});
      window.__audioLog?.('sound: replaced a stuck audio context');
      return;
    }
    if (gesture && !this.stuck) this.stuck = performance.now();
    c.resume?.().then(() => { if (c.state === 'running') this.stuck = 0; }).catch(() => {});
  }
  hit(strength, mine) {
    if (!this.on || !this.ctx) return;
    const now = this.ctx.currentTime;
    if (now - this.lastHit < 0.04) return;
    this.lastHit = now;
    // A die knocking on the table: a short, soft-started woody tone plus a little low-passed rattle.
    // (Every sound fades in over a few ms and out to near silence: starting or stopping at full level is what clicks.)
    const c = this.ctx, vol = Math.min(1, 0.15 + strength) * (mine ? 0.55 : 0.22);
    const f0 = 380 + Math.random() * 320;
    const o = c.createOscillator(); o.type = 'sine';
    o.frequency.setValueAtTime(f0, now); o.frequency.exponentialRampToValueAtTime(f0 * 0.75, now + 0.07);
    const og = c.createGain(); og.gain.setValueAtTime(0, now); og.gain.linearRampToValueAtTime(vol, now + 0.004); og.gain.exponentialRampToValueAtTime(0.0003, now + 0.08);
    o.connect(og).connect(c.destination); o.start(now); o.stop(now + 0.09);
    if (!this.hitNoise) {
      const b = c.createBuffer(1, Math.ceil(c.sampleRate * 0.06), c.sampleRate), d = b.getChannelData(0);
      for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
      this.hitNoise = b;
    }
    const src = c.createBufferSource(); src.buffer = this.hitNoise;
    const f = c.createBiquadFilter(); f.type = 'lowpass'; f.frequency.value = 1400 + Math.random() * 800; f.Q.value = 0.7;
    const g = c.createGain(); g.gain.setValueAtTime(0, now); g.gain.linearRampToValueAtTime(vol * 0.45, now + 0.003); g.gain.exponentialRampToValueAtTime(0.0003, now + 0.05);
    src.connect(f).connect(g).connect(c.destination); src.start(now); src.stop(now + 0.06);
    if (mine && strength > 0.3 && navigator.vibrate) try { navigator.vibrate(Math.round(10 + strength * 25)); } catch {}
  }
  load(i) {
    if (this.buffers[i] || this.loading?.[i]) return;
    (this.loading ||= [])[i] = fetch(this.cracks[i].url).then((r) => r.arrayBuffer()).then((b) => new Promise((ok, no) => this.ctx.decodeAudioData(b, ok, no)))
      .then((buf) => { this.buffers[i] = buf; }).catch(() => { this.loading[i] = null; });
  }
  /** New round: the original game's weighted pick of can cracks, impressions and the rare surprise. */
  crack() {
    if (!this.on || !this.ctx) return;
    const total = this.cracks.reduce((a, c) => a + c.w, 0);
    let r = Math.random() * total, i = 0;
    while (i < this.cracks.length - 1 && (r -= this.cracks[i].w) > 0) i++;
    if (!this.buffers[i]) {   // not downloaded yet: use the heaviest one that is, and fetch this one for next time
      this.load(i);
      i = this.cracks.map((c, k) => [c.w, k]).filter(([, k]) => this.buffers[k]).sort((a, b) => b[0] - a[0])[0]?.[1];
      if (i == null) return;
    }
    const src = this.ctx.createBufferSource(); src.buffer = this.buffers[i];
    const g = this.ctx.createGain(); g.gain.value = this.cracks[i].vol ?? 1;
    src.connect(g).connect(this.ctx.destination); src.start();
    this.lastCrack = this.cracks[i].url;
  }
  /** Running water for the three-3s shower. */
  shower() {
    if (!this.on || !this.ctx) return;
    const t = this.ctx.currentTime, len = 5, buf = this.ctx.createBuffer(1, Math.ceil(this.ctx.sampleRate * len), this.ctx.sampleRate), d = buf.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    const src = this.ctx.createBufferSource(); src.buffer = buf;
    const f = this.ctx.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = 2600; f.Q.value = 0.7;
    const g = this.ctx.createGain(); g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(0.22, t + 0.4); g.gain.setValueAtTime(0.22, t + 3.8); g.gain.linearRampToValueAtTime(0, t + len);
    src.connect(f).connect(g).connect(this.ctx.destination); src.start();
  }
  whoosh(power = 1) {
    if (!this.on || !this.ctx) return;
    const t = this.ctx.currentTime, len = 0.9, buf = this.ctx.createBuffer(1, Math.ceil(this.ctx.sampleRate * len), this.ctx.sampleRate), d = buf.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * Math.sin(Math.PI * i / d.length);
    const src = this.ctx.createBufferSource(); src.buffer = buf;
    const f = this.ctx.createBiquadFilter(); f.type = 'lowpass'; f.frequency.setValueAtTime(300, t); f.frequency.linearRampToValueAtTime(1400 + 400 * power, t + len);
    const g = this.ctx.createGain(); g.gain.value = 0.35;
    src.connect(f).connect(g).connect(this.ctx.destination); src.start();
  }

  // ---------- CARNAGE MODE power-up sounds (all synthesised, nothing to download) ----------
  /** Shared bits: a noise source (white, or brown for rumbles), a gain envelope and an output. */
  _noise(len, brown = false) {
    const c = this.ctx, buf = c.createBuffer(1, Math.ceil(c.sampleRate * len), c.sampleRate), d = buf.getChannelData(0);
    let last = 0;
    for (let i = 0; i < d.length; i++) { const w = Math.random() * 2 - 1; if (brown) { last = (last + 0.02 * w) / 1.02; d[i] = last * 3.5; } else d[i] = w; }
    const src = c.createBufferSource(); src.buffer = buf; return src;
  }
  _env(points, peak = 1) {   // points: [[time, level 0..1], ...] from now
    const g = this.ctx.createGain(), t = this.ctx.currentTime;
    g.gain.setValueAtTime(0.0001, t);
    for (const [dt, v] of points) g.gain.linearRampToValueAtTime(Math.max(0.0001, v * peak), t + dt);
    return g;
  }
  _osc(type, f0, f1, len, at = 0) {
    const o = this.ctx.createOscillator(), t = this.ctx.currentTime + at; o.type = type;
    o.frequency.setValueAtTime(f0, t); if (f1 != null) o.frequency.exponentialRampToValueAtTime(Math.max(1, f1), t + len);
    o.start(t); o.stop(t + len + 0.05); return o;
  }
  _filter(type, freq, q = 1) { const f = this.ctx.createBiquadFilter(); f.type = type; f.frequency.value = freq; f.Q.value = q; return f; }
  _out(node, vol = 1) { const g = this.ctx.createGain(); g.gain.value = vol * (this.fxVol ?? 0.8); node.connect(g).connect(this.ctx.destination); return g; }
  _ok() { return this.on && this.ctx; }

  /** Force Field: a low hum that swells and settles. */
  forcefield() {
    if (!this._ok()) return;
    const len = 2.6, env = this._env([[0.4, 1], [1.8, 0.8], [len, 0]], 0.35);
    for (const [f, v] of [[62, 1], [124, 0.45], [186, 0.2]]) { const o = this._osc('sine', f, null, len), g = this.ctx.createGain(); g.gain.value = v; o.connect(g).connect(env); }
    const trem = this._osc('sine', 6, null, len), tg = this.ctx.createGain(); tg.gain.value = 0.12; trem.connect(tg).connect(env.gain);
    this._out(env);
  }
  /** Orbital Laser, part one: a rising charge-up hum. (Part two, zap(), plays when the die goes.) */
  laserCharge() {
    if (!this._ok()) return;
    const len = 0.85, env = this._env([[0.1, 0.6], [len - 0.05, 1], [len, 0]], 0.22);
    this._osc('sawtooth', 90, 900, len).connect(this._filter('lowpass', 1800)).connect(env);
    this._osc('sine', 180, 1800, len).connect(env);
    this._out(env);
  }
  zap() {
    if (!this._ok()) return;
    const env = this._env([[0.005, 1], [0.25, 0]], 0.45);
    this._osc('square', 3200, 140, 0.25).connect(env);
    const n = this._noise(0.2), ne = this._env([[0.003, 1], [0.15, 0]], 0.5); n.connect(this._filter('highpass', 2500)).connect(ne); n.start(); this._out(ne);
    this._out(env);
  }
  /** Wrecking ball: a heavy boulder rumbling along. Returns a handle: set(speed 0..1) while it rolls, stop() when it's gone. */
  boulder() {
    if (!this._ok()) return { set() {}, stop() {} };
    const c = this.ctx, n = this._noise(8, true); n.loop = true;
    const lp = this._filter('lowpass', 180, 0.8), g = c.createGain(); g.gain.value = 0;
    const thud = c.createGain(); thud.gain.value = 1;   // a lumpy roll: slow random wobble on the level
    const lfo = this._osc('sine', 7, null, 30), lg = c.createGain(); lg.gain.value = 0.35; lfo.connect(lg).connect(thud.gain);
    n.connect(lp).connect(thud).connect(g); this._out(g, 1.4); n.start();
    let dead = false;
    return {
      set: (v) => { if (!dead) { g.gain.setTargetAtTime(Math.min(1, v) * 0.9, c.currentTime, 0.08); lp.frequency.setTargetAtTime(120 + 260 * Math.min(1, v), c.currentTime, 0.1); lfo.frequency.setTargetAtTime(3 + 9 * Math.min(1, v), c.currentTime, 0.1); } },
      stop: () => { if (dead) return; dead = true; g.gain.setTargetAtTime(0, c.currentTime, 0.12); setTimeout(() => { try { n.stop(); lfo.stop(); } catch {} }, 800); },
    };
  }
  /** Earthquake: a long, shuddering low rumble (it covers the aftershock too). Shockwave: a short, sharp one. */
  rumble(len = 2.4, vol = 1) {
    if (!this._ok()) return;
    const n = this._noise(len, true), lp = this._filter('lowpass', 140, 0.7);
    const env = this._env(len > 1.5 ? [[0.08, 1], [0.7, 0.6], [1.0, 1], [1.7, 0.7], [len, 0]] : [[0.02, 1], [len * 0.4, 0.6], [len, 0]], 1.3 * vol);
    const shudder = this.ctx.createGain(); shudder.gain.value = 1; const lfo = this._osc('square', 11, null, len), lg = this.ctx.createGain(); lg.gain.value = 0.3; lfo.connect(lg).connect(shudder.gain);
    n.connect(lp).connect(shudder).connect(env); n.start(); this._out(env);
    const sub = this._osc('sine', 48, 32, len), se = this._env([[0.03, 1], [len, 0]], 0.5 * vol); sub.connect(se); this._out(se);
  }
  quake() { this.rumble(2.4, 1); }
  shockwave() {
    if (!this._ok()) return;
    this.rumble(0.8, 0.9);
    const k = this._osc('sine', 140, 40, 0.25), ke = this._env([[0.005, 1], [0.25, 0]], 0.8); k.connect(ke); this._out(ke);   // the thump
  }
  /** Second Wind: a gust of wind. */
  wind() {
    if (!this._ok()) return;
    const len = 1.2, n = this._noise(len), bp = this._filter('bandpass', 500, 1.2), t = this.ctx.currentTime;
    bp.frequency.setValueAtTime(400, t); bp.frequency.exponentialRampToValueAtTime(2200, t + 0.45); bp.frequency.exponentialRampToValueAtTime(600, t + len);
    const env = this._env([[0.35, 1], [0.6, 0.8], [len, 0]], 0.6);
    n.connect(bp).connect(env); n.start(); this._out(env);
  }
  /** Magnet: an electric, magnetic buzz. */
  magnet() {
    if (!this._ok()) return;
    const len = 1.6, env = this._env([[0.08, 1], [1.3, 0.9], [len, 0]], 0.16);
    for (const f of [98, 147, 196]) this._osc('sawtooth', f, null, len).connect(this._filter('lowpass', 900)).connect(env);
    const trem = this._osc('square', 28, null, len), tg = this.ctx.createGain(); tg.gain.value = 0.08; trem.connect(tg).connect(env.gain);
    this._out(env);
  }
  /** Ice Block: ice crackling as it freezes over, ending on a glassy ping. */
  ice() {
    if (!this._ok()) return;
    const c = this.ctx, t0 = c.currentTime;
    for (let i = 0; i < 26; i++) {   // crackles, coming thicker and faster
      const at = 0.6 * Math.sqrt(i / 26) + Math.random() * 0.03, n = this._noise(0.03), hp = this._filter('highpass', 3500 + Math.random() * 4000, 2);
      const g = c.createGain(); g.gain.setValueAtTime(0, t0 + at); g.gain.linearRampToValueAtTime(0.25 + Math.random() * 0.3, t0 + at + 0.002); g.gain.exponentialRampToValueAtTime(0.001, t0 + at + 0.03);
      n.connect(hp).connect(g); n.start(t0 + at); this._out(g);
    }
    const ping = this._osc('sine', 2600, 2400, 0.6, 0.62), pe = c.createGain(); pe.gain.setValueAtTime(0, t0 + 0.62); pe.gain.linearRampToValueAtTime(0.18, t0 + 0.63); pe.gain.exponentialRampToValueAtTime(0.001, t0 + 1.3);
    ping.connect(pe); this._out(pe);
  }
  /** Black Hole, part one: a deep vacuum suck. (Part two, boom(), when the dice are flung out.) */
  vacuum() {
    if (!this._ok()) return;
    const len = 1.05, n = this._noise(len), lp = this._filter('lowpass', 1200, 4), t = this.ctx.currentTime;
    lp.frequency.setValueAtTime(1500, t); lp.frequency.exponentialRampToValueAtTime(90, t + len);
    const env = this._env([[0.15, 0.8], [len - 0.05, 1], [len, 0]], 0.55);
    n.connect(lp).connect(env); n.start(); this._out(env);
    const s = this._osc('sine', 90, 28, len), se = this._env([[0.2, 1], [len, 0.2]], 0.5); s.connect(se); this._out(se);
  }
  boom() {
    if (!this._ok()) return;
    const n = this._noise(1.2, true), lp = this._filter('lowpass', 700), env = this._env([[0.005, 1], [0.15, 0.7], [1.2, 0]], 1.8);
    n.connect(lp).connect(env); n.start(); this._out(env);
    const k = this._osc('sine', 110, 30, 0.6), ke = this._env([[0.005, 1], [0.6, 0]], 1); k.connect(ke); this._out(ke);
  }
  /** Traitor: a short, maniacal cackle ("ha-ha-ha-HA-ha-ha"), made from a buzzy voice through 'ah' vowel filters. */
  cackle() {
    if (!this._ok()) return;
    const c = this.ctx, t0 = c.currentTime + 0.02;
    const notes = [[0, 260], [0.13, 300], [0.26, 330], [0.39, 380], [0.55, 340], [0.68, 290], [0.81, 240], [0.95, 200]];
    for (const [at, f] of notes) {
      const len = 0.11, t = t0 + at;
      const o = c.createOscillator(); o.type = 'sawtooth'; o.frequency.setValueAtTime(f * 1.08, t); o.frequency.exponentialRampToValueAtTime(f * 0.92, t + len);
      const vib = c.createOscillator(); vib.frequency.value = 28; const vg = c.createGain(); vg.gain.value = f * 0.03; vib.connect(vg).connect(o.frequency);
      const g = c.createGain(); g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(0.5, t + 0.015); g.gain.exponentialRampToValueAtTime(0.001, t + len);
      const mix = c.createGain(); mix.gain.value = 1;
      for (const [ff, q, v] of [[800, 6, 1], [1200, 8, 0.7], [2600, 10, 0.25]]) { const bp = this._filter('bandpass', ff, q), bg = c.createGain(); bg.gain.value = v; o.connect(bp).connect(bg).connect(mix); }
      mix.connect(g); this._out(g, 0.9);
      // the breathy "h" at the start of each "ha"
      const h = this._noise(0.04), hg = c.createGain(); hg.gain.setValueAtTime(0, t); hg.gain.linearRampToValueAtTime(0.15, t + 0.004); hg.gain.exponentialRampToValueAtTime(0.001, t + 0.04); h.connect(this._filter('bandpass', 1500, 1)).connect(hg); h.start(t); this._out(hg);
      o.start(t); o.stop(t + len + 0.02); vib.start(t); vib.stop(t + len + 0.02);
    }
  }
  /** A pixel-perfect, full-strength throw: a martial-arts "HYAAH!" (a breathy h, then a gritty voice gliding from "ya" to "ah"). */
  hyah() {
    if (!this._ok()) return;
    const c = this.ctx, t0 = c.currentTime + 0.01, len = 0.6, v0 = t0 + 0.07;
    // the "h": a breath of noise
    const h = this._noise(0.14), hg = c.createGain();
    hg.gain.setValueAtTime(0, t0); hg.gain.linearRampToValueAtTime(0.35, t0 + 0.015); hg.gain.exponentialRampToValueAtTime(0.001, t0 + 0.13);
    h.connect(this._filter('bandpass', 1400, 1.2)).connect(hg); h.start(t0); this._out(hg);
    // the voice: two buzzy oscillators, pitch jumping up then falling away, with a little vibrato
    const mix = c.createGain(); mix.gain.value = 1;
    for (const det of [0, 9]) {
      const o = c.createOscillator(); o.type = 'sawtooth'; o.detune.value = det;
      o.frequency.setValueAtTime(240, v0); o.frequency.exponentialRampToValueAtTime(430, v0 + 0.1); o.frequency.exponentialRampToValueAtTime(280, v0 + len);
      const vib = c.createOscillator(), vg = c.createGain(); vib.frequency.value = 7; vg.gain.value = 12; vib.connect(vg).connect(o.frequency);
      o.connect(mix); o.start(v0); o.stop(v0 + len + 0.05); vib.start(v0); vib.stop(v0 + len + 0.05);
    }
    // grit, then mouth shapes ("y" -> "ah") as gliding vowel filters
    const shaper = c.createWaveShaper(), curve = new Float32Array(256);
    for (let i = 0; i < 256; i++) { const x = i / 128 - 1; curve[i] = Math.tanh(3 * x); }
    shaper.curve = curve; mix.connect(shaper);
    const env = c.createGain();
    env.gain.setValueAtTime(0, v0); env.gain.linearRampToValueAtTime(0.55, v0 + 0.04); env.gain.setValueAtTime(0.55, v0 + 0.3); env.gain.exponentialRampToValueAtTime(0.001, v0 + len);
    for (const [f0, f1, q, lvl] of [[320, 820, 6, 1], [2200, 1250, 8, 0.7], [2800, 2700, 10, 0.3]]) {
      const bp = this._filter('bandpass', f0, q), g = c.createGain(); g.gain.value = lvl;
      bp.frequency.setValueAtTime(f0, v0); bp.frequency.exponentialRampToValueAtTime(f1, v0 + 0.14);
      shaper.connect(bp).connect(g).connect(env);
    }
    this._out(env, 1.1);
  }
  /** Mirror: a little 8-bit (square-wave chiptune) version of whatever it copied. */
  chip(id) {
    if (!this._ok()) return;
    const c = this.ctx, t0 = c.currentTime;
    const blip = (at, f0, f1, len, type = 'square', v = 0.12) => { const o = this._osc(type, f0, f1, len, at), g = c.createGain(); g.gain.setValueAtTime(0, t0); g.gain.setValueAtTime(0, t0 + at); g.gain.linearRampToValueAtTime(v, t0 + at + 0.004); g.gain.setValueAtTime(v, t0 + at + len - 0.008); g.gain.linearRampToValueAtTime(0, t0 + at + len); o.connect(g); this._out(g); };
    const noise = (at, len, v = 0.2) => { const n = this._noise(len), g = c.createGain(); g.gain.setValueAtTime(v, t0 + at); g.gain.linearRampToValueAtTime(0.0001, t0 + at + len); n.connect(this._filter('lowpass', 1200)).connect(g); n.start(t0 + at); this._out(g); };
    const P = {
      shield: () => [0, 0.08, 0.16].forEach((a, i) => blip(a, [131, 165, 196][i], null, 0.3, 'square', 0.08)),
      laser: () => { blip(0, 200, 1600, 0.4); blip(0.45, 2400, 120, 0.15); },
      wreck: () => { for (let i = 0; i < 6; i++) noise(i * 0.1, 0.07, 0.25); },
      quake: () => { for (let i = 0; i < 10; i++) blip(i * 0.06, 55 + (i % 2) * 8, null, 0.05, 'square', 0.15); },
      shockwave: () => { blip(0, 300, 40, 0.25); noise(0, 0.2, 0.25); },
      secondwind: () => blip(0, 300, 1400, 0.35, 'triangle', 0.2),
      magnet: () => { for (let i = 0; i < 8; i++) blip(i * 0.05, i % 2 ? 196 : 98, null, 0.04); },
      ice: () => [0, 0.06, 0.12, 0.18].forEach((a, i) => blip(a, [1568, 1319, 1760, 2093][i], null, 0.05, 'square', 0.08)),
      blackhole: () => { blip(0, 800, 60, 0.6); noise(0.65, 0.3, 0.3); },
      decoy: () => {},
      traitor: () => [0, 0.1, 0.2, 0.3].forEach((a, i) => blip(a, [440, 523, 587, 659][i], null, 0.07)),
    };
    (P[id] || P.shield)();
  }
}
