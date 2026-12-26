"""The pixel-art client (website2/) against the game server: joining by code, rolling, rounds, reconnecting.

Each player gets their own browser context: website2 keeps its session per tab, and contexts don't share
storage. The page's test hook, window.__dd, reads what the page shows and throws the dice.
"""

import os

from playwright.sync_api import Browser, Page

# DD_WEBSITE2_URL points the tests elsewhere. With DD_URL (the local server), website2 is under /deathdice/.
URL = os.environ.get("DD_WEBSITE2_URL") or (
    os.environ["DD_URL"] + "deathdice/"
    if os.environ.get("DD_URL")
    else "https://100percentofthetimehotspaghetti.com/deathdice-stage/"
)
TIMEOUT = 30_000  # milliseconds
MINE = "d.view.game.players.find((p) => p.id === d.me())"


class Player:
    def __init__(self, browser: Browser, name: str, query: str = "", size=(420, 860), touch=False):
        self.context = browser.new_context(viewport={"width": size[0], "height": size[1]}, has_touch=touch)
        self.name = name
        self.page = self.open(query)
        self.page.fill("#nameIn", name)

    def open(self, query: str = "") -> Page:
        page = self.context.new_page()
        page.set_default_timeout(TIMEOUT)
        page.goto(URL + ("?" + query.lstrip("&") if query else ""))
        return page

    def dd(self, expr: str):
        return self.page.evaluate(f"() => {{ const d = window.__dd; return {expr}; }}")

    def wait(self, expr: str):
        self.page.wait_for_function(f"() => {{ const d = window.__dd; return {expr}; }}")

    def in_game(self):
        self.wait("d.playing && !!d.view")

    def host(self) -> str:
        self.page.click("#bHost")
        self.in_game()
        return self.dd("d.view.game.code")

    def join(self, code: str):
        self.page.fill("#codeIn", code)
        self.page.click("#joinForm button")
        self.in_game()

    def me(self) -> str:
        return self.dd("d.me()")

    def roll_until_done(self):
        """Rolls (again after doubles) until this player's turn is over."""
        for _ in range(6):
            self.wait(f"d.canRoll() || {MINE}.finished || d.view.game.roundFinished")
            if not self.dd("d.canRoll()"):
                return
            throws = self.dd(f"{MINE}.rolls.length")
            self.dd("d.roll(0.6)")
            self.wait(f"{MINE}.rolls.length > {throws}")
        raise AssertionError(f"{self.name} never finished rolling")

    def players(self):
        """Each player's name, outcome and dice values, as this page has them."""
        return self.dd("d.view.game.players.map((p) => [p.name, p.outcome, p.rolls.map((r) => r.map((x) => x.value))])")

    def start_round(self, hold_ms=0):
        """Presses Next round; hold_ms holds it down first, as people used to holding Roll do."""
        self.wait("!document.querySelector('#bNew').hidden && !document.querySelector('#bNew').disabled")
        self.page.click("#bNew", delay=hold_ms)


def test_website2_three_players_play_a_round(browser: Browser):
    # Rigged dice: AVERAGE_JOE throws 1,2; AVERAGE_GREG 1,2; LUCKY_JOE 6,6 then 5
    joe = Player(browser, "AVERAGE_JOE")
    code = joe.host()
    greg = Player(browser, "AVERAGE_GREG", f"join={code}")
    assert greg.page.input_value("#codeIn") == code, "an invite link fills in the code"
    lucky = Player(browser, "LUCKY_JOE")
    greg.join(code)
    lucky.join(code)
    everyone = [joe, greg, lucky]
    for p in everyone:
        p.wait("d.view.game.players.length === 3")

    joe.start_round(hold_ms=1500)
    for p in everyone:
        p.wait("d.view.game.roundId === 1 && !d.view.game.roundFinished")
    for p in everyone:
        p.roll_until_done()
    for p in everyone:
        p.wait("d.view.game.roundFinished")

    seen = [sorted(p.players()) for p in everyone]
    assert seen[0] == seen[1] == seen[2], "every phone shows the same dice and outcomes"
    assert seen[0] == [
        ["AVERAGE_GREG", "SIP_DRINK", [[1, 2]]],
        ["AVERAGE_JOE", "SIP_DRINK", [[1, 2]]],
        ["LUCKY_JOE", "WINNER", [[6, 6], [5]]],
    ]
    assert lucky.dd("d.view.stats[d.me()].wins") == 1

    greg.start_round()
    for p in everyone:
        p.wait("d.view.game.roundId === 2 && !d.view.game.roundFinished")
        assert all(dice == [] for _, _, dice in p.players())


