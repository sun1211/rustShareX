//! `$TS` `destinations/mega.test.ts` ported: MEGA helpers, login, uploads, the proof of work and the folder list, over a fake
//! HTTP server. Independent values come from python `hashlib.pbkdf2_hmac`, an OpenSSL-made RSA key and the AES of `http-codec`.
//!
//! Original: `FileUploaders/Mega.cs`. Ported from: `$TS packages/core/test/uploaders/destinations/mega.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Answer, Harness, ok, status, with_header};
use serde_json::{Value, json};
use sx_http_codec::aes::{aes_cbc_no_padding, aes_ecb};
use sx_http_codec::base64::{from_hex, to_hex};
use sx_http_codec::hash::{DigestAlgorithm, digest, pbkdf2_hmac_sha512};
use sx_uploaders::destinations::files::mega::{
    self, FileCipher, MegaSession, from_base64_url, to_base64_url,
};

/// The deterministic test bytes of the `$TS` suite.
fn bytes(n: usize, seed: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 31 + seed * 17) & 255) as u8).collect()
}

/// An API answer holding `value` as the single array element.
fn json_answer(value: Value) -> Answer {
    ok(value.to_string())
}

/// The URL with its random sequence number masked.
fn masked(url: &str) -> String {
    // The id is a random start plus a counter, so tests only check its place
    let Some((head, tail)) = url.split_once("id=") else {
        // Chunk addresses carry no sequence number
        return url.to_owned();
    };
    let rest = tail.split_once('&').map_or("", |(_, r)| r);
    format!("{head}id=N{}{rest}", if rest.is_empty() { "" } else { "&" })
}

const PASSWORD: &str = "correct horse";
const EMAIL: &str = "User@Example.com";
// The RSA key (OpenSSL, 1024 bit) and what its public half made of the test session
const RSA_P: &str = "c58e0f718d3fc974e7b891b8619e4cd8b813aecb171202f41e72c94f7ac752bfbf6328597e2fbff23a9d55554ef1ffeae844a733c471f411564d12ae5bfacaa9";
const RSA_Q: &str = "c39c04e581c9ae4d6405ab8ebce644888f7bffee78debac4567eb744c1e100057ca347a7e10287edb740bc00d6a4c7dd73b18350c02ec93c747874e913d89ee7";
const RSA_D: &str = "4921d7251ad1399b3a29c14142798380fef2f598d03d2d7304c9adc263a4bc65e1a52da25e0629cb00a5ea3db633df451b7ac8eb7270b4b990e1b91ebc59ec78472886b47e961e758876ac61f8d44b371657a12fe867c984a34a23f8aec2c9cb2de5b1d39a8a278594b9dadef4815a662be05b8fd64e82bbdc26ff74e4e39491";
const CSID: &str = "A_4lsKRUTDFhKyEQ-kngfR5IAqbbNX3TOICvCelfNI2Wg-LUE138DC41mHLMDMeX6hgpfcIXh8CuhmdKeujtPlk_zrmmXPPMmNiSkwj8tqfWX0onOqOtz7b2LFYfLk-MsHh8HSXBM9Z6CLJXoRLPjPRR3_SHYg6tLyr9-_9ykzIsww";
const SESSION_ID: &str = "Abva-Rg3VnWUs9LxEC9ObYyryukIJ0ZlhKPC4QAfPl18m7rZ-Bc2VXSTsg";
const DERIVED_SALT4: &str = "55b55579ed005b5847ea6cf52f86ce33f9cbe846863e7736b214a53bffb08bc0";
const DERIVED_SALT6: &str = "c432160c3636e188bdfc6e7777e4e6e25ce0aa94fcb5867aacb1baa2f1ee26c8";

