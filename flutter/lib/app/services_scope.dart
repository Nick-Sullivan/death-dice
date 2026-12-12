import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/analytics/analytics_client.dart';
import 'package:death_dice/game/game_connection.dart';
import 'package:death_dice/storage/local_store.dart';
import 'package:flutter/widgets.dart';

/// The app-wide services, built once in `main()` and shared with every screen.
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
    required this.game,
    required super.child,
  });

  final LocalStore store;
  final CognitoClient cognito;
  final AnalyticsClient analytics;
  final GameConnection game;

  /// Doesn't register a dependency: the services never change, and this lets
  /// screens read them from field initialisers and `initState`.
  static ServicesScope of(BuildContext context) {
    final scope = context.getInheritedWidgetOfExactType<ServicesScope>();
    assert(scope != null, 'No ServicesScope above this widget');
    return scope!;
  }

  @override
  bool updateShouldNotify(ServicesScope oldWidget) => false;
}
