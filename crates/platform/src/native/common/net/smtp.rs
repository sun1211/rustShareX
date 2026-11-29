//! SMTP on `lettre` with rustls (ADR 0007): plain, STARTTLS and implicit TLS, `AUTH PLAIN`/`LOGIN`.
//!
//! Original: `ShareX.UploadersLib/Email` (`System.Net.Mail.SmtpClient`). Ported from `$TS smtp-client.ts`.
//!
//! `lettre` has no cancel hook, so a send runs on a worker and the caller watches the token: Stop answers within one
//! poll, the abandoned send ends at the transport timeout. TLS trusts the OS store, or only the pinned roots in
//! [`NativeSmtpConfig::trusted_roots_der`]; a trust-on-first-use pin is not possible with `lettre`, the pinned
//! certificate is the way to use a self-signed server (ADR 0017). Messages never carry addresses, host or password.

use super::watch::run_cancellable;
use crate::error::{PlatformError, PlatformResult};
use crate::net::{MailMessage, SmtpAccount, SmtpClient, SmtpSecurity};
use lettre::message::header::{ContentTransferEncoding, ContentType};
use lettre::message::{Attachment, Body, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::Error as SmtpError;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Certificate, CertificateStore, Tls, TlsParameters};
use lettre::{Message, SmtpTransport, Transport};
use std::time::Duration;
use sx_contracts::cancel::Cancel;

/// Settings of the native SMTP client.
#[derive(Clone, Debug)]
pub struct NativeSmtpConfig {
    /// Longest wait for any one step of the dialogue (connect, each command, the data).
    pub timeout: Duration,
    /// DER certificates trusted instead of the OS store (a pinned certificate is a root store of one).
    pub trusted_roots_der: Vec<Vec<u8>>,
}

impl Default for NativeSmtpConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            trusted_roots_der: Vec::new(),
        }
    }
}

/// The native SMTP client.
pub struct NativeSmtpClient {
    config: NativeSmtpConfig,
}

impl NativeSmtpClient {
    /// A client with `config`.
    pub fn new(config: NativeSmtpConfig) -> Self {
        Self { config }
    }
}

/// Parses an address; the message never repeats it.
fn mailbox(address: &str) -> PlatformResult<Mailbox> {
    address
        .trim()
        .parse::<Mailbox>()
        .map_err(|_| PlatformError::Invalid("mail address".into()))
}

/// Builds the message: one text part and one part per attachment.
fn build_message(mail: &MailMessage) -> PlatformResult<Message> {
    // A mail needs a sender and at least one recipient
    if mail.from.trim().is_empty() || mail.to.is_empty() {
        return Err(PlatformError::Invalid(
            "mail needs a sender and a recipient".into(),
        ));
    }
    let mut builder = Message::builder()
        .from(mailbox(&mail.from)?)
        .subject(mail.subject.clone());
    // One iteration per recipient
    for to in &mail.to {
        builder = builder.to(mailbox(to)?);
    }
    let mut body = MultiPart::mixed().singlepart(SinglePart::plain(mail.text.clone()));
    // One iteration per attachment; unknown types travel as opaque bytes
    for file in &mail.attachments {
        let kind = ContentType::parse("application/octet-stream")
            .map_err(|_| PlatformError::Invalid("attachment type".into()))?;
        // Base64 always: the automatic choice can send control bytes as 7bit, which a relay may alter
        let encoded = Body::new_with_encoding(file.data.clone(), ContentTransferEncoding::Base64)
            .map_err(|_| PlatformError::Invalid("attachment encoding".into()))?;
        body = body.singlepart(Attachment::new(file.file_name.clone()).body(encoded, kind));
    }
    builder
        .multipart(body)
        .map_err(|_| PlatformError::Invalid("mail headers".into()))
}

/// TLS settings: the OS store, or exactly the pinned certificates.
fn tls_parameters(host: &str, config: &NativeSmtpConfig) -> PlatformResult<TlsParameters> {
    let mut builder = TlsParameters::builder(host.to_owned());
    // Pinned: nothing else is trusted
    if !config.trusted_roots_der.is_empty() {
        builder = builder.certificate_store(CertificateStore::None);
        // One iteration per pinned certificate
        for der in &config.trusted_roots_der {
            let cert = Certificate::from_der(der.clone())
                .map_err(|_| PlatformError::Invalid("pinned certificate".into()))?;
            builder = builder.add_root_certificate(cert);
        }
    }
    builder
        .build_rustls()
        .map_err(|_| PlatformError::Io("SMTP TLS setup failed".into()))
}

/// Maps a transport error without echoing server text.
fn map_error(e: &SmtpError) -> PlatformError {
    let code = e.status().map(|c| c.to_string());
    match code.as_deref() {
        // 530 authentication required, 534 mechanism too weak, 535 credentials refused
        Some("530" | "534" | "535") => PlatformError::Permission("SMTP login refused".into()),
        Some(c) => PlatformError::Io(format!("SMTP server answered {c}")),
        None if e.is_timeout() => PlatformError::Io("SMTP timed out".into()),
        None if e.is_tls() => PlatformError::Io("SMTP TLS handshake failed".into()),
        None => PlatformError::Io("SMTP connection failed".into()),
    }
}

impl SmtpClient for NativeSmtpClient {
    fn send(&self, mail: &MailMessage, account: &SmtpAccount, cancel: &dyn Cancel) -> PlatformResult<()> {
        // Validate before any I/O
        let message = build_message(mail)?;
        // Reject an unusable target before touching the network
        if account.host.trim().is_empty() || account.port == 0 {
            // Nothing to connect to
            return Err(PlatformError::Invalid("SMTP host or port".into()));
        }
        let mut transport = SmtpTransport::builder_dangerous(account.host.clone())
            .port(account.port)
            .timeout(Some(self.config.timeout));
        // Encryption: none, upgrade after EHLO, or from the first byte
        transport = match account.secure {
            SmtpSecurity::None => transport.tls(Tls::None),
            SmtpSecurity::StartTls => {
                transport.tls(Tls::Required(tls_parameters(&account.host, &self.config)?))
            }
            SmtpSecurity::Tls => transport.tls(Tls::Wrapper(tls_parameters(&account.host, &self.config)?)),
        };
        // Credentials only when the account has a user
        if let Some(user) = &account.username {
            transport = transport.credentials(Credentials::new(
                user.clone(),
                account.password.clone().unwrap_or_default(),
            ));
        }
        let transport = transport.build();
        run_cancellable(cancel, move || {
            transport.send(&message).map(|_| ()).map_err(|e| map_error(&e))
        })
    }
}
