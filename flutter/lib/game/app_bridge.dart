import 'dart:convert';

import 'package:flutter/foundation.dart';

/// What the game page can ask the app for (see website2/js/app.js).
abstract interface class AppHost {
  /// The logged-in account's email.
  Future<String> email();

  /// A Cognito ID token, refreshed first if it has expired.
  Future<String> idToken();

  /// The account's lifetime stats, as /statistics returns them.
  Future<Map<String, dynamic>> stats();

  /// Keep the screen on (or let it sleep again).
  Future<void> wake(bool on);

  /// Sign out and go back to the login screen.
  Future<void> logOut();

  /// The servers this account may switch between and the current one
  /// (`{current, choices: [{name, label}]}`), or null if it may not switch.
  Future<Map<String, Object>?> servers();

  /// Point the app at another server (by name): it reloads at that server's
  /// saved login, or its login screen.
  Future<void> useServer(String name);
}

/// The app's half of the page ↔ app channel.
///
/// The page posts `{id, type, data?}` on the `DeathDiceApp` channel; the app
/// answers by running `window.ddApp.receive({id, ok, data | error})` in it.
class AppBridge {
  AppBridge(this.host, this.runJavaScript);

  final AppHost host;

  /// Runs a script in the page (`WebViewController.runJavaScript`).
  final Future<void> Function(String script) runJavaScript;

  Future<void> onMessage(String text) async {
    final Map<String, dynamic> message;
    try {
      message = jsonDecode(text) as Map<String, dynamic>;
    } on Object {
      return; // not one of ours
    }
    final id = message['id'];
    if (id is! int) return;
    Map<String, Object?> reply;
    try {
      final data = await _answer(message['type'], message['data']);
      reply = {'id': id, 'ok': true, 'data': ?data};
    } on Object catch (e) {
      debugPrint('Game page asked for ${message['type']}: $e');
      reply = {'id': id, 'ok': false, 'error': '$e'};
    }
    try {
      await _reply(reply);
    } on Object catch (e) {
      debugPrint('Could not answer the game page: $e'); // it has gone
    }
  }

  Future<Object?> _answer(Object? type, Object? data) async {
    switch (type) {
      case 'hello':
        return {'email': await host.email(), 'servers': ?await host.servers()};
      case 'token':
        return {'idToken': await host.idToken()};
      case 'stats':
        return await host.stats();
      case 'wake':
        await host.wake(data == true);
        return null;
      case 'logout':
        await host.logOut();
        return null;
      case 'server':
        if (data is! String) throw ArgumentError('server needs a name');
        await host.useServer(data);
        return null;
      default:
        throw UnsupportedError('unknown request $type');
    }
  }

  // JSON is valid JavaScript, so the reply goes in as a literal.
  Future<void> _reply(Map<String, Object?> reply) => runJavaScript(
    'window.ddApp && window.ddApp.receive(${jsonEncode(reply)})',
  );
}
