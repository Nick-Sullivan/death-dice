import 'dart:async';
import 'dart:convert';

import 'package:death_dice/config/server.dart';
import 'package:http/http.dart' as http;
import 'package:shared_preferences/shared_preferences.dart';

/// Endpoints and IDs for the server the app is pointed at.
///
/// They come from the server's own site (`js/app-config.json`, written by
/// terraform), so rebuilding stage never needs a new app build. The last good
/// copy is kept for when the site can't be reached.
///
/// A debug build can load the game from somewhere else with
/// `--dart-define=WEBSITE_URL=...` (`mise run flutter:install --local` does);
/// logging in and stats still use the chosen server.
class AppConfig {
  const AppConfig({
    required this.server,
    required this.websiteUrl,
    required this.analyticsUrl,
    required this.cognitoUserPool,
    required this.cognitoClientId,
    this.minVersionCode = 0,
  });

  final Server server;

  /// The game: website2, which the app shows logged in. It finds its own
  /// websocket (its `js/terraform.js`).
  final String websiteUrl;
  final String analyticsUrl;
  final String cognitoUserPool;
  final String cognitoClientId;

  /// Older app builds (lower versionCode) must update before they can play:
  /// how the backend stops supporting old apps. Raised by hand in terraform.
  final int minVersionCode;

  static const _websiteOverride = String.fromEnvironment('WEBSITE_URL');

  static String _cacheKey(Server server) => 'APP_CONFIG.${server.name}';

  /// Throws if the site can't be reached and nothing was saved before.
  static Future<AppConfig> load(
    Server server,
    http.Client client,
    SharedPreferences prefs,
  ) async {
    String? text;
    try {
      final response = await client
          .get(Uri.parse('${server.site}js/app-config.json'))
          .timeout(const Duration(seconds: 10));
      if (response.statusCode == 200) {
        text = response.body;
        fromJson(server, text); // only save one that parses
        await prefs.setString(_cacheKey(server), text);
      }
    } on Object {
      text = null;
    }
    text ??= prefs.getString(_cacheKey(server));
    if (text == null) throw Exception("Can't reach ${server.label}");
    return fromJson(server, text);
  }

  static AppConfig fromJson(Server server, String text) {
    final json = jsonDecode(text) as Map<String, dynamic>;
    return AppConfig(
      server: server,
      websiteUrl: _websiteOverride.isNotEmpty ? _websiteOverride : server.site,
      analyticsUrl: json['analyticsUrl'] as String,
      cognitoUserPool: json['cognitoUserPool'] as String,
      cognitoClientId: json['cognitoClientId'] as String,
      minVersionCode: (json['minVersionCode'] as num?)?.toInt() ?? 0,
    );
  }
}
