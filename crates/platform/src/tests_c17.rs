//! R1-11 tail (C-17): the contract suites of the fakes that had only targeted tests: hotkeys, mouse hook, OCR, ML,
//! FTP/SFTP sessions and SMTP.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::contract;
use crate::error::PlatformError;
use crate::fake::{FakeGlobalHotkeys, FakeInputHooks, FakeMl, FakeOcr, FakeRemoteServers, FakeSmtp};
use crate::input::MouseEvent;
use crate::ml::{MlInput, ModelSource, Tensor};
use crate::net::{FtpAccount, FtpClient, FtpSecurity, SftpAccount, SftpClient, SmtpAccount, SmtpSecurity};
use std::sync::{Arc, Mutex};
use sx_contracts::image::{EncodedImage, ImageFormat};
use sx_geometry::Point;

/// Covers: [F-HOTKEYS-CONTRACT] on the fake.
#[test]
fn fake_hotkeys_pass_their_contract() {
    contract::global_hotkeys(&FakeGlobalHotkeys::new(), "Ctrl+Alt+1", "Ctrl+Alt+2");
}

/// Covers: [F-INPUT-HOOKS-CONTRACT] on the fake; events only reach a started hook, the last sink wins.
#[test]
fn fake_input_hooks_pass_their_contract_and_deliver_to_the_last_sink() {
    contract::input_hooks(&FakeInputHooks::new());
    let hooks = FakeInputHooks::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let event = MouseEvent::Move(Point::new(1.0, 2.0));
    // before start nothing is delivered
    assert!(!hooks.inject(event));
    let (first, second) = (Arc::clone(&seen), Arc::clone(&seen));
    crate::input::InputHooks::start(&hooks, Box::new(move |_| first.lock().unwrap().push("first"))).unwrap();
    crate::input::InputHooks::start(&hooks, Box::new(move |_| second.lock().unwrap().push("second")))
        .unwrap();
    assert!(hooks.inject(event));
    crate::input::InputHooks::stop(&hooks).unwrap();
    // after stop nothing is delivered again
    assert!(!hooks.inject(event));
    assert_eq!(*seen.lock().unwrap(), ["second"]);
}

fn picture() -> EncodedImage {
    EncodedImage {
        bytes: Arc::from(&b"png-bytes"[..]),
        format: ImageFormat::Png,
    }
}

/// Covers: [F-OCR-CONTRACT] on the fake; a scripted picture gives its text.
#[test]
fn fake_ocr_passes_its_contract() {
    let ocr = FakeOcr::new(&[("en", "English"), ("vi", "Vietnamese")], "default");
    ocr.script(b"png-bytes", "hello");
    contract::ocr_engine(&ocr, &picture(), "vi");
}

fn identity_model() -> (FakeMl, ModelSource) {
    let ml = FakeMl::new();
    ml.register(
        "m",
        Some("abc"),
        MlInput {
            name: "x".into(),
            dimensions: vec![1, 0, 3],
        },
        Arc::new(|inputs: &[(String, Tensor)]| inputs.to_vec()),
    );
    let source = ModelSource {
        id: "m".into(),
        sha256: Some("abc".into()),
        ..ModelSource::default()
    };
    (ml, source)
}

/// Covers: [F-ML-CONTRACT] on the fake.
#[test]
fn fake_ml_passes_its_contract() {
    let (ml, good) = identity_model();
    let missing = ModelSource {
        id: "none".into(),
        ..ModelSource::default()
    };
    let bad = ModelSource {
        sha256: Some("zzz".into()),
        ..good.clone()
    };
    contract::ml_runtime(&ml, &good, &missing, Some(&bad));
}

fn servers() -> FakeRemoteServers {
    let s = FakeRemoteServers::new();
    s.add_server("h", "pw", "key-A");
    s
}

fn ftp(host: &str, password: &str) -> FtpAccount {
    FtpAccount {
        host: host.into(),
        port: 21,
        username: "u".into(),
        password: password.into(),
        secure: FtpSecurity::None,
        passive: true,
    }
}

fn sftp(host: &str, password: &str) -> SftpAccount {
    SftpAccount {
        host: host.into(),
        port: 22,
        username: "u".into(),
        password: Some(password.into()),
        private_key_path: None,
        passphrase: None,
    }
}

/// Covers: [F-REMOTE-CONNECT-CONTRACT] and [F-REMOTE-SESSION-CONTRACT] for FTP and SFTP on the fake.
#[test]
fn fake_ftp_and_sftp_pass_their_contracts() {
    let s = servers();
    contract::remote_connect(
        &|cancel| FtpClient::connect(&s, &ftp("h", "pw"), cancel),
        &|cancel| FtpClient::connect(&s, &ftp("h", "bad"), cancel),
        &|cancel| FtpClient::connect(&s, &ftp("nowhere", "pw"), cancel),
    );
    contract::remote_connect(
        &|cancel| SftpClient::connect(&s, &sftp("h", "pw"), cancel),
        &|cancel| SftpClient::connect(&s, &sftp("h", "bad"), cancel),
        &|cancel| SftpClient::connect(&s, &sftp("nowhere", "pw"), cancel),
    );
    let cancel = sx_contracts::cancel::CancelToken::default();
    contract::remote_session(
        &mut *FtpClient::connect(&s, &ftp("h", "pw"), &cancel).unwrap(),
        "/",
    );
    contract::remote_session(
        &mut *SftpClient::connect(&s, &sftp("h", "pw"), &cancel).unwrap(),
        "/",
    );
    // the suite removed everything it created
    assert_eq!(s.file("h", "/contract-dir/a.txt"), None);
}

/// Covers: [F-SMTP-CONTRACT] on the fake; only the complete mail is recorded.
#[test]
fn fake_smtp_passes_its_contract() {
    let smtp = FakeSmtp::new();
    let account = SmtpAccount {
        host: "smtp.example.com".into(),
        port: 587,
        username: None,
        password: None,
        secure: SmtpSecurity::StartTls,
    };
    contract::smtp_client(&smtp, &account);
    let sent = smtp.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, ["you@example.com"]);
    // a wrong password is refused when one is required
    smtp.require_password("secret");
    let result = crate::net::SmtpClient::send(
        &smtp,
        &sent[0],
        &account,
        &sx_contracts::cancel::CancelToken::default(),
    );
    assert!(matches!(result, Err(PlatformError::Permission(_))));
}
