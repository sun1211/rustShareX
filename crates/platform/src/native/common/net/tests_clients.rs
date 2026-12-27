//! The native FTP/FTPS, SFTP, SMTP, OAuth loopback, `NetworkStats` and e2e-hook clients against local servers over real
//! loopback sockets (R7-01, C-32). Run with `cargo test -p sx-platform --features native-tests -- --ignored net`.
//!
//! Ported from: `$TS packages/node/test/{ftp,sftp,smtp,oauth-receiver}.test.ts` and `apps/desktop/src/main/e2e-http.ts`.
//! Covers: [F-DST-022, F-DST-050, F-CU-12]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::test_remote::{self as remote, PASSWORD, SmtpOptions, USER};
use super::test_server;
use super::{
    FileTrustStore, MemoryTrustStore, MockHostHttpClient, NativeFtpClient, NativeFtpConfig, NativeHttpClient,
    NativeHttpConfig, NativeNetworkStats, NativeOAuthConfig, NativeOAuthReceiver, NativeSftpClient,
    NativeSftpConfig, NativeSmtpClient, NativeSmtpConfig, TrustStore, mock_host_from_env, mock_url_of,
};
use crate::error::PlatformError;
use crate::net::{
    FtpAccount, FtpClient, FtpSecurity, HttpClient, HttpOptions, HttpRequest, MailAttachment, MailMessage,
    NetworkStats, OAuthRedirectReceiver, SftpAccount, SftpClient, SmtpAccount, SmtpClient, SmtpSecurity,
};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::cancel::{Cancel, CancelSource as _, CancelToken};

/// The write side of a cancel token, with the names the tests read best with.
struct CancelSource(CancelToken);

impl CancelSource {
    fn new() -> Self {
        Self(CancelToken::default())
    }

    fn token(&self) -> CancelToken {
        self.0.clone()
    }

    fn cancel(&self) {
        self.0.cancel();
    }
}

/// A token nobody sets.
fn never() -> CancelToken {
    CancelSource::new().token()
}

/// An account for the test FTP server.
fn ftp_account(port: u16, secure: FtpSecurity, password: &str) -> FtpAccount {
    FtpAccount {
        host: "127.0.0.1".into(),
        port,
        username: USER.into(),
        password: password.into(),
        secure,
        passive: true,
    }
}

/// A client whose pins live in `trust`.
fn ftp_client(trust: Arc<dyn TrustStore>) -> NativeFtpClient {
    NativeFtpClient::new(NativeFtpConfig {
        trust,
        ..NativeFtpConfig::default()
    })
}

