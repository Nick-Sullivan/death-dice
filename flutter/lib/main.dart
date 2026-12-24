import 'package:death_dice/app/server_host.dart';
import 'package:death_dice/config/server.dart';
import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:package_info_plus/package_info_plus.dart';
import 'package:shared_preferences/shared_preferences.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final prefs = await SharedPreferences.getInstance();
  final package = await PackageInfo.fromPlatform();
  runApp(
    ServerHost(
      prefs: prefs,
      client: http.Client(),
      servers: Server.forBuild(),
      versionCode: int.tryParse(package.buildNumber) ?? 0,
    ),
  );
}
