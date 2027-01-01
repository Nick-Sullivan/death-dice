"""The pixel-art client (website2/) against the game server: joining by code, rolling, rounds, reconnecting.

Each player gets their own browser context: website2 keeps its session per tab, and contexts don't share
storage. The page's test hook, window.__dd, reads what the page shows and throws the dice.
"""

import base64
import json
import os

import pytest
import throw_paths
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
    def __init__(self, browser: Browser, name: str, query: str = "", size=(420, 860), touch=False, script=""):
        self.context = browser.new_context(viewport={"width": size[0], "height": size[1]}, has_touch=touch)
        if script:
            self.context.add_init_script(script)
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
        self.page.click("#bJoin")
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
    assert greg.page.inner_text("#bJoin") == f"Join {code}", "an invite link needs no code typed"
    lucky = Player(browser, "LUCKY_JOE")
    greg.page.click("#bJoin")
    greg.in_game()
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
    no_game = "() => document.querySelector('#lobbyErr').textContent.includes('QQQQ')"
    joe = Player(browser, "AVERAGE_JOE")
    joe.page.click("#bJoin")
    joe.page.fill("#codeIn", "qq")
    joe.page.click("#joinForm button")
    assert "4 letters" in joe.page.inner_text("#joinErr")
    joe.page.fill("#codeIn", "QQQQ")
    joe.page.click("#joinForm button")
    joe.page.wait_for_function(no_game)
    assert joe.dd("d.playing") is False
    joe.page.click("#bJoin")
    assert joe.page.input_value("#codeIn") == "QQQQ", "still there to correct"

    # An invite to a game that's gone: Join goes back to asking for a code
    pete = Player(browser, "AVERAGE_PETE", "join=QQQQ")
    pete.page.click("#bJoin")
    pete.page.wait_for_function(no_game)
    assert pete.page.inner_text("#bJoin") == "Join a game"


# Stands in for the Android app: logged in, with stats
APP = """window.DeathDiceApp = { postMessage(text) {
    const { id, type } = JSON.parse(text);
    const data = { hello: { email: 'joe@example.com' }, stats: { games_played: 3 }, token: {} }[type];
    setTimeout(() => window.ddApp.receive({ id, ok: true, data }));
} };"""


def test_website2_deleting_an_account_asks_first_then_logs_out(browser: Browser):
    def open_panel(token):
        script = APP.replace("token: {}", token) + "window.asked = [];"
        script = script.replace("const data =", "window.asked.push(type); const data =")
        p = Player(browser, "AVERAGE_JOE", size=(412, 860), touch=True, script=script)
        p.page.click("#bAccount")
        p.page.click("#bDelete")
        return p

    # Without a good login, nothing is deleted and they stay logged in
    p = open_panel("token: {}")
    p.page.click("#bDeleteSure")
    p.page.wait_for_function("document.querySelector('#delErr').textContent !== ''")
    assert p.page.is_enabled("#bDeleteSure")
    assert "logout" not in p.page.evaluate("window.asked")
    p.page.click(".modal .btn[data-close]")
    assert not p.page.is_visible(".modal")

    if not os.environ.get("DD_URL"):
        return  # only the local server takes a made-up login
    p = open_panel("token: { idToken: 'delete-test-joe' }")
    p.page.click("#bDeleteSure")
    p.page.wait_for_function("window.asked.includes('logout')")


