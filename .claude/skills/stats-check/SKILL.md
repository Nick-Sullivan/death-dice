---
name: stats-check
description: Refill a death-dice environment's stats cache and verify it against the raw game history in S3. Use after changing terraform/modules/analytics_process/query.sql, after an environment rebuild, when /statistics numbers look wrong, or when asked to backfill or check stats.
---

# Backfilling and checking the stats cache

How stats are made: Extract (SQS, 300 s batching) → Transform, which runs daily at 11:00 Adelaide
and writes Parquet to `s3://<bucket>/data/table=Game/date_id=.../`. Then StartQuery runs one Athena
query (`query.sql`) per date, and CacheResult writes per-account, per-date items to the cache
table. `/statistics` sums those items. Stats exist only for players with an account.

| env | history bucket | cache table and Athena workgroup |
|---|---|---|
| stage | `death-dice-stage-database-history` | `DeathDiceStageAnalytics` |
| production | `death-dice-database-history` | `DeathDiceAnalytics` |

The backfill rewrites the cache: ask Nick before running it, and especially before running it
on production. The other steps only read.

```
P=".venv/bin/python -I"; K=.claude/skills/stats-check/scripts; T=<scratchpad>
$P $K/snapshot.py DeathDiceStageAnalytics $T/before.json     # totals per account, before
/home/nick/.local/bin/mise run analytics:backfill stage
$P $K/athena_status.py DeathDiceStageAnalytics 15            # did every date's query succeed?
$P $K/snapshot.py DeathDiceStageAnalytics $T/after.json
$P $K/expected.py death-dice-stage-database-history $T/after.json   # independent recount
```

- **Check `athena_status.py` before you trust the cache.** A failed query just leaves that date
  out, and the backfill still reports "Done".
- `expected.py` recounts straight from the Parquet files, using the rules `query.sql` is meant to
  follow:
  - one row per write, keyed on (date_id, id, version, modified_at, meta_event_type);
  - rounds counted as (game, round) pairs, because `round_id` restarts in every game;
  - games and rounds counted per day and then summed, the way `/statistics` adds up days.

  For each account that differs, it prints rounds by date. Compare that with the cache items for
  the same dates to find which dates Athena missed.
- Comparing `before.json` with `after.json` shows what a `query.sql` change did.

## Known: 2023 files Athena can't read

Some 2023 history files were written before `history_schema.py` existed. In them, `spectators`
(and `rolls`) are stored as `list<null>`. Athena fails on those dates with `HIVE_CANNOT_OPEN_SPLIT
... PrimitiveColumnIO cannot be cast to GroupColumnIO`.
- On stage that's 6 dates (2023-01-27, 08-15, 08-27, 08-28, 09-01, 11-12). Account `a0f58cca` is
  missing 10 rounds because of 09-01 and 11-12, and every other date matches the recount exactly.
- pyarrow reads these files fine, so `expected.py` counts them. A difference confined to these
  dates is this old problem, not a query bug.
- **Fix, not done yet:** rewrite those files through `history_schema.to_table`. That changes
  history data, so ask first, and check production for the same dates.

## Testing a query.sql change offline

Before deploying a change to `query.sql`, run it in DuckDB on a small hand-made Game table.
DuckDB accepts the Trino-style `CROSS JOIN UNNEST(...) AS t(x)`, struct access and `ROW_NUMBER`.
Build the table with the columns the query reads, replace `?` with a date literal, and run the old
query (`git show HEAD:...`) and the new one side by side:

```
/home/nick/.local/bin/mise exec -- uv run -q --no-project --with duckdb python check.py query.sql
```

DuckDB isn't Athena, though. The backfill above is still the real test.
