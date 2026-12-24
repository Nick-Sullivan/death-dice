Written by Nick Sullivan.

# Death Dice

Each `game` has one or more `players`. Each player does a `roll`, which could warrant further `rolls`, until they finish their `turn`. Once all players finish their `turn`, results are calculated, and it all repeats.

Rules:

- Every player rolls two 6-sided dice.
- A players score is the sum of all their dice.
- The player with the highest score wins, everyone else takes a sip of their drink.
- If players roll `doubles`, two dice with the same value, they get to roll again.
- If players keep rolling the same value, they get to keep rolling, according to the following:
  - Two 1's: Your score is 0. Roll again - if it's 1, 2, or 3, finish your drink.
  - Four 2's: Hold one drink in each hand until your drink is finished. All drinking from one must be done to the other.
  - Three 3's: Stop playing, go have a shower (take your drink).
  - Four 4's: Put your head on the table until your drink is finished.
  - Five 5's: Buy something from Wish.com, and give it to Mr Eleven.
  - Six 6's: Stop playing, jump into the nearest body of water you can find.
- If a player has a final score of 11, they are known as Mr Eleven. They have always, and will always be known as Mr Eleven.
- If Mr Eleven rolls an 11, Mr Eleven wins. Any other players that rolled an 11 in that turn don't lose (no win, no drink), even if someone rolled higher.
- When a player wins 3 turns in a row, they get a 4-sided dice (the death dice).
- The player with the death dice must always win, otherwise they lose the death dice.
- If the player with the death dice wins two turns in a row, they upgrade their death dice (incrementing through the DnD dice set)
- If two or more players end on 8 (whether or not 8 is the top score), they are affected by quantam cockring hands, pulling their wrist down as far as it goes until they finish their drink.
- If you're sent to the shower or told to finish your drink, you sit out from the next round. Tap **I'm Back Baby** to play again from the round after.

# Developing locally

Everything runs on your machine: the server with in-memory stores, both websites, and the app. No AWS needed, except for the app's login and stats (below). Tools are pinned in `.mise/config.toml`; run `mise tasks` for the full list.

Setting up, once:

```
mise install
mise run py:setup       # Python deps (uv sync)
mise run browser:setup  # Playwright Chromium and Firefox, only for browser tests
```

Playing:

```
mise run server:run              # game server
                                 #   http://localhost:8080             original website
                                 #   http://localhost:8080/deathdice/  website2 (pixel art)
mise run flutter:install --local # the app on your phone or emulator (Windows adb), showing that server's website2
```

- The app is website2 in a WebView, logged in: native login screens, then the page, which gets your ID token from the app so games count towards your stats. Website changes reach the app without an app release.
- `flutter:install --local` loads `http://127.0.0.1:8080/deathdice/` and runs `adb reverse`, so the phone reaches the server over the adb link. Login and stats use stage. The local server trusts any login.
- `PORT`, `DISCONNECT_TIMEOUT` and `LATENCY_MS` change the server; `ADB` and `ANDROID_SERIAL` (or `--device`) choose the adb and the device.
- It installs "Death Dice (dev)" (`com.death_dice.dev`), a separate app next to the Play build. It never plays on production: stage, or with `--local` your laptop's game with stage logins.

Testing (all offline unless noted):

```
mise run server:test             # Rust
mise run py:test                 # history and analytics
mise run website2:test           # website2 (node --test)
mise run flutter:test
mise run browser:test --local    # Playwright against a local server it starts
mise run server:lint / py:lint / flutter:lint
```
# Promoting to stage

Stage is a full copy of production, deployed from your machine with your AWS credentials:

```
mise run tf:apply stage --permanent   # once: history bucket and Cognito (never destroyed)
mise run tf:apply stage               # server, websites, analytics
```

- `tf:apply` builds the arm64 game Lambda first, then shows the plan and asks before applying.
- The game, at `https://100percentofthetimehotspaghetti.com/deathdice-stage/`, and the original website both talk to stage.
- No app build needed: the apply uploads stage's `js/app-config.json`, and any app build can switch to stage from the lobby's Server choice. Only accounts in the production pool's `developers` group see it (add people in the Cognito console). Stage has its own accounts, so the first switch shows stage's login screen; **Back to production** is always there.
- Check it with `mise run browser:test` (Playwright against stage). Rigged nicknames work on stage only.
- `mise run tf:destroy stage` removes the main stack when you're done; the `_permanent` stack stays.

# Promoting to production

Push to `main`. `.github/workflows/deploy-production.yml` runs the Rust, Python and website2 tests, then `mise run tf:apply production --yes`, for any change under `server/`, `lambda/`, `website/`, `website2/` or `terraform/`. In the same run, Flutter changes then ship to the Play internal track, after the backend; That one build plays on production, or on stage for developers. Test it from the internal track, then promote that same build to production in the Play Console. CI never ships to Play production. See `docs/deployment-rules.md`.

- The workflow signs in to AWS with GitHub OIDC as the `DeathDiceGithubDeploy` role, which only `main` can assume. It's defined in `production_permanent`, so that stack is still applied by hand: `mise run tf:apply production --permanent`.
- One-time setup: apply `production_permanent`, then set the repo variable `AWS_DEPLOY_ROLE_ARN` to its `github_deploy_role_arn` output.
- `mise run tf:plan production` shows what the next push will change.

# Architecture

![Architecture](architecture.png)

# Files

- `server` contains the game backend (Rust): the game Lambda and a local server
- `lambda` contains the history and analytics Lambda functions
- `website` contains the original website html, css, javascript and images
- `website2` contains the pixel-art website (plain ES modules, no build step)
- `flutter` contains the Android app (login, then website2 in a WebView)
- `terraform` contains infrastructure as code
- `tests` contains the Python unit tests and the Playwright browser tests