def test_website2_stats_count_a_round_as_it_ends(browser: Browser):
    if not os.environ.get("DD_URL"):
        pytest.skip("only the local server takes a made-up login")
    logged_in = APP.replace("token: {}", "token: { idToken: 'stats-test-joe' }")
    joe = Player(browser, "POOL", size=(412, 860), touch=True, script=logged_in)
    pete = Player(browser, "AVERAGE_PETE")

    def stats():
        joe.page.click("#bStats")
        joe.page.wait_for_selector(".stats")
        rows = dict(r.split("\t") for r in joe.page.inner_text(".stats").splitlines())
        joe.page.click("[data-close]")
        return rows

    assert stats()["Rounds played"] == "0"
    pete.join(joe.host())
    joe.wait("d.view.game.players.length === 2")
    for p in (joe, pete):
        p.page.wait_for_timeout(300)
    joe.page.click("#bNew")
    for p in (joe, pete):
        p.wait("d.view.game.roundId === 1")
        p.roll_until_done()
    joe.wait("d.view.game.roundFinished")
    joe.page.click("#bMenu")
    joe.page.click("#mLeave")
    joe.page.wait_for_selector("#lobby:not([hidden])")
    after = stats()
    assert (after["Rounds played"], after["Pool jumps"], after["Rolls"]) == ("1", "1", "5")
    joe.page.click("#bStats")
    joe.page.wait_for_selector(".unlock")
    cannonball = joe.page.locator(".unlock li", has_text="Cannonball").inner_text()
    assert "Roll six 6s 3 times" in cannonball and "1/3" in cannonball


def test_website2_looking_at_stats_keeps_the_game_you_can_resume(browser: Browser):
    joe = Player(browser, "AVERAGE_JOE", script=APP)
    code = joe.host()
    joe.page.close()
    joe.page = joe.open()
    joe.page.click("#bStats")
    joe.page.wait_for_selector(".stats")
    joe.page.click("[data-close]")
    joe.page.click("#bResume")
    joe.in_game()
    assert joe.dd("d.view.game.code") == code


class BigScreen(Player):
    """A TV: it needs no name, and its side panel has everyone's scores."""

    def __init__(self, browser: Browser, query: str = "", size=(1280, 720)):
        self.context = browser.new_context(viewport={"width": size[0], "height": size[1]})
        self.name = "Big screen"
        self.page = self.open(query)

    def start(self) -> str:
        self.page.click("#bScreen")
        self.page.click("#bScreenNew")
        self.in_game()
        return self.page.inner_text("#bigSide .join b")

    def join(self, code: str):
        self.page.click("#bScreen")
        self.page.fill("#codeIn", code)
        self.page.click("#joinForm button")
        self.in_game()

    def scores(self):
        rows = self.page.locator("#bigSide li").all()
        return sorted(tuple(r.locator(s).inner_text() for s in (".n", ".t", ".r")) for r in rows)


def areas(p: Player) -> list[str]:
    """Whose areas this page draws."""
    return sorted(
        p.dd("d.table.order.map((id) => d.view.game.players.find((p) => p.id === id)?.name || id)"),
    )


def test_website2_a_big_screen_starts_a_game_and_phones_show_only_their_own_dice(browser: Browser):
    tv = BigScreen(browser)
    code = tv.start()
    assert tv.page.is_hidden("#bar") and tv.page.is_hidden("#controls")
    assert tv.page.locator("#bigSide .qr svg").bounding_box()["width"] > 100
    joe, lucky = Player(browser, "AVERAGE_JOE"), Player(browser, "LUCKY_JOE")
    both = ["AVERAGE_JOE", "LUCKY_JOE"]
    for p in (joe, lucky):
        p.join(code)
    for p in (tv, joe, lucky):
        p.wait("d.view.game.players.length === 2")
    assert (areas(tv), areas(joe), areas(lucky)) == (both, both[:1], both[1:])

    joe.start_round()
    for p in (joe, lucky):
        p.wait("d.view.game.roundId === 1")
        p.roll_until_done()
    tv.wait("d.view.game.roundFinished && d.idle()")
    tv.page.wait_for_selector("#bigSide li.win")
    assert tv.scores() == [("AVERAGE_JOE", "3", "Drink"), ("LUCKY_JOE", "17", "Winner, Streak 1")]
    assert tv.page.locator("#labels .score:visible").count() == 0, "nothing covers the dice"

    # A reload, and it's the big screen again
    tv.page.reload()
    tv.in_game()
    tv.page.wait_for_selector("#bigSide li.win")
    assert areas(tv) == both and tv.scores()[1][:2] == ("LUCKY_JOE", "17")


