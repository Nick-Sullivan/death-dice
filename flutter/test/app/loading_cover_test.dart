import 'dart:async';

import 'package:death_dice/app/loading_cover.dart';
import 'package:death_dice/app/server_host.dart';
import 'package:death_dice/config/server.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  testWidgets('one loading screen from launch until the login screen is up', (
    tester,
  ) async {
    SharedPreferences.setMockInitialValues({});
    final settings = Completer<http.Response>();
    await tester.pumpWidget(
      ServerHost(
        prefs: await SharedPreferences.getInstance(),
        client: MockClient((_) => settings.future),
        servers: Server.values,
        versionCode: 2000,
      ),
    );
    expect(find.byType(LoadingDice), findsOneWidget, reason: 'first frame');
    final dice = tester.state(find.byType(Image).first);

    settings.complete(
      http.Response(
        '{"analyticsUrl":"https://analytics.test","cognitoUserPool":'
        '"ap-southeast-2_x","cognitoClientId":"x","minVersionCode":0}',
        200,
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 1));
    expect(
      tester.state(find.byType(Image).first),
      same(dice),
      reason: 'the dice keep rolling while the app is built under them',
    );

    await tester.pumpAndSettle();
    expect(find.byType(LoadingDice), findsNothing);
    expect(find.text('Log in'), findsOneWidget);
  });

  testWidgets('it takes the taps while loading, and lets them through after', (
    tester,
  ) async {
    final loading = ValueNotifier(true);
    var taps = 0;
    await tester.pumpWidget(
      LoadingCover(
        loading: loading,
        child: GestureDetector(
          onTap: () => taps++,
          child: const ColoredBox(color: Colors.red),
        ),
      ),
    );
    await tester.tapAt(const Offset(20, 20));
    expect(taps, 0);

    loading.value = false;
    await tester.pumpAndSettle();
    await tester.tapAt(const Offset(20, 20));
    expect(taps, 1);

    loading.value = true;
    await tester.pumpAndSettle();
    expect(find.byType(LoadingDice), findsOneWidget);
  });
}
