//! RS7 probes that need no TLS: SOCKS5 proxy (with and without credentials, local vs remote name resolution),
//! the OAuth loopback receiver and SMTP against an in-process server.

use rs7_net::loopback::{Callback, Receiver};
use rs7_net::socks;
use rs7_net::{Outcome, start_server, with_reqwest, with_ureq};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn addr_of(base: &str) -> SocketAddr {
    base.trim_start_matches("http://").parse().expect("addr")
}

#[test]
fn socks5_by_ip_reaches_the_server_ureq_and_reqwest() {
    let server = start_server();
    let proxy = socks::start(None, addr_of(&server.base));
    let url = format!("{}/hello", server.base);
    let via = format!("socks5://{}", proxy.addr);
    assert_eq!(with_ureq::get(&url, Some(Duration::from_secs(3)), Some(&via)), Outcome::Done(200, "hello".into()));
    assert_eq!(with_reqwest::get(&url, Some(Duration::from_secs(3)), Some(&via)), Outcome::Done(200, "hello".into()));
    // Both clients asked the proxy for the IP target.
    let targets = proxy.seen.targets.lock().unwrap().clone();
    assert_eq!(targets.len(), 2, "{targets:?}");
    assert!(targets.iter().all(|t| t.starts_with("ip:127.0.0.1:")), "{targets:?}");
}

#[test]
fn socks5_name_resolution_local_or_remote() {
    let server = start_server();
    let proxy = socks::start(None, addr_of(&server.base));
    let url = "http://example.invalid/hello";
    // `socks5://` and `socks5h://` differ in who resolves the host name.
    for scheme in ["socks5", "socks5h"] {
        let via = format!("{scheme}://{}", proxy.addr);
        proxy.seen.targets.lock().unwrap().clear();
        let u = with_ureq::get(url, Some(Duration::from_secs(3)), Some(&via));
        let ut = proxy.seen.targets.lock().unwrap().clone();
        proxy.seen.targets.lock().unwrap().clear();
        let r = with_reqwest::get(url, Some(Duration::from_secs(3)), Some(&via));
        let rt = proxy.seen.targets.lock().unwrap().clone();
        eprintln!("{scheme}: ureq {u:?} proxy saw {ut:?}; reqwest {r:?} proxy saw {rt:?}");
    }
    // Remote resolution works for both when the scheme says so (the name reaches the proxy, never the local DNS).
    let via = format!("socks5h://{}", proxy.addr);
    assert_eq!(with_reqwest::get(url, Some(Duration::from_secs(3)), Some(&via)), Outcome::Done(200, "hello".into()));
    assert_eq!(with_ureq::get(url, Some(Duration::from_secs(3)), Some(&via)), Outcome::Done(200, "hello".into()));
}

#[test]
fn socks5_credentials_are_sent_and_checked() {
    let server = start_server();
    let proxy = socks::start(Some(("alice", "s3cret")), addr_of(&server.base));
    let url = format!("{}/hello", server.base);
    let ok = format!("socks5://alice:s3cret@{}", proxy.addr);
    assert_eq!(with_ureq::get(&url, Some(Duration::from_secs(3)), Some(&ok)), Outcome::Done(200, "hello".into()));
    assert_eq!(with_reqwest::get(&url, Some(Duration::from_secs(3)), Some(&ok)), Outcome::Done(200, "hello".into()));
    let bad = format!("socks5://alice:wrong@{}", proxy.addr);
    assert!(matches!(with_ureq::get(&url, Some(Duration::from_secs(3)), Some(&bad)), Outcome::Failed(_)));
    assert!(matches!(with_reqwest::get(&url, Some(Duration::from_secs(3)), Some(&bad)), Outcome::Failed(_)));
    let creds = proxy.seen.credentials.lock().unwrap().clone();
    assert_eq!(creds.len(), 4, "{creds:?}");
}

#[test]
fn socks5_cancel_mid_download_through_the_proxy() {
    let server = start_server();
    let proxy = socks::start(None, addr_of(&server.base));
    let url = format!("{}/download?mb=512", server.base);
    // The proxy applies to the shared helpers only for `get`; cancel is a body-reader property, so run it via an
    // agent that uses the proxy.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(ureq::Proxy::new(&format!("socks5://{}", proxy.addr)).ok())
        .build()
        .into();
    let started = Instant::now();
    let mut response = agent.get(&url).call().expect("call");
    let mut reader = response.body_mut().as_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    while total < 2 * 1024 * 1024 {
        total += reader.read(&mut buf).expect("read") as u64;
    }
    drop(reader);
    drop(response);
    eprintln!("socks cancel mid-download: stopped after {total} bytes in {:?}", started.elapsed());
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn oauth_loopback_receives_the_code() {
    let receiver = Receiver::bind();
    let redirect = receiver.redirect_uri.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    // The "browser": a favicon request, a callback with the wrong state, then the real redirect.
    let browser = std::thread::spawn(move || {
        let base = redirect.trim_end_matches("/callback").to_owned();
        let _ = with_ureq::get(&format!("{base}/favicon.ico"), Some(Duration::from_secs(2)), None);
        let _ = with_ureq::get(&format!("{base}/callback?code=evil&state=other"), Some(Duration::from_secs(2)), None);
        with_ureq::get(&format!("{base}/callback?code=a%2Fb+c&state=xyz"), Some(Duration::from_secs(2)), None)
    });
    let got = receiver.wait("xyz", Duration::from_secs(5), &cancel);
    assert_eq!(got, Callback::Code("a/b c".into()));
    assert!(matches!(browser.join().unwrap(), Outcome::Done(200, _)));
}

#[test]
fn oauth_loopback_denied_cancelled_and_timeout() {
    // The provider refuses.
    let receiver = Receiver::bind();
    let redirect = receiver.redirect_uri.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    std::thread::spawn(move || with_ureq::get(&format!("{redirect}?error=access_denied&state=s1"), Some(Duration::from_secs(2)), None));
    assert_eq!(receiver.wait("s1", Duration::from_secs(5), &cancel), Callback::Denied("access_denied".into()));

    // The user presses Cancel after 200 ms: honoured within one poll slice.
    let receiver = Receiver::bind();
    let flag = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::SeqCst);
    });
    let started = Instant::now();
    assert_eq!(receiver.wait("s2", Duration::from_secs(5), &cancel), Callback::Cancelled);
    let took = started.elapsed();
    eprintln!("oauth cancel honoured after {took:?}");
    assert!(took < Duration::from_millis(400));

    // Nothing arrives: the deadline ends the wait.
    cancel.store(false, Ordering::SeqCst);
    let receiver = Receiver::bind();
    let started = Instant::now();
    assert_eq!(receiver.wait("s3", Duration::from_millis(300), &cancel), Callback::TimedOut);
    assert!(started.elapsed() < Duration::from_millis(600));
}

