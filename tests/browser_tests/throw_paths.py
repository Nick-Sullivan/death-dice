"""How throws look on the page: where each die is drawn, and whether it bounces where a player sees an edge.

The page draws the table at an angle, so a die in the air appears further up the screen than where it is. These
use the page's own camera, so they judge what's on the screen rather than the numbers behind it.
"""

from playwright.sync_api import Page

# Collects every throw this page plays: for each die, its outline on the screen in every frame.
RECORD = """() => {
  const T = window.__dd.table, seen = new WeakSet(), apply = T.applyFrame.bind(T);
  window.throws = [];
  const boxOf = (z, mesh) => {
    z.group.updateMatrixWorld(true);
    const at = mesh.geometry?.attributes.position ? mesh : mesh.children.find((c) => c.geometry);
    const pos = at.geometry.attributes.position;
    const v = mesh.position.clone(), b = { l: 1e9, r: -1e9, t: 1e9, b: -1e9 };
    for (let i = 0; i < pos.count; i++) {
      v.fromBufferAttribute(pos, i).applyMatrix4(at.matrixWorld).project(T.camera);
      const x = (v.x + 1) / 2 * T.cssW, y = (1 - v.y) / 2 * T.cssH;
      b.l = Math.min(b.l, x); b.r = Math.max(b.r, x); b.t = Math.min(b.t, y); b.b = Math.max(b.b, y);
    }
    return b;
  };
  T.applyFrame = (z, f) => {
    const { sim, made } = z.playing;
    if (!seen.has(sim)) {
      seen.add(sim);
      const a = T.screenOf(z.pid, -z.w / 2, -z.d / 2), c = T.screenOf(z.pid, z.w / 2, z.d / 2);
      window.throws.push({
        pid: z.pid, mine: z.mine, hz: sim.hz, die: 1.17 * T.diePx(z.pid),
        // only the edge that's drawn counts: a player can't see any other
        area: { l: a.x, r: c.x, t: a.y, b: c.y },
        still: z.dice.filter((d) => !made.includes(d)).map((d) => d.pose), poses: sim.frames,
        boxes: sim.frames.map((_, i) => { apply(z, i); return made.map((d) => boxOf(z, d.mesh)); }),
      });
    }
    apply(z, f);
  };
}"""

# Every bounce in those throws. gap: how far the die was drawn from the edge it turned back from, in dice.
BOUNCES = """() => window.throws.flatMap((t, n) => {
  const out = [], mid = (b) => [(b.l + b.r) / 2, (b.t + b.b) / 2];
  for (let f = 1; f < t.poses.length - 1; f++) t.poses[f].forEach((p, d) => {
    for (const k of [0, 2]) {
      const before = (p[k] - t.poses[f - 1][d][k]) * t.hz, after = (t.poses[f + 1][d][k] - p[k]) * t.hz;
      if (before * after > 0 || Math.abs(before) < 1.5 || Math.abs(after) < 1.5) continue;
      // off another die (the touch itself may be between two frames)
      if ([f - 1, f, f + 1].some((f) => t.poses[f].filter((_, i) => i !== d).concat(t.still)
        .some((o) => Math.hypot(...[0, 1, 2].map((i) => t.poses[f][d][i] - o[i])) < 2.4))) continue;
      const b = t.boxes[f][d], a = t.area;
      // how close it came to an edge (a corner can touch the frame before or after)
      const closest = (edge) => [f - 1, f, f + 1].map((f) => t.boxes[f][d])
        .map((b) => ({ l: b.l - a.l, r: a.r - b.r, t: b.t - a.t, b: a.b - b.b })[edge])
        .reduce((x, y) => (Math.abs(y) < Math.abs(x) ? y : x));
      const own = closest(k === 0 ? (before > 0 ? 'r' : 'l') : (before > 0 ? 'b' : 't'));
      // a spinning die can also be turned sideways by the edge it's rubbing along
      const rubbed = (k === 0 ? ['t', 'b'] : ['l', 'r']).map(closest).find((g) => Math.abs(g) <= t.die / 4);
      const gap = own > t.die / 4 && rubbed !== undefined ? rubbed : own;
      // a spinning die can kick back a little as it lands: the server's test limits how often
      const landing = Math.min(...[f - 1, f, f + 1].map((f) => t.poses[f][d][1])) < 1.2;
      const kick = gap > t.die / 4 && landing && Math.max(Math.abs(before), Math.abs(after)) < 8;
      out.push({ kick, throw: n, mine: t.mine, at: mid(b), gap: gap / t.die });
    }
  });
  return out;
})"""

# Draws the paths over the table: a line through each die's middle, a dot at each bounce (red: not at an edge,
# orange: a spinning die kicking back as it landed).
DRAW = """([bounces, limit]) => {
  document.querySelector('#paths')?.remove();
  const line = (t, d) => t.boxes.map((f) => `${(f[d].l + f[d].r) / 2},${(f[d].t + f[d].b) / 2}`).join(' ');
  const colours = ['#fff', '#ffd23a', '#7fd4ff'];
  const colour = (b) => (b.kick ? '#fa0' : Math.abs(b.gap) > limit ? '#f00' : '#0f0');
  const svg = window.throws.flatMap((t) => t.boxes[0].map((_, d) =>
    `<polyline points="${line(t, d)}" fill="none" stroke="${colours[d % 3]}" stroke-width="1.5"/>`)).join('')
    + bounces.map((b) =>
      `<circle cx="${b.at[0]}" cy="${b.at[1]}" r="6" fill="${colour(b)}" stroke="#000"/>`).join('');
  const style = 'position:fixed;inset:0;width:100vw;height:100vh;z-index:99;pointer-events:none';
  document.body.insertAdjacentHTML('beforeend', `<svg id="paths" style="${style}">${svg}</svg>`);
}"""

# A bounce this far (in dice) from the edge no longer looks like it hit it
LIMIT = 0.25


def record(page: Page):
    """Start collecting this page's throws."""
    page.evaluate(RECORD)


def bounces(page: Page) -> list[dict]:
    return page.evaluate(BOUNCES)


def not_at_an_edge(found: list[dict]) -> list[dict]:
    return [b for b in found if not b["kick"] and abs(b["gap"]) > LIMIT]


def draw(page: Page):
    page.evaluate(DRAW, [bounces(page), LIMIT])


def forget(page: Page):
    page.evaluate("() => { window.throws = []; document.querySelector('#paths')?.remove(); }")