/// `sha256:<hex>` of a DER certificate, the format the trust store keeps.
fn pin_of(der: &[u8]) -> String {
    let hex: String = Sha256::digest(der).iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

/// Covers: [F-DST-022] upload, list, mkdir, delete and the missing-folder answers over plain FTP.
#[test]
#[ignore = "needs loopback sockets"]
fn net_ftp_uploads_lists_creates_and_deletes() {
    let server = remote::start_ftp("ftp-plain", None);
    let client = ftp_client(Arc::new(MemoryTrustStore::default()));
    let mut session = client
        .connect(&ftp_account(server.port, FtpSecurity::None, PASSWORD), &never())
        .unwrap();
    // A 300 KB body with a pattern, so a truncated or corrupted transfer shows
    let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let mut seen = Vec::new();
    session
        .upload("/pic.png", &data, &mut |sent| seen.push(sent))
        .unwrap();
    // The bytes on the server's disk equal what was sent
    assert_eq!(std::fs::read(server.dir.join("pic.png")).unwrap(), data);
    // Progress never goes backwards and ends at the total
    assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
    assert_eq!(seen.last().copied(), Some(data.len() as u64));
    // A folder is created once; creating it again is fine
    session.mkdir("/sub").unwrap();
    session.mkdir("/sub").unwrap();
    assert!(server.dir.join("sub").is_dir());
    // A folder below a missing parent is NotFound
    assert!(matches!(
        session.mkdir("/nope/deeper"),
        Err(PlatformError::NotFound(_))
    ));
    // The listing shows the file and the folder with the right kinds
    let mut entries = session.list("/").unwrap();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    let rows: Vec<(String, bool)> = entries.into_iter().map(|e| (e.name, e.is_directory)).collect();
    assert_eq!(
        rows,
        vec![("pic.png".to_owned(), false), ("sub".to_owned(), true)]
    );
    // A folder that does not exist is NotFound, for list and for upload (nothing is created above the file)
    assert!(matches!(session.list("/nope"), Err(PlatformError::NotFound(_))));
    assert!(matches!(
        session.upload("/nope/a.txt", b"x", &mut |_| ()),
        Err(PlatformError::NotFound(_))
    ));
    assert!(!server.dir.join("nope").exists());
    // Delete removes the file, then reports it missing
    session.delete("/pic.png").unwrap();
    assert!(!server.dir.join("pic.png").exists());
    assert!(matches!(
        session.delete("/pic.png"),
        Err(PlatformError::NotFound(_))
    ));
    // Closing twice is fine; any other call afterwards is Invalid
    session.close().unwrap();
    session.close().unwrap();
    assert!(matches!(session.list("/"), Err(PlatformError::Invalid(_))));
}

/// Covers: [F-DST-022] a wrong password, a dead port and a bad account.
#[test]
#[ignore = "needs loopback sockets"]
fn net_ftp_login_and_connect_failures() {
    let server = remote::start_ftp("ftp-auth", None);
    let client = ftp_client(Arc::new(MemoryTrustStore::default()));
    // A wrong password is a permission failure, never an I/O one
    let wrong = client.connect(&ftp_account(server.port, FtpSecurity::None, "nope"), &never());
    assert!(matches!(wrong, Err(PlatformError::Permission(_))));
    // Nothing listens on the port: an I/O failure
    let dead = client.connect(
        &ftp_account(remote::free_port(), FtpSecurity::None, PASSWORD),
        &never(),
    );
    assert!(matches!(dead, Err(PlatformError::Io(_))));
    // A malformed account is refused before any socket is opened
    let mut account = ftp_account(server.port, FtpSecurity::None, PASSWORD);
    account.host = " ".into();
    assert!(matches!(
        client.connect(&account, &never()),
        Err(PlatformError::Invalid(_))
    ));
    account.host = "127.0.0.1".into();
    account.port = 0;
    assert!(matches!(
        client.connect(&account, &never()),
        Err(PlatformError::Invalid(_))
    ));
    // A password never reaches the error text
    let text = format!(
        "{:?}",
        client
            .connect(&ftp_account(server.port, FtpSecurity::None, "hunter2"), &never())
            .err()
    );
    assert!(!text.contains("hunter2"), "{text}");
}

/// Covers: [F-DST-022] a stop during the connect to a server that never answers, and a stop during a transfer.
#[test]
#[ignore = "needs loopback sockets"]
fn net_ftp_cancel_during_connect_and_upload() {
    // A mute server: the connect waits for the greeting until the token is set
    let mute = remote::silent_port();
    let source = CancelSource::new();
    let token = source.token();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        source.cancel();
    });
    let started = Instant::now();
    let result = ftp_client(Arc::new(MemoryTrustStore::default()))
        .connect(&ftp_account(mute, FtpSecurity::None, PASSWORD), &token);
    assert!(matches!(result, Err(PlatformError::Cancelled)));
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    // A stop in the middle of an upload ends it as Cancelled and the session is unusable afterwards
    let server = remote::start_ftp("ftp-cancel", None);
    let cancel = CancelSource::new();
    let shared: super::SharedCancel = Arc::new(cancel.token());
    let mut session = ftp_client(Arc::new(MemoryTrustStore::default()))
        .connect_cancellable(&ftp_account(server.port, FtpSecurity::None, PASSWORD), shared)
        .unwrap();
    let data = vec![7u8; 8 * 1024 * 1024];
    let mut calls = 0;
    let result = session.upload("/big.bin", &data, &mut |_| {
        calls += 1;
        // Stop after the first chunk went out
        if calls == 1 {
            cancel.cancel();
        }
    });
    assert!(matches!(result, Err(PlatformError::Cancelled)), "{result:?}");
    assert!(matches!(session.list("/"), Err(PlatformError::Invalid(_))));
}

/// Covers: [F-DST-022] FTPS certificate pinning (X9): first use pins, the same certificate is accepted silently, a
/// different one is refused before the password is sent, and `forget` lets the user accept the new one.
#[test]
#[ignore = "needs loopback sockets"]
fn net_ftps_trust_on_first_use() {
    let cert = remote::cert();
    let server = remote::start_ftp("ftps-explicit", Some(&cert));
    let trust = Arc::new(MemoryTrustStore::default());
    let client = ftp_client(trust.clone());
    let id = format!("ftps://127.0.0.1:{}", server.port);
    // Nothing is pinned before the first connection
    assert_eq!(trust.pinned(&id), None);
    let mut first = client
        .connect(
            &ftp_account(server.port, FtpSecurity::Explicit, PASSWORD),
            &never(),
        )
        .unwrap();
    // The first connection pinned exactly the certificate the server showed, and the session works encrypted
    assert_eq!(trust.pinned(&id), Some(pin_of(&cert.der)));
    first.upload("/secret.txt", b"over tls", &mut |_| ()).unwrap();
    assert_eq!(std::fs::read(server.dir.join("secret.txt")).unwrap(), b"over tls");
    first.close().unwrap();
    // The same certificate again: accepted
    client
        .connect(
            &ftp_account(server.port, FtpSecurity::Explicit, PASSWORD),
            &never(),
        )
        .unwrap();
    // A different pin (the server's certificate changed): refused as Permission, even with the right password
    trust.pin(&id, "sha256:00").unwrap();
    let changed = client.connect(
        &ftp_account(server.port, FtpSecurity::Explicit, PASSWORD),
        &never(),
    );
    assert!(
        matches!(changed, Err(PlatformError::Permission(_))),
        "{:?}",
        changed.err()
    );
    // The pin was not replaced by the refused attempt
    assert_eq!(trust.pinned(&id), Some("sha256:00".to_owned()));
    // The user accepts the new certificate: forget, then connect pins it again
    trust.forget(&id).unwrap();
    client
        .connect(
            &ftp_account(server.port, FtpSecurity::Explicit, PASSWORD),
            &never(),
        )
        .unwrap();
    assert_eq!(trust.pinned(&id), Some(pin_of(&cert.der)));
}

