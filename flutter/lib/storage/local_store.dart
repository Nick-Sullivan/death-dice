import 'package:death_dice/config/server.dart';
import 'package:death_dice/storage/exceptions.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// What the app keeps on the device between launches (keys in `keys.dart`).
///
/// Each server has its own: production's keys are unprefixed (as before
/// servers existed, so nobody is logged out), others get `<server>.`.
class LocalStore {
  LocalStore(this.prefs, {this.prefix = ''});

  LocalStore.forServer(this.prefs, Server server)
    : prefix = server == Server.production ? '' : '${server.name}.';

  final SharedPreferences prefs;
  final String prefix;

  static Future<LocalStore> open() async =>
      LocalStore(await SharedPreferences.getInstance());

  Future write(String key, String value) {
    return prefs.setString('$prefix$key', value);
  }

  bool containsKey(String key) {
    return prefs.containsKey('$prefix$key');
  }

  String read(String key) {
    if (!containsKey(key)) {
      throw KeyNotFoundException(key);
    }
    return prefs.getString('$prefix$key')!;
  }

  Future delete(String key) {
    return prefs.remove('$prefix$key');
  }
}
