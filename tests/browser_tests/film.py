"""Pictures of how throws look, to check by eye after changing how dice move or are drawn.

    mise run website2:film [folder]

One picture per screen, with a row for each kind of throw: moments from it, then every die's path with a dot at
each bounce (green: at an edge, red: in the open, orange: a spinning die kicking back as it landed).
"""

import base64
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import throw_paths
from playwright.sync_api import sync_playwright
from test_website2 import Player

THROWS = {
    "tap": "0.3",
    "medium hold": "0.6",
    "full hold": "1",
    "perfect": "1, { perfect: true }",
    "fling": "0.7, { aim: { fx: 0.5, fz: 0.8, dx: 0.3, dz: -0.95 } }",
}
SCREENS = [(1, (412, 860)), (2, (412, 860)), (4, (412, 860)), (2, (1100, 700))]
MOMENTS = (0.1, 0.3, 0.5, 0.7)


def film(folder: str, players: int, size: tuple[int, int]) -> str:
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        everyone = [Player(browser, "AVERAGE_GREG", size=size) for _ in range(players)]
        me = everyone[0]
        code = me.host()
        for p in everyone[1:]:
            p.join(code)
        me.wait(f"d.view.game.players.length === {players}")
        throw_paths.record(me.page)
        rows, summary = [], []
        for n, (name, args) in enumerate(THROWS.items(), 1):
            me.wait("d.view.game.roundFinished && d.table.isIdle()")
            me.page.evaluate("() => document.querySelector('#ann')?.click()")
            me.start_round()
            throw_paths.forget(me.page)
            me.dd("d.table.speed = 0")  # hold the dice at the start, so each moment can be photographed
            for p in everyone:
                p.wait(f"d.view.game.roundId === {n} && d.canRoll()")
                p.dd(f"d.roll({args})")
            me.wait(f"window.throws.length === {players}")
            shots = []
            for m in MOMENTS:
                # (the page redraws the start of the throw each frame, so take the canvas in the same task)
                shots.append(
                    me.page.evaluate(
                        """(m) => { const T = window.__dd.table;
                    for (const z of T.zones.values())
                      if (z.playing) T.applyFrame(z, m * (z.playing.sim.frames.length - 1));
                    T.renderer.render(T.scene, T.camera); return T.canvas.toDataURL(); }""",
                        m,
                    )
                )
            throw_paths.draw(me.page)
            shots.append("data:image/png;base64," + base64.b64encode(me.page.screenshot()).decode())
            found = throw_paths.bounces(me.page)
            wrong = len(throw_paths.not_at_an_edge(found))
            summary.append(f"{name}: {wrong} of {len(found)} bounces not at an edge")
            rows.append((summary[-1], shots))
            throw_paths.forget(me.page)
            me.dd("d.table.speed = 8")
        width = 230 if size[0] < size[1] else 380
        html = "".join(
            f"<h3>{title}</h3><div>" + "".join(f'<img width={width} src="{s}">' for s in shots) + "</div>"
            for title, shots in rows
        )
        sheet = browser.new_page(viewport={"width": (width + 6) * 5 + 20, "height": 800})
        sheet.set_content(f"<body style='font:16px sans-serif;margin:8px'>{html}")
        path = Path(folder) / f"{players}-players-{size[0]}x{size[1]}.png"
        sheet.screenshot(path=path, full_page=True)
        browser.close()
    return f"{path}\n  " + "\n  ".join(summary)


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/website2-film"
    Path(out).mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor() as pool:
        for job in [pool.submit(film, out, *s) for s in SCREENS]:
            print(job.result())