/// Covers: [F-DST-022] pins survive a restart when the store is the JSON file.
#[test]
#[ignore = "needs loopback sockets"]
fn net_ftps_pin_is_kept_in_the_file_store() {
    let cert = remote::cert();
    let server = remote::start_ftp("ftps-file-store", Some(&cert));
    let file = remote::root("ftps-pins").join("pins.json");
    let id = format!("ftps://127.0.0.1:{}", server.port);
    let client = ftp_client(Arc::new(FileTrustStore::open(&file).unwrap()));
    client
        .connect(
            &ftp_account(server.port, FtpSecurity::Explicit, PASSWORD),
            &never(),
        )
        .unwrap();
    // A new store over the same file (the next run of the app) already knows the certificate
    let reopened = FileTrustStore::open(&file).unwrap();
    assert_eq!(reopened.pinned(&id), Some(pin_of(&cert.der)));
}

/// An SFTP account with the key file `key`.
fn sftp_account(port: u16, key: &str, passphrase: Option<&str>) -> SftpAccount {
    SftpAccount {
        host: "127.0.0.1".into(),
        port,
        username: std::env::var("USER").unwrap_or_else(|_| "user".into()),
        password: None,
        private_key_path: Some(key.into()),
        passphrase: passphrase.map(str::to_owned),
    }
}

/// Covers: [F-DST-022] SFTP against a real OpenSSH `sshd`: key login, upload, list, mkdir, delete, host-key pinning.
#[test]
#[ignore = "needs sshd and loopback sockets"]
fn net_sftp_roundtrip_and_host_key_pinning() {
    let sshd = remote::start_sshd("sftp-roundtrip");
    let trust = Arc::new(MemoryTrustStore::default());
    let client = NativeSftpClient::new(NativeSftpConfig {
        trust: trust.clone(),
        ..NativeSftpConfig::default()
    });
    let id = format!("ssh://127.0.0.1:{}", sshd.port);
    let account = sftp_account(sshd.port, &sshd.client_key(), None);
    let mut session = client.connect(&account, &never()).unwrap();
    // The first connection pinned the host key
    let pinned = trust.pinned(&id).expect("host key pinned on first use");
    assert!(pinned.starts_with("SHA256:"), "{pinned}");
    // The upload lands in the user's own folder tree
    let target = sshd.dir.join("served");
    std::fs::create_dir_all(&target).unwrap();
    let remote_dir = target.display().to_string();
    let data: Vec<u8> = (0..200_000u32).map(|i| (i % 253) as u8).collect();
    let mut seen = Vec::new();
    session
        .upload(&format!("{remote_dir}/pic.bin"), &data, &mut |sent| {
            seen.push(sent)
        })
        .unwrap();
    assert_eq!(std::fs::read(target.join("pic.bin")).unwrap(), data);
    assert!(seen.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(seen.last().copied(), Some(data.len() as u64));
    session.mkdir(&format!("{remote_dir}/sub")).unwrap();
    // An existing folder is fine
    session.mkdir(&format!("{remote_dir}/sub")).unwrap();
    let mut rows: Vec<(String, bool)> = session
        .list(&remote_dir)
        .unwrap()
        .into_iter()
        .map(|e| (e.name, e.is_directory))
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        vec![("pic.bin".to_owned(), false), ("sub".to_owned(), true)]
    );
    // Missing paths are NotFound
    assert!(matches!(
        session.list(&format!("{remote_dir}/missing")),
        Err(PlatformError::NotFound(_))
    ));
    session.delete(&format!("{remote_dir}/pic.bin")).unwrap();
    assert!(matches!(
        session.delete(&format!("{remote_dir}/pic.bin")),
        Err(PlatformError::NotFound(_))
    ));
    session.close().unwrap();
    session.close().unwrap();
    // The same host key is accepted silently
    client.connect(&account, &never()).unwrap();
    // A different pin means the key changed: Permission, and the pin is untouched
    trust.pin(&id, "SHA256:other").unwrap();
    let changed = client.connect(&account, &never());
    assert!(
        matches!(changed, Err(PlatformError::Permission(_))),
        "{:?}",
        changed.err()
    );
    assert_eq!(trust.pinned(&id), Some("SHA256:other".to_owned()));
    // After forget the new key is pinned again
    trust.forget(&id).unwrap();
    client.connect(&account, &never()).unwrap();
    assert_eq!(trust.pinned(&id), Some(pinned));
}

