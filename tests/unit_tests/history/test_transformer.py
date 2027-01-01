import io
import json

import pyarrow.parquet as pq
from history_schema import to_table
from transformer import MessageTransformer


def game_event(players):
    image = {
        'id': {'S': 'ABCD'},
        'table': {'S': 'Game'},
        'modified_at': {'S': '2027-01-01 10:00:00.000000'},
        'version': {'N': '3'},
        'players': {'L': players},
        'spectators': {'L': []},
    }
    return {'Body': json.dumps({'eventName': 'MODIFY', 'dynamodb': {'NewImage': image}})}


def test_a_player_with_a_look_reaches_history():
    # `skins` is a list of plain strings: every other list in an item holds maps
    look = {'M': {'skins': {'L': [{'S': 'ivory'}, {'S': 'lager'}]}, 'mat': {'S': 'classic'}}}
    die = {'M': {'id': {'S': 'D6'}, 'value': {'N': '4'}, 'is_death_dice': {'BOOL': False}}}
    rolls = {'L': [{'M': {'dice': {'L': [die]}}}]}
    player = {'id': {'S': 's'}, 'account_id': {'S': 'joe'}, 'win_counter': {'N': '1'}, 'look': look, 'rolls': rolls}
    transformer = MessageTransformer()
    transformer.load_messages([game_event([{'M': player}])])
    (group,) = transformer.get_transformed_messages()
    buffer = io.BytesIO()
    pq.write_table(to_table(group.table_name, group.events), buffer)
    (row,) = pq.read_table(io.BytesIO(buffer.getvalue())).to_pylist()
    assert row['version'] == 3
    (saved,) = row['players']
    assert saved['look'] == {'skins': ['ivory', 'lager'], 'mat': 'classic'}
    assert saved['rolls'][0]['dice'][0]['value'] == 4
    assert saved['win_counter'] == 1
