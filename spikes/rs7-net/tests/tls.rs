//! RS7 TLS probes: rustls vs native TLS (Security.framework on macOS), HTTP/1.1 vs HTTP/2, certificate trust,
//! streaming upload/download with cancel over TLS, throughput. The server is hyper + tokio-rustls with ALPN `h2`
//! and `http/1.1` and a throw-away certificate from rcgen.

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use rs7_net::{Metered, Pattern};
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::{ServerConfig, crypto::aws_lc_rs};

const MB: u64 = 1024 * 1024;

struct TlsServer {
    base: String,
    ca_pem: String,
    received: Arc<AtomicU64>,
    // Protocol seen per request, e.g. `HTTP/2.0`.
    versions: Arc<Mutex<Vec<String>>>,
}

fn start_tls_server() -> TlsServer {
    let rcgen::CertifiedKey { cert, signing_key } =
        rcgen::generate_simple_self_signed(vec!["localhost".to_owned(), "127.0.0.1".to_owned()]).expect("cert");
    let ca_pem = cert.pem();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
    let mut config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(vec![cert.der().clone()], key)
        .expect("single cert");
    // Offer HTTP/2 first, HTTP/1.1 as the fallback.
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let received = Arc::new(AtomicU64::new(0));
    let versions = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = std::sync::mpsc::channel();
    let (r, v) = (Arc::clone(&received), Arc::clone(&versions));
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap().port()).unwrap();
            loop {
                let Ok((tcp, _)) = listener.accept().await else { continue };
                let (acceptor, r, v) = (acceptor.clone(), Arc::clone(&r), Arc::clone(&v));
                tokio::spawn(async move {
                    let Ok(tls) = acceptor.accept(tcp).await else { return };
                    let service = service_fn(move |req: Request<Incoming>| {
                        let (r, v) = (Arc::clone(&r), Arc::clone(&v));
                        async move {
                            v.lock().unwrap().push(format!("{:?}", req.version()));
                            let path = req.uri().path().to_owned();
                            let query = req.uri().query().unwrap_or("").to_owned();
                            let mut body = req.into_body();
                            // Count the request body as it streams in.
                            while let Some(Ok(frame)) = body.frame().await {
                                if let Some(data) = frame.data_ref() {
                                    r.fetch_add(data.len() as u64, Ordering::SeqCst);
                                }
                            }
                            let reply = if path == "/down" {
                                let mb: usize = query.trim_start_matches("mb=").parse().unwrap_or(1);
                                Bytes::from(vec![0xABu8; mb << 20])
                            } else {
                                Bytes::from_static(b"hello")
                            };
                            Ok::<_, std::convert::Infallible>(Response::new(Full::new(reply)))
                        }
                    });
                    let _ = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())
                        .serve_connection(TokioIo::new(tls), service)
                        .await;
                });
            }
        });
    });
    let port = rx.recv().unwrap();
    TlsServer { base: format!("https://localhost:{port}"), ca_pem, received, versions }
}

fn metered(len: u64, cancel_after: Option<u64>) -> (Metered<Pattern>, Arc<AtomicU64>) {
    let sent = Arc::new(AtomicU64::new(0));
    (Metered::new(Pattern::new(len), Arc::clone(&sent), Arc::new(AtomicBool::new(false)), cancel_after), sent)
}

/// One client flavour: its name and how to build it with an optional trusted CA.
#[derive(Clone, Copy, Debug)]
enum Flavour {
    UreqRustls,
    UreqNative,
    ReqwestRustls,
    ReqwestNative,
}

const ALL: [Flavour; 4] = [Flavour::UreqRustls, Flavour::UreqNative, Flavour::ReqwestRustls, Flavour::ReqwestNative];

