//! MEGA: the client encrypts the file (AES-128 CTR with a CBC-MAC), uploads it in growing chunks and creates the node itself;
//! the decryption key lives only in the public link's fragment. Login derives the keys on this machine (PBKDF2-SHA512 for
//! version-2 accounts, the legacy 65 536-round scheme for version-1), decrypts the RSA session id and takes two-factor codes.
//!
//! Original: `FileUploaders/Mega.cs`. Ported from: `$TS destinations/mega.ts`.

use num_bigint::BigUint;
use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::aes::{AesKey, aes_cbc_no_padding, aes_ecb};
use sx_http_codec::base64::{base64_url_to_bytes, to_base64_url as encode_base64_url};
use sx_http_codec::hash::{DigestAlgorithm, digest, pbkdf2_hmac_sha512};

use crate::destinations::common::{non_empty, random_bytes, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, RequestOptions};
use crate::types::{ConfigSource, UploadResult};

const API_URL: &str = "https://g.api.mega.co.nz/cs";
const PUBLIC_FILE_URL: &str = "https://mega.nz/file/";
/// Original: `InitialChunkSize` / `MaximumChunkSize`: chunks grow by 128 KiB up to 1 MiB.
const INITIAL_CHUNK: usize = 128 * 1024;
const MAXIMUM_CHUNK: usize = 1024 * 1024;
/// Original: `UploadTokenLength`: MEGA answers the last chunk with a 36-byte completion token.
const UPLOAD_TOKEN_LENGTH: usize = 36;

/// A MEGA failure: the API's negative code (when there is one) and the text to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegaError {
    /// The API error code, `None` for a failure on this side.
    pub code: Option<i64>,
    /// The text for the user.
    pub message: String,
}

impl MegaError {
    /// A failure on this side.
    fn local(message: impl Into<String>) -> Self {
        Self {
            code: None,
            message: message.into(),
        }
    }

    /// Original: `MegaApiException`: MEGA answered a negative number.
    fn api(code: i64) -> Self {
        Self {
            code: Some(code),
            message: error_message(code),
        }
    }
}

/// Why a step stopped: a failure to report, or the user's stop.
enum Failure {
    /// A MEGA failure.
    Mega(MegaError),
    /// The user stopped the upload.
    Cancelled,
}

impl From<MegaError> for Failure {
    fn from(error: MegaError) -> Self {
        Self::Mega(error)
    }
}

impl From<Cancelled> for Failure {
    fn from(_: Cancelled) -> Self {
        Self::Cancelled
    }
}

impl Failure {
    /// The failure as the public error (a stop has no text of its own).
    fn into_error(self) -> MegaError {
        // A stop surfaces to the callers of login and folders as a plain text
        match self {
            Self::Mega(error) => error,
            Self::Cancelled => MegaError::local("The request was cancelled."),
        }
    }
}

/// Original: `GetErrorMessage`.
fn error_message(code: i64) -> String {
    // Known codes have a sentence of their own
    let known = match code {
        -3 => "MEGA reported a temporary error. Please try again.",
        -4 => "MEGA is rate limiting requests. Please try again later.",
        -9 => "The requested MEGA item was not found.",
        -11 => "MEGA denied access to the requested item.",
        -14 => "MEGA rejected an encryption key.",
        -15 => "The MEGA session is invalid or expired.",
        -16 => "The MEGA account is blocked.",
        -17 => "The MEGA storage quota has been exceeded.",
        -18 => "MEGA is temporarily unavailable.",
        -26 => "MEGA requires a two-factor authentication code.",
        -27 => "The MEGA two-factor authentication code is invalid.",
        -29 => "MEGA requires additional proof-of-work verification for this request.",
        // Anything else names its number
        _ => return format!("MEGA API error: {code}."),
    };
    known.to_owned()
}

/// The login MEGA needs for an API call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegaSession {
    /// The session id.
    pub session_id: String,
    /// The 16-byte account master key.
    pub master_key: Vec<u8>,
}

/// Original: `MegaSessionInfo`: what the settings keep (the key as Base64URL).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegaSessionInfo {
    /// The session id.
    pub session_id: String,
    /// The master key as Base64URL.
    pub master_key: String,
}

/// A folder of the MEGA tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegaFolder {
    /// The node handle.
    pub id: String,
    /// The decrypted name (empty when it cannot be read).
    pub name: String,
}

/// Original: `Mega.FromBase64URL`.
///
/// # Errors
/// An empty or malformed value.
pub fn from_base64_url(value: &str) -> Result<Vec<u8>, MegaError> {
    // An empty value is no key
    if value.trim().is_empty() {
        return Err(MegaError::local("Invalid MEGA Base64 value."));
    }
    base64_url_to_bytes(value).map_err(|_| MegaError::local("Invalid MEGA Base64 value."))
}

