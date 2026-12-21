//! The Cognito ID token check, with tokens signed by test-only keys: `test_key_a.pem` is the pool's
//! key (its public half is in `jwks.json`), `test_key_b.pem` is anyone else's.

use game_aws::account::CognitoVerifier;
use game_core::account::AccountVerifier;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde_json::{Value, json};

const POOL: &str = "ap-southeast-2_TestPool";
const CLIENT: &str = "test-client";
const ISSUER: &str = "https://cognito-idp.ap-southeast-2.amazonaws.com/ap-southeast-2_TestPool";

fn verifier() -> CognitoVerifier {
    CognitoVerifier::new(include_str!("fixtures/jwks.json"), POOL, CLIENT).unwrap()
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// What Cognito puts in an ID token, for the account `account-1`.
fn id_claims() -> Value {
    json!({
        "sub": "account-1",
        "iss": ISSUER,
        "aud": CLIENT,
        "token_use": "id",
        "iat": now(),
        "exp": now() + 3600,
        "email": "someone@example.com",
    })
}

fn sign_with(pem: &[u8], kid: &str, claims: &Value) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.into());
    encode(&header, claims, &EncodingKey::from_rsa_pem(pem).unwrap()).unwrap()
}

fn sign(claims: &Value) -> String {
    sign_with(include_bytes!("fixtures/test_key_a.pem"), "key-a", claims)
}

fn with(changes: Value) -> Value {
    let mut claims = id_claims();
    for (k, v) in changes.as_object().unwrap() {
        claims[k] = v.clone();
    }
    claims
}

#[test]
fn a_good_id_token_gives_its_account() {
    assert_eq!(
        verifier().verify(&sign(&id_claims())).as_deref(),
        Some("account-1")
    );
}

#[test]
fn an_expired_token_gives_nothing() {
    // Past the 60 s leeway
    let token = sign(&with(json!({"exp": now() - 120})));
    assert_eq!(verifier().verify(&token), None);
}

#[test]
fn a_token_from_another_pool_gives_nothing() {
    let token = sign(&with(json!({
        "iss": "https://cognito-idp.ap-southeast-2.amazonaws.com/ap-southeast-2_Other"
    })));
    assert_eq!(verifier().verify(&token), None);
}

#[test]
fn a_token_for_another_client_gives_nothing() {
    let token = sign(&with(json!({"aud": "other-client"})));
    assert_eq!(verifier().verify(&token), None);
}

#[test]
fn an_access_token_gives_nothing() {
    let token = sign(&with(json!({"token_use": "access"})));
    assert_eq!(verifier().verify(&token), None);
}

#[test]
fn a_token_signed_by_another_key_gives_nothing() {
    let other = include_bytes!("fixtures/test_key_b.pem");
    // Claiming the pool's key id, so only the signature check can catch it
    assert_eq!(
        verifier().verify(&sign_with(other, "key-a", &id_claims())),
        None
    );
    assert_eq!(
        verifier().verify(&sign_with(other, "key-b", &id_claims())),
        None
    );
}

#[test]
fn a_tampered_token_gives_nothing() {
    let token = sign(&id_claims());
    let mut parts: Vec<&str> = token.split('.').collect();
    let forged = base64_url(&with(json!({"sub": "someone-else"})).to_string());
    parts[1] = &forged;
    // So it's the signature that fails, not a malformed payload
    assert_eq!(base64_url("hello"), "aGVsbG8");
    assert_eq!(base64_url("{\"a\":1}"), "eyJhIjoxfQ");
    assert_eq!(verifier().verify(&parts.join(".")), None);
}

#[test]
fn a_token_without_a_subject_gives_nothing() {
    let mut claims = id_claims();
    claims.as_object_mut().unwrap().remove("sub");
    assert_eq!(verifier().verify(&sign(&claims)), None);
}

#[test]
fn garbage_gives_nothing() {
    for token in ["", "not-a-jwt", "a.b.c"] {
        assert_eq!(verifier().verify(token), None, "{token:?}");
    }
}

#[test]
fn bad_configuration_is_refused() {
    assert!(CognitoVerifier::new("not json", POOL, CLIENT).is_err());
    assert!(CognitoVerifier::new(include_str!("fixtures/jwks.json"), "no-region", CLIENT).is_err());
}

fn base64_url(s: &str) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let bytes = s.as_bytes();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().fold(0u32, |n, b| (n << 8) | *b as u32) << (8 * (3 - chunk.len()));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}
