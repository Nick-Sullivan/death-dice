<!-- golden:start -->
@~/wslprojects/golden-rules/rules/core.md
@~/wslprojects/golden-rules/rules/ui.md
@~/wslprojects/golden-rules/rules/flutter.md
@~/wslprojects/golden-rules/rules/terraform.md
<!-- golden:end -->

# Death Dice

Multiplayer drinking dice game. Rules are in README.md.

The move to angus's UI and server physics runs in batches, listed in `docs/angus-migration/roadmap.md`. Plan one batch at a time, end it with steps Nick can test, and don't start the next until they confirm.

## Layout
- `server/` is the game backend, a Rust workspace. In AWS it runs as one Lambda function (`<prefix>-Game`) behind every route of an API Gateway WebSocket and the disconnect-timeout SQS queue, with DynamoDB.
  - `crates/game-core` has no AWS code. It holds the models, the rules (`rules.rs`), the services (`services/`), the store, notifier and publisher traits, the in-memory stores, and the `Router`.
  - The `Router` doesn't depend on the transport. `Request::{Websocket, SessionTimeout}` → `Router::handle` → a service function, then `Services::commit` writes one DynamoDB-style transaction and sends the messages that follow it.
  - `crates/game-aws` holds the DynamoDB store, the API Gateway notifier, the EventBridge publisher, and the `game-lambda` binary. That binary maps websocket and SQS events to `Request`.
  - `Router::handle` logs one JSON line per request: `route`, `status`, `cold`, `total_ms`, `store_ms`, `store_calls`, `notify_ms`, `recipients`, `retries` and `player` (`timing.rs`). Logs Insights queries those fields directly. The baseline from before batch 2 is in `docs/angus-migration/timings.md`.
  - Every write sets `expires_at` a day ahead (`Transaction` in `store.rs`), and DynamoDB's TTL deletes abandoned items. So a session can point at a game that no longer exists, or at a code a newer game reuses. Treat both as "not in a game", never as an error (`game_with` in `services/game_state.rs`).
  - `crates/game-physics` simulates dice throws with Rapier, with no AWS or async code. `rollDice` runs one throw per roll, in that player's fixed-size tray (`TRAY_W`×`TRAY_D` in `sim.rs`, which must match `website2/js/lib/tray.js`). It sends the recorded frames to every phone and stores where the dice rest on the player (`rest`). Shapes and face order are ported from `website2/js/lib/dicegeo.js`, and `tests/physics.rs` checks them against `tests/fixtures/shapes.json` (dumped from the JS) because the browser paints labels by face index. `cargo run -p game-physics --release --example stats` prints how throws come out, for tuning.
  - `crates/game-local` is an axum server with in-memory stores. It serves `website/` at `/`, `website2/` at `/deathdice/` (with the trailing slash), and the websocket at `/ws`, and does the disconnect timeout with a sleep. It needs no AWS.
  - The DynamoDB item shapes (`models.rs`) and the JSON text of messages and events (`wire_json.rs`) are fixed. History, analytics, the clients and the items already stored all depend on them. `tests/recorded.rs` checks them against the data in `game-core/tests/fixtures/`. A new field on a game or session also has to get through the history Lambda: add it to `tests/every_field.rs`, then run `mise run server:fixtures`, `py:test` and `server:test`.
- `lambda/history/` runs SQS → S3 history ETL. That history is the truth for stats.
- Stats: each account's counters are a `total` from history plus the rounds it has finished since, both in the `<prefix>Stats` table (`game-aws/src/stats.rs`).
  - **`game-core/src/progress/` does all the counting**, live and from history. `facts.rs` turns a finished round into one fact per account, and `count.rs` counts facts. Never count anywhere else.
  - The game saves the facts in the same transaction as the round (`put_game_and_round`). `crates/history-replay` adds each new day of history to the totals nightly, stopping two days ago. A total's `latest_processed_date` is the last day it includes, and live rounds up to it are skipped.
  - `mise run analytics:backfill <env> [--dry-run]` counts all of history again. Run it after an environment rebuild (the nightly job does nothing until it has run once), or for a new counter that needs past games. A counter can only use what the game item records.
  - Rounds with fewer than 2 players count for nothing.
  - Deleting an account (`docs/handling-deletion-requests.md`): the app's `deleteAccount {idToken}` only files a request in the `Stats` table, under `#delete`. A daily Lambda (`<prefix>-DeleteAccounts`, `lambda/history/layer/python/account_deletion.py`) deletes the login and stats and blanks the name and account ID in the history files, then repeats for a week to catch late games. If you store an account ID or nickname anywhere new, add it there, and update `docs/privacy-policy.md` and the data safety answers in `store/listing.md`.
  - Achievements (`progress/achievements.rs`) are worked out from the counters each time and never stored. Each one unlocks a skin or a mat, and `tests/achievements.rs` checks the list against `by` in website2's `dice3d.js` and `mats.js`. When a finished round earns one, `Services::commit` sends `unlocked` to that player's phone, after everyone has the round.
  - website2 asks for its counts and achievements over the websocket (`getProgress`, which replies `{counts, achievements, loggedIn}`). `/statistics` (`lambda/analytics/`) is only for apps older than website2: it returns the `total`, for the account in the Cognito ID token.
  - Athena is only for querying the history by hand (`terraform/modules/analytics_process`). Nothing in the game uses it.