/// Original: `Mega.ToBase64URL`.
pub fn to_base64_url(data: &[u8]) -> String {
    encode_base64_url(data)
}

/// AES-ECB over whole blocks, with a MEGA error for a bad key or length.
fn ecb(key: &[u8], data: &[u8], encrypt: bool) -> Result<Vec<u8>, MegaError> {
    aes_ecb(key, data, encrypt).map_err(|_| MegaError::local("MEGA data could not be processed."))
}

/// AES-CBC with a zero IV over whole blocks.
fn cbc(key: &[u8], data: &[u8], encrypt: bool) -> Result<Vec<u8>, MegaError> {
    aes_cbc_no_padding(key, &[0; 16], data, encrypt)
        .map_err(|_| MegaError::local("MEGA data could not be processed."))
}

// — Key derivation —

/// The keys a password yields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticationInfo {
    /// The key that encrypts the master key.
    pub password_key: Vec<u8>,
    /// What proves the password to MEGA, as Base64URL.
    pub user_hash: String,
}

/// Original: `PasswordToBytes`: each UTF-16 unit cut to one byte, padded with zeros to a multiple of four.
pub fn password_bytes(password: &str) -> Vec<u8> {
    // The original casts each UTF-16 unit to a byte, dropping the high half
    let mut bytes: Vec<u8> = password.encode_utf16().map(|unit| (unit & 0xff) as u8).collect();
    bytes.resize(bytes.len().div_ceil(4) * 4, 0);
    bytes
}

/// A fixed AES key from 16 bytes.
fn aes_key(key: &[u8]) -> Result<AesKey, MegaError> {
    AesKey::new(key).map_err(|_| MegaError::local("MEGA data could not be processed."))
}

/// A block of exactly 16 bytes.
fn block_of(bytes: &[u8]) -> [u8; 16] {
    let mut block = [0u8; 16];
    // A shorter input is zero padded, a longer one cut
    let take = bytes.len().min(16);
    block[..take].copy_from_slice(&bytes[..take]);
    block
}

/// Original: `PrepareLegacyPasswordKey`: 65 536 rounds of AES over a fixed block, keyed by each 16-byte slice of the password.
fn legacy_password_key(password: &[u8]) -> Result<Vec<u8>, MegaError> {
    let mut key: [u8; 16] = [
        0x93, 0xc4, 0x67, 0xe3, 0x7d, 0xb0, 0xc7, 0xa4, 0xd1, 0xbe, 0x3f, 0x81, 0x01, 0x52, 0xcb, 0x56,
    ];
    // One AES key per 16-byte slice of the password (the last slice is zero padded)
    let encryptors = password
        .chunks(16)
        .map(|slice| aes_key(&block_of(slice)))
        .collect::<Result<Vec<_>, _>>()?;
    // Every round passes the block through each key in turn
    for _ in 0..65_536 {
        for encryptor in &encryptors {
            key = encryptor.encrypt_block(&key);
        }
    }
    Ok(key.to_vec())
}

/// Original: `CreateLegacyUserHash`: the e-mail folded into 16 bytes, 16 384 AES rounds, then bytes 0-3 and 8-11.
fn legacy_user_hash(email: &str, password_key: &[u8]) -> Result<String, MegaError> {
    let mut hash = [0u8; 16];
    // The e-mail bytes are XORed around the 16-byte block
    for (index, byte) in email.bytes().enumerate() {
        hash[index % 16] ^= byte;
    }
    let aes = aes_key(password_key)?;
    // 16 384 rounds of AES over the folded e-mail block
    for _ in 0..16_384 {
        hash = aes.encrypt_block(&hash);
    }
    Ok(encode_base64_url(&[&hash[..4], &hash[8..12]].concat()))
}

/// Original: `CreateAuthenticationInfo`: version 2 uses PBKDF2-SHA512, version 1 the legacy scheme.
///
/// # Errors
/// An unsupported account version or a bad salt.
pub fn authentication_info(
    email: &str,
    password: &str,
    account_version: i64,
    salt: Option<&str>,
) -> Result<AuthenticationInfo, MegaError> {
    let password = password_bytes(password);
    let salt = salt.unwrap_or("");
    // Version 2: the first half of the derived key encrypts the master key, the second half proves the password
    if account_version == 2 && !salt.trim().is_empty() {
        let derived = pbkdf2_hmac_sha512(&password, &from_base64_url(salt)?, 100_000, 32);
        return Ok(AuthenticationInfo {
            password_key: derived[..16].to_vec(),
            user_hash: encode_base64_url(&derived[16..]),
        });
    }
    // Version 1: the old accounts
    if account_version == 1 {
        let password_key = legacy_password_key(&password)?;
        let user_hash = legacy_user_hash(&email.to_lowercase(), &password_key)?;
        // The derived halves become the password key and the user hash
        return Ok(AuthenticationInfo {
            password_key,
            user_hash,
        });
    }
    // Neither version 1 nor 2: the account cannot be handled
    Err(MegaError::local(format!(
        "MEGA account version {account_version} is not supported."
    )))
}

