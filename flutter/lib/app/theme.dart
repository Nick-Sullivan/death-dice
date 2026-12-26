import 'package:flutter/material.dart';

/// website2's palette and fonts (website2/css/style.css), so the login screens
/// look like the game they lead to.
abstract final class Pixel {
  static const wood = Color(0xff3b200e);
  static const night = Color(0xff1a0f08); // the page background
  static const card = Color(0xff241508);
  static const cream = Color(0xfff6efdc);
  static const gold = Color(0xffe2b65b);
  static const red = Color(0xffc22a33);
  static const red2 = Color(0xff7d1219);
  static const bark = Color(0xff5a3a1e);

  static const body = 'PixelifySans';
  static const title = 'PressStart2P';

  static ThemeData theme() {
    final square = RoundedRectangleBorder(
      borderRadius: BorderRadius.zero,
      side: const BorderSide(color: Colors.black, width: 2),
    );
    const field = OutlineInputBorder(
      borderRadius: BorderRadius.zero,
      borderSide: BorderSide(color: bark, width: 2),
    );
    return ThemeData(
      brightness: Brightness.dark,
      fontFamily: body,
      scaffoldBackgroundColor: night,
      primaryColor: red,
      colorScheme: const ColorScheme.dark(
        primary: gold,
        onPrimary: Colors.black,
        secondary: red,
        surface: card,
        onSurface: cream,
        error: Color(0xffff7a7a),
      ),
      textTheme: const TextTheme(
        bodyMedium: TextStyle(
          fontSize: 18,
          fontWeight: FontWeight.w600,
          color: cream,
        ),
        bodyLarge: TextStyle(fontWeight: FontWeight.w600, color: cream),
        titleLarge: TextStyle(fontFamily: title, fontSize: 16, color: gold),
      ),
      appBarTheme: const AppBarTheme(
        backgroundColor: wood,
        foregroundColor: cream,
        titleTextStyle: TextStyle(fontFamily: title, fontSize: 14, color: gold),
      ),
      inputDecorationTheme: const InputDecorationTheme(
        filled: true,
        fillColor: Color(0xff0f0904),
        labelStyle: TextStyle(color: Color(0xccf6efdc)),
        floatingLabelStyle: TextStyle(color: gold),
        border: field,
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.zero,
          borderSide: BorderSide(color: bark, width: 2),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.zero,
          borderSide: BorderSide(color: gold, width: 2),
        ),
      ),
      textSelectionTheme: const TextSelectionThemeData(cursorColor: red),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          backgroundColor: red,
          foregroundColor: Colors.white,
          disabledBackgroundColor: red2,
          minimumSize: const Size(220, 54),
          shape: square,
          textStyle: const TextStyle(fontFamily: title, fontSize: 14),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(
          foregroundColor: gold,
          textStyle: const TextStyle(
            fontFamily: body,
            fontSize: 16,
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
      snackBarTheme: const SnackBarThemeData(
        backgroundColor: card,
        contentTextStyle: TextStyle(
          fontFamily: body,
          fontSize: 16,
          fontWeight: FontWeight.w600,
          color: cream,
        ),
      ),
    );
  }
}

/// A gold-edged dark panel on the wood, like the website's lobby card.
class PixelCard extends StatelessWidget {
  const PixelCard({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      constraints: const BoxConstraints(maxWidth: 440),
      decoration: BoxDecoration(
        color: Pixel.card,
        border: Border.all(color: Colors.black, width: 3),
        boxShadow: const [BoxShadow(color: Colors.black, offset: Offset(6, 6))],
      ),
      child: Container(
        decoration: const BoxDecoration(
          border: Border.fromBorderSide(
            BorderSide(color: Pixel.gold, width: 3),
          ),
        ),
        padding: const EdgeInsets.fromLTRB(18, 20, 18, 20),
        child: child,
      ),
    );
  }
}

/// A screen in the website's style: the dark wood background with [child]
/// centred on it, scrolling when the keyboard is up.
class PixelScreen extends StatelessWidget {
  const PixelScreen({super.key, required this.child, this.back = false});

  final Widget child;

  /// Show a back arrow (screens pushed over the login screen).
  final bool back;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: back
          ? AppBar(backgroundColor: Colors.transparent, elevation: 0)
          : null,
      extendBodyBehindAppBar: true,
      body: Container(
        decoration: const BoxDecoration(
          gradient: RadialGradient(
            center: Alignment(0, -0.2),
            radius: 1.1,
            colors: [Pixel.wood, Pixel.night],
          ),
        ),
        child: SafeArea(
          child: Center(
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(16),
              child: child,
            ),
          ),
        ),
      ),
    );
  }
}

/// The game's title, in the website's lobby style.
class PixelTitle extends StatelessWidget {
  const PixelTitle(this.text, {super.key, this.size = 26});

  final String text;
  final double size;

  @override
  Widget build(BuildContext context) {
    return Text(
      text,
      textAlign: TextAlign.center,
      style: TextStyle(
        fontFamily: Pixel.title,
        fontSize: size,
        height: 1.3,
        color: Pixel.gold,
        shadows: const [
          Shadow(color: Pixel.red2, offset: Offset(4, 4)),
          Shadow(color: Colors.black, offset: Offset(6, 6)),
        ],
      ),
    );
  }
}

/// The log-in, sign-up and password screens: a lobby-style card on the wood.
class AccountForm extends StatelessWidget {
  const AccountForm({super.key, required this.children, this.back = false});

  final List<Widget> children;
  final bool back;

  @override
  Widget build(BuildContext context) {
    return PixelScreen(
      back: back,
      child: PixelCard(
        child: Column(mainAxisSize: MainAxisSize.min, children: children),
      ),
    );
  }
}

/// The card's heading: the game's name, or the icon with its dice rolling while
/// it's busy (drawn by tool/icon.mjs).
class AccountHeading extends StatelessWidget {
  const AccountHeading({super.key, required this.loading});

  final bool loading;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 110,
      child: Center(
        child: loading
            ? Image.asset(
                'assets/images/loading.gif',
                height: 110,
                filterQuality: FilterQuality.medium,
                semanticLabel: 'Loading',
              )
            : const PixelTitle('Death\nDice', size: 30),
      ),
    );
  }
}