- `flutter/` is the Android app: website2, logged in. It has native Cognito screens (log in, sign up, forgot password) in website2's style (`lib/app/theme.dart`), then shows the hosted website2 full screen in a WebView (`lib/game/game_page.dart`). It's built with Flutter 3.32.8 from mise.
  - One build plays on either server (`lib/config/server.dart`: each server's site URL). It reads the server's settings (analytics URL, Cognito pool and client) from that site's `js/app-config.json`, which terraform uploads, and keeps the last good copy. So rebuilding stage never needs an app build.
  - In the Play build, accounts in the production pool's `developers` group (`production_permanent`) get a Server choice in the lobby. The dev app only has stage. Each server has its own Cognito pool, saved login and `LocalStore` keys (production's unprefixed, as before). A switch rebuilds the app's services (`lib/app/server_host.dart`).
  - The page and the app talk over a JavaScript channel, `DeathDiceApp` (`website2/js/app.js` ↔ `lib/game/app_bridge.dart`): `hello` (email, plus `servers` for developers), `token` (a fresh ID token, which website2 sends with every `setNickname` and `getProgress`), `stats` (`/statistics`, which website2 no longer asks for), `wake`, `logout` and `server` (switch). In a browser there's no channel, so website2 plays anonymously.
  - The app keeps the page clear of the phone's system bars (`SafeArea`), but some WebViews report those bars to the page as well. So website2 uses `--sat` and `--sab` (0 in the app) instead of `env(safe-area-inset-*)`.
  - The WebView only navigates within the site's origin, because the page holds the ID token. Other links open in the browser.
  - Website changes reach the app without an app release. A change to the bridge needs both sides, and old app builds keep running, so keep it backward compatible.
- `website/` is the original jQuery client, which terraform deploys to S3.
- `website2/` is the pixel-art client, a plain ES-module site with no build step, built fresh on angus's look and 3D dice.
  - `js/net.js` holds the websocket. `js/game.js` turns each `gameState` into the events the table plays (`newRound`, `roll`, `state`, `roundEnd`); it has no DOM or network code, so `test/game.test.mjs` runs it in Node. `js/main.js` wires the page together, `js/ui/` holds the overlays, panels, labels, lobby and roll button, and `js/lib/` and `vendor/` are angus's rendering code, copied with only the import paths changed.
  - The server decides every die and simulates every throw. Each phone plays the server's frames back (`table.js` `pump`), with the positions in each player's tray spread to fill their area (`fitTray` and `spread` in `tray.js`: the dice keep their shape, and the tray's walls land on the area's edges), so every screen shows the same throw and the same resting dice. A local cannon.js throw (`dicegeo.js`) is only a fallback for a state with no `throw` or `rest`.
  - The table is drawn at an angle (`ELEV`, in both `table.js` and `sim.rs`), so a die in the air appears further up the screen than it is. The simulated near and far walls lean to match, and throws stay under `MAX_Y`, so every bounce is seen at an edge. After changing how dice move or are drawn, run `every_bounce_is_seen_at_an_edge` (Rust) and `test_website2_dice_bounce_where_you_see_an_edge` (browser), **and look at the pictures** from `mise run website2:film [folder]`. Then film a real roll on the phone (`test-on-phone` skill) and look at it before calling it fixed. Those tests measure against the edge that's drawn; never give them an exception for one that isn't.
  - Report bug (in the menu): `js/log.js` keeps the last messages and errors in memory, `js/ui/picture.js` draws the page, and `js/bugs.js` uploads both to the private `<prefix-lower>-bug-reports` bucket with a URL from the `reportBug` route. The `bug-reports` skill downloads and explains them. Anything secret added to the protocol must be hidden in `redact` (`log.js`).
  - `window.__dd` is the browser tests' hook.
  - Both environments upload it to `100percentofthetimehotspaghetti.com`: production at `/deathdice/`, stage at `/deathdice-stage/` (`module "hot_spaghetti_deathdice_page"`). `/dd/` there is a hand-made copy that nothing manages.
