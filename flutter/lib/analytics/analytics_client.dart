import 'dart:convert';

import 'package:death_dice/config/app_config.dart';
import 'package:http/http.dart' as http;

/// Supplies the Cognito ID token the analytics API expects (CognitoClient in
/// the app, a fake in tests).
abstract interface class IdTokenSource {
  Future<String> getIdToken(String username);
}

/// The analytics API: each account's lifetime stats, as snake_case counts
/// (website2's stats panel reads them; a missing count is 0).
class AnalyticsClient {
  AnalyticsClient(AppConfig config, this.tokens, this.httpClient)
    : url = config.analyticsUrl;

  final String url;
  final IdTokenSource tokens;
  final http.Client httpClient;

  Future<Map<String, dynamic>> getStatistics(
    String username,
    String accountId,
  ) async {
    final token = await tokens.getIdToken(username);

    final response = await httpClient.post(
      Uri.parse('$url/statistics'),
      headers: <String, String>{
        'Content-Type': 'application/json; charset=UTF-8',
        'Authorization': token,
      },
      body: jsonEncode(<String, String>{'account_id': accountId}),
    );

    if (response.statusCode == 200) {
      return jsonDecode(response.body) as Map<String, dynamic>;
    } else {
      throw Exception('uh oh');
    }
  }
}