/// An MPI: a 16-bit bit length and the number.
fn mpi(hex: &str) -> Vec<u8> {
    let body = from_hex(hex).unwrap();
    // The bit length drops the leading zero bits of the first byte
    let bits = body.len() * 8 - body[0].leading_zeros() as usize;
    let mut out = vec![(bits >> 8) as u8, (bits & 255) as u8];
    out.extend(body);
    out
}

/// The private key blob a MEGA account keeps: p, q, d and u as MPIs, padded to whole blocks and encrypted with the master key.
fn private_blob(master: &[u8]) -> Vec<u8> {
    let mut blob = [mpi(RSA_P), mpi(RSA_Q), mpi(RSA_D), mpi("01")].concat();
    // The blob is zero padded to whole AES blocks
    blob.resize(blob.len().div_ceil(16) * 16, 0);
    aes_ecb(master, &blob, true).unwrap()
}

mod helpers {
    use super::*;

    /// Covers: [F-DST-027]
    #[test]
    fn base64url_round_trips_password_bytes_pad_to_four_and_cut_chars_to_a_byte_chunk_sizes_grow_to_1_mib() {
        // Scenario: odd lengths, a non-Latin character, the chunk ladder, empty file
        for length in [1usize, 2, 3, 16, 31] {
            assert_eq!(
                from_base64_url(&to_base64_url(&bytes(length, 1))).unwrap(),
                bytes(length, 1)
            );
        }
        assert_eq!(to_base64_url(&[251, 255, 254]), "-__-");
        assert_eq!(
            from_base64_url(" ").unwrap_err().message,
            "Invalid MEGA Base64 value."
        );
        assert_eq!(mega::password_bytes("ab"), [97, 98, 0, 0]);
        assert_eq!(mega::password_bytes("abcd"), [97, 98, 99, 100]);
        // The euro sign loses its high byte like the original's char cast
        assert_eq!(mega::password_bytes("é€")[1], 0xac);
        assert_eq!(mega::chunk_sizes(0), [0]);
        assert_eq!(mega::chunk_sizes(1_000_000), [131_072, 262_144, 393_216, 213_568]);
        let big = mega::chunk_sizes(10_000_000);
        assert_eq!(
            big[..9],
            [
                131_072, 262_144, 393_216, 524_288, 655_360, 786_432, 917_504, 1_048_576, 1_048_576
            ]
        );
        assert_eq!(big.iter().sum::<usize>(), 10_000_000);
    }

    /// Covers: [F-DST-027]
    #[test]
    fn file_cipher_ctr_keystream_chained_cbc_mac_and_the_full_key_match_an_independent_computation() {
        // Scenario: two chunks (48 bytes, then 52 with a partial last block) encrypted by the cipher and recomputed independently
        let (key, iv) = (bytes(16, 3), bytes(8, 5));
        let mut cipher = FileCipher::new(&key, &iv).unwrap();
        let plain = bytes(100, 9);
        let (mut first, mut second) = (plain[..48].to_vec(), plain[48..].to_vec());
        cipher.encrypt_chunk(&mut first);
        cipher.encrypt_chunk(&mut second);
        // Independent: counter blocks iv || counter (big-endian) through AES-ECB give the keystream
        let mut key_stream = Vec::new();
        // One CTR block per counter value, counted in the last byte
        for block in 0u8..7 {
            let counter = [iv.clone(), vec![0, 0, 0, 0, 0, 0, 0, block]].concat();
            key_stream.extend(aes_ecb(&key, &counter, true).unwrap());
        }
        let expected: Vec<u8> = plain.iter().zip(&key_stream).map(|(p, k)| p ^ k).collect();
        assert_eq!([first, second].concat(), expected);
        // Independent MAC: per chunk CBC-MAC from IV||IV over zero-padded blocks, folded into the file MAC
        let chunk_mac = |chunk: &[u8]| {
            let mut mac = [iv.clone(), iv.clone()].concat();
            // A CBC-MAC step per 16-byte block
            for piece in chunk.chunks(16) {
                let mut block = piece.to_vec();
                block.resize(16, 0);
                let mixed: Vec<u8> = mac.iter().zip(&block).map(|(m, b)| m ^ b).collect();
                mac = aes_ecb(&key, &mixed, true).unwrap();
            }
            mac
        };
        let mut file_mac = vec![0u8; 16];
        // The chunk MACs fold into the file MAC
        for chunk in [&plain[..48], &plain[48..]] {
            let mixed: Vec<u8> = file_mac
                .iter()
                .zip(chunk_mac(chunk))
                .map(|(f, c)| f ^ c)
                .collect();
            file_mac = aes_ecb(&key, &mixed, true).unwrap();
        }
        let meta: Vec<u8> = (0..4)
            .map(|i| file_mac[i] ^ file_mac[i + 4])
            .chain((0..4).map(|i| file_mac[i + 8] ^ file_mac[i + 12]))
            .collect();
        assert_eq!(cipher.meta_mac().to_vec(), meta);
        let full = cipher.full_file_key();
        assert_eq!(
            full[..8].to_vec(),
            key[..8].iter().zip(&iv).map(|(k, v)| k ^ v).collect::<Vec<_>>()
        );
        assert_eq!(
            full[8..16].to_vec(),
            key[8..16]
                .iter()
                .zip(&meta)
                .map(|(k, m)| k ^ m)
                .collect::<Vec<_>>()
        );
        assert_eq!(full[16..].to_vec(), [iv, meta].concat());
    }

