import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/config/server.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:shared_preferences/shared_preferences.dart';

const stageJson =
    '{"analyticsUrl":"https://analytics.test/v1",'
    '"cognitoUserPool":"pool","cognitoClientId":"client"}';

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  test('reads the settings from the server\'s own site', () async {
    late Uri asked;
    final config = await AppConfig.load(
      Server.stage,
      MockClient((request) async {
        asked = request.url;
        return http.Response(stageJson, 200);
      }),
      await SharedPreferences.getInstance(),
    );
    expect(
      asked.toString(),
      'https://100percentofthetimehotspaghetti.com/deathdice-stage/js/app-config.json',
    );
    expect(config.server, Server.stage);
    expect(config.websiteUrl, Server.stage.site);
    expect(config.analyticsUrl, 'https://analytics.test/v1');
    expect(config.cognitoUserPool, 'pool');
    expect(config.cognitoClientId, 'client');
  });

  test('falls back to the last good copy when the site is down', () async {
    final prefs = await SharedPreferences.getInstance();
    await AppConfig.load(
      Server.stage,
      MockClient((_) async => http.Response(stageJson, 200)),
      prefs,
    );
    final offline = await AppConfig.load(
      Server.stage,
      MockClient((_) async => throw Exception('no network')),
      prefs,
    );
    expect(offline.cognitoUserPool, 'pool');
  });

  test('each server keeps its own copy, and junk is never saved', () async {
    final prefs = await SharedPreferences.getInstance();
    await AppConfig.load(
      Server.stage,
      MockClient((_) async => http.Response(stageJson, 200)),
      prefs,
    );
    await expectLater(
      AppConfig.load(
        Server.production,
        MockClient((_) async => http.Response('<html>', 200)),
        prefs,
      ),
      throwsException,
    );
    await expectLater(
      AppConfig.load(
        Server.production,
        MockClient((_) async => http.Response('gone', 404)),
        prefs,
      ),
      throwsException,
    );
  });

  test('an unknown or unavailable saved server means the default', () {
    const play = Server.values;
    expect(Server.named(null, play), Server.production);
    expect(Server.named('stage', play), Server.stage);
    expect(Server.named('mars', play), Server.production);
    expect(Server.named('production', const [Server.stage]), Server.stage);
  });

  test('the Play build can use every server; the dev app never production', () {
    expect(Server.forBuild(release: true), Server.values);
    expect(Server.forBuild(release: false), [Server.stage]);
  });
}
