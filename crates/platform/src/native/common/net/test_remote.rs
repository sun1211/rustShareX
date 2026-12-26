//! Real local servers for the FTP, SFTP and SMTP tests: `libunftp` over a folder, OpenSSH `sshd` on a high port and an
//! SMTP sink. The clients under test talk to them over real loopback sockets; nothing is mocked.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// User name every test server accepts.
pub(super) const USER: &str = "alice";
/// Password every test server accepts.
pub(super) const PASSWORD: &str = "secret";

/// A fresh empty folder under the workspace `target` dir (never the system temp dir).
pub(super) fn root(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("net-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// A free loopback port (the window between release and bind is accepted in tests).
pub(super) fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Waits until `port` accepts connections.
fn wait_for(port: u16, what: &str) {
    // Poll up to 10 s
    for _ in 0..200 {
        // The port answered: the server is up
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{what} did not start");
}

/// A self-signed certificate for 127.0.0.1 as DER and PEM.
pub(super) struct Cert {
    /// Certificate, DER.
    pub der: Vec<u8>,
    /// Certificate, PEM.
    pub cert_pem: String,
    /// Private key, PEM.
    pub key_pem: String,
    /// Private key, DER.
    pub key_der: Vec<u8>,
}

/// Makes a throw-away certificate.
pub(super) fn cert() -> Cert {
    let certified = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).unwrap();
    Cert {
        der: certified.cert.der().to_vec(),
        cert_pem: certified.cert.pem(),
        key_pem: certified.signing_key.serialize_pem(),
        key_der: certified.signing_key.serialize_der(),
    }
}

/// A rustls server configuration for `cert`, pinned to the ring provider.
pub(super) fn tls_config(cert: &Cert) -> Arc<rustls::ServerConfig> {
    let key = rustls::pki_types::PrivateKeyDer::try_from(cert.key_der.clone()).unwrap();
    let config =
        rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![rustls::pki_types::CertificateDer::from(cert.der.clone())],
                key,
            )
            .unwrap();
    Arc::new(config)
}

/// Accepts only `alice` / `secret`.
#[derive(Debug)]
struct Password;

#[async_trait::async_trait]
impl unftp_core::auth::Authenticator for Password {
    async fn authenticate(
        &self,
        username: &str,
        creds: &unftp_core::auth::Credentials,
    ) -> Result<unftp_core::auth::Principal, unftp_core::auth::AuthenticationError> {
        // Both the name and the password must match
        if username == USER && creds.password.as_deref() == Some(PASSWORD) {
            Ok(unftp_core::auth::Principal {
                username: username.to_owned(),
            })
        } else {
            Err(unftp_core::auth::AuthenticationError::BadPassword)
        }
    }
}

/// A running `libunftp` server.
pub(super) struct Ftp {
    /// Control port.
    pub port: u16,
    /// The folder the server serves.
    pub dir: PathBuf,
}

/// Starts `libunftp` over `dir`; `tls` = `(cert pem, key pem)` files turn explicit FTPS on.
pub(super) fn start_ftp(name: &str, tls: Option<&Cert>) -> Ftp {
    let dir = root(name);
    let port = free_port();
    // The server wants certificate and key as files
    let files = tls.map(|c| {
        let cert_path = dir.join("..").join(format!("{name}.cert.pem"));
        let key_path = dir.join("..").join(format!("{name}.key.pem"));
        std::fs::write(&cert_path, &c.cert_pem).unwrap();
        std::fs::write(&key_path, &c.key_pem).unwrap();
        (cert_path, key_path)
    });
    let served = dir.clone();
    // The server runs on its own thread with its own runtime so the test stays synchronous
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let backend = served.clone();
            let mut builder = libunftp::ServerBuilder::new(Box::new(move || {
                unftp_sbe_fs::Filesystem::new(backend.clone()).unwrap()
            }))
            .authenticator(Arc::new(Password))
            // Passive data connections use a high fixed range
            .passive_ports(40000..=49999);
            // Explicit FTPS only when certificate files were written
            if let Some((cert_path, key_path)) = files {
                builder = builder.ftps(cert_path, key_path);
            }
            let server = builder.build().unwrap();
            let _ = server.listen(format!("127.0.0.1:{port}")).await;
        });
    });
    wait_for(port, "ftp server");
    Ftp { port, dir }
}

/// A running OpenSSH `sshd`.
pub(super) struct Sshd {
    child: Child,
    /// Port.
    pub port: u16,
    /// Folder with the keys and the served files.
    pub dir: PathBuf,
}

