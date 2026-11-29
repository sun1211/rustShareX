//! Contract suites for FTP/SFTP sessions and SMTP.

use crate::error::{PlatformError, PlatformResult};
use crate::net::{MailAttachment, MailMessage, RemoteSession, SmtpAccount, SmtpClient};
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};

/// Opens a session with the given cancel token.
pub type Connect<'a> = &'a dyn Fn(&dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>>;

/// `good` logs in, `wrong_password` has the wrong password, `unreachable` points at a host that does not answer.
///
/// Covers: [F-REMOTE-CONNECT-CONTRACT] login, Permission for a wrong password, Io for an unreachable host, Cancelled.
pub fn remote_connect(good: Connect<'_>, wrong_password: Connect<'_>, unreachable: Connect<'_>) {
    let live = CancelToken::default();
    // the right credentials open a session
    good(&live).unwrap().close().unwrap();
    // a wrong password is a permission failure, an unreachable host an I/O one
    assert!(matches!(wrong_password(&live), Err(PlatformError::Permission(_))));
    assert!(matches!(unreachable(&live), Err(PlatformError::Io(_))));
    // a cancelled connect gives up
    let cancelled = CancelToken::default();
    cancelled.cancel();
    assert!(matches!(good(&cancelled), Err(PlatformError::Cancelled)));
}

/// `root` is an existing absolute remote folder the session may write into.
///
/// Covers: [F-REMOTE-SESSION-CONTRACT] mkdir, upload with progress, list, delete, NotFound cases, close.
pub fn remote_session(s: &mut dyn RemoteSession, root: &str) {
    let dir = format!("{}/contract-dir", root.trim_end_matches('/'));
    let file = format!("{dir}/a.txt");
    // a missing parent is NotFound for mkdir, upload and list
    assert!(matches!(
        s.mkdir(&format!("{dir}/x/y")),
        Err(PlatformError::NotFound(_))
    ));
    assert!(matches!(
        s.upload(&file, b"x", &mut |_| {}),
        Err(PlatformError::NotFound(_))
    ));
    assert!(matches!(s.list(&dir), Err(PlatformError::NotFound(_))));
    // mkdir twice is fine
    s.mkdir(&dir).unwrap();
    s.mkdir(&dir).unwrap();
    // the upload reports growing byte counts that end at the total
    let data = b"0123456789";
    let mut reported = Vec::new();
    s.upload(&file, data, &mut |sent| reported.push(sent)).unwrap();
    assert!(reported.windows(2).all(|w| w[0] <= w[1]), "{reported:?}");
    assert_eq!(reported.last().copied(), Some(data.len() as u64));
    // the file is listed as a file
    let entries = s.list(&dir).unwrap();
    assert!(
        entries.iter().any(|e| e.name == "a.txt" && !e.is_directory),
        "{entries:?}"
    );
    // the listing carries the size of the file
    assert!(
        entries.iter().any(|e| e.name == "a.txt" && e.size == Some(10)),
        "{entries:?}"
    );
    // the content reads back whole; a missing file is NotFound
    assert_eq!(s.download(&file).unwrap(), data);
    assert!(matches!(
        s.download(&format!("{dir}/missing.txt")),
        Err(PlatformError::NotFound(_))
    ));
    // rename moves the content to the new name and the old name is gone
    let moved = format!("{dir}/b.txt");
    s.rename(&file, &moved).unwrap();
    assert_eq!(s.download(&moved).unwrap(), data);
    assert!(matches!(s.download(&file), Err(PlatformError::NotFound(_))));
    // renaming what is not there is NotFound
    assert!(matches!(s.rename(&file, &moved), Err(PlatformError::NotFound(_))));
    // delete removes it; a second delete is NotFound
    let file = moved;
    s.delete(&file).unwrap();
    assert!(matches!(s.delete(&file), Err(PlatformError::NotFound(_))));
    // the empty folder can go too
    s.delete(&dir).unwrap();
    // close twice is fine; any other call afterwards is Invalid
    s.close().unwrap();
    s.close().unwrap();
    assert!(matches!(s.list(root), Err(PlatformError::Invalid(_))));
}

fn mail() -> MailMessage {
    MailMessage {
        from: "me@example.com".into(),
        to: vec!["you@example.com".into()],
        subject: "contract".into(),
        text: "body".into(),
        attachments: vec![MailAttachment {
            file_name: "a.txt".into(),
            data: b"x".to_vec(),
        }],
    }
}

/// `account` is one the client can send with. Nothing is sent for the failure cases.
///
/// Covers: [F-SMTP-CONTRACT] a mail is sent, no recipient or no sender is Invalid, a cancelled send is Cancelled.
pub fn smtp_client(c: &dyn SmtpClient, account: &SmtpAccount) {
    let live = CancelToken::default();
    // a sender and a recipient are required
    let no_recipient = MailMessage { to: vec![], ..mail() };
    assert!(matches!(
        c.send(&no_recipient, account, &live),
        Err(PlatformError::Invalid(_))
    ));
    let no_sender = MailMessage {
        from: " ".into(),
        ..mail()
    };
    assert!(matches!(
        c.send(&no_sender, account, &live),
        Err(PlatformError::Invalid(_))
    ));
    // a cancelled send gives up before it sends
    let cancelled = CancelToken::default();
    cancelled.cancel();
    assert_eq!(
        c.send(&mail(), account, &cancelled),
        Err(PlatformError::Cancelled)
    );
    // a complete mail goes out
    c.send(&mail(), account, &live).unwrap();
}