/// Covers: [F-DST-022] a key the server does not know, a wrong or missing passphrase and a missing key file are refused.
#[test]
#[ignore = "needs sshd and loopback sockets"]
fn net_sftp_refuses_bad_credentials() {
    let sshd = remote::start_sshd("sftp-auth");
    let client = NativeSftpClient::new(NativeSftpConfig::default());
    // A key the server does not know
    let stranger = client.connect(&sftp_account(sshd.port, &sshd.stranger_key(), None), &never());
    assert!(
        matches!(stranger, Err(PlatformError::Permission(_))),
        "{:?}",
        stranger.err()
    );
    // A missing key file is NotFound, never a login attempt
    let missing = client.connect(
        &sftp_account(sshd.port, &format!("{}/no_such_key", sshd.dir.display()), None),
        &never(),
    );
    assert!(
        matches!(missing, Err(PlatformError::NotFound(_))),
        "{:?}",
        missing.err()
    );
    // The passphrase-protected key works with its passphrase only
    let locked = format!("{}/locked_key", sshd.dir.display());
    client
        .connect(&sftp_account(sshd.port, &locked, Some("pw123")), &never())
        .unwrap();
    let wrong = client.connect(&sftp_account(sshd.port, &locked, Some("bad")), &never());
    assert!(wrong.is_err());
    // A mute host with a token that gets set: Cancelled quickly
    let mute = remote::silent_port();
    let source = CancelSource::new();
    let token = source.token();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        source.cancel();
    });
    let started = Instant::now();
    let result = client.connect(&sftp_account(mute, &sshd.client_key(), None), &token);
    assert!(
        matches!(result, Err(PlatformError::Cancelled)),
        "{:?}",
        result.err()
    );
    assert!(started.elapsed() < Duration::from_secs(3));
}

/// A mail with one text part and one attachment.
fn mail() -> MailMessage {
    MailMessage {
        from: "ShareX <sender@example.com>".into(),
        to: vec!["a@example.com".into(), "b@example.com".into()],
        subject: "Screenshot".into(),
        text: "Here it is.".into(),
        attachments: vec![MailAttachment {
            file_name: "shot.png".into(),
            data: vec![0x89, b'P', b'N', b'G', 0, 1, 2],
        }],
    }
}

/// An account for the SMTP sink.
fn smtp_account(port: u16, secure: SmtpSecurity, password: Option<&str>) -> SmtpAccount {
    SmtpAccount {
        host: "127.0.0.1".into(),
        port,
        username: password.map(|_| USER.to_owned()),
        password: password.map(str::to_owned),
        secure,
    }
}

/// The SMTP command verbs the sink saw, in order.
fn smtp_verbs(seen: &remote::SmtpSeen) -> Vec<String> {
    seen.commands
        .lock()
        .unwrap()
        .iter()
        .map(|l| l.split_whitespace().next().unwrap_or("").to_ascii_uppercase())
        .collect()
}

/// Covers: [F-DST-050] plain delivery: envelope, headers, attachment, and no AUTH without an account user.
#[test]
#[ignore = "needs loopback sockets"]
fn net_smtp_delivers_the_message_with_its_attachment() {
    let sink = remote::start_smtp(SmtpOptions::default());
    NativeSmtpClient::new(NativeSmtpConfig::default())
        .send(
            &mail(),
            &smtp_account(sink.port, SmtpSecurity::None, None),
            &never(),
        )
        .unwrap();
    let messages = sink.seen.messages.lock().unwrap();
    assert_eq!(messages.len(), 1);
    let body = String::from_utf8_lossy(&messages[0]).into_owned();
    // Headers and both parts arrived
    assert!(body.contains("Subject: Screenshot"), "{body}");
    assert!(body.contains("Here it is."), "{body}");
    assert!(body.contains("shot.png"), "{body}");
    // The attachment bytes (a PNG signature and control bytes) travel as base64
    assert!(body.contains("Content-Transfer-Encoding: base64"), "{body}");
    assert!(body.contains("iVBORwABAg=="), "{body}");
    // Both recipients were announced in the envelope, the sender once
    let verbs = smtp_verbs(&sink.seen);
    assert_eq!(verbs.iter().filter(|v| *v == "RCPT").count(), 2, "{verbs:?}");
    assert_eq!(verbs.iter().filter(|v| *v == "MAIL").count(), 1, "{verbs:?}");
    assert!(!verbs.contains(&"AUTH".to_owned()));
}

