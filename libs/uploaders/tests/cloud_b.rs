//! `$TS` `destinations/object-storage.test.ts` ported: Amazon S3, Google Cloud Storage, Azure Blob Storage and
//! Backblaze B2, over a fake HTTP server (no code under test is mocked).
//!
//! Original: `FileUploaders/{AmazonS3,GoogleCloudStorage,AzureStorage,BackblazeB2}.cs`. Ported from: `$TS packages/core/test/uploaders/destinations/object-storage.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Answer, Harness, iso_at, ok, status, with_header};
use serde_json::json;
use sx_uploaders::destinations::cloud::{amazon_s3, azure_storage, backblaze_b2, google_cloud_storage};

const MIB: u64 = 1024 * 1024;

/// The S3 settings of the tests, with `extra` replacing or adding members.
fn s3(extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = [
        ("AccessKeyID", "AKID"),
        ("SecretAccessKey", "SECRET"),
        ("Endpoint", "s3.amazonaws.com"),
        ("Bucket", "bkt"),
        ("ObjectPrefix", "ShareX"),
        ("SetPublicACL", "true"),
    ]
    .iter()
    .map(|(k, v)| (format!("AmazonS3Settings.{k}"), (*v).to_owned()))
    .collect();
    // An extra member replaces the base one of the same name
    for (key, value) in extra {
        let full = format!("AmazonS3Settings.{key}");
        rows.retain(|(k, _)| *k != full);
        rows.push((full, (*value).to_owned()));
    }
    rows
}

/// A harness over a list of settings rows.
fn over(answers: Vec<Answer>, rows: &[(String, String)]) -> Harness {
    let pairs: Vec<(&str, &str)> = rows.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    Harness::new(answers, &pairs)
}

/// A harness for the S3 settings.
fn s3_harness(answers: Vec<Answer>, extra: &[(&str, &str)]) -> Harness {
    over(answers, &s3(extra))
}

/// The upload of `shot.png`-style files through S3.
fn s3_upload(
    h: &Harness,
    name: &str,
    data: &[u8],
    part_size: Option<u64>,
) -> sx_uploaders::types::UploadResult {
    h.run(|env| amazon_s3::upload_with(env, name, data, part_size))
        .unwrap()
}

/// Covers: [F-DST-028]
#[test]
fn s3_presets_region_and_part_size() {
    // The preset list, then region resolution for each host form
    assert_eq!(amazon_s3::ENDPOINTS.len(), 26);
    assert!(
        amazon_s3::ENDPOINTS
            .iter()
            .any(|e| e.name == "Wasabi" && e.endpoint == "s3.wasabisys.com" && e.region.is_none())
    );
    let region = |rows: &[(&str, &str)]| {
        let h = s3_harness(vec![], rows);
        amazon_s3::region(&amazon_s3::settings(&h.config))
    };
    assert_eq!(
        [
            region(&[("Region", "eu-x")]),
            region(&[("Endpoint", "https://s3.eu-west-2.amazonaws.com/")]),
            region(&[("Endpoint", "s3-us-west-2.amazonaws.com")]),
            region(&[("Endpoint", "s3.amazonaws.com")]),
            region(&[("Endpoint", "nyc3.digitaloceanspaces.com")]),
        ],
        ["eu-x", "eu-west-2", "us-west-2", "us-east-1", "us-east-1"]
    );
    // Empty, small, very large and impossible files
    assert_eq!(
        [
            amazon_s3::multipart_part_size(0),
            amazon_s3::multipart_part_size(1),
            amazon_s3::multipart_part_size(50 * 1024 * MIB)
        ],
        [0, 100 * MIB, 100 * MIB]
    );
    assert_eq!(amazon_s3::multipart_part_size(2_000 * 1024 * MIB), 205 * MIB);
    assert_eq!(amazon_s3::multipart_part_size(60_000 * 1024 * MIB), 0);
    assert!(amazon_s3::check_config(&s3_harness(vec![], &[]).config));
    assert!(!amazon_s3::check_config(
        &s3_harness(vec![], &[("Bucket", "")]).config
    ));
}

