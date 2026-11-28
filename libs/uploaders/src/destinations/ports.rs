//! What the destinations beyond HTTP need from the host: a browser, FTP/SFTP, SMTP, the local file system and the user.
//!
//! Original: `FTP.cs`/`SFTP.cs` (the connection), `Email.cs` (the mail client), `SharedFolderUploader.cs` (`File.Copy`), the
//! email and YouTube option windows and the server trust prompt. Ported from: `$TS interfaces/remote-storage.ts`, `UploadContext`.
//!
//! The library never opens a socket or a file: the feature layer adapts the platform traits to these ones, a test passes an
//! in-memory implementation (the code under test stays real).

/// Why a port call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortError {
    /// A missing remote folder (the 550 of a real FTP server) is repaired by creating the folders.
    pub path_missing: bool,
    /// The text shown as the upload error.
    pub message: String,
}

impl PortError {
    /// A failure with `message`.
    pub fn new(message: &str) -> Self {
        Self {
            path_missing: false,
            message: message.to_owned(),
        }
    }

    /// A missing remote path.
    pub fn path_missing(message: &str) -> Self {
        Self {
            path_missing: true,
            message: message.to_owned(),
        }
    }
}

/// What a prompt answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked<T> {
    /// This host has no such prompt.
    Unavailable,
    /// The user closed it.
    Closed,
    /// The user's answer.
    Given(T),
}

/// An FTP, FTPS or SFTP account as the connection needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteAccount {
    /// `FTP`, `FTPS` or `SFTP`.
    pub protocol: String,
    /// Host name.
    pub host: String,
    /// Port.
    pub port: u16,
    /// User name.
    pub username: String,
    /// Password.
    pub password: String,
    /// Private key file (SFTP).
    pub key_path: String,
    /// Key passphrase (SFTP).
    pub passphrase: String,
    /// The fingerprint pinned on first use, if any.
    pub pinned: Option<String>,
}

/// What the user is asked when a server's identity changed (rebuild deviation X9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustRequest {
    /// `ftps-certificate` or `ssh-host-key`.
    pub kind: String,
    /// The server.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// The fingerprint it shows now.
    pub fingerprint: String,
    /// The fingerprint remembered before.
    pub pinned: String,
}

/// One open connection.
pub trait RemoteSession {
    /// Writes `data` to `path` (`progress` gets the bytes written so far).
    fn upload(&mut self, path: &str, data: &[u8], progress: &dyn Fn(u64)) -> Result<(), PortError>;
    /// Creates a folder.
    fn make_directory(&mut self, path: &str) -> Result<(), PortError>;
    /// Closes the connection; closing twice is fine.
    fn close(&mut self);
}

/// Opens connections; the trust callback decides about a server whose identity is new or changed.
pub trait RemoteConnector {
    /// Connects and logs in.
    fn connect(
        &self,
        account: &RemoteAccount,
        trust: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Box<dyn RemoteSession + '_>, PortError>;
}

/// One mail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mail {
    /// Sender.
    pub from: String,
    /// Recipient.
    pub to: String,
    /// Subject line.
    pub subject: String,
    /// Plain text body.
    pub text: String,
    /// The attached file: name and content.
    pub attachment: Option<(String, Vec<u8>)>,
}

/// The SMTP server a mail goes through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmtpServer {
    /// Host name.
    pub host: String,
    /// Port.
    pub port: u16,
    /// User name.
    pub username: String,
    /// Password.
    pub password: String,
    /// `tls` on port 465, `starttls` otherwise.
    pub secure: String,
}

/// Sends mail.
pub trait Mailer {
    /// Sends `mail`; the failure text on error.
    fn send(&self, mail: &Mail, server: &SmtpServer) -> Result<(), PortError>;
}

/// Writes files on this machine.
pub trait LocalFiles {
    /// Replaces the file, creating the missing folders.
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), PortError>;
}

/// The email a window collects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmailDetails {
    /// Recipient.
    pub to: String,
    /// Subject line.
    pub subject: String,
    /// Body.
    pub body: String,
}

/// The video details the YouTube window collects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoDetails {
    /// Title.
    pub title: String,
    /// Description.
    pub description: String,
    /// `Public`, `Unlisted` or `Private`.
    pub visibility: String,
}

/// The windows the destinations may open.
pub trait Prompts {
    /// The email window (S-DEST-03).
    fn email_window(&self, defaults: &EmailDetails) -> Asked<EmailDetails>;
    /// The YouTube options window (S-DEST-04).
    fn youtube_options(&self, defaults: &VideoDetails) -> Asked<VideoDetails>;
    /// The server trust prompt (S-NEW-10): whether to trust the changed server.
    fn trust_server(&self, request: &TrustRequest) -> Asked<bool>;
    /// A plain yes/no question.
    fn confirm(&self, title: &str, text: &str) -> Asked<bool>;
    /// `{select:a|b}` of a custom uploader: the chosen value, `None` when cancelled or when the host has no such window.
    fn select(&self, _values: &[String]) -> Option<String> {
        // A host without the window cancels
        None
    }
    /// `{inputbox:title|text}` of a custom uploader: the typed text, `None` when cancelled or unavailable.
    fn input_box(&self, _title: &str, _text: &str) -> Option<String> {
        // A host without the window cancels
        None
    }
    /// `{outputbox:title|text}` of a custom uploader: shows text; a host without the window shows nothing.
    fn output_box(&self, _title: &str, _text: &str) {}
}

/// Everything a destination may ask of the host; each is absent on a host that lacks it.
#[derive(Clone, Copy, Default)]
pub struct Ports<'a> {
    /// Opens an address in the browser.
    pub open_url: Option<&'a dyn Fn(&str)>,
    /// FTP, FTPS and SFTP connections.
    pub remote: Option<&'a dyn RemoteConnector>,
    /// SMTP.
    pub mail: Option<&'a dyn Mailer>,
    /// Local files.
    pub files: Option<&'a dyn LocalFiles>,
    /// The user's windows.
    pub prompts: Option<&'a dyn Prompts>,
}
