//! RS7 SFTP probes: `russh` + `russh-sftp` against a real OpenSSH `sshd` started on a high port for the test
//! (macOS `/usr/sbin/sshd`, unprivileged, key authentication). Covers upload with progress, download, cancel
//! mid-upload and mid-download, and the TOFU host-key pin (first use, match, mismatch).

use russh::client::{self, Handler};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh_sftp::client::SftpSession;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MB: u64 = 1024 * 1024;

struct Sshd {
    child: Child,
    port: u16,
    dir: PathBuf,
}

impl Drop for Sshd {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_sshd(name: &str) -> Sshd {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("sftp").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let keygen = |file: &str| {
        let status = Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(dir.join(file)).status().unwrap();
        assert!(status.success());
    };
    keygen("host_key");
    keygen("client_key");
    std::fs::copy(dir.join("client_key.pub"), dir.join("authorized_keys")).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = format!(
        "Port {port}\nListenAddress 127.0.0.1\nHostKey {d}/host_key\nPidFile {d}/sshd.pid\nAuthorizedKeysFile {d}/authorized_keys\n\
         UsePAM no\nPasswordAuthentication no\nPubkeyAuthentication yes\nStrictModes no\nLogLevel ERROR\n\
         Subsystem sftp /usr/libexec/sftp-server\n",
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
    // Wait until the port accepts.
    for _ in 0..100 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Sshd { child, port, dir };
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("sshd did not start");
}

/// TOFU handler: `pinned = None` accepts and records the fingerprint (first use); `Some(fp)` accepts only that key.
struct Tofu {
    pinned: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
}

impl Handler for Tofu {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else { return Ok(false) };
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        *self.seen.lock().unwrap() = Some(fingerprint.clone());
        Ok(self.pinned.as_ref().is_none_or(|p| *p == fingerprint))
    }
}

async fn connect(sshd: &Sshd, pinned: Option<String>) -> Result<(client::Handle<Tofu>, Arc<Mutex<Option<String>>>), String> {
    let seen = Arc::new(Mutex::new(None));
    let config = Arc::new(client::Config::default());
    let mut handle = client::connect(config, ("127.0.0.1", sshd.port), Tofu { pinned, seen: Arc::clone(&seen) }).await.map_err(|e| e.to_string())?;
    let key = russh::keys::load_secret_key(sshd.dir.join("client_key"), None).map_err(|e| e.to_string())?;
    let auth = handle
        .authenticate_publickey(whoami(), PrivateKeyWithHashAlg::new(Arc::new(key), Some(HashAlg::Sha256)))
        .await
        .map_err(|e| e.to_string())?;
    if !auth.success() {
        return Err("authentication refused".into());
    }
    Ok((handle, seen))
}

fn whoami() -> String {
    std::env::var("USER").expect("USER")
}

async fn sftp(handle: &client::Handle<Tofu>) -> SftpSession {
    let channel = handle.channel_open_session().await.expect("channel");
    channel.request_subsystem(true, "sftp").await.expect("subsystem");
    SftpSession::new(channel.into_stream()).await.expect("sftp")
}

fn remote(sshd: &Sshd, name: &str) -> String {
    Path::new(&sshd.dir).join(name).display().to_string()
}

#[test]
fn sftp_upload_download_cancel_and_tofu() {
    let sshd = start_sshd("a");
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        // TOFU, first use: no pin, the fingerprint is handed to the caller to store.
        let (handle, seen) = connect(&sshd, None).await.expect("first connect");
        let fingerprint = seen.lock().unwrap().clone().expect("fingerprint");
        eprintln!("sftp tofu first use: recorded {fingerprint}");
        let session = sftp(&handle).await;

        // Upload 16 MB in 64 KB writes with a progress counter.
        let progress = Arc::new(AtomicU64::new(0));
        let t = Instant::now();
        let mut file = session.create(remote(&sshd, "full.bin")).await.expect("create");
        let chunk = vec![0xABu8; 64 * 1024];
        while progress.load(Ordering::SeqCst) < 16 * MB {
            file.write_all(&chunk).await.expect("write");
            progress.fetch_add(chunk.len() as u64, Ordering::SeqCst);
        }
        file.shutdown().await.expect("close");
        eprintln!("sftp upload 16 MB: {} bytes in {:?}", progress.load(Ordering::SeqCst), t.elapsed());
        assert_eq!(std::fs::metadata(sshd.dir.join("full.bin")).unwrap().len(), 16 * MB);

        // Download it back.
        let t = Instant::now();
        let mut file = session.open(remote(&sshd, "full.bin")).await.expect("open");
        let mut total = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = file.read(&mut buf).await.expect("read");
            if n == 0 {
                break;
            }
            total += n as u64;
        }
        eprintln!("sftp download 16 MB: {total} bytes in {:?}", t.elapsed());
        assert_eq!(total, 16 * MB);

        // Cancel mid-upload: stop after 2 MB (a 512 MB source), close the channel, time the stop.
        let cancel = AtomicBool::new(false);
        let mut sent = 0u64;
        let mut file = session.create(remote(&sshd, "cancelled.bin")).await.expect("create");
        let t = Instant::now();
        while sent < 512 * MB {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            file.write_all(&chunk).await.expect("write");
            sent += chunk.len() as u64;
            if sent >= 2 * MB {
                cancel.store(true, Ordering::SeqCst);
            }
        }
        // Dropping the open file and the session ends the transfer; the server keeps only what arrived.
        drop(file);
        drop(session);
        let _ = handle.disconnect(russh::Disconnect::ByApplication, "cancelled", "en").await;
        let took = t.elapsed();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let on_disk = std::fs::metadata(sshd.dir.join("cancelled.bin")).map(|m| m.len()).unwrap_or(0);
        eprintln!("sftp cancel mid-upload: client sent {sent}, server kept {on_disk}, stop took {took:?}");
        assert!(on_disk <= 16 * MB);

        // Cancel mid-download on a fresh connection.
        let (handle, _) = connect(&sshd, Some(fingerprint.clone())).await.expect("pinned connect");
        let session = sftp(&handle).await;
        let mut file = session.open(remote(&sshd, "full.bin")).await.expect("open");
        let t = Instant::now();
        let mut total = 0u64;
        while total < 2 * MB {
            total += file.read(&mut buf).await.expect("read") as u64;
        }
        drop(file);
        drop(session);
        let _ = handle.disconnect(russh::Disconnect::ByApplication, "cancelled", "en").await;
        eprintln!("sftp cancel mid-download: stopped after {total} bytes in {:?}", t.elapsed());

        // TOFU, mismatch: a different pin must stop the connection before authentication.
        let wrong = "SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_owned();
        let refused = connect(&sshd, Some(wrong)).await.err();
        eprintln!("sftp tofu mismatch: {refused:?}");
        assert!(refused.is_some());
    });
}
