// Each player's dice live in a tray of this size (table units). The server simulates every throw in it
// (server/crates/game-physics/src/sim.rs: TRAY_W, TRAY_D, which must match), and each phone
// spreads the tray over that player's area (fitTray), so the dice sit in the same places on every screen.
export const TRAY_W = 8.4, TRAY_D = 10.6;
export const TRAY = { x0: -TRAY_W / 2, x1: TRAY_W / 2, z0: -TRAY_D / 2, z1: TRAY_D / 2 };

/** How far a resting die's middle is from a wall it touches, and from the felt (half a D6; the others are close). */
export const DIE_R = 0.585;

/** How to draw the tray in an area b ({ x0, x1, z0, z1 }). Areas come in all shapes, so scaling evenly would
 *  leave the simulated walls short of the area's edges, and dice would bounce off nothing. Instead scale is
 *  for the dice (even, so they keep their shape), and spread() moves their positions out to fill the area.
 *  dieScale: how much bigger than scale a die is drawn, so none is smaller than minDie. */
export function fitTray(b, minDie = 0) {
  const w = b.x1 - b.x0, d = b.z1 - b.z0;
  const scale = Math.max(0.01, Math.min(w / TRAY_W, d / TRAY_D)), dieScale = Math.max(1, minDie / scale);
  return { x: (b.x0 + b.x1) / 2, z: (b.z0 + b.z1) / 2, scale, dieScale, halfW: w / scale / 2, halfD: d / scale / 2 };
}

/** Where to draw something at `at` across (or down) a tray reaching `tray` each way from its middle, in an area
 *  reaching `area`, so that a die against the tray's wall is drawn against the area's edge. reach: from the die's
 *  middle to its side, which depends on how it's turned. That only counts near a wall: elsewhere a tumbling die
 *  would shake. */
export function spread(at, tray, area, dieScale = 1, reach = DIE_R) {
  const k = (r) => Math.max(0.1, (area - r * dieScale) / (tray - r)), even = k(DIE_R);
  const near = Math.min(1, Math.abs(at) / (tray - reach)) ** 4;
  return at * (even + (k(reach) - even) * near);
}
