import io
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from account_deletion import CHECK_FOR_SECONDS, delete_requested, only_stripped, request_deletion, strip_file
from history_schema import to_table

FIXTURES = Path(__file__).parents[3] / 'server/crates/history-replay/tests/fixtures'


def parquet(table):
    buffer = io.BytesIO()
    pq.write_table(table, buffer)
    return buffer.getvalue()


def read(data):
    return pq.read_table(io.BytesIO(data))


class FakeS3:
    def __init__(self, files):
        self.files, self.written = dict(files), []

    def get_paginator(self, _):
        return self

    def paginate(self, Bucket, Prefix):
        keys = [k for k in self.files if k.startswith(Prefix)]
        return [{'Contents': [{'Key': k}]} for k in keys] + [{}]

    def get_object(self, Bucket, Key):
        return {'Body': io.BytesIO(self.files[Key])}

    def put_object(self, Bucket, Key, Body):
        self.files[Key] = Body
        self.written.append(Key)


@pytest.mark.parametrize('name', ['current', 'before_perfect', 'from_2023'])
def test_a_player_is_stripped_and_everything_else_stays(name):
    before = (FIXTURES / f'{name}.parquet').read_bytes()
    after = strip_file(before, {'joe'})
    assert read(after).schema == read(before).schema
    old, new = read(before).to_pylist(), read(after).to_pylist()
    assert len(old) == len(new)
    for was, now in zip(old, new):
        joe = was['players'][0]
        assert joe['account_id'] == 'joe'
        assert now['players'][0] == {**joe, 'account_id': None, 'nickname': None}
        assert now['players'][1:] == was['players'][1:]
        assert {**now, 'players': None} == {**was, 'players': None}


def test_a_spectator_is_stripped():
    before = (FIXTURES / 'current.parquet').read_bytes()
    rows = read(strip_file(before, {'watcher'})).to_pylist()
    assert rows[1]['spectators'] == [{'id': 'session-w', 'account_id': None, 'nickname': None}]
    assert rows[1]['players'] == read(before).to_pylist()[1]['players']


def test_a_connection_is_stripped():
    rows = [{'id': f'session-{n}', 'account_id': n, 'nickname': n, 'version': 1} for n in ('joe', 'pete')]
    after = read(strip_file(parquet(to_table('Connection', rows)), {'joe'})).to_pylist()
    assert after == [{**rows[0], 'account_id': None, 'nickname': None}, rows[1]]


def test_missing_numbers_in_old_files_dont_look_like_changes():
    rows = [{'account_id': 'joe', 'nickname': 'joe', 'version': float('nan')}]
    assert read(strip_file(parquet(pa.Table.from_pylist(rows)), {'joe'})).num_rows == 1
    assert strip_file(parquet(pa.Table.from_pylist(rows)), {'pete'}) is None


def test_any_other_change_is_noticed():
    row = {'account_id': 'joe', 'nickname': 'joe', 'version': 1}
    gone = {**row, 'account_id': None, 'nickname': None}
    assert only_stripped([row], [gone], {'joe'})
    for wrong in ([row], [], [{**gone, 'version': 2}], [{'account_id': None, 'nickname': None}]):
        assert not only_stripped([row], wrong, {'joe'})
    assert not only_stripped([row], [gone], {'pete'})


class FakeTable:
    """One item a page."""

    def __init__(self, *items):
        self.items = {(i['account_id'], i['sk']): i for i in items}

    def query(self, ExpressionAttributeValues, ExclusiveStartKey=0, **_):
        found = [i for (a, _), i in self.items.items() if a == ExpressionAttributeValues[':a']]
        page = {'Items': found[ExclusiveStartKey : ExclusiveStartKey + 1]}
        return page if ExclusiveStartKey + 1 >= len(found) else {**page, 'LastEvaluatedKey': ExclusiveStartKey + 1}

    def put_item(self, Item):
        self.items[Item['account_id'], Item['sk']] = Item

    def delete_item(self, Key):
        del self.items[Key['account_id'], Key['sk']]


class FakeCognito:
    def __init__(self, *accounts):
        self.accounts = list(accounts)

    def list_users(self, UserPoolId, Filter):
        return {'Users': [{'Username': f'user-{a}'} for a in self.accounts if Filter == f'sub = "{a}"']}

    def admin_delete_user(self, UserPoolId, Username):
        self.accounts.remove(Username.removeprefix('user-'))


class Aws:
    """Joe and Pete each have a login, stats and a connection in history. Joe is also in a game."""

    def __init__(self):
        rows = [{'id': f's-{n}', 'account_id': n, 'nickname': n} for n in ('joe', 'pete')]
        self.game, self.both = 'data/table=Game/a.parquet', 'data/table=Connection/b.parquet'
        self.petes = 'data/table=Connection/c.parquet'
        self.s3 = FakeS3(
            {
                self.game: (FIXTURES / 'current.parquet').read_bytes(),
                self.both: parquet(to_table('Connection', rows)),
                self.petes: parquet(to_table('Connection', rows[1:])),
                'athena/x.csv': b'not history',
            }
        )
        stats = [{'account_id': n, 'sk': sk} for n in ('joe', 'pete') for sk in ('round#1', 'round#2', 'total')]
        self.table = FakeTable(*stats)
        self.cognito = FakeCognito('joe', 'pete')

    def run(self, **kwargs):
        return delete_requested(self.s3, 'bucket', self.table, self.cognito, 'pool', **kwargs)

    def has(self, account):
        return [sk for (a, sk) in self.table.items if a == account]


def test_with_no_requests_history_isnt_even_read():
    aws = Aws()
    aws.s3 = None
    assert aws.run() == {'accounts': 0, 'files': 0}
    assert aws.cognito.accounts == ['joe', 'pete']


def test_only_the_account_that_asked_is_deleted():
    aws = Aws()
    request_deletion(aws.table, 'joe')
    assert aws.run() == {'accounts': 1, 'files': 2}
    assert aws.cognito.accounts == ['pete']
    assert aws.has('joe') == []
    assert aws.has('pete') == ['round#1', 'round#2', 'total']
    assert sorted(aws.s3.written) == sorted([aws.game, aws.both])
    assert [r['account_id'] for r in read(aws.s3.files[aws.both]).to_pylist()] == [None, 'pete']


def test_late_games_are_caught_for_a_week_and_then_the_request_goes():
    aws = Aws()
    request_deletion(aws.table, 'joe')
    asked = aws.table.items['#delete', 'joe']['requested_at']
    aws.run()
    late = 'data/table=Connection/late.parquet'
    aws.s3.files[late] = parquet(to_table('Connection', [{'id': 's', 'account_id': 'joe', 'nickname': 'joe'}]))
    aws.table.put_item({'account_id': 'joe', 'sk': 'total'})
    aws.s3.written.clear()
    assert aws.run(now=asked + CHECK_FOR_SECONDS - 1) == {'accounts': 1, 'files': 1}
    assert aws.s3.written == [late]
    assert aws.has('joe') == []
    assert aws.has('#delete') == ['joe']
    assert aws.run(now=asked + CHECK_FOR_SECONDS + 1) == {'accounts': 1, 'files': 0}
    assert aws.has('#delete') == []


def test_a_request_stays_if_history_cant_be_read():
    aws = Aws()
    request_deletion(aws.table, 'joe')
    aws.s3.files[aws.petes] = b'broken'
    with pytest.raises(RuntimeError, match=aws.petes):
        aws.run()
    assert aws.has('#delete') == ['joe']
