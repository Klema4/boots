//! Encrypts saved secrets.

use anyhow::Context;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::config::Config;

fn derive_key(config: &Config) -> LessSafeKey {
    let secret = config
        .connector_secret
        .as_deref()
        .unwrap_or(&config.jwt_secret);
    let mut material = Vec::with_capacity(secret.len() + 32);
    material.extend_from_slice(b"boots-connector-aes256gcm-v1:");
    material.extend_from_slice(secret.as_bytes());
    let key_bytes = digest(&SHA256, &material);
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes.as_ref()).expect("valid AES-256 key");
    LessSafeKey::new(unbound)
}

pub fn encrypt_json<T: Serialize>(config: &Config, value: &T) -> anyhow::Result<String> {
    let plaintext = serde_json::to_vec(value).context("serialize secret payload")?;
    encrypt_bytes(config, &plaintext)
}

pub fn decrypt_json<T: for<'de> Deserialize<'de>>(
    config: &Config,
    encoded: &str,
) -> anyhow::Result<T> {
    let plaintext = decrypt_bytes(config, encoded)?;
    serde_json::from_slice(&plaintext).context("decode secret payload")
}

pub fn encrypt_bytes(config: &Config, plaintext: &[u8]) -> anyhow::Result<String> {
    let key = derive_key(config);
    let rng = SystemRandom::new();
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| anyhow::anyhow!("CSPRNG failed"))?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut in_out = plaintext.to_vec();
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| anyhow::anyhow!("encryption failed"))?;
    let mut combined = Vec::with_capacity(NONCE_LEN + in_out.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&in_out);
    Ok(BASE64.encode(combined))
}

pub fn decrypt_bytes(config: &Config, encoded: &str) -> anyhow::Result<Vec<u8>> {
    let combined = BASE64
        .decode(encoded.trim().as_bytes())
        .context("decode base64 secret")?;
    if combined.len() <= NONCE_LEN {
        anyhow::bail!("ciphertext too short");
    }
    let (nonce_slice, cipher_slice) = combined.split_at(NONCE_LEN);
    let nonce_bytes: [u8; NONCE_LEN] = nonce_slice.try_into().context("invalid nonce")?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let key = derive_key(config);
    let mut in_out = cipher_slice.to_vec();
    let plaintext = key
        .open_in_place(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| anyhow::anyhow!("decryption failed (wrong key or corrupted secret)"))?;
    Ok(plaintext.to_vec())
}