    /// Covers: [F-DST-027]
    #[test]
    fn attributes_are_mega_n_zero_padded_and_cbc_encrypted_with_the_file_key() {
        // Scenario: decrypt independently and read back
        let key = bytes(16, 2);
        let encrypted = mega::encrypt_attributes("shot é.png", &key);
        assert_eq!(encrypted.len() % 16, 0);
        let plain = aes_cbc_no_padding(&key, &[0; 16], &encrypted, false).unwrap();
        let text = String::from_utf8(plain).unwrap();
        assert_eq!(text.trim_end_matches('\0'), "MEGA{\"n\":\"shot é.png\"}");
    }
}

mod login {
    use super::*;

    /// Covers: [F-DST-027]
    #[test]
    fn version_2_accounts_derive_the_key_with_pbkdf2_sha512_unknown_versions_are_refused() {
        // Scenario: compare with python's PBKDF2 (the first half encrypts the master key, the second half is the user hash)
        let salt = bytes(16, 4);
        let info = mega::authentication_info(EMAIL, PASSWORD, 2, Some(&to_base64_url(&salt))).unwrap();
        let derived = from_hex(DERIVED_SALT4).unwrap();
        assert_eq!(info.password_key, derived[..16]);
        assert_eq!(info.user_hash, to_base64_url(&derived[16..]));
        // The shared helper agrees with the reference too
        let direct = pbkdf2_hmac_sha512(&mega::password_bytes(PASSWORD), &salt, 100_000, 32);
        assert_eq!(to_hex(&direct), DERIVED_SALT4);
        let error = mega::authentication_info(EMAIL, PASSWORD, 3, Some("x")).unwrap_err();
        assert_eq!(error.message, "MEGA account version 3 is not supported.");
    }

    /// Covers: [F-DST-027]
    #[test]
    fn version_1_accounts_use_the_legacy_65_536_round_key_and_the_folded_email_hash() {
        // Scenario: recompute both with the AES of http-codec
        let info = mega::authentication_info(EMAIL, "short pw", 1, None).unwrap();
        let mut slice = mega::password_bytes("short pw");
        slice.resize(16, 0);
        let mut key = from_hex("93c467e37db0c7a4d1be3f810152cb56").unwrap();
        // 65 536 rounds through the password slice's key
        for _ in 0..65_536 {
            key = aes_ecb(&slice, &key, true).unwrap();
        }
        assert_eq!(info.password_key, key);
        let mut hash = vec![0u8; 16];
        // The lower-cased email is XORed around the 16-byte block
        for (index, byte) in EMAIL.to_lowercase().bytes().enumerate() {
            hash[index % 16] ^= byte;
        }
        // 16 384 rounds under the password key
        for _ in 0..16_384 {
            hash = aes_ecb(&key, &hash, true).unwrap();
        }
        let folded = [&hash[..4], &hash[8..12]].concat();
        assert_eq!(info.user_hash, to_base64_url(&folded));
    }

