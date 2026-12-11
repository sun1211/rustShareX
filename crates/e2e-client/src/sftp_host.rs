//! A real SFTP server for the E2E suites (`$TS` `packages/node/test/sftp-server.ts`, `startSftpServer`): the OpenSSH `sshd` and its
//! `sftp-server` of the machine, started on a free loopback port for the current user, as the platform's own network tests do
//! (`crates/platform/.../test_remote.rs`). No Rust dependency is added; the program must be installed (it is on macOS and on the
//! usual Linux images, not on Windows).
//!
//! Differences from the `$TS` server, which the suites state where they matter: the login is by key (an unprivileged `sshd` cannot
//! check another user's password), so the account names the current user and the private key; and the server shows the whole file
//! system of the user, so an account's sub-folder is the absolute path of a folder under the suite's own root.
//!
//! Original: none. Ported from: `$TS` `packages/node/test/sftp-server.ts`.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Where `sftp-server` lives: macOS, Debian and Ubuntu, Fedora and RHEL, Arch.
const SFTP_SERVER_PATHS: [&str; 4] = [
    "/usr/libexec/sftp-server",
    "/usr/lib/openssh/sftp-server",
    "/usr/libexec/openssh/sftp-server",
    "/usr/lib/ssh/sftp-server",
];

/// A running `sshd` with the SFTP subsystem; it is stopped when the value is dropped.
pub struct SftpHost {
    child: Child,
    /// The loopback port it listens on.
    pub port: u16,
    /// The login name (the current user: an unprivileged `sshd` accepts nobody else).
    pub user: String,
    /// The private key file the server accepts.
    pub key: PathBuf,
    /// The server's host key fingerprint as the app shows it (`SHA256:` and the unpadded base64).
    pub fingerprint: String,
}

impl SftpHost {
    /// The account of this server for `FTPAccountList` (`$TS` `sftpAccount`) whose uploads go to `folder` (an absolute path: the
    /// server shows the whole file system of its user); `pinned` is the fingerprint an earlier connection saved. Differs from
    /// the `$TS` account (stated here, not silent): the login is by key (`Keypath`), not by the password `pw`, because an
    /// unprivileged `sshd` cannot check a password.
    #[must_use]
    pub fn account(&self, folder: &Path, pinned: Option<&str>) -> serde_json::Value {
        let mut account = serde_json::json!({
            "Name": "Mock SFTP", "Protocol": "SFTP", "Host": "127.0.0.1", "Port": self.port, "Username": self.user,
            "Password": "", "Keypath": self.key.display().to_string(), "SubFolderPath": folder.display().to_string(),
            "BrowserProtocol": "http", "HttpHomePath": "files.example.com"
        });
        // The pin is saved with the account under its own key
        if let Some(pinned) = pinned {
            account["TrustedFingerprint"] = serde_json::json!(pinned);
        }
        account
    }

    /// Starts the server with its keys and configuration under `folder` (created if missing).
    pub fn start(folder: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(folder).map_err(|e| format!("the server folder: {e}"))?;
        // 1. The programs this needs must be installed
        let sshd = Path::new("/usr/sbin/sshd");
        // No daemon, no server: say so instead of failing later with a refused connection
        if !sshd.exists() {
            // The case that asked for the server fails with this text
            return Err("OpenSSH `sshd` is not installed at /usr/sbin/sshd".to_owned());
        }
        let sftp_server = SFTP_SERVER_PATHS
            .iter()
            .find(|path| Path::new(path).exists())
            .ok_or("OpenSSH `sftp-server` is not installed (looked in the usual folders)")?;
        // 2. A host key, and a client key the server accepts
        let (host_key, client_key) = (folder.join("host_key"), folder.join("client_key"));
        // Both keys are made the same way, without a passphrase
        for key in [&host_key, &client_key] {
            keygen(key)?;
        }
        std::fs::copy(folder.join("client_key.pub"), folder.join("authorized_keys"))
            .map_err(|e| e.to_string())?;
        // 3. A free port, and a configuration with key login only (no PAM) and the SFTP subsystem
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("a free port: {e}"))?
            .port();
        let dir = folder.display();
        let config = format!(
            "Port {port}\nListenAddress 127.0.0.1\nHostKey {dir}/host_key\nPidFile {dir}/sshd.pid\n\
             AuthorizedKeysFile {dir}/authorized_keys\nUsePAM no\nPasswordAuthentication no\nPubkeyAuthentication yes\n\
             StrictModes no\nLogLevel ERROR\nSubsystem sftp {sftp_server}\n"
        );
        std::fs::write(folder.join("sshd_config"), config).map_err(|e| e.to_string())?;
        // 4. The daemon in the foreground, as a child of the test
        let child = Command::new(sshd)
            .args(["-D", "-e", "-f"])
            .arg(folder.join("sshd_config"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("sshd: {e}"))?;
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .map_err(|_| "neither USER nor LOGNAME names the current user".to_owned())?;
        let mut host = Self {
            child,
            port,
            user,
            key: client_key,
            fingerprint: fingerprint_of(&folder.join("host_key.pub"))?,
        };
        host.wait_until_listening()?;
        Ok(host)
    }

    /// Waits until the port accepts connections (up to 10 s).
    fn wait_until_listening(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(10);
        // Poll until the daemon answers, or it died, or time ran out
        while Instant::now() < deadline {
            // A connection that is accepted means the daemon listens
            if std::net::TcpStream::connect(("127.0.0.1", self.port)).is_ok() {
                return Ok(());
            }
            // A daemon that already ended (a bad configuration) will never listen
            if let Ok(Some(status)) = self.child.try_wait() {
                return Err(format!("sshd ended at start: {status}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("sshd did not start listening".to_owned())
    }
}

impl Drop for SftpHost {
    fn drop(&mut self) {
        // The daemon stops with the case that started it
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// An unencrypted ed25519 key pair at `file` (and `file.pub`).
fn keygen(file: &Path) -> Result<(), String> {
    let status = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(file)
        .status()
        .map_err(|e| format!("ssh-keygen: {e}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("ssh-keygen failed for {}", file.display()))
}

/// The fingerprint of a public key file as `ssh-keygen -l` prints it: `256 SHA256:… comment (ED25519)`, the second word.
fn fingerprint_of(public_key: &Path) -> Result<String, String> {
    let out = Command::new("ssh-keygen")
        .arg("-lf")
        .arg(public_key)
        .output()
        .map_err(|e| format!("ssh-keygen: {e}"))?;
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .nth(1)
        .map(str::to_owned)
        .ok_or_else(|| "ssh-keygen printed no fingerprint".to_owned())
}
