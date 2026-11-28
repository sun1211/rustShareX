//! Email: the file goes out as an attachment over SMTP (TLS on 465, otherwise STARTTLS); also the engine of the email sharer.
//!
//! Original: `FileUploaders/Email.cs`. Ported from: `$TS destinations/email.ts`.
//! The recipient, subject and body come from the settings (automatic send) or from the email window, which can also remember
//! the last recipient.

use crate::destinations::common::{flag, number, setting};
use crate::destinations::ports::{Asked, EmailDetails, Mail, SmtpServer};
use crate::destinations::{Env, Uploaded};
use crate::request::Cancelled;
use crate::types::{ConfigSource, UploadResult};

/// Original: the checks of the email uploader and sharer: server, port, sender and password.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    !setting(config, "EmailSmtpServer").is_empty()
        && number(config, "EmailSmtpPort", 0) > 0
        && !setting(config, "EmailFrom").is_empty()
        && !setting(config, "EmailPassword").is_empty()
}

/// Who gets the mail: the configured recipient, or what the user enters (`Ok(None)` when there is no window to ask).
pub fn resolve_details(env: &Env<'_>, body: &str) -> Result<Option<EmailDetails>, Cancelled> {
    let subject = setting(env.config, "EmailDefaultSubject");
    let automatic_to = setting(env.config, "EmailAutomaticSendTo");
    // Automatic sending needs no question
    if flag(env.config, "EmailAutomaticSend") && !automatic_to.is_empty() {
        return Ok(Some(EmailDetails {
            to: automatic_to.to_owned(),
            subject: subject.to_owned(),
            body: body.to_owned(),
        }));
    }
    let remember = flag(env.config, "EmailRememberLastTo");
    let defaults = EmailDetails {
        // The recipient is only remembered for the next window when asked to
        to: if remember {
            setting(env.config, "EmailLastTo").to_owned()
        } else {
            String::new()
        },
        subject: subject.to_owned(),
        body: body.to_owned(),
    };
    // Without a window API there is nobody to ask
    let Some(prompts) = env.ports.prompts else {
        return Ok(None);
    };
    // One arm per way the window ends
    match prompts.email_window(&defaults) {
        // A host without this window cannot ask
        Asked::Unavailable => Ok(None),
        // Closing the window stops the task (Original: `StopRequested`)
        Asked::Closed => Err(Cancelled),
        Asked::Given(answer) => {
            // The last recipient is kept for the next time
            if remember {
                (env.save)("EmailLastTo", &answer.to);
            }
            Ok(Some(answer))
        }
    }
}

/// Sends one mail over the host's SMTP client; the failure text, if any.
pub fn send_mail(
    env: &Env<'_>,
    details: &EmailDetails,
    attachment: Option<(String, Vec<u8>)>,
) -> Option<String> {
    // This platform needs a mail sender
    let Some(mailer) = env.ports.mail else {
        return Some("Email is not available on this platform.".to_owned());
    };
    let from = setting(env.config, "EmailFrom");
    let port = u16::try_from(number(env.config, "EmailSmtpPort", 0)).unwrap_or(0);
    let mail = Mail {
        from: from.to_owned(),
        to: details.to.clone(),
        subject: details.subject.clone(),
        text: details.body.clone(),
        attachment,
    };
    let server = SmtpServer {
        host: setting(env.config, "EmailSmtpServer").to_owned(),
        port,
        username: from.to_owned(),
        password: setting(env.config, "EmailPassword").to_owned(),
        // Port 465 is implicit TLS; the others upgrade with STARTTLS
        secure: if port == 465 { "tls" } else { "starttls" }.to_owned(),
    };
    mailer.send(&mail, &server).err().map(|e| e.message)
}

/// A result that carries only an error (nothing to open or copy afterwards).
fn failed(env: &Env<'_>, text: &str) -> UploadResult {
    // Every failure is reported through the requester so the caller sees one error text
    env.requester.add_error(text);
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    result.is_url_expected = false;
    result
}

/// Original: `Email.Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    // 1. Who gets it, with the configured body
    let Some(details) = resolve_details(env, setting(env.config, "EmailDefaultBody"))? else {
        return Ok(failed(env, "The email window is not available."));
    };
    // 2. Send it with the file attached
    if let Some(problem) = send_mail(env, &details, Some((file_name.to_owned(), data.to_vec()))) {
        // A failed send is reported
        return Ok(failed(env, &problem));
    }
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    result.is_success = true;
    result.is_url_expected = false;
    Ok(result)
}