/// An SMTP server that accepts one message and records what DATA carried.
fn smtp_server(greet: bool) -> (u16, Arc<Mutex<Vec<String>>>, Arc<Mutex<Vec<u8>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let commands = Arc::new(Mutex::new(Vec::new()));
    let data = Arc::new(Mutex::new(Vec::new()));
    let (c, d) = (Arc::clone(&commands), Arc::clone(&data));
    std::thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else { return };
        // A server that never greets stands for a hung host.
        if !greet {
            std::thread::sleep(Duration::from_secs(5));
            return;
        }
        let mut out = stream.try_clone().unwrap();
        let mut input = BufReader::new(stream);
        let _ = out.write_all(b"220 localhost ESMTP spike\r\n");
        let mut line = String::new();
        loop {
            line.clear();
            if input.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            c.lock().unwrap().push(line.trim_end().to_owned());
            let verb = line.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
            match verb.as_str() {
                "EHLO" => {
                    let _ = out.write_all(b"250-localhost\r\n250 8BITMIME\r\n");
                }
                "DATA" => {
                    let _ = out.write_all(b"354 go\r\n");
                    // Message ends at a line holding only a dot.
                    let mut body = Vec::new();
                    loop {
                        let mut l = Vec::new();
                        if input.read_until(b'\n', &mut l).unwrap_or(0) == 0 {
                            break;
                        }
                        if l == b".\r\n" {
                            break;
                        }
                        body.extend_from_slice(&l);
                    }
                    *d.lock().unwrap() = body;
                    let _ = out.write_all(b"250 queued\r\n");
                }
                "QUIT" => {
                    let _ = out.write_all(b"221 bye\r\n");
                    break;
                }
                _ => {
                    let _ = out.write_all(b"250 ok\r\n");
                }
            }
        }
    });
    (port, commands, data)
}

fn message(attachment: Vec<u8>) -> lettre::Message {
    use lettre::message::{Attachment, MultiPart, SinglePart, header::ContentType};
    lettre::Message::builder()
        .from("ShareX <a@example.test>".parse().unwrap())
        .to("b@example.test".parse().unwrap())
        .subject("Capture")
        .multipart(
            MultiPart::mixed()
                .singlepart(SinglePart::plain("see attachment".to_owned()))
                .singlepart(Attachment::new("shot.bin".to_owned()).body(attachment, ContentType::parse("application/octet-stream").unwrap())),
        )
        .unwrap()
}

#[test]
fn smtp_sends_a_message_with_an_attachment() {
    use lettre::Transport;
    let (port, commands, data) = smtp_server(true);
    let mailer = lettre::SmtpTransport::builder_dangerous("127.0.0.1").port(port).timeout(Some(Duration::from_secs(5))).build();
    let started = Instant::now();
    let result = mailer.send(&message(vec![7u8; 1024 * 1024]));
    eprintln!("smtp 1 MB attachment: {result:?} in {:?}", started.elapsed());
    assert!(result.is_ok(), "{result:?}");
    let text = String::from_utf8_lossy(&data.lock().unwrap()).into_owned();
    assert!(text.contains("Subject: Capture"));
    assert!(text.contains("filename=\"shot.bin\""));
    // 1 MB as base64 with 76-column lines is about 1.4 MB.
    assert!(text.len() > 1_300_000, "{}", text.len());
    let cmds = commands.lock().unwrap().join("|");
    assert!(cmds.contains("MAIL FROM:<a@example.test>") && cmds.contains("RCPT TO:<b@example.test>"), "{cmds}");
}

#[test]
fn smtp_timeout_fires_on_a_silent_server() {
    use lettre::Transport;
    let (port, _, _) = smtp_server(false);
    let mailer = lettre::SmtpTransport::builder_dangerous("127.0.0.1").port(port).timeout(Some(Duration::from_millis(400))).build();
    let started = Instant::now();
    let result = mailer.send(&message(vec![1u8; 10]));
    eprintln!("smtp silent server: {:?} after {:?}", result.as_ref().err().map(ToString::to_string), started.elapsed());
    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(2));
}
