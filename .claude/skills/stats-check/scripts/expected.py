"""Per-account stats computed straight from the history Parquet files, independently of Athena,
compared with the cache totals from snapshot.py. Follows the rules query.sql is meant to implement:
one row per write (date_id, id, version, modified_at, meta_event_type), rounds counted as
(game, round) pairs, games and rounds counted per day and then summed like /statistics does.
Prints per-date rounds_played for any account that differs, to find which dates Athena missed.

Usage: expected.py BUCKET CACHE_TOTALS.json"""

import io
import json
import sys
from collections import defaultdict

import boto3
import pyarrow.parquet as pq

bucket, cache_file = sys.argv[1:3]
s3 = boto3.client('s3', region_name='ap-southeast-2')
rows, seen, dupes = [], set(), 0
for page in s3.get_paginator('list_objects_v2').paginate(Bucket=bucket, Prefix='data/table=Game/'):
    for obj in page.get('Contents', []):
        date_id = obj['Key'].split('/')[2].removeprefix('date_id=')
        table = pq.read_table(io.BytesIO(s3.get_object(Bucket=bucket, Key=obj['Key'])['Body'].read()))
        for r in table.to_pylist():
            key = (date_id, r['id'], r['version'], r['modified_at'], r['meta_event_type'])
            if key in seen:
                dupes += 1
                continue
            seen.add(key)
            rows.append((date_id, r))

per_day = defaultdict(lambda: defaultdict(set))  # (account, date, metric) -> distinct keys
dice = defaultdict(int)
for date_id, r in rows:
    for p in r.get('players') or []:
        acc = p.get('account_id')
        if not acc:
            continue
        if p.get('finished') and p.get('outcome'):
            per_day[(acc, date_id)]['games_played'].add(r['id'])
            per_day[(acc, date_id)]['rounds_played'].add((r['id'], r['round_id']))
            per_day[(acc, date_id)]['outcome_' + p['outcome'].lower()].add((r['id'], r['round_id']))
        if r['meta_event_type'] == 'MODIFY' and r['modified_action'] == 'ROLL_DICE' and p['id'] == r['modified_by']:
            dice[acc] += 1
    for s in r.get('spectators') or []:
        if s.get('account_id'):
            per_day[(s['account_id'], date_id)]['rounds_spectated'].add((r['id'], r['round_id']))

expected = defaultdict(lambda: defaultdict(int))
for (acc, _), metrics in per_day.items():
    for m, keys in metrics.items():
        expected[acc][m] += len(keys)
for acc, n in dice.items():
    expected[acc]['dice_rolled'] = n

cache = json.load(open(cache_file))
print(f'{len(rows)} unique rows, {dupes} duplicate rows dropped')
ok = True
for acc in sorted(set(expected) | set(cache)):
    e, c = dict(expected.get(acc, {})), cache.get(acc, {})
    for m in sorted(set(e) | set(c)):
        mark = 'ok' if e.get(m, 0) == c.get(m, 0) else 'MISMATCH'
        ok &= mark == 'ok'
        print(f'{acc[:8]}  {m:24} parquet={e.get(m, 0):4}  cache={c.get(m, 0):4}  {mark}')
if not ok:
    print('\nrounds_played by date for accounts that differ (compare with the cache items per date):')
    for acc in sorted(expected):
        if dict(expected[acc]) != cache.get(acc, {}):
            dates = {d: len(m.get('rounds_played', ())) for (a, d), m in per_day.items() if a == acc}
            print(f'  {acc[:8]}', dict(sorted(dates.items())))
print('ALL MATCH' if ok else 'DIFFERENCES FOUND')
