//! Offline verification of zid-server access tokens against its JWKS.
//!
//! This is what a third-party service does to trust a zauth login without
//! calling the server: check the EdDSA signature with the published key and
//! read the claims.

use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde_json::Value;

use crate::api::field;

/// Verify `token` with the matching key of `jwks`; returns its claims.
pub fn verify(token: &str, jwks: &Value) -> Result<Value> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        bail!("access token is not a JWT ({} parts)", parts.len());
    }
    let header = decode_json(parts[0]).context("JWT header")?;
    if header["alg"] != "EdDSA" {
        bail!("JWT alg is {}, expected EdDSA", header["alg"]);
    }
    let key = find_key(jwks, header["kid"].as_str())?;
    let signature_bytes = URL_SAFE_NO_PAD
        .decode(parts[2])
        .context("JWT signature is not base64url")?;
    let signature =
        Signature::from_slice(&signature_bytes).context("JWT signature is not Ed25519")?;
    let signed = format!("{}.{}", parts[0], parts[1]);
    key.verify(signed.as_bytes(), &signature)
        .context("JWT signature does not verify with the JWKS key")?;
    decode_json(parts[1]).context("JWT claims")
}

fn find_key(jwks: &Value, kid: Option<&str>) -> Result<VerifyingKey> {
    let keys = jwks["keys"].as_array().context("JWKS has no keys array")?;
    let jwk = keys
        .iter()
        .find(|k| kid.is_none() || k["kid"].as_str() == kid)
        .with_context(|| format!("no JWKS key with kid {kid:?}"))?;
    let x = URL_SAFE_NO_PAD
        .decode(field(jwk, "x")?)
        .context("JWK x is not base64url")?;
    let bytes: [u8; 32] = x
        .try_into()
        .map_err(|_| anyhow::anyhow!("JWK x is not 32 bytes"))?;
    VerifyingKey::from_bytes(&bytes).context("JWK x is not an Ed25519 key")
}

fn decode_json(part: &str) -> Result<Value> {
    let bytes = URL_SAFE_NO_PAD.decode(part).context("not base64url")?;
    serde_json::from_slice(&bytes).context("not JSON")
}
