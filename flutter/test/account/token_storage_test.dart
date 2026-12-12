import 'package:death_dice/account/token_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({'USERNAME': 'nick'}));

  Future<TokenStorage> open() async =>
      TokenStorage(await SharedPreferences.getInstance());

  test('stores and reads back Cognito items', () async {
    final storage = await open();

    await storage.setItem(
      'CognitoIdentityServiceProvider.client.nick.idToken',
      'jwt',
    );

    expect(
      await storage.getItem(
        'CognitoIdentityServiceProvider.client.nick.idToken',
      ),
      'jwt',
    );
  });

  test('survives a restart, like the app being closed', () async {
    await (await open()).setItem('refreshToken', 'refresh-1');

    expect(await (await open()).getItem('refreshToken'), 'refresh-1');
  });

  test('missing items are null', () async {
    expect(await (await open()).getItem('nothing'), isNull);
  });

  test('removeItem forgets one item', () async {
    final storage = await open();
    await storage.setItem('a', '1');
    await storage.setItem('b', '2');

    await storage.removeItem('a');

    expect(await storage.getItem('a'), isNull);
    expect(await storage.getItem('b'), '2');
  });

  test(
    'clear() only removes Cognito items, not the rest of the app\'s',
    () async {
      final storage = await open();
      await storage.setItem('a', '1');

      await storage.clear();

      final prefs = await SharedPreferences.getInstance();
      expect(await storage.getItem('a'), isNull);
      expect(prefs.getString('USERNAME'), 'nick');
    },
  );
}
