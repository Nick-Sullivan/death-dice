import 'package:flutter/foundation.dart';

/// The backends one app build can talk to. Each serves website2 at [site],
/// with the app's settings beside it (`js/app-config.json`, from terraform).
///
/// In the Play build, developers (the production pool's `developers` group)
/// can switch between them from the lobby; everyone else stays on production.
/// Debug builds (the separate "Death Dice (dev)" app) only ever play on stage.
enum Server {
  production(
    'Production',
    'https://100percentofthetimehotspaghetti.com/deathdice/',
  ),
  stage(
    'Stage',
    'https://100percentofthetimehotspaghetti.com/deathdice-stage/',
  );

  const Server(this.label, this.site);

  final String label;
  final String site;

  /// The servers this build may play on, the default first.
  static List<Server> forBuild({bool release = kReleaseMode}) =>
      release ? values : const [stage];

  /// The server saved under [name] if this build may use it, else the default.
  static Server named(String? name, List<Server> choices) =>
      choices.firstWhere((s) => s.name == name, orElse: () => choices.first);
}
