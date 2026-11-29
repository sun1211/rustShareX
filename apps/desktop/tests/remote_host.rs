//! The remote storage backend over the fake FTP server: providers, browsing, folders, rename, delete with content, address.
//! Ported from: `$TS packages/core/test/remote-storage-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sharex_desktop::remote_host::DesktopRemoteBackend;
use sx_feature_remote_storage::RemoteStorageService;
use sx_feature_upload::config::MemoryStore;
use sx_feature_upload::engine::UploadServices;
use sx_platform::fake::{FakeClock, FakeRemoteServers, ReplayHttpClient};
use sx_sharex_json::read_json;

fn service(servers: &FakeRemoteServers) -> RemoteStorageService<DesktopRemoteBackend> {
    let doc = read_json(
        r#"{"FTPAccountList":[{"Name":"Home","Host":"ftp.example.com","Port":21,"Protocol":"FTP","Username":"me","Password":"pw","SubFolderPath":"/pics","HttpHomePath":"cdn.example.com"}]}"#,
    )
    .unwrap();
    let engine = UploadServices::new(
        Arc::new(ReplayHttpClient::new(Vec::new())),
        Arc::new(MemoryStore::new(doc)),
        Arc::new(FakeClock::new(1_700_000_000_000, 0)),
    )
    .with_remote(Arc::new(servers.clone()), Arc::new(servers.clone()));
    RemoteStorageService::new(DesktopRemoteBackend::new(Arc::new(engine)))
}

fn servers() -> FakeRemoteServers {
    let servers = FakeRemoteServers::new();
    servers.add_server("ftp.example.com", "pw", "key");
    servers
}

/// Covers: [F-T-31]
#[test]
fn the_ftp_account_is_a_provider_and_browsing_lists_its_files() {
    let servers = servers();
    let s = service(&servers);
    // The provider starts in the account's sub folder
    let providers = s.providers();
    assert_eq!(providers.len(), 1, "{providers:?}");
    assert_eq!(providers[0].id, "ftp:0");
    assert_eq!(providers[0].root, "/pics");
    // A file uploaded through the browser is listed with its path and size
    s.create_folder("ftp:0", "/pics").unwrap();
    s.upload("ftp:0", "/pics/a.png", b"PIX").unwrap();
    let items = s.list("ftp:0", "/pics").unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].path, "/pics/a.png");
    assert_eq!(items[0].size, Some(3));
    assert_eq!(s.download("ftp:0", "/pics/a.png").unwrap(), b"PIX");
}

/// Covers: [F-T-31]
#[test]
fn rename_moves_and_removing_a_folder_removes_its_content() {
    let servers = servers();
    let s = service(&servers);
    s.create_folder("ftp:0", "/pics").unwrap();
    s.create_folder("ftp:0", "/pics/old").unwrap();
    s.upload("ftp:0", "/pics/old/a.png", b"A").unwrap();
    s.rename("ftp:0", "/pics/old/a.png", "/pics/old/b.png").unwrap();
    assert!(servers.file("ftp.example.com", "/pics/old/b.png").is_some());
    // The folder holds something, so the prompt differs, and it still goes whole
    assert!(s.is_not_empty("ftp:0", "/pics/old"));
    s.remove("ftp:0", "/pics/old", true).unwrap();
    assert!(servers.file("ftp.example.com", "/pics/old/b.png").is_none());
    assert!(s.list("ftp:0", "/pics/old").is_err());
}

/// Covers: [F-T-31]
#[test]
fn the_address_follows_the_account_and_a_bad_login_is_the_server_message() {
    let servers = servers();
    let s = service(&servers);
    // The web home of the account publishes the file
    let url = s.url("ftp:0", "/pics/a.png").unwrap();
    assert!(url.starts_with("http://cdn.example.com"), "{url}");
    assert!(url.ends_with("a.png"), "{url}");
    // A server with another password refuses the login
    let wrong = FakeRemoteServers::new();
    wrong.add_server("ftp.example.com", "other", "key");
    let error = service(&wrong).list("ftp:0", "/pics").unwrap_err();
    assert!(!error.is_empty());
    // An index past the list is no account
    assert!(s.list("ftp:9", "/").is_err());
}
