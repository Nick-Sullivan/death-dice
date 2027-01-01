"""The game server's own items, all the way through the history code: a new kind of field fails here instead of in
the daily job. The server writes every_field.json (server/crates/game-core/tests/every_field.rs), and the stats
replay reads the Parquet made from it (server/crates/history-replay/tests/files.rs)."""

import io
import json

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from make_history_files import FOLDER, every_field, history_of, server_items


def plain(attr):
    """What a DynamoDB value means, worked out separately from the transformer."""
    ((kind, value),) = attr.items()
    if kind == 'M':
        return {k: plain(v) for k, v in value.items()}
    if kind == 'L':
        return [plain(v) for v in value]
    return {'S': str, 'N': int, 'BOOL': bool, 'NULL': lambda _: None}[kind](value)


def without_nulls(value):
    """Parquet gives every row every column, as null where it wasn't set."""
    if isinstance(value, dict):
        return {k: without_nulls(v) for k, v in value.items() if v is not None}
    if isinstance(value, list):
        return [without_nulls(v) for v in value]
    return value


def recorded_items():
    recorded = json.loads((server_items().parent / 'items.json').read_text())
    return [case['item'] for kind in ('games', 'sessions') for case in recorded[kind]]


@pytest.mark.parametrize('name', ['every field', 'with older items'])
def test_every_field_reaches_history(name):
    items = json.loads(server_items().read_text()) + (recorded_items() if name == 'with older items' else [])
    saved = {}
    for table in history_of(items):
        buffer = io.BytesIO()
        pq.write_table(table, buffer)
        for row in pq.read_table(io.BytesIO(buffer.getvalue())).to_pylist():
            saved.setdefault((row['table'], row['id'], row['version'], row['modified_at']), []).append(row)
    for item in items:
        want = plain({'M': item})
        rows = saved[want['table'], want['id'], want['version'], want['modified_at']]
        rows = [without_nulls({k: v for k, v in r.items() if k not in ('meta_event_type', 'date_id')}) for r in rows]
        assert without_nulls(want) in rows


def test_the_file_the_replay_reads_is_up_to_date():
    saved = pq.read_table(FOLDER / 'every_field.parquet')
    assert saved.equals(pa.table(every_field())), 'run `mise run server:fixtures`'
