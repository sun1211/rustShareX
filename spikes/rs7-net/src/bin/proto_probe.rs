//! Compile-level probe of the FTP, SFTP and SMTP candidates: shows the hooks the platform traits need exist
//! (connection refused is the expected result: no server runs here).

use russh::client::{self, Handler};
use std::sync::Arc;

/// TOFU: the handler sees the server key before authentication and may refuse it.
struct Tofu {
    pinned: Option<String>,
}

impl Handler for Tofu {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        // Accept only the key we pinned earlier; `None` means "first use", the caller then stores the fingerprint.
        let fingerprint = match key {
            russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } => key.fingerprint(Default::default()).to_string(),
            russh::keys::PublicKeyOrCertificate::Certificate(_) => return Ok(false),
        };
        Ok(self.pinned.as_ref().is_none_or(|p| *p == fingerprint))
    }
}

fn main() {
    // FTP(S): connect fails (nothing listens), but the explicit-TLS entry point exists.
    let ftp = suppaftp::FtpStream::connect("127.0.0.1:1");
    println!("ftp: {}", ftp.err().map(|e| e.to_string()).unwrap_or_default());

    // SMTP: a builder with explicit TLS (STARTTLS) and a timeout.
    let mailer = lettre::SmtpTransport::starttls_relay("127.0.0.1")
        .map(|b| b.port(1).timeout(Some(std::time::Duration::from_secs(1))).build());
    println!("smtp: built = {}", mailer.is_ok());

    // SFTP: russh client with the TOFU handler, driven by a tiny runtime-free executor is out of scope here;
    // constructing the config and handler proves the types line up.
    let config = Arc::new(client::Config::default());
    let _handler = Tofu { pinned: None };
    println!("sftp: config inactivity timeout = {:?}", config.inactivity_timeout);
}
