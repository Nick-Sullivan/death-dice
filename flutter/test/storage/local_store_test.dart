import 'package:death_dice/config/server.dart';
import 'package:death_dice/storage/exceptions.dart';
import 'package:death_dice/storage/keys.dart';
import 'package:death_dice/storage/local_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  test('reads back what it wrote', () async {
    final store = await LocalStore.open();

    await store.write(usernameKey, 'nick@example.com');

    expect(store.containsKey(usernameKey), isTrue);
    expect(store.read(usernameKey), 'nick@example.com');
  });

  test('keeps values between opens, like between app launches', () async {
    await (await LocalStore.open()).write(playerIdKey, 'player-1');

    expect((await LocalStore.open()).read(playerIdKey), 'player-1');
  });

  test('a missing key throws KeyNotFoundException', () async {
    final store = await LocalStore.open();

    expect(store.containsKey(accountIdKey), isFalse);
    expect(
      () => store.read(accountIdKey),
      throwsA(isA<KeyNotFoundException>()),
    );
  });

  test('delete removes the value', () async {
    final store = await LocalStore.open();
    await store.write(passwordKey, 'secret');

    await store.delete(passwordKey);

    expect(store.containsKey(passwordKey), isFalse);
  });

  test(
    'each server keeps its own login; production\'s keys are as before',
    () async {
      final prefs = await SharedPreferences.getInstance();
      final production = LocalStore.forServer(prefs, Server.production);
      final stage = LocalStore.forServer(prefs, Server.stage);

      await production.write(usernameKey, 'nick@example.com');
      await stage.write(usernameKey, 'tester@example.com');

      expect(prefs.getString(usernameKey), 'nick@example.com');
      expect(production.read(usernameKey), 'nick@example.com');
      expect(stage.read(usernameKey), 'tester@example.com');
      await stage.delete(usernameKey);
      expect(production.containsKey(usernameKey), isTrue);
    },
  );
}
