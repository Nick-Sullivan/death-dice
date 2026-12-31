"""Every account's counts, worked out straight from the history files and compared with the replay's.

This is a second opinion on server/crates/game-core/src/progress: it's written from the rules, not from that
code, so keep it that way. It stops two days ago, as the replay does.

Usage: expected.py BUCKET_OR_FOLDER COUNTS.json    (COUNTS.json from `analytics:backfill <env> --dry-run`,
                                                    from the history-replay command, or from snapshot.py)"""

import io
import json
import sys
from collections import Counter, defaultdict
from datetime import datetime, timedelta, timezone
from pathlib import Path

import pyarrow.parquet as pq

PREFIX = 'data/table=Game/'
DEATH_DICE = ['D4', 'D6', 'D8', 'D10', 'D12', 'D20', 'D10Percentile']


def files(source):
    if Path(source).is_dir():
        for path in Path(source, PREFIX).glob('date_id=*/*.parquet'):
            yield path.parent.name.removeprefix('date_id='), path.read_bytes()
        return
    import boto3

    s3 = boto3.client('s3', region_name='ap-southeast-2')
    for page in s3.get_paginator('list_objects_v2').paginate(Bucket=source, Prefix=PREFIX):
        for obj in page.get('Contents', []):
            if obj['Key'].endswith('.parquet'):
                body = s3.get_object(Bucket=source, Key=obj['Key'])['Body'].read()
                yield obj['Key'].split('/')[2].removeprefix('date_id='), body


def finished_rounds(rows):
    """(before, after) for each time a game's round went from open to finished."""
    games = defaultdict(list)
    for r in rows:
        games[r['id']].append(r)
    for writes in games.values():
        writes.sort(key=lambda r: (r['modified_at'], r['version'] or 0, r['meta_event_type'] == 'REMOVE'))
        for before, after in zip(writes, writes[1:]):
            if after['meta_event_type'] != 'REMOVE' and before['round_finished'] is False and after['round_finished']:
                yield before, after


def rounds_by_account(rows):
    """account -> [(time, game, before, after, their seat or None if watching)], oldest first."""
    out = defaultdict(list)
    for before, after in finished_rounds(rows):
        seats = [p for p in after['players'] or [] if p['finished'] and p['outcome']]
        if len(seats) < 2:
            continue
        done = set()
        for p in seats + [{**s, 'watching': True} for s in after.get('spectators') or []]:
            if p['account_id'] and p['account_id'] not in done:
                done.add(p['account_id'])
                seat = None if p.get('watching') else p
                out[p['account_id']].append((after['modified_at'], after['id'], before, after, seat, seats))
    return {a: sorted(r, key=lambda x: x[:2]) for a, r in out.items()}


def count(rounds):
    c = Counter()
    played = [r for r in rounds if r[4]]
    c['rounds_spectated'] = len(rounds) - len(played)
    c['rounds_played'] = len(played)
    c['games_played'] = len({(at[:10], game) for at, game, *_ in played})
    streak, perfects = 0, []
    for _, _, before, after, me, seats in played:
        throws = [t['dice'] for t in me['rolls'] or []]
        c['outcome_' + me['outcome'].lower()] += 1
        c['dice_rolled'] += len(throws)

        was = next((p['win_counter'] for p in before['players'] if p['id'] == me['id']), 0)
        won = me['win_counter'] > was
        streak = min(streak + won, me['win_counter'])
        if won:
            c['best_streak'] = max(c['best_streak'], streak)
            names = {n: f'streak_{n}' for n in (3, 5, 8, 10, 20)} | {11: 'held_d12', 15: 'held_percentile'}
            if streak in names:
                c[names[streak]] += 1

        plain = [[d['value'] for d in t if not d['is_death_dice']] for t in throws]
        c['snake_eyes'] += bool(plain) and plain[0].count(1) >= 2
        c['four_of_a_kind'] += any(n >= 4 for v, n in Counter(sum(plain, [])).items() if v != 1)
        total = sum(d['value'] for t in throws for d in t)
        c['total_100'] += total >= 100
        for d in (d for t in throws for d in t if d['is_death_dice']):
            c['highest_death_die'] = max(c['highest_death_die'], DEATH_DICE.index(d['id']) + 1)

        had, has = before['mr_eleven'] == me['id'], after['mr_eleven'] == me['id']
        c['became_mr_eleven'] += has and not had
        c['eleven_as_mr_eleven'] += has and had and total == 11

        perfects += [bool(t.get('perfect')) for t in me['rolls'] or []]
        for t in me['rolls'] or []:
            c['perfect_death_throws'] += bool(t.get('perfect')) and any(d['is_death_dice'] for d in t['dice'])
        everyone = all(any(t.get('perfect') for t in p['rolls'] or []) for p in seats)
        c['all_perfect_rounds'] += len(seats) >= 4 and everyone
    c['perfect_throws'] = sum(perfects)
    for run in ''.join('x' if p else ' ' for p in perfects).split():
        c['perfect_3_in_a_row'] += len(run) // 3
        c['perfect_5_in_a_row'] += len(run) >= 5
    return {k: v for k, v in c.items() if v}


def main():
    source, counts_file = sys.argv[1:3]
    until = str(datetime.now(timezone.utc).date() - timedelta(days=2))
    rows = [r for date, body in files(source) if date <= until for r in pq.read_table(io.BytesIO(body)).to_pylist()]
    expected = {a: count(r) for a, r in rounds_by_account(rows).items()}
    theirs = json.load(open(counts_file))
    theirs = theirs.get('counts', theirs)

    print(f'{len(rows)} rows up to {until}, {len(expected)} accounts')
    wrong = 0
    for account in sorted(expected.keys() | theirs.keys()):
        e, t = expected.get(account, {}), theirs.get(account, {})
        for k in sorted(e.keys() | t.keys()):
            if e.get(k, 0) != t.get(k, 0):
                wrong += 1
                print(f'{account[:8]}  {k:24} history={e.get(k, 0):5}  replay={t.get(k, 0):5}')
    print(f'{wrong} DIFFERENCES' if wrong else 'ALL MATCH')
    sys.exit(bool(wrong))


if __name__ == '__main__':
    main()
