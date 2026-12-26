import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/analytics/analytics_client.dart';
import 'package:death_dice/app/loading_cover.dart';
import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/config/server.dart';
import 'package:death_dice/storage/local_store.dart';
import 'package:flutter/widgets.dart';

/// The app-wide services for the server the app is pointed at, built by
/// `ServerHost` and shared with every screen.
///
/// Like command-tower's SoundScope: screens read them with
/// `ServicesScope.of(context)` instead of a global service locator, and tests
/// can wrap a screen in a scope holding fakes.
class ServicesScope extends InheritedWidget {
  const ServicesScope({
    super.key,
    required this.store,
    required this.cognito,
    required this.analytics,
    required this.config,
    required this.servers,
    required this.switchServer,
    required this.loading,
    required super.child,
  });

  /// This server's keys (`LocalStore.forServer`).
  final LocalStore store;
  final CognitoClient cognito;
  final AnalyticsClient analytics;
  final AppConfig config;

  /// What this build may play on (`Server.forBuild`).
  final List<Server> servers;

  /// Points the app at another server: every screen is rebuilt, starting at
  /// that server's saved login (or its login screen).
  final void Function(Server server) switchServer;

  /// Whether the loading screen covers the app ([LoadingCover]). A screen that's
  /// ready to use clears it; set it before going to one that takes a while.
  final ValueNotifier<bool> loading;

  /// Doesn't register a dependency: a scope's services never change (a server
  /// switch builds a new scope), and this lets screens read them from field
  /// initialisers and `initState`.
  static ServicesScope of(BuildContext context) {
    final scope = context.getInheritedWidgetOfExactType<ServicesScope>();
    assert(scope != null, 'No ServicesScope above this widget');
    return scope!;
  }

  @override
  bool updateShouldNotify(ServicesScope oldWidget) => false;
}
