//! FTP and SFTP uploads through the real engine over the platform's remote clients (fake servers).
//! Ported from: `$TS packages/core/test/uploaders/destinations/ftp.test.ts` (upload through a connector).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_contracts::cancel::CancelToken;
use sx_feature_upload::config::MemoryStore;
use sx_feature_upload::engine::UploadServices;
use sx_platform::fake::{FakeClock, FakeRemoteServers, ReplayHttpClient};
use sx_sharex_json::read_json;

fn services(servers: &FakeRemoteServers, accounts: &str) -> UploadServices {
    let doc = read_json(&format!(r#"{{"FTPAccountList":{accounts},"FTPSelectedFile":0}}"#)).unwrap();
    UploadServices::new(
        Arc::new(ReplayHttpClient::new(Vec::new())),
        Arc::new(MemoryStore::new(doc)),
        Arc::new(FakeClock::new(1_700_000_000_000, 0)),
    )
    .with_remote(Arc::new(servers.clone()), Arc::new(servers.clone()))
}

/// Covers: [F-DST-022]
#[test]
fn an_ftp_upload_reaches_the_server_and_answers_the_web_address() {
    // A server with a login and an account that points at it, uploading into /pics
    let servers = FakeRemoteServers::new();
    servers.add_server("ftp.example.com", "pw", "key");
    let s = services(
        &servers,
        r#"[{"Name":"Home","Host":"ftp.example.com","Port":21,"Username":"me","Password":"pw","SubFolderPath":"/pics"}]"#,
    );
    let out = s
        .upload("file:FTP", "a.png", b"PIXELS", None, &CancelToken::default())
        .unwrap();
    // The missing folder was created and the bytes arrived
    assert_eq!(servers.file("ftp.example.com", "/pics/a.png").unwrap(), b"PIXELS");
    assert!(
        out.url.as_deref().unwrap_or_default().contains("a.png"),
        "{out:?}"
    );
}

/// Covers: [F-DST-022]
#[test]
fn a_wrong_password_is_a_failed_upload_with_the_message() {
    // The server refuses the login
    let servers = FakeRemoteServers::new();
    servers.add_server("ftp.example.com", "other", "key");
    let s = services(
        &servers,
        r#"[{"Name":"Home","Host":"ftp.example.com","Port":21,"Username":"me","Password":"pw"}]"#,
    );
    let out = s
        .upload("file:FTP", "a.png", b"PIXELS", None, &CancelToken::default())
        .unwrap();
    // Nothing is sent and the outcome carries no URL
    assert!(out.url.is_none() && !out.errors.is_empty(), "{out:?}");
    assert!(servers.file("ftp.example.com", "/a.png").is_none());
}
