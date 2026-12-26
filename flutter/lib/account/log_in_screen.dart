import 'package:amazon_cognito_identity_dart_2/cognito.dart';
import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/app/services_scope.dart';
import 'package:death_dice/app/theme.dart';
import 'package:death_dice/account/forgot_password_screen.dart';
import 'package:death_dice/game/game_page.dart';
import 'package:death_dice/account/sign_up_screen.dart';
import 'package:death_dice/app/server_host.dart';
import 'package:death_dice/config/server.dart';
import 'package:death_dice/storage/keys.dart';
import 'package:death_dice/storage/local_store.dart';
import 'package:flutter/material.dart';

class LoginLoadingScreen extends StatefulWidget {
  const LoginLoadingScreen({super.key});

  @override
  State<LoginLoadingScreen> createState() => _LoginLoadingScreenState();
}

class _LoginLoadingScreenState extends State<LoginLoadingScreen> {
  late final CognitoClient cognito = ServicesScope.of(context).cognito;
  late final LocalStore database = ServicesScope.of(context).store;

  @override
  void initState() {
    super.initState();
    // Route after the first frame, so navigation never happens mid-build.
    WidgetsBinding.instance.addPostFrameCallback((_) => init());
  }

  Future init() async {
    final loggedIn = await isLoggedIn();
    if (!mounted) return;
    if (!loggedIn) ServicesScope.of(context).loading.value = false;
    Navigator.pushReplacement(
      context,
      MaterialPageRoute(
        builder: (context) => loggedIn ? const GamePage() : const LogInScreen(),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return const ColoredBox(color: Pixel.night); // under the loading cover
  }

  Future<bool> isLoggedIn() async {
    if (!database.containsKey(usernameKey)) {
      return false;
    }

    // The saved Cognito session (tokens, refreshed if needed).
    final account = await cognito.restoreSession();
    if (account != null) {
      await database.write(accountIdKey, account.id);
      await database.write(accountEmailKey, account.email);
      return true;
    }

    // One-time migration: older versions stored the password. Log in with it
    // once (which saves a session), then delete it for good.
    if (database.containsKey(passwordKey)) {
      debugPrint('Migrating a stored password to a saved session');
      final username = database.read(usernameKey);
      final password = database.read(passwordKey);
      await database.delete(passwordKey);
      try {
        final migrated = await cognito.authenticate(username, password);
        await database.write(accountIdKey, migrated.id);
        await database.write(accountEmailKey, migrated.email);
        return true;
      } on CognitoUserException catch (e) {
        if (!mounted) return false;
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(e.message ?? "")));
      }
    }
    return false;
  }
}

class LogInScreen extends StatefulWidget {
  final String? initialEmail;

  const LogInScreen({super.key, this.initialEmail});

  @override
  State<LogInScreen> createState() => _LogInScreenState();
}

class _LogInScreenState extends State<LogInScreen> {
  late final ServicesScope services = ServicesScope.of(context);
  late final CognitoClient cognito = services.cognito;
  late final LocalStore database = services.store;
  late final Server server = services.config.server;
  late final TextEditingController emailController;
  late final TextEditingController passwordController;
  bool isLoading = false;

  @override
  void dispose() {
    emailController.dispose();
    passwordController.dispose();
    super.dispose();
  }

  @override
  void initState() {
    emailController = TextEditingController(text: widget.initialEmail ?? "");
    passwordController = TextEditingController();
    super.initState();
  }

  @override
  Widget build(BuildContext context) {
    return AccountForm(
      children: <Widget>[
        Padding(padding: const EdgeInsets.only(bottom: 20), child: buildLogo()),
        if (server != Server.production) buildServer(),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 15),
          child: buildEmail(),
        ),
        Padding(
          padding: const EdgeInsets.only(
            left: 15.0,
            right: 15.0,
            top: 15,
            bottom: 0,
          ),
          child: buildPassword(),
        ),
        buildForgotPassword(),
        buildLogin(),
        buildSignUp(),
        if (server != Server.production &&
            services.servers.contains(Server.production))
          BackToProduction(
            onPressed: isLoading
                ? null
                : () => services.switchServer(Server.production),
          ),
      ],
    );
  }

  Widget buildLogo() => AccountHeading(loading: isLoading);

  /// Off production, which server this login is for (its own accounts).
  Widget buildServer() {
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Text(
        server.label,
        style: const TextStyle(
          fontFamily: Pixel.title,
          fontSize: 12,
          color: Pixel.gold,
        ),
      ),
    );
  }

  Widget buildEmail() {
    return TextField(
      controller: emailController,
      decoration: const InputDecoration(labelText: 'Email'),
      enabled: !isLoading,
    );
  }

  Widget buildPassword() {
    return TextField(
      controller: passwordController,
      decoration: const InputDecoration(labelText: 'Password'),
      enabled: !isLoading,
      obscureText: true,
    );
  }

  Widget buildForgotPassword() {
    return TextButton(
      onPressed: isLoading
          ? null
          : () {
              Navigator.push(
                context,
                MaterialPageRoute(
                  builder: (context) => const ForgotPasswordScreen(),
                ),
              );
            },
      child: Text('Forgot Password'),
    );
  }

  Widget buildLogin() {
    return FilledButton(
      onPressed: isLoading
          ? null
          : () async {
              setState(() => isLoading = true);
              var success = await logIn();
              if (!mounted) return;
              // until the game page is ready
              if (success) services.loading.value = true;
              setState(() => isLoading = false);
              if (success) {
                Navigator.pushReplacement(
                  context,
                  MaterialPageRoute(builder: (context) => const GamePage()),
                );
              }
            },
      child: const Text('Log in'),
    );
  }

  Widget buildSignUp() {
    return TextButton(
      onPressed: isLoading
          ? null
          : () {
              Navigator.push(
                context,
                MaterialPageRoute(builder: (context) => const SignUpScreen()),
              );
            },
      child: Text('New User? Create Account'),
    );
  }

  Future<bool> logIn() async {
    try {
      var account = await cognito.authenticate(
        emailController.text,
        passwordController.text,
      );
      await database.write(usernameKey, emailController.text);
      await database.write(accountIdKey, account.id);
      await database.write(accountEmailKey, account.email);
      return true;
    } on CognitoUserException catch (e) {
      if (!mounted) return false;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(e.message ?? "Error")));
      return false;
    }
  }
}