/// Covers: [F-DST-050] a login is sent when the account has a user; a wrong password is a permission failure.
#[test]
#[ignore = "needs loopback sockets"]
fn net_smtp_login_right_and_wrong() {
    let sink = remote::start_smtp(SmtpOptions {
        auth: true,
        ..SmtpOptions::default()
    });
    let client = NativeSmtpClient::new(NativeSmtpConfig::default());
    // The right password delivers
    client
        .send(
            &mail(),
            &smtp_account(sink.port, SmtpSecurity::None, Some(PASSWORD)),
            &never(),
        )
        .unwrap();
    assert_eq!(sink.seen.messages.lock().unwrap().len(), 1);
    // A wrong one is refused and nothing more is delivered; the password stays out of the error
    let wrong = client.send(
        &mail(),
        &smtp_account(sink.port, SmtpSecurity::None, Some("hunter2")),
        &never(),
    );
    assert!(matches!(wrong, Err(PlatformError::Permission(_))), "{wrong:?}");
    assert!(!format!("{wrong:?}").contains("hunter2"));
    assert_eq!(sink.seen.messages.lock().unwrap().len(), 1);
}

/// Covers: [F-DST-050] STARTTLS and implicit TLS with a pinned certificate; an unknown certificate is refused.
#[test]
#[ignore = "needs loopback sockets"]
fn net_smtp_tls_modes_and_untrusted_certificate() {
    let cert = remote::cert();
    let tls = remote::tls_config(&cert);
    let trusted = NativeSmtpClient::new(NativeSmtpConfig {
        trusted_roots_der: vec![cert.der.clone()],
        ..NativeSmtpConfig::default()
    });
    // STARTTLS: the sink offers it, the client upgrades before AUTH and MAIL
    let starttls = remote::start_smtp(SmtpOptions {
        auth: true,
        tls: Some(Arc::clone(&tls)),
        ..SmtpOptions::default()
    });
    trusted
        .send(
            &mail(),
            &smtp_account(starttls.port, SmtpSecurity::StartTls, Some(PASSWORD)),
            &never(),
        )
        .unwrap();
    let verbs = smtp_verbs(&starttls.seen);
    let at = |v: &str| verbs.iter().position(|x| x == v).unwrap();
    assert!(
        at("STARTTLS") < at("AUTH") && at("AUTH") < at("MAIL"),
        "{verbs:?}"
    );
    assert_eq!(starttls.seen.messages.lock().unwrap().len(), 1);
    // Implicit TLS: the whole dialogue is inside the tunnel
    let implicit = remote::start_smtp(SmtpOptions {
        auth: true,
        tls: Some(Arc::clone(&tls)),
        implicit: true,
        ..SmtpOptions::default()
    });
    trusted
        .send(
            &mail(),
            &smtp_account(implicit.port, SmtpSecurity::Tls, Some(PASSWORD)),
            &never(),
        )
        .unwrap();
    assert_eq!(implicit.seen.messages.lock().unwrap().len(), 1);
    // A client that does not trust the sink's certificate refuses before AUTH, so no credentials are sent
    let other = remote::cert();
    let strict = NativeSmtpClient::new(NativeSmtpConfig {
        trusted_roots_der: vec![other.der],
        ..NativeSmtpConfig::default()
    });
    let untrusted = remote::start_smtp(SmtpOptions {
        auth: true,
        tls: Some(tls),
        ..SmtpOptions::default()
    });
    let refused = strict.send(
        &mail(),
        &smtp_account(untrusted.port, SmtpSecurity::StartTls, Some(PASSWORD)),
        &never(),
    );
    assert!(matches!(refused, Err(PlatformError::Io(_))), "{refused:?}");
    assert!(!smtp_verbs(&untrusted.seen).contains(&"AUTH".to_owned()));
    assert!(untrusted.seen.messages.lock().unwrap().is_empty());
}

