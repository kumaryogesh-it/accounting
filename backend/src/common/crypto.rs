use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::common::error::AppError;

const ENC_PREFIX: &str = "enc:v1:";

fn master_key() -> [u8; 32] {
    let raw = std::env::var("INTEGRATION_ENCRYPTION_KEY")
        .or_else(|_| std::env::var("JWT_SECRET"))
        .unwrap_or_else(|_| "dev-only-jwt-secret-change-before-production-32chars".to_string());
    let mut hasher = Sha256::new();
    hasher.update(b"accounting-integration-secret-key:");
    hasher.update(raw.as_bytes());
    hasher.finalize().into()
}

fn derive_subkey(master: &[u8; 32], label: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(master);
    hasher.update(label);
    hasher.finalize().into()
}

fn compute_mac(mac_key: &[u8; 32], nonce: &[u8; 16], ciphertext: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(mac_key);
    hasher.update(nonce);
    hasher.update(ciphertext);
    hasher.finalize().into()
}

fn apply_keystream(enc_key: &[u8; 32], nonce: &[u8; 16], input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut counter: u32 = 0;
    for chunk in input.chunks(32) {
        let mut hasher = Sha256::new();
        hasher.update(enc_key);
        hasher.update(nonce);
        hasher.update(counter.to_be_bytes());
        let block: [u8; 32] = hasher.finalize().into();
        for (i, b) in chunk.iter().enumerate() {
            out.push(b ^ block[i]);
        }
        counter = counter.wrapping_add(1);
    }
    out
}

/// Encrypts a sensitive credential (OAuth access/refresh token or client secret) with Encrypt-then-MAC.
pub fn encrypt_secret(plaintext: &str) -> String {
    let master = master_key();
    let enc_key = derive_subkey(&master, b"enc");
    let mac_key = derive_subkey(&master, b"mac");
    let mut nonce = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut nonce);

    let ciphertext = apply_keystream(&enc_key, &nonce, plaintext.as_bytes());
    let mac = compute_mac(&mac_key, &nonce, &ciphertext);

    format!(
        "{}{}:{}:{}",
        ENC_PREFIX,
        hex::encode(nonce),
        hex::encode(ciphertext),
        hex::encode(mac)
    )
}

/// Decrypts an encrypted credential, verifying its MAC before returning the plaintext.
pub fn decrypt_secret(encoded: &str) -> Result<String, AppError> {
    let rest = encoded
        .strip_prefix(ENC_PREFIX)
        .ok_or_else(|| AppError::Internal("Corrupted credential encoding prefix".into()))?;
    let parts: Vec<&str> = rest.split(':').collect();
    if parts.len() != 3 {
        return Err(AppError::Internal(
            "Malformed encrypted credential payload".into(),
        ));
    }

    let nonce_bytes =
        hex::decode(parts[0]).map_err(|_| AppError::Internal("Invalid credential nonce".into()))?;
    let nonce: [u8; 16] = nonce_bytes
        .try_into()
        .map_err(|_| AppError::Internal("Invalid credential nonce length".into()))?;
    let ciphertext = hex::decode(parts[1])
        .map_err(|_| AppError::Internal("Invalid credential ciphertext".into()))?;
    let mac_bytes =
        hex::decode(parts[2]).map_err(|_| AppError::Internal("Invalid credential MAC".into()))?;

    let master = master_key();
    let enc_key = derive_subkey(&master, b"enc");
    let mac_key = derive_subkey(&master, b"mac");
    let expected_mac = compute_mac(&mac_key, &nonce, &ciphertext);

    let mut diff: u8 = 0;
    if mac_bytes.len() != expected_mac.len() {
        return Err(AppError::Internal("Credential MAC mismatch".into()));
    }
    for (a, b) in mac_bytes.iter().zip(expected_mac.iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err(AppError::Internal(
            "Credential authentication tag verification failed".into(),
        ));
    }

    let plaintext = apply_keystream(&enc_key, &nonce, &ciphertext);
    String::from_utf8(plaintext)
        .map_err(|_| AppError::Internal("Decrypted credential is not valid UTF-8".into()))
}

/// Computes a URL-safe base64url (unpadded) PKCE S256 code challenge from a verifier.
pub fn pkce_code_challenge(verifier: &str) -> String {
    let hash: [u8; 32] = Sha256::digest(verifier.as_bytes()).into();
    base64url_encode(&hash)
}

/// Generates a URL-safe random state/verifier string.
pub fn generate_random_urlsafe(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    base64url_encode(&buf)
}

fn base64url_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_and_decrypt_roundtrip_and_tamper_detection() {
        let secret = "xero-oauth-refresh-token-987654321";
        let encrypted = encrypt_secret(secret);
        assert!(encrypted.starts_with("enc:v1:"));
        assert!(!encrypted.contains(secret));

        let decrypted = decrypt_secret(&encrypted).unwrap();
        assert_eq!(decrypted, secret);

        // Flip a nibble in the ciphertext and verify MAC rejection
        let mut tampered = encrypted.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == 'a' { 'b' } else { 'a' });
        assert!(decrypt_secret(&tampered).is_err());
    }
}
