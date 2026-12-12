import 'dart:convert';

import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/game/game_connection.dart';
import 'package:death_dice/model/game_state.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:stream_channel/stream_channel.dart';

const config = AppConfig(
  websocketUrl: 'wss://game.test/production',
  analyticsUrl: 'https://analytics.test/v1',
  cognitoUserPool: 'pool',
  cognitoClientId: 'client',
);

/// Plays the game server: one fake channel per connection the app opens.
class FakeServer {
  final connections = <StreamChannelController<dynamic>>[];
  final uris = <Uri>[];
  final received = <Map<String, dynamic>>[];

  StreamChannel<dynamic> connect(Uri uri) {
    uris.add(uri);
    final controller = StreamChannelController<dynamic>();
    controller.foreign.stream.listen(
      (message) => received.add(jsonDecode(message as String)),
    );
    connections.add(controller);
    return controller.local;
  }

  void send(Map<String, dynamic> message) =>
      connections.last.foreign.sink.add(jsonEncode(message));

  /// The server side hangs up, as API Gateway does on idle timeouts.
  Future<void> hangUp() => connections.last.foreign.sink.close();
}

void main() {
  late FakeServer server;
  late GameConnection game;
  late List<String> errors;

  setUp(() {
    server = FakeServer();
    errors = [];
    game = GameConnection(config, connect: server.connect)..connect(errors.add);
  });

  Future<void> settle() => pumpEventQueue();

  test('connects to the configured websocket URL', () {
    expect(server.uris, [Uri.parse('wss://game.test/production')]);
  });

  test('getSession asks for a session and remembers the id', () async {
    final result = game.getSession();
    await settle();
    expect(server.received.last, {'action': 'getSession'});

    server.send({'action': 'getSession', 'data': 'session-1'});

    expect(await result, isTrue);
    expect(game.cache.sessionId, 'session-1');
  });

  test('setSession resolves false when the server rejects the id', () async {
    final result = game.setSession('old-session');
    await settle();
    expect(server.received.last, {
      'action': 'setSession',
      'data': {'sessionId': 'old-session'},
    });

    server.send({'action': 'setSession', 'error': 'Invalid session ID'});

    expect(await result, isFalse);
  });

  group('with a session', () {
    setUp(() async {
      final session = game.getSession();
      await settle();
      server.send({'action': 'getSession', 'data': 'session-1'});
      await session;
    });

    test('createPlayer sends the nickname and account, and resolves', () async {
      final result = game.createPlayer('Roib', 'account-1');
      await settle();
      expect(server.received.last, {
        'action': 'setNickname',
        'data': {
          'sessionId': 'session-1',
          'nickname': 'Roib',
          'accountId': 'account-1',
        },
      });

      server.send({'action': 'setNickname', 'data': {}});
      expect(await result, isTrue);
    });

    test('createGame and joinGame resolve with the game id', () async {
      final created = game.createGame();
      await settle();
      expect(server.received.last, {
        'action': 'createGame',
        'data': {'sessionId': 'session-1'},
      });
      server.send({'action': 'joinGame', 'data': 'ABCD'});
      expect(await created, isTrue);
      expect(game.cache.gameId, 'ABCD');

      final joined = game.joinGame('WXYZ');
      await settle();
      expect(server.received.last, {
        'action': 'joinGame',
        'data': {'sessionId': 'session-1', 'gameId': 'WXYZ'},
      });
      server.send({'action': 'joinGame', 'data': 'WXYZ'});
      expect(await joined, isTrue);
      expect(game.cache.gameId, 'WXYZ');
    });

    test('game actions carry the session id', () async {
      game
        ..newRound()
        ..rollDice()
        ..startSpectating()
        ..stopSpectating();
      await settle();

      expect(server.received.skip(1).toList(), [
        for (final action in [
          'newRound',
          'rollDice',
          'startSpectating',
          'stopSpectating',
        ])
          {
            'action': action,
            'data': {'sessionId': 'session-1'},
          },
      ]);
    });

    test('a gameState message reaches the listener, parsed', () async {
      GameState? latest;
      game.listenToGameState((state) => latest = state);

      server.send({
        'action': 'gameState',
        'data': {
          'gameId': 'ABCD',
          'players': [
            {
              'id': 'session-1',
              'nickname': 'Roib',
              'turnFinished': false,
              'winCount': 0,
              'rollResult': '',
            },
          ],
          'spectators': [],
          'round': {'complete': false},
        },
      });
      await settle();

      expect(latest?.gameId, 'ABCD');
      expect(latest?.players.single.nickname, 'Roib');
      expect(game.cache.gameState, same(latest));
    });

    test('a server error goes to the error callback', () async {
      server.send({'action': 'joinGame', 'error': 'Unable to join game: NOPE'});
      await settle();

      expect(errors, ['Unable to join game: NOPE']);
    });

    test(
      'when the server hangs up, it reconnects and resumes the session',
      () async {
        await server.hangUp();
        await settle();

        expect(server.connections, hasLength(2));
        expect(server.received.last, {
          'action': 'setSession',
          'data': {'sessionId': 'session-1'},
        });
      },
    );

    test(
      'after close(), a hang-up is reported instead of reconnecting',
      () async {
        var disconnected = false;
        game.listenToDisconnect(() => disconnected = true);

        game.close();
        await settle();

        expect(disconnected, isTrue);
        expect(server.connections, hasLength(1));
        expect(game.cache.sessionId, isNull);
      },
    );
  });
}
