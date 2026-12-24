import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/app/services_scope.dart';
import 'package:death_dice/app/theme.dart';
import 'package:death_dice/account/log_in_screen.dart';
import 'package:flutter/material.dart';
import 'package:amazon_cognito_identity_dart_2/cognito.dart';

class SignUpScreen extends StatefulWidget {
  const SignUpScreen({super.key});

  @override
  State<SignUpScreen> createState() => _SignUpScreenState();
}

class _SignUpScreenState extends State<SignUpScreen> {
  final emailController = TextEditingController();
  final passwordController = TextEditingController();
  late final CognitoClient cognito = ServicesScope.of(context).cognito;
  bool isLoading = false;

  @override
  void dispose() {
    emailController.dispose();
    passwordController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AccountForm(
      children: <Widget>[
        Padding(padding: const EdgeInsets.only(bottom: 20), child: buildLogo()),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 15),
          child: buildEmail(),
        ),
        Padding(
          padding: const EdgeInsets.only(
            left: 15.0,
            right: 15.0,
            top: 15,
            bottom: 15,
          ),
          child: buildPassword(),
        ),
        buildSignUpButton(),
        buildGoBack(),
      ],
    );
  }

  Widget buildLogo() => AccountHeading(loading: isLoading);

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

  Widget buildSignUpButton() {
    return FilledButton(
      onPressed: isLoading
          ? null
          : () async {
              setState(() => isLoading = true);
              var success = await signUp();
              setState(() => isLoading = false);

              if (success && mounted) {
                Navigator.push(
                  context,
                  MaterialPageRoute(
                    builder: (_) =>
                        SignUpConfirmationScreen(email: emailController.text),
                  ),
                );
              }
            },
      child: const Text('Sign up'),
    );
  }

  Widget buildGoBack() {
    return TextButton(
      onPressed: isLoading
          ? null
          : () {
              Navigator.pop(context);
            },
      child: Text('Already have an account? Sign in'),
    );
  }

  Future<bool> signUp() async {
    try {
      await cognito.signUp(emailController.text, passwordController.text);
      return true;
    } on CognitoClientException catch (e) {
      if (!mounted) return false;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(e.message ?? "")));
      return false;
    }
  }
}

class SignUpConfirmationScreen extends StatefulWidget {
  final String email;

  const SignUpConfirmationScreen({super.key, required this.email});

  @override
  State<SignUpConfirmationScreen> createState() =>
      _SignUpConfirmationScreenState();
}

class _SignUpConfirmationScreenState extends State<SignUpConfirmationScreen> {
  late final CognitoClient cognito = ServicesScope.of(context).cognito;
  final codeController = TextEditingController();
  bool isLoading = false;

  @override
  void dispose() {
    codeController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AccountForm(
      children: <Widget>[
        Padding(padding: const EdgeInsets.only(bottom: 20), child: buildLogo()),
        Padding(padding: const EdgeInsets.all(30), child: buildCodeInput()),
        buildConfirmButton(),
        buildResendCode(),
      ],
    );
  }

  Widget buildLogo() => AccountHeading(loading: isLoading);

  Widget buildCodeInput() {
    return TextField(
      controller: codeController,
      decoration: const InputDecoration(labelText: 'Verification code'),
      enabled: !isLoading,
      keyboardType: TextInputType.number,
    );
  }

  Widget buildConfirmButton() {
    return FilledButton(
      onPressed: isLoading
          ? null
          : () async {
              setState(() => isLoading = true);
              var success = await confirm();
              setState(() => isLoading = false);

              if (success && mounted) {
                ScaffoldMessenger.of(context).showSnackBar(
                  const SnackBar(content: Text("Account created")),
                );

                Navigator.of(context).pushAndRemoveUntil(
                  MaterialPageRoute(
                    builder: (context) =>
                        LogInScreen(initialEmail: widget.email),
                  ),
                  (Route<dynamic> route) => false,
                );
              }
            },
      child: const Text('Confirm'),
    );
  }

  Widget buildResendCode() {
    return TextButton(
      onPressed: isLoading ? null : resendCode,
      child: Text('No confirmation code? Send it again'),
    );
  }

  Future<bool> confirm() async {
    try {
      await cognito.confirmRegistration(widget.email, codeController.text);
      return true;
    } on CognitoClientException catch (e) {
      if (!mounted) return false;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(e.message ?? "")));
      return false;
    }
  }

  void resendCode() async {
    try {
      await cognito.resendConfirmationCode(widget.email);
    } on CognitoClientException catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(e.message ?? "")));
    }
  }
}