- `angus/` is the original phone-hosted (PeerJS) pixel-art game. It is git-ignored reference material, an input to website2's design: read it, don't edit or deploy it.
- Both clients, `website/` and `website2/` (the app included, since it shows website2), speak the same websocket protocol. A protocol change has to be made in each. Additive fields are safe. For website2, `gameState` carries `rolls` (dice grouped by throw), `round.id`, each player's `rest` (base64 int16 poses, `game-physics/src/codec.rs`) and, after a roll, `throw` (frames, slots and hits). `rollDice` takes optional `{intensity, perfect, aim}`. The older clients ignore all of these.
  - Looks (dice skins and mats): `setNickname` takes optional `{skins: [id, id], mat}`, and `setLook` changes them mid-game. They're kept as `look` on the session, player and spectator items, and sent as `skins` and `mat` on each player in `gameState`. The list of them is website2's (`dice3d.js`, `mats.js`), and unknown ids draw as the default. `services/unlocks.rs` swaps a look the account hasn't unlocked for the starter (Ivory, Classic Felt), so anonymous players only get the starters. The reply to `setNickname` carries the look you ended up with. On the local server, the account `everything` has every achievement.
  - Benching (a house rule) reuses spectators: at `newRound`, a player whose outcome was `SHOWER` or `FINISH_DRINK` becomes a spectator with `benched` set (unless that would leave nobody playing). `imBack` marks a spectator `returning`, and the next `newRound` seats them again. Both fields are optional on the spectator item and in `gameState`. The old site sees benched players as ordinary spectators.
  - Big screen: a TV or laptop joins with `screen: true` on `createGame` or `joinGame`. It's a spectator with `screen` set, called "Big screen", and never becomes a player. It keeps a game open with nobody else in it. website2 takes it out of `spectators` (`game.bigScreen`, `game.isScreen`) and draws the side panel in `js/ui/big-screen.js`.
    - While there is one, a player's phone draws only their own area (`shownIds` in `game.js`). Anything that touches the table has to check `table.order`, because asking the table about an id it isn't showing creates an area for it.
    - A phone still waits out the throws it doesn't draw (`throwAway` in `main.js`), so it never gives away a result before the big screen's dice stop. Use `idle()` and `rolling(pid)` there, not the table's own.
  - Player management: `kick {playerId}` (public id; anyone in the game can) makes that player a spectator with `kicked` set. `subOut` makes you a spectator at once, or at the next `newRound` if you've rolled this round (`subbingOut` on the player until then). `imBack` undoes both. `newRound` does nothing if nobody would be playing. `setNickname` also renames you in the game you're in.
  - A `DUAL_WIELD`, `HEAD_ON_TABLE` or `COCKRING_HANDS` result sets `drink` on the player, which colours their area across rounds until they send `drank` (the mug) or leave the table.
- `terraform/environments/{stage,production}` each have a `*_permanent` stack (history bucket and Cognito) that must be applied first. It writes `permanent_values.json`, and the main stack reads that file.
  - The main stack generates `website/js/terraform.js` and uploads website2's `js/terraform.js` and `js/app-config.json`. Don't hand-edit them.
  - State is kept in the S3 bucket `nicks-terraform-states`.

## Commands
Tools and tasks are defined in `.mise/config.toml`. Run `mise tasks` to list them all.
- Every task is `<area>:<verb>` (areas `py`, `server`, `website2`, `flutter`, `browser`, `tf`, `analytics`), and areas share verbs: `setup`, `test`, `lint` (`--fix`), `fmt`, `run`, `build`. The exception is `push-to-phone`, which has the same name in every app (F10).
- `py:setup`: runs `uv sync`. Python deps are declared in `pyproject.toml`; add new ones with `uv add --dev`.
- `py:test`: Python unit tests (history and analytics). They are fast and offline. `tests/unit_tests/__init__.py` sets sys.path.
- `server:test`: cargo test. `server:lint`: clippy with `-D warnings` and a `cargo fmt` check.
- `server:run`: runs the game locally at http://localhost:8080 with rigged dice. `PORT`, `DISCONNECT_TIMEOUT` and `LATENCY_MS` are env vars.
- `server:build`: cross-builds the two arm64 Lambdas (`game-lambda` and `history-replay`) with cargo-lambda and zig, into `server/target/lambda/<name>/bootstrap`.
- `website2:test`: website2's unit tests (`node --test`, offline).
- `browser:test`: Playwright tests (Chromium, plus Firefox for one test; `browser:setup` installs both) that run against the deployed stage site. `--local` runs them against a local server it starts itself, with 150 ms of added latency, because the tests race a backend that answers instantly. `test_website2.py` plays website2 at `/deathdice-stage/` (locally `/deathdice/`).
- `py:lint` / `py:fmt`: ruff.
- `tf:plan <stage|production> [--permanent]` and `tf:apply`, same arguments (`tf:apply` also takes `--yes`, which only the production deploy workflow uses). Both run `server:build` first.
- `tf:destroy <stage|production>`: destroys the main stack only. It has no `--permanent` option, by design.
- `flutter:get` / `flutter:run` / `flutter:test`. The app is Android-only now (webview_flutter has no Linux desktop).
- `push-to-phone [--local] [--device <serial>]`: builds the dev app (`com.death_dice.dev`, stage only) and installs it through Windows `adb.exe` (`ADB` env var), next to the Play build. `--local` sets `--dart-define=WEBSITE_URL` (read in `app_config.dart`) to the local server's website2 and runs `adb reverse`; login and stats still use stage. Debug builds allow plain http for that.
- `flutter:build [--build-number] [--build-name]`: the release app bundle, as CI builds it.
- `.env` is loaded by mise and VS Code. It sets PYTHONPATH for the history and analytics code.