fn ureq_agent(native: bool, ca_pem: Option<&str>) -> ureq::Agent {
    use ureq::tls::{Certificate, RootCerts, TlsConfig, TlsProvider};
    let mut tls = TlsConfig::builder().provider(if native { TlsProvider::NativeTls } else { TlsProvider::Rustls });
    if let Some(pem) = ca_pem {
        let cert = Certificate::from_pem(pem.as_bytes()).expect("pem");
        tls = tls.root_certs(RootCerts::new_with_certs(&[cert]));
    }
    ureq::Agent::config_builder().tls_config(tls.build()).build().into()
}

fn reqwest_client(native: bool, ca_pem: Option<&str>) -> reqwest::blocking::Client {
    let mut b = reqwest::blocking::Client::builder().no_proxy();
    b = if native { b.tls_backend_native() } else { b.tls_backend_rustls() };
    if let Some(pem) = ca_pem {
        b = b.add_root_certificate(reqwest::Certificate::from_pem(pem.as_bytes()).expect("pem"));
    }
    b.build().expect("client")
}

/// GET `url`; Ok(body) or Err(text).
fn get(flavour: Flavour, url: &str, ca: Option<&str>) -> Result<String, String> {
    match flavour {
        Flavour::UreqRustls | Flavour::UreqNative => {
            let agent = ureq_agent(matches!(flavour, Flavour::UreqNative), ca);
            agent.get(url).call().map_err(|e| e.to_string())?.body_mut().read_to_string().map_err(|e| e.to_string())
        }
        Flavour::ReqwestRustls | Flavour::ReqwestNative => {
            let client = reqwest_client(matches!(flavour, Flavour::ReqwestNative), ca);
            client.get(url).send().and_then(|r| r.text()).map_err(|e| e.to_string())
        }
    }
}

/// POST a streamed body; Ok(status) or Err(text).
fn upload(flavour: Flavour, url: &str, ca: &str, body: Metered<Pattern>) -> Result<u16, String> {
    match flavour {
        Flavour::UreqRustls | Flavour::UreqNative => {
            let agent = ureq_agent(matches!(flavour, Flavour::UreqNative), Some(ca));
            let mut body = body;
            agent.post(url).send(ureq::SendBody::from_reader(&mut body)).map(|r| r.status().as_u16()).map_err(|e| e.to_string())
        }
        Flavour::ReqwestRustls | Flavour::ReqwestNative => {
            let client = reqwest_client(matches!(flavour, Flavour::ReqwestNative), Some(ca));
            client.post(url).body(reqwest::blocking::Body::new(body)).send().map(|r| r.status().as_u16()).map_err(|e| e.to_string())
        }
    }
}

/// Streams a download; `stop(total)` abandons it. Ok(total) when finished, Err("cancelled ..") when stopped.
fn download(flavour: Flavour, url: &str, ca: &str, mut stop: impl FnMut(u64) -> bool) -> Result<u64, String> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    macro_rules! pump {
        ($reader:expr) => {
            loop {
                match $reader.read(&mut buf) {
                    Ok(0) => return Ok(total),
                    Ok(n) => total += n as u64,
                    Err(e) => return Err(e.to_string()),
                }
                if stop(total) {
                    return Err(format!("cancelled after {total}"));
                }
            }
        };
    }
    match flavour {
        Flavour::UreqRustls | Flavour::UreqNative => {
            let agent = ureq_agent(matches!(flavour, Flavour::UreqNative), Some(ca));
            let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
            let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
            pump!(reader)
        }
        Flavour::ReqwestRustls | Flavour::ReqwestNative => {
            let client = reqwest_client(matches!(flavour, Flavour::ReqwestNative), Some(ca));
            let mut response = client.get(url).send().map_err(|e| e.to_string())?;
            pump!(response)
        }
    }
}

