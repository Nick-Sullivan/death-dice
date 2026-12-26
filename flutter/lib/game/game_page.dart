import 'dart:async';

import 'package:death_dice/account/log_in_screen.dart';
import 'package:death_dice/app/server_host.dart';
import 'package:death_dice/app/services_scope.dart';
import 'package:death_dice/app/theme.dart';
import 'package:death_dice/config/server.dart';
import 'package:death_dice/game/app_bridge.dart';
import 'package:death_dice/storage/keys.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:url_launcher/url_launcher.dart';
import 'package:wakelock_plus/wakelock_plus.dart';
import 'package:webview_flutter/webview_flutter.dart';
import 'package:webview_flutter_android/webview_flutter_android.dart';

/// The game: website2, full screen, logged in.
///
/// The page talks to the app over the `DeathDiceApp` channel ([AppBridge]):
/// it gets a fresh ID token for every `setNickname`, so the server attaches
/// this account, and asks for stats, the wake lock and logging out.
class GamePage extends StatefulWidget {
  const GamePage({super.key});

  @override
  State<GamePage> createState() => _GamePageState();
}

class _GamePageState extends State<GamePage> implements AppHost {
  late final services = ServicesScope.of(context);
  late final Uri site = Uri.parse(services.config.websiteUrl);
  late final WebViewController controller;
  late final AppBridge bridge;
  bool failed = false;

  @override
  void initState() {
    super.initState();
    controller = WebViewController();
    bridge = AppBridge(this, controller.runJavaScript);
    controller
      ..setJavaScriptMode(JavaScriptMode.unrestricted)
      ..setBackgroundColor(Pixel.night)
      ..addJavaScriptChannel(
        'DeathDiceApp',
        onMessageReceived: (m) => bridge.onMessage(m.message),
      )
      ..setNavigationDelegate(
        NavigationDelegate(
          onNavigationRequest: _navigate,
          onPageFinished: (_) => _ready(),
          onWebResourceError: (e) {
            if (!(e.isForMainFrame ?? false) || !mounted) return;
            setState(() => failed = true);
            _ready();
          },
        ),
      );
    final android = controller.platform;
    if (android is AndroidWebViewController) {
      android.setMediaPlaybackRequiresUserGesture(false); // the game's sounds
      AndroidWebViewController.enableDebugging(kDebugMode); // chrome://inspect
    }
    controller.loadRequest(site);
  }

  @override
  void dispose() {
    WakelockPlus.disable();
    super.dispose();
  }

  /// Only our own site loads in here (it holds the ID token); any other link
  /// opens in the phone's browser.
  NavigationDecision _navigate(NavigationRequest request) {
    final uri = Uri.tryParse(request.url);
    if (uri == null) return NavigationDecision.prevent;
    final web = uri.scheme == 'http' || uri.scheme == 'https';
    if (web && uri.origin == site.origin) return NavigationDecision.navigate;
    if (web || uri.scheme == 'mailto') {
      launchUrl(uri, mode: LaunchMode.externalApplication);
    }
    return NavigationDecision.prevent;
  }

  /// There's something to see: the loading screen can go.
  void _ready() {
    if (mounted) services.loading.value = false;
  }

  void _retry() {
    services.loading.value = true;
    setState(() => failed = false);
    controller.loadRequest(site);
  }

  /// Android back: the page closes a panel or opens its menu; in the lobby,
  /// the app closes.
  Future<void> _back() async {
    Object? handled;
    try {
      handled = await controller.runJavaScriptReturningResult(
        '!!(window.ddApp && window.ddApp.back())',
      );
    } on Object {
      handled = false;
    }
    if (handled == true || handled == 'true') return;
    await SystemNavigator.pop();
  }

  String get _username => services.store.read(usernameKey);

  @override
  Future<String> email() async {
    // The page asks as soon as its lobby is up, often well before everything it
    // links to has loaded (onPageFinished). A moment for it to draw the answer.
    Timer(const Duration(milliseconds: 150), _ready);
    return services.store.read(accountEmailKey);
  }

  @override
  Future<String> idToken() => services.cognito.getIdToken(_username);

  @override
  Future<Map<String, dynamic>> stats() => services.analytics.getStatistics(
    _username,
    services.store.read(accountIdKey),
  );

  @override
  Future<void> wake(bool on) => WakelockPlus.toggle(enable: on);

  @override
  Future<void> logOut() async {
    await WakelockPlus.disable();
    await services.cognito.signOut();
    await services.store.delete(usernameKey);
    await services.store.delete(accountIdKey);
    await services.store.delete(accountEmailKey);
    // After the page has had its answer.
    Timer(const Duration(milliseconds: 100), () {
      if (!mounted) return;
      Navigator.pushReplacement(
        context,
        MaterialPageRoute(builder: (context) => const LogInScreen()),
      );
    });
  }

  @override
  Future<Map<String, Object>?> servers() async {
    final current = services.config.server;
    if (services.servers.length < 2) return null;
    // Only developers ever get off production, so anyone there may go back.
    if (current == Server.production) {
      try {
        if (!(await services.cognito.groups()).contains('developers')) {
          return null;
        }
      } on Object {
        return null;
      }
    }
    return {
      'current': current.name,
      'choices': [
        for (final s in services.servers) {'name': s.name, 'label': s.label},
      ],
    };
  }

  @override
  Future<void> useServer(String name) async {
    final server = services.servers.byName(name);
    if (server == services.config.server) return;
    await WakelockPlus.disable();
    // After the page has had its answer.
    Timer(const Duration(milliseconds: 100), () {
      if (mounted) services.switchServer(server);
    });
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) _back();
      },
      child: Scaffold(
        backgroundColor: Pixel.night,
        body: SafeArea(
          child: failed
              ? Unreachable(
                  server: services.config.server,
                  onRetry: _retry,
                  onProduction: services.servers.contains(Server.production)
                      ? () => services.switchServer(Server.production)
                      : null,
                )
              : _webView(),
        ),
      ),
    );
  }

  /// Hybrid composition on Android: the default (texture) mode can show
  /// nothing at all under Impeller, though the page is running.
  Widget _webView() {
    final android = controller.platform;
    if (android is! AndroidWebViewController) {
      return WebViewWidget(controller: controller);
    }
    return WebViewWidget.fromPlatformCreationParams(
      params: AndroidWebViewWidgetCreationParams(
        controller: android,
        displayWithHybridComposition: true,
      ),
    );
  }
}