    /// Covers: [F-DST-027]
    #[test]
    fn a_full_v2_login_pre_login_the_user_hash_the_master_key_and_the_rsa_decrypted_session_id() {
        // Scenario: a fake server with a real RSA key; the session id must come back as the first 43 plaintext bytes
        let master = bytes(16, 8);
        let derived = from_hex(DERIVED_SALT6).unwrap();
        let harness = Harness::new(
            vec![
                json_answer(json!([{ "v": 2, "s": to_base64_url(&bytes(16, 6)) }])),
                json_answer(json!([{
                    "k": to_base64_url(&aes_ecb(&derived[..16], &master, true).unwrap()),
                    "csid": CSID,
                    "privk": to_base64_url(&private_blob(&master)),
                }])),
            ],
            &[],
        );
        let login = harness
            .run(|env| mega::login(env, &format!(" {EMAIL} "), PASSWORD, Some(" 123456 ")))
            .unwrap();
        assert_eq!(login.session_id, SESSION_ID);
        assert_eq!(login.master_key, to_base64_url(&master));
        let sent = harness.script.sent();
        let pre: Value = serde_json::from_str(&sent[0].body()).unwrap();
        assert_eq!(pre, json!([{ "a": "us0", "user": EMAIL }]));
        let request: Value = serde_json::from_str(&sent[1].body()).unwrap();
        assert_eq!(
            request[0],
            json!({ "a": "us", "user": EMAIL, "uh": to_base64_url(&derived[16..]), "mfa": "123456" })
        );
        // Neither login call carries a session id
        assert!(!sent[0].url.contains("sid="));
        // The decryption is also reachable on its own
        let direct = mega::decrypt_session_id(CSID, &private_blob(&master), &master).unwrap();
        assert_eq!(direct, SESSION_ID);
    }

    /// Covers: [F-DST-027]
    #[test]
    fn fs_10_09_a_temporary_session_is_validated_against_the_master_key_api_errors_keep_their_code_2fa_among_them()
     {
        // Scenario: valid and forged tsid; -26 and -9 answers
        let master = bytes(16, 2);
        let challenge = bytes(16, 3);
        let tsid = [challenge.clone(), aes_ecb(&master, &challenge, true).unwrap()].concat();
        assert!(mega::validate_temporary_session(
            Some(&to_base64_url(&tsid)),
            &master
        ));
        let forged = [challenge.clone(), bytes(16, 9)].concat();
        assert!(!mega::validate_temporary_session(
            Some(&to_base64_url(&forged)),
            &master
        ));
        // Missing and too short ids are never valid
        assert!(!mega::validate_temporary_session(None, &master));
        assert!(!mega::validate_temporary_session(
            Some(&to_base64_url(&bytes(8, 1))),
            &master
        ));
        let salt = bytes(16, 6);
        let derived = from_hex(DERIVED_SALT6).unwrap();
        let pre = || json_answer(json!([{ "v": 2, "s": to_base64_url(&salt) }]));
        let key = to_base64_url(&aes_ecb(&derived[..16], &master, true).unwrap());
        let good = Harness::new(
            vec![
                pre(),
                json_answer(json!([{ "k": key, "tsid": to_base64_url(&tsid) }])),
            ],
            &[],
        );
        assert_eq!(
            good.run(|env| mega::login(env, EMAIL, PASSWORD, None))
                .unwrap()
                .session_id,
            to_base64_url(&tsid)
        );
        let bad = Harness::new(
            vec![
                pre(),
                json_answer(json!([{ "k": key, "tsid": to_base64_url(&bytes(32, 1)) }])),
            ],
            &[],
        );
        assert_eq!(
            bad.run(|env| mega::login(env, EMAIL, PASSWORD, None))
                .unwrap_err()
                .message,
            "MEGA returned an invalid login session."
        );
        let two_factor = Harness::new(vec![pre(), json_answer(json!([-26]))], &[]);
        let error = two_factor
            .run(|env| mega::login(env, EMAIL, PASSWORD, None))
            .unwrap_err();
        assert_eq!(error.code, Some(-26));
        assert_eq!(error.message, "MEGA requires a two-factor authentication code.");
        let missing = Harness::new(vec![json_answer(json!([-9]))], &[]);
        assert_eq!(
            missing
                .run(|env| mega::login(env, EMAIL, PASSWORD, None))
                .unwrap_err()
                .code,
            Some(-9)
        );
    }
}

