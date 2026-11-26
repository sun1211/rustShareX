//! RS7 FTP / FTPS probes: `suppaftp` against an in-process `libunftp` server (upload with progress, download,
//! cancel mid-upload and mid-download, explicit TLS with a pinned certificate).

use rs7_net::{Metered, Pattern};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use suppaftp::{FtpStream, RustlsConnector, RustlsFtpStream};

const MB: u64 = 1024 * 1024;

fn root(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("ftp-root").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Starts libunftp on a free port; `tls` = (cert pem path, key pem path) for explicit FTPS.
fn start_ftp(dir: PathBuf, tls: Option<(PathBuf, PathBuf)>) -> u16 {
    // Find a free port first, then let the server bind it.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        runtime.block_on(async move {
            let backend_dir = dir.clone();
            let mut builder = libunftp::ServerBuilder::new(Box::new(move || unftp_sbe_fs::Filesystem::new(backend_dir.clone()).unwrap()));
            if let Some((cert, key)) = tls {
                builder = builder.ftps(cert, key);
            }
            let server = builder.build().expect("server");
            let _ = server.listen(format!("127.0.0.1:{port}")).await;
        });
    });
    // Wait until the control port accepts.
    for _ in 0..100 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return port;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("ftp server did not start");
}

#[test]
fn ftp_upload_download_progress_and_cancel() {
    let dir = root("plain");
    let port = start_ftp(dir.clone(), None);
    let mut ftp = FtpStream::connect(format!("127.0.0.1:{port}")).expect("connect");
    ftp.login("anonymous", "spike@example.test").expect("login");

    // Upload 16 MB with the metering reader: progress equals the file size on disk.
    let sent = Arc::new(AtomicU64::new(0));
    let mut body = Metered::new(Pattern::new(16 * MB), Arc::clone(&sent), Arc::new(AtomicBool::new(false)), None);
    let t = Instant::now();
    let n = ftp.put_file("full.bin", &mut body).expect("put");
    eprintln!("ftp upload 16 MB: {n} bytes in {:?}", t.elapsed());
    assert_eq!(n, 16 * MB);
    assert_eq!(sent.load(Ordering::SeqCst), 16 * MB);
    assert_eq!(std::fs::metadata(dir.join("full.bin")).unwrap().len(), 16 * MB);

    // Download it again, counting bytes.
    let t = Instant::now();
    let total = ftp.retr("full.bin", |r| {
        let mut buf = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        loop {
            let n = r.read(&mut buf).map_err(suppaftp::FtpError::ConnectionError)?;
            if n == 0 {
                return Ok(total);
            }
            total += n as u64;
        }
    });
    eprintln!("ftp download 16 MB: {total:?} in {:?}", t.elapsed());
    assert_eq!(total.unwrap(), 16 * MB);

    // Cancel mid-upload: the reader fails after 2 MB, put_file returns an error and the control channel
    // stays usable after reconnecting (the data connection is dropped).
    let sent = Arc::new(AtomicU64::new(0));
    let mut body = Metered::new(Pattern::new(512 * MB), Arc::clone(&sent), Arc::new(AtomicBool::new(false)), Some(2 * MB));
    let t = Instant::now();
    let out = ftp.put_file("cancelled.bin", &mut body);
    eprintln!("ftp cancel mid-upload: {:?} after {} bytes in {:?}", out.as_ref().err().map(ToString::to_string), sent.load(Ordering::SeqCst), t.elapsed());
    assert!(out.is_err());
    assert!(sent.load(Ordering::SeqCst) < 16 * MB);

    // Cancel mid-download through the stream API: read 2 MB, then abort the transfer.
    let mut ftp = FtpStream::connect(format!("127.0.0.1:{port}")).expect("reconnect");
    ftp.login("anonymous", "spike@example.test").expect("login");
    let t = Instant::now();
    let mut stream = ftp.retr_as_stream("full.bin").expect("stream");
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    while total < 2 * MB {
        total += stream.read(&mut buf).expect("read") as u64;
    }
    let aborted = ftp.abort(stream);
    eprintln!("ftp cancel mid-download: stopped after {total} bytes, abort -> {aborted:?} in {:?}", t.elapsed());
    assert!(t.elapsed() < Duration::from_secs(3));
    // The control channel still answers after the abort.
    eprintln!("ftp after abort: noop -> {:?}", ftp.noop());
}

#[test]
fn ftps_explicit_tls_with_a_trusted_certificate() {
    let dir = root("tls");
    let rcgen::CertifiedKey { cert, signing_key } = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
    let (cert_path, key_path) = (dir.join("..").join("tls-cert.pem"), dir.join("..").join("tls-key.pem"));
    std::fs::write(&cert_path, cert.pem()).unwrap();
    std::fs::write(&key_path, signing_key.serialize_pem()).unwrap();
    let port = start_ftp(dir.clone(), Some((cert_path, key_path)));

    // Trust exactly the generated certificate (the pinned-certificate case).
    let mut roots = suppaftp::rustls::RootCertStore::empty();
    roots.add(cert.der().clone()).unwrap();
    let provider = Arc::new(suppaftp::rustls::crypto::aws_lc_rs::default_provider());
    let config = suppaftp::rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let ftp = RustlsFtpStream::connect(format!("127.0.0.1:{port}")).expect("connect");
    let mut ftp = ftp.into_secure(RustlsConnector::from(Arc::new(config)), "localhost").expect("AUTH TLS");
    ftp.login("anonymous", "spike@example.test").expect("login");
    let mut body = Metered::new(Pattern::new(4 * MB), Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)), None);
    let n = ftp.put_file("secure.bin", &mut body).expect("put over TLS");
    eprintln!("ftps upload 4 MB over explicit TLS: {n} bytes");
    assert_eq!(n, 4 * MB);

    // A client that does not trust the certificate must fail the TLS upgrade.
    let empty = suppaftp::rustls::ClientConfig::builder_with_provider(Arc::new(suppaftp::rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(suppaftp::rustls::RootCertStore::empty())
        .with_no_client_auth();
    let refused = RustlsFtpStream::connect(format!("127.0.0.1:{port}")).unwrap().into_secure(RustlsConnector::from(Arc::new(empty)), "localhost");
    eprintln!("ftps untrusted certificate: {:?}", refused.as_ref().err().map(ToString::to_string));
    assert!(refused.is_err());
}
