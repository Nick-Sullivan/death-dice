// The 3D table: felt filling the whole screen, your zone across the bottom half,
// everyone else's zones across the top. Dice playback and death-dice flames.
import * as THREE from '../../vendor/three.module.min.js';
import { throwDice, labelsFor } from './dicegeo.js';
import { createDie, skinOf, DEATH_SKIN } from './dice3d.js';
import { matOf, matCanvas, matOverlay, animateMat } from './mats.js';
/** A player's skins can be one id or a list (one per die, repeating): the kth regular die gets this one. */
const pickSkin = (skin, k) => (Array.isArray(skin) ? skin[k % skin.length] || skin[0] : skin) || 'ivory';
import { Flames } from './fire.js';
import { SHAPES } from './dicegeo.js';
import { TRAY, TRAY_W, TRAY_D, DIE_R, fitTray, spread } from './tray.js';

const CANNON = window.CANNON;
const TMP_Q = new THREE.Quaternion(), TMP_V = new THREE.Vector3();
/** In a small area the tray is drawn small, but no die is drawn smaller than this (of full size). */
const MIN_DIE = 0.4;
/** Put a die mesh at a tray pose (without q, turned as it already is). A die drawn bigger than its tray's scale
 *  (dieScale) is raised to match, so it still sits on the felt. The tray is spread over the area (fitTray), in the
 *  directions the camera sees: height moves a die up the screen, and the server's walls lean to match, so a die
 *  hitting a wall is drawn at the area's edge however high it is and however it's turned. */
function poseMesh(z, mesh, type, x, y, zz, q) {
  const { dieScale: f, halfW, halfD } = z.fit, lean = 1 / Math.tan(ELEV);
  if (q) mesh.quaternion.set(q[0], q[1], q[2], q[3]);
  let rx = 0, rz = 0;   // how far the die reaches across and down the screen
  for (const v of SHAPES[type].vertices) {
    TMP_V.set(v[0], v[1], v[2]).applyQuaternion(mesh.quaternion);
    rx = Math.max(rx, Math.abs(TMP_V.x)); rz = Math.max(rz, Math.abs(TMP_V.z - TMP_V.y * lean));
  }
  const down = spread(zz - (y - DIE_R) * lean, TRAY_D / 2, halfD, f, rz - DIE_R * lean);
  mesh.scale.setScalar(f); mesh.position.set(spread(x, TRAY_W / 2, halfW, f, rx), y * f, down + (y - DIE_R) * lean * f);
}
const ELEV = 58 * Math.PI / 180;   // camera angle above the table (the server needs it too: sim.rs)
const GAP = 0.18, MID_GAP = 0.06, RAIL = 0.32;   // MID_GAP: between your area and everyone else's

function pixelTexture(w, h, draw, repeat) {
  const cv = document.createElement('canvas'); cv.width = w; cv.height = h;
  draw(cv.getContext('2d'), w, h);
  const t = new THREE.CanvasTexture(cv);
  t.magFilter = THREE.NearestFilter; t.minFilter = THREE.NearestFilter; t.generateMipmaps = false;
  t.colorSpace = THREE.SRGBColorSpace;
  if (repeat) { t.wrapS = t.wrapT = THREE.RepeatWrapping; }
  return t;
}

function feltTexture(base, dark, light) {
  return pixelTexture(64, 64, (g, w, h) => {
    g.fillStyle = base; g.fillRect(0, 0, w, h);
    for (let i = 0; i < 1100; i++) { g.fillStyle = Math.random() < .5 ? dark : light; g.fillRect(Math.random() * w | 0, Math.random() * h | 0, 1, 1); }
  }, true);
}
const shade = (hex, t) => { const n = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)); return '#' + n.map((v) => Math.round(t < 0 ? v * (1 + t) : v + (255 - v) * t).toString(16).padStart(2, '0')).join(''); };

/** The physics runs until every die is fully asleep, which can be seconds after they visibly stop (up to ~5 s
 *  on a perfect throw). End the playback a few frames after the last visible movement, on the true final pose,
 *  so the result (score, uh-oh border, pop-ups) shows as soon as the dice look still. */
function trimStill(sim) {
  const fr = sim.frames; let last = 0;
  for (let i = 1; i < fr.length; i++) {
    if (fr[i].some((d, k) => { const p = fr[i - 1][k]; return Math.hypot(d[0] - p[0], d[1] - p[1], d[2] - p[2]) > 0.01 || Math.abs(d[3] * p[3] + d[4] * p[4] + d[5] * p[5] + d[6] * p[6]) < 0.99998; })) last = i;
  }
  const end = Math.min(fr.length, last + 4);
  if (end < fr.length) { const fin = fr[fr.length - 1]; fr.length = end; fr[end - 1] = fin; }
}