/// Covers: [F-DST-028]
#[test]
fn s3_one_signed_put() {
    // Fixed clock 2023-11-14T22:13:20Z; the signature recomputed independently
    let h = s3_harness(vec![ok("")], &[]);
    let result = s3_upload(&h, "shot.png", b"PIXELS", None);
    let sent = h.script.sent();
    assert_eq!(
        (sent[0].method.as_str(), sent[0].url.as_str()),
        ("PUT", "https://bkt.s3.amazonaws.com/ShareX/shot.png")
    );
    assert_eq!(sent[0].body(), "PIXELS");
    let header = |name: &str| sent[0].header(name).map(str::to_owned);
    assert_eq!(
        [
            header("x-amz-date"),
            header("x-amz-content-sha256"),
            header("x-amz-storage-class"),
            header("x-amz-acl")
        ],
        [
            Some("20231114T221320Z".to_owned()),
            Some("UNSIGNED-PAYLOAD".to_owned()),
            Some("STANDARD".to_owned()),
            Some("public-read".to_owned())
        ]
    );
    assert_eq!(
        header("Authorization").as_deref(),
        Some(
            "AWS4-HMAC-SHA256 Credential=AKID/20231114/us-east-1/s3/aws4_request, SignedHeaders=content-type;host;x-amz-acl;x-amz-content-sha256;x-amz-date;x-amz-storage-class, Signature=4aabebe432c2cfdee2ed525ea13c9f5a3b8a9772b699b5f195086ef0123b05ab"
        )
    );
    // Host travels as part of the request, not as a header
    assert_eq!(header("host"), None);
    // The result address is the endpoint + bucket form, also when requests use virtual-host style
    assert_eq!(
        result.url.as_deref(),
        Some("https://s3.amazonaws.com/bkt/ShareX/shot.png")
    );
}

/// Covers: [F-DST-028]
#[test]
fn s3_payload_hash_and_path_style() {
    // signedPayload on, usePathStyle on
    let a = s3_harness(
        vec![ok("")],
        &[
            ("SignedPayload", "true"),
            ("UsePathStyle", "true"),
            ("SetPublicACL", "false"),
        ],
    );
    s3_upload(&a, "shot.png", b"PIXELS", None);
    let sent = a.script.sent();
    assert_eq!(sent[0].url, "https://s3.amazonaws.com/bkt/ShareX/shot.png");
    assert_eq!(
        sent[0].header("x-amz-content-sha256"),
        Some("9cab44635b653d9610a79329913ec08724f6722caa7799043f843578346ffd13")
    );
    assert_eq!(sent[0].header("x-amz-acl"), None);
    // A bucket with a dot cannot be a host label
    let b = s3_harness(vec![ok("")], &[("Bucket", "my.bucket")]);
    s3_upload(&b, "shot.png", b"PIXELS", None);
    assert_eq!(
        b.script.sent()[0].url,
        "https://s3.amazonaws.com/my.bucket/ShareX/shot.png"
    );
}

/// Covers: [F-DST-028]
#[test]
fn s3_result_address_options() {
    // CNAME domain, removeExtensionImage and a name with a space
    let h = s3_harness(
        vec![ok("")],
        &[
            ("UseCustomCNAME", "true"),
            ("CustomDomain", "cdn.example.com"),
            ("RemoveExtensionImage", "true"),
        ],
    );
    assert_eq!(
        s3_upload(&h, "my shot.png", b"PIXELS", None).url.as_deref(),
        Some("https://cdn.example.com/ShareX/my%20shot")
    );
    let plain = s3_harness(vec![ok("")], &[]);
    assert_eq!(
        s3_upload(&plain, "my shot.png", b"PIXELS", None).url.as_deref(),
        Some("https://s3.amazonaws.com/bkt/ShareX/my%20shot.png")
    );
}

/// Covers: [F-DST-028]
#[test]
fn s3_rejected_put_reports_the_error() {
    // 403 with an XML body
    let h = s3_harness(vec![status(403, "<Error><Code>AccessDenied</Code></Error>")], &[]);
    let result = s3_upload(&h, "shot.png", b"PIXELS", None);
    assert_eq!(result.url, None);
    let errors = result.errors.to_text();
    assert!(errors.contains("Upload to Amazon S3 failed."), "{errors}");
    assert!(errors.contains("AccessDenied"), "{errors}");
}

/// The answers of a multipart start.
fn started(id: &str) -> Answer {
    ok(format!(
        "<InitiateMultipartUploadResult><UploadId>{id}</UploadId></InitiateMultipartUploadResult>"
    ))
}