def test_website2_a_big_screen_joins_a_game_and_leaves_it(browser: Browser):
    joe, pete = Player(browser, "AVERAGE_JOE"), Player(browser, "AVERAGE_PETE")
    code = joe.host()
    pete.join(code)
    both = ["AVERAGE_JOE", "AVERAGE_PETE"]
    joe.wait("d.view.game.players.length === 2")
    joe.start_round()
    joe.roll_until_done()
    joe.wait("d.idle()")
    assert areas(joe) == both

    tv = BigScreen(browser, f"join={code}")
    tv.page.click("#bScreen")
    assert tv.page.input_value("#codeIn") == code, "from the invite link"
    tv.page.click("#joinForm button")
    tv.in_game()
    for p in (joe, pete):
        p.wait("d.view.game.bigScreen && d.table.order.length === 1")
    assert (areas(tv), areas(joe), areas(pete)) == (both, both[:1], both[1:])
    assert ("AVERAGE_JOE", "3", "") in tv.scores()
    joe.page.click("#bMenu")
    assert "Watching" not in joe.page.inner_text(".modal"), "a screen isn't someone watching"
    joe.page.click("[data-close]")

    tv.page.click("#bsLeave")
    tv.page.wait_for_selector("#lobby:not([hidden])")
    assert tv.page.is_hidden("#bigSide") and tv.page.locator("#bResume").count() == 0
    for p in (joe, pete):
        p.wait("!d.view.game.bigScreen && d.table.order.length === 2")
        assert areas(p) == both


def test_website2_phones_dont_give_away_what_the_big_screen_hasnt_shown(browser: Browser):
    tv = BigScreen(browser)
    code = tv.start()
    joe, pool = Player(browser, "AVERAGE_JOE"), Player(browser, "POOL")
    for p in (joe, pool):
        p.join(code)
    joe.wait("d.view.game.players.length === 2")
    joe.start_round()
    pool.wait("d.view.game.roundId === 1")
    joe.roll_until_done()
    tv.page.evaluate("""() => {
        const T = window.__dd.table, roll = T.roll.bind(T);
        T.roll = (pid, dice, how) => {
            window.throwMs = (how.sim.frames.length - 1) / how.sim.hz * 1000;
            return roll(pid, dice, how);
        };
    }""")
    # When this phone heard the last throw, and when it first said how that came out
    joe.page.evaluate("""() => {
        const d = window.__dd; window.heard = {}; window.shown = {};
        const note = (o, k) => { o[k] ??= performance.now(); };
        const look = () => {
            if (d.view.game.roundFinished) {
                note(window.heard, 'end');
                if (!document.querySelector('#bNew').hidden) note(window.shown, 'next');
                if (document.querySelector('#ann')) note(window.shown, 'result');
                if (/jump in/i.test(document.querySelector('#toasts')?.innerText || '')) note(window.shown, 'stamp');
            }
            requestAnimationFrame(look);
        };
        look();
    }""")
    pool.roll_until_done()
    joe.page.wait_for_function("window.shown.next && window.shown.result && window.shown.stamp")
    heard, shown = joe.dd("window.heard.end"), joe.dd("window.shown")
    frames = tv.dd("window.throwMs")
    assert frames > 300
    assert all(at - heard >= frames - 50 for at in shown.values()), (heard, shown, frames)


def test_website2_big_screen_is_only_offered_on_a_big_screen(browser: Browser):
    for size, script, offered in (((1280, 720), "", True), ((412, 860), "", False), ((1280, 720), APP, False)):
        p = Player(browser, "AVERAGE_JOE", size=size, script=script)
        assert p.page.is_visible("#bScreen") == offered


