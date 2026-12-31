---
name: stats-check
description: Recount a death-dice environment's stats and verify them against the raw game history in S3. Use after changing server/crates/game-core/src/progress, after an environment rebuild, when stats look wrong, or when asked to backfill, replay or check stats.
---

# Recounting and checking stats

How stats are made: see "Stats" in CLAUDE.md. The nightly replay runs after Transform, daily at 11:00
Adelaide (daylight saving time), and adds history up to two days ago to each account's `total`.

| env | history bucket | stats table | replay Lambda |
|---|---|---|---|
| stage | `death-dice-stage-database-history` | `DeathDiceStageStats` | `DeathDiceStageAnalytics-Replay` |
| production | `death-dice-database-history` | `DeathDiceStats` | `DeathDiceAnalytics-Replay` |

Everything here touches AWS, so ask Nick first. Only the full replay without `--dry-run` writes anything.

```
P=".venv/bin/python -I"; K=.claude/skills/stats-check/scripts; T=<scratchpad>
/home/nick/.local/bin/mise run analytics:backfill stage --dry-run > $T/counts.json
$P $K/expected.py death-dice-stage-database-history $T/counts.json   # independent recount: ALL MATCH
/home/nick/.local/bin/mise run analytics:backfill stage
$P $K/snapshot.py DeathDiceStageStats $T/saved.json
$P $K/expected.py death-dice-stage-database-history $T/saved.json    # and what was saved
```

- `expected.py` is written from the rules, separately from the Rust. **A new counter needs adding to both**,
  and never copy one from the other: if they shared a mistake, nothing would show it.
- To check before anything is deployed, run the replay on this machine. It only reads:
  `server/target/debug/history-replay <bucket> > $T/counts.json` (after `cargo build -p history-replay`).
- The nightly job logs `the game and its history disagree` for rounds that are in only one of the two. For
  the day the live stats were first deployed that's expected.
- To run the nightly job by hand, invoke the replay Lambda with `{}`. It adds only the days it hasn't done.
- The 2023 files that Athena can't read (`HIVE_CANNOT_OPEN_SPLIT`) are fine here: the replay and pyarrow
  both read them.
