//! R-17: the password cipher of `.sxb` backups (deviation X3, `docs/adr/0021-backup-password-cipher.md`).
//!
//! Ported from: `$TS packages/node/test/secrets-cipher.test.ts` (three cases) and `packages/node/src/node-secrets-cipher.ts`.
//! The blob format is `salt (16) | iv (12) | tag (16) | ciphertext`, AES-256-GCM, key = scrypt(N = 2^15, r = 8, p = 1) of the
//! UTF-8 password. The expected values come from `fixtures/ts_cipher_blobs.json`, which `fixtures/make_ts_cipher_blobs.mjs`
//! made by running the `$TS` code under Node (nothing in it was computed by Rust code). `random salt and iv per export` is a
//! property of the desktop app's `PasswordCipher`, so it is tested in `apps/desktop/tests/secrets_cipher.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_config::backup::secrets_cipher::{CipherError, IV_LEN, SALT_LEN, TAG_LEN, open, seal};

/// The blobs the `$TS` cipher made (see the file header for the generating command).
const TS_BLOBS: &str = include_str!("fixtures/ts_cipher_blobs.json");

/// The salt of the pinned blob: bytes 0x00..0x0f (the `$TS` code was run with its random draw replaced by this).
const SALT: [u8; SALT_LEN] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
/// The iv of the pinned blob: bytes 100..111.
const IV: [u8; IV_LEN] = [100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111];
/// The plain text of the `$TS` test "round-trips with the right password".
const PLAIN: &str = r#"{"app.token":"s3cret"}"#;
/// The password of the same test.
const PASSWORD: &str = "correct horse";

/// Bytes of the hex text (the fixture stores blobs as hex so a diff shows what changed).
fn unhex(text: &str) -> Vec<u8> {
    // Two hex digits make one byte
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex digit pair"))
        .collect()
}

/// The parsed fixture file.
fn fixture() -> serde_json::Value {
    serde_json::from_str(TS_BLOBS).expect("the fixture is JSON")
}

/// The pinned blob the `$TS` code made with the salt and iv above.
fn pinned_blob() -> Vec<u8> {
    unhex(fixture()["pinned"]["blobHex"].as_str().expect("pinned blob"))
}

/// Covers: [F-SET-15][FS-02-06] round trip with the right password, and the blob never shows the plain text
/// Ported: `$TS` secrets-cipher.test.ts "round-trips with the right password and never shows the plain text"
#[test]
fn a_sealed_blob_opens_with_the_password_and_never_shows_the_plain_text() {
    // 1. Seal with a known salt and iv
    let blob = seal(PASSWORD, PLAIN.as_bytes(), SALT, IV).unwrap();
    // 2. The blob is the 44 byte header and the cipher text, which is as long as the plain text
    assert_eq!(blob.len(), SALT_LEN + IV_LEN + TAG_LEN + PLAIN.len());
    assert_eq!(blob.len(), 44 + 22);
    // 3. The layout is `salt | iv | tag | ciphertext`: the first 28 bytes are the salt and the iv as given
    assert_eq!(&blob[..16], &SALT);
    assert_eq!(&blob[16..28], &IV);
    // 4. The secret does not appear anywhere in the blob (the `$TS` test decodes it as latin1; bytes are the same view)
    assert!(
        !blob.windows(6).any(|w| w == b"s3cret"),
        "the plain text is in the blob"
    );
    // 5. The right password gives the plain text back, byte for byte
    assert_eq!(open(PASSWORD, &blob).unwrap(), PLAIN.as_bytes());
}

/// Covers: [F-SET-15][FS-02-06] a blob made by the `$TS` cipher opens in Rust
/// Ported: the cross-app promise of ADR 0021 option A ("a backup opens in either app")
#[test]
fn a_blob_made_by_the_ts_cipher_opens_in_rust() {
    let fixture = fixture();
    let cases = fixture["cases"].as_array().expect("cases");
    // The three blobs the `$TS` code made with fresh random salts and ivs
    assert_eq!(cases.len(), 3);
    // Each one opens with its own password to its own plain text
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let blob = unhex(case["blobHex"].as_str().unwrap());
        let opened =
            open(case["password"].as_str().unwrap(), &blob).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            String::from_utf8(opened).unwrap(),
            case["plainText"].as_str().unwrap(),
            "{name}"
        );
    }
}