// — RSA session id —

/// Original: `ReadMpi`: a 16-bit bit length, then that many bits as a big-endian number.
fn read_mpi(data: &[u8], offset: &mut usize) -> Result<BigUint, MegaError> {
    let invalid = || MegaError::local("Invalid MEGA MPI value.");
    // The length prefix must fit
    if *offset + 2 > data.len() {
        return Err(invalid());
    }
    let bit_length = usize::from(data[*offset]) * 256 + usize::from(data[*offset + 1]);
    let byte_length = bit_length.div_ceil(8);
    *offset += 2;
    // A zero-length or truncated number is invalid
    if byte_length == 0 || *offset + byte_length > data.len() {
        return Err(invalid());
    }
    let value = BigUint::from_bytes_be(&data[*offset..*offset + byte_length]);
    *offset += byte_length;
    Ok(value)
}

/// Original: `DecryptSessionID`: the RSA-encrypted session id (csid) with the account's private key (privk).
///
/// # Errors
/// A malformed key or session, or a session shorter than 43 bytes.
pub fn decrypt_session_id(
    encrypted_session_id: &str,
    encrypted_private_key: &[u8],
    master_key: &[u8],
) -> Result<String, MegaError> {
    // The private key is padded to whole AES blocks, then decrypted with the master key
    let mut padded = encrypted_private_key.to_vec();
    padded.resize(padded.len().div_ceil(16) * 16, 0);
    let private_key = ecb(master_key, &padded, false)?;
    let mut offset = 0;
    let p = read_mpi(&private_key, &mut offset)?;
    let q = read_mpi(&private_key, &mut offset)?;
    let d = read_mpi(&private_key, &mut offset)?;
    let encrypted = read_mpi(&from_base64_url(encrypted_session_id)?, &mut 0)?;
    // RSA decryption: the session number to the private exponent, modulo p * q
    let bytes = encrypted.modpow(&d, &(p * q)).to_bytes_be();
    // The session id is the first 43 bytes
    if bytes.len() < 43 {
        return Err(MegaError::local("MEGA returned an invalid encrypted session."));
    }
    Ok(encode_base64_url(&bytes[..43]))
}

