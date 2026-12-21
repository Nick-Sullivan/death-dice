//! Verifies Cognito ID tokens against the user pool's public keys (its JWKS), which terraform
//! fetches at deploy time and passes in, so a check never waits on the network.

use std::collections::HashMap;

use game_core::account::AccountVerifier;
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;

pub struct CognitoVerifier {
    keys: HashMap<String, DecodingKey>,
    validation: Validation,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    token_use: String,
}

impl CognitoVerifier {
    /// `jwks` is the JSON at `<issuer>/.well-known/jwks.json`. The pool id starts with its region
    /// (`ap-southeast-2_abc123`), which gives the issuer. `client_id` is the app client the token
    /// must be for.
    pub fn new(jwks: &str, user_pool_id: &str, client_id: &str) -> Result<Self, String> {
        let set: JwkSet = serde_json::from_str(jwks).map_err(|e| format!("bad JWKS: {e}"))?;
        let mut keys = HashMap::new();
        for jwk in &set.keys {
            let kid = jwk.common.key_id.clone().ok_or("JWKS key without a kid")?;
            let key = DecodingKey::from_jwk(jwk).map_err(|e| format!("bad JWKS key {kid}: {e}"))?;
            keys.insert(kid, key);
        }
        let region = user_pool_id
            .split_once('_')
            .map(|(region, _)| region)
            .ok_or("user pool id has no region")?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[format!(
            "https://cognito-idp.{region}.amazonaws.com/{user_pool_id}"
        )]);
        validation.set_audience(&[client_id]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        Ok(Self { keys, validation })
    }
}

impl AccountVerifier for CognitoVerifier {
    fn verify(&self, id_token: &str) -> Option<String> {
        let kid = decode_header(id_token).ok()?.kid?;
        let key = self.keys.get(&kid)?;
        let claims = decode::<Claims>(id_token, key, &self.validation)
            .ok()?
            .claims;
        // An access token is signed by the same keys; only an ID token says who someone is
        (claims.token_use == "id").then_some(claims.sub)
    }
}