def test_website2_top_bar_menu_and_invite(browser: Browser):
    """The bar's place under a phone's status bar, in a browser and in the app, and what's behind it."""
    tops = {}
    for name, script in (("AVERAGE_JOE", ""), ("AVERAGE_PETE", APP)):
        p = Player(browser, name, size=(412, 860), touch=True, script=script)
        p.context.new_cdp_session(p.page).send(
            "Emulation.setSafeAreaInsetsOverride", {"insets": {"top": 58, "bottom": 24}}
        )
        if script:
            p.page.wait_for_selector("#acctBox #bStats")
        assert p.page.is_visible("#bStats") == bool(script), "stats are for logged-in players"
        assert p.page.is_visible("#bAccount") == bool(script)
        if script:
            p.page.click("#bAccount")
            assert p.page.is_visible("#bLogOut")
            assert p.page.locator(".modal .links > *").all_inner_texts() == ["Privacy policy", "Delete account"]
            p.page.click("[data-close]")
        assert p.page.is_visible("#acctBox #bLook") == bool(script) and p.page.is_visible("#bLook")
        code = p.host()
        tops[name] = p.page.locator("#codeBtn").bounding_box()["y"]
    # The app keeps the whole page below the status bar already
    assert tops == {"AVERAGE_JOE": 66, "AVERAGE_PETE": 8}

    p.page.click("#codeBtn")
    assert p.page.inner_text(".modal .link").endswith(f"?join={code}")
    link, qr = (p.page.locator(s).bounding_box() for s in (".modal .link", ".modal .qr svg"))
    assert qr["y"] >= link["y"] + link["height"] and qr["width"] == qr["height"] > 150
    p.page.click("[data-close]")

    p.page.click("#bMenu")
    p.page.click("#mScores")
    assert "Recent rounds" in p.page.inner_text(".modal")
    p.page.click("[data-close]")
    p.page.click("#bMenu")
    p.page.click("#mRules")
    assert "Mr Eleven" in p.page.inner_text(".modal")
    p.page.click("[data-close]")

    def shake_says():
        p.page.click("#bMenu")
        return p.page.inner_text("#mShake")

    # (Chrome has iPhones' requestPermission too, and doesn't grant it without a tap)
    p.page.evaluate(
        "() => dispatchEvent(new DeviceMotionEvent('devicemotion', { acceleration: { x: 0, y: 0, z: 0 } }))"
    )
    assert shake_says() == "Shake: on", "it's on without asking"
    p.page.click("#mShake")
    assert shake_says() == "Shake: off"
    p.page.click("#mShake")
    assert shake_says() == "Shake: on"


def test_website2_reporting_a_bug(browser: Browser):
    p = Player(browser, "AVERAGE_JOE", size=(412, 860), touch=True)
    code = p.host()
    uploads = []

    def upload(route):  # nothing is really saved, on stage or locally
        if route.request.method != "PUT":
            return route.fallback()
        uploads.append(route.request)
        refused = len(uploads) == 1
        route.fulfill(status=403 if refused else 200, headers={"Access-Control-Allow-Origin": "*"})

    p.page.route("**/*", upload)
    p.page.click("#bMenu")
    p.page.click("#mBug")
    p.page.fill("#bugText", "The dice <b>vanished</b>")
    p.page.wait_for_selector("#bugPic:not([hidden])")
    p.page.click("#bugForm button")
    p.page.wait_for_function("document.querySelector('#bugErr').textContent")
    assert p.page.input_value("#bugText") == "The dice <b>vanished</b>", "a failed send keeps what you typed"
    p.page.click("#bugForm button")
    p.page.wait_for_selector("#bugForm", state="detached")
    assert "Bug reported" in p.page.inner_text("#toasts")

    text = uploads[1].post_data
    report = json.loads(text)
    assert report["message"] == "The dice <b>vanished</b>"
    assert (report["player"], report["view"]["game"]["code"]) == (p.me(), code)
    assert p.page.evaluate("sessionStorage.getItem('dd2-session')") not in text, "session ids are secret"
    assert "gameState" in [e["message"]["action"] for e in report["log"] if e["kind"] == "received"]
    kind, _, picture = report["picture"].partition(",")
    assert kind == "data:image/jpeg;base64", "the whole page, not only the table"
    assert len(base64.b64decode(picture)) > 20_000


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


