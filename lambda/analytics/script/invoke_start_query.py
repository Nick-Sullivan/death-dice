"""Backfill the analytics stats cache from the game history in S3.

The cache (DynamoDB) is normally only topped up with the newest day after each daily Transform,
so after it's recreated (e.g. an environment rebuild) every account shows 0 until this runs.

How it works: StartQuery creates the Glue partition and starts one Athena query per date; when a
query finishes, EventBridge invokes CacheResult, which writes that date's per-account stats.

    mise run analytics:backfill production
    python lambda/analytics/script/invoke_start_query.py --env stage --dates 2025-07-01 2025-07-03
"""

import argparse
import json
import sys
import time

import boto3

ENVIRONMENTS = {
    'production': {
        'bucket': 'death-dice-database-history',
        'function': 'DeathDiceAnalytics-StartQuery',
        'cache_table': 'DeathDiceAnalytics',
    },
    'stage': {
        'bucket': 'death-dice-stage-database-history',
        'function': 'DeathDiceStageAnalytics-StartQuery',
        'cache_table': 'DeathDiceStageAnalytics',
    },
}
CHUNK_SIZE = 10  # StartQuery has a 10s timeout and Athena limits concurrent queries
PAUSE_SECONDS = 20  # between chunks, so Athena's queue drains
SETTLE_SECONDS = 30  # the cache count must hold this long before we call it done


def list_date_ids(s3, bucket):
    date_ids = set()
    for page in s3.get_paginator('list_objects_v2').paginate(Bucket=bucket, Prefix='data/table=Game/'):
        for obj in page.get('Contents', []):
            # data/table=Game/date_id=2025-07-01/<file>.parquet
            part = obj['Key'].split('/')[2]
            if part.startswith('date_id='):
                date_ids.add(part[len('date_id=') :])
    return sorted(date_ids)


def start_queries(lambda_client, function, date_ids):
    response = lambda_client.invoke(
        FunctionName=function,
        Payload=json.dumps({'detail-type': 'Backfill', 'source': 'backfill', 'detail': {'date_ids': date_ids}}),
    )
    if 'FunctionError' in response:
        sys.exit(f'{function} failed for {date_ids[0]}..{date_ids[-1]}: {response["Payload"].read().decode()}')


def cache_count(dynamodb, table):
    return dynamodb.scan(TableName=table, Select='COUNT')['Count']


def wait_for_cache(dynamodb, table, timeout=600):
    last, stable_since, deadline = -1, time.time(), time.time() + timeout
    while time.time() < deadline:
        count = cache_count(dynamodb, table)
        if count != last:
            print(f'  cache items: {count}')
            last, stable_since = count, time.time()
        elif time.time() - stable_since >= SETTLE_SECONDS:
            return count
        time.sleep(5)
    return last


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--env', choices=ENVIRONMENTS, default='production')
    parser.add_argument('--dates', nargs='+', metavar='YYYY-MM-DD', help='only these dates (default: all history)')
    args = parser.parse_args()
    env = ENVIRONMENTS[args.env]

    session = boto3.Session()
    date_ids = sorted(args.dates) if args.dates else list_date_ids(session.client('s3'), env['bucket'])
    if not date_ids:
        sys.exit(f'No history found in s3://{env["bucket"]}/data/table=Game/')
    print(f'{args.env}: backfilling {len(date_ids)} dates ({date_ids[0]} to {date_ids[-1]})')

    lambda_client = session.client('lambda')
    for i in range(0, len(date_ids), CHUNK_SIZE):
        chunk = date_ids[i : i + CHUNK_SIZE]
        print(f'  starting queries {i + 1}-{i + len(chunk)}: {chunk[0]} to {chunk[-1]}')
        start_queries(lambda_client, env['function'], chunk)
        if i + CHUNK_SIZE < len(date_ids):
            time.sleep(PAUSE_SECONDS)

    print('Waiting for CacheResult to fill the cache...')
    count = wait_for_cache(session.client('dynamodb'), env['cache_table'])
    print(f'Done: {count} items in {env["cache_table"]}')


if __name__ == '__main__':
    main()
