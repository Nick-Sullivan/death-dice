import 'package:death_dice/account/log_in_screen.dart';
import 'package:death_dice/app/theme.dart';
import 'package:flutter/material.dart';

/// The app for one server (a server switch builds a new one, see ServerHost).
class MyApp extends StatelessWidget {
  const MyApp({super.key});

  @override
  Widget build(BuildContext context) {
    precacheImage(const AssetImage("assets/images/can-logo.png"), context);
    return MaterialApp(
      title: 'Death Dice',
      routes: {'/login': (context) => const LoginLoadingScreen()},
      initialRoute: '/login',
      theme: Pixel.theme(),
    );
  }
}