/// Original: `ValidateTemporarySessionID`: 32 bytes whose second half decrypts to the first.
pub fn validate_temporary_session(temporary_session_id: Option<&str>, master_key: &[u8]) -> bool {
    let text = temporary_session_id.unwrap_or("");
    // A missing session cannot be valid
    if text.trim().is_empty() {
        return false;
    }
    // A session id that is not Base64URL is not valid
    let Ok(bytes) = from_base64_url(text) else {
        // Garbage is not a session
        return false;
    };
    // A temporary session id is exactly 32 bytes
    if bytes.len() != 32 {
        return false;
    }
    // A master key that cannot decrypt cannot validate the session either
    let Ok(challenge) = ecb(master_key, &bytes[16..], false) else {
        // A key that cannot decrypt cannot validate
        return false;
    };
    // Compare all bytes without stopping at the first difference
    bytes[..16]
        .iter()
        .zip(&challenge)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

// — File encryption —

/// Original: `MegaFileCipher`: AES-128 counter mode with a CBC-MAC that is chained across chunks.
pub struct FileCipher {
    aes: AesKey,
    iv: [u8; 8],
    counter: u64,
    file_mac: [u8; 16],
    meta_mac: [u8; 8],
    file_key: [u8; 16],
}

impl FileCipher {
    /// A cipher for a 16-byte file key and an 8-byte IV.
    ///
    /// # Errors
    /// A key or IV of another length.
    pub fn new(file_key: &[u8], iv: &[u8]) -> Result<Self, MegaError> {
        // The key is one AES-128 block and the IV the counter's fixed half
        let (Ok(key), Ok(iv)) = (<[u8; 16]>::try_from(file_key), <[u8; 8]>::try_from(iv)) else {
            return Err(MegaError::local("MEGA file key or IV has the wrong length."));
        };
        Ok(Self {
            aes: aes_key(&key)?,
            iv,
            counter: 0,
            file_mac: [0; 16],
            meta_mac: [0; 8],
            file_key: key,
        })
    }

    /// Original: `EncryptChunk`: encrypts in place and folds the chunk's MAC into the file MAC.
    pub fn encrypt_chunk(&mut self, data: &mut [u8]) {
        // The chunk MAC starts from the IV twice
        let mut chunk_mac = [0u8; 16];
        chunk_mac[..8].copy_from_slice(&self.iv);
        chunk_mac[8..].copy_from_slice(&self.iv);
        let mut counter_block = [0u8; 16];
        counter_block[..8].copy_from_slice(&self.iv);
        // Block by block: the keystream encrypts, the plaintext feeds the MAC (the last block is zero padded for the MAC)
        for piece in data.chunks_mut(16) {
            let plain = block_of(piece);
            // The counter occupies the low 8 bytes, big-endian
            counter_block[8..].copy_from_slice(&self.counter.to_be_bytes());
            self.counter += 1;
            let key_stream = self.aes.encrypt_block(&counter_block);
            let mut mixed = [0u8; 16];
            // The chunk MAC chains the plaintext block into the previous MAC
            for (slot, (m, p)) in mixed.iter_mut().zip(chunk_mac.iter().zip(&plain)) {
                *slot = m ^ p;
            }
            chunk_mac = self.aes.encrypt_block(&mixed);
            // The ciphertext is the plaintext XOR the keystream
            for (index, byte) in piece.iter_mut().enumerate() {
                *byte = plain[index] ^ key_stream[index];
            }
        }
        // The chunk MAC joins the file MAC, which is encrypted again
        for (f, c) in self.file_mac.iter_mut().zip(&chunk_mac) {
            *f ^= c;
        }
        self.file_mac = self.aes.encrypt_block(&self.file_mac);
        // The meta MAC folds the file MAC to 8 bytes
        for i in 0..4 {
            self.meta_mac[i] = self.file_mac[i] ^ self.file_mac[i + 4];
            self.meta_mac[i + 4] = self.file_mac[i + 8] ^ self.file_mac[i + 12];
        }
    }

    /// The 16-byte file key the cipher was made with.
    pub fn file_key(&self) -> [u8; 16] {
        self.file_key
    }

    /// The meta MAC of the chunks so far.
    pub fn meta_mac(&self) -> [u8; 8] {
        self.meta_mac
    }

    /// Original: `CreateFullFileKey`: key XOR (IV, meta MAC), followed by the IV and the meta MAC.
    pub fn full_file_key(&self) -> [u8; 32] {
        let mut full = [0u8; 32];
        // The first half: key XOR IV, and the IV itself
        for i in 0..8 {
            full[i] = self.file_key[i] ^ self.iv[i];
            full[i + 16] = self.iv[i];
        }
        // The second half: key XOR meta MAC, and the meta MAC itself
        for i in 8..16 {
            full[i] = self.file_key[i] ^ self.meta_mac[i - 8];
            full[i + 16] = self.meta_mac[i - 8];
        }
        full
    }
}

/// Original: `EncryptAttributes`: `MEGA{"n":"name"}` zero padded and encrypted with the file key (CBC, zero IV).
pub fn encrypt_attributes(file_name: &str, file_key: &[u8]) -> Vec<u8> {
    let mut text = format!("MEGA{}", json!({ "n": file_name })).into_bytes();
    text.resize(text.len().div_ceil(16) * 16, 0);
    // A key that cannot encrypt yields nothing, so the node is refused later instead of storing a readable name
    cbc(file_key, &text, true).unwrap_or_default()
}

/// Original: `GetChunkSizes`: 128 KiB, 256 KiB ... up to 1 MiB; one empty chunk for an empty file.
pub fn chunk_sizes(file_size: usize) -> Vec<usize> {
    // An empty file still sends one empty chunk to obtain the completion token
    if file_size == 0 {
        return vec![0];
    }
    let mut sizes = Vec::new();
    let (mut remaining, mut chunk) = (file_size, INITIAL_CHUNK);
    // Each chunk is bigger than the last until the maximum
    while remaining > 0 {
        let current = chunk.min(remaining);
        sizes.push(current);
        remaining -= current;
        chunk = (chunk + INITIAL_CHUNK).min(MAXIMUM_CHUNK);
    }
    sizes
}

// — Proof of work —

/// Original: `GenerateHashcashToken`: find a 4-byte nonce whose SHA-256 over (nonce + the token repeated 262 144 times) is below the threshold.
///
/// # Errors
/// A malformed challenge or token.
pub fn hashcash_token(challenge: &str) -> Result<String, MegaError> {
    let invalid = || MegaError::local("MEGA returned an invalid proof-of-work challenge.");
    let parts: Vec<&str> = challenge.split(':').collect();
    // The challenge is `1:<easiness>:<expiry>:<token>`
    let easiness = parts.get(1).and_then(|e| e.parse::<u32>().ok());
    // The challenge must be version 1 with four parts and an easiness between 0 and 255
    let (true, Some(easiness @ 0..=255)) = (parts.len() >= 4 && parts[0] == "1", easiness) else {
        // Anything else is a malformed challenge
        return Err(invalid());
    };
    let token_text = parts[3];
    let token = from_base64_url(token_text)?;
    const PREFIX: usize = 4;
    const REPEAT: usize = 262_144;
    // The token must be exactly 48 bytes
    if token.len() != 48 {
        return Err(MegaError::local("MEGA returned an invalid proof-of-work token."));
    }
    let mut buffer = vec![0u8; PREFIX];
    // The token repeated to fill the hashed area
    for _ in 0..REPEAT {
        buffer.extend_from_slice(&token);
    }
    // The threshold grows with the easiness (the original does this in uint arithmetic)
    let threshold = (u64::from(easiness & 63) * 2 + 1) * (1u64 << ((easiness / 64) * 7 + 3));
    // Try nonces until a hash is small enough
    for nonce in 0..=u32::MAX {
        buffer[..PREFIX].copy_from_slice(&nonce.to_be_bytes());
        let hash = digest(DigestAlgorithm::Sha256, [buffer.as_slice()]);
        let first = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]);
        // The first 32 bits of the hash are compared as a number
        if u64::from(first) <= threshold {
            return Ok(format!("1:{token_text}:{}", encode_base64_url(&buffer[..PREFIX])));
        }
    }
    // The search space is exhausted (cannot happen for a valid challenge)
    Err(invalid())
}

