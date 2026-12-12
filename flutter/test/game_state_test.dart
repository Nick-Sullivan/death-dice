import 'dart:convert';

import 'package:death_dice/model/game_state.dart';
import 'package:flutter_test/flutter_test.dart';

/// A `gameState` message's `data`, shaped like the server's
/// `NotifyGameStateHandler` output.
Map<String, dynamic> serverGameState() => {
      'gameId': 'ABCD',
      'players': [
        {
          'id': 'player-1',
          'nickname': 'Mr Eleven',
          'turnFinished': true,
          'winCount': 3,
          'rollResult': 'WINNER',
          'connectionStatus': 'CONNECTED',
          'rollTotal': 11,
          'diceValue': jsonEncode([
            {'id': 'D6', 'value': 6, 'is_death_dice': false},
            {'id': 'D6', 'value': 5, 'is_death_dice': false},
            {'id': 'D4', 'value': 2, 'is_death_dice': true},
          ]),
        },
        {
          // Hasn't rolled yet: no rollTotal or diceValue, empty rollResult
          'id': 'player-2',
          'nickname': 'Roib',
          'turnFinished': false,
          'winCount': 0,
          'rollResult': '',
          'connectionStatus': 'PENDING_TIMEOUT',
        },
      ],
      'spectators': [
        {'id': 'spectator-1', 'nickname': 'Angus'},
      ],
      'round': {'complete': false},
    };

void main() {
  test('parses the game, round and spectators', () {
    final state = GameState.fromJson(serverGameState());

    expect(state.gameId, 'ABCD');
    expect(state.round.isComplete, isFalse);
    expect(state.spectators.single.id, 'spectator-1');
    expect(state.spectators.single.nickname, 'Angus');
  });

  test('parses a player who has rolled, including the death dice', () {
    final player = GameState.fromJson(serverGameState()).players.first;

    expect(player.id, 'player-1');
    expect(player.isTurnFinished, isTrue);
    expect(player.winCount, 3);
    expect(player.rollResult, RollResult.winner);
    expect(player.rollTotal, 11);
    expect(player.diceRolls.map((r) => r.dice), [Dice.d6, Dice.d6, Dice.d4]);
    expect(player.diceRolls.map((r) => r.value), [6, 5, 2]);
  });

  test('parses a player who has not rolled yet', () {
    final player = GameState.fromJson(serverGameState()).players.last;

    expect(player.rollResult, RollResult.none);
    expect(player.rollTotal, isNull);
    expect(player.diceRolls, isEmpty);
  });

  test('every server roll result has a client equivalent', () {
    // Mirrors RollResultNote in lambda/game/layer/python/domain_models/roll_result.py
    const serverValues = [
      '', 'DUAL_WIELD', 'HEAD_ON_TABLE', 'FINISH_DRINK', 'POOL', 'SIP_DRINK',
      'SHOWER', 'THREE_WAY_TIE', 'TIE', 'UH_OH', 'WINNER', 'WISH_PURCHASE',
      'COCKRING_HANDS',
    ];
    for (final value in serverValues) {
      expect(RollResult.getByValue(value).value, value);
    }
  });
}
