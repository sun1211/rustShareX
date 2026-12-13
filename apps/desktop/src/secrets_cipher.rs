//! The password cipher of settings backups on this machine (R-17).
//!
//! Original: ShareX has none. Ported from: `$TS packages/node/src/node-secrets-cipher.ts` (`createNodeSecretsCipher`). The
//! cipher itself is `sx_config::backup::secrets_cipher` (pure, so a test can pin the salt and the iv); this adapter only draws
//! those from the operating system's random source and turns the errors into the text the settings feature expects.

use sx_config::backup::secrets_cipher::{IV_LEN, SALT_LEN, open, seal};
use sx_feature_settings::SecretsCipher;

/// AES-256-GCM with a scrypt key, in the `.sxb` format of the TypeScript app.
#[derive(Clone, Copy, Debug, Default)]
pub struct PasswordCipher;

impl SecretsCipher for PasswordCipher {
    fn encrypt(&self, password: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
        // A fresh salt and iv for every backup: an iv used twice under one key breaks GCM
        let mut salt = [0_u8; SALT_LEN];
        let mut iv = [0_u8; IV_LEN];
        // No random source means no safe backup; the export is refused rather than written with a fixed iv
        getrandom::fill(&mut salt).map_err(|error| error.to_string())?;
        getrandom::fill(&mut iv).map_err(|error| error.to_string())?;
        seal(password, plain, salt, iv).map_err(|error| error.to_string())
    }

    fn decrypt(&self, password: &str, blob: &[u8]) -> Result<Vec<u8>, String> {
        // A wrong password fails the authentication tag, so nothing but the real text is ever returned
        open(password, blob).map_err(|error| error.to_string())
    }
}
