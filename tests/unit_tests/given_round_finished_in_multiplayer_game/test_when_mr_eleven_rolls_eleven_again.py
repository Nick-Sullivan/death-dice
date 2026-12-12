import pytest
from domain_models import RollResultNote


@pytest.fixture
def case(given_user_has_session):
    case = given_user_has_session
    case.with_nickname('MR_ELEVEN')  # rigged to roll 6,5
    case.with_second_session()
    case.with_second_nickname('AVERAGE_JOE')
    case.with_game()
    case.with_game(session_id=case.second_session_id, game_id=case.game_id)
    case.with_new_round()
    case.with_rolled_dice()
    case.with_second_rolled_dice()  # round 1 finishes, MR_ELEVEN becomes Mr Eleven
    case.with_new_round()
    case.with_rolled_dice()  # round 2, the other player hasn't rolled yet
    yield case


def test_mr_eleven_is_tracked_by_player_id(case, game_store):
    game = game_store.get(case.game_id)
    assert game.mr_eleven == case.session_id


def test_mr_eleven_wins_immediately(case, game_store):
    game = game_store.get(case.game_id)
    mr_eleven = next(p for p in game.players if p.id == case.session_id)
    assert mr_eleven.outcome == RollResultNote.WINNER
