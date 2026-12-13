//! The password cipher of settings backups (R-17, deviation X3 of the TypeScript port).
//!
//! Original: ShareX has no password-protected export; the TypeScript port added one for the `.sxb` backup. Ported from:
//! `$TS packages/node/src/node-secrets-cipher.ts`. AES-256-GCM with a key that scrypt derives from the password
//! (N = 2^15, r = 8, p = 1, 32 bytes). The blob is `salt (16) | iv (12) | tag (16) | ciphertext`, so a backup written here opens
//! in the TypeScript app and the other way round. A wrong password or a changed byte fails the authentication tag instead of
//! returning garbage.
//!
//! The functions are pure: the salt and the iv come in as arguments, so a test can pin them. The caller draws them from the
//! operating system's random source (`apps/desktop/src/secrets_cipher.rs`).

use aes_gcm::aead::{Aead, Nonce};
use aes_gcm::{Aes256Gcm, KeyInit};

/// Bytes of salt at the start of a blob.
pub const SALT_LEN: usize = 16;
/// Bytes of iv (the GCM nonce) after the salt.
pub const IV_LEN: usize = 12;
/// Bytes of authentication tag after the iv.
pub const TAG_LEN: usize = 16;
/// log2 of the scrypt cost `N` (2^15 = 32768).
const SCRYPT_LOG_N: u8 = 15;
/// scrypt block size `r`.
const SCRYPT_R: u32 = 8;
/// scrypt parallelism `p`.
const SCRYPT_P: u32 = 1;
/// Bytes of the derived key (AES-256).
const KEY_LEN: usize = 32;

/// Why a blob could not be opened or made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CipherError {
    /// The blob is shorter than its own header, so it is not one of ours.
    #[error("The backup's saved passwords are damaged.")]
    Damaged,
    /// The authentication tag failed: the password is wrong or a byte changed.
    #[error("Wrong password")]
    WrongPassword,
    /// The key could not be derived or the cipher refused the input (a parameter or length that cannot happen with the fixed
    /// values above, kept as an error so the code never panics).
    #[error("The password cipher failed.")]
    Failed,
}

/// The AES-256 key for `password` and `salt`.
fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; KEY_LEN], CipherError> {
    // The fixed parameters are valid, so a failure here is an internal fault reported, not a panic
    let params = scrypt::Params::new(SCRYPT_LOG_N, SCRYPT_R, SCRYPT_P).map_err(|_| CipherError::Failed)?;
    let mut key = [0_u8; KEY_LEN];
    // The password is its UTF-8 bytes, as Node passes a string
    scrypt::scrypt(password.as_bytes(), salt, &params, &mut key).map_err(|_| CipherError::Failed)?;
    Ok(key)
}

/// A cipher keyed with `password` and `salt`.
fn cipher_for(password: &str, salt: &[u8]) -> Result<Aes256Gcm, CipherError> {
    let key = derive_key(password, salt)?;
    Aes256Gcm::new_from_slice(&key).map_err(|_| CipherError::Failed)
}

/// Encrypts `plain` with `password`. `salt` and `iv` must be fresh random bytes for every call; reusing an iv with the same key
/// breaks GCM.
pub fn seal(
    password: &str,
    plain: &[u8],
    salt: [u8; SALT_LEN],
    iv: [u8; IV_LEN],
) -> Result<Vec<u8>, CipherError> {
    let cipher = cipher_for(password, &salt)?;
    let nonce = Nonce::<Aes256Gcm>::try_from(iv.as_slice()).map_err(|_| CipherError::Failed)?;
    // The library returns `ciphertext | tag`
    let sealed = cipher.encrypt(&nonce, plain).map_err(|_| CipherError::Failed)?;
    // The tag is the last 16 bytes; a shorter result cannot happen but must not index out of range
    let split = sealed.len().checked_sub(TAG_LEN).ok_or(CipherError::Failed)?;
    let (body, tag) = sealed.split_at(split);
    // The blob puts the tag before the cipher text: `salt | iv | tag | ciphertext`
    let mut blob = Vec::with_capacity(SALT_LEN + IV_LEN + TAG_LEN + body.len());
    blob.extend_from_slice(&salt);
    blob.extend_from_slice(&iv);
    blob.extend_from_slice(tag);
    blob.extend_from_slice(body);
    Ok(blob)
}

/// Decrypts a blob made by [`seal`] (or by the TypeScript app).
pub fn open(password: &str, blob: &[u8]) -> Result<Vec<u8>, CipherError> {
    // A blob shorter than its header cannot be ours
    if blob.len() < SALT_LEN + IV_LEN + TAG_LEN {
        return Err(CipherError::Damaged);
    }
    let (salt, rest) = blob.split_at(SALT_LEN);
    let (iv, rest) = rest.split_at(IV_LEN);
    let (tag, body) = rest.split_at(TAG_LEN);
    let cipher = cipher_for(password, salt)?;
    let nonce = Nonce::<Aes256Gcm>::try_from(iv).map_err(|_| CipherError::Failed)?;
    // The library wants `ciphertext | tag`, the blob stores the tag first
    let mut sealed = Vec::with_capacity(body.len() + TAG_LEN);
    sealed.extend_from_slice(body);
    sealed.extend_from_slice(tag);
    // A wrong password fails the authentication tag, and so does a changed byte
    cipher
        .decrypt(&nonce, sealed.as_slice())
        .map_err(|_| CipherError::WrongPassword)
}
