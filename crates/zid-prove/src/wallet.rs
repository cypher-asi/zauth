//! A throwaway EVM wallet (secp256k1) that signs like `personal_sign`.

use anyhow::{anyhow, Result};
use k256::ecdsa::SigningKey;
use sha3::{Digest, Keccak256};

pub struct Wallet {
    key: SigningKey,
    /// Lowercase 0x address.
    pub address: String,
}

impl Wallet {
    pub fn generate() -> Self {
        let key = SigningKey::random(&mut rand::rngs::OsRng);
        let point = key.verifying_key().to_encoded_point(false);
        // Address: last 20 bytes of keccak256 over the 64-byte public key.
        let hash = keccak256(&point.as_bytes()[1..]);
        let address = format!("0x{}", hex::encode(&hash[12..]));
        Self { key, address }
    }

    /// EIP-191 signature of `message` as 65 hex bytes (r || s || v).
    pub fn sign(&self, message: &str) -> Result<String> {
        let prefixed = format!("\x19Ethereum Signed Message:\n{}{}", message.len(), message);
        let digest = keccak256(prefixed.as_bytes());
        let (signature, recovery_id) = self
            .key
            .sign_prehash_recoverable(&digest)
            .map_err(|e| anyhow!("wallet signing: {e}"))?;
        let mut bytes = signature.to_bytes().to_vec();
        bytes.push(27 + recovery_id.to_byte());
        Ok(hex::encode(bytes))
    }
}

fn keccak256(data: &[u8]) -> [u8; 32] {
    Keccak256::digest(data).into()
}