mod uploads {
    use super::*;

    const TOKEN: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const UP: &str = "https://up.example/abc/";

    fn master() -> Vec<u8> {
        bytes(16, 7)
    }

    fn session() -> MegaSession {
        MegaSession {
            session_id: "SESSION".to_owned(),
            master_key: master(),
        }
    }

    fn node_answer() -> Answer {
        json_answer(json!([{ "f": [{ "h": "N" }] }]))
    }

    /// The error text of one failing upload.
    fn failure(answers: Vec<Answer>, folder: &str, session: &MegaSession) -> String {
        let harness = Harness::new(answers, &[]);
        let result = harness
            .run(|env| mega::upload_with(env, session, folder, "a.bin", b"data"))
            .unwrap();
        assert!(!result.is_success);
        result.errors.to_text()
    }

    /// Covers: [F-DST-027]
    #[test]
    fn uploads_into_the_chosen_folder_encrypted_chunks_at_their_offsets_the_node_with_encrypted_name_and_key_and_the_link_carries_the_key()
     {
        // Scenario: 300 000 bytes → chunks 131072 + 168928; the random source is constant, so key and IV are 0x80 bytes
        let plain = bytes(300_000, 4);
        let harness = Harness::new(
            vec![
                json_answer(json!([{ "p": UP }])),
                ok(""),
                ok(TOKEN),
                json_answer(json!([{ "f": [{ "h": "NODEH" }] }])),
                json_answer(json!(["PUBLICH"])),
            ],
            &[],
        );
        let result = harness
            .run(|env| mega::upload_with(env, &session(), "FOLDER", "shot.png", &plain))
            .unwrap();
        let sent = harness.script.sent();
        let urls: Vec<String> = sent.iter().map(|s| masked(&s.url)).collect();
        assert_eq!(
            urls,
            [
                "https://g.api.mega.co.nz/cs?id=N&sid=SESSION",
                "https://up.example/abc/0",
                "https://up.example/abc/131072",
                "https://g.api.mega.co.nz/cs?id=N&sid=SESSION",
                "https://g.api.mega.co.nz/cs?id=N&sid=SESSION",
            ]
        );
        let first: Value = serde_json::from_str(&sent[0].body()).unwrap();
        assert_eq!(first, json!([{ "a": "u", "ssl": 2, "v": 3, "s": 300_000 }]));
        let node: Value = serde_json::from_str(&sent[3].body()).unwrap();
        assert_eq!(node[0]["a"], "p");
        assert_eq!(node[0]["t"], "FOLDER");
        assert_eq!(node[0]["n"][0]["h"], to_base64_url(TOKEN.as_bytes()));
        assert_eq!(node[0]["n"][0]["t"], 0);
        let link: Value = serde_json::from_str(&sent[4].body()).unwrap();
        assert_eq!(link, json!([{ "a": "l", "n": "NODEH" }]));
        // What MEGA would see: the full key opens with the master key, then the name and the data decrypt
        let full = aes_ecb(
            &master(),
            &from_base64_url(node[0]["n"][0]["k"].as_str().unwrap()).unwrap(),
            false,
        )
        .unwrap();
        let iv = &full[16..24];
        let file_key: Vec<u8> = (0..16)
            // The first half of the key is mixed with the IV, the second with the key tail
            .map(|i| full[i] ^ if i < 8 { iv[i] } else { full[16 + i] })
            .collect();
        let attrs = aes_cbc_no_padding(
            &file_key,
            &[0; 16],
            &from_base64_url(node[0]["n"][0]["a"].as_str().unwrap()).unwrap(),
            false,
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(attrs).unwrap().trim_end_matches('\0'),
            "MEGA{\"n\":\"shot.png\"}"
        );
        let uploaded = [sent[1].bytes.clone(), sent[2].bytes.clone()].concat();
        assert_eq!(uploaded.len(), plain.len());
        // The CTR keystream for every block of the plaintext
        let mut key_stream = Vec::new();
        // The counter is big-endian over the last two bytes
        for block in 0..plain.len().div_ceil(16) {
            let counter = [
                iv.to_vec(),
                vec![0, 0, 0, 0, 0, 0, (block / 256) as u8, (block % 256) as u8],
            ]
            .concat();
            key_stream.extend(aes_ecb(&file_key, &counter, true).unwrap());
        }
        let expected: Vec<u8> = plain.iter().zip(&key_stream).map(|(p, k)| p ^ k).collect();
        assert_eq!(uploaded, expected);
        let url = result.url.unwrap();
        assert!(url.starts_with("https://mega.nz/file/PUBLICH#"));
        let in_link = from_base64_url(url.split_once('#').unwrap().1).unwrap();
        assert_eq!(in_link, full);
        assert!(result.is_success);
    }