/// Covers: [F-DST-028]
#[test]
fn s3_multipart_in_order() {
    // 10 bytes in 4-byte parts
    let answers = vec![
        started("UP1"),
        with_header(ok(""), "etag", "\"e1\""),
        with_header(ok(""), "ETag", "\"e2\""),
        with_header(ok(""), "etag", "\"e3\""),
        ok("<CompleteMultipartUploadResult/>"),
    ];
    let h = s3_harness(
        answers,
        &[("UseMultipartUpload", "true"), ("MultipartConcurrency", "1")],
    );
    let result = s3_upload(&h, "shot.png", b"0123456789", Some(4));
    let sent = h.script.sent();
    let shapes: Vec<String> = sent
        .iter()
        .map(|r| format!("{} {}", r.method, r.url.split("shot.png").nth(1).unwrap_or("")))
        .collect();
    assert_eq!(
        shapes,
        [
            "POST ?uploads=",
            "PUT ?partNumber=1&uploadId=UP1",
            "PUT ?partNumber=2&uploadId=UP1",
            "PUT ?partNumber=3&uploadId=UP1",
            "POST ?uploadId=UP1"
        ]
    );
    let bodies: Vec<String> = sent[1..4].iter().map(|r| r.body()).collect();
    assert_eq!(bodies, ["0123", "4567", "89"]);
    assert_eq!(
        sent[4].body(),
        "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>\"e1\"</ETag></Part><Part><PartNumber>2</PartNumber><ETag>\"e2\"</ETag></Part><Part><PartNumber>3</PartNumber><ETag>\"e3\"</ETag></Part></CompleteMultipartUpload>"
    );
    assert_eq!(sent[4].header("x-amz-content-sha256"), Some("UNSIGNED-PAYLOAD"));
    assert_eq!(
        result.url.as_deref(),
        Some("https://s3.amazonaws.com/bkt/ShareX/shot.png")
    );
}

/// Covers: [F-DST-028]
#[test]
fn s3_multipart_failures_abort() {
    let settings = [("UseMultipartUpload", "true"), ("MultipartConcurrency", "1")];
    // Part 2 fails with 500: the upload is aborted
    let failing = s3_harness(
        vec![
            started("UP2"),
            with_header(ok(""), "etag", "\"e1\""),
            status(500, "x"),
            ok(""),
        ],
        &settings,
    );
    let failed = s3_upload(&failing, "shot.png", b"0123456789", Some(4));
    let sent = failing.script.sent();
    let last = sent.last().unwrap();
    assert_eq!(last.method, "DELETE");
    assert!(last.url.contains("?uploadId=UP2"), "{}", last.url);
    assert_eq!(failed.url, None);
    assert!(failed.errors.to_text().contains("Upload to Amazon S3 failed."));
    // A part without an ETag fails too
    let no_etag = s3_harness(vec![started("UP2"), ok(""), ok("")], &settings);
    assert_eq!(s3_upload(&no_etag, "shot.png", b"0123456789", Some(20)).url, None);
    assert_eq!(no_etag.script.sent().last().unwrap().method, "DELETE");
    // An Error in the completion answer fails
    let error_body = s3_harness(
        vec![
            started("UP2"),
            with_header(ok(""), "etag", "\"e1\""),
            ok("<Error><Code>InternalError</Code></Error>"),
            ok(""),
        ],
        &settings,
    );
    assert_eq!(
        s3_upload(&error_body, "shot.png", b"0123456789", Some(20)).url,
        None
    );
}

/// Covers: [F-DST-028]
#[test]
fn s3_parts_complete_in_part_order() {
    // Three workers in the original; the completion lists parts 1, 2, 3 whatever the arrival order
    let answers = vec![
        started("UP3"),
        with_header(ok(""), "etag", "\"a\""),
        with_header(ok(""), "etag", "\"b\""),
        with_header(ok(""), "etag", "\"c\""),
        ok("<Done/>"),
    ];
    let h = s3_harness(
        answers,
        &[("UseMultipartUpload", "true"), ("MultipartConcurrency", "3")],
    );
    let result = s3_upload(&h, "shot.png", b"0123456789", Some(4));
    let sent = h.script.sent();
    let complete = sent.last().unwrap().body();
    let numbers: Vec<&str> = complete
        .split("<PartNumber>")
        .skip(1)
        .filter_map(|p| p.split('<').next())
        .collect();
    assert_eq!(numbers, ["1", "2", "3"]);
    assert_eq!(sent.iter().filter(|r| r.method == "PUT").count(), 3);
    assert!(result.is_success);
}

/// Covers: [F-DST-028]
#[test]
fn s3_empty_file_is_one_put() {
    // Zero bytes with multipart on
    let h = s3_harness(vec![ok("")], &[("UseMultipartUpload", "true")]);
    s3_upload(&h, "e.txt", b"", None);
    let sent = h.script.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method, "PUT");
}

