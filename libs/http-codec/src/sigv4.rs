//! AWS Signature Version 4 (header signing and query presigning).
//!
//! Original: `AmazonS3` uploader signing. Ported from: `$TS packages/core/src/formats/http/aws-sigv4.ts`.

use crate::base64::to_hex;
use crate::hash::{DigestAlgorithm, digest_hex, hmac_sha256};
use crate::url_encoding::url_encode;

/// The SHA-256 of an empty payload.
pub const EMPTY_PAYLOAD_HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// Marker for payloads that are not hashed (presigned URLs).
pub const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

/// Credentials and scope of a signature.
#[derive(Clone, Debug)]
pub struct Scope<'a> {
    /// Access key id.
    pub access_key: &'a str,
    /// Secret access key.
    pub secret_key: &'a str,
    /// Region, e.g. `us-east-1`.
    pub region: &'a str,
    /// Service, e.g. `s3`.
    pub service: &'a str,
    /// Time as `YYYYMMDDTHHMMSSZ`.
    pub amz_date: &'a str,
}

/// What is signed.
#[derive(Clone, Debug)]
pub struct SignInput<'a> {
    /// Upper-case verb.
    pub method: &'a str,
    /// Host header value.
    pub host: &'a str,
    /// Absolute path (`/` when empty).
    pub path: &'a str,
    /// Query parameters, unencoded.
    pub query: &'a [(&'a str, &'a str)],
    /// Extra headers to sign.
    pub headers: &'a [(&'a str, &'a str)],
    /// Hex SHA-256 of the payload (or [`UNSIGNED_PAYLOAD`]).
    pub payload_hash: &'a str,
}

/// The result of signing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    /// The canonical request that was hashed.
    pub canonical_request: String,
    /// `;`-joined lower-case signed header names.
    pub signed_headers: String,
    /// Hex signature.
    pub signature: String,
    /// The `Authorization` header value.
    pub authorization: String,
    /// Headers to send: the given ones plus `host`, `x-amz-date` (and `x-amz-content-sha256` for S3).
    pub headers: Vec<(String, String)>,
}

/// Encodes a query key/value or path as SigV4 wants (RFC 3986; `/` kept in paths).
fn encode(text: &str, keep_slash: bool) -> String {
    url_encode(text, keep_slash)
}