/// Covers: [F-SET-15][FS-02-06] a blob made in Rust is the blob the `$TS` cipher makes, so the `$TS` code opens it
/// The `$TS` code was run with the same salt and iv and opened its own blob (the generator checks that); equal bytes
/// therefore mean the `$TS` `decrypt` opens what `seal` writes.
#[test]
fn a_blob_sealed_in_rust_equals_the_blob_the_ts_cipher_makes_with_the_same_salt_and_iv() {
    let fixture = fixture();
    // 1. The fixture says which salt and iv the `$TS` run used
    assert_eq!(unhex(fixture["pinned"]["saltHex"].as_str().unwrap()), SALT);
    assert_eq!(unhex(fixture["pinned"]["ivHex"].as_str().unwrap()), IV);
    // 2. Rust, with the same inputs, writes the same 66 bytes
    let blob = seal(PASSWORD, PLAIN.as_bytes(), SALT, IV).unwrap();
    assert_eq!(blob, pinned_blob());
    assert_eq!(blob.len(), 66);
}

/// Covers: [F-SET-15] the password is its UTF-8 bytes, as Node passes a string (ADR 0021, consequences)
#[test]
fn the_password_is_its_utf8_bytes_so_another_unicode_form_of_it_is_a_wrong_password() {
    let fixture = fixture();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "unicode-password")
        .expect("the unicode case");
    let blob = unhex(case["blobHex"].as_str().unwrap());
    // 1. The password as the `$TS` run wrote it (composed ä and ö) opens the blob
    assert_eq!(
        case["password"].as_str().unwrap(),
        "p\u{e4}ssw\u{f6}rd \u{2713} \u{65e5}\u{672c}"
    );
    assert!(open(case["password"].as_str().unwrap(), &blob).is_ok());
    // 2. The same letters typed as base letter + combining mark are other bytes, so another key
    let decomposed = "pa\u{308}sswo\u{308}rd \u{2713} \u{65e5}\u{672c}";
    assert_eq!(open(decomposed, &blob), Err(CipherError::WrongPassword));
}

/// Covers: [F-SET-15][FS-02-06] a wrong password, a changed byte anywhere and a cut blob are refused
/// Ported: `$TS` secrets-cipher.test.ts "a wrong password, a changed byte and a truncated blob are refused" (+ every field)
#[test]
fn a_wrong_password_a_changed_byte_and_a_cut_blob_are_refused() {
    let blob = seal("pw", b"hello", SALT, IV).unwrap();
    // 1. The right password opens it
    assert_eq!(open("pw", &blob).unwrap(), b"hello");
    // 2. Another password fails the tag, and the message is the one of the `$TS` cipher
    let wrong = open("other", &blob).unwrap_err();
    assert_eq!(wrong, CipherError::WrongPassword);
    assert_eq!(wrong.to_string(), "Wrong password");
    // 3. One changed byte in each field (salt, iv, tag, first and last byte of the cipher text) is refused the same way
    for position in [0, SALT_LEN - 1, SALT_LEN, 27, 28, 43, 44, blob.len() - 1] {
        let mut changed = blob.clone();
        changed[position] ^= 1;
        assert_eq!(
            open("pw", &changed),
            Err(CipherError::WrongPassword),
            "byte {position}"
        );
    }
    // 4. A byte added to the end changes the length of the cipher text, which the tag also covers
    let mut longer = blob.clone();
    longer.push(0);
    assert_eq!(open("pw", &longer), Err(CipherError::WrongPassword));
    // 5. A blob shorter than its own 44 byte header is damaged, whatever the password (the `$TS` message names "damaged")
    for length in [0, 1, 20, 43] {
        let damaged = open("pw", &blob[..length]).unwrap_err();
        assert_eq!(damaged, CipherError::Damaged, "length {length}");
        assert!(damaged.to_string().contains("damaged"), "{damaged}");
    }
    // 6. Exactly the header (44 bytes) is long enough to be tried: a blob of zeros fails the tag, it is not "damaged"
    assert_eq!(open("pw", &[0_u8; 44]), Err(CipherError::WrongPassword));
}

/// Covers: [F-SET-15] boundary: the smallest valid blob is a header without cipher text (an empty plain text)
#[test]
fn an_empty_plain_text_seals_to_exactly_the_44_byte_header_and_opens_to_nothing() {
    // 1. Rust writes 44 bytes for nothing
    let blob = seal("pw", b"", SALT, IV).unwrap();
    assert_eq!(blob.len(), 44);
    assert_eq!(open("pw", &blob).unwrap(), Vec::<u8>::new());
    // 2. The `$TS` cipher's own empty blob has the same length and opens in Rust
    let fixture = fixture();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "empty-plain")
        .expect("the empty case");
    let ts_blob = unhex(case["blobHex"].as_str().unwrap());
    assert_eq!(ts_blob.len(), 44);
    assert_eq!(open("pw", &ts_blob).unwrap(), Vec::<u8>::new());
}
