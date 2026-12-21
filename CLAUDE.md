# Death Dice

Multiplayer drinking dice game. Rules are in README.md.

## Layout
- `server/` is the game backend, a Rust workspace. In AWS it runs as one Lambda binary behind every route of an API Gateway WebSocket, with DynamoDB.
  - `crates/game-core` has no AWS code. It holds the models, the rules (`rules.rs`), the services (`services/`), the store, notifier and publisher traits, the in-memory stores, and the `Router`.
  - The `Router` doesn't depend on the transport. `Request::{Websocket, SessionTimeout}` → `Router::handle` → a service function, then `Services::commit` writes one DynamoDB-style transaction and sends the messages that follow it.
  - `crates/game-aws` holds the DynamoDB store, the API Gateway notifier, the EventBridge publisher, and the `game-lambda` binary. That binary maps websocket and SQS events to `Request`.
  - `crates/game-local` is an axum server with in-memory stores. It serves `website/` and the websocket at `/ws`, and does the disconnect timeout with a sleep. It needs no AWS.
  - The DynamoDB item shapes (`models.rs`) and the JSON text of messages and events (`wire_json.rs`) are fixed. History, analytics, the clients and the items already stored all depend on them. `tests/recorded.rs` checks them against the data in `game-core/tests/fixtures/`.
- `lambda/history/` runs SQS → S3 history ETL. `lambda/analytics/` computes per-account stats with Athena and serves them through the `/statistics` API. After an environment rebuild the stats cache is empty: refill it with `mise run analytics:backfill <env>`.
- `flutter/` is the mobile client: Cognito login, admin and quest screens. It's built with Flutter 3.32.8 from mise. Dart 3 treats pubspec's `sdk: <3.0.0` as `<4.0.0`.
- `website/` is the original jQuery client, which terraform deploys to S3.
- Both clients speak the same websocket protocol. A protocol change has to be made in both.
- `terraform/environments/{stage,production}` each have a `*_permanent` stack (history bucket and Cognito) that must be applied first. It writes `permanent_values.json`, and the main stack reads that file.
  - The main stack generates `flutter/.env` and `website/js/terraform.js`. Don't hand-edit them.
  - State is kept in the S3 bucket `nicks-terraform-states`.

## Commands
Tools and tasks are defined in `.mise/config.toml`. mise isn't on Claude's shell PATH, so call it by its full path: `/home/nick/.local/bin/mise run <task>`. Run `mise tasks` to list them all.
- Every task is `<area>:<verb>` (areas `py`, `server`, `flutter`, `browser`, `tf`, `analytics`), and areas share verbs: `setup`, `test`, `lint` (`--fix`), `fmt`, `run`, `build`.
- `py:setup`: runs `uv sync`. Python deps are declared in `pyproject.toml`; add new ones with `uv add --dev`.
- `py:test`: Python unit tests (history). They are fast and offline. `tests/unit_tests/__init__.py` sets sys.path.
- `server:test`: cargo test. `server:lint`: clippy with `-D warnings` and a `cargo fmt` check.
- `server:run`: runs the game locally at http://localhost:8080 with rigged dice. `PORT`, `DISCONNECT_TIMEOUT` and `LATENCY_MS` are env vars.
- `server:build`: cross-builds the arm64 Lambda with cargo-lambda and zig, into `server/target/lambda/game-lambda/bootstrap`.
- `browser:test`: Playwright tests that run against the deployed stage site. `--local` runs them against a local server it starts itself, with 150 ms of added latency, because the tests race a backend that answers instantly.
- `py:lint` / `py:fmt`: ruff.
- `tf:plan <stage|production> [--permanent]` and `tf:apply`, same arguments. Both run `server:build` first.
- `tf:destroy <stage|production>`: destroys the main stack only. It has no `--permanent` option, by design.
- `flutter:get` / `flutter:run` / `flutter:test`.
- `.env` is loaded by mise and VS Code. It sets PYTHONPATH for the history and analytics code.

## Conventions
- Rust is formatted with `cargo fmt`.
- New behaviour = a service function in `game-core/src/services/`, a route in `Router::handle`, and a test.
- Rust scenario tests go in `game-core/tests/given_<state>.rs` as `when_<action>_...` functions, driven through the `Router` by the `World` harness in `tests/common/`.
- Internally `player.id` == session id, and `game.mr_eleven` stores a player id, not a nickname. Session ids are **secret**: clients only ever see `public_player_id(session_id)` (`models.rs`). Requests act on the session bound to the websocket connection (`Router::handle`), never on a `sessionId` in the body. `setSession` is the only exception.
- Nicknames in `SPECIAL_NAMES` (`rules.rs`) get rigged dice, only where `RIGGED_DICE_ENABLED=true` (stage and unit tests).

## Releases
- Flutter app: every push to `main` that touches `flutter/` ships to the Play internal track (`.github/workflows/flutter-release.yml`). Versions are automatic, so never bump `pubspec.yaml`. CI runs `flutter test` first, so keep it green. Production is a manual "Run workflow". CI reads `flutter/.env` from the SSM parameter that the production terraform writes.
- Never change the Android `applicationId` (`com.death_dice`). Play would treat it as a new app.

## Never without asking
`terraform apply`/`destroy`, anything that touches AWS, committing `.env` files, or creating branches or committing anything.
