"""B knows A's session id (the old broadcast leaked it) and sends it in requests from B's connection.

The server must act on the session bound to the connection, never the one in the body.
"""

import json

import pytest
from api import destroy_session, roll_dice, set_nickname, start_spectating
from domain_models import public_player_id
from domain_models.commands import NewRoundCommand
from mediator import mediator


def request(connection_id, **data):
    return {'requestContext': {'connectionId': connection_id}, 'body': json.dumps({'data': data})}


@pytest.fixture
def case(given_two_player_game):
    mediator.send(NewRoundCommand(given_two_player_game.session_id))
    yield given_two_player_game


def players(game_store, case):
    return {p.id: p for p in game_store.get(case.game_id).players}


def test_rolling_as_someone_else_rolls_for_yourself(case, game_store):
    roll_dice(request(case.second_connection_id, sessionId=case.session_id), None)

    by_id = players(game_store, case)
    assert by_id[case.session_id].rolls == []
    assert by_id[case.second_session_id].rolls != []


def test_cannot_rename_someone_else(case, session_store):
    set_nickname(request(case.second_connection_id, sessionId=case.session_id, nickname='Hacked'), None)

    assert session_store.get(case.session_id).nickname == 'AVERAGE_JOE'
    assert session_store.get(case.second_session_id).nickname == 'Hacked'


def test_cannot_make_someone_else_spectate(case, game_store):
    start_spectating(request(case.second_connection_id, sessionId=case.session_id), None)

    game = game_store.get(case.game_id)
    assert [p.id for p in game.players] == [case.session_id]
    assert [s.id for s in game.spectators] == [case.second_session_id]


def test_cannot_destroy_someone_elses_session(case, session_store):
    destroy_session(request(case.second_connection_id, sessionId=case.session_id), None)

    assert session_store.get(case.session_id) is not None


def test_a_connection_without_a_session_is_refused(case, game_store):
    before = game_store.get(case.game_id).version

    response = roll_dice(request('unknown-connection', sessionId=case.session_id), None)

    assert response['statusCode'] == 403
    assert game_store.get(case.game_id).version == before


def test_the_game_state_shows_public_ids_only(case, client_notifier):
    client_notifier.clear(case.connection_id)
    roll_dice(request(case.connection_id), None)

    states = [n['data'] for n in client_notifier.notifications[case.connection_id] if n['action'] == 'gameState']
    ids = {p['id'] for s in states for p in s['players'] + s['spectators']}
    assert ids == {public_player_id(case.session_id), public_player_id(case.second_session_id)}
    assert case.session_id not in json.dumps(states)
    assert case.second_session_id not in json.dumps(states)
