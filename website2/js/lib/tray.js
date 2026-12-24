// Each player's dice live in a tray of this size (table units). The server simulates every throw in it
// (server/crates/game-physics/src/sim.rs: TRAY_W, TRAY_D, which must match), and each phone draws the
// tray scaled to fit that player's area, so the dice sit in the same places on every screen.
export const TRAY_W = 8.4, TRAY_D = 10.6;
export const TRAY = { x0: -TRAY_W / 2, x1: TRAY_W / 2, z0: -TRAY_D / 2, z1: TRAY_D / 2 };