/// Covers: [F-DST-028]
#[test]
fn s3_lists_folders_and_files_across_pages() {
    // Two pages; page 1 truncated with a token; keys are URL-encoded
    let page1 = "<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><IsTruncated>true</IsTruncated><NextContinuationToken>TOK</NextContinuationToken><CommonPrefixes><Prefix>ShareX%2F2023%2F</Prefix></CommonPrefixes><Contents><Key>ShareX%2Fa+b.png</Key><Size>12</Size><LastModified>2023-11-14T00:00:00.000Z</LastModified></Contents></ListBucketResult>";
    let page2 = "<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>ShareX%2Fz.png</Key><Size>3</Size></Contents></ListBucketResult>";
    let h = s3_harness(vec![ok(page1), ok(page2)], &[]);
    let objects = h
        .run(|env| amazon_s3::list_objects(env, "ShareX/", "/", None))
        .unwrap()
        .unwrap();
    let shape: Vec<(String, bool, Option<u64>, Option<String>)> = objects
        .iter()
        .map(|o| (o.key.clone(), o.is_folder, o.size, o.last_modified.clone()))
        .collect();
    assert_eq!(
        shape,
        [
            ("ShareX/2023/".to_owned(), true, None, None),
            (
                "ShareX/a b.png".to_owned(),
                false,
                Some(12),
                Some("2023-11-14T00:00:00.000Z".to_owned())
            ),
            ("ShareX/z.png".to_owned(), false, Some(3), None),
        ]
    );
    let sent = h.script.sent();
    assert_eq!(
        sent[0].url,
        "https://bkt.s3.amazonaws.com/?delimiter=%2F&encoding-type=url&list-type=2&prefix=ShareX%2F"
    );
    assert!(sent[1].url.contains("continuation-token=TOK"), "{}", sent[1].url);
}

/// Covers: [F-DST-028]
#[test]
fn s3_unreadable_listing_gives_nothing() {
    // HTML answer, a truncated page without a token, a 403
    let list = |answer: Answer| {
        s3_harness(vec![answer], &[])
            .run(|env| amazon_s3::list_objects(env, "", "/", None))
            .unwrap()
    };
    assert!(list(ok("<html/>")).is_none());
    assert!(
        list(ok(
            "<ListBucketResult><IsTruncated>true</IsTruncated></ListBucketResult>"
        ))
        .is_none()
    );
    assert!(list(status(403, "no")).is_none());
}

/// Covers: [F-DST-028]
#[test]
fn s3_delete_copy_download_and_key_lookup() {
    // Delete
    let del = s3_harness(vec![status(204, "")], &[]);
    assert!(
        del.run(|env| amazon_s3::delete_object(env, "ShareX/a.png"))
            .unwrap()
    );
    let sent = del.script.sent();
    assert_eq!(
        (sent[0].method.as_str(), sent[0].url.as_str()),
        ("DELETE", "https://bkt.s3.amazonaws.com/ShareX/a.png")
    );
    // Copy: the source header is encoded, an Error body fails
    let copy = s3_harness(
        vec![
            ok("<CopyObjectResult/>"),
            ok("<Error><Code>NoSuchKey</Code></Error>"),
        ],
        &[],
    );
    assert!(
        copy.run(|env| amazon_s3::copy_object(env, "/a b.png", "c.png"))
            .unwrap()
    );
    assert_eq!(
        copy.script.sent()[0].header("x-amz-copy-source"),
        Some("/bkt/a%20b.png")
    );
    assert!(!copy.run(|env| amazon_s3::copy_object(env, "a", "b")).unwrap());
    // Download and the key behind an address
    let down = s3_harness(vec![ok("DATA")], &[]);
    let bytes = down
        .run(|env| amazon_s3::download_object(env, "ShareX/a.png"))
        .unwrap()
        .unwrap();
    assert_eq!(bytes, b"DATA");
    assert_eq!(down.script.sent()[0].method, "GET");
    let key = |url: &str| down.run(|env| amazon_s3::try_get_object_key(env, url));
    assert_eq!(
        key("https://s3.amazonaws.com/bkt/ShareX/my%20shot.png").as_deref(),
        Some("ShareX/my shot.png")
    );
    assert_eq!(key("https://other.example.com/ShareX/a.png"), None);
    assert_eq!(key("not a url"), None);
}

/// The account rows of a connected Google Cloud Storage with the token ending `expire` ms from now.
fn gcs_account(expire: i64) -> Vec<(String, String)> {
    let member = "GoogleCloudStorageOAuth2Info";
    let mut rows: Vec<(String, String)> = [
        ("Client_ID", "C".to_owned()),
        ("Client_Secret", "S".to_owned()),
        ("Token.access_token", "AT".to_owned()),
        ("Token.refresh_token", "RT".to_owned()),
        ("Token.expires_in", "3600".to_owned()),
        ("Token.ExpireDate", iso_at(expire)),
    ]
    .into_iter()
    .map(|(k, v)| (format!("{member}.{k}"), v))
    .collect();
    // The bucket settings of the test
    for (k, v) in [
        ("Bucket", "bkt"),
        ("ObjectPrefix", "ShareX"),
        ("SetPublicACL", "true"),
    ] {
        rows.push((format!("GoogleCloudStorage{k}"), v.to_owned()));
    }
    rows
}

