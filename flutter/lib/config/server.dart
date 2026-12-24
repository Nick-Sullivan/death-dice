/// The backends one app build can talk to. Each serves website2 at [site],
/// with the app's settings beside it (`js/app-config.json`, from terraform).
///
/// Developers (the production pool's `developers` group) can switch between
/// them from the lobby; everyone else stays on production.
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

  /// The server saved under [name], or production for anything else.
  static Server named(String? name) =>
      values.firstWhere((s) => s.name == name, orElse: () => production);
}
