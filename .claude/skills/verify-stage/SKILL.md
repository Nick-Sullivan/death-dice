---
name: verify-stage
description: Check a death-dice environment after a terraform apply - browser suite, per-request timings against the recorded baseline, and identity/TTL probes. Use after `tf:apply stage` (or production), when asked whether a deploy worked, to measure backend speed, or to compare timings with docs/angus-migration/timings.md.
---

# Verifying an environment after an apply

These checks read AWS, run the browser suite against the deployed site, and `probes.py` creates
and destroys one throwaway session. Get Nick's go-ahead before running them. An approved plan
that lists them counts as a go-ahead; approval for one task doesn't carry over to the next.

Run Python through the project venv, with `-I`: `.venv/bin/python -I <script>`. The scripts use
boto3 with Nick's default AWS credentials, in ap-southeast-2. Report times in Adelaide time.

## 1. Browser suite, twice

```
date '+%FT%T%z'                                   # note the start
/home/nick/.local/bin/mise run browser:test       # 1st: cold containers
/home/nick/.local/bin/mise run browser:test       # 2nd: warm
date '+%FT%T%z'                                   # note the end
```

- Each run takes about 68 s, with 22 tests across 20 workers.
- A failure where the test clicks a button and then finds it re-enabled is a **test race**, not
  a game bug: the server answered between Playwright's click and its check. The cure is
  `_click_and_read` in `tests/browser_tests/test_browser.py`: click and read in one JS task.
  Never cure it by sleeping or adding latency.
- `--local` runs the suite against a local server with 150 ms of added latency. That's the check
  for code changes; on stage the backend answers in ~30 ms.

## 2. Timings against the baseline

```
.venv/bin/python -I .claude/skills/verify-stage/scripts/timings.py START END [LOGGROUP]
# e.g. 2026-12-21T20:53:00+10:30 2026-12-21T20:57:30+10:30 /aws/lambda/DeathDiceStage-Game
```

- `Router::handle` logs one JSON line per request (`message = "request"`), and the Lambda
  platform logs `platform.report` lines. The script prints markdown tables in the shape of
  `docs/angus-migration/timings.md`. Add a section there for each batch.
- **Window:** from the first run's start to about 2 minutes after the second run's end. Session
  timeouts fire a minute after the tests disconnect. **Don't let the window reach any later
  run:** if it does, every count doubles and the comparison is wrong. If you ran the suite again
  afterwards, note when each run started and ended.
- What to compare: cold-start count, cold p50, warm p50/p95/max, `store_calls` per route (it
  shouldn't grow with players), retries, and non-200s (which should be none).
- Retries on `$disconnect` are expected: when a test ends, all its players disconnect at once and
  rewrite the same game item. Worry only if one request gets near `with_retry`'s 30 attempts, or
  if anything ends in an error.
- **CloudWatch filter patterns:** a quoted phrase doesn't match inside JSON log events, so
  `filter_log_events` finds nothing. Filter on a single word (`idToken`) instead, or use Logs
  Insights.

## 3. Identity and TTL probes

```
/home/nick/.local/bin/mise exec -- uv run -q --no-project --with websockets --with boto3 \
  python -I .claude/skills/verify-stage/scripts/probes.py stage
```

It finds the websocket and `/statistics` URLs by API name, so it works for production too. The
checks:
- `/statistics` refuses no token and a forged token with 401.
- `setNickname` with a spoofed `accountId` and no `idToken` keeps the nickname and attaches no
  account.
- The session item has `expires_at` about 24 h ahead.
- TTL is enabled on both tables.

The API Gateway stage of the stage websocket is also called `production`. The API name is what
tells the environments apart (`DeathDiceStage` and `DeathDice`).

`website/js/terraform.js` and `flutter/.env` hold whichever environment was applied last, so
don't trust them for URLs. The probe script looks the URLs up instead.

## 4. Stats

Use the `stats-check` skill: it backfills the cache and verifies it against the Parquet history.

## Logged-in play

To play as a logged-in player against stage, use the emulator section of the `test-on-phone`
skill. The test account is `death-dice-review@example.com`, which exists in both the stage and
production Cognito pools.