def test_website2_comes_back_after_a_reload_or_a_closed_tab(browser: Browser):
    joe = Player(browser, "AVERAGE_JOE")
    code = joe.host()
    lucky = Player(browser, "LUCKY_JOE")
    lucky.join(code)
    me = lucky.me()

    lucky.page.reload()
    lucky.in_game()
    assert (lucky.me(), lucky.dd("d.view.game.code")) == (me, code), "a reload is the same player in the same game"

    lucky.page.close()
    lucky.page = lucky.open()
    lucky.page.click("#bResume")
    lucky.in_game()
    assert (lucky.me(), lucky.dd("d.view.game.code")) == (me, code), "a closed tab can resume its game"
    joe.wait("d.view.game.players.length === 2")
    assert len(joe.dd("d.view.game.players")) == 2, "and isn't a second player"


def test_website2_the_dice_roll_while_the_server_answers(browser: Browser):
    joe = Player(browser, "AVERAGE_JOE")
    # The request for a game never arrives, so the wait is there to be seen (it gives up after 10 seconds)
    joe.page.evaluate("""() => {
        const send = WebSocket.prototype.send;
        WebSocket.prototype.send = function (m) { if (!m.includes('createGame')) send.call(this, m); };
    }""")
    card = joe.page.locator("#lobby .card").bounding_box()
    joe.page.click("#bHost")
    joe.page.wait_for_selector("#lobbyBusy", state="visible")
    assert joe.page.evaluate("() => document.querySelector('#lobbyBusy').naturalWidth") == 288
    assert joe.page.is_hidden("#bHost") and joe.page.is_hidden("#nameIn")
    assert joe.page.locator("#lobby .card").bounding_box() == card, "the card doesn't jump"
    joe.page.wait_for_selector("#bHost", state="visible")  # it gives up, says why, and you can try again
    assert joe.page.is_hidden("#lobbyBusy") and joe.page.inner_text("#lobbyErr")


def test_website2_unknown_code(browser: Browser):
    joe = Player(browser, "AVERAGE_JOE")
    joe.page.fill("#codeIn", "QQQQ")
    joe.page.click("#joinForm button")
    joe.page.wait_for_function("() => document.querySelector('#lobbyErr').textContent.includes('QQQQ')")
    assert joe.dd("d.playing") is False


POSES = """() => {
    const t = window.__dd.table, out = {};
    for (const [pid, z] of t.zones) out[pid] = z.dice.map((d) => d.pose.map((v) => Math.round(v * 100) / 100));
    return out;
}"""


def press_roll(player: Player, fling: bool):
    """Throws with the real Roll button: a tap on a touch screen, or a mouse fling up the screen."""
    page = player.page
    page.wait_for_function("() => window.__dd.canRoll() && !document.querySelector('#bRoll').hidden")
    box = page.locator("#bRoll").bounding_box()
    x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
    if not fling:
        page.touchscreen.tap(x, y)
        return
    page.mouse.move(x, y)
    page.mouse.down()
    for k in range(1, 8):
        page.mouse.move(x + 5 * k, y - 40 * k)
        page.wait_for_timeout(16)
    page.mouse.up()


def test_website2_every_screen_shows_the_same_dice(browser: Browser, playwright):
    # The server simulates each throw, so a Chromium phone and a Firefox phone of different sizes show
    # the same dice in the same places, and a reloaded page puts them back there too.
    joe = Player(browser, "AVERAGE_JOE", size=(412, 915), touch=True)
    firefox = playwright.firefox.launch()
    try:
        lucky = Player(firefox, "LUCKY_JOE", size=(360, 640))
        code = joe.host()
        lucky.join(code)
        joe.start_round()
        for p in (joe, lucky):
            p.wait("d.view.game.roundId === 1")

        # LUCKY_JOE throws doubles (6,6), so the button comes back for a follow-up throw
        press_roll(lucky, fling=True)
        lucky.wait(f"{MINE}.rolls.length === 1")
        press_roll(lucky, fling=True)
        lucky.wait(f"{MINE}.rolls.length === 2 && {MINE}.finished")
        press_roll(joe, fling=False)
        for p in (joe, lucky):
            p.wait("d.view.game.roundFinished && d.table.isIdle()")

        seen = joe.page.evaluate(POSES)
        assert sorted(len(v) for v in seen.values()) == [2, 3]
        assert lucky.page.evaluate(POSES) == seen, "the same dice in the same places on both screens"
        lucky.page.reload()
        lucky.in_game()
        lucky.wait("d.table.isIdle()")
        assert lucky.page.evaluate(POSES) == seen, "and after a reload"
    finally:
        firefox.close()


