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
    def __init__(self, browser: Browser, name: str, query: str = ""):
        self.context = browser.new_context(viewport={"width": 420, "height": 860})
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

    def start_round(self):
        self.wait("!document.querySelector('#bNew').hidden && !document.querySelector('#bNew').disabled")
        self.page.click("#bNew")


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

    joe.start_round()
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


def test_website2_unknown_code(browser: Browser):
    joe = Player(browser, "AVERAGE_JOE")
    joe.page.fill("#codeIn", "QQQQ")
    joe.page.click("#joinForm button")
    joe.page.wait_for_function("() => document.querySelector('#lobbyErr').textContent.includes('QQQQ')")
    assert joe.dd("d.playing") is False