/// Covers: [F-DST-050] invalid mail, a hung host, a stop before connecting and a stop while connected.
#[test]
#[ignore = "needs loopback sockets"]
fn net_smtp_invalid_hung_and_cancelled() {
    let sink = remote::start_smtp(SmtpOptions::default());
    let client = NativeSmtpClient::new(NativeSmtpConfig::default());
    let account = smtp_account(sink.port, SmtpSecurity::None, None);
    // No recipient, no sender, a bad address: Invalid, and nothing reaches the sink
    let mut none = mail();
    none.to.clear();
    assert!(matches!(
        client.send(&none, &account, &never()),
        Err(PlatformError::Invalid(_))
    ));
    let mut nobody = mail();
    nobody.from = String::new();
    assert!(matches!(
        client.send(&nobody, &account, &never()),
        Err(PlatformError::Invalid(_))
    ));
    let mut bad = mail();
    bad.to = vec!["not an address".into()];
    assert!(matches!(
        client.send(&bad, &account, &never()),
        Err(PlatformError::Invalid(_))
    ));
    assert!(sink.seen.commands.lock().unwrap().is_empty());
    // A token that is already set sends nothing
    let source = CancelSource::new();
    source.cancel();
    assert!(matches!(
        client.send(&mail(), &account, &source.token()),
        Err(PlatformError::Cancelled)
    ));
    assert!(sink.seen.messages.lock().unwrap().is_empty());
    // A host that accepts and never greets ends by timeout
    let hung = remote::start_smtp(SmtpOptions {
        silent: true,
        ..SmtpOptions::default()
    });
    let quick = NativeSmtpClient::new(NativeSmtpConfig {
        timeout: Duration::from_millis(500),
        ..NativeSmtpConfig::default()
    });
    let started = Instant::now();
    let result = quick.send(
        &mail(),
        &smtp_account(hung.port, SmtpSecurity::None, None),
        &never(),
    );
    assert!(matches!(result, Err(PlatformError::Io(_))), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
    // A stop while the host is mute returns Cancelled before the timeout
    let stop = CancelSource::new();
    let token = stop.token();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        stop.cancel();
    });
    let started = Instant::now();
    let result = client.send(
        &mail(),
        &smtp_account(hung.port, SmtpSecurity::None, None),
        &token,
    );
    assert!(matches!(result, Err(PlatformError::Cancelled)), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(3));
}

/// Sends `GET <path>` to the listener and returns the status line and body.
fn browser_get(uri: &str, path: &str) -> (String, String) {
    // The port is the last segment of the redirect uri
    let port = uri.rsplit(':').next().unwrap().trim_end_matches('/');
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    // Connection: close lets the whole answer be read to the end
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let status = answer.lines().next().unwrap_or("").to_owned();
    (status, answer)
}

/// Covers: [F-CU-12] the listener is on 127.0.0.1, hands over code and state, answers with a success page and closes.
#[test]
#[ignore = "needs loopback sockets"]
fn net_oauth_hands_over_code_and_state() {
    let receiver = NativeOAuthReceiver::new(NativeOAuthConfig::default());
    let mut listener = receiver.start().unwrap();
    let uri = listener.redirect_uri();
    // Only the loopback interface, on a real port
    assert!(uri.starts_with("http://127.0.0.1:"), "{uri}");
    let browser = {
        let uri = uri.clone();
        std::thread::spawn(move || browser_get(&uri, "/?code=abc%20123&state=xyz&extra=1"))
    };
    let callback = listener.wait_for_callback("xyz", &never()).unwrap();
    assert_eq!(callback.code.as_deref(), Some("abc 123"));
    assert_eq!(callback.state, "xyz");
    assert_eq!(callback.error, None);
    assert!(callback.params.contains(&("extra".to_owned(), "1".to_owned())));
    // The browser saw a success page
    let (status, page) = browser.join().unwrap();
    assert!(status.contains("200"), "{status}");
    assert!(page.contains("completed successfully"), "{page}");
    // Closing twice is fine; waiting afterwards is Invalid; the port no longer accepts
    listener.close();
    listener.close();
    assert!(matches!(
        listener.wait_for_callback("xyz", &never()),
        Err(PlatformError::Invalid(_))
    ));
    let port: u16 = uri
        .rsplit(':')
        .next()
        .unwrap()
        .trim_end_matches('/')
        .parse()
        .unwrap();
    // The thread of the listener ends a moment after `close`, so it gets one second
    let refused = (0..100).any(|_| {
        let refused = TcpStream::connect(("127.0.0.1", port)).is_err();
        // Still open: look again a little later
        if !refused {
            std::thread::sleep(Duration::from_millis(10));
        }
        refused
    });
    assert!(refused, "the port still accepts");
}