export class Table {
  constructor(canvas, { onHit } = {}) {
    this.canvas = canvas;
    this.onHit = onHit || (() => {});
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: false, powerPreference: 'low-power' });
    this.renderer.setPixelRatio(1);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.BasicShadowMap;
    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color('#1a0f08');
    this.camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 300);

    this.scene.add(new THREE.HemisphereLight('#fff3d6', '#2b1a0c', 1.5));
    const sun = new THREE.DirectionalLight('#fff0cc', 2.1);
    sun.castShadow = true; sun.shadow.mapSize.set(1024, 1024);
    this.sun = sun; this.scene.add(sun, sun.target);

    this.felt = feltTexture('#1f7a45', '#1b6e3e', '#24864c');
    this.tintFelts = {};
    this.wood = pixelTexture(128, 32, (g, w, h) => {
      g.fillStyle = '#6b3d1f'; g.fillRect(0, 0, w, h);
      for (let y = 0; y < h; y += 2) { g.fillStyle = y % 4 ? '#5a3218' : '#7a4724'; g.fillRect(0, y, w, 1); }
      for (let i = 0; i < 60; i++) { g.fillStyle = '#4a2812'; g.fillRect(Math.random() * w | 0, Math.random() * h | 0, 3, 1); }
    }, true);

    this.fire = new Flames(96, 40);
    this.fireTex = new THREE.CanvasTexture(this.fire.canvas);
    this.fireTex.magFilter = THREE.NearestFilter; this.fireTex.minFilter = THREE.NearestFilter; this.fireTex.generateMipmaps = false;
    this.fireTex.wrapS = THREE.RepeatWrapping; this.fireTex.colorSpace = THREE.SRGBColorSpace;

    this.board = new THREE.Group(); this.scene.add(this.board);
    this.zones = new Map();      // pid -> zone
    this.order = [];
    this.insets = { top: 64, bottom: 170 };   // screen px kept clear for the top bar and the dice buttons
    this.pix = 3;
    this.speed = 1;  // playback speed (tests)
    this.last = performance.now();
    this.resize();
    addEventListener('resize', () => this.resize());
    const loop = (t) => { this.frame(t); requestAnimationFrame(loop); };
    requestAnimationFrame(loop);
  }

  /** The table as it looks now, as a data URL. (Drawn afresh: a WebGL canvas is blank once it's been shown.) */
  picture() { this.renderer.render(this.scene, this.camera); return this.canvas.toDataURL(); }

  setInsets(top, bottom) {
    if (this.insets.top === top && this.insets.bottom === bottom) return;
    this.insets = { top, bottom };
    if (this.order.length) this.layout(this.order, this.me);
  }

  resize() {
    const w = this.canvas.clientWidth || innerWidth, h = this.canvas.clientHeight || innerHeight;
    this.cssW = w; this.cssH = h;
    // Render at a low resolution and scale up with crisp pixels for the 32-bit look.
    this.pix = Math.max(1, Math.round(Math.min(w, h) / 420));
    this.renderer.setSize(Math.ceil(w / this.pix), Math.ceil(h / this.pix), false);
    // World size of the screen: about 9.5 units across the narrower side.
    const a = w / h, base = 9.5;
    this.Wv = base * Math.max(a, 1); this.Hv = base * Math.max(1 / a, 1);
    this.D = this.Hv / Math.sin(ELEV);          // table depth that exactly fills the screen height
    this.bandZ = 0;                              // (no header strip: the score sits in the middle of each area)
    const cam = this.camera;
    Object.assign(cam, { left: -this.Wv / 2, right: this.Wv / 2, top: this.Hv / 2, bottom: -this.Hv / 2 });
    cam.position.set(0, Math.sin(ELEV) * 60, Math.cos(ELEV) * 60);
    cam.lookAt(0, 0, 0); cam.updateProjectionMatrix();
    this.buildTable();
    if (this.order.length) this.layout(this.order, this.me);
  }

  /** Draw in finer or chunkier pixels (until the next resize): small dice need fine ones for their pips to show. */
  setPix(pix) {
    if (pix === this.pix) return;
    this.pix = pix;
    this.renderer.setSize(Math.ceil(this.cssW / pix), Math.ceil(this.cssH / pix), false);
  }

  /** Screen y (CSS px) -> table z, on the felt. */
  zAt(py) { return -this.D / 2 + (py / this.cssH) * this.D; }

  /** Your zone across the bottom half; everyone else shares the top half. */
  layout(pids, me) {
    this.order = pids.slice(); this.me = me;
    for (const [pid, z] of this.zones) if (!pids.includes(pid)) { this.clear(pid); this.board.remove(z.group); this.zones.delete(pid); }
    const W = this.Wv - RAIL * 2 - GAP * 2, x0 = -W / 2;
    const zTop = this.zAt(this.insets.top) + GAP, zMid = this.zAt(this.cssH * 0.5), zBot = this.zAt(this.cssH - this.insets.bottom) - GAP;
    const rects = new Map();
    const others = pids.filter((p) => p !== me);
    const grid = (ids, za, zb) => {
      if (!ids.length) return;
      const n = ids.length, aspect = W / (zb - za);
      let cols = n <= 3 ? n : Math.min(n, Math.max(2, Math.round(Math.sqrt(n * aspect))));
      // A portrait big screen: stack the areas as wide strips rather than tall thin columns (pick the
      // column count whose areas come out closest to a landscape 4:3).
      if (me == null && aspect < 1) {
        const fit = (c) => { const r = Math.ceil(n / c), a = ((W - (c - 1) * GAP) / c) / ((zb - za - (r - 1) * GAP) / r); return Math.abs(Math.log(a / (4 / 3))); };
        cols = 1; for (let c = 2; c <= n; c++) if (fit(c) < fit(cols)) cols = c;
      }
      const rows = Math.ceil(n / cols), cw = (W - (cols - 1) * GAP) / cols, rh = (zb - za - (rows - 1) * GAP) / rows;
      ids.forEach((id, i) => {
        const r = Math.floor(i / cols), inRow = r === rows - 1 ? n - r * cols : cols;
        const w = (W - (inRow - 1) * GAP) / inRow, c = i - r * cols;
        rects.set(id, { cx: x0 + w / 2 + c * (w + GAP), cz: za + rh / 2 + r * (rh + GAP), w, d: rh });
      });
      return cw;
    };
    if (pids.includes(me)) {
      if (others.length) { grid(others, zTop, zMid - MID_GAP / 2); rects.set(me, { cx: 0, cz: (zMid + MID_GAP / 2 + zBot) / 2, w: W, d: zBot - zMid - MID_GAP / 2 }); }
      else rects.set(me, { cx: 0, cz: (zTop + zBot) / 2, w: W, d: zBot - zTop });
    } else grid(others, zTop, zBot);

    // Names are at most this tall, so yours and everyone else's match
    const mine = rects.get(me), nameMax = mine ? mine.d * 0.22 : Infinity;
    const renamed = nameMax !== this.nameMax;
    this.nameMax = nameMax;
    for (const pid of pids) {
      const z = this.zone(pid), r = rects.get(pid);
      const resized = Math.abs((z.w || 0) - r.w) > 0.01 || Math.abs((z.d || 0) - r.d) > 0.01;
      z.w = r.w; z.d = r.d; z.mine = pid === me;
      z.group.position.set(r.cx, 0, r.cz);
      this.refit(z);   // (the space under the top bar can change without the area changing size)
      if (resized) { this.outline(z); this.setFlames(pid, z.tier); this.nameplate(z); this.streakplate(z); z.tint.scale.set(z.w, z.d, 1); z.tintRepeat = [z.w / 1.2, z.d / 1.2]; this.fitMat(z); if (z.snake) this.endSnake(z); } else if (renamed) this.nameplate(z);
      z.lines.material.color.set(z.matId !== 'classic' ? matOf(z.matId).rim : z.mine ? '#f6efdc' : '#e2b65b');
      z.lines.material.opacity = z.mine ? 0.9 : 0.45;
    }
  }

  buildTable() {
    if (this.tableGroup) { this.scene.remove(this.tableGroup); this.tableGroup.traverse((o) => o.geometry?.dispose()); }
    const g = new THREE.Group(), W = this.Wv, D = this.D;
    this.felt.repeat.set((W + 4) / 1.2, (D + 4) / 1.2);
    const top = new THREE.Mesh(new THREE.PlaneGeometry(W + 4, D + 4), new THREE.MeshLambertMaterial({ map: this.felt }));
    top.rotation.x = -Math.PI / 2; top.receiveShadow = true; g.add(top);
    // a thin wooden rail around the edge of the screen
    const railMat = new THREE.MeshLambertMaterial({ map: this.wood });
    const rail = (w, d, x, z) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, 0.35, d), railMat); m.position.set(x, 0.17, z); m.castShadow = m.receiveShadow = true; g.add(m); };
    rail(W + 1, RAIL, 0, -D / 2 + RAIL / 2); rail(W + 1, RAIL + 1, 0, D / 2 + 0.5 - RAIL / 2);
    rail(RAIL, D, -W / 2 + RAIL / 2, 0); rail(RAIL, D, W / 2 - RAIL / 2, 0);
    this.tableGroup = g; this.scene.add(g);
    const s = Math.max(W, D) / 2 + 2;
    Object.assign(this.sun.shadow.camera, { left: -s, right: s, top: s, bottom: -s, near: 1, far: 80 });
    this.sun.shadow.camera.updateProjectionMatrix();
    this.sun.position.set(-s * 0.5, 30, s * 0.4);
  }

  zone(pid) {
    if (this.zones.has(pid)) return this.zones.get(pid);
    const group = new THREE.Group();
    const lines = new THREE.Line(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: '#e2b65b', transparent: true, opacity: 0.45 }));
    group.add(lines);
    // Flames: standing strips plus strips lying on the felt, hidden until the player holds the death dice.
    const fireMat = new THREE.MeshBasicMaterial({ map: this.fireTex, transparent: true, alphaTest: 0.05, depthWrite: false, side: THREE.DoubleSide });
    const flames = new THREE.Group(), stand = [], flat = [];
    for (let i = 0; i < 4; i++) {
      const m = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), fireMat); flames.add(m); stand.push(m);
      const holder = new THREE.Group(); const f = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), fireMat); f.rotation.x = -Math.PI / 2;
      holder.add(f); flames.add(holder); flat.push(f);
    }
    flames.visible = false; group.add(flames);
    // a coloured wash over the whole area (cockring hands, dual wield)
    const tint = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.MeshLambertMaterial({ map: this.felt, transparent: true, opacity: 0, depthWrite: false }));
    tint.receiveShadow = true;
    tint.rotation.x = -Math.PI / 2; tint.position.y = 0.004; tint.renderOrder = -2; tint.visible = false; group.add(tint);
    // the player's mat (the default is the plain table felt)
    const mat = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.MeshLambertMaterial({ color: '#ffffff' }));
    mat.rotation.x = -Math.PI / 2; mat.position.y = 0.002; mat.renderOrder = -3; mat.receiveShadow = true; mat.visible = false; group.add(mat);
    const glow = new THREE.PointLight('#ff6a1a', 0, 6); glow.position.set(0, 1.2, 0); group.add(glow);
    // the dice, in tray coordinates: refit() spreads the tray over the area
    const tray = new THREE.Group(); group.add(tray);
    this.board.add(group);
    const z = { pid, group, tray, lines, flames, stand, flat, glow, fireMat, tint, tintTo: 0, mat, matId: 'classic', dice: [], queue: [], playing: null, tier: 0, mine: false, w: 0, d: 0 };
    this.zones.set(pid, z);
    return z;
  }

  /** Text pressed into the felt under a player's dice: their name, and their win streak if they have one. */
  setPlate(pid, lines) {
    const z = this.zone(pid), key = lines.join('|');
    if (z.plateKey === key) return;
    z.plateKey = key; z.plateLines = lines; this.nameplate(z);
  }
  setName(pid, name) { if (!this.zone(pid).plateLines) this.setPlate(pid, [name]); }
  redrawNames() { for (const z of this.zones.values()) this.nameplate(z); }
  nameplate(z) {
    if (z.plate) { z.group.remove(z.plate); z.plate.geometry.dispose(); z.plate.material.map.dispose(); z.plate.material.dispose(); z.plate = null; }
    const lines = (z.plateLines || []).filter(Boolean);
    if (!lines.length || !z.w) return;
    const area = this.play(z), w = z.w * 0.9, cz = z.mine ? area.top + area.depth * 0.13 : area.top + area.depth * 0.72;
    // never taller than the room between the name's line and the nearest edge of the area
    const room = 2 * Math.min(cz - area.top, area.bottom - cz) * 0.92;
    const d = Math.max(0.2, Math.min(area.depth * 0.7, w * (0.28 + 0.16 * (lines.length - 1)), room, area.depth * 0.5, this.nameMax));
    const pxPer = 48, cw = Math.max(32, Math.round(w * pxPer)), ch = Math.max(16, Math.round(d * pxPer));
    const cv = document.createElement('canvas'); cv.width = cw; cv.height = ch;
    const g = cv.getContext('2d'); g.imageSmoothingEnabled = false;
    g.textAlign = 'center'; g.textBaseline = 'middle';
    const font = (px) => `${px}px "Press Start 2P", "Courier New", monospace`;
    // first line big, the rest smaller
    const weights = lines.map((_, i) => (i ? 0.72 : 1)), total = weights.reduce((a, b) => a + b, 0);
    let y = 0;
    lines.forEach((raw, i) => {
      const text = raw.toUpperCase(), band = ch * weights[i] / total;
      let size = Math.floor(band * 0.66);
      g.font = font(size);
      while (size > 6 && g.measureText(text).width + size / 3 > cw * 0.94) { size--; g.font = font(size); }
      const cx = cw / 2, cy = y + band / 2, o = Math.max(1, Math.round(size / 12));
      g.lineJoin = 'round'; g.strokeStyle = 'rgba(255,255,255,.95)'; g.lineWidth = Math.max(3, o * 3.2); g.strokeText(text, cx, cy);   // white outline
      g.fillStyle = 'rgba(6,34,17,.7)'; g.fillText(text, cx + o, cy + o);         // shadow under the raised edge
      g.fillStyle = 'rgba(150,230,170,.45)'; g.fillText(text, cx - o, cy - o);    // light on the top edge
      g.fillStyle = i ? 'rgba(30,118,66,.95)' : 'rgba(22,100,55,.95)'; g.fillText(text, cx, cy);
      y += band;
    });
    const tex = new THREE.CanvasTexture(cv);
    tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.NearestFilter; tex.generateMipmaps = false; tex.colorSpace = THREE.SRGBColorSpace;
    const m = new THREE.Mesh(new THREE.PlaneGeometry(w, d), new THREE.MeshLambertMaterial({ map: tex, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -1 }));
    // your own zone has the buttons along its bottom, so your name sits higher up
    // the score circle takes the middle of the area; the name sits below it (higher up in your own area, clear of the button)
    m.rotation.x = -Math.PI / 2; m.position.set(0, 0.012, cz); m.receiveShadow = true; m.renderOrder = -1;
    z.group.add(m); z.plate = m;
  }

  /** The part of a zone dice land in: below a thin header strip that holds the player's score circle. */
  play(z) {
    const top = -z.d / 2 + this.bandZ, bottom = z.d / 2;
    return { top, bottom, depth: bottom - top, cz: (top + bottom) / 2 };
  }
  outline(z) {
    const w = z.w / 2, { top, bottom } = this.play(z);
    z.lines.geometry.dispose();
    z.lines.geometry = new THREE.BufferGeometry().setFromPoints([[-w, top], [w, top], [w, bottom], [-w, bottom], [-w, top]].map(([x, y]) => new THREE.Vector3(x, 0.02, y)));
  }

  bounds(z) {
    // (0.75: FAR_MARGIN in the server's sim.rs) a die's height shows above it on screen, so keep dice a little further from each zone's top edge
    // (less in a small area, where the dice are small)
    const { top, bottom, depth } = this.play(z), size = Math.min(1, Math.max(MIN_DIE, Math.min(z.w / TRAY_W, depth / TRAY_D)));
    // (dice go right to the edge that's drawn, behind the floating buttons: stopping short of those looked like
    // bouncing off nothing)
    return { x0: -z.w / 2 + 0.05, x1: z.w / 2 - 0.05, z0: top + 0.75 * size, z1: bottom - 0.05 };
  }
  zoneSize(pid) { const z = this.zones.get(pid); return z ? { w: z.w, d: z.d, band: this.bandZ } : null; }

  /** Animate a throw of new dice into a player's zone. dice: [{id,value,death}] */
  /** holdMs: don't count the throw as landed until at least this long from now (the host's own playback time). */
  /** sim: the server's recorded throw ({ frames, slots, hits, hz }); without one it's simulated here. */
  roll(pid, dice, { sim = null, intensity = 0.5, seed = 1, skin = 'ivory', aim = null, perfect = false, holdMs = 0 } = {}) {
    const z = this.zone(pid), until = performance.now() + holdMs;
    return new Promise((resolve) => { z.queue.push({ dice, sim, intensity, seed, skin, aim, perfect, until, resolve }); this.pump(z); });
  }
  /** How much longer this player's throw has to play here (ms), 0 if none. */
  playMs(pid) {
    const p = this.zones.get(pid)?.playing; if (!p) return 0;
    return Math.max(p.until - performance.now(), (p.sim.frames.length - 1) / (p.sim.hz * this.speed) * 1000 - (performance.now() - p.start));
  }

  pump(z) {
    if (z.playing || !z.queue.length) return;
    if (!z.w) { const job = z.queue.shift(); job.resolve(); return; }
    const job = z.queue.shift();
    // The server's throw, the same on every phone. Only without one (an old server) is it simulated here.
    let sim = job.sim && job.sim.frames.length && job.sim.slots.length === job.dice.length ? job.sim : null;
    if (!sim) {
      const still = z.dice.map((d) => ({ type: d.type, p: d.pose.slice(0, 3), q: { x: d.pose[3], y: d.pose[4], z: d.pose[5], w: d.pose[6] } }));
      const local = throwDice(CANNON, { zone: TRAY, still, dice: job.dice.map((d) => d.id), intensity: job.intensity, seed: job.seed, from: 'bottom', aim: job.aim, perfect: job.perfect });
      trimStill(local);
      sim = { frames: local.frames, hits: local.hits, slots: local.landed.map((l) => l.slot), hz: 60 };
    }
    let k = z.dice.filter((d) => !d.death).length;
    const made = job.dice.map((d, i) => {
      const labels = labelsFor(d.id, sim.slots[i], d.value), sk = d.death ? '' : pickSkin(job.skin, k++);
      const mesh = createDie(d.id, labels, d.death ? DEATH_SKIN : skinOf(sk), d.death);
      z.tray.add(mesh);
      return { type: d.id, value: d.value, death: d.death, labels, mesh, pose: sim.frames.at(-1)[i], skin: sk };
    });
    z.skinSet = job.skin;
    z.dice.push(...made);
    z.playing = { sim, made, start: performance.now(), until: job.until || 0, hit: 0, resolve: job.resolve };
    this.applyFrame(z, 0);
  }

  /** f: a frame number, fractional between frames (the server sends 30 a second; screens draw 60+). */
  applyFrame(z, f) {
    const { sim, made } = z.playing, n = sim.frames.length - 1;
    f = Math.max(0, Math.min(f, n));
    const i0 = Math.floor(f), i1 = Math.min(n, i0 + 1), t = f - i0, a = sim.frames[i0], b = sim.frames[i1];
    made.forEach((d, i) => {
      const p = a[i], q = b[i];
      d.mesh.quaternion.set(p[3], p[4], p[5], p[6]);
      if (t > 0) d.mesh.quaternion.slerp(TMP_Q.set(q[3], q[4], q[5], q[6]), t);
      poseMesh(z, d.mesh, d.type, p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t);
    });
  }

  /** Lay dice down instantly (joining mid-game, or a missed roll). rest: where the server says they lie
   *  ([[pose, slot], ...]); without it (an old server) they're laid out here. */
  place(z, dice, skin, seed, rest = null) {
    for (const d of z.dice) { z.tray.remove(d.mesh); d.mesh.userData.dispose(); }
    z.dice = [];
    if (!dice.length || !z.w) return;
    let poses, slots;
    if (rest && rest.length === dice.length) { poses = rest.map((r) => r[0]); slots = rest.map((r) => r[1]); }
    else {
      const sim = throwDice(CANNON, { zone: TRAY, dice: dice.map((d) => d.id), intensity: 0.3, seed, from: 'bottom', gentle: !z.mine });
      poses = sim.frames.at(-1); slots = sim.landed.map((l) => l.slot);
    }
    let k = 0; z.skinSet = skin;
    dice.forEach((d, i) => {
      const labels = labelsFor(d.id, slots[i], d.value), pose = poses[i], sk = d.death ? '' : pickSkin(skin, k++);
      const mesh = createDie(d.id, labels, d.death ? DEATH_SKIN : skinOf(sk), d.death);
      poseMesh(z, mesh, d.id, pose[0], pose[1], pose[2], pose.slice(3));
      z.tray.add(mesh);
      z.dice.push({ type: d.id, value: d.value, death: d.death, labels, mesh, pose, skin: sk });
    });
  }
  /** The area changed size: spread the tray over it again. The dice keep their places in the tray. */
  refit(z) {
    const fit = fitTray(this.bounds(z), MIN_DIE);
    z.tray.position.set(fit.x, 0, fit.z);
    z.tray.scale.setScalar(fit.scale);
    z.fit = fit;
    if (!z.playing) for (const d of z.dice) poseMesh(z, d.mesh, d.type, d.pose[0], d.pose[1], d.pose[2]);
  }

  /** Show exactly these dice (and, with rest, exactly where the server says they lie). */
  sync(pid, dice, skin, rest = null) {
    const z = this.zone(pid);
    if (z.playing || z.queue.length) return;
    if (!dice.length) this.dry(z);
    let k0 = 0; const want = z.dice.map((d) => (d.death ? '' : pickSkin(skin, k0++)));
    const there = !rest || (rest.length === z.dice.length && z.dice.every((d, i) => d.pose.every((v, j) => Math.abs(v - rest[i][0][j]) < 0.01)));
    const same = there && z.dice.length === dice.length && z.dice.every((d, i) => d.value === dice[i].value && d.type === dice[i].id && (d.death || d.skin === want[i]));
    if (same) return;
    z.skinSet = skin;
    // skin change only: rebuild meshes in place
    if (there && z.dice.length === dice.length && z.dice.every((d, i) => d.value === dice[i].value && d.type === dice[i].id)) {
      for (const [i, d] of z.dice.entries()) {
        if (d.death || d.skin === want[i]) continue;
        z.tray.remove(d.mesh); d.mesh.userData.dispose();
        d.mesh = createDie(d.type, d.labels, skinOf(want[i]), false); d.skin = want[i];
        poseMesh(z, d.mesh, d.type, d.pose[0], d.pose[1], d.pose[2], d.pose.slice(3)); z.tray.add(d.mesh);
      }
      return;
    }
    this.place(z, dice, skin, dice.length * 31 + 7, rest);
  }

  clear(pid) {
    const z = this.zones.get(pid); if (!z) return;
    for (const d of z.dice) { z.tray.remove(d.mesh); d.mesh.userData.dispose(); }
    z.dice = []; z.queue.forEach((j) => j.resolve()); z.queue = [];
    if (z.playing) { z.playing.resolve(); z.playing = null; }
    this.dry(z);
  }

  /** Death dice flames: tier 0 = none, 1..7 = stronger. */
  setFlames(pid, tier) {
    const z = this.zone(pid); z.tier = tier;
    z.flames.visible = tier > 0 && z.w > 0;
    if (!z.w) return;
    const h = 0.8 + tier * 0.45, fh = 0.6 + tier * 0.3;
    const { top, bottom, depth, cz } = this.play(z);
    const edges = [[z.w, 0, top, 0], [z.w, 0, bottom, 0], [depth, -z.w / 2, cz, Math.PI / 2], [depth, z.w / 2, cz, Math.PI / 2]];
    const tile = (m, len, ht) => { const uv = m.geometry.attributes.uv; const rep = Math.max(1, Math.round(len / (ht * 3.2))); for (let k = 0; k < uv.count; k++) uv.setX(k, uv.getX(k) > 0.5 ? rep : 0); uv.needsUpdate = true; };
    z.stand.forEach((m, i) => { const [len, x, zz, rot] = edges[i]; m.scale.set(len, h, 1); tile(m, len, h); m.position.set(x, h / 2, zz); m.rotation.y = rot; });
    // lying flames lick inwards from each edge
    const inward = [[0, depth / 2, z.w], [Math.PI, depth / 2, z.w], [Math.PI / 2, z.w / 2, depth], [-Math.PI / 2, z.w / 2, depth]];
    z.flat.forEach((m, i) => { const [a, half, len] = inward[i]; m.parent.rotation.y = a; m.parent.position.z = cz; m.scale.set(len, fh, 1); tile(m, len, fh); m.position.set(0, 0.03, half - fh / 2); });
    z.fireMat.opacity = Math.min(1, 0.7 + tier * 0.06);
    z.glow.intensity = tier ? 4 + tier * 3 : 0;
  }

  /** Wash a player's whole area in a colour (null clears it). */
  setTint(pid, color) {
    const z = this.zone(pid);
    if (color) {
      // the same felt, dyed: keeps its fuzzy texture instead of a flat coloured box
      const t = (this.tintFelts[color] ||= feltTexture(color, shade(color, -0.12), shade(color, 0.1)));
      if (z.tintColor !== color) { z.tint.material.map?.userData.clone && z.tint.material.map.dispose(); const c = t.clone(); c.userData.clone = true; c.needsUpdate = true; z.tint.material.map = c; z.tint.material.needsUpdate = true; z.tintColor = color; }
    }
    z.tintTo = color ? 1 : 0;
  }

  /** Change a player's mat (seen by everyone). */
  setMat(pid, id) {
    const z = this.zone(pid); id = matOf(id).id;
    if (z.matId === id) return;
    z.matId = id;
    if (z.mat.material.map) z.mat.material.map.dispose();
    if (id === 'classic') { z.mat.material.map = null; z.mat.visible = false; }
    else {
      z.matCv = matCanvas(id);
      const t = new THREE.CanvasTexture(z.matCv);
      t.magFilter = t.minFilter = THREE.NearestFilter; t.generateMipmaps = false; t.colorSpace = THREE.SRGBColorSpace; t.wrapS = t.wrapT = THREE.RepeatWrapping;
      z.mat.material.map = t; z.mat.visible = true;
    }
    z.mat.material.needsUpdate = true;
    this.fitMat(z);
    z.lines.material.color.set(id !== 'classic' ? matOf(id).rim : z.mine ? '#f6efdc' : '#e2b65b');
  }
  fitMat(z) {
    if (!z.w) return;
    z.mat.scale.set(z.w, z.d, 1);
    const t = z.mat.material.map, tile = matOf(z.matId).tile || 1.2;
    if (t) { t.repeat.set(z.w / tile, z.d / tile); t.needsUpdate = true; }
    // logo and embroidered edge on top of special mats
    if (z.matTop) { z.group.remove(z.matTop); z.matTop.geometry.dispose(); z.matTop.material.map.dispose(); z.matTop.material.dispose(); z.matTop = null; }
    if (z.matId !== 'classic') {
      const tex = new THREE.CanvasTexture(matOverlay(z.matId, z.w, z.d, Math.min(64, Math.max(32, Math.ceil(110 / z.w))), z.mine));   // finer for narrow areas so the logo fits
      tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.LinearFilter; tex.generateMipmaps = false; tex.colorSpace = THREE.SRGBColorSpace;
      const m = new THREE.Mesh(new THREE.PlaneGeometry(z.w, z.d), new THREE.MeshLambertMaterial({ map: tex, transparent: true, alphaTest: 0.3, depthWrite: false }));
      m.rotation.x = -Math.PI / 2; m.position.y = 0.003; m.renderOrder = -2; m.receiveShadow = true;
      z.group.add(m); z.matTop = m;
    }
  }

  /** Win streak: just the number, pressed into the felt clear of the name. */
  setStreak(pid, n) { const z = this.zone(pid); if (z.streak === n) return; z.streak = n; this.streakplate(z); }
  streakplate(z) {
    if (z.streakMesh) { z.group.remove(z.streakMesh); z.streakMesh.geometry.dispose(); z.streakMesh.material.map.dispose(); z.streakMesh.material.dispose(); z.streakMesh = null; }
    if (!z.streak || !z.w) return;
    const area = this.play(z), text = String(z.streak);
    const d = Math.min(area.depth * 0.16, z.w * (z.mine ? 0.16 : 0.34), area.depth * 0.13 * 2 * 0.9), w = Math.min(d * (0.8 + 0.75 * text.length), z.w * (z.mine ? 0.3 : 0.9));
    const cv = document.createElement('canvas'), cw = Math.round(w * 48), ch = Math.round(d * 48); cv.width = cw; cv.height = ch;
    const g = cv.getContext('2d'); g.textAlign = 'center'; g.textBaseline = 'middle';
    const size = Math.floor(ch * 0.8), o = Math.max(1, Math.round(size / 12)), cx = cw / 2, cy = ch / 2 + o;
    g.font = `${size}px "Press Start 2P", "Courier New", monospace`;
    g.lineJoin = 'round'; g.strokeStyle = 'rgba(255,255,255,.95)'; g.lineWidth = Math.max(3, o * 3.2); g.strokeText(text, cx, cy);
    g.fillStyle = 'rgba(6,34,17,.7)'; g.fillText(text, cx + o, cy + o);
    g.fillStyle = 'rgba(150,230,170,.45)'; g.fillText(text, cx - o, cy - o);
    g.fillStyle = 'rgba(22,100,55,.95)'; g.fillText(text, cx, cy);
    const tex = new THREE.CanvasTexture(cv); tex.magFilter = tex.minFilter = THREE.NearestFilter; tex.generateMipmaps = false; tex.colorSpace = THREE.SRGBColorSpace;
    const m = new THREE.Mesh(new THREE.PlaneGeometry(w, d), new THREE.MeshLambertMaterial({ map: tex, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -1 }));
    m.rotation.x = -Math.PI / 2; m.renderOrder = -1;
    // yours: to the right of your score circle; everyone else's: under their name
    if (z.mine) m.position.set(z.w * 0.33, 0.012, area.cz); else m.position.set(0, 0.012, area.top + area.depth * 0.86);
    z.group.add(m); z.streakMesh = m;
  }

  /** Snake eyes: a cobra slithers right through the player's area, under the dice (top to bottom or bottom to top). */
  snake(pid) {
    const z = this.zone(pid); if (!z.w) return;
    if (z.snake) this.endSnake(z);
    const ppu = 56, cw = Math.round(z.w * ppu), ch = Math.round(z.d * ppu);
    const cv = document.createElement('canvas'); cv.width = cw; cv.height = ch;
    const tex = new THREE.CanvasTexture(cv); tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.LinearFilter; tex.generateMipmaps = false; tex.colorSpace = THREE.SRGBColorSpace;
    const m = new THREE.Mesh(new THREE.PlaneGeometry(z.w, z.d), new THREE.MeshLambertMaterial({ map: tex, transparent: true, alphaTest: 0.5, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2 }));
    m.rotation.x = -Math.PI / 2; m.position.y = 0.016; m.renderOrder = -1; m.receiveShadow = true;
    z.group.add(m);
    const body = document.createElement('canvas'); body.width = cw; body.height = ch;
    const sh = document.createElement('canvas'); sh.width = cw; sh.height = ch;
    z.snake = { m, cv, g: cv.getContext('2d'), body, bg: body.getContext('2d'), sh, shg: sh.getContext('2d'), tex, ppu, start: performance.now(), dir: Math.random() < 0.5 ? 1 : -1, last: 0, x0: 0.3 + Math.random() * 0.4 };
  }
  endSnake(z) { const s = z.snake; if (!s) return; z.group.remove(s.m); s.m.geometry.dispose(); s.tex.dispose(); s.m.material.dispose(); z.snake = null; }
  slither(z, t) {
    const s = z.snake, el = (t - s.start) / 1000, DUR = 5.2;
    if (el > DUR) { this.endSnake(z); return; }
    if (t - s.last < 1000 / 30) return; s.last = t;
    const { g, cv, bg, body } = s, W = cv.width, H = cv.height;
    // body thickness and length, in texture pixels
    const r = Math.round(Math.min(W * 0.06, s.ppu * 0.2)), len = Math.max(H * 0.75, r * 34), step = 2;
    const amp = Math.min(W * 0.16, r * 3.2), k = (2 * Math.PI) / (r * 15), cx = W * s.x0;
    const travel = H + len + r * 8, headU = -r * 4 + travel * (el / DUR);
    // a point on the path u pixels along, plus the direction of travel there
    const at = (u) => { const y = s.dir > 0 ? u : H - u; const x = cx + amp * Math.sin(k * u + el * 0.6); return [x, y]; };
    const tw = (f) => (f < 0.04 ? 0.75 + f * 6 : f > 0.55 ? Math.max(0.22, 1 - (f - 0.55) / 0.45 * 0.8) : 1);   // neck, body, tapering tail
    const n = Math.ceil(len / step), pts = [];
    for (let i = 0; i <= n; i++) { const u = headU - i * step, f = i / n; pts.push({ p: at(u), w: r * tw(f), f }); }
    // 1) silhouette with a dark outline
    bg.clearRect(0, 0, W, H);
    const blob = (rad, col, shift = [0, 0]) => { bg.fillStyle = col; for (let i = pts.length - 1; i >= 0; i--) { const { p, w } = pts[i]; bg.beginPath(); bg.arc(p[0] + shift[0], p[1] + shift[1], Math.max(1, w + rad), 0, 7); bg.fill(); } };
    blob(2, '#10140a');
    blob(0, '#3c4a1a');
    // 2) shading: a lit ridge down the back, a darker underside
    bg.globalCompositeOperation = 'source-atop';
    blob(-r * 0.25, '#55662a', [-r * 0.25, -r * 0.2]);
    blob(-r * 0.62, '#6f8236', [-r * 0.32, -r * 0.3]);
    // 3) scales: a fine diamond pattern over the body only
    bg.fillStyle = 'rgba(16,20,10,.45)';
    for (let y = 0; y < H; y += 4) for (let x = (y / 4) % 2 ? 0 : 2; x < W; x += 4) bg.fillRect(x, y, 1, 1);
    // 4) pale chevron bands every so often, pointing at the head
    for (let i = 14; i < pts.length - 6; i += 13) {
      const a = pts[i].p, b = pts[i + 1].p, dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1, tx = dx / l, ty = dy / l, w = pts[i].w;
      for (let q = -w; q <= w; q += 0.5) {
        const back = Math.abs(q) * 0.8;
        bg.fillStyle = '#e8d88a'; bg.fillRect(Math.round(a[0] - ty * q + tx * back), Math.round(a[1] + tx * q + ty * back), 2, 2);
        bg.fillStyle = '#b8a85a'; bg.fillRect(Math.round(a[0] - ty * q + tx * (back + 2)), Math.round(a[1] + tx * q + ty * (back + 2)), 2, 1);
      }
    }
    bg.globalCompositeOperation = 'source-over';
    // 5) the head: broad, slightly hooded neck, rounded snout, eyes, nostrils, flicking tongue
    const [hx, hy] = pts[0].p, [nx, ny] = pts[3].p, fx = hx - nx, fy = hy - ny, fl = Math.hypot(fx, fy) || 1, ux = fx / fl, uy = fy / fl, vx = -uy, vy = ux;
    const P = (a, b) => [hx + ux * a + vx * b, hy + uy * a + vy * b];
    const ell = (a, b, rx, ry, col) => { const [x, y] = P(a, b); bg.fillStyle = col; bg.beginPath(); bg.ellipse(x, y, rx, ry, Math.atan2(uy, ux), 0, 7); bg.fill(); };
    ell(-r * 1.4, 0, r * 1.5, r * 1.45, '#10140a'); ell(-r * 1.4, 0, r * 1.3, r * 1.25, '#3c4a1a');   // hood behind the head
    ell(-r * 1.4, 0, r * 0.7, r * 0.55, '#55662a');
    ell(r * 0.35, 0, r * 1.25, r * 1.0, '#10140a'); ell(r * 0.35, 0, r * 1.07, r * 0.84, '#2e3a14');   // head
    ell(r * 0.2, 0, r * 0.55, r * 0.42, '#4a5a22'); ell(r * 1.0, 0, r * 0.38, r * 0.4, '#55662a');
    for (const sgn of [1, -1]) {
      const [ex, ey] = P(r * 0.6, sgn * r * 0.62);
      bg.fillStyle = '#ffd23a'; bg.fillRect(Math.round(ex) - 2, Math.round(ey) - 2, 4, 4);
      bg.fillStyle = '#000'; bg.fillRect(Math.round(ex) - 1, Math.round(ey) - 2, 2, 4);
      const [nx2, ny2] = P(r * 1.25, sgn * r * 0.25); bg.fillStyle = '#10140a'; bg.fillRect(Math.round(nx2), Math.round(ny2), 1, 1);
    }
    if (Math.floor(el * 6) % 4 !== 0) {
      bg.fillStyle = '#d81e2a';
      for (let q = 0; q < r * 1.3; q += 1) { const [x, y] = P(r * 1.35 + q, Math.sin(el * 30 + q) * 0.6); bg.fillRect(Math.round(x), Math.round(y), 2, 2); }
      for (const sgn of [1, -1]) for (let q = 0; q < r * 0.5; q += 1) { const [x, y] = P(r * 2.65 + q, sgn * q * 0.7); bg.fillRect(Math.round(x), Math.round(y), 2, 2); }
    }
    // a soft shadow on the felt, then the snake on top
    g.clearRect(0, 0, W, H);
    const { sh, shg } = s; shg.clearRect(0, 0, W, H); shg.globalCompositeOperation = 'source-over'; shg.drawImage(body, 0, 0);
    shg.globalCompositeOperation = 'source-in'; shg.fillStyle = '#000'; shg.fillRect(0, 0, W, H); shg.globalCompositeOperation = 'source-over';
    g.globalAlpha = 0.55; g.drawImage(sh, 3, 4); g.globalAlpha = 1;
    g.drawImage(body, 0, 0);
    s.tex.needsUpdate = true;
  }

  /** The die you've picked up: hangs under your fingertip and tumbles as you move it. */
  hold(pid, skin) {
    this.drop();
    const z = this.zone(pid); if (!z.w) return;
    const mesh = createDie('D6', [1, 2, 3, 4, 5, 6], skinOf(skin));
    mesh.quaternion.setFromEuler(new THREE.Euler(0.6, 0.7, 0.2));
    z.group.add(mesh);
    this.held = { z, mesh, spin: new THREE.Vector3(2, 3, 1), x: null, zz: null, vx: 0, vz: 0 };
  }
  holdAt(sx, sy) {
    const h = this.held; if (!h) return;
    const H = 1.7, x = (sx / this.cssW - 0.5) * this.Wv - h.z.group.position.x, zz = this.zAt(sy) + H / Math.tan(ELEV) - h.z.group.position.z;
    if (h.x != null) { h.vx = h.vx * 0.6 + (x - h.x) * 0.4; h.vz = h.vz * 0.6 + (zz - h.zz) * 0.4; }
    h.x = x; h.zz = zz; h.mesh.position.set(x, H, zz);
  }
  spinHeld(dt) {
    const h = this.held;
    // rolling: spin about the axis across the direction of travel, plus a lazy tumble
    const roll = new THREE.Vector3(h.vz, 0, -h.vx).multiplyScalar(60);
    h.spin.lerp(roll.add(new THREE.Vector3(1.2, 1.8, 0.6)), Math.min(1, dt * 6));
    const ang = h.spin.length() * dt;
    if (ang > 0) h.mesh.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(h.spin.clone().normalize(), ang));
    h.vx *= 0.85; h.vz *= 0.85;
  }
  drop() { const h = this.held; if (!h) return; h.z.group.remove(h.mesh); h.mesh.userData.dispose?.(); this.held = null; }

  /** "Making a Splash" dice: every landing throws up a ring of water and leaves a wet patch on the felt. */
  splashHit(z, made, power) {
    this.splashes ||= [];
    for (const d of made) {
      if (d.skin !== 'splash' || d.death) continue;
      const p = d.mesh.position; if (p.y / z.fit.dieScale > 1.1) continue;
      const near = (z.wet || []).some((w) => Math.hypot(w.position.x - p.x, w.position.z - p.z) < 0.35);
      const ring = new THREE.Mesh(new THREE.RingGeometry(0.3, 0.42, 12), new THREE.MeshBasicMaterial({ color: '#bfe8ff', transparent: true, opacity: 0.9, depthWrite: false }));
      ring.rotation.x = -Math.PI / 2; ring.position.set(p.x, 0.02, p.z); z.tray.add(ring);
      const drops = [];
      for (let i = 0; i < 7; i++) {
        const b = new THREE.Mesh(new THREE.BoxGeometry(0.07, 0.07, 0.07), new THREE.MeshBasicMaterial({ color: i % 2 ? '#8fd3ff' : '#e6f7ff', transparent: true }));
        const a = (i / 7) * Math.PI * 2 + Math.random() * 0.5, sp = 1.5 + Math.random() * 1.5 * power;
        b.position.set(p.x, 0.1, p.z); b.userData.v = [Math.cos(a) * sp, 2.5 + Math.random() * 2, Math.sin(a) * sp];
        z.tray.add(b); drops.push(b);
      }
      this.splashes.push({ z, ring, drops, t: 0 });
      if (!near) {
        // a wet patch that stays until the dice are cleared
        const wet = new THREE.Mesh(new THREE.CircleGeometry(0.42 + Math.random() * 0.15, 9), new THREE.MeshBasicMaterial({ color: '#0d3d5e', transparent: true, opacity: 0.35, depthWrite: false }));
        wet.rotation.x = -Math.PI / 2; wet.rotation.z = Math.random() * 6; wet.position.set(p.x, 0.006, p.z); wet.renderOrder = -1;
        z.tray.add(wet); (z.wet ||= []).push(wet);
      }
    }
  }
  animSplashes(dt) {
    if (!this.splashes?.length) return;
    this.splashes = this.splashes.filter((s) => {
      s.t += dt;
      const k = s.t / 0.6;
      s.ring.scale.setScalar(1 + k * 2.2); s.ring.material.opacity = Math.max(0, 0.9 * (1 - k));
      for (const b of s.drops) { const v = b.userData.v; v[1] -= 18 * dt; b.position.x += v[0] * dt; b.position.y = Math.max(0.03, b.position.y + v[1] * dt); b.position.z += v[2] * dt; b.material.opacity = Math.max(0, 1 - k); }
      if (k < 1) return true;
      s.z.tray.remove(s.ring, ...s.drops); s.ring.geometry.dispose(); s.ring.material.dispose(); s.drops.forEach((b) => { b.geometry.dispose(); b.material.dispose(); });
      return false;
    });
  }
  dry(z) { for (const w of z.wet || []) { z.tray.remove(w); w.geometry.dispose(); w.material.dispose(); } z.wet = []; }

  /** A perfect throw: the player's area flashes gold a few times so everyone at the table notices. */
  flash(pid, color = '#ffd23a') {
    const z = this.zones.get(pid); if (!z || !z.w) return;
    if (!z.flash) {
      z.flash = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0, depthWrite: false, blending: THREE.AdditiveBlending }));
      z.flash.rotation.x = -Math.PI / 2; z.flash.position.y = 0.008; z.flash.renderOrder = -1; z.group.add(z.flash);
    }
    z.flash.material.color.set(color); z.flash.scale.set(z.w, z.d, 1); z.flash.visible = true; z.flashT = 0;
  }
  isIdle() { for (const z of this.zones.values()) if (z.playing || z.queue.length) return false; return true; }
  isRolling(pid) { const z = this.zones.get(pid); return !!(z && (z.playing || z.queue.length)); }

  /** Screen position (CSS px) of a point in a player's tray (where their dice are). */
  trayScreenOf(pid, tx, tz) {
    const z = this.zones.get(pid); if (!z) return null;
    z.tray.updateMatrixWorld();
    const v = new THREE.Vector3(spread(tx, TRAY_W / 2, z.fit.halfW), 0, spread(tz, TRAY_D / 2, z.fit.halfD)).applyMatrix4(z.tray.matrixWorld).project(this.camera);
    return { x: (v.x + 1) / 2 * this.canvas.clientWidth, y: (1 - v.y) / 2 * this.canvas.clientHeight };
  }

  /** Screen pixels per table unit for this player's dice. */
  diePx(pid) { const z = this.zones.get(pid); return z ? this.cssW / this.Wv * z.tray.scale.x * z.fit.dieScale : 0; }

  /** Screen position (CSS px) of a point in a zone, for HTML labels. */
  screenOf(pid, lx, lz, ly = 0) {
    const z = this.zones.get(pid); if (!z) return null;
    const v = new THREE.Vector3(lx, ly, lz).applyMatrix4(z.group.matrixWorld).project(this.camera);
    return { x: (v.x + 1) / 2 * this.canvas.clientWidth, y: (1 - v.y) / 2 * this.canvas.clientHeight };
  }

  frame(t) {
    const dt = Math.min(0.1, (t - this.last) / 1000); this.last = t;
    let anyFire = false;
    for (const z of this.zones.values()) {
      if (z.tier) { anyFire = true; z.glow.intensity = (4 + z.tier * 3) * (0.85 + Math.random() * 0.3); }
      if (!z.playing) continue;
      const p = z.playing, f = Math.max(0, (t - p.start) / 1000 * p.sim.hz * this.speed);
      this.applyFrame(z, f);
      while (p.hit < p.sim.hits.length && p.sim.hits[p.hit][0] <= f) { this.onHit(p.sim.hits[p.hit][1], z.mine); if (p.made.some((d) => d.skin === 'splash' && !d.death)) this.splashHit(z, p.made, p.sim.hits[p.hit][1]); p.hit++; }
      if (f >= p.sim.frames.length - 1 && t >= p.until) { z.playing = null; p.resolve(); this.pump(z); }
    }
    if (anyFire && this.fire.step(dt, 1)) this.fireTex.needsUpdate = true;
    for (const z of this.zones.values()) {
      const m = z.tint.material, d = z.tintTo - m.opacity;
      if (m.map && z.tintRepeat && m.map.repeat.x !== z.tintRepeat[0]) m.map.repeat.set(...z.tintRepeat);
      if (Math.abs(d) > 0.005) { m.opacity += d * Math.min(1, dt * 5); z.tint.visible = true; } else { m.opacity = z.tintTo; z.tint.visible = z.tintTo > 0; }
      if (z.snake) this.slither(z, t);
      if (z.flashT != null) {   // perfect-throw flash: three gold pulses over 1.5 s, fading out
        z.flashT += dt; const k = z.flashT / 1.5;
        if (k >= 1) { z.flashT = null; z.flash.visible = false; } else z.flash.material.opacity = 0.55 * Math.abs(Math.sin(k * Math.PI * 3)) * (1 - k * 0.6);
      }
    }
    if (this.held) this.spinHeld(dt);
    // animated mats and dice faces, at a choppy sprite-like rate
    if (t - (this.lastAnim || 0) > 83) {
      this.lastAnim = t; const sec = t / 1000;
      for (const z of this.zones.values()) {
        if (z.matCv && animateMat(z.matId, z.matCv, sec)) z.mat.material.map.needsUpdate = true;
        for (const d of z.dice) d.mesh.userData.animate?.(sec);
      }
      this.held?.mesh.userData.animate?.(sec);
    }
    this.animSplashes(dt);
    this.board.updateMatrixWorld();
    if (!this.hidden) this.renderer.render(this.scene, this.camera);   // hidden while the shared CARNAGE table is up
  }
}
