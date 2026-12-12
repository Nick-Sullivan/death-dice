from unittest.mock import patch

import pytest
from domain_models.commands import DecideDiceValuesCommand
from mediator import mediator


@pytest.fixture(autouse=True)
def always_roll_one():
    with patch('domain_models.dice.randint', return_value=0):  # index 0 = value 1
        yield


def test_rigged_names_get_rigged_dice_when_enabled(monkeypatch):
    monkeypatch.setenv('RIGGED_DICE_ENABLED', 'true')
    roll = mediator.send(DecideDiceValuesCommand([], 0, 'DUAL'))
    assert roll.values == [2, 2]


def test_rigged_names_get_random_dice_when_disabled(monkeypatch):
    monkeypatch.setenv('RIGGED_DICE_ENABLED', 'false')
    roll = mediator.send(DecideDiceValuesCommand([], 0, 'DUAL'))
    assert roll.values == [1, 1]


def test_rigged_dice_are_off_by_default(monkeypatch):
    monkeypatch.delenv('RIGGED_DICE_ENABLED', raising=False)
    roll = mediator.send(DecideDiceValuesCommand([], 0, 'DUAL'))
    assert roll.values == [1, 1]