/// Covers: [F-CU-12] a wrong state is refused with the invalid-state page, a provider error is reported, and a probe
/// without OAuth keys (the favicon) does not count as the redirect.
#[test]
#[ignore = "needs loopback sockets"]
fn net_oauth_wrong_state_error_and_probes() {
    let receiver = NativeOAuthReceiver::new(NativeOAuthConfig::default());
    // A forged state
    let mut forged = receiver.start().unwrap();
    let uri = forged.redirect_uri();
    let browser = {
        let uri = uri.clone();
        std::thread::spawn(move || browser_get(&uri, "/?code=evil&state=other"))
    };
    // The forged state is refused with a permission error
    let result = forged.wait_for_callback("expected", &never());
    assert!(matches!(result, Err(PlatformError::Permission(_))), "{result:?}");
    // The browser was told 400 with the reason
    let (status, page) = browser.join().unwrap();
    assert!(status.contains("400"), "{status}");
    assert!(page.contains("Invalid state"), "{page}");
    // A probe first (no keys), then the provider's refusal: the first request does not end the wait
    let mut refused = receiver.start().unwrap();
    let uri = refused.redirect_uri();
    let browser = {
        let uri = uri.clone();
        std::thread::spawn(move || {
            let probe = browser_get(&uri, "/favicon.ico");
            let real = browser_get(&uri, "/?error=access_denied&state=s1");
            (probe, real)
        })
    };
    let callback = refused.wait_for_callback("s1", &never()).unwrap();
    assert_eq!(callback.code, None);
    assert_eq!(callback.error.as_deref(), Some("access_denied"));
    let (probe, real) = browser.join().unwrap();
    assert!(probe.0.contains("204"), "{probe:?}");
    assert!(real.1.contains("did not succeed"), "{real:?}");
}

/// Covers: [F-CU-12] the wait ends with a timeout when the browser never comes back, and a stop ends it at once.
#[test]
#[ignore = "needs loopback sockets"]
fn net_oauth_times_out_and_stops() {
    let short = NativeOAuthReceiver::new(NativeOAuthConfig {
        timeout: Duration::from_millis(300),
    });
    // Nobody calls back, so the wait ends by its own timeout
    let mut listener = short.start().unwrap();
    let started = Instant::now();
    let result = listener.wait_for_callback("s", &never());
    assert!(matches!(result, Err(PlatformError::Io(_))), "{result:?}");
    assert!(started.elapsed() >= Duration::from_millis(250));
    assert!(started.elapsed() < Duration::from_secs(3));
    // A stop during the wait
    let long = NativeOAuthReceiver::new(NativeOAuthConfig::default());
    let mut waiting = long.start().unwrap();
    let source = CancelSource::new();
    let token = source.token();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        source.cancel();
    });
    let started = Instant::now();
    assert!(matches!(
        waiting.wait_for_callback("s", &token),
        Err(PlatformError::Cancelled)
    ));
    assert!(started.elapsed() < Duration::from_secs(3));
}

/// Covers: `NetworkStats` reads the real interface counters: sorted, named, and loopback traffic moves them.
#[test]
#[ignore = "needs loopback sockets"]
fn net_stats_lists_interfaces_and_sees_loopback_traffic() {
    let stats = NativeNetworkStats;
    let before = stats.counters().unwrap();
    assert!(!before.is_empty(), "no interface listed");
    assert!(before.iter().all(|c| !c.name.is_empty()));
    // Stable order so two readings can be diffed
    assert!(before.windows(2).all(|w| w[0].name <= w[1].name));
    // 4 MB through the loopback interface raises the totals of some interface
    let server = test_server::start();
    let client = NativeHttpClient::new(NativeHttpConfig::default()).unwrap();
    let request = HttpRequest {
        method: "POST".into(),
        url: format!("{}/echo", server.base),
        body: vec![9u8; 4 * 1024 * 1024].into(),
        follow_redirects: true,
        ..HttpRequest::default()
    };
    client.request(&request, &HttpOptions::default()).unwrap();
    let after = stats.counters().unwrap();
    let total = |rows: &[crate::net::InterfaceCounters]| -> u64 {
        rows.iter().map(|c| c.bytes_received + c.bytes_sent).sum()
    };
    assert!(
        total(&after) >= total(&before) + 4 * 1024 * 1024,
        "{} -> {}",
        total(&before),
        total(&after)
    );
}

/// Covers: the e2e rewrite: provider hosts go to the mock host as `/__host/<host><path>`, loopback and other schemes stay.
#[test]
fn net_e2e_rewrite_rules() {
    let mock = "http://127.0.0.1:9000/";
    // A provider host keeps its path and query; credentials and the fragment never reach the mock
    assert_eq!(
        mock_url_of("https://api.imgur.com/3/upload?x=1#frag", mock),
        "http://127.0.0.1:9000/__host/api.imgur.com/3/upload?x=1"
    );
    // A host with a port keeps it; an empty path becomes the root
    assert_eq!(
        mock_url_of("https://user:pw@example.com:8443", mock),
        "http://127.0.0.1:9000/__host/example.com:8443/"
    );
    // Loopback targets, other schemes and relative text stay as they are
    for same in [
        "http://127.0.0.1:5000/a",
        "http://localhost/a",
        "http://[::1]:80/a",
        "ftp://example.com/a",
        "/relative",
        "not a url",
    ] {
        assert_eq!(mock_url_of(same, mock), same);
    }
    // Without the e2e feature the variable is never read
    #[cfg(not(feature = "e2e"))]
    assert_eq!(mock_host_from_env(), None);
}