/// Replaces or adds a row.
fn with_row(mut rows: Vec<(String, String)>, key: &str, value: &str) -> Vec<(String, String)> {
    rows.retain(|(k, _)| k != key);
    rows.push((key.to_owned(), value.to_owned()));
    rows
}

/// Covers: [F-DST-029]
#[test]
fn gcs_sends_name_and_acl_and_returns_the_object_address() {
    // Public ACL on; the answer names the object
    let h = over(
        vec![ok(json!({ "name": "ShareX/my shot.png" }).to_string())],
        &gcs_account(3_600_000),
    );
    let result = h
        .run(|env| google_cloud_storage::upload(env, "my shot.png", b"PIXELS"))
        .unwrap();
    let sent = h.script.sent();
    assert_eq!(
        sent[0].url,
        "https://www.googleapis.com/upload/storage/v1/b/bkt/o?uploadType=multipart&fields=name"
    );
    assert_eq!(sent[0].header("Authorization"), Some("Bearer AT"));
    assert!(
        sent[0].body().contains(
            "{\"name\":\"ShareX/my shot.png\",\"acl\":[{\"entity\":\"allUsers\",\"role\":\"READER\"}]}"
        ),
        "{}",
        sent[0].body()
    );
    assert_eq!(
        result.url.as_deref(),
        Some("https://storage.googleapis.com/bkt/ShareX/my%20shot.png")
    );
}

/// Covers: [F-DST-029]
#[test]
fn gcs_domain_refresh_and_login() {
    // ACL off + a custom domain
    let rows = with_row(
        with_row(gcs_account(3_600_000), "GoogleCloudStorageSetPublicACL", "false"),
        "GoogleCloudStorageDomain",
        "files.example.com",
    );
    let h = over(vec![ok(json!({ "name": "ShareX/a.png" }).to_string())], &rows);
    let result = h
        .run(|env| google_cloud_storage::upload(env, "a.png", b"PIXELS"))
        .unwrap();
    assert!(h.script.sent()[0].body().contains("{\"name\":\"ShareX/a.png\"}"));
    assert_eq!(
        result.url.as_deref(),
        Some("https://files.example.com/ShareX/a.png")
    );
    // An expired token is refreshed and the account saved
    let refreshing = over(
        vec![
            ok(json!({ "access_token": "NEW", "expires_in": 3600 }).to_string()),
            ok(json!({ "name": "ShareX/a.png" }).to_string()),
        ],
        &gcs_account(-1000),
    );
    refreshing
        .run(|env| google_cloud_storage::upload(env, "a.png", b"PIXELS"))
        .unwrap();
    assert_eq!(
        refreshing.script.sent()[0].url,
        "https://oauth2.googleapis.com/token"
    );
    assert!(
        refreshing
            .saved("GoogleCloudStorageOAuth2Info.Token.access_token")
            .as_deref()
            == Some("NEW")
    );
    // No account at all
    let none = over(
        vec![],
        &[("GoogleCloudStorageBucket".to_owned(), "bkt".to_owned())],
    );
    let failed = none
        .run(|env| google_cloud_storage::upload(env, "a.png", b"PIXELS"))
        .unwrap();
    assert_eq!(failed.errors.to_text(), "Login is required.");
    // No bucket, no address
    let options = google_cloud_storage::Options {
        bucket: String::new(),
        ..google_cloud_storage::Options::default()
    };
    assert_eq!(google_cloud_storage::object_url(&options, "a"), "");
}

/// The Azure settings of the tests.
fn azure(extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = [
        ("AccountName", "acct"),
        ("AccountAccessKey", "a2V5"),
        ("Container", "cont"),
        ("Environment", ""),
        ("CustomDomain", ""),
        ("UploadPath", "ShareX"),
        ("CacheControl", ""),
    ]
    .iter()
    .map(|(k, v)| (format!("AzureStorage{k}"), (*v).to_owned()))
    .collect();
    // An extra member replaces the base one
    for (k, v) in extra {
        rows = with_row(rows, &format!("AzureStorage{k}"), v);
    }
    rows
}

/// Covers: [F-DST-030]
#[test]
fn azure_put_blob_is_signed_with_the_shared_key() {
    // Fixed clock; the folder and name are escaped as one piece
    let h = over(vec![status(201, "")], &azure(&[]));
    let result = h
        .run(|env| azure_storage::upload(env, "shot.png", b"PIXELS"))
        .unwrap();
    let sent = h.script.sent();
    assert_eq!(
        (sent[0].method.as_str(), sent[0].url.as_str()),
        ("PUT", "https://acct.blob.core.windows.net/cont/ShareX%2Fshot.png")
    );
    assert_eq!(sent[0].body(), "PIXELS");
    assert_eq!(sent[0].header("x-ms-blob-type"), Some("BlockBlob"));
    assert_eq!(sent[0].header("x-ms-version"), Some("2016-05-31"));
    assert_eq!(sent[0].header("x-ms-date"), Some("Tue, 14 Nov 2023 22:13:20 GMT"));
    assert_eq!(
        sent[0].header("Authorization"),
        Some("SharedKey acct:n/JIsi9xNcOsIjuwPF3nPy+HCpl67Xn21T1PElK5QzA=")
    );
    assert_eq!(
        result.url.as_deref(),
        Some("https://acct.blob.core.windows.net/cont/ShareX%2Fshot.png")
    );
}