impl Drop for Sshd {
    fn drop(&mut self) {
        // Stop the daemon with the test
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Sshd {
    /// Path of the client private key that `sshd` accepts.
    pub fn client_key(&self) -> String {
        self.dir.join("client_key").display().to_string()
    }

    /// Path of a private key `sshd` does not know.
    pub fn stranger_key(&self) -> String {
        self.dir.join("stranger_key").display().to_string()
    }
}

/// Runs `ssh-keygen` for an unencrypted ed25519 key (or one with `passphrase`).
fn keygen(file: &Path, passphrase: &str) {
    let status = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", passphrase, "-f"])
        .arg(file)
        .status()
        .unwrap();
    assert!(status.success());
}

/// Starts `sshd` on a free port with key login for the current user and the OpenSSH `sftp-server`.
pub(super) fn start_sshd(name: &str) -> Sshd {
    let dir = root(name);
    // Four keys: the host key, the accepted client key, an unknown one and a passphrase-protected one
    keygen(&dir.join("host_key"), "");
    keygen(&dir.join("client_key"), "");
    keygen(&dir.join("stranger_key"), "");
    keygen(&dir.join("locked_key"), "pw123");
    std::fs::copy(dir.join("client_key.pub"), dir.join("authorized_keys")).unwrap();
    // The locked key is accepted as well, so the passphrase path can be tested
    let mut keys = std::fs::read_to_string(dir.join("authorized_keys")).unwrap();
    keys.push_str(&std::fs::read_to_string(dir.join("locked_key.pub")).unwrap());
    std::fs::write(dir.join("authorized_keys"), keys).unwrap();
    let port = free_port();
    // Key-only login, no PAM, and the OpenSSH sftp subsystem
    // Debian and Ubuntu keep the server program elsewhere
    let sftp_server = if cfg!(target_os = "linux") {
        "/usr/lib/openssh/sftp-server"
    } else {
        "/usr/libexec/sftp-server"
    };
    let config = format!(
        "Port {port}\nListenAddress 127.0.0.1\nHostKey {d}/host_key\nPidFile {d}/sshd.pid\n\
         AuthorizedKeysFile {d}/authorized_keys\nUsePAM no\nPasswordAuthentication no\n\
         PubkeyAuthentication yes\nStrictModes no\nLogLevel ERROR\nSubsystem sftp {sftp_server}\n",
        d = dir.display()
    );
    std::fs::write(dir.join("sshd_config"), config).unwrap();
    let child = Command::new("/usr/sbin/sshd")
        .args(["-D", "-e", "-f"])
        .arg(dir.join("sshd_config"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("sshd");
    let server = Sshd { child, port, dir };
    wait_for(port, "sshd");
    server
}

/// How the SMTP sink treats the connection.
#[derive(Clone, Default)]
pub(super) struct SmtpOptions {
    /// Never greet (a hung host).
    pub silent: bool,
    /// Demand `AUTH PLAIN` with alice / secret before MAIL.
    pub auth: bool,
    /// TLS configuration: with `implicit` the handshake comes first, otherwise STARTTLS is offered.
    pub tls: Option<Arc<rustls::ServerConfig>>,
    /// TLS from the first byte.
    pub implicit: bool,
}

/// What the sink received.
#[derive(Default)]
pub(super) struct SmtpSeen {
    /// Command lines in order (the AUTH argument is not kept).
    pub commands: Mutex<Vec<String>>,
    /// The DATA payload of every accepted message.
    pub messages: Mutex<Vec<Vec<u8>>>,
}

/// A running SMTP sink.
pub(super) struct Smtp {
    /// Port.
    pub port: u16,
    /// Received lines and messages.
    pub seen: Arc<SmtpSeen>,
}

/// Base64 of `\0alice\0secret`, the AUTH PLAIN argument of the right login.
const AUTH_PLAIN: &str = "AGFsaWNlAHNlY3JldA==";

/// Starts the sink; each connection is served on its own thread.
pub(super) fn start_smtp(options: SmtpOptions) -> Smtp {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(SmtpSeen::default());
    let shared = Arc::clone(&seen);
    std::thread::spawn(move || {
        // One thread per connection
        for stream in listener.incoming().flatten() {
            let options = options.clone();
            let seen = Arc::clone(&shared);
            std::thread::spawn(move || serve_smtp(stream, &options, &seen));
        }
    });
    Smtp { port, seen }
}

/// Entry of one connection: handshake first for implicit TLS, then the dialogue (and STARTTLS upgrade).
fn serve_smtp(stream: TcpStream, options: &SmtpOptions, seen: &SmtpSeen) {
    // A hung host accepts the connection and says nothing
    if options.silent {
        std::thread::sleep(Duration::from_secs(8));
        return;
    }
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    // TLS mode decides whether the dialogue starts inside a tunnel
    match (&options.tls, options.implicit) {
        // Implicit TLS: the whole conversation is inside the tunnel
        (Some(config), true) => {
            // A broken TLS setup ends this connection
            let Ok(connection) = rustls::ServerConnection::new(Arc::clone(config)) else {
                // Nothing can be served without a connection state
                return;
            };
            let tls = rustls::StreamOwned::new(connection, stream);
            let _ = dialogue(BufReader::new(tls), options, seen, true);
        }
        // Plain or STARTTLS: upgrade in the middle when the client asks
        _ => {
            // No STARTTLS requested (or the client left): the conversation is over
            let Some(stream) = dialogue(BufReader::new(stream), options, seen, true) else {
                // Stop serving this connection
                return;
            };
            // Without a TLS config the upgrade cannot happen
            let Some(config) = &options.tls else { return };
            // A broken TLS setup ends this connection
            let Ok(connection) = rustls::ServerConnection::new(Arc::clone(config)) else {
                // Nothing can be served without a connection state
                return;
            };
            let tls = rustls::StreamOwned::new(connection, stream);
            // After the upgrade the client starts over with EHLO and there is no greeting
            let _ = dialogue(BufReader::new(tls), options, seen, false);
        }
    }
}

/// Runs the SMTP dialogue on `io`; returns the raw stream when the client asked for STARTTLS.
fn dialogue<S: Read + Write>(
    mut io: BufReader<S>,
    options: &SmtpOptions,
    seen: &SmtpSeen,
    greet: bool,
) -> Option<S> {
    let say = |io: &mut BufReader<S>, text: &str| {
        let _ = io.get_mut().write_all(text.as_bytes());
        let _ = io.get_mut().flush();
    };
    // The greeting is skipped after a STARTTLS upgrade
    if greet {
        say(&mut io, "220 localhost ESMTP sink\r\n");
    }
    let mut authed = !options.auth;
    let mut line = String::new();
    // One command per line until QUIT or the client leaves
    loop {
        line.clear();
        // A closed or timed out connection ends the dialogue
        if io.read_line(&mut line).unwrap_or(0) == 0 {
            return None;
        }
        let text = line.trim_end().to_owned();
        let verb = text.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
        // Secrets stay out of the record
        let kept = if verb == "AUTH" {
            "AUTH".to_owned()
        } else {
            text.clone()
        };
        seen.commands.lock().unwrap().push(kept);
        // Dispatch on the SMTP verb
        match verb.as_str() {
            "EHLO" => {
                let mut reply = String::from("250-localhost\r\n");
                // STARTTLS is only offered while the tunnel is not up
                if options.tls.is_some() && !options.implicit && greet {
                    reply.push_str("250-STARTTLS\r\n");
                }
                // AUTH is advertised only when the sink requires it
                if options.auth {
                    reply.push_str("250-AUTH PLAIN\r\n");
                }
                reply.push_str("250 8BITMIME\r\n");
                say(&mut io, &reply);
            }
            "STARTTLS" => {
                say(&mut io, "220 go ahead\r\n");
                // Hand the raw stream back so the caller can start the handshake
                return Some(io.into_inner());
            }
            "AUTH" => {
                // Accept only AUTH PLAIN with the right argument
                if text.ends_with(AUTH_PLAIN) {
                    authed = true;
                    say(&mut io, "235 ok\r\n");
                } else {
                    say(&mut io, "535 5.7.8 bad credentials\r\n");
                }
            }
            "MAIL" | "RCPT" if !authed => say(&mut io, "530 5.7.0 authentication required\r\n"),
            "DATA" => {
                say(&mut io, "354 go\r\n");
                let mut body = Vec::new();
                // The message ends at a line holding only a dot
                loop {
                    let mut l = Vec::new();
                    // EOF mid-message: the client left
                    if io.read_until(b'\n', &mut l).unwrap_or(0) == 0 {
                        // Drop the incomplete message
                        return None;
                    }
                    // The terminator line is not part of the body
                    if l == b".\r\n" {
                        break;
                    }
                    body.extend_from_slice(&l);
                }
                seen.messages.lock().unwrap().push(body);
                say(&mut io, "250 queued\r\n");
            }
            "QUIT" => {
                say(&mut io, "221 bye\r\n");
                // QUIT ends the dialogue
                return None;
            }
            _ => say(&mut io, "250 ok\r\n"),
        }
    }
}

/// A TCP listener that accepts and never answers: stands for a hung server of any protocol.
pub(super) fn silent_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        // Keep every connection open and mute
        for stream in listener.incoming().flatten() {
            held.push(stream);
        }
    });
    port
}