/// Covers: the hook through a real client: the mock host receives what a provider request would have carried.
#[test]
#[ignore = "needs loopback sockets"]
fn net_e2e_wrapper_sends_provider_requests_to_the_mock() {
    let mock = test_server::start();
    let inner = NativeHttpClient::new(NativeHttpConfig::default()).unwrap();
    let hooked = MockHostHttpClient::new(inner, Some(mock.base.clone()));
    let request = HttpRequest {
        method: "GET".into(),
        url: "https://api.example.com/ok?token=1".into(),
        follow_redirects: true,
        ..HttpRequest::default()
    };
    // The mock has no `/__host/...` route, but it saw the rewritten path
    let _ = hooked.request(&request, &HttpOptions::default()).unwrap();
    let lines = mock.stats.lines.lock().unwrap().clone();
    assert_eq!(lines, vec!["GET /__host/api.example.com/ok".to_owned()]);
    // Without a mock host the wrapper forwards the request untouched (to a loopback URL here)
    let plain = MockHostHttpClient::new(NativeHttpClient::new(NativeHttpConfig::default()).unwrap(), None);
    let direct = HttpRequest {
        url: format!("{}/ok", mock.base),
        ..request
    };
    assert_eq!(
        plain.request(&direct, &HttpOptions::default()).unwrap().status,
        200
    );
}

/// A token set by another thread is seen through the trait object (the clients poll `is_cancelled`).
#[test]
fn net_cancel_token_type_is_pollable() {
    let source = CancelSource::new();
    let token = source.token();
    // Not set until the source cancels
    assert!(!Cancel::is_cancelled(&token));
    source.cancel();
    assert!(Cancel::is_cancelled(&token));
}

/// Covers: [F-REMOTE-CONNECT-CONTRACT] and [F-REMOTE-SESSION-CONTRACT] on the real FTP client and server.
#[test]
#[ignore = "needs loopback sockets"]
fn net_ftp_passes_the_remote_contracts() {
    // let server = remote::start_ftp("ftp-contract", None)
    let server = remote::start_ftp("ftp-contract", None);
    let client = ftp_client(Arc::new(MemoryTrustStore::default()));
    let dead_port = remote::free_port();
    crate::contract::remote_connect(
        &|cancel| client.connect(&ftp_account(server.port, FtpSecurity::None, PASSWORD), cancel),
        &|cancel| client.connect(&ftp_account(server.port, FtpSecurity::None, "nope"), cancel),
        &|cancel| client.connect(&ftp_account(dead_port, FtpSecurity::None, PASSWORD), cancel),
    );
    let mut session = client
        .connect(&ftp_account(server.port, FtpSecurity::None, PASSWORD), &never())
        .unwrap();
    crate::contract::remote_session(&mut *session, "/");
}

/// Covers: [F-REMOTE-CONNECT-CONTRACT] and [F-REMOTE-SESSION-CONTRACT] on the real SFTP client and sshd.
#[test]
#[ignore = "needs sshd and loopback sockets"]
fn net_sftp_passes_the_remote_contracts() {
    // let sshd = remote::start_sshd("sftp-contract")
    let sshd = remote::start_sshd("sftp-contract");
    let client = NativeSftpClient::new(NativeSftpConfig {
        trust: Arc::new(MemoryTrustStore::default()),
        ..NativeSftpConfig::default()
    });
    let key = sshd.client_key();
    let account = sftp_account(sshd.port, &key, None);
    let dead_port = remote::free_port();
    crate::contract::remote_connect(
        &|cancel| client.connect(&account, cancel),
        &|cancel| client.connect(&sftp_account(sshd.port, &sshd.stranger_key(), None), cancel),
        &|cancel| client.connect(&sftp_account(dead_port, &key, None), cancel),
    );
    let target = sshd.dir.join("served");
    std::fs::create_dir_all(&target).unwrap();
    let mut session = client.connect(&account, &never()).unwrap();
    crate::contract::remote_session(&mut *session, &target.display().to_string());
}

/// Covers: [F-SMTP-CONTRACT] on the real SMTP client against the loopback sink.
#[test]
#[ignore = "needs loopback sockets"]
fn net_smtp_passes_its_contract() {
    let sink = remote::start_smtp(SmtpOptions::default());
    let client = NativeSmtpClient::new(NativeSmtpConfig::default());
    crate::contract::smtp_client(&client, &smtp_account(sink.port, SmtpSecurity::None, None));
    // only the complete mail reached the sink
    assert_eq!(sink.seen.messages.lock().unwrap().len(), 1);
}
