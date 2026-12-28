import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fitTray, spread, TRAY_W, TRAY_D, DIE_R } from '../js/lib/tray.js';

test("a die against the tray's wall is drawn against the area's edge, whatever the area's shape or the die's turn", () => {
  for (const [w, d] of [[8.4, 10.6], [8.4, 21], [4.1, 10.4], [2.6, 10.4], [4.1, 4.7], [20, 6]]) {
    const f = fitTray({ x0: 1, x1: 1 + w, z0: -2, z1: -2 + d }, 0.4);
    assert.deepEqual([f.x, f.z], [1 + w / 2, -2 + d / 2]);
    assert.ok(f.scale * f.dieScale >= 0.4 - 1e-9, 'no die is drawn too small');
    for (const reach of [DIE_R, 0.8, 1.01]) for (const side of [-1, 1]) {   // flat against it, or a corner first
      for (const [tray, area] of [[TRAY_W / 2, f.halfW], [TRAY_D / 2, f.halfD]]) {
        const at = spread(side * (tray - reach), tray, area, f.dieScale, reach);
        assert.ok(Math.abs(at + side * reach * f.dieScale - side * area) < 1e-9, `${w}x${d} reach ${reach}`);
      }
    }
  }
});

test('dice keep their order across an area', () => {
  for (const reach of [DIE_R, 1.01]) {
    const xs = Array.from({ length: 21 }, (_, i) => spread((i - 10) / 10 * (TRAY_W / 2 - reach), TRAY_W / 2, 12, 1, reach));
    assert.ok(xs.every((x, i) => !i || x > xs[i - 1]));
  }
});
