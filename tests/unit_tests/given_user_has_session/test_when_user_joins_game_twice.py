import pytest


@pytest.fixture
def case(given_user_has_session):
    case = given_user_has_session
    case.with_second_session()
    game_id = case.with_game(session_id=case.second_session_id)
    case.with_game(case.session_id, game_id)
    case.with_game(case.session_id, game_id)
    yield case


def test_it_only_adds_the_player_once(case, game_store):
    game = game_store.get(case.game_id)
    assert [p.id for p in game.players].count(case.session_id) == 1
    assert len(game.players) == 2
