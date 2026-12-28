# Game backend timings

Every game request logs one JSON line (`"message": "request"`) with its route, `cold`, `total_ms`, `store_ms` and `store_calls` (DynamoDB), `notify_ms` and `recipients` (posting to clients), and `retries`. These tables are Logs Insights summaries of those lines.

**How each measurement is taken:** right after a deploy (every container cold), run `mise run browser:test` twice against stage: the first run is mostly cold starts, the second mostly warm. The suite has 22 tests in parallel, with 1–6 people per game.

## Baseline: batch 1 (2026-12-21)

14 Lambda functions (one per route), 128 MB, sessions read one by one to find connection ids, posts sent one after another.

- Cold requests are ~0.9 s. The Rust runtime starts in ~95 ms; almost all the rest (~810 ms) is the **first DynamoDB call**, which opens a new TLS connection on 128 MB's small CPU share.
- 118 of 692 invocations (17%) were cold starts: each of the 14 functions warms up separately, and parallel tests need several warm containers per function.
- Warm requests: p50 39 ms, p95 186 ms. `$disconnect` and `joinGame` are slowest, because they read one session per player and post to each in turn.

### All requests, by cold/warm (ms)

| cold | n | p50 | p95 | max | db_ms | send_ms |
|---|---|---|---|---|---|---|
| 1 | 119 | 902.9 | 996.8 | 1146.6 | 807.2 | 57.5 |
| 0 | 580 | 39.4 | 186.1 | 449 | 32.2 | 23.2 |

### Warm requests by route (ms)

| route | n | p50 | p95 | max | db_calls | db_ms | msgs | send_ms |
|---|---|---|---|---|---|---|---|---|
| rollDice | 126 | 46.9 | 188.7 | 261.5 | 6.9 | 35.5 | 2.9 | 32.1 |
| $disconnect | 74 | 83 | 370.3 | 449 | 10.5 | 62.2 | 3.7 | 44.6 |
| sessionTimeout | 70 | 37.5 | 146.1 | 207.7 | 5.6 | 30.8 | 2.4 | 23.7 |
| $connect | 70 | 14.7 | 19.7 | 39.4 | 1 | 15.4 | 0 | 0 |
| setNickname | 65 | 26.9 | 53.3 | 69.1 | 3 | 19.4 | 1 | 10.6 |
| getSession | 65 | 27.6 | 57.3 | 61 | 3 | 21.7 | 1 | 9.9 |
| newRound | 43 | 37.6 | 71.8 | 174.6 | 5.9 | 25.9 | 1.9 | 18.4 |
| joinGame | 30 | 76 | 185.3 | 186.7 | 8.5 | 39.7 | 5.5 | 54.4 |
| createGame | 24 | 68.4 | 153.4 | 163.1 | 5 | 42.1 | 2 | 19.5 |
| startSpectating | 4 | 35.2 | 75.5 | 75.5 | 5.5 | 30.6 | 1.5 | 17.2 |
| stopSpectating | 2 | 33.7 | 68.6 | 68.6 | 5 | 39.5 | 1 | 11.6 |
| setSession | 1 | 87.1 | 87.1 | 87.1 | 6 | 58.8 | 3 | 28.2 |

### Cold requests by route (ms)

| route | n | p50 | max |
|---|---|---|---|
| createGame | 20 | 959.7 | 1031.3 |
| setNickname | 17 | 791.9 | 921.2 |
| getSession | 17 | 907.8 | 914.6 |
| $connect | 14 | 822.4 | 862.3 |
| rollDice | 12 | 916.1 | 942 |
| $disconnect | 10 | 918.9 | 1146.6 |
| newRound | 9 | 924.7 | 934.1 |
| joinGame | 8 | 819.6 | 960.1 |
| sessionTimeout | 6 | 932.8 | 979.9 |
| stopSpectating | 2 | 922.5 | 938.3 |
| startSpectating | 2 | 934.6 | 936.2 |
| setSession | 1 | 959.1 | 959.1 |

### Lambda platform

| invocations | cold_starts | init_avg_ms | max_memory_mb |
|---|---|---|---|
| 692 | 118 | 93.8 | 29 |

### Retries

(none)

### Non-200

(none)

## Batch 2 (2026-12-21)

One function for every route, 1024 MB, connection ids read from the game item, posts sent in parallel, no table scan on `createGame`. Same method: the two runs right after the apply, 20:53–20:56 Adelaide (query window 20:53–20:57:30, to include the session timeouts a minute later). The query is `.claude/skills/verify-stage/scripts/timings.py`.

