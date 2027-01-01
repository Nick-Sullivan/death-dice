"""Makes the Parquet files that the Rust replay's tests read (server/crates/history-replay/tests/files.rs),
with the history Lambda's own writer. Run it again if the schema changes:

    mise run server:fixtures
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).parents[3]
sys.path.insert(0, str(ROOT / 'lambda/history/layer/python'))

import pyarrow as pa  # noqa: E402
import pyarrow.parquet as pq  # noqa: E402
from history_schema import to_table  # noqa: E402
from transformer import MessageTransformer  # noqa: E402

FOLDER = ROOT / 'server/crates/history-replay/tests/fixtures'


def seat(name, wins, outcome, rolls):
    return {
        'id': f'session-{name}',
        'account_id': name,
        'nickname': name,
        'finished': bool(outcome),
        'win_counter': wins,
        'outcome': outcome,
        'connection_status': 'CONNECTED',
        'rolls': rolls,
    }


def write(version, finished, players, spectators, mr_eleven='', number=int):
    return {
        'meta_event_type': 'MODIFY',
        'modified_action': 'ROLL_DICE',
        'modified_at': f'2026-12-01 10:00:0{version}.123456',
        'modified_by': 'session-joe',
        'id': 'ABCD',
        'version': number(version),
        'round_id': number(1),
        'round_finished': finished,
        'mr_eleven': mr_eleven,
        'table': 'Game',
        'players': players,
        'spectators': spectators,
    }


def roll(*values, **extra):
    return {'dice': [{'id': 'D6', 'value': v, 'is_death_dice': False} for v in values], **extra}


def round_of(joes_roll):
    """Joe takes the title from nobody, beating Pete (who isn't logged in), with someone watching."""
    pete = {**seat('pete', 0, 'SIP_DRINK', [roll(1, 2)]), 'account_id': None}
    watcher = [{'id': 'session-w', 'account_id': 'watcher', 'nickname': 'w'}]
    return [
        write(1, False, [seat('joe', 0, '', []), {**pete, 'finished': False, 'outcome': '', 'rolls': []}], []),
        write(2, True, [seat('joe', 1, 'WINNER', [joes_roll]), pete], watcher, 'session-joe'),
    ]


def server_items():
    return ROOT / 'server/crates/game-core/tests/fixtures/every_field.json'


def history_of(items):
    """The tables that the Transform Lambda makes from the game server's DynamoDB items."""
    transformer = MessageTransformer()
    events = [{'eventName': 'MODIFY', 'dynamodb': {'NewImage': item}} for item in items]
    transformer.load_messages([{'Body': json.dumps(e)} for e in events])
    return [to_table(g.table_name, g.events) for g in transformer.get_transformed_messages()]


def every_field():
    """A game with every field the server can write."""
    return history_of(json.loads(server_items().read_text())[:1])[0]


def main():
    FOLDER.mkdir(exist_ok=True)
    pq.write_table(every_field(), FOLDER / 'every_field.parquet')
    pq.write_table(to_table('Game', round_of(roll(6, 5, perfect=True))), FOLDER / 'current.parquet')
    # From before the schema had `perfect`, so today's writer can't make it again: keep the one there is
    if not (FOLDER / 'before_perfect.parquet').exists():
        pq.write_table(to_table('Game', round_of(roll(6, 5))), FOLDER / 'before_perfect.parquet')
    # No schema, nothing rolled and nobody watching all day
    old = [
        write(1, False, [seat('joe', 0, '', []), seat('pete', 0, '', [])], [], number=float),
        write(2, False, [seat('joe', 0, '', []), seat('pete', 0, '', [])], [], number=float),
        write(3, True, [seat('joe', 1, 'WINNER', []), seat('', 0, 'SIP_DRINK', [])], [], number=float),
    ]
    pq.write_table(pa.Table.from_pylist(old), FOLDER / 'from_2023.parquet')


if __name__ == '__main__':
    main()
