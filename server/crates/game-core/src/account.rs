//! Who a player's account is. A client proves it with a Cognito ID token; the account id is the
//! token's `sub`. A bare `accountId` is never trusted, so a player without a valid token plays
//! anonymously.

/// Checks an ID token and returns the account it proves, or `None` if it proves nothing.
/// Synchronous: implementations get their keys up front, so a check never waits on the network.
pub trait AccountVerifier: Send + Sync {
    fn verify(&self, id_token: &str) -> Option<String>;
}

/// Verifies nobody, so everyone is anonymous. Most tests use it.
pub struct NoAccounts;

/// Takes any token as the name of the account it's for. Only for playing locally and for tests: it proves
/// nothing.
pub struct TrustEveryone;

impl AccountVerifier for TrustEveryone {
    fn verify(&self, id_token: &str) -> Option<String> {
        (!id_token.is_empty()).then(|| id_token.to_string())
    }
}

impl AccountVerifier for NoAccounts {
    fn verify(&self, _id_token: &str) -> Option<String> {
        None
    }
}