/// Covers: [F-DST-030]
#[test]
fn azure_cache_control_and_address_forms() {
    // The cache-control header is signed and sent
    let h = over(vec![status(201, "")], &azure(&[("CacheControl", "max-age=60")]));
    h.run(|env| azure_storage::upload(env, "shot.png", b"PIXELS"))
        .unwrap();
    assert_eq!(
        h.script.sent()[0].header("x-ms-blob-cache-control"),
        Some("max-age=60")
    );
    // The three address forms
    let options = azure_storage::Options {
        account_name: "acct".into(),
        container: "cont".into(),
        ..azure_storage::Options::default()
    };
    let domain = azure_storage::Options {
        custom_domain: "cdn.example.com".into(),
        ..options.clone()
    };
    assert_eq!(
        azure_storage::blob_url(&domain, "a", false),
        "https://cdn.example.com/a"
    );
    let root = azure_storage::Options {
        container: "$root".into(),
        ..options.clone()
    };
    assert_eq!(
        azure_storage::blob_url(&root, "a", false),
        "https://acct.blob.core.windows.net/a"
    );
    let both = azure_storage::Options {
        custom_domain: "cdn.example.com".into(),
        ..root
    };
    assert_eq!(
        azure_storage::blob_url(&both, "a", true),
        "https://acct.blob.core.windows.net/$root/a"
    );
}

/// Covers: [F-DST-030]
#[test]
fn azure_missing_settings_and_rejection() {
    // Empty settings: three lines, no request
    let empty = over(
        vec![],
        &azure(&[("AccountName", ""), ("AccountAccessKey", ""), ("Container", "")]),
    );
    let result = empty
        .run(|env| azure_storage::upload(env, "shot.png", b"PIXELS"))
        .unwrap();
    assert_eq!(
        result.errors.to_text(),
        "'Account name' must not be empty.\n\n'Access key' must not be empty.\n\n'Container' must not be empty."
    );
    assert!(empty.script.sent().is_empty());
    // A rejected request adds the failure line
    let denied = over(vec![status(403, "no")], &azure(&[]));
    let result = denied
        .run(|env| azure_storage::upload(env, "shot.png", b"PIXELS"))
        .unwrap();
    assert!(result.errors.to_text().contains("Upload failed."));
}

/// The B2 settings of the tests.
fn b2(extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = [
        ("B2ApplicationKeyId", "KID"),
        ("B2ApplicationKey", "KEY"),
        ("B2BucketName", "bucket"),
        ("B2UploadPath", "ShareX"),
        ("B2UseCustomUrl", "false"),
        ("B2CustomUrl", ""),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    // An extra member replaces the base one
    for (k, v) in extra {
        rows = with_row(rows, k, v);
    }
    rows
}

/// An account key: the "allowed" limits are JSON null.
fn auth() -> Answer {
    ok(
        r#"{"accountId":"ACC","apiUrl":"https://api001.backblazeb2.com","authorizationToken":"AUTHTOK","downloadUrl":"https://f001.backblazeb2.com","allowed":{"bucketId":null,"namePrefix":null,"capabilities":["writeFiles","listBuckets"]}}"#,
    )
}

/// The bucket list answer.
fn buckets() -> Answer {
    ok(json!({ "buckets": [{ "bucketName": "other", "bucketId": "B0" }, { "bucketName": "bucket", "bucketId": "B1" }] }).to_string())
}

/// An upload URL answer for pod `n`.
fn upload_url(n: u32) -> Answer {
    ok(json!({ "bucketId": "B1", "uploadUrl": format!("https://pod{n}.backblaze.com/upload/{n}"), "authorizationToken": format!("UPTOK{n}") }).to_string())
}

/// The final upload answer.
fn uploaded() -> Answer {
    ok(json!({ "fileName": "ShareX/my shot.png", "fileId": "F" }).to_string())
}

/// Runs the B2 upload and returns the result with the waits asked for.
fn b2_run(h: &Harness) -> (sx_uploaders::types::UploadResult, Vec<u64>) {
    // Collect the sleeps of the back-off
    let waits = std::sync::Mutex::new(Vec::new());
    let result = h.run(|env| {
        // Count the waits the retry loop asks for instead of sleeping
        let sleep = |ms: u64| waits.lock().unwrap().push(ms);
        let patched = sx_uploaders::destinations::Env {
            sleep: &sleep,
            ..copy_of(env)
        };
        backblaze_b2::upload(&patched, "my shot.png", b"PIXELS")
    });
    let waited = waits.lock().unwrap().clone();
    (result.unwrap(), waited)
}

/// The same env again (it only holds references).
fn copy_of<'a>(env: &sx_uploaders::destinations::Env<'a>) -> sx_uploaders::destinations::Env<'a> {
    sx_uploaders::destinations::Env {
        requester: env.requester,
        config: env.config,
        keys: env.keys,
        now_ms: env.now_ms,
        random: env.random,
        sleep: env.sleep,
        save: env.save,
        on_early_url: env.on_early_url,
        on_progress: env.on_progress,
        ports: env.ports,
    }
}

