import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/game/game_state.dart';
import 'package:flutter/material.dart';
import 'package:stream_channel/stream_channel.dart';
import 'package:web_socket_channel/io.dart';

/// Opens the websocket to the game server (a fake channel in tests).
typedef ChannelConnector = StreamChannel<dynamic> Function(Uri uri);

StreamChannel<dynamic> _connectWebSocket(Uri uri) =>
    IOWebSocketChannel.connect(uri);

class GameCache {
  /// Secret: proves who we are when resuming (setSession). Never shown to others.
  String? sessionId;

  /// Public: how we appear in the game state. Null from servers older than
  /// the impersonation fix, which used session ids there instead.
  String? playerId;
  String? gameId;
  GameState? gameState;
}

/// The live connection to the game server: sessions, games and game state.
class GameConnection {
  GameConnection(
    AppConfig config, {
    ChannelConnector connect = _connectWebSocket,
    Duration Function(int attempt) reconnectDelay = defaultReconnectDelay,
  }) : gatewayUrl = config.websocketUrl,
       _connectChannel = connect,
       _reconnectDelay = reconnectDelay;

  /// Waits 0.5s, 1s, 2s, ... up to 30s between reconnect attempts, so a lost
  /// network doesn't turn into a tight reconnect loop.
  static Duration defaultReconnectDelay(int attempt) =>
      Duration(milliseconds: min(500 * pow(2, attempt - 1).toInt(), 30000));

  final String gatewayUrl;
  final ChannelConnector _connectChannel;
  final Duration Function(int attempt) _reconnectDelay;
  bool isConnected = false;
  GameCache cache = GameCache();
  Function(GameState)? gameStateCallback;
  Function()? disconnectCallback;
  late Function(String) errorCallback;
  late StreamChannel<dynamic> channel;
  bool _channelOpen = false;
  int _failedAttempts = 0;
  // Start resolved, so a reply nobody is waiting for is simply ignored.
  Completer<bool> sessionCompleter = Completer<bool>()..complete(false);
  Completer<bool> nicknameCompleter = Completer<bool>()..complete(false);
  Completer<bool> gameCompleter = Completer<bool>()..complete(false);

  void connect(Function(String) func) {
    debugPrint('connecting');
    errorCallback = func;
    channel = _connectChannel(Uri.parse(gatewayUrl));
    _channelOpen = true;
    channel.stream.listen(_onMessage, onError: _onError, onDone: _onDone);
    isConnected = true;
  }

  void _onMessage(dynamic message) {
    final Map map = json.decode(message);
    _failedAttempts = 0; // the connection works, so the next drop starts afresh

    // API Gateway's own errors ("Internal server error", "Forbidden", throttling)
    // have no action.
    final actionName = map['action'];
    if (actionName == null) {
      errorCallback(map['message']?.toString() ?? 'Unknown server error');
      return;
    }
    final action = GameAction.values.asNameMap()[actionName];
    if (action == null) {
      debugPrint('Ignoring unknown action $actionName');
      return;
    }
    debugPrint('action: $action');

    if (map.containsKey('error')) {
      // Resolve whoever is waiting, so a failed request never hangs.
      if (action == GameAction.setSession) {
        _resolve(sessionCompleter, false);
        return;
      }
      if (action == GameAction.setNickname) _resolve(nicknameCompleter, false);
      if (action == GameAction.joinGame) _resolve(gameCompleter, false);
      errorCallback(map['error']);
      return;
    }

    if (action == GameAction.getSession) {
      cache.sessionId = map['data'];
      cache.playerId = map['playerId'];
      _resolve(sessionCompleter, true);
    } else if (action == GameAction.setNickname) {
      _resolve(nicknameCompleter, true);
    } else if (action == GameAction.joinGame) {
      cache.gameId = map['data'];
      cache.gameState =
          null; // a new game (codes get reused) starts counting again
      _resolve(gameCompleter, true);
    } else if (action == GameAction.gameState) {
      final state = GameState.fromJson(map['data']);
      // Never go back to an older state of the game already on screen
      if (state.isOlderThan(cache.gameState)) {
        debugPrint('Ignoring game state v${state.version}');
        return;
      }
      cache.gameState = state;
      if (gameStateCallback != null) {
        gameStateCallback!(cache.gameState!);
      }
    } else if (action == GameAction.destroySession) {
      cache.sessionId = null;
      _resolve(sessionCompleter, true);
    }
  }

  void _resolve(Completer<bool> completer, bool value) {
    if (!completer.isCompleted) completer.complete(value);
  }

