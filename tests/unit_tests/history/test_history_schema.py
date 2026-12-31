import io
import re
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from history_schema import TABLE_TYPES, to_table

ATHENA_TF = Path(__file__).parents[3] / 'terraform/modules/analytics_process/02_athena.tf'


def quiet_day_game_event():
    """Nobody spectated, nobody rolled, nobody was logged in: every list/optional value empty."""
    return {
        'table': 'Game',
        'date_id': '2025-01-01',
        'meta_event_type': 'MODIFY',
        'modified_action': 'NEW_ROUND',
        'modified_at': '2025-01-01 10:00:00.000000',
        'modified_by': 'player-1',
        'id': 'ABCD',
        'version': 3,
        'round_id': 1,
        'round_finished': False,
        'mr_eleven': '',
        'players': [
            {
                'id': 'player-1',
                'account_id': None,
                'nickname': 'Roib',
                'finished': False,
                'win_counter': 0,
                'outcome': '',
                'rolls': [],
                'connection_status': 'CONNECTED',
            }
        ],
        'spectators': [],
    }


def null_typed(t, path=''):
    if pa.types.is_null(t):
        yield path
    elif pa.types.is_list(t):
        yield from null_typed(t.value_type, path + '[]')
    elif pa.types.is_struct(t):
        for f in t:
            yield from null_typed(f.type, f'{path}.{f.name}')


def test_quiet_day_has_no_untyped_columns():
    table = to_table('Game', [quiet_day_game_event()])
    assert [p for f in table.schema for p in null_typed(f.type, f.name)] == []


def test_declared_columns_use_the_glue_types():
    table = to_table('Game', [quiet_day_game_event()])
    for name, declared in TABLE_TYPES['Game'].items():
        actual = table.schema.field(name).type
        if pa.types.is_list(declared) and pa.types.is_struct(declared.value_type):
            declared_fields = {f.name: f.type for f in declared.value_type}
            actual_fields = {f.name: f.type for f in actual.value_type}
            assert {n: actual_fields[n] for n in declared_fields} == declared_fields, name
        else:
            assert actual == declared, name


def test_values_and_extra_fields_survive_a_parquet_round_trip():
    event = quiet_day_game_event()
    buffer = io.BytesIO()
    pq.write_table(to_table('Game', [event]), buffer)
    assert pq.read_table(io.BytesIO(buffer.getvalue())).to_pylist() == [event]


def test_players_resting_dice_are_kept_and_dont_disturb_the_declared_columns():
    # The game server stores each player's resting dice poses as `rest` (a base64 string), only once they
    # have thrown. Athena ignores it; the declared columns must keep their types.
    event = quiet_day_game_event()
    thrown = dict(event['players'][0], id='player-2', rest='9AFkAAz/AAAAAAAA/38CAA==')
    thrown['rolls'] = [{'dice': [{'id': 'D6', 'value': 3, 'is_death_dice': False}]}]
    event['players'].append(thrown)
    table = to_table('Game', [event, quiet_day_game_event()])
    assert [p for f in table.schema for p in null_typed(f.type, f.name)] == []
    players = table.schema.field('players').type.value_type
    assert players.field('rest').type == pa.string()
    buffer = io.BytesIO()
    pq.write_table(table, buffer)
    back = pq.read_table(io.BytesIO(buffer.getvalue())).to_pylist()
    assert back[0]['players'][1]['rest'] == thrown['rest']
    # (a throw saved without `perfect` reads back as null)
    assert back[0]['players'][1]['rolls'] == [{**r, 'perfect': None} for r in thrown['rolls']]


def test_connection_without_account_is_still_a_string_column():
    event = {'date_id': '2025-01-01', 'id': 'session-1', 'account_id': None, 'version': 1}
    assert to_table('Connection', [event]).schema.field('account_id').type == pa.string()


def hive_to_arrow(s):
    simple = {'string': pa.string(), 'int': pa.int32(), 'boolean': pa.bool_()}
    if s in simple:
        return simple[s]
    if s.startswith('array<'):
        return pa.list_(hive_to_arrow(s[len('array<') : -1]))
    if s.startswith('struct<'):
        fields, depth, current = [], 0, ''
        for ch in s[len('struct<') : -1] + ',':
            if ch == ',' and depth == 0:
                name, typ = current.split(':', 1)
                fields.append(pa.field(name, hive_to_arrow(typ)))
                current = ''
                continue
            depth += {'<': 1, '>': -1}.get(ch, 0)
            current += ch
        return pa.struct(fields)
    raise ValueError(f'unsupported hive type {s}')


def glue_columns(table_resource):
    tf = ATHENA_TF.read_text()
    block = tf[tf.index(f'resource "aws_glue_catalog_table" "{table_resource}"') :]
    block = block[: block.index('\nresource ')] if '\nresource ' in block else block
    storage = block[block.index('storage_descriptor') :]
    return {
        name: hive_to_arrow(typ)
        for name, typ in re.findall(r'columns\s*\{\s*name\s*=\s*"([^"]+)"\s*type\s*=\s*"([^"]+)"', storage)
    }


@pytest.mark.parametrize('table_name, resource', [('Game', 'game'), ('Connection', 'connection')])
def test_schemas_match_the_glue_tables_in_terraform(table_name, resource):
    assert TABLE_TYPES[table_name] == glue_columns(resource)