/// Covers: [F-DST-031]
#[test]
fn b2_account_key_flow() {
    // authorize, list, URL and upload in the order the original sends them
    // The login request carries the key id and key as Basic credentials
    let h = over(vec![auth(), buckets(), upload_url(1), uploaded()], &b2(&[]));
    let (result, _) = b2_run(&h);
    let sent = h.script.sent();
    assert_eq!(
        (sent[0].method.as_str(), sent[0].url.as_str()),
        ("GET", "https://api.backblazeb2.com/b2api/v1/b2_authorize_account")
    );
    // The bucket lookup is asked by name for the account
    assert_eq!(sent[0].header("Authorization"), Some("Basic S0lEOktFWQ=="));
    assert_eq!(
        (sent[1].method.as_str(), sent[1].url.as_str()),
        ("POST", "https://api001.backblazeb2.com/b2api/v1/b2_list_buckets")
    );
    let body = |i: usize| serde_json::from_str::<serde_json::Value>(&sent[i].body()).unwrap();
    assert_eq!(body(1), json!({ "accountId": "ACC", "bucketName": "bucket" }));
    assert_eq!(body(2), json!({ "bucketId": "B1" }));
    let upload = &sent[3];
    // Then the upload itself goes to the pod the URL call named
    assert_eq!(
        (upload.method.as_str(), upload.url.as_str()),
        ("POST", "https://pod1.backblaze.com/upload/1")
    );
    assert_eq!(upload.body(), "PIXELS");
    assert_eq!(upload.header("Authorization"), Some("UPTOK1"));
    assert_eq!(upload.header("X-Bz-File-Name"), Some("ShareX%2Fmy%20shot.png"));
    assert_eq!(
        upload.header("X-Bz-Content-Sha1"),
        Some("b939cebf7c24df9a046df35d5acb97fbf72e7e9f")
    );
    assert_eq!(
        upload.header("X-Bz-Info-src_last_modified_millis"),
        Some("1700000000000")
    );
    assert_eq!(
        upload.header("X-Bz-Info-b2-content-disposition"),
        Some("inline%3B%20filename%3D%22my%20shot.png%22")
    );
    assert_eq!(
        result.url.as_deref(),
        Some("https://f001.backblazeb2.com/file/bucket/ShareX/my%20shot.png")
    );
}

