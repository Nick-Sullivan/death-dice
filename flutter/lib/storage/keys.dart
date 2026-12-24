const String usernameKey = 'USERNAME';

/// Only read to migrate (and delete) passwords stored by older versions; the
/// app keeps a Cognito session instead (account/token_storage.dart).
const String passwordKey = 'PASSWORD';
const String accountIdKey = 'ACCOUNT_ID';
const String accountEmailKey = 'ACCOUNT_EMAIL_ID';
const String playerIdKey = 'PLAYER_ID';

/// Device-wide, not per server: which server the app is pointed at.
const String serverKey = 'SERVER';
