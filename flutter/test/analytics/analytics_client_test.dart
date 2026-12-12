import 'dart:convert';

import 'package:death_dice/analytics/analytics_client.dart';
import 'package:death_dice/config/app_config.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const config = AppConfig(
  websocketUrl: 'wss://example.test/production',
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

  test('parses the stats, with missing ones as 0', () async {
    final client = AnalyticsClient(
      config,
      FakeTokens(),
      MockClient(
        (_) async => http.Response(
          jsonEncode({
            'dice_rolled': 3758,
            'games_played': 46,
            'outcome_winner': 120,
            'outcome_sip_drink': 300,
          }),
          200,
        ),
      ),
    );

    final stats = await client.getStatistics('nick', 'account-1');

    expect(stats.diceRolled, 3758);
    expect(stats.gamesPlayed, 46);
    expect(stats.outcomeWinner, 120);
    expect(stats.outcomeSipDrink, 300);
    expect(stats.outcomePool, 0);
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
