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
- If Mr Eleven rolls an 11, Mr Eleven wins. Any other players that rolled an 11 in that turn, don't lose.
- When a player wins 3 turns in a row, they get a 4-sided dice (the death dice).
- The player with the death dice must always win, otherwise they lose the death dice.
- If the player with the death dice wins two turns in a row, they upgrade their death dice (incrementing through the DnD dice set)
- If two players tie with an 8, they are affected by quantam cockring hands, pulling their wrist down as far as it goes until they finish their drink.

# Setting up

Tools are pinned in `.mise/config.toml`.

```
mise install
mise run py:setup       # uv sync
mise run browser:setup  # Playwright Chromium, only needed for browser tests
```

Deploying (the `_permanent` stack holds the history bucket and Cognito, apply it first):

```
mise run tf:apply stage --permanent
mise run tf:apply stage
```

Destroying:

```
mise run tf:destroy stage
```

Run `mise tasks` for everything else.

# Developing locally

To test locally, I use VSCode with extensions `Playwright Test`, `Live Server`, `Terraform`, `Python` and `rust-analyzer`.

```
mise run server:run            # run the game locally at http://localhost:8080
mise run server:test           # Rust tests, offline
mise run py:test               # Python unit tests, offline
mise run browser:test          # Playwright against the deployed stage site
mise run browser:test --local  # Playwright against a local server
mise run server:lint / py:lint / flutter:lint
mise run flutter:run
```

# Architecture

![Architecture](architecture.png)

# Files

- `server` contains the game backend (Rust): the game Lambda and a local server
- `lambda` contains the history and analytics Lambda functions
- `website` contains the website html, css, javascript and images
- `terraform` contains infrastructure as code
- `tests` contains the Python unit tests and the Playwright browser tests

# Profiling

Running in VSCode will dump a `profile.prof` file. View it with `mise run py:profile`.

# TODO

- steal with single dice
- order gamestate by join datetime
- clean up logging
- some browser tests have delays
- flames for death dice
- mr eleven first to roll, not first in list
- Airhorn people that take too long
- 4 4 1 1 should be death dice
- death dice upgrade on 3 wins with two players

# TODO analytics

- consistent analytics gateway ID
- get, not post

# Stats

- extracting 161 records (2370ms, 67/128 MB)
- extracting 209 records (2507ms, 73/128 MB)
- extracting 193 records (2601ms, 73/128 MB)
- extracting 317 records (4596ms, 82/128 MB)

- transforming 0 messages (98ms, 240/512 MB, -)
- transforming 104 messages (1510ms, 240/512 MB, 12.7KB)
- transforming 975 messages (3964ms, 245/512 MB, 27.4KB)
- transforming 1322 messages (6256ms, 255/512 MB, 54.3KB)