    /// Covers: [F-DST-027]
    #[test]
    fn without_a_folder_the_cloud_drive_root_type_2_is_looked_up_first_an_empty_file_sends_one_empty_chunk() {
        // Scenario: node list with a root and a folder; zero bytes
        let harness = Harness::new(
            vec![
                json_answer(json!([{ "f": [{ "h": "OTHER", "t": 1 }, { "h": "ROOT", "t": 2 }] }])),
                json_answer(json!([{ "p": UP }])),
                ok(TOKEN),
                node_answer(),
                json_answer(json!(["PUB"])),
            ],
            &[],
        );
        let result = harness
            .run(|env| mega::upload_with(env, &session(), "", "empty.txt", b""))
            .unwrap();
        let sent = harness.script.sent();
        let list: Value = serde_json::from_str(&sent[0].body()).unwrap();
        assert_eq!(list, json!([{ "a": "f", "c": 1 }]));
        let node: Value = serde_json::from_str(&sent[3].body()).unwrap();
        assert_eq!(node[0]["t"], "ROOT");
        assert_eq!(
            (sent[2].method.as_str(), sent[2].url.as_str()),
            ("POST", "https://up.example/abc/0")
        );
        assert!(sent[2].bytes.is_empty());
        assert!(result.url.unwrap().starts_with("https://mega.nz/file/PUB#"));
    }