def logged_in(browser: Browser, name: str, account: str, size=(420, 860)):
    """A player logged in to the app as this account. The local server takes any name for one, and has given
    "everything" every achievement."""
    if not os.environ.get("DD_URL"):
        pytest.skip("only the local server takes a made-up login")
    script = APP.replace("token: {}", f"token: {{ idToken: '{account}' }}")
    return Player(browser, name, size=size, script=script)


def test_website2_a_browser_player_only_has_the_starters(browser: Browser):
    # Picked before looks were locked
    saved = """if (!localStorage.getItem('dd2-profile')) localStorage.setItem('dd2-profile',
        JSON.stringify({ name: 'JOE', skins: ['chrome', 'ivory'], mat: 'tide' }));"""
    joe = Player(browser, "AVERAGE_JOE", script=saved)
    pete = Player(browser, "AVERAGE_PETE")
    pete.join(joe.host())
    for p in (joe, pete):
        p.wait("d.view.game.players.length === 2")
        assert looks(p)["AVERAGE_JOE"] == ["ivory", "ivory", "classic", "classic"]

    joe.page.click("#bMenu")
    assert joe.page.inner_text("#mLook") == "Unlocks"
    assert joe.page.is_visible("#mLook .lk"), "a padlock: nothing can be earned here"
    joe.page.click("#mLook")
    joe.page.wait_for_selector("#lookGrid button")
    assert joe.page.locator("#lookGrid button:not(.locked)").count() == 1
    assert joe.page.locator("#lookGrid [data-pick=splash], #lookGrid [data-pick=ion]").count() == 0
    info, grid = (joe.page.locator(s) for s in ("#lookInfo", "#lookGrid"))
    top = grid.evaluate("(e) => e.offsetTop")
    joe.page.click("#lookGrid [data-pick=firingsquad]")
    assert "every one of you throws a perfect throw" in info.inner_text()
    assert "Log in on the app" in info.inner_text()
    assert info.evaluate("(e) => e.scrollHeight <= e.clientHeight"), "it fits in the room kept for it"
    joe.page.click("[data-tab=mat]")
    joe.page.click("#lookGrid [data-pick=gold]")
    assert "Become Mr Eleven 50 times" in info.inner_text()
    assert grid.evaluate("(e) => e.offsetTop") == top, "nothing moves"
    assert joe.page.get_attribute("#lookGrid [data-pick=classic]", "aria-pressed") == "true"


def test_website2_an_unlock_pops_up_once_the_dice_stop(browser: Browser):
    pool, joe = logged_in(browser, "POOL", "unlock-test"), Player(browser, "AVERAGE_JOE")
    joe.join(pool.host())
    pool.wait("d.view.game.players.length === 2")
    pool.page.evaluate("""() => {
        window.earned = [];
        new MutationObserver(() => {
            const text = document.querySelector('#toasts')?.innerText || '';
            if (text.includes('Achievement') && !window.earned.length)
                window.earned.push(text, window.__dd.table.isIdle());
        }).observe(document.body, { childList: true, subtree: true });
    }""")
    for n in (1, 2, 3):
        assert pool.dd("window.earned") == []
        joe.start_round()
        for p in (pool, joe):
            p.wait(f"d.view.game.roundId === {n}")
            p.roll_until_done()
        for p in (pool, joe):
            p.wait("d.view.game.roundFinished && d.table.isIdle()")
    pool.page.wait_for_function("window.earned.length")
    text, still = pool.dd("window.earned")
    assert "Achievement: Cannonball" in text and "Unlocked the Cannonball dice" in text
    assert still, "after you can see what did it"
    assert joe.page.locator("#toasts", has_text="Achievement").count() == 0, "only you're told"

    pool.wait("!document.querySelector('#ann')")
    pool.page.click("#bMenu")
    assert pool.page.locator("#mLook .lk").count() == 0
    pool.page.click("#mLook")
    pool.page.click("#lookGrid [data-pick=cannonball]")
    pool.page.click("#lookGrid [data-pick=abyss]")
    assert "3/10" in pool.page.inner_text("#lookInfo")
    assert pool.page.get_attribute("#lookGrid [data-pick=cannonball]", "aria-pressed") == "true", "abyss is locked"
    joe.wait("d.view.game.players.some((p) => p.skins[0] === 'cannonball')")


