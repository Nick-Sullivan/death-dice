import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/account/token_storage.dart';
import 'package:death_dice/analytics/analytics_client.dart';
import 'package:death_dice/app/app.dart';
import 'package:death_dice/app/services_scope.dart';
import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/game/game_connection.dart';
import 'package:death_dice/storage/local_store.dart';
import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final config = await AppConfig.load();
  final store = await LocalStore.open();
  final cognito = CognitoClient(config, TokenStorage(store.prefs));
  final analytics = AnalyticsClient(config, cognito, http.Client());
  runApp(
    ServicesScope(
      store: store,
      cognito: cognito,
      analytics: analytics,
      game: GameConnection(config),
      child: const MyApp(),
    ),
  );
}
