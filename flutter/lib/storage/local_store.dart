import 'package:death_dice/storage/exceptions.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// What the app keeps on the device between launches (keys in `keys.dart`).
class LocalStore {
  LocalStore(this.prefs);

  final SharedPreferences prefs;

  static Future<LocalStore> open() async =>
      LocalStore(await SharedPreferences.getInstance());

  Future write(String key, String value) {
    return prefs.setString(key, value);
  }

  bool containsKey(String key) {
    return prefs.containsKey(key);
  }

  String read(String key) {
    if (!containsKey(key)) {
      throw KeyNotFoundException(key);
    }
    return prefs.getString(key)!;
  }

  Future delete(String key) {
    return prefs.remove(key);
  }
}