/// Sorted `k=v&k=v` with both sides encoded.
pub fn canonical_query(query: &[(&str, &str)]) -> String {
    let mut pairs: Vec<(String, String)> = query
        .iter()
        .map(|(k, v)| (encode(k, false), encode(v, false)))
        .collect();
    // Sort by encoded key, then encoded value
    pairs.sort();
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// The signing key: HMAC chain over date, region, service and `aws4_request`.
fn signing_key(scope: &Scope<'_>) -> Vec<u8> {
    let date = scope.amz_date.get(..8).unwrap_or(scope.amz_date);
    // Each step keys the next HMAC with the previous result
    let k_date = hmac_sha256(format!("AWS4{}", scope.secret_key).as_bytes(), date.as_bytes());
    let k_region = hmac_sha256(&k_date, scope.region.as_bytes());
    let k_service = hmac_sha256(&k_region, scope.service.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

/// `<date>/<region>/<service>/aws4_request`.
fn credential_scope(scope: &Scope<'_>) -> String {
    let date = scope.amz_date.get(..8).unwrap_or(scope.amz_date);
    format!("{date}/{}/{}/aws4_request", scope.region, scope.service)
}

/// Signs the canonical request: string to sign, then HMAC with the derived key.
fn sign_canonical(scope: &Scope<'_>, canonical: &str) -> String {
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{}\n{}",
        scope.amz_date,
        credential_scope(scope),
        digest_hex(DigestAlgorithm::Sha256, canonical.as_bytes())
    );
    to_hex(&hmac_sha256(&signing_key(scope), string_to_sign.as_bytes()))
}

/// Header value: trimmed with runs of whitespace collapsed.
fn collapse(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Signs a request with the `Authorization` header.
pub fn sign_request(scope: &Scope<'_>, input: &SignInput<'_>) -> Signed {
    let mut headers: Vec<(String, String)> = vec![
        ("host".to_owned(), input.host.to_owned()),
        ("x-amz-date".to_owned(), scope.amz_date.to_owned()),
    ];
    // S3 requires the payload hash as a signed header
    if scope.service == "s3" {
        headers.push(("x-amz-content-sha256".to_owned(), input.payload_hash.to_owned()));
    }
    headers.extend(
        input
            .headers
            .iter()
            .map(|(k, v)| (k.to_lowercase(), (*v).to_owned())),
    );
    // Canonical headers are sorted by lower-case name; a repeated name keeps the last value
    let mut canonical: Vec<(String, String)> = Vec::new();
    // One entry per header, later ones replacing earlier ones
    for (name, value) in &headers {
        let value = collapse(value);
        // Replace an earlier header of the same name
        match canonical.iter_mut().find(|(k, _)| k == name) {
            Some(slot) => slot.1 = value,
            None => canonical.push((name.clone(), value)),
        }
    }
    canonical.sort();
    let header_block: String = canonical.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    let signed_headers = canonical
        .iter()
        .map(|(k, _)| k.as_str())
        .collect::<Vec<_>>()
        .join(";");
    // An empty path is the root
    let path = if input.path.is_empty() { "/" } else { input.path };
    let canonical_request = format!(
        "{}\n{}\n{}\n{header_block}\n{signed_headers}\n{}",
        input.method,
        encode(path, true),
        canonical_query(input.query),
        input.payload_hash
    );
    let signature = sign_canonical(scope, &canonical_request);
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={signed_headers}, Signature={signature}",
        scope.access_key,
        credential_scope(scope)
    );
    Signed {
        canonical_request,
        signed_headers,
        signature,
        authorization,
        headers: canonical,
    }
}

/// A presigned URL (query authentication): signs only `host` with an unsigned payload.
pub fn presign_url(scope: &Scope<'_>, method: &str, host: &str, path: &str, expires_secs: u64) -> String {
    let credential = format!("{}/{}", scope.access_key, credential_scope(scope));
    let expires = expires_secs.to_string();
    let query: [(&str, &str); 5] = [
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256"),
        ("X-Amz-Credential", &credential),
        ("X-Amz-Date", scope.amz_date),
        ("X-Amz-Expires", &expires),
        ("X-Amz-SignedHeaders", "host"),
    ];
    // An empty path is the root
    let path = if path.is_empty() { "/" } else { path };
    let canonical = format!(
        "{method}\n{}\n{}\nhost:{host}\n\nhost\n{UNSIGNED_PAYLOAD}",
        encode(path, true),
        canonical_query(&query)
    );
    let signature = sign_canonical(scope, &canonical);
    format!(
        "https://{host}{}?{}&X-Amz-Signature={signature}",
        encode(path, true),
        canonical_query(&query)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> Scope<'static> {
        Scope {
            access_key: "AKIDEXAMPLE",
            secret_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            region: "us-east-1",
            service: "service",
            amz_date: "20150830T123600Z",
        }
    }

    /// Covers: [F-UP-01]
    #[test]
    fn matches_the_aws_get_vanilla_vector() {
        // Ported: formats-http.test.ts "aws-sigv4 › matches the AWS get-vanilla test vector"
        let input = SignInput {
            method: "GET",
            host: "example.amazonaws.com",
            path: "/",
            query: &[],
            headers: &[],
            payload_hash: EMPTY_PAYLOAD_HASH,
        };
        let signed = sign_request(&scope(), &input);
        assert_eq!(
            signed.canonical_request,
            format!(
                "GET\n/\n\nhost:example.amazonaws.com\nx-amz-date:20150830T123600Z\n\nhost;x-amz-date\n{EMPTY_PAYLOAD_HASH}"
            )
        );
        assert_eq!(
            signed.signature,
            "5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"
        );
        assert_eq!(
            signed.authorization,
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, SignedHeaders=host;x-amz-date, Signature=5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn matches_the_query_order_key_case_vector() {
        let input = SignInput {
            method: "GET",
            host: "example.amazonaws.com",
            path: "/",
            query: &[("Param2", "value2"), ("Param1", "value1")],
            headers: &[],
            payload_hash: EMPTY_PAYLOAD_HASH,
        };
        assert_eq!(
            sign_request(&scope(), &input).signature,
            "b97d918cfa904a5beff61c982a1b6f458b799221646efd99d3219ec94cdf2500"
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn s3_signs_the_payload_hash_header_and_presigns() {
        let s3 = Scope {
            service: "s3",
            ..scope()
        };
        let input = SignInput {
            method: "PUT",
            host: "b.s3.amazonaws.com",
            path: "/k ey",
            query: &[],
            headers: &[("Content-Type", "  a   b ")],
            payload_hash: EMPTY_PAYLOAD_HASH,
        };
        let signed = sign_request(&s3, &input);
        assert_eq!(
            signed.signed_headers,
            "content-type;host;x-amz-content-sha256;x-amz-date"
        );
        assert!(signed.canonical_request.contains("content-type:a b\n"));
        assert!(signed.canonical_request.contains("\n/k%20ey\n"));
        // The presigned URL carries every X-Amz parameter, sorted, and a 64-hex signature last
        let url = presign_url(&s3, "GET", "b.s3.amazonaws.com", "/k", 900);
        assert!(url.starts_with("https://b.s3.amazonaws.com/k?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIDEXAMPLE%2F20150830%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20150830T123600Z&X-Amz-Expires=900&X-Amz-SignedHeaders=host&X-Amz-Signature="));
        assert_eq!(url.rsplit('=').next().map(str::len), Some(64));
    }

    /// Covers: [F-UP-01]
    #[test]
    fn canonical_query_sorts_and_encodes() {
        assert_eq!(canonical_query(&[("b", "2"), ("a", "1 2")]), "a=1%202&b=2");
        // Edge: empty query, empty value, same key sorted by value
        assert_eq!(canonical_query(&[]), "");
        assert_eq!(
            canonical_query(&[("k", "b"), ("k", "a"), ("e", "")]),
            "e=&k=a&k=b"
        );
    }
}
