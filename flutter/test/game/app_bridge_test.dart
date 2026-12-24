import 'dart:convert';

import 'package:death_dice/game/app_bridge.dart';
import 'package:flutter_test/flutter_test.dart';

/// Answers like the app would, and remembers what it was asked to do.
class FakeHost implements AppHost {
  final calls = <String>[];
  bool tokenFails = false;
  Map<String, Object>? canSwitch;

  @override
  Future<String> email() async => 'nick@example.com';

  @override
  Future<String> idToken() async {
    if (tokenFails) throw Exception('session expired');
    return 'jwt';
  }

  @override
  Future<Map<String, dynamic>> stats() async => {'dice_rolled': 7};

  @override
  Future<void> wake(bool on) async => calls.add('wake $on');

  @override
  Future<void> logOut() async => calls.add('logout');

  @override
  Future<Map<String, Object>?> servers() async => canSwitch;

  @override
  Future<void> useServer(String name) async => calls.add('server $name');
}

/// A bridge whose replies land in [replies], decoded from the script it runs.
({AppBridge bridge, FakeHost host, List<Map<String, dynamic>> replies}) make() {
  final host = FakeHost();
  final replies = <Map<String, dynamic>>[];
  final bridge = AppBridge(host, (script) async {
    const start = 'window.ddApp && window.ddApp.receive(';
    expect(script, startsWith(start));
    replies.add(jsonDecode(script.substring(start.length, script.length - 1)));
  });
  return (bridge: bridge, host: host, replies: replies);
}

void main() {
  test('hands the page an ID token for setNickname', () async {
    final t = make();
    await t.bridge.onMessage('{"id":1,"type":"token"}');
    expect(t.replies, [
      {
        'id': 1,
        'ok': true,
        'data': {'idToken': 'jwt'},
      },
    ]);
  });

  test('says who is logged in, and passes the stats through', () async {
    final t = make();
    await t.bridge.onMessage('{"id":1,"type":"hello"}');
    await t.bridge.onMessage('{"id":2,"type":"stats"}');
    expect(t.replies[0]['data'], {'email': 'nick@example.com'});
    expect(t.replies[1]['data'], {'dice_rolled': 7});
  });

  test('offers the servers only to accounts that may switch', () async {
    final t = make();
    await t.bridge.onMessage('{"id":1,"type":"hello"}');
    t.host.canSwitch = {
      'current': 'production',
      'choices': [
        {'name': 'production', 'label': 'Production'},
        {'name': 'stage', 'label': 'Stage'},
      ],
    };
    await t.bridge.onMessage('{"id":2,"type":"hello"}');
    expect(t.replies[0]['data'], {'email': 'nick@example.com'});
    expect(t.replies[1]['data']['servers']['current'], 'production');
    expect(t.replies[1]['data']['servers']['choices'], hasLength(2));
  });

  test('switches server by name; without one it refuses', () async {
    final t = make();
    await t.bridge.onMessage('{"id":1,"type":"server","data":"stage"}');
    await t.bridge.onMessage('{"id":2,"type":"server"}');
    expect(t.host.calls, ['server stage']);
    expect(t.replies.map((r) => r['ok']), [true, false]);
  });

  test('turns the wake lock on and off, and logs out', () async {
    final t = make();
    await t.bridge.onMessage('{"id":1,"type":"wake","data":true}');
    await t.bridge.onMessage('{"id":2,"type":"wake","data":false}');
    await t.bridge.onMessage('{"id":3,"type":"logout"}');
    expect(t.host.calls, ['wake true', 'wake false', 'logout']);
    expect(t.replies.map((r) => r['ok']), [true, true, true]);
    expect(t.replies.first.containsKey('data'), isFalse);
  });

  test('a failure goes back to the page as an error, not a crash', () async {
    final t = make()..host.tokenFails = true;
    await t.bridge.onMessage('{"id":4,"type":"token"}');
    expect(t.replies.single['id'], 4);
    expect(t.replies.single['ok'], false);
    expect(t.replies.single['error'], contains('session expired'));
  });

  test('unknown requests get an error; junk gets nothing', () async {
    final t = make();
    await t.bridge.onMessage('{"id":5,"type":"selfDestruct"}');
    await t.bridge.onMessage('not json');
    await t.bridge.onMessage('{"type":"token"}');
    expect(t.replies.length, 1);
    expect(t.replies.single['ok'], false);
  });

  test('a page that has gone away does not break the app', () async {
    final bridge = AppBridge(FakeHost(), (_) async => throw Exception('gone'));
    await bridge.onMessage('{"id":1,"type":"hello"}'); // completes quietly
  });
}