def test_website2_everyone_sees_the_dice_and_mat_you_pick(browser: Browser):
    joe = logged_in(browser, "AVERAGE_JOE", "everything")
    pete = logged_in(browser, "AVERAGE_PETE", "everything")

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


SEAT = "d.view.game.spectators.find((s) => s.id === d.me())"


def two_in_a_round(browser: Browser, first: str, second: str):
    a, b = Player(browser, first), Player(browser, second)
    b.join(a.host())
    a.wait("d.view.game.players.length === 2")
    a.start_round()
    for p in (a, b):
        p.wait("d.view.game.roundId === 1 && !d.view.game.roundFinished")
    return a, b


def test_website2_a_kicked_player_can_come_back(browser: Browser):
    joe, pete = two_in_a_round(browser, "AVERAGE_JOE", "AVERAGE_PETE")
    joe.roll_until_done()
    joe.page.click("#bMenu")
    joe.page.click("[data-kick]")
    assert joe.page.inner_text("[data-kick]") == "Sure?", "one tap doesn't kick anyone"
    joe.page.click("[data-kick]")

    joe.wait("d.view.game.roundFinished && d.view.game.players.length === 1")
    pete.wait(f"{SEAT}?.kicked")
    pete.page.get_by_text("You were kicked.").wait_for()
    pete.page.click("#bBack")
    joe.wait("d.view.game.spectators[0]?.returning")
    joe.start_round()
    pete.wait(f"d.view.game.roundId === 2 && !!{MINE}")


def test_website2_subbing_out_after_rolling_waits_for_the_next_round(browser: Browser):
    joe, pete = two_in_a_round(browser, "AVERAGE_JOE", "AVERAGE_PETE")
    joe.roll_until_done()
    joe.page.click("#bMenu")
    joe.page.click("#mSub")
    joe.wait(f"{MINE}.subbingOut")
    joe.page.click("#bMenu")
    assert joe.page.is_disabled("#mSub")
    joe.page.click("[data-close]")
    pete.roll_until_done()
    pete.start_round()
    joe.wait(f"d.view.game.roundId === 2 && !!{SEAT}")

    # Before rolling, it's straight away: and with nobody left to play, there's no next round to start
    pete.page.click("#bMenu")
    pete.page.click("#mSub")
    joe.wait("d.view.game.players.length === 0")
    pete.wait("d.view.game.players.length === 0 && document.querySelector('#bNew').hidden")
    joe.page.click("#bBack")
    pete.start_round()
    joe.wait(f"d.view.game.roundId === 3 && !!{MINE}")


def test_website2_the_mug_shows_until_the_drink_is_finished(browser: Browser):
    dual, joe = two_in_a_round(browser, "DUAL", "AVERAGE_JOE")
    assert dual.page.is_hidden("#bMug")
    dual.roll_until_done()
    joe.roll_until_done()
    tint = "d.table.zone(d.view.game.players.find((p) => p.name === 'DUAL').id).tintTo"
    dual.start_round()
    for p in (dual, joe):
        p.wait(f"d.view.game.roundId === 2 && {tint} === 1")
    assert joe.page.is_hidden("#bMug"), "it's not their drink"
    dual.page.click("#bMug")
    for p in (dual, joe):
        p.wait(f"{tint} === 0")
    dual.wait("document.querySelector('#bMug').hidden")