    /// Covers: [F-DST-027]
    #[test]
    fn failures_are_reported_once_login_required_api_error_codes_a_bad_or_missing_token_chunk_refusal_missing_handles()
     {
        // Scenario: every failure on its own scripted server
        let session = session();
        let out = MegaSession {
            session_id: String::new(),
            master_key: master(),
        };
        // A scripted upload URL answer
        let up = || json_answer(json!([{ "p": UP }]));
        assert_eq!(
            failure(vec![], "F", &out),
            "MEGA login is required. Log in from Destination settings."
        );
        assert_eq!(
            failure(vec![json_answer(json!([-17]))], "F", &session),
            "The MEGA storage quota has been exceeded."
        );
        assert_eq!(
            failure(vec![json_answer(json!([{}]))], "F", &session),
            "MEGA did not return an upload URL."
        );
        assert!(failure(vec![up(), status(500, "x")], "F", &session).contains("500"));
        assert_eq!(
            failure(vec![up(), ok("-3")], "F", &session),
            "MEGA reported a temporary error. Please try again."
        );
        assert_eq!(
            failure(vec![up(), ok("short")], "F", &session),
            "MEGA returned an invalid upload token (5 bytes)."
        );
        assert_eq!(
            failure(vec![up(), ok("")], "F", &session),
            "MEGA did not return an upload completion handle."
        );
        assert_eq!(
            failure(
                vec![up(), ok(TOKEN), json_answer(json!([{ "f": [] }]))],
                "F",
                &session
            ),
            "MEGA created the file but did not return its node handle."
        );
        assert_eq!(
            failure(
                vec![up(), ok(TOKEN), node_answer(), json_answer(json!([""]))],
                "F",
                &session
            ),
            "MEGA did not return a public file handle."
        );
        assert_eq!(
            failure(vec![ok("<html>")], "F", &session),
            "MEGA returned HTML instead of JSON for API command 'u'."
        );
    }

    /// Covers: [F-DST-027]
    #[test]
    fn a_402_answer_carries_a_proof_of_work_challenge_solved_once_and_the_request_repeated_with_x_hashcash_a_second_402_fails()
     {
        // Scenario: easiest challenge (easiness 255); then two 402s in a row, and a 402 without a challenge
        let token = to_base64_url(&bytes(48, 2));
        let challenge = format!("1:255:0:{token}");
        let blocked = || with_header(status(402, ""), "X-Hashcash", &challenge);
        let harness = Harness::new(
            vec![
                blocked(),
                json_answer(json!([{ "p": UP }])),
                ok(TOKEN),
                node_answer(),
                json_answer(json!(["PUB"])),
            ],
            &[],
        );
        let result = harness
            .run(|env| mega::upload_with(env, &session(), "F", "a.bin", b"data"))
            .unwrap();
        assert!(result.is_success);
        let sent = harness.script.sent();
        assert_eq!(sent[0].header("X-Hashcash"), None);
        assert!(
            sent[1]
                .header("X-Hashcash")
                .unwrap()
                .starts_with(&format!("1:{token}:"))
        );
        assert_eq!(
            failure(vec![blocked(), blocked()], "F", &session()),
            "MEGA proof-of-work verification failed."
        );
        assert_eq!(
            failure(vec![status(402, "")], "F", &session()),
            "MEGA proof-of-work verification failed."
        );
    }

    /// Covers: [F-DST-027]
    #[test]
    fn the_proof_of_work_finds_a_nonce_whose_hash_is_under_the_threshold_and_rejects_malformed_challenges() {
        // Scenario: verify the solution with an independent SHA-256; bad version, bad token length
        let token = bytes(48, 6);
        let solved = mega::hashcash_token(&format!("1:255:0:{}", to_base64_url(&token))).unwrap();
        let nonce = from_base64_url(solved.split(':').nth(2).unwrap()).unwrap();
        let mut buffer = nonce.clone();
        // The token repeated 262 144 times, as the algorithm defines
        for _ in 0..262_144 {
            buffer.extend_from_slice(&token);
        }
        let first = digest(DigestAlgorithm::Sha256, [buffer.as_slice()]);
        let word = u32::from_be_bytes([first[0], first[1], first[2], first[3]]);
        let threshold = ((255u64 & 63) << 1 | 1) * (1u64 << ((255 >> 6) * 7 + 3));
        assert!(u64::from(word) <= threshold);
        assert!(
            mega::hashcash_token("2:1:0:abc")
                .unwrap_err()
                .message
                .contains("invalid proof-of-work challenge")
        );
        let short = format!("1:1:0:{}", to_base64_url(&bytes(10, 1)));
        assert!(
            mega::hashcash_token(&short)
                .unwrap_err()
                .message
                .contains("invalid proof-of-work token")
        );
    }
}

