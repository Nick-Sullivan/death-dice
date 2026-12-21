import 'dart:convert';

import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/game/game_connection.dart';
import 'package:death_dice/game/game_state.dart';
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
  late List<int> reconnectAttempts;

  setUp(() {
    server = FakeServer();
    errors = [];
    reconnectAttempts = [];
    game = GameConnection(
      config,
      connect: server.connect,
      reconnectDelay: (attempt) {
        reconnectAttempts.add(attempt);
        return Duration.zero;
      },
    )..connect(errors.add);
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

  test('getSession also remembers our public player id', () async {
    final result = game.getSession();
    await settle();

    server.send({
      'action': 'getSession',
      'data': 'session-1',
      'playerId': 'public-1',
    });

    expect(await result, isTrue);
    expect(game.cache.sessionId, 'session-1');
    expect(game.cache.playerId, 'public-1');
  });

  test('an older server sends no player id', () async {
    final result = game.getSession();
    await settle();

    server.send({'action': 'getSession', 'data': 'session-1'});

    expect(await result, isTrue);
    expect(game.cache.playerId, isNull);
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

    test(
      'createPlayer sends the nickname, account and token, and resolves',
      () async {
        final result = game.createPlayer('Roib', 'account-1', 'id-token');
        await settle();
        expect(server.received.last, {
          'action': 'setNickname',
          'data': {
            'sessionId': 'session-1',
            'nickname': 'Roib',
            'accountId': 'account-1',
            'idToken': 'id-token',
          },
        });

        server.send({'action': 'setNickname', 'data': {}});
        expect(await result, isTrue);
      },
    );

    test('createPlayer without a token sends no idToken', () async {
      game.createPlayer('Roib', 'account-1', null);
      await settle();
      expect(
        (server.received.last['data'] as Map).containsKey('idToken'),
        isFalse,
      );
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

    Map<String, dynamic> stateMessage(String gameId, int version) => {
      'action': 'gameState',
      'data': {
        'gameId': gameId,
        'players': [],
        'spectators': [],
        'round': {'complete': false},
        'version': version,
      },
    };

    test('an older game state arriving late is ignored', () async {
      final versions = <int?>[];
      game.listenToGameState((state) => versions.add(state.version));

      server.send(stateMessage('ABCD', 5));
      server.send(stateMessage('ABCD', 4)); // overtaken by version 5
      server.send(stateMessage('ABCD', 6));
      await settle();

      expect(versions, [5, 6]);
      expect(game.cache.gameState?.version, 6);
    });

    test('joining another game starts counting versions again', () async {
      final versions = <int?>[];
      game.listenToGameState((state) => versions.add(state.version));

      server.send(stateMessage('ABCD', 9));
      server.send({'action': 'joinGame', 'data': 'WXYZ'});
      server.send(stateMessage('WXYZ', 0));
      await settle();

      expect(versions, [9, 0]);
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

  group('reliability', () {
    test('an API Gateway error (no action) is reported, not thrown', () async {
      server.send({
        'message': 'Internal server error',
        'connectionId': 'abc',
        'requestId': 'def',
      });
      await settle();

      expect(errors, ['Internal server error']);
    });

    test('an unknown action is ignored', () async {
      server.send({'action': 'somethingNewerThanThisApp', 'data': 1});
      await settle();

      expect(errors, isEmpty);
    });

    test('a reply nobody asked for does not crash', () async {
      server.send({'action': 'getSession', 'data': 'session-9'});
      server.send({'action': 'setNickname', 'data': {}});
      server.send({'action': 'joinGame', 'data': 'ABCD'});
      await settle();

      expect(game.cache.sessionId, 'session-9');
      expect(game.cache.gameId, 'ABCD');
    });

    test('a failed join resolves false instead of hanging', () async {
      final joined = game.joinGame('NOPE');
      await settle();

      server.send({'action': 'joinGame', 'error': 'Unable to join game: NOPE'});

      expect(await joined, isFalse);
      expect(errors, ['Unable to join game: NOPE']);
    });

    test('a failed nickname resolves false instead of hanging', () async {
      final named = game.createPlayer('x', 'account-1', null);
      await settle();

      server.send({'action': 'setNickname', 'error': 'Invalid nickname'});

      expect(await named, isFalse);
    });

    test('a connection error is handled, then it reconnects', () async {
      server.connections.last.foreign.sink.addError(Exception('no network'));
      await server.hangUp();
      await settle();

      expect(server.connections, hasLength(2));
    });

    test(
      'repeated failures back off, and a message resets the backoff',
      () async {
        await server.hangUp();
        await settle();
        await server.hangUp();
        await settle();
        expect(reconnectAttempts, [1, 2]);

        server.send({'action': 'getSession', 'data': 'session-1'});
        await settle();
        await server.hangUp();
        await settle();

        expect(reconnectAttempts, [1, 2, 1]);
      },
    );

    test('close() during a reconnect wait stops the reconnect', () async {
      final slow = FakeServer();
      final slowGame = GameConnection(
        config,
        connect: slow.connect,
        reconnectDelay: (_) => const Duration(milliseconds: 50),
      )..connect((_) {});

      await slow.hangUp();
      await settle();
      slowGame.close();
      await Future<void>.delayed(const Duration(milliseconds: 100));

      expect(slow.connections, hasLength(1));
    });

    test(
      'a request while reconnecting resolves false instead of hanging',
      () async {
        final slow = FakeServer();
        final slowGame = GameConnection(
          config,
          connect: slow.connect,
          reconnectDelay: (_) => const Duration(minutes: 1),
        )..connect((_) {});
        await slow.hangUp();
        await settle();

        expect(await slowGame.destroySession('account-1'), isFalse);
        expect(await slowGame.joinGame('ABCD'), isFalse);
        slowGame.close(); // cancels the pending reconnect
      },
    );

    test('close() while reconnecting still reports the disconnect', () async {
      final slow = FakeServer();
      final slowGame = GameConnection(
        config,
        connect: slow.connect,
        reconnectDelay: (_) => const Duration(minutes: 1),
      )..connect((_) {});
      var disconnected = false;
      slowGame.listenToDisconnect(() => disconnected = true);
      await slow.hangUp();
      await settle();

      slowGame.close();

      expect(disconnected, isTrue);
    });

    test('the default backoff doubles from half a second up to 30s', () {
      expect([1, 2, 3, 4, 6, 7, 10].map(GameConnection.defaultReconnectDelay), [
        const Duration(milliseconds: 500),
        const Duration(seconds: 1),
        const Duration(seconds: 2),
        const Duration(seconds: 4),
        const Duration(seconds: 16),
        const Duration(seconds: 30),
        const Duration(seconds: 30),
      ]);
    });
  });
}