// — API —

/// The command counter and session of one conversation with the API.
struct ApiState {
    sequence: u64,
    session_id: String,
}

impl ApiState {
    /// Original: the random start of the sequence number (31 bits).
    fn new(env: &Env<'_>, session_id: &str) -> Self {
        let random = random_bytes(env.random, 4);
        let start = u32::from_be_bytes([random[0], random[1], random[2], random[3]]) & 0x7fff_ffff;
        Self {
            sequence: u64::from(start),
            session_id: session_id.to_owned(),
        }
    }
}

/// The first header with this name (case-insensitive).
fn header_of<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// The text of a string member (empty when absent).
fn member<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or("")
}

/// Original: `SendApiRequestAsync`: one command, the proof-of-work retry on 402, errors as negative numbers.
fn call_api(
    env: &Env<'_>,
    state: &mut ApiState,
    request: &Value,
    include_session: bool,
) -> Result<Value, Failure> {
    state.sequence += 1;
    let mut url = format!("{API_URL}?id={}", state.sequence);
    // Authenticated calls carry the session id
    if include_session && !state.session_id.trim().is_empty() {
        url.push_str(&format!(
            "&sid={}",
            sx_http_codec::url_encoding::url_encode(&state.session_id, false)
        ));
    }
    let body = json!([request]).to_string().into_bytes();
    let mut hashcash = String::new();
    // Two attempts: the second one carries the solved proof of work
    for attempt in 0..2 {
        let mut options = RequestOptions {
            body: body.clone().into(),
            content_type: "application/json".to_owned(),
            allow_non_2xx: true,
            ..RequestOptions::default()
        };
        options
            .headers
            .push(("Accept".to_owned(), "application/json".to_owned()));
        // The second attempt carries the solved proof of work
        if !hashcash.is_empty() {
            options.headers.push(("X-Hashcash".to_owned(), hashcash.clone()));
        }
        // A transport failure was already collected by the requester; report it generically
        let Some(info) = env.requester.send(HttpMethod::Post, &url, &options)? else {
            // No answer at all
            return Err(MegaError::local("MEGA API request failed.").into());
        };
        // 402: solve the challenge once and repeat
        if info.status_code == 402 {
            let challenge = header_of(&info.headers, "x-hashcash").unwrap_or("");
            // A second challenge, or a missing one, cannot be solved
            if attempt > 0 || challenge.trim().is_empty() {
                return Err(MegaError::local("MEGA proof-of-work verification failed.").into());
            }
            hashcash = hashcash_token(challenge)?;
            continue;
        }
        // Any other failure status
        if !info.is_success {
            return Err(MegaError::local(format!(
                "MEGA API request failed with HTTP status {}.",
                info.status_code
            ))
            .into());
        }
        let text = info.response_text.trim();
        // An empty body is no answer
        if text.is_empty() {
            return Err(MegaError::local("MEGA returned an empty API response.").into());
        }
        // The body is not JSON: name what came back instead of a parse error
        let Some(parsed) = try_parse_json(text) else {
            // A body that is not JSON: say what came back
            let kind = if text.starts_with('<') {
                "HTML".to_owned()
            } else {
                format!("a {}-character payload", text.chars().count())
            };
            let command = member(request, "a");
            // The message names the command that was sent
            return Err(MegaError::local(format!(
                "MEGA returned {kind} instead of JSON for API command '{}'.",
                if command.is_empty() { "unknown" } else { command }
            ))
            .into());
        };
        // The answer to a single command is the first array element
        let mut token = parsed.clone();
        // An array answers with its first element
        if let Some(items) = parsed.as_array() {
            // An empty array has no answer element
            let Some(first) = items.first() else {
                // An empty array answers nothing
                return Err(MegaError::local("MEGA returned an empty API response.").into());
            };
            token = first.clone();
        }
        // Some answers wrap the value in `result`
        if let Some(inner) = token.get("result") {
            token = inner.clone();
        }
        // A negative integer is an error code
        if let Some(code) = token.as_i64().filter(|code| *code < 0) {
            return Err(MegaError::api(code).into());
        }
        return Ok(token);
    }
    // Both attempts used up
    Err(MegaError::local("MEGA proof-of-work verification failed.").into())
}

