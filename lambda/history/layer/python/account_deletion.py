"""Deletes the accounts that have asked for it (docs/handling-deletion-requests.md).

Requests are in the stats table, under `#delete` (server/crates/game-aws/src/stats.rs). Each one is worked through
every day for a week, because the last games take a few days to reach history.
"""

import io
import time
from concurrent.futures import ThreadPoolExecutor

import pyarrow as pa
import pyarrow.parquet as pq

REQUESTS = '#delete'
CHECK_FOR_SECONDS = 7 * 24 * 60 * 60
PERSONAL = ('account_id', 'nickname')


def strip(value, accounts):
    """A copy of the value, with the name and account ID gone from every row, player and spectator of those accounts."""
    if isinstance(value, list):
        return [strip(v, accounts) for v in value]
    if isinstance(value, dict):
        theirs = value.get('account_id') in accounts
        return {k: None if theirs and k in PERSONAL else strip(v, accounts) for k, v in value.items()}
    return value


def only_stripped(before, after, accounts):
    """Whether after is before with those accounts stripped and nothing else changed."""
    if isinstance(before, list):
        return (
            isinstance(after, list)
            and len(before) == len(after)
            and all(only_stripped(b, a, accounts) for b, a in zip(before, after))
        )
    if isinstance(before, dict):
        if not isinstance(after, dict) or before.keys() != after.keys():
            return False
        theirs = before.get('account_id') in accounts
        return all(
            after[k] is None if theirs and k in PERSONAL else only_stripped(before[k], after[k], accounts)
            for k in before
        )
    return repr(before) == repr(after)  # (the 2023 files have NaNs, which don't equal themselves)


def strip_file(data, accounts):
    """The Parquet file without those accounts, or None if they aren't in there."""
    table = pq.read_table(io.BytesIO(data))
    rows = table.to_pylist()
    stripped = strip(rows, accounts)
    if repr(stripped) == repr(rows):
        return None
    buffer = io.BytesIO()
    pq.write_table(pa.Table.from_pylist(stripped, schema=table.schema), buffer)
    # History is the truth for everyone's stats, so check what's about to replace the file
    written = pq.read_table(io.BytesIO(buffer.getvalue()))
    if written.schema != table.schema or not only_stripped(rows, written.to_pylist(), accounts):
        raise RuntimeError('stripping it would change something else')
    return buffer.getvalue()


def strip_history(s3, bucket, accounts):
    """Returns how many files were changed."""

    def strip_key(key):
        try:
            stripped = strip_file(s3.get_object(Bucket=bucket, Key=key)['Body'].read(), accounts)
        except Exception as e:
            raise RuntimeError(f'{key}: {e}') from e
        if stripped is None:
            return 0
        s3.put_object(Bucket=bucket, Key=key, Body=stripped)
        return 1

    pages = s3.get_paginator('list_objects_v2').paginate(Bucket=bucket, Prefix='data/')
    keys = [o['Key'] for page in pages for o in page.get('Contents', []) if o['Key'].endswith('.parquet')]
    with ThreadPoolExecutor(8) as pool:
        return sum(pool.map(strip_key, keys))


def items_under(table, partition):
    query = {
        'KeyConditionExpression': 'account_id = :a',
        'ExpressionAttributeValues': {':a': partition},
        'ConsistentRead': True,
    }
    items = []
    while True:
        page = table.query(**query)
        items += page['Items']
        if 'LastEvaluatedKey' not in page:
            return items
        query['ExclusiveStartKey'] = page['LastEvaluatedKey']


def delete_stats(table, account):
    for item in items_under(table, account):
        table.delete_item(Key={'account_id': account, 'sk': item['sk']})


def delete_login(cognito, pool, account):
    for user in cognito.list_users(UserPoolId=pool, Filter=f'sub = "{account}"')['Users']:
        cognito.admin_delete_user(UserPoolId=pool, Username=user['Username'])


def request_deletion(table, account):
    """Files a request, as the game server does for someone who asks in the app."""
    table.put_item(Item={'account_id': REQUESTS, 'sk': account, 'requested_at': int(time.time())})


def delete_requested(s3, bucket, table, cognito, pool, now=None):
    """Works through every request. Safe to repeat: each step finds nothing the second time."""
    now = now or time.time()
    requests = {r['sk']: int(r['requested_at']) for r in items_under(table, REQUESTS)}
    if not requests:
        return {'accounts': 0, 'files': 0}
    # The login goes straight away, even if something below fails: nobody can play on and add more
    for account in requests:
        delete_login(cognito, pool, account)
    files = strip_history(s3, bucket, set(requests))
    for account, requested_at in requests.items():
        delete_stats(table, account)
        if now - requested_at > CHECK_FOR_SECONDS:
            table.delete_item(Key={'account_id': REQUESTS, 'sk': account})
    return {'accounts': len(requests), 'files': files}
