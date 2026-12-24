import 'dart:convert';

import 'package:death_dice/analytics/analytics_client.dart';
import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/config/server.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const config = AppConfig(
  server: Server.production,
  websiteUrl: 'https://example.test/deathdice/',
  analyticsUrl: 'https://analytics.test/v1',
  cognitoUserPool: 'pool',
  cognitoClientId: 'client',
);

/// Hands out a fixed token, and remembers who asked.
class FakeTokens implements IdTokenSource {
  final requestedFor = <String>[];

  @override
  Future<String> getIdToken(String username) async {
    requestedFor.add(username);
    return 'id-token-for-$username';
  }
}

void main() {
  test(
    'asks the statistics endpoint for the account, with the ID token',
    () async {
      late http.Request sent;
      final tokens = FakeTokens();
      final client = AnalyticsClient(
        config,
        tokens,
        MockClient((request) async {
          sent = request;
          return http.Response('{}', 200);
        }),
      );

      await client.getStatistics('nick@example.com', 'account-1');

      expect(sent.method, 'POST');
      expect(sent.url.toString(), 'https://analytics.test/v1/statistics');
      expect(sent.headers['Authorization'], 'id-token-for-nick@example.com');
      expect(sent.headers['Content-Type'], startsWith('application/json'));
      expect(jsonDecode(sent.body), {'account_id': 'account-1'});
      expect(tokens.requestedFor, ['nick@example.com']);
    },
  );

  test('hands back the stats exactly as the API sent them', () async {
    final body = {'dice_rolled': 3758, 'games_played': 46};
    final client = AnalyticsClient(
      config,
      FakeTokens(),
      MockClient((_) async => http.Response(jsonEncode(body), 200)),
    );

    expect(await client.getStatistics('nick', 'account-1'), body);
  });

  test('throws when the API fails', () {
    final client = AnalyticsClient(
      config,
      FakeTokens(),
      MockClient((_) async => http.Response('nope', 500)),
    );

    expect(client.getStatistics('nick', 'account-1'), throwsException);
  });
}
