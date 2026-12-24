// Renders the Roll button from the very same 3D dice that are about to be thrown (same meshes, skins and
// lighting as the table, just bigger), so pressing it flows straight into the dice rolling on the felt.
import * as THREE from '../../vendor/three.module.min.js';
import { createDie, skinOf, DEATH_SKIN } from './dice3d.js';
import { VALUES } from './dicegeo.js';

const ELEV = 58 * Math.PI / 180;
let r = null;
function setup() {
  const canvas = document.createElement('canvas');
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: false, alpha: true, preserveDrawingBuffer: true });
  renderer.setPixelRatio(1);
  const scene = new THREE.Scene();
  scene.add(new THREE.HemisphereLight('#fff3d6', '#2b1a0c', 1.5));
  const sun = new THREE.DirectionalLight('#fff0cc', 2.1); sun.position.set(-6, 30, 8); scene.add(sun);
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 100);
  camera.position.set(0, Math.sin(ELEV) * 40, Math.cos(ELEV) * 40); camera.lookAt(0, 0, 0);
  // a soft shadow under the dice, like on the felt
  const shadowCv = document.createElement('canvas'); shadowCv.width = shadowCv.height = 32;
  const sg = shadowCv.getContext('2d'), grd = sg.createRadialGradient(16, 16, 2, 16, 16, 16);
  grd.addColorStop(0, 'rgba(0,0,0,.45)'); grd.addColorStop(1, 'rgba(0,0,0,0)'); sg.fillStyle = grd; sg.fillRect(0, 0, 32, 32);
  const shadowTex = new THREE.CanvasTexture(shadowCv);
  r = { renderer, scene, camera, canvas, shadowTex };
}
const UP = new THREE.Vector3(0, 1, 0);
/** Turn a die so a random face is up, with a little twist so it looks freshly picked up. */
function randomPose(mesh, type) {
  const geo = mesh.children[0].geometry, nor = geo.attributes.normal;
  const k = Math.floor(Math.random() * (nor.count / 3)) * 3;
  const n = new THREE.Vector3(nor.getX(k), nor.getY(k), nor.getZ(k)).normalize();
  if (type === 'D4') n.negate();   // a d4 is read from the top point; rest it on a face
  const q = new THREE.Quaternion().setFromUnitVectors(n, UP);
  mesh.quaternion.copy(new THREE.Quaternion().setFromAxisAngle(UP, (Math.random() - 0.5) * 1.2 + 0.6).multiply(q));
}
/**
 * dice: [{ id: 'D6'|'D4'..., death?: bool, skin: skinId }]. Returns a PNG data URL, rendered at a low
 * resolution and shown scaled up with crisp pixels like the table.
 */
export function buttonDice(dice, cssWidth = 150, pix = 2) {
  if (!r) setup();
  const { renderer, scene, camera, canvas, shadowTex } = r;
  const made = [];
  const n = dice.length, gap = 1.3;
  dice.forEach((d, i) => {
    const vals = VALUES[d.id].slice(0, 20);
    const mesh = createDie(d.id, vals, d.death ? DEATH_SKIN : skinOf(d.skin), !!d.death);
    randomPose(mesh, d.id);
    // snug: a slight diagonal stagger so they read as a handful of dice, not a row
    const x = (i - (n - 1) / 2) * gap, z = (i % 2 ? -0.35 : 0.3) + (n === 1 ? 0 : 0);
    const box = new THREE.Box3().setFromObject(mesh);
    mesh.position.set(x, -box.min.y, z);
    const sh = new THREE.Mesh(new THREE.PlaneGeometry(1.5, 1.1), new THREE.MeshBasicMaterial({ map: shadowTex, transparent: true, depthWrite: false }));
    sh.rotation.x = -Math.PI / 2; sh.position.set(x + 0.15, 0.001, z + 0.2);
    scene.add(mesh, sh); made.push(mesh, sh);
  });
  // frame the camera on everything actually drawn (dice and shadows), so nothing is ever cut off
  camera.updateMatrixWorld();
  const inv = camera.matrixWorldInverse, box = new THREE.Box3(), v = new THREE.Vector3();
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (const m of made) {
    box.setFromObject(m);
    for (let c = 0; c < 8; c++) {
      v.set(c & 1 ? box.max.x : box.min.x, c & 2 ? box.max.y : box.min.y, c & 4 ? box.max.z : box.min.z).applyMatrix4(inv);
      x0 = Math.min(x0, v.x); x1 = Math.max(x1, v.x); y0 = Math.min(y0, v.y); y1 = Math.max(y1, v.y);
    }
  }
  const pad = 0.08;
  Object.assign(camera, { left: x0 - pad, right: x1 + pad, top: y1 + pad, bottom: y0 - pad }); camera.updateProjectionMatrix();
  // same pixel size as the dice on the table: one rendered pixel per `pix` screen pixels at the size it's shown
  const W = Math.max(16, Math.round(cssWidth / pix)), H = Math.max(16, Math.round(W * (y1 - y0 + 2 * pad) / (x1 - x0 + 2 * pad)));
  renderer.setSize(W, H, false);
  renderer.setClearColor(0x000000, 0); renderer.render(scene, camera);
  const url = canvas.toDataURL('image/png');
  for (const m of made) { scene.remove(m); m.userData.dispose?.(); m.geometry?.dispose(); m.material?.dispose?.(); }
  return { url, aspect: W / H, count: n, w: cssWidth, h: Math.round(cssWidth * H / W) };
}

