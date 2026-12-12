# Death Dice

Multiplayer drinking dice game. Rules are in README.md.

## Layout
- `lambda/game/` is the game backend, made of Python Lambdas behind an API Gateway WebSocket with DynamoDB.
  - Code flow: `handler/handler.py` → `layer/python/api/` → `mediator.py` (mediatr + opyoid DI) → `domain_services/command_handlers/`.
  - `infrastructure/{cloud,local}` hold two implementations of the store interfaces. `IS_LOCAL=True` selects the in-memory ones, which is what the tests use.
  - Game rules live in `command_handlers/game_engine/`.
- `lambda/history/` runs SQS → S3 history ETL. `lambda/analytics/` computes per-account stats with Athena and serves them through the `/statistics` API. After an environment rebuild the stats cache is empty: refill it with `mise run analytics:backfill <env>`.
- `flutter/` is the mobile client: Cognito login, admin and quest screens. It's built with Flutter 3.32.8 from mise. Dart 3 treats pubspec's `sdk: <3.0.0` as `<4.0.0`.
- `website/` is the original jQuery client, which terraform deploys to S3.
- Both clients speak the same websocket protocol. A protocol change has to be made in both.
- `terraform/environments/{stage,production}` each have a `*_permanent` stack (history bucket and Cognito) that must be applied first. It writes `permanent_values.json`, and the main stack reads that file.
  - The main stack generates `flutter/.env` and `website/js/terraform.js`. Don't hand-edit them.
  - State is kept in the S3 bucket `nicks-terraform-states`.

## Commands
Tools and tasks are defined in `.mise/config.toml`. mise isn't on Claude's shell PATH, so call it by its full path: `/home/nick/.local/bin/mise run <task>`. Run `mise tasks` to list them all.
- `setup`: runs `uv sync` and installs Lambda libs into `lambda/game/libs/python`. Python deps are declared in `pyproject.toml`; add new ones with `uv add --dev`.
- `test`: unit tests. They are fast and offline. `tests/unit_tests/__init__.py` sets sys.path and IS_LOCAL.
- `test:browser`: Playwright tests that run against the deployed stage site.
- `lint` / `fmt`: ruff.
- `tf:plan <stage|production> [--permanent]` and `tf:apply`, same arguments. Both reinstall the Lambda libs first.
- `tf:destroy <stage|production>`: destroys the main stack only. It has no `--permanent` option, by design.
- `flutter:get` / `flutter:run` / `flutter:test`.
- `.env` is loaded by mise and VS Code. It sets PYTHONPATH and the stage AWS names used by local scripts.

## Conventions
- Game lambda code uses 2-space indents in models and 4-space indents elsewhere. Match the file you're editing.
- New behaviour = a new Command in `domain_models/commands.py`, a Handler, and registration in `mediator.py` (the handler list).
- Tests follow `given_<state>/test_when_<action>.py`.
- Internally `player.id` == session id, and `game.mr_eleven` stores a player id, not a nickname. Session ids are **secret**: clients only ever see `public_player_id(session_id)` (`domain_models/session.py`). Requests act on the session bound to the websocket connection (`api/session.py`), never on a `sessionId` in the body. `setSession` is the only exception.
- Nicknames in `DecideDiceValuesHandler.SPECIAL_NAMES` get rigged dice, only where `RIGGED_DICE_ENABLED=true` (stage and unit tests).

## Releases
- Flutter app: every push to `main` that touches `flutter/` ships to the Play internal track (`.github/workflows/flutter-release.yml`). Versions are automatic, so never bump `pubspec.yaml`. CI runs `flutter test` first, so keep it green. Production is a manual "Run workflow". CI reads `flutter/.env` from the SSM parameter that the production terraform writes.
- Never change the Android `applicationId` (`com.death_dice`). Play would treat it as a new app.

## Never without asking
`terraform apply`/`destroy`, anything that touches AWS, committing `.env` files, or creating branches or committing anything.