/// Original: `LoginAsync`: pre-login for the account version and salt, derive the keys, log in (with the two-factor code when given).
///
/// # Errors
/// A MEGA error with its code (-26 asks for the two-factor code).
pub fn login(
    env: &Env<'_>,
    email: &str,
    password: &str,
    two_factor_code: Option<&str>,
) -> Result<MegaSessionInfo, MegaError> {
    login_inner(env, email, password, two_factor_code).map_err(Failure::into_error)
}

fn login_inner(
    env: &Env<'_>,
    email: &str,
    password: &str,
    two_factor_code: Option<&str>,
) -> Result<MegaSessionInfo, Failure> {
    let mut state = ApiState::new(env, "");
    let email = email.trim();
    // 1. Ask for the account version and salt
    let pre = call_api(env, &mut state, &json!({ "a": "us0", "user": email }), false)?;
    // 2. Derive the keys from the password
    let version = pre.get("v").and_then(Value::as_i64).unwrap_or(0);
    let salt = member(&pre, "s");
    let authentication = authentication_info(email, password, version, Some(salt))?;
    let mut request = json!({ "a": "us", "user": email, "uh": authentication.user_hash });
    let code = two_factor_code.unwrap_or("").trim();
    // The second factor, when the account has one
    if !code.is_empty() {
        request["mfa"] = json!(code);
    }
    let answer = call_api(env, &mut state, &request, false)?;
    // 3. The master key is stored encrypted with the password key
    let master_key = ecb(
        &authentication.password_key,
        &from_base64_url(member(&answer, "k"))?,
        false,
    )?;
    let csid = member(&answer, "csid");
    // 4. An RSA-encrypted session id, or a temporary one that proves the key
    let session_id = if csid.trim().is_empty() {
        let tsid = member(&answer, "tsid");
        // The temporary session must verify against the master key
        if !validate_temporary_session(Some(tsid), &master_key) {
            return Err(MegaError::local("MEGA returned an invalid login session.").into());
        }
        tsid.to_owned()
    } else {
        decrypt_session_id(csid, &from_base64_url(member(&answer, "privk"))?, &master_key)?
    };
    Ok(MegaSessionInfo {
        session_id,
        master_key: encode_base64_url(&master_key),
    })
}

/// A session needs both parts.
fn require_login(session: &MegaSession) -> Result<(), MegaError> {
    // Without a session id or a 16-byte key nothing can be done
    if session.session_id.trim().is_empty() || session.master_key.len() != 16 {
        return Err(MegaError::local(
            "MEGA login is required. Log in from Destination settings.",
        ));
    }
    Ok(())
}

