import 'package:death_dice/app/loading_cover.dart';
import 'package:death_dice/app/server_host.dart';
import 'package:death_dice/config/server.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;
import 'package:package_info_plus/package_info_plus.dart';
import 'package:shared_preferences/shared_preferences.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  // Behind the system bars, as Android 15 and later always do: the launch screen's
  // picture is centred on the whole screen, and the app's has to match.
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  final prefs = await SharedPreferences.getInstance();
  final package = await PackageInfo.fromPlatform();
  // Android's launch screen stays up until the first frame, which has the same picture in it.
  await LoadingDice.precache();
  runApp(
    ServerHost(
      prefs: prefs,
      client: http.Client(),
      servers: Server.forBuild(),
      versionCode: int.tryParse(package.buildNumber) ?? 0,
    ),
  );
}