| | Batch 1 | Batch 2 |
|---|---|---|
| Cold starts | 118 of 692 (17%) | 18 of 700 (2.6%), all `$connect` |
| Cold request p50 | 903 ms | 107 ms |
| Warm p50 / p95 / max | 39 / 186 / 449 ms | 31 / 74 / 282 ms |
| `rollDice` warm p95 | 189 ms | 40 ms |
| `rollDice` store calls | 6.9 (grows with players) | 4 (fixed) |
| `joinGame` warm p95 | 185 ms | 63 ms |
| `$disconnect` warm p95 | 370 ms | 223 ms |

- Cold starts are rare and cheap. One function warms once for every route, and 1024 MB gives the first DynamoDB TLS handshake a full CPU, so ~810 ms became ~10 ms.
- Store calls no longer grow with the number of players: connection ids come from the game item instead of one session read each.
- **New: retries.** At the end of each test, every player in a game disconnects at once, and each `$disconnect` rewrites the same game item. 31 of 84 disconnects retried (at most 6 times, against a limit of 30), plus 8 session timeouts and 1 roll. All succeeded. In batch 1, cold starts spread the disconnects out, so they rarely collided. This is the optimistic locking doing its job; it accounts for `$disconnect` still having the slowest p95.
- **Sizing:** peak memory is 31–33 MB of 1024 MB, but memory also buys CPU, and that's what cut cold starts from ~900 ms to ~107 ms. Warm requests are network-bound (DynamoDB ~20 ms, posts ~12 ms), so more memory wouldn't speed them up. Cost is negligible at either size: average billed time is 39 ms, so 1024 MB costs about $0.0000005 per request, and production made 312 game requests in the last 30 days. Re-measure when server-side physics (batch 4) adds real CPU work.
- **Side effect:** the faster replies exposed a race in the browser tests. They clicked a button and then checked that it was disabled, and the server's reply could re-enable it in between. They now click and check in one JavaScript call (`_click_and_read` in `tests/browser_tests/test_browser.py`).

### All requests, by cold/warm (ms)

| cold | n | p50 | p95 | max | db_ms | send_ms |
|---|---|---|---|---|---|---|
| 1 | 18 | 106.8 | 122.7 | 122.7 | 106.1 | 0 |
| 0 | 682 | 30.8 | 73.5 | 281.7 | 21.1 | 11.9 |

### Warm requests by route (ms)

| route | n | p50 | p95 | max | db_calls | db_ms | msgs | send_ms |
|---|---|---|---|---|---|---|---|---|
| rollDice | 138 | 30.3 | 39.8 | 94.3 | 4 | 19.8 | 2.8 | 11.4 |
| sessionTimeout | 84 | 31.7 | 69.9 | 100.9 | 4.3 | 21 | 2.3 | 14.6 |
| $disconnect | 84 | 50.3 | 223.2 | 281.7 | 7.2 | 38.6 | 3.6 | 14.2 |
| setNickname | 82 | 25.4 | 34 | 41.3 | 3 | 17.4 | 1 | 9.2 |
| getSession | 82 | 26.7 | 45 | 67.5 | 3 | 18.6 | 1 | 11.6 |
| $connect | 66 | 13.9 | 16.6 | 18.2 | 1 | 13.9 | 0 | 0 |
| newRound | 52 | 28.9 | 36.9 | 42 | 4 | 19.3 | 1.8 | 10.2 |
| createGame | 44 | 48.8 | 75.5 | 107.6 | 4 | 18.3 | 2 | 18.9 |
| joinGame | 38 | 41.8 | 62.9 | 76.1 | 4 | 20.4 | 4.9 | 23.7 |
| startSpectating | 6 | 27.7 | 33.6 | 33.6 | 4 | 18.9 | 1.3 | 10.4 |
| stopSpectating | 4 | 26.5 | 35.3 | 35.3 | 4 | 19.7 | 1 | 9.7 |
| setSession | 2 | 46.2 | 50.3 | 50.3 | 4 | 20.9 | 3 | 27.2 |

### Lambda platform

| invocations | cold_starts | init_avg_ms | max_memory_mb |
|---|---|---|---|
| 700 | 18 | 96.6 | 31 |

### Retries (requests that retried)

| route | requests | retried | total retries | most in one request |
|---|---|---|---|---|
| $disconnect | 84 | 31 | 68 | 6 |
| sessionTimeout | 84 | 8 | 10 | 2 |
| rollDice | 138 | 1 | 2 | 2 |

### Non-200

(none)

## Batch 3 (angus client), stage, 2026-12-23

Two runs of `mise run browser:test` from 17:58 to 18:00:26 Adelaide time (query window 17:58–18:02:30), now 25 tests: the 22 before plus `test_angus.py` against `/deathdice-stage/`. Both runs passed 25/25.