/// Covers: [F-DST-031]
#[test]
fn b2_restricted_key_and_custom_url() {
    // allowed.bucketId set skips the lookup; a custom URL replaces the download host
    let restricted = ok(json!({ "accountId": "ACC", "apiUrl": "https://api001.backblazeb2.com", "authorizationToken": "T", "downloadUrl": "https://f001.backblazeb2.com", "allowed": { "bucketId": "B1", "namePrefix": "ShareX", "capabilities": ["writeFiles"] } }).to_string());
    let h = over(
        vec![restricted, upload_url(1), uploaded()],
        &b2(&[("B2UseCustomUrl", "true"), ("B2CustomUrl", "files.example.com")]),
    );
    let (result, _) = b2_run(&h);
    let tails: Vec<String> = h
        .script
        .sent()
        .iter()
        .map(|r| r.url.rsplit('/').next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(tails, ["b2_authorize_account", "b2_get_upload_url", "1"]);
    assert_eq!(
        result.url.as_deref(),
        Some("https://files.example.com/ShareX/my%20shot.png")
    );
}

/// Covers: [F-DST-031]
#[test]
fn b2_refuses_keys_that_may_not_upload_here() {
    // Other bucket, other prefix, no writeFiles
    let problem = |allowed: serde_json::Value, bucket: &str, path: &str| {
        backblaze_b2::upload_problem(&allowed, bucket, path)
    };
    assert!(
        problem(json!({ "bucketId": "B9" }), "B1", "a")
            .unwrap()
            .contains("No permission to upload to this bucket")
    );
    assert!(
        problem(json!({ "namePrefix": "Other/" }), "B1", "ShareX/a")
            .unwrap()
            .contains("conflicts with the key's name prefix")
    );
    assert!(
        problem(json!({ "capabilities": ["listFiles"] }), "B1", "a")
            .unwrap()
            .contains("does not allow uploading")
    );
    assert_eq!(problem(json!({}), "B1", "a"), None);
    // No upload request is made for such a key
    let answer = ok(json!({ "apiUrl": "https://a", "authorizationToken": "T", "downloadUrl": "https://d", "allowed": { "bucketId": "B1", "namePrefix": "Other/" } }).to_string());
    let h = over(vec![answer], &b2(&[]));
    let (result, _) = b2_run(&h);
    assert!(
        result
            .errors
            .to_text()
            .contains("B2 upload failed: Your upload path conflicts with the key's name prefix setting.")
    );
    assert!(!h.script.sent().iter().any(|r| r.url.contains("upload")));
}

/// Covers: [F-DST-031]
#[test]
fn b2_login_and_lookup_failures_explain_themselves() {
    // 401 login
    let login = over(
        vec![status(
            401,
            json!({ "status": 401, "code": "bad_auth_token", "message": "Invalid credentials" }).to_string(),
        )],
        &b2(&[]),
    );
    assert!(
        b2_run(&login)
            .0
            .errors
            .to_text()
            .contains("Could not authenticate with B2: Got status 401 (bad_auth_token): Invalid credentials")
    );
    // A body that is not JSON
    let html = over(vec![status(502, "<html>")], &b2(&[]));
    assert!(
        b2_run(&html)
            .0
            .errors
            .to_text()
            .contains("Status Bad Gateway, unknown error.")
    );
    // An unknown bucket
    let missing = over(vec![auth(), ok(json!({ "buckets": [] }).to_string())], &b2(&[]));
    assert!(
        b2_run(&missing)
            .0
            .errors
            .to_text()
            .contains("B2 upload failed: B2 upload failed: Couldn't find bucket bucket.")
    );
    // No upload URL
    let no_url = over(
        vec![
            auth(),
            buckets(),
            status(
                400,
                json!({ "status": 400, "code": "bad_request", "message": "" }).to_string(),
            ),
        ],
        &b2(&[]),
    );
    assert!(
        b2_run(&no_url)
            .0
            .errors
            .to_text()
            .contains("Could not get B2 upload URL: Got status 400 (bad_request)")
    );
}

/// Covers: [F-DST-031]
#[test]
fn b2_retries_with_backoff() {
    // 401 expired (new URL), 429 (same URL), 503 (new URL), then success on the 4th try
    let answers = vec![
        auth(),
        buckets(),
        upload_url(1),
        status(
            401,
            json!({ "status": 401, "code": "expired_auth_token", "message": "" }).to_string(),
        ),
        upload_url(2),
        status(429, "{}"),
        status(503, "{}"),
        upload_url(1),
        uploaded(),
    ];
    let h = over(answers, &b2(&[]));
    let (result, waits) = b2_run(&h);
    let urls: Vec<String> = h.script.sent()[3..].iter().map(|r| r.url.clone()).collect();
    assert_eq!(
        urls,
        [
            "https://pod1.backblaze.com/upload/1",
            "https://api001.backblazeb2.com/b2api/v1/b2_get_upload_url",
            "https://pod2.backblaze.com/upload/2",
            "https://pod2.backblaze.com/upload/2",
            "https://api001.backblazeb2.com/b2api/v1/b2_get_upload_url",
            "https://pod1.backblaze.com/upload/1",
        ]
    );
    assert_eq!(waits, [2000, 4000, 8000]);
    assert_eq!(
        result.url.as_deref(),
        Some("https://f001.backblazeb2.com/file/bucket/ShareX/my%20shot.png")
    );
}

/// Covers: [F-DST-031]
#[test]
fn b2_other_status_stops_and_five_failures_give_up() {
    // 500 stops at once
    let unknown = over(
        vec![auth(), buckets(), upload_url(1), status(500, "{}")],
        &b2(&[]),
    );
    assert!(
        b2_run(&unknown)
            .0
            .errors
            .to_text()
            .contains("B2 uploader: An unknown error occurred while calling b2_upload_file().")
    );
    // Five 429 answers
    let mut answers = vec![auth(), buckets(), upload_url(1)];
    answers.extend((0..backblaze_b2::MAX_TRIES).map(|_| status(429, "{}")));
    let busy = over(answers, &b2(&[]));
    let (result, waits) = b2_run(&busy);
    assert!(
        result
            .errors
            .to_text()
            .contains("B2 upload failed: Could not upload the file after 5 attempts.")
    );
    assert_eq!(waits, [2000, 4000, 8000, 16000]);
}
