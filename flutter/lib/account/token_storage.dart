import 'package:amazon_cognito_identity_dart_2/cognito.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Keeps the Cognito session (ID, access and refresh tokens) on the device,
/// so the app stays logged in between launches without storing the password.
///
/// The Cognito SDK reads and writes these itself: it caches tokens after a
/// login and refreshes them in `CognitoUser.getSession()`.
class TokenStorage extends CognitoStorage {
  TokenStorage(this._prefs);

  final SharedPreferences _prefs;

  // Keeps the SDK's keys apart from the app's own (LocalStore).
  static const _prefix = 'cognito.';

  @override
  Future<dynamic> setItem(String key, value) async {
    if (value == null) {
      await _prefs.remove('$_prefix$key');
    } else {
      await _prefs.setString('$_prefix$key', value.toString());
    }
    return value;
  }

  @override
  Future<dynamic> getItem(String key) async => _prefs.getString('$_prefix$key');

  @override
  Future<dynamic> removeItem(String key) async {
    final value = _prefs.getString('$_prefix$key');
    await _prefs.remove('$_prefix$key');
    return value;
  }

  @override
  Future<void> clear() async {
    for (final key in _prefs.getKeys().where((k) => k.startsWith(_prefix))) {
      await _prefs.remove(key);
    }
  }
}
