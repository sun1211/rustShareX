//! R-17: the app's `PasswordCipher` (the `SecretsCipher` the settings feature gets for `.sxb` exports and imports).
//!
//! Ported from: `$TS packages/node/test/secrets-cipher.test.ts` (the three cases, on the production cipher). The pure `seal` and
//! `open` functions and the byte layout are tested in `libs/config/tests/backup_secrets_cipher.rs`; this file tests what only
//! the app's cipher has: a fresh random salt and iv for every export, and the same text for a wrong password and a cut blob.
//!
//! Covers: [F-SET-15] [FS-02-06]

#![allow(clippy::expect_used, clippy::unwrap_used)]

use sharex_desktop::secrets_cipher::PasswordCipher;
use sx_feature_settings::SecretsCipher;

/// A blob the `$TS` cipher made (`libs/config/tests/fixtures/make_ts_cipher_blobs.mjs` ran the `$TS` code under Node).
const TS_BLOBS: &str = include_str!("../../../libs/config/tests/fixtures/ts_cipher_blobs.json");

/// Covers: [F-SET-15] round trip with the right password, and the blob never shows the plain text
/// Ported: `$TS` secrets-cipher.test.ts "round-trips with the right password and never shows the plain text"
#[test]
fn the_app_cipher_round_trips_with_the_password_and_the_blob_hides_the_plain_text() {
    let cipher = PasswordCipher;
    let plain = br#"{"app.token":"s3cret"}"#;
    // 1. Encrypt with the `$TS` test's password
    let blob = cipher.encrypt("correct horse", plain).unwrap();
    // 2. 16 salt + 12 iv + 16 tag + the cipher text of the same length as the plain text
    assert_eq!(blob.len(), 44 + plain.len());
    // 3. The secret is nowhere in the blob
    assert!(
        !blob.windows(6).any(|w| w == b"s3cret"),
        "the plain text is in the blob"
    );
    // 4. The right password gives the plain text back
    assert_eq!(cipher.decrypt("correct horse", &blob).unwrap(), plain);
}

/// Covers: [F-SET-15] two encryptions of the same text differ: a fresh random salt and iv for every export
/// Ported: `$TS` secrets-cipher.test.ts "two encryptions of the same text differ (random salt and iv)"
#[test]
fn two_encryptions_of_the_same_text_differ_in_salt_iv_and_cipher_text() {
    let cipher = PasswordCipher;
    let a = cipher.encrypt("pw", &[1, 2, 3]).unwrap();
    let b = cipher.encrypt("pw", &[1, 2, 3]).unwrap();
    // 1. The blobs differ
    assert_ne!(a, b);
    // 2. The salt (bytes 0..16) and the iv (16..28) are each fresh, not only the tag
    assert_ne!(a[..16], b[..16], "the salt was reused");
    assert_ne!(a[16..28], b[16..28], "the iv was reused");
    // 3. Both still open
    assert_eq!(cipher.decrypt("pw", &a).unwrap(), vec![1, 2, 3]);
    assert_eq!(cipher.decrypt("pw", &b).unwrap(), vec![1, 2, 3]);
}

/// Covers: [F-SET-15] a wrong password, a changed byte and a truncated blob are refused with the `$TS` messages
/// Ported: `$TS` secrets-cipher.test.ts "a wrong password, a changed byte and a truncated blob are refused"
#[test]
fn a_wrong_password_a_changed_byte_and_a_truncated_blob_are_refused() {
    let cipher = PasswordCipher;
    let blob = cipher.encrypt("pw", b"hello").unwrap();
    // 1. Another password
    let wrong = cipher.decrypt("other", &blob).unwrap_err();
    assert!(wrong.contains("Wrong password"), "{wrong}");
    // 2. The last byte changed (the `$TS` test flips the last byte)
    let mut tampered = blob.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 1;
    let changed = cipher.decrypt("pw", &tampered).unwrap_err();
    assert!(changed.contains("Wrong password"), "{changed}");
    // 3. A blob cut to 20 bytes is shorter than the 44 byte header
    let cut = cipher.decrypt("pw", &blob[..20]).unwrap_err();
    assert!(cut.contains("damaged"), "{cut}");
    // 4. The boundary: 43 bytes is still damaged
    let short = cipher.decrypt("pw", &blob[..43]).unwrap_err();
    assert!(short.contains("damaged"), "{short}");
}

/// Covers: [F-SET-15][FS-02-06] the app's cipher opens a blob the `$TS` cipher made
#[test]
fn the_app_cipher_opens_a_blob_made_by_the_ts_cipher() {
    let fixture: serde_json::Value = serde_json::from_str(TS_BLOBS).expect("the fixture is JSON");
    let case = &fixture["cases"][0];
    // 1. The hex of the blob the `$TS` code made for "correct horse"
    let hex = case["blobHex"].as_str().unwrap();
    let blob: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    // 2. It opens to the plain text the `$TS` run encrypted
    let opened = PasswordCipher
        .decrypt(case["password"].as_str().unwrap(), &blob)
        .unwrap();
    assert_eq!(String::from_utf8(opened).unwrap(), r#"{"app.token":"s3cret"}"#);
}
