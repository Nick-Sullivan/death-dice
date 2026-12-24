import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/account/token_storage.dart';
import 'package:death_dice/analytics/analytics_client.dart';
import 'package:death_dice/app/app.dart';
import 'package:death_dice/app/services_scope.dart';
import 'package:death_dice/app/theme.dart';
import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/config/server.dart';
import 'package:death_dice/storage/keys.dart';
import 'package:death_dice/storage/local_store.dart';
import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:shared_preferences/shared_preferences.dart';

/// Points the app at a server: loads its settings, builds its services, and
/// rebuilds the whole app when the server changes.
class ServerHost extends StatefulWidget {
  const ServerHost({super.key, required this.prefs, required this.client});

  final SharedPreferences prefs;
  final http.Client client;

  @override
  State<ServerHost> createState() => _ServerHostState();
}

class _ServerHostState extends State<ServerHost> {
  late Server server = Server.named(widget.prefs.getString(serverKey));
  AppConfig? config;
  bool failed = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      config = null;
      failed = false;
    });
    final wanted = server;
    try {
      final loaded = await AppConfig.load(wanted, widget.client, widget.prefs);
      if (mounted && server == wanted) setState(() => config = loaded);
    } on Object {
      if (mounted && server == wanted) setState(() => failed = true);
    }
  }

  void _switch(Server to) {
    widget.prefs.setString(serverKey, to.name);
    server = to;
    _load();
  }

  @override
  Widget build(BuildContext context) {
    final config = this.config;
    if (config == null) {
      return MaterialApp(
        title: 'Death Dice',
        theme: Pixel.theme(),
        home: failed
            ? Unreachable(
                server: server,
                onRetry: _load,
                onProduction: () => _switch(Server.production),
              )
            : const PixelScreen(child: AccountHeading(loading: true)),
      );
    }
    final cognito = CognitoClient(config, TokenStorage(widget.prefs));
    return ServicesScope(
      key: ValueKey(server),
      store: LocalStore.forServer(widget.prefs, server),
      cognito: cognito,
      analytics: AnalyticsClient(config, cognito, widget.client),
      config: config,
      switchServer: _switch,
      child: MyApp(key: ValueKey(server)),
    );
  }
}

/// The server (or the connection) is down. Off production, the way back.
class Unreachable extends StatelessWidget {
  const Unreachable({
    super.key,
    required this.server,
    required this.onRetry,
    required this.onProduction,
  });

  final Server server;
  final VoidCallback onRetry;
  final VoidCallback onProduction;

  @override
  Widget build(BuildContext context) {
    return PixelScreen(
      child: PixelCard(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const PixelTitle("Can't reach the table", size: 16),
            const SizedBox(height: 16),
            Text(
              server == Server.production
                  ? 'Check your connection.'
                  : 'Check your connection, or that ${server.label} is up.',
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 20),
            FilledButton(onPressed: onRetry, child: const Text('Try again')),
            if (server != Server.production)
              BackToProduction(onPressed: onProduction),
          ],
        ),
      ),
    );
  }
}

class BackToProduction extends StatelessWidget {
  const BackToProduction({super.key, required this.onPressed});

  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) =>
      TextButton(onPressed: onPressed, child: const Text('Back to production'));
}
