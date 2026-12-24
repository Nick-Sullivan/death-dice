import 'dart:collection';

import 'package:amazon_cognito_identity_dart_2/cognito.dart';
import 'package:death_dice/analytics/analytics_client.dart';
import 'package:death_dice/config/app_config.dart';
import 'package:death_dice/account/account.dart';
import 'package:flutter/foundation.dart';

/// Accounts and logins, through the Cognito user pool.
///
/// The session (tokens, not the password) is kept in [storage], so a restart
/// can restore it and expired tokens refresh themselves.
class CognitoClient implements IdTokenSource {
  CognitoClient(AppConfig config, CognitoStorage storage)
    : userPool = CognitoUserPool(
        config.cognitoUserPool,
        config.cognitoClientId,
        storage: storage,
      );

  final CognitoUserPool userPool;
  HashMap userCache = HashMap<String, CognitoUser>();

  CognitoUser getUser(String username) {
    if (!userCache.containsKey(username)) {
      userCache[username] = CognitoUser(username, userPool);
    }
    return userCache[username];
  }

  /// The account from the saved session, refreshing its tokens if they've
  /// expired; null if there's no saved session or it can't be refreshed.
  Future<Account?> restoreSession() async {
    try {
      final user = await userPool.getCurrentUser();
      final session = await user?.getSession();
      if (user == null || session == null || !session.isValid()) return null;
      return _account(user);
    } on Exception catch (e) {
      debugPrint('Could not restore the session: $e');
      return null;
    }
  }

  Future<void> signOut() async {
    final user = await userPool.getCurrentUser();
    await user?.signOut(); // forgets the saved tokens
  }

  Future<Account> _account(CognitoUser user) async {
    final attributes = await user.getUserAttributes();
    final accountId = attributes!.singleWhere((a) => a.name == 'sub').value!;
    final email = attributes.singleWhere((a) => a.name == 'email').value!;
    return Account(accountId, email);
  }

  Future signUp(String username, String password) async {
    return userPool.signUp(username, password);
  }

  Future confirmRegistration(String username, String code) async {
    final cognitoUser = getUser(username);
    return cognitoUser.confirmRegistration(code);
  }

  Future resendConfirmationCode(String username) async {
    final cognitoUser = getUser(username);
    return cognitoUser.resendConfirmationCode();
  }

  Future<Account> authenticate(String username, String password) async {
    final cognitoUser = getUser(username);
    final authDetails = AuthenticationDetails(
      username: username,
      password: password,
    );

    CognitoUserException exception;
    try {
      // Also saves the session's tokens in storage.
      await cognitoUser.authenticateUser(authDetails);
      return _account(cognitoUser);
    } on CognitoUserNewPasswordRequiredException catch (e) {
      // handle New Password challenge
      exception = e;
    } on CognitoUserMfaRequiredException catch (e) {
      // handle SMS_MFA challenge
      exception = e;
    } on CognitoUserSelectMfaTypeException catch (e) {
      // handle SELECT_MFA_TYPE challenge
      exception = e;
    } on CognitoUserMfaSetupException catch (e) {
      // handle MFA_SETUP challenge
      exception = e;
    } on CognitoUserTotpRequiredException catch (e) {
      // handle SOFTWARE_TOKEN_MFA challenge
      exception = e;
    } on CognitoUserCustomChallengeException catch (e) {
      // handle CUSTOM_CHALLENGE challenge
      exception = e;
    } on CognitoUserConfirmationNecessaryException catch (e) {
      // handle User Confirmation Necessary
      exception = e;
    } on CognitoClientException catch (e) {
      // handle Wrong Username and Password and Cognito Client
      exception = CognitoUserException(e.message);
    }
    throw exception;
  }

  Future<dynamic> forgotPassword(String username) async {
    final cognitoUser = getUser(username);
    return cognitoUser.forgotPassword();
  }

  Future confirmPassword(String username, String password, String code) {
    final cognitoUser = getUser(username);
    return cognitoUser.confirmPassword(code, password);
  }

  Future<List<CognitoUserAttribute>?> getUserAttributes(String username) {
    final cognitoUser = getUser(username);
    return cognitoUser.getUserAttributes();
  }

  /// The logged-in user's Cognito groups (the ID token's `cognito:groups`).
  Future<List<String>> groups() async {
    final user = await userPool.getCurrentUser();
    final session = await user?.getSession();
    final groups = session?.getIdToken().payload['cognito:groups'];
    return groups is List ? groups.map((g) => '$g').toList() : const [];
  }

  /// The logged-in user's ID token, refreshed first if it has expired.
  @override
  Future<String> getIdToken(String username) async {
    final user = await userPool.getCurrentUser();
    final session = await user?.getSession();
    return session!.getIdToken().getJwtToken()!;
  }
}
