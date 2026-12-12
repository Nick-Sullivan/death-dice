import uuid

import pytest
from domain_models.commands import CreateConnectionCommand, CreateGameCommand, CreateSessionIdCommand, JoinGameCommand
from mediator import mediator


@pytest.fixture
def case(given_user_has_session):
    case = given_user_has_session
    # Game A: this user plus a second player
    case.with_second_session()
    case.game_a = case.with_game(session_id=case.second_session_id)
    case.with_game(case.session_id, case.game_a)
    # Game B: hosted by a third player
    third_connection = mediator.send(CreateConnectionCommand(uuid.uuid4())).connection_id
    third_session = mediator.send(CreateSessionIdCommand(third_connection))
    case.game_b = mediator.send(CreateGameCommand(third_session)).id
    # This user moves to game B
    mediator.send(JoinGameCommand(case.session_id, case.game_b))
    yield case


def test_it_joins_the_new_game(case, game_store):
    game = game_store.get(case.game_b)
    assert case.session_id in [p.id for p in game.players]


def test_it_leaves_the_old_game(case, game_store):
    game = game_store.get(case.game_a)
    assert case.session_id not in [p.id for p in game.players]
    assert len(game.players) == 1


def test_session_points_at_the_new_game(case, session_store):
    assert session_store.get(case.session_id).game_id == case.game_b
