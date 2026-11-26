//! PKCE (RFC 7636) code verifier and challenge.
//!
//! Original: `OAuth2Info` PKCE helpers. Ported from: `$TS packages/core/src/formats/http/pkce.ts`.

use crate::base64::to_base64_url;
use crate::error::CodecError;
use crate::hash::{DigestAlgorithm, digest};

/// The 66 unreserved characters a verifier may use.
const ALPHABET: &[u8; 66] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";

/// Builds a verifier from 43 to 128 random bytes (the caller supplies the randomness).
pub fn create_code_verifier(random: &[u8]) -> Result<String, CodecError> {
    // RFC 7636 §4.1: the verifier is 43–128 characters
    if !(43..=128).contains(&random.len()) {
        return Err(CodecError::PkceLength);
    }
    // Map each byte into the alphabet
    Ok(random
        .iter()
        .map(|b| {
            ALPHABET
                .get(usize::from(*b) % ALPHABET.len())
                .copied()
                .map_or('-', char::from)
        })
        .collect())
}

/// The S256 challenge: base64url(SHA-256(verifier)) without padding.
pub fn code_challenge_s256(verifier: &str) -> String {
    to_base64_url(&digest(DigestAlgorithm::Sha256, [verifier.as_bytes()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn challenge_matches_rfc_7636_appendix_b() {
        // Ported: oauth.test.ts "pkce › S256 challenge (RFC 7636 App. B)"
        assert_eq!(
            code_challenge_s256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn verifier_length_and_alphabet() {
        // Boundaries: 43 and 128 pass, 42 and 129 fail
        assert_eq!(create_code_verifier(&[7; 43]).map(|v| v.len()), Ok(43));
        assert_eq!(create_code_verifier(&[255; 128]).map(|v| v.len()), Ok(128));
        assert_eq!(create_code_verifier(&[0; 42]), Err(CodecError::PkceLength));
        assert_eq!(create_code_verifier(&[0; 129]), Err(CodecError::PkceLength));
        // Every byte value maps into the unreserved alphabet
        let all: Vec<u8> = (0..=255).collect();
        let verifier = create_code_verifier(&all[..128]).unwrap_or_default();
        assert!(verifier.bytes().all(|b| ALPHABET.contains(&b)));
    }
}
