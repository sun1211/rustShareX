//! `$TS` `formats/aes.test.ts` ported: the AES block cipher MEGA needs (FIPS 197, raw ECB and CBC without padding).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_http_codec::aes::{AesKey, aes_cbc_no_padding, aes_ecb};
use sx_http_codec::base64::{from_hex, to_hex};
use sx_http_codec::error::CodecError;

/// Bytes `00 01 02 ...` of the given length (the key of the FIPS 197 appendix C examples).
fn seq(length: u8) -> Vec<u8> {
    (0..length).collect()
}

/// The plaintext of the FIPS 197 examples.
fn plain() -> Vec<u8> {
    from_hex("00112233445566778899aabbccddeeff").unwrap()
}

/// Covers: [F-DST-027]
#[test]
fn matches_the_fips_197_example_vectors_for_128_192_and_256_bit_keys_both_directions() {
    // Ported: aes.test.ts "matches the FIPS 197 example vectors for 128, 192 and 256-bit keys, both directions"
    let vectors = [
        (16u8, "69c4e0d86a7b0430d8cdb78070b4c55a"),
        (24, "dda97ca4864cdfe06eaf70a0ec0d7191"),
        (32, "8ea2b7ca516745bfeafc49904b496089"),
    ];
    // Every key size encrypts to the published block and decrypts back
    for (key_length, cipher_hex) in vectors {
        let aes = AesKey::new(&seq(key_length)).unwrap();
        let block: [u8; 16] = plain().try_into().unwrap();
        assert_eq!(to_hex(&aes.encrypt_block(&block)), cipher_hex);
        let cipher: [u8; 16] = from_hex(cipher_hex).unwrap().try_into().unwrap();
        assert_eq!(aes.decrypt_block(&cipher).to_vec(), plain());
    }
}

/// Covers: [F-DST-027]
#[test]
fn ecb_transforms_each_block_alone_cbc_chains_them_both_round_trip_and_reject_partial_blocks() {
    // Ported: aes.test.ts "ECB transforms each block alone; CBC chains them; both round-trip and reject partial blocks"
    let key = seq(16);
    // Three blocks where the first two are equal
    let mut data = vec![0u8; 48];
    data[..16].copy_from_slice(&plain());
    data[16..32].copy_from_slice(&plain());
    let ecb = aes_ecb(&key, &data, true).unwrap();
    // Equal plaintext blocks stay equal in ECB
    assert_eq!(ecb[..16], ecb[16..32]);
    assert_eq!(aes_ecb(&key, &ecb, false).unwrap(), data);
    let iv = [0u8; 16];
    let cbc = aes_cbc_no_padding(&key, &iv, &data, true).unwrap();
    // With a zero IV the first block equals ECB, and chaining makes the second differ
    assert_eq!(cbc[..16], ecb[..16]);
    assert_ne!(cbc[..16], cbc[16..32]);
    assert_eq!(aes_cbc_no_padding(&key, &iv, &cbc, false).unwrap(), data);
    // Partial blocks and odd key sizes are refused
    assert_eq!(aes_ecb(&key, &[0; 15], true), Err(CodecError::AesBlockSize));
    assert_eq!(
        aes_cbc_no_padding(&key, &iv, &[0; 17], false),
        Err(CodecError::AesBlockSize)
    );
    assert_eq!(AesKey::new(&[0; 10]).err(), Some(CodecError::AesKeySize));
}

/// Covers: [F-DST-027]
#[test]
fn empty_data_is_a_whole_number_of_zero_blocks() {
    // Edge: nothing to transform is valid and returns nothing
    assert_eq!(aes_ecb(&seq(16), &[], true), Ok(Vec::new()));
    assert_eq!(aes_cbc_no_padding(&seq(16), &[0; 16], &[], false), Ok(Vec::new()));
}