  void _onError(Object error) {
    // e.g. no network; the stream then closes and _onDone reconnects.
    debugPrint('websocket error: $error');
  }

  void _onDone() {
    _channelOpen = false;
    if (!isConnected) {
      if (disconnectCallback != null) {
        disconnectCallback!();
      }
      return;
    }
    _failedAttempts++;
    final delay = _reconnectDelay(_failedAttempts);
    debugPrint('connection closed, reconnecting in $delay');
    Future<void>.delayed(delay, () {
      if (!isConnected) return; // closed while we waited
      connect(errorCallback);
      if (cache.sessionId != null) {
        setSession(cache.sessionId!);
      }
    });
  }

  /// Sends a message, or drops it while reconnecting (the user can retry).
  bool _send(String message) {
    if (!_channelOpen) {
      debugPrint('not connected, dropping $message');
      return false;
    }
    channel.sink.add(message);
    return true;
  }

  /// Sends a request whose reply resolves [completer]; if it can't be sent,
  /// resolves it false straight away so nobody waits forever.
  Future<bool> _request(Completer<bool> completer, String message) {
    if (!_send(message)) _resolve(completer, false);
    return completer.future;
  }

  void listenToGameState(Function(GameState) func) {
    gameStateCallback = func;
  }

  void listenToDisconnect(Function() func) {
    disconnectCallback = func;
  }

  void close() {
    debugPrint("Closing websocket");
    cache = GameCache();
    isConnected = false;
    if (_channelOpen) {
      channel.sink.close(); // _onDone then reports the disconnect
    } else {
      disconnectCallback?.call(); // already down (e.g. mid-reconnect)
    }
  }

  Future<bool> setSession(String desiredSessionId) {
    debugPrint("Setting session");
    sessionCompleter = Completer();
    var message =
        "{\"action\": \"setSession\", \"data\": {\"sessionId\": \"$desiredSessionId\"}}";
    return _request(sessionCompleter, message);
  }

  Future<bool> getSession() {
    debugPrint("Getting session");
    sessionCompleter = Completer();
    var message = "{\"action\": \"getSession\"}";
    return _request(sessionCompleter, message);
  }

  /// The server attaches the account only if [idToken] proves it; without
  /// one, the player plays anonymously. `accountId` is still sent for
  /// backends that predate token checks.
  Future<bool> createPlayer(String name, String accountId, String? idToken) {
    debugPrint("Creating player");
    nicknameCompleter = Completer();
    var message = {
      "action": "setNickname",
      "data": {
        "sessionId": cache.sessionId,
        "nickname": name,
        "accountId": accountId,
        if (idToken != null) "idToken": idToken,
      },
    };
    return _request(nicknameCompleter, jsonEncode(message));
  }

  Future<bool> createGame() {
    debugPrint("Creating game");
    gameCompleter = Completer();
    var message = {
      "action": "createGame",
      "data": {"sessionId": cache.sessionId},
    };
    return _request(gameCompleter, jsonEncode(message));
  }

  Future<bool> joinGame(String code) {
    debugPrint("Joining game");
    gameCompleter = Completer();
    var message = {
      "action": "joinGame",
      "data": {"sessionId": cache.sessionId, "gameId": code},
    };
    return _request(gameCompleter, jsonEncode(message));
  }

  Future<bool> destroySession(String accountId) {
    debugPrint("Destroying player");
    sessionCompleter = Completer();
    var message =
        "{\"action\": \"destroySession\", \"data\": {\"sessionId\": \"${cache.sessionId}\"}}";
    return _request(sessionCompleter, message);
  }

  void newRound() {
    debugPrint("New round");
    var message =
        "{\"action\": \"newRound\", \"data\": {\"sessionId\": \"${cache.sessionId}\"}}";
    _send(message);
  }

  void rollDice() {
    debugPrint("Rolling dice");
    var message =
        "{\"action\": \"rollDice\", \"data\": {\"sessionId\": \"${cache.sessionId}\"}}";
    _send(message);
  }

  void startSpectating() {
    debugPrint("Starting spectating");
    var message =
        "{\"action\": \"startSpectating\", \"data\": {\"sessionId\": \"${cache.sessionId}\"}}";
    _send(message);
  }

  void stopSpectating() {
    debugPrint("Stopping spectating");
    var message =
        "{\"action\": \"stopSpectating\", \"data\": {\"sessionId\": \"${cache.sessionId}\"}}";
    _send(message);
  }
}
