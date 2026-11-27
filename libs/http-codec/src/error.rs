//! Errors of the codec functions that can fail on caller input.

/// Why an encoding or signing step refused its input.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CodecError {
    /// Text that is not valid Base64 (wrong length, bad character, padding in the middle).
    #[error("invalid base64")]
    InvalidBase64,
    /// Text that is not valid Base58.
    #[error("invalid base58")]
    InvalidBase58,
    /// Hex text with an odd length or a non-hex digit.
    #[error("invalid hex")]
    InvalidHex,
    /// A `%` not followed by two hex digits, or percent-decoded bytes that are not UTF-8.
    #[error("malformed percent-encoding")]
    BadPercentEncoding,
    /// A header name or value that could split the request (CR, LF or NUL) or an empty name.
    #[error("header name or value is not allowed")]
    InvalidHeader,
    /// A PKCE verifier needs 43 to 128 random bytes.
    #[error("PKCE verifier needs 43-128 random bytes")]
    PkceLength,
    /// OAuth 1.0a cannot sign without consumer credentials.
    #[error("consumer credentials are empty")]
    ConsumerCredentialsEmpty,
    /// An AES key is 16, 24 or 32 bytes.
    #[error("an AES key is 16, 24 or 32 bytes")]
    AesKeySize,
    /// ECB and CBC without padding need a whole number of 16-byte blocks.
    #[error("data must be a whole number of 16-byte blocks")]
    AesBlockSize,
    /// The request token and secret of the first OAuth 1.0a step are missing.
    #[error("authorization information is missing")]
    AuthorizationInformationMissing,
}