mod folders {
    use super::*;

    /// A folder node: attributes encrypted with its own key, which is itself encrypted with the master key.
    fn folder(handle: &str, parent: &str, name: &str, seed: usize, master: &[u8]) -> Value {
        // Attributes are `MEGA` plus the JSON, zero padded to the block size
        let key = bytes(16, seed);
        let mut text = format!("MEGA{}", json!({ "n": name })).into_bytes();
        text.resize(text.len().div_ceil(16) * 16, 0);
        let attributes = aes_cbc_no_padding(&key, &[0; 16], &text, true).unwrap();
        let wrapped = to_base64_url(&aes_ecb(master, &key, true).unwrap());
        json!({
            "h": handle, "p": parent, "t": 1, "a": to_base64_url(&attributes),
            "k": format!("OTHER:AAAAAAAAAAAAAAAAAAAAAA/OWNER:{wrapped}"),
        })
    }

    /// Covers: [F-DST-027]
    #[test]
    fn lists_the_sub_folders_of_a_parent_the_root_by_default_with_their_decrypted_names_sorted() {
        // Scenario: three folders (one undecryptable, so unnamed and listed first), a foreign key entry first; a file and a deeper folder are skipped
        let master = bytes(16, 7);
        let nodes = json!([
            { "h": "ROOT", "t": 2 },
            folder("F1", "ROOT", "beta", 1, &master),
            folder("F2", "ROOT", "Alpha", 2, &master),
            { "h": "F3", "p": "ROOT", "t": 1, "a": "AAAA", "k": "x:AAAAAAAAAAAAAAAAAAAAAA" },
            { "h": "FILE", "p": "ROOT", "t": 0 },
            folder("F4", "F1", "deep", 4, &master),
        ]);
        let harness = Harness::new(
            vec![
                json_answer(json!([{ "f": nodes }])),
                json_answer(json!([{ "f": nodes }])),
            ],
            &[],
        );
        let session = MegaSession {
            session_id: "S".to_owned(),
            master_key: master.clone(),
        };
        let root = harness.run(|env| mega::folders(env, &session, "")).unwrap();
        let listed: Vec<(&str, &str)> = root.iter().map(|f| (f.id.as_str(), f.name.as_str())).collect();
        assert_eq!(listed, [("F3", ""), ("F2", "Alpha"), ("F1", "beta")]);
        let deeper = harness.run(|env| mega::folders(env, &session, "F1")).unwrap();
        assert_eq!(
            deeper.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
            ["deep"]
        );
        // Edge: no login, and a tree without a Cloud Drive root
        let out = MegaSession {
            session_id: String::new(),
            master_key: master,
        };
        assert!(
            harness
                .run(|env| mega::folders(env, &out, ""))
                .unwrap_err()
                .message
                .contains("MEGA login is required.")
        );
        let empty = Harness::new(vec![json_answer(json!([{ "f": [] }]))], &[]);
        assert_eq!(
            empty
                .run(|env| mega::folders(env, &session, ""))
                .unwrap_err()
                .message,
            "MEGA did not return the Cloud Drive root folder."
        );
    }

    /// Covers: [F-DST-027]
    #[test]
    fn the_destination_needs_a_session_id_and_master_key() {
        // Scenario: default config, then a saved login
        let none = Harness::new(vec![], &[]);
        assert!(!none.run(|env| mega::check_config(env.config)));
        let saved = Harness::new(vec![], &[("MegaSessionID", "S"), ("MegaMasterKey", "K")]);
        assert!(saved.run(|env| mega::check_config(env.config)));
    }
}
