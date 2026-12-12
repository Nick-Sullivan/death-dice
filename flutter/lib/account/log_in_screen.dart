import 'package:amazon_cognito_identity_dart_2/cognito.dart';
import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/app/services_scope.dart';
import 'package:death_dice/account/forgot_password_screen.dart';
import 'package:death_dice/home/home_screen.dart';
import 'package:death_dice/account/sign_up_screen.dart';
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
    var screen = await isLoggedIn() ? const HomeScreen() : const LogInScreen();
    if (!mounted) return;
    Navigator.pushReplacement(
      context,
      MaterialPageRoute(builder: (context) => screen),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(body: buildLogo());
  }

  Widget buildLogo() {
    return Center(
      child: SizedBox(
        width: 150,
        height: 100,
        child: CircularProgressIndicator(color: Theme.of(context).primaryColor),
      ),
    );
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
  late final CognitoClient cognito = ServicesScope.of(context).cognito;
  late final LocalStore database = ServicesScope.of(context).store;
  final AssetImage canLogo = const AssetImage("assets/images/can-logo.png");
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
    return Scaffold(
      body: SingleChildScrollView(
        child: Column(
          children: <Widget>[
            Padding(
              padding: const EdgeInsets.only(top: 60.0, bottom: 30.0),
              child: buildLogo(),
            ),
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
          ],
        ),
      ),
    );
  }

  Widget buildLogo() {
    var image = isLoading
        ? CircularProgressIndicator(color: Theme.of(context).primaryColor)
        : Image(image: canLogo);
    return Center(child: SizedBox(width: 200, height: 150, child: image));
  }

  Widget buildEmail() {
    return TextField(
      controller: emailController,
      decoration: const InputDecoration(
        border: OutlineInputBorder(),
        labelText: 'Email',
      ),
      enabled: !isLoading,
    );
  }

  Widget buildPassword() {
    return TextField(
      controller: passwordController,
      decoration: const InputDecoration(
        border: OutlineInputBorder(),
        labelText: 'Password',
      ),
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
      child: Text(
        'Forgot Password',
        style: TextStyle(
          color: isLoading ? Colors.grey : Theme.of(context).primaryColor,
          fontSize: 15,
        ),
      ),
    );
  }

  Widget buildLogin() {
    return Container(
      height: 50,
      width: 250,
      decoration: BoxDecoration(
        color: isLoading ? Colors.grey : Theme.of(context).primaryColor,
        borderRadius: BorderRadius.circular(20),
      ),
      child: TextButton(
        onPressed: isLoading
            ? null
            : () async {
                setState(() => isLoading = true);
                var success = await logIn();
                setState(() => isLoading = false);
                if (success && mounted) {
                  Navigator.pushReplacement(
                    context,
                    MaterialPageRoute(builder: (context) => const HomeScreen()),
                  );
                }
              },
        child: const Text(
          'Log in',
          style: TextStyle(color: Colors.white, fontSize: 25),
        ),
      ),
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
      child: Text(
        'New User? Create Account',
        style: TextStyle(
          color: isLoading ? Colors.grey : Theme.of(context).primaryColor,
          fontSize: 15,
        ),
      ),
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