/// Every node of the account.
fn list_nodes(env: &Env<'_>, state: &mut ApiState) -> Result<Vec<Value>, Failure> {
    let answer = call_api(env, state, &json!({ "a": "f", "c": 1 }), true)?;
    Ok(answer
        .get("f")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// The handle of the Cloud Drive root (node type 2).
fn root_handle(nodes: &[Value]) -> String {
    nodes
        .iter()
        .find(|node| node.get("t").and_then(Value::as_i64) == Some(2))
        .map(|node| member(node, "h").to_owned())
        .unwrap_or_default()
}

/// Original: `DecryptNodeName`: the folder key decrypts the attributes `MEGA{"n":...}`.
fn decrypt_node_name(node: &Value, master_key: &[u8]) -> Option<String> {
    let (attributes, keys) = (member(node, "a"), member(node, "k"));
    // Both the attributes and the key are needed
    if attributes.trim().is_empty() || keys.trim().is_empty() {
        return None;
    }
    // The key field lists `owner:key` entries separated by slashes; any of them may be ours
    for entry in keys.split('/') {
        let wrapped = entry.split_once(':').map_or(entry, |(_, key)| key);
        // Decryption failures just mean this entry is not ours
        let Ok(encrypted) = from_base64_url(wrapped) else {
            continue;
        };
        // A folder key is one AES block
        if encrypted.len() != 16 {
            continue;
        }
        // Either part may fail to decode: then this key entry is not ours
        let (Ok(folder_key), Ok(data)) = (ecb(master_key, &encrypted, false), from_base64_url(attributes))
        else {
            continue;
        };
        // Attributes are whole AES blocks
        if data.is_empty() || data.len() % 16 != 0 {
            continue;
        }
        // The attributes do not decrypt with this key
        let Ok(plain) = cbc(&folder_key, &data, false) else {
            continue;
        };
        let text = String::from_utf8_lossy(&plain).trim_end_matches('\0').to_owned();
        // Valid attributes start with the MEGA marker
        let Some(json) = text.strip_prefix("MEGA") else {
            continue;
        };
        // The first readable entry decides: its name, or none when the JSON has no name
        return try_parse_json(json).and_then(|a| a.get("n").and_then(Value::as_str).map(str::to_owned));
    }
    None
}

/// Original: `GetFoldersAsync`: the sub-folders of a folder (the root when none is given), sorted by name.
///
/// # Errors
/// A missing login, a MEGA error or a tree without a root.
pub fn folders(env: &Env<'_>, session: &MegaSession, parent_id: &str) -> Result<Vec<MegaFolder>, MegaError> {
    require_login(session)?;
    let mut state = ApiState::new(env, &session.session_id);
    let nodes = list_nodes(env, &mut state).map_err(Failure::into_error)?;
    // The Cloud Drive root (type 2) stands in for "no parent"
    let parent = if parent_id.trim().is_empty() {
        root_handle(&nodes)
    } else {
        parent_id.to_owned()
    };
    // Without a parent there is nothing to list
    if parent.is_empty() {
        return Err(MegaError::local(
            "MEGA did not return the Cloud Drive root folder.",
        ));
    }
    let mut folders: Vec<MegaFolder> = nodes
        .iter()
        .filter(|node| node.get("t").and_then(Value::as_i64) == Some(1) && member(node, "p") == parent)
        .map(|node| MegaFolder {
            id: member(node, "h").to_owned(),
            name: decrypt_node_name(node, &session.master_key).unwrap_or_default(),
        })
        .filter(|folder| !folder.id.trim().is_empty())
        .collect();
    // Case-insensitive by name; the unnamed (undecryptable) sort first like a null name
    folders.sort_by_key(|folder| folder.name.to_lowercase());
    Ok(folders)
}

/// Original: `CheckConfig`: a session id and a master key.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "MegaSessionID").is_some() && non_empty(config, "MegaMasterKey").is_some()
}

/// The upload with the login saved in the settings.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let key = from_base64_url(setting(env.config, "MegaMasterKey"));
    // The saved master key must decode before any request is made
    let session = match key {
        Ok(master_key) => MegaSession {
            session_id: setting(env.config, "MegaSessionID").to_owned(),
            master_key,
        },
        Err(error) => {
            // A key that does not decode is reported like a missing login
            env.requester.add_error(&error.message);
            let mut result = UploadResult::new();
            result.errors = env.requester.errors();
            // Nothing was sent: only the collected error is returned
            return Ok(result);
        }
    };
    upload_with(
        env,
        &session,
        setting(env.config, "MegaSelectedFolder.ID"),
        file_name,
        data,
    )
}

/// Reads exactly the next chunk from the data, advancing the position.
fn next_chunk(data: &[u8], position: usize, size: usize) -> Vec<u8> {
    data[position..position + size].to_vec()
}

/// Original: `Upload`: encrypt, send the chunks, create the node, take the public link.
pub fn upload_with(
    env: &Env<'_>,
    session: &MegaSession,
    folder_id: &str,
    file_name: &str,
    data: &[u8],
) -> Uploaded {
    let mut result = UploadResult::new();
    let outcome = upload_steps(env, session, folder_id, file_name, data, &mut result);
    // A stop propagates, a failure becomes an error text
    match outcome {
        Ok(()) => {}
        // A stop is not an error text
        Err(Failure::Cancelled) => return Err(Cancelled),
        // The requester's own report already says why a request failed
        Err(Failure::Mega(error)) => {
            // The requester's own text already says why a request failed; only add ours when it is silent
            if env.requester.errors().count() == 0 {
                env.requester.add_error(&error.message);
            }
        }
    }
    result.errors = env.requester.errors();
    Ok(result)
}