## Conventions
- Rust is formatted with `cargo fmt`.
- Many files use CRLF line endings (most of `terraform/`, `website/js/`, `lambda/`, some docs). Keep them: a script that rewrites a file in text mode turns it into LF, and git then shows the whole file as changed. After editing, `git diff --stat` should show only the lines you meant to change.
- Terraform renames of anything with a unique name in AWS (API Gateway route keys, for example) can fail with a 409, because the create can run before the delete. `game_api_gateway_integration/main.tf` shows the `moved` blocks that avoid it.
- New behaviour = a service function in `game-core/src/services/`, a route in `Router::handle` (and in `ROUTES` in `router.rs` and `routes` in `terraform/modules/game_lambdas/main.tf`: API Gateway drops an action it has no route for, and only `tests/routes.rs` notices locally), and a test.
- Rust scenario tests go in `game-core/tests/given_<state>.rs` as `when_<action>_...` functions, driven through the `Router` by the `World` harness in `tests/common/`.
- Internally `player.id` == session id, and `game.mr_eleven` stores a player id, not a nickname. Session ids are **secret**: clients only ever see `public_player_id(session_id)` (`models.rs`). Requests act on the session bound to the websocket connection (`Router::handle`), never on a `sessionId` in the body. `setSession` is the only exception.
- A player's account comes only from the Cognito ID token sent with `setNickname` (`idToken`); the account is its `sub`. A bare `accountId` is ignored, and without a valid token the player is anonymous. `game-aws/src/account.rs` checks the token against the pool's keys, which terraform fetches at deploy time (`COGNITO_JWKS`). The local server takes any `idToken` as the account's name.
- Nicknames in `SPECIAL_NAMES` (`rules.rs`) get rigged dice, only where `RIGGED_DICE_ENABLED=true` (stage and unit tests).

## Releases
The rules are in `docs/deployment-rules.md`.

One workflow, `.github/workflows/deploy-production.yml`, deploys whatever a push to `main` touched: the backend and the app build run side by side, and the upload to Play waits for the backend (and doesn't happen if it failed).
- Backend, websites and infrastructure: every push to `main` that touches `server/`, `lambda/`, `website/`, `website2/` or `terraform/` runs the tests and then `tf:apply production --yes` (`.github/workflows/deploy-production.yml`), as the `DeathDiceGithubDeploy` role from `production_permanent` (repo variable `AWS_DEPLOY_ROLE_ARN`). So a commit to `main` there is a production deploy. Stage is only ever deployed by hand.
- Flutter app: every push to `main` that touches `flutter/` ships to the Play internal track (the workflow's `app` job builds it and `play` uploads it; versionCode is 2000 + its run number). Versions are automatic, so never bump `pubspec.yaml`. CI runs the same mise tasks as you (`flutter:lint`, `flutter:test`, `flutter:build`), so keep them green. Play production is a promotion of that internal build in the Play Console, never CI. A manual "Run workflow" redoes the backend and/or the internal build. The build needs no AWS. The SSM parameter `/DeathDice/Production/FlutterEnv` and the `GithubFlutterRelease` role are left over from builds that bundled a `.env`.
- The Android `applicationId` is `com.death_dice`. Debug builds are a separate app, `com.death_dice.dev` ("dbg: Death Dice"), that only plays on stage (`Server.forBuild`).
- To stop supporting old apps, raise `minVersionCode` in `app_config` (both environments' `main.tf`): older builds then show "Time to update".

## Never without asking
Anything that touches AWS, or committing `.env` files.