def test_website2_names_are_the_same_size_on_a_wide_screen(browser: Browser):
    host = Player(browser, "NICK", size=(1900, 1120))
    code = host.host()
    other = Player(browser, "ANGUS")
    other.join(code)
    host.page.wait_for_function("window.__dd.table.order.length === 2")
    mine, theirs = host.page.evaluate(
        "[...window.__dd.table.zones.values()].sort((a, b) => b.mine - a.mine)"
        ".map((z) => z.plate.geometry.parameters.height)"
    )
    assert mine == pytest.approx(theirs)


def test_website2_changing_your_name_mid_game(browser: Browser):
    joe, pete = two_in_a_round(browser, "AVERAGE_JOE", "AVERAGE_PETE")
    joe.page.click("#bMenu")
    joe.page.click("#mName")
    joe.page.fill("#newName", "Mr Eleven")
    joe.page.click("#nameForm button")
    assert "earn it" in joe.page.inner_text("#nameErr")
    joe.page.fill("#newName", "New Joe")
    joe.page.click("#nameForm button")
    joe.page.wait_for_selector("#nameForm", state="detached")
    for p in (joe, pete):
        p.wait("d.view.game.players.some((p) => p.name === 'New Joe')")
    joe.page.reload()
    joe.in_game()
    assert "New Joe" in [n for n, _, _ in joe.players()]


@pytest.mark.parametrize("players, size", [(2, (412, 860)), (4, (412, 860)), (2, (1100, 700))])
def test_website2_dice_bounce_where_you_see_an_edge(browser: Browser, players: int, size: tuple[int, int]):
    """Judged on the screen, with the dice drawn as high as they are. `mise run website2:film` shows it."""
    everyone = [Player(browser, "AVERAGE_GREG", size=size) for _ in range(players)]
    me = everyone[0]
    code = me.host()
    for p in everyone[1:]:
        p.join(code)
    me.wait(f"d.view.game.players.length === {players}")
    throw_paths.record(me.page)
    found = []
    for n, how in enumerate(("1", "1, { perfect: true }"), 1):
        me.start_round()
        for p in everyone:
            p.wait(f"d.view.game.roundId === {n} && d.canRoll()")
            p.dd(f"d.roll({how})")
        me.wait(f"window.throws.length === {n * players} && d.view.game.roundFinished && d.table.isIdle()")
        found = throw_paths.bounces(me.page)
        me.page.evaluate("() => document.querySelector('#ann')?.click()")
    assert len(found) >= 2 * players
    wrong = throw_paths.not_at_an_edge(found)
    assert not wrong, f"{len(wrong)} of {len(found)} bounces weren't at an edge"
    assert sum(b["kick"] for b in found) <= 1, "landing kicks are rare, or the edges are off"


def test_website2_dice_bounce_at_the_edges_on_a_big_screen(browser: Browser):
    """Its areas are other shapes than a phone's, and its pixels other sizes."""
    tv = BigScreen(browser)
    code = tv.start()
    everyone = [Player(browser, "AVERAGE_GREG") for _ in range(3)]
    for p in everyone:
        p.join(code)
    tv.wait("d.view.game.players.length === 3")
    throw_paths.record(tv.page)
    everyone[0].start_round()
    for p in everyone:
        p.wait("d.view.game.roundId === 1 && d.canRoll()")
        p.dd("d.roll(1)")
    tv.wait("window.throws.length === 3 && d.idle()")
    found = throw_paths.bounces(tv.page)
    assert len(found) >= 3
    assert not throw_paths.not_at_an_edge(found)
