//! Digests and HMAC: MD5, SHA-1, SHA-256, SHA-512 (RustCrypto), as lower-case hex or raw bytes.
//!
//! Ported from: `$TS packages/core/src/interfaces/hasher.ts` (`Hasher`) and `testing/pure-hasher`.

use hmac::{Hmac, Mac};
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest as _, Sha256, Sha512};

use crate::base64::to_hex;

/// A digest algorithm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigestAlgorithm {
    /// MD5 (legacy checksums only).
    Md5,
    /// SHA-1 (OAuth 1.0a HMAC-SHA1).
    Sha1,
    /// SHA-256.
    Sha256,
    /// SHA-512.
    Sha512,
}

/// The digest of `chunks` (a stream of blocks), as raw bytes.
pub fn digest<'a>(algorithm: DigestAlgorithm, chunks: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    // Feed every chunk to the hasher of the chosen algorithm
    match algorithm {
        DigestAlgorithm::Md5 => {
            // MD5 (legacy checksums only)
            let mut h = Md5::new();
            chunks.into_iter().for_each(|c| h.update(c));
            h.finalize().to_vec()
        }
        DigestAlgorithm::Sha1 => {
            let mut h = Sha1::new();
            chunks.into_iter().for_each(|c| h.update(c));
            h.finalize().to_vec()
        }
        DigestAlgorithm::Sha256 => {
            let mut h = Sha256::new();
            chunks.into_iter().for_each(|c| h.update(c));
            h.finalize().to_vec()
        }
        DigestAlgorithm::Sha512 => {
            let mut h = Sha512::new();
            chunks.into_iter().for_each(|c| h.update(c));
            h.finalize().to_vec()
        }
    }
}

/// The digest of one buffer, as lower-case hex.
pub fn digest_hex(algorithm: DigestAlgorithm, data: &[u8]) -> String {
    to_hex(&digest(algorithm, [data]))
}

/// HMAC-SHA-256; every key length is valid, so there is no error case.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    // HMAC accepts keys of any length; a failure cannot happen, and an empty result would fail every comparison
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key) else {
        return Vec::new();
    };
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// HMAC-SHA-1.
pub fn hmac_sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    // Same as above for SHA-1
    let Ok(mut mac) = Hmac::<Sha1>::new_from_slice(key) else {
        return Vec::new();
    };
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// PBKDF2 with HMAC-SHA-512 (RFC 8018), at most 64 output bytes (one block; MEGA needs 32).
pub fn pbkdf2_hmac_sha512(password: &[u8], salt: &[u8], rounds: u32, length: usize) -> Vec<u8> {
    // Only the first block is implemented; longer outputs are not needed
    if length > 64 || rounds == 0 {
        return Vec::new();
    }
    // U1 = HMAC(password, salt || INT_32_BE(1))
    let mut first = salt.to_vec();
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha512(password, &first);
    let mut block = u.clone();
    // Each further round hashes the previous output and XORs it into the block
    for _ in 1..rounds {
        u = hmac_sha512(password, &u);
        // XOR the round output into the accumulated block
        block.iter_mut().zip(&u).for_each(|(b, x)| *b ^= x);
    }
    block.truncate(length);
    block
}

/// HMAC-SHA-512.
pub fn hmac_sha512(key: &[u8], data: &[u8]) -> Vec<u8> {
    // Same as above for SHA-512
    let Ok(mut mac) = Hmac::<Sha512>::new_from_slice(key) else {
        return Vec::new();
    };
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-DST-027]
    #[test]
    fn pbkdf2_sha512_matches_the_reference_vector() {
        // Fixture from python hashlib.pbkdf2_hmac('sha512', b'password', b'salt', 2, 32)
        let got = pbkdf2_hmac_sha512(b"password", b"salt", 2, 32);
        assert_eq!(
            to_hex(&got),
            "e1d9c16aa681708a45f5c7c4e215ceb66e011a2e9f0040713f18aefdb866d53c"
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn passes_the_fips_vectors_and_streams_chunks() {
        // Ported: formats-http.test.ts "pure hasher › passes the FIPS vector and streams chunks"
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(digest_hex(DigestAlgorithm::Sha256, b"abc"), abc);
        assert_eq!(
            to_hex(&digest(DigestAlgorithm::Sha256, [&b"a"[..], &b"bc"[..]])),
            abc
        );
        // Known answers: empty input and the other algorithms
        assert_eq!(
            digest_hex(DigestAlgorithm::Md5, b""),
            "d41d8cd98f00b204e9800998ecf8427e"
        );
        assert_eq!(
            digest_hex(DigestAlgorithm::Sha1, b"abc"),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert!(digest_hex(DigestAlgorithm::Sha512, b"abc").starts_with("ddaf35a193617aba"));
    }

    /// Covers: [F-UP-01]
    #[test]
    fn hmac_matches_rfc_vectors_with_long_and_short_keys() {
        // Known answers: RFC 2202 test case 2 (SHA-1) and RFC 4231 test case 2 (SHA-256)
        assert_eq!(
            to_hex(&hmac_sha1(b"Jefe", b"what do ya want for nothing?")),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
        assert_eq!(
            to_hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // Edge: a key longer than the block size (100 bytes) and an empty key both work
        assert_eq!(hmac_sha256(&[b'k'; 100], b"").len(), 32);
        assert_eq!(hmac_sha1(b"", b"x").len(), 20);
    }
}