| | batch 2 | batch 3 |
|---|---|---|
| invocations | 700 | 805 |
| cold starts | 18, p50 107 ms | 17, p50 109 ms |
| warm p50 / p95 / max | 31 / 74 / 282 ms | 28 / 80 / 458 ms |
| `rollDice` warm p50 / p95 | 30 / 40 ms | 28 / 240 ms |
| `rollDice` retried | 1 of 138 | 18 of 146 (at most 12) |
| `$disconnect` retried | 31 of 84 (at most 6) | 34 of 101 (at most 8) |
| non-200 | none | none |
| max memory | 33 MB | 33 MB |

- **`rollDice` retries come from `test_many_players`.** Its 10 players roll one after another as fast as the test clicks. Since `_click_and_read` (added after the batch 2 runs), a click no longer waits, so all 10 rolls write the same game item within ~300 ms. Every retried roll was in one of those two bursts (17:58:45 and 17:59:55), and all succeeded. This is optimistic locking under real contention, not a regression; the retry limit is 30.
- The `gameState` message gained `rolls` and `round.id`; sizes and send times didn't change measurably.

## Batch 3 (website2 client), stage, 2026-12-23

The same two runs after `/deathdice-stage/` switched from the edited angus copy to `website2/`, from 21:14:28 to 21:16:51 Adelaide time (query window 21:14:20–21:18:50). `test_website2.py` replaces `test_angus.py`. Both runs passed 25/25.

| | batch 3 (angus) | batch 3 (website2) |
|---|---|---|
| invocations | 805 | 801 |
| cold starts | 17, p50 109 ms | 10, p50 134 ms |
| warm p50 / p95 / max | 28 / 80 / 458 ms | 30 / 78 / 388 ms |
| `rollDice` warm p50 / p95 | 28 / 240 ms | 31 / 92 ms |
| `rollDice` retried | 18 of 146 (at most 12) | 19 of 146 (at most 10) |
| `$disconnect` retried | 34 of 101 (at most 8) | 38 of 100 (at most 8) |
| non-200 | none | none |
| max memory | 33 MB | 32 MB |

- The server didn't change between these runs, only the client, so the numbers are the same within run-to-run noise. The `rollDice` retries are still the `test_many_players` bursts.

## Batch 4 (server physics), stage, 2026-12-24

The same two runs after `rollDice` started simulating every throw on the server (Rapier, `game-physics`), from 14:55:29 to 14:57:50 Adelaide time (query window 14:55–14:59:50). Both runs passed 26/26; the new test is `test_website2_every_screen_shows_the_same_dice`.

| | batch 3 (website2) | batch 4 |
|---|---|---|
| invocations | 801 | 841 |
| cold starts | 10, p50 134 ms | 19, p50 115 ms |
| warm p50 / p95 / max | 30 / 78 / 388 ms | 29 / 70 / 438 ms |
| `rollDice` warm p50 / p95 | 31 / 92 ms | 30 / 95 ms |
| `rollDice` `sim_ms` p50 / p95 / max | – | 1.2 / 10.4 / 12.3 ms |
| `rollDice` retried | 19 of 146 (at most 10) | 23 of 152 (at most 10) |
| `$disconnect` retried | 38 of 100 (at most 8) | 36 of 106 (at most 6) |
| non-200 | none | none |
| max memory | 32 MB | 31 MB |

- The physics costs about 1 ms for a typical throw and at most 12 ms (hard or perfect throws run longer before the dice settle). `rollDice` is no slower overall, and memory didn't move, so 1024 MB is still plenty.
- The `rollDice` retries are still the `test_many_players` bursts. A retried roll re-runs the simulation, which is deterministic, so it produces the same throw.

## Batch 6 (player management), stage, 2026-12-28

The same two runs with `kick`, `subOut`, `drank` and mid-game renaming, from 14:41:59 to 14:44:58 Adelaide time (query window 14:41:55–14:46:58). Both runs passed 34/34.

| | batch 4 | batch 6 |
|---|---|---|
| invocations | 841 | 1108 |
| cold starts | 19, p50 115 ms | 11, p50 120 ms |
| warm p50 / p95 / max | 29 / 70 / 438 ms | 31 / 63 / 352 ms |
| `rollDice` warm p50 / p95 | 30 / 95 ms | 32 / 61 ms |
| `rollDice` retried | 23 of 152 (at most 10) | 10 of 176 (at most 2) |
| `$disconnect` retried | 36 of 106 (at most 6) | 35 of 140 (at most 4) |
| non-200 | none | none |
| max memory | 31 MB | 35 MB |

- The new routes cost the same as the other game writes, 4 store calls each: `subOut` 29 ms, `kick` 30 ms and `drank` 24 ms at p50 (only 2 to 4 requests each).
- `setNickname` now also updates the game you're in. Its warm p50 is 26 ms; nearly all of these requests come from the lobby, before there's a game to update.
