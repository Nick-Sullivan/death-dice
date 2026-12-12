import pytest
from domain_models import SessionAction
from domain_models.commands import DestroyConnectionCommand
from mediator import mediator


@pytest.fixture
def disconnected(start_spectating, connection_id):
    mediator.send(DestroyConnectionCommand(connection_id))


def test_it_marks_the_session_pending(disconnected, session_id, session_store):
    assert session_store.get(session_id).modified_action == SessionAction.PENDING_TIMEOUT


def test_they_stay_a_spectator(disconnected, session_id, game_id, game_store):
    game = game_store.get(game_id)
    assert session_id in [s.id for s in game.spectators]
