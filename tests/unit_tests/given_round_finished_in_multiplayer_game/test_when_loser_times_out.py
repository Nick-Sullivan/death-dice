import pytest


@pytest.fixture
def case(given_two_player_game):
    given_two_player_game.with_new_round()
    given_two_player_game.with_rolled_dice()  # AVERAGE_JOE: 1,2 = 3, loses
    given_two_player_game.with_second_rolled_dice()  # ABOVE_AVERAGE_JOE: 5,4 = 9, wins
    given_two_player_game.with_destroyed_connection()
    given_two_player_game.with_timed_out_session()
    yield given_two_player_game


def test_it_doesnt_count_the_finished_round_again(case, game_store):
    game = game_store.get(case.game_id)
    winner = next(p for p in game.players if p.id == case.second_session_id)
    assert winner.win_counter == 1