#[test]
fn trusted_certificate_connects_and_unknown_one_is_refused() {
    let server = start_tls_server();
    for flavour in ALL {
        let ok = get(flavour, &format!("{}/hello", server.base), Some(&server.ca_pem));
        // Without the CA the self-signed certificate must be rejected.
        let refused = get(flavour, &format!("{}/hello", server.base), None);
        eprintln!("{flavour:?}: trusted -> {ok:?}; untrusted -> {:?}", refused.as_ref().err().map(|e| e.chars().take(90).collect::<String>()));
        assert_eq!(ok.as_deref(), Ok("hello"), "{flavour:?}");
        assert!(refused.is_err(), "{flavour:?} accepted an untrusted certificate");
    }
}

#[test]
fn negotiated_http_version_per_client() {
    let server = start_tls_server();
    for flavour in ALL {
        server.versions.lock().unwrap().clear();
        get(flavour, &format!("{}/hello", server.base), Some(&server.ca_pem)).expect("get");
        let seen = server.versions.lock().unwrap().clone();
        eprintln!("{flavour:?}: server saw {seen:?}");
        match flavour {
            // ureq 3 speaks HTTP/1.1 only.
            Flavour::UreqRustls | Flavour::UreqNative => assert_eq!(seen, ["HTTP/1.1"]),
            Flavour::ReqwestRustls | Flavour::ReqwestNative => assert_eq!(seen, ["HTTP/2.0"]),
        }
    }
}

#[test]
fn upload_progress_and_cancel_over_tls() {
    let server = start_tls_server();
    for flavour in ALL {
        // Complete 8 MB upload: progress and the server agree.
        server.received.store(0, Ordering::SeqCst);
        let (body, sent) = metered(8 * MB, None);
        let status = upload(flavour, &format!("{}/up", server.base), &server.ca_pem, body);
        assert_eq!(status, Ok(200), "{flavour:?}");
        assert_eq!(sent.load(Ordering::SeqCst), 8 * MB);
        assert_eq!(server.received.load(Ordering::SeqCst), 8 * MB);

        // Cancel after 2 MB of a 512 MB body.
        server.received.store(0, Ordering::SeqCst);
        let (body, sent) = metered(512 * MB, Some(2 * MB));
        let started = Instant::now();
        let out = upload(flavour, &format!("{}/up", server.base), &server.ca_pem, body);
        let took = started.elapsed();
        std::thread::sleep(Duration::from_millis(200));
        eprintln!(
            "{flavour:?}: cancel mid-upload -> {:?}; client read {} bytes, server got {} bytes, {took:?}",
            out.as_ref().err().map(|e| e.chars().take(60).collect::<String>()),
            sent.load(Ordering::SeqCst),
            server.received.load(Ordering::SeqCst)
        );
        assert!(out.is_err(), "{flavour:?}");
        assert!(sent.load(Ordering::SeqCst) < 32 * MB, "{flavour:?} kept sending");
        assert!(took < Duration::from_secs(3));
    }
}

#[test]
fn cancel_mid_download_over_tls() {
    let server = start_tls_server();
    for flavour in ALL {
        let started = Instant::now();
        let out = download(flavour, &format!("{}/down?mb=256", server.base), &server.ca_pem, |t| t >= 2 * MB);
        let took = started.elapsed();
        eprintln!("{flavour:?}: cancel mid-download -> {out:?} in {took:?}");
        assert!(matches!(out, Err(ref m) if m.starts_with("cancelled")), "{flavour:?}: {out:?}");
        assert!(took < Duration::from_secs(3));
    }
}

#[test]
fn tls_throughput_64_mb() {
    let server = start_tls_server();
    for flavour in ALL {
        let (body, _) = metered(64 * MB, None);
        let t = Instant::now();
        upload(flavour, &format!("{}/up", server.base), &server.ca_pem, body).expect("upload");
        let up = t.elapsed();
        let t = Instant::now();
        let total = download(flavour, &format!("{}/down?mb=64", server.base), &server.ca_pem, |_| false).expect("download");
        let down = t.elapsed();
        eprintln!("{flavour:?}: 64 MB upload {up:?}, download {down:?} ({total} bytes)");
    }
}