fn upload_steps(
    env: &Env<'_>,
    session: &MegaSession,
    folder_id: &str,
    file_name: &str,
    data: &[u8],
    result: &mut UploadResult,
) -> Result<(), Failure> {
    // 1. A usable login
    require_login(session)?;
    let mut state = ApiState::new(env, &session.session_id);
    let mut target = folder_id.trim().to_owned();
    // 2. No chosen folder means the Cloud Drive root
    if target.is_empty() {
        target = root_handle(&list_nodes(env, &mut state)?);
        // Without a root there is nowhere to put the file
        if target.is_empty() {
            return Err(MegaError::local("MEGA did not return the Cloud Drive root folder.").into());
        }
    }
    // 3. The upload address for this size
    let upload = call_api(
        env,
        &mut state,
        &json!({ "a": "u", "ssl": 2, "v": 3, "s": data.len() }),
        true,
    )?;
    let address = member(&upload, "p").trim_end_matches('/').to_owned();
    // No address, no upload
    if address.is_empty() {
        return Err(MegaError::local("MEGA did not return an upload URL.").into());
    }
    // 4. Encrypt and send the chunks, remembering the completion token the last one returns
    let mut cipher = FileCipher::new(&random_bytes(env.random, 16), &random_bytes(env.random, 8))?;
    let mut completion_handle = String::new();
    let mut position = 0usize;
    // One request per chunk
    for size in chunk_sizes(data.len()) {
        let mut chunk = next_chunk(data, position, size);
        // An empty file has nothing to encrypt
        if size > 0 {
            cipher.encrypt_chunk(&mut chunk);
        }
        let options = RequestOptions {
            body: chunk.into(),
            content_type: "application/octet-stream".to_owned(),
            ..RequestOptions::default()
        };
        // The chunk request itself failed (the requester holds the reason)
        let Some(info) = env
            .requester
            .send(HttpMethod::Post, &format!("{address}/{position}"), &options)?
        else {
            // The chunk was refused
            return Err(MegaError::local("MEGA rejected the upload request.").into());
        };
        let answer = info.response_text.trim();
        // A negative number is an API error
        if let Some(code) = answer.parse::<i64>().ok().filter(|code| *code < 0) {
            return Err(MegaError::api(code).into());
        }
        let token = env.requester.last_bytes();
        // The last chunk answers with the 36-byte completion token; any other non-empty answer is wrong
        if token.len() == UPLOAD_TOKEN_LENGTH {
            completion_handle = encode_base64_url(&token);
        } else if !token.is_empty() {
            // A token of another size means MEGA did not accept the data
            return Err(MegaError::local(format!(
                "MEGA returned an invalid upload token ({} bytes).",
                token.len()
            ))
            .into());
        }
        position += size;
        // Report progress after each chunk
        if let (Some(report), true) = (env.on_progress, !data.is_empty()) {
            report(position as u64, data.len() as u64);
        }
    }
    // 5. Without the token the node cannot be created
    if completion_handle.is_empty() {
        return Err(MegaError::local("MEGA did not return an upload completion handle.").into());
    }
    // 6. The node: attributes and key encrypted for the account
    let full_key = cipher.full_file_key();
    let node = call_api(
        env,
        &mut state,
        &json!({
            "a": "p", "t": target,
            "n": [{
                "h": completion_handle, "t": 0,
                "a": encode_base64_url(&encrypt_attributes(file_name, &cipher.file_key())),
                "k": encode_base64_url(&ecb(&session.master_key, &full_key, true)?),
            }],
        }),
        true,
    )?;
    let node_id = node
        .get("f")
        .and_then(|f| f.get(0))
        .map_or("", |first| member(first, "h"))
        .to_owned();
    // The created node must come back with its handle
    if node_id.trim().is_empty() {
        return Err(MegaError::local("MEGA created the file but did not return its node handle.").into());
    }
    // 7. A public handle for the link
    let handle = call_api(env, &mut state, &json!({ "a": "l", "n": node_id }), true)?;
    let public = handle.as_str().unwrap_or("");
    // The link needs the public handle
    if public.trim().is_empty() {
        return Err(MegaError::local("MEGA did not return a public file handle.").into());
    }
    result.response = Some(node.to_string());
    result.url = Some(format!(
        "{PUBLIC_FILE_URL}{public}#{}",
        encode_base64_url(&full_key)
    ));
    result.is_success = true;
    Ok(())
}