def test_website2_a_showered_player_sits_out_until_they_are_back(browser: Browser):
    # Rigged dice: SHOWER throws 3,3 then 3 (go take a shower); AVERAGE_JOE 1,2
    shower = Player(browser, "SHOWER")
    code = shower.host()
    joe = Player(browser, "AVERAGE_JOE")
    joe.join(code)
    both = [shower, joe]
    for p in both:
        p.wait("d.view.game.players.length === 2")

    joe.start_round()
    for p in both:
        p.wait("d.view.game.roundId === 1 && !d.view.game.roundFinished")
        p.roll_until_done()
    for p in both:
        p.wait("d.view.game.roundFinished")
    assert sorted(o for _, o, _ in joe.players()) == ["SHOWER", "WINNER"]
    assert shower.page.is_hidden("#bBack"), "still at the table until the next round"

    joe.start_round()
    seat = "d.view.game.spectators.find((s) => s.id === d.me())"
    shower.wait(f"d.view.game.roundId === 2 && {seat}?.benched === 'SHOWER'")
    assert [n for n, _, _ in joe.players()] == ["AVERAGE_JOE"]
    shower.wait("!document.querySelector('#bBack').hidden")
    shower.page.click("#bBack")
    shower.wait(f"{seat}?.returning && document.querySelector('#bBack').disabled")
    assert shower.page.inner_text("#bBack") == "Back next round"
    assert shower.page.is_hidden("#bRoll"), "no rolling in the middle of a round"

    joe.roll_until_done()
    joe.start_round()
    shower.wait(f"d.view.game.roundId === 3 && !!{MINE}")
    assert shower.page.is_hidden("#bBack")
    assert sorted(n for n, _, _ in joe.players()) == ["AVERAGE_JOE", "SHOWER"]


def looks(p: Player):
    """Each player's skins and mat: as this page has them, and the mat their area is really drawn with."""
    return p.dd(
        "Object.fromEntries(d.view.game.players.map((p) => [p.name, [...p.skins, p.mat, d.table.zone(p.id).matId]]))"
    )


def test_website2_everyone_sees_the_dice_and_mat_you_pick(browser: Browser):
    joe = Player(browser, "AVERAGE_JOE")
    pete = Player(browser, "AVERAGE_PETE")

    # In the lobby: a skin for each die, and a mat
    joe.page.click("#bLook")
    joe.page.click("#lookGrid [data-pick=chrome]")
    joe.page.click("[data-tab='1']")
    joe.page.click("#lookGrid [data-pick=stout]")
    joe.page.click("[data-tab=mat]")
    joe.page.click("#lookGrid [data-pick=tide]")
    assert joe.page.get_attribute("#lookGrid [data-pick=tide]", "aria-pressed") == "true"
    assert joe.page.locator("#lookGrid [aria-pressed=true]").count() == 1
    joe.page.click("[data-close]")

    pete.join(joe.host())
    before = {
        "AVERAGE_JOE": ["chrome", "stout", "tide", "tide"],
        "AVERAGE_PETE": ["ivory", "ivory", "classic", "classic"],
    }
    for p in (joe, pete):
        p.wait("d.view.game.players.length === 2")
        assert looks(p) == before

    # Mid-round, with dice already on the table
    joe.start_round()
    pete.wait("d.view.game.roundId === 1")
    pete.roll_until_done()
    pete.page.click("#bMenu")
    pete.page.click("#mLook")
    pete.page.click("#lookGrid [data-pick=lager]")
    pete.page.click("[data-tab=mat]")
    pete.page.click("#lookGrid [data-pick=gold]")
    pete.page.click("[data-close]")
    after = {**before, "AVERAGE_PETE": ["lager", "ivory", "gold", "gold"]}
    for p in (joe, pete):
        p.wait("d.view.game.players.some((p) => p.mat === 'gold') && d.table.isIdle()")
        assert looks(p) == after
        drawn = "d.table.zone(d.view.game.players.find((p) => p.name === 'AVERAGE_PETE').id).dice.map((x) => x.skin)"
        p.wait(f"{drawn}.join() === 'lager,ivory'")