/**
 * The dice you pick up off the Roll button: the very same 3D dice, live, hanging under your fingertip in their
 * own layer above everything else, tumbling as you drag them about. Shown at the same size as on the table.
 */
export class HeldDice {
  constructor() {
    const canvas = document.createElement('canvas'); canvas.id = 'heldDice'; canvas.hidden = true; document.body.appendChild(canvas);
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: false, alpha: true });
    this.renderer.setPixelRatio(1); this.renderer.setClearColor(0x000000, 0);
    this.scene = new THREE.Scene();
    this.scene.add(new THREE.HemisphereLight('#fff3d6', '#2b1a0c', 1.5));
    const sun = new THREE.DirectionalLight('#fff0cc', 2.1); sun.position.set(-6, 30, 8); this.scene.add(sun);
    this.camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 100);
    this.camera.position.set(0, Math.sin(ELEV) * 40, Math.cos(ELEV) * 40); this.camera.lookAt(0, 0, 0);
    this.canvas = canvas; this.dice = []; this.on = false; this.raf = 0;
  }
  get active() { return this.on; }
  /** dice: same list as the Roll button. unitPx: screen pixels per table unit; pix: screen pixels per rendered pixel. */
  pick(dice, unitPx, pix = 2) {
    this.drop();
    const n = dice.length, gap = 1.12;
    dice.forEach((d, i) => {
      const mesh = createDie(d.id, VALUES[d.id].slice(0, 20), d.death ? DEATH_SKIN : skinOf(d.skin), !!d.death);
      randomPose(mesh, d.id);
      const home = new THREE.Vector3((i - (n - 1) / 2) * gap, 0, i % 2 ? -0.3 : 0.25);
      mesh.position.copy(home); this.scene.add(mesh);
      this.dice.push({ mesh, home, off: new THREE.Vector3(), spin: new THREE.Vector3(1 + i, 2 - i * 0.5, 0.7 + i * 0.4) });
    });
    const span = n * gap + 1.6;
    this.css = Math.round(span * unitPx); this.unitPx = unitPx;
    const px = Math.max(16, Math.round(this.css / pix));
    this.renderer.setSize(px, px, false);
    Object.assign(this.canvas.style, { width: this.css + 'px', height: this.css + 'px' });
    Object.assign(this.camera, { left: -span / 2, right: span / 2, top: span / 2, bottom: -span / 2 }); this.camera.updateProjectionMatrix();
    this.v = { x: 0, y: 0 }; this.at = null; this.on = true; this.last = performance.now();
    const loop = () => { if (!this.on) return; this.frame(); this.raf = requestAnimationFrame(loop); };
    this.raf = requestAnimationFrame(loop);
  }
  /** Follow the finger (CSS px): the middle of the dice sits right under the press. */
  move(x, y) {
    if (!this.on) return;
    const now = performance.now();
    if (this.at) { const dt = Math.max(8, now - this.at.t) / 1000; this.v.x = this.v.x * 0.5 + (x - this.at.x) / dt * 0.5; this.v.y = this.v.y * 0.5 + (y - this.at.y) / dt * 0.5; }
    this.at = { x, y, t: now };
    this.canvas.style.transform = `translate(${Math.round(x - this.css / 2)}px,${Math.round(y - this.css / 2)}px)`;
    this.canvas.hidden = false;
  }
  frame() {
    const now = performance.now(), dt = Math.min(0.05, (now - this.last) / 1000); this.last = now;
    if (this.at && now - this.at.t > 60) { this.v.x *= 0.85; this.v.y *= 0.85; }   // finger still: the spin eases off
    // rolling under the finger: spin about the axis across the direction of travel, plus a lazy tumble
    const vx = this.v.x / this.unitPx, vz = this.v.y / this.unitPx, q = new THREE.Quaternion(), ax = new THREE.Vector3();
    this.dice.forEach((d, i) => {
      const want = new THREE.Vector3(vz, 0, -vx).multiplyScalar(1.3).add(new THREE.Vector3(1.4 + i * 0.5, 2 - i * 0.6, 0.8));
      d.spin.lerp(want, Math.min(1, dt * 5));
      const ang = d.spin.length() * dt;
      if (ang > 0) { ax.copy(d.spin).normalize(); q.setFromAxisAngle(ax, ang); d.mesh.quaternion.premultiply(q); }
      // they swing back a little as you drag, and knock gently together
      d.off.lerp(new THREE.Vector3(-vx * 0.02, 0, -vz * 0.02).clampLength(0, 0.35), Math.min(1, dt * 8));
      d.mesh.position.copy(d.home).add(d.off);
      d.mesh.position.y = Math.sin(now / 160 + i * 2) * 0.06;
    });
    this.renderer.render(this.scene, this.camera);
  }
  drop() {
    this.on = false; cancelAnimationFrame(this.raf); this.canvas.hidden = true; this.at = null;
    for (const d of this.dice) { this.scene.remove(d.mesh); d.mesh.userData.dispose?.(); }
    this.dice = [];
  }
}
