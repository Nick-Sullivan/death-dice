import 'package:death_dice/app/server_host.dart';
import 'package:death_dice/config/server.dart';
import 'package:death_dice/storage/keys.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Serves each server's app-config.json, unless that server is [down].
http.Client sites({Set<Server> down = const {}}) => MockClient((request) async {
  final server = Server.values.firstWhere(
    (s) => request.url.toString().startsWith(s.site),
  );
  if (down.contains(server)) throw Exception('unreachable');
  return http.Response(
    '{"analyticsUrl":"https://analytics.test/${server.name}",'
    '"cognitoUserPool":"ap-southeast-2_${server.name}",'
    '"cognitoClientId":"client-${server.name}"}',
    200,
  );
});

Future<SharedPreferences> prefsWith(Map<String, Object> values) async {
  SharedPreferences.setMockInitialValues(values);
  return SharedPreferences.getInstance();
}

void main() {
  testWidgets('starts on production: its login screen, no server marker', (
    tester,
  ) async {
    final prefs = await prefsWith({});
    await tester.pumpWidget(ServerHost(prefs: prefs, client: sites()));
    await tester.pumpAndSettle();

    expect(find.text('Log in'), findsOneWidget);
    expect(find.text('Stage'), findsNothing);
    expect(find.text('Back to production'), findsNothing);
  });

  testWidgets('on stage the login says so, and goes back to production', (
    tester,
  ) async {
    final prefs = await prefsWith({serverKey: 'stage'});
    await tester.pumpWidget(ServerHost(prefs: prefs, client: sites()));
    await tester.pumpAndSettle();

    expect(find.text('Stage'), findsOneWidget);
    await tester.ensureVisible(find.text('Back to production'));
    await tester.tap(find.text('Back to production'));
    await tester.pumpAndSettle();

    expect(find.text('Log in'), findsOneWidget);
    expect(find.text('Stage'), findsNothing);
    expect(prefs.getString(serverKey), 'production');
  });

  testWidgets('a stage that is down offers retry and the way back', (
    tester,
  ) async {
    final prefs = await prefsWith({serverKey: 'stage'});
    await tester.pumpWidget(
      ServerHost(
        prefs: prefs,
        client: sites(down: {Server.stage}),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Try again'), findsOneWidget);
    await tester.tap(find.text('Back to production'));
    await tester.pumpAndSettle();
    expect(find.text('Log in'), findsOneWidget);
  });

  testWidgets('production down: retry only', (tester) async {
    final prefs = await prefsWith({});
    await tester.pumpWidget(
      ServerHost(
        prefs: prefs,
        client: sites(down: {Server.production}),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Try again'), findsOneWidget);
    expect(find.text('Back to production'), findsNothing);
    expect(find.byType(FilledButton), findsOneWidget);
  });
}
