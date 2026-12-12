import pytest
from domain_models.commands import RollDiceCommand
from mediator import mediator


@pytest.fixture
def versions(start_spectating, session_id, game_id, game_store):
    before = game_store.get(game_id).version
    mediator.send(RollDiceCommand(session_id))
    yield before, game_store.get(game_id).version


def test_it_doesnt_change_the_game(versions):
    before, after = versions
    assert before == after
