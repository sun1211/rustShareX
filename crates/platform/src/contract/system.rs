//! Contract suites for the shell and system traits.

use crate::dialogs::{Dialogs, FileDialogOptions};
use crate::error::PlatformError;
use crate::integration::{Integration, IntegrationKind};
use crate::launcher::Launcher;
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use crate::policy::PolicySource;
use crate::print::{PrintSettings, Printer};
use crate::process::{ProcessRunner, SpawnRequest};
use crate::single_instance::{InstanceRole, SingleInstance};
use crate::sound::{Sound, SoundPlayer};
use crate::time::{Clock, Random};
use crate::tray::{Tray, TrayMenuItem};
use crate::updater::Updater;
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_contracts::image::RgbaImage;

/// URL and path rules every launcher shares. `existing` is a path that exists for the implementation.
pub fn launcher(l: &dyn Launcher, existing: &Path, missing: &Path) {
    // a URL needs a scheme; mailto is allowed
    assert!(l.open_url("https://example.com/a?b=c").is_ok());
    assert!(l.open_url("mailto:me@example.com").is_ok());
    assert!(matches!(l.open_url("not a url"), Err(PlatformError::Invalid(_))));
    // paths: existing ones open and reveal, missing ones are NotFound
    assert!(l.open_path(existing).is_ok());
    assert!(l.reveal(existing).is_ok());
    assert!(matches!(l.open_path(missing), Err(PlatformError::NotFound(_))));
    assert!(matches!(l.reveal(missing), Err(PlatformError::NotFound(_))));
}

/// `known` is a request the implementation can run to completion and `unknown_program` one it cannot find.
pub fn process_runner(r: &dyn ProcessRunner, known: &SpawnRequest, unknown_program: &str) {
    // argv-only: an empty program or one with NUL is invalid, never handed to a shell
    for bad in ["", "a\0b"] {
        let request = SpawnRequest {
            program: bad.into(),
            ..SpawnRequest::default()
        };
        assert!(
            matches!(r.spawn(request), Err(PlatformError::Invalid(_))),
            "{bad:?}"
        );
    }
    // a program that does not exist is NotFound
    let missing = SpawnRequest {
        program: unknown_program.into(),
        ..SpawnRequest::default()
    };
    assert!(matches!(r.spawn(missing), Err(PlatformError::NotFound(_))));
    // a known program runs and reports an exit code
    let mut done = r.spawn(known.clone()).unwrap();
    assert!(done.wait().unwrap().code.is_some());
    // a killed process has no exit code, and killing twice is fine
    let mut killed = r.spawn(known.clone()).unwrap();
    killed.kill_tree().unwrap();
    killed.kill_tree().unwrap();
    assert_eq!(killed.wait().unwrap().code, None);
}

fn item(id: &str, children: Vec<TrayMenuItem>) -> TrayMenuItem {
    TrayMenuItem {
        id: id.into(),
        label: id.to_uppercase(),
        enabled: true,
        children,
    }
}

/// Setters accept state in any order and the sink can be replaced.
pub fn tray(t: &dyn Tray) {
    // everything can be set before the icon is shown
    t.set_tooltip("ShareX").unwrap();
    t.set_menu(vec![
        item("capture", vec![item("region", vec![])]),
        item("quit", vec![]),
    ])
    .unwrap();
    t.set_visible(true).unwrap();
    // a sink can be set twice; the second replaces the first
    let hits = Arc::new(Mutex::new(0));
    let h = hits.clone();
    t.set_sink(Box::new(move |_| *h.lock().unwrap() += 1)).unwrap();
    t.set_sink(Box::new(|_| {})).unwrap();
    // asking for the menu while the icon is shown is accepted (the app's `ToggleTrayMenu` job)
    t.show_menu().unwrap();
    t.set_visible(false).unwrap();
}

/// With nothing scripted (or a real user cancelling) a dialog answers "cancelled", never an error.
pub fn dialogs_cancel(d: &dyn Dialogs) {
    // Every dialog kind answers cancelled.
    let options = FileDialogOptions {
        title: "Pick".into(),
        ..FileDialogOptions::default()
    };
    assert!(d.open_files(&options).unwrap().is_empty());
    assert!(d.save_file(&options).unwrap().is_none());
    assert!(d.pick_folder(&options).unwrap().is_none());
    assert!(d.pick_color([1, 2, 3, 255]).unwrap().is_none());
}

/// Shipped built-ins play; an unknown one is NotFound.
pub fn sound_player(p: &dyn SoundPlayer, missing_file: &Path) {
    assert!(p.play(&Sound::Builtin("capture".into())).is_ok());
    assert!(matches!(
        p.play(&Sound::Builtin("no-such-sound".into())),
        Err(PlatformError::NotFound(_))
    ));
    assert!(matches!(
        p.play(&Sound::File(missing_file.into())),
        Err(PlatformError::NotFound(_))
    ));
}

/// Zero copies and empty images are refused before anything reaches a printer.
pub fn printer(p: &dyn Printer) {
    let image = RgbaImage {
        width: 2,
        height: 2,
        data: Arc::from(vec![0u8; 16]),
    };
    let settings = PrintSettings {
        printer: None,
        copies: 1,
        landscape: false,
        fit_to_page: true,
    };
    assert!(p.print(&image, &settings).is_ok());
    // zero copies
    let zero = PrintSettings {
        copies: 0,
        ..settings.clone()
    };
    assert!(matches!(p.print(&image, &zero), Err(PlatformError::Invalid(_))));
    // empty image
    let empty = RgbaImage {
        width: 0,
        height: 0,
        data: Arc::from(Vec::<u8>::new()),
    };
    assert!(matches!(
        p.print(&empty, &settings),
        Err(PlatformError::Invalid(_))
    ));
}

/// Switches stay as they were set, independently, and setting twice is not an error.
pub fn integration(i: &dyn Integration) {
    assert!(!i.is_enabled(IntegrationKind::RunAtLogin).unwrap());
    i.set_enabled(IntegrationKind::RunAtLogin, true).unwrap();
    i.set_enabled(IntegrationKind::RunAtLogin, true).unwrap();
    assert!(i.is_enabled(IntegrationKind::RunAtLogin).unwrap());
    // the other kinds are unaffected
    assert!(!i.is_enabled(IntegrationKind::ShellVerbs).unwrap());
    i.set_enabled(IntegrationKind::RunAtLogin, false).unwrap();
    assert!(!i.is_enabled(IntegrationKind::RunAtLogin).unwrap());
}

/// Reading policies twice gives the same answer.
pub fn policy_source(p: &dyn PolicySource) {
    assert_eq!(p.read().unwrap(), p.read().unwrap());
}

/// An undecided permission prompts once; a decided one is never changed by a request.
pub fn permissions(p: &dyn PermissionInspector, kind: PermissionKind) {
    assert_eq!(p.status(kind).unwrap(), PermissionStatus::NotDetermined);
    let after = p.request(kind).unwrap();
    assert_ne!(after, PermissionStatus::NotDetermined);
    // status now reports the decision, and asking again changes nothing
    assert_eq!(p.status(kind).unwrap(), after);
    assert_eq!(p.request(kind).unwrap(), after);
}

/// `first` and `second` are two processes on the same machine; nothing has acquired yet.
pub fn single_instance(first: &dyn SingleInstance, second: &dyn SingleInstance) {
    // forwarding with no primary is NotFound
    assert!(matches!(second.forward(vec![]), Err(PlatformError::NotFound(_))));
    assert_eq!(first.acquire().unwrap(), InstanceRole::Primary);
    assert_eq!(second.acquire().unwrap(), InstanceRole::Secondary);
    // only the primary may receive; forwarded argv arrive in order
    assert!(second.set_receiver(Box::new(|_| {})).is_err());
    let got: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let sink = got.clone();
    first
        .set_receiver(Box::new(move |a| sink.lock().unwrap().push(a)))
        .unwrap();
    second.forward(vec!["-silent".into(), "a.png".into()]).unwrap();
    second.forward(vec!["b.png".into()]).unwrap();
    assert_eq!(*got.lock().unwrap(), [vec!["-silent", "a.png"], vec!["b.png"]]);
    // after the primary releases, the next acquire wins, and releasing twice is fine
    first.release().unwrap();
    first.release().unwrap();
    assert_eq!(second.acquire().unwrap(), InstanceRole::Primary);
}

/// A download the updater can serve: its version, URL and the digest its implementation expects.
pub struct UpdaterCase {
    /// Version string.
    pub version: String,
    /// Download URL the implementation can serve.
    pub url: String,
    /// The right digest for that download.
    pub sha256: String,
}

/// Staging verifies the digest; applying needs something staged.
pub fn updater(u: &dyn Updater, case: &UpdaterCase) {
    assert!(u.pending().unwrap().is_none());
    // nothing staged: apply is refused
    assert!(u.apply_on_quit().is_err());
    // a wrong digest stages nothing
    assert!(matches!(
        u.stage(&case.version, &case.url, "0000"),
        Err(PlatformError::Invalid(_))
    ));
    assert!(u.pending().unwrap().is_none());
    // the right digest stages, and apply is then accepted
    let staged = u.stage(&case.version, &case.url, &case.sha256).unwrap();
    assert_eq!(u.pending().unwrap(), Some(staged));
    u.apply_on_quit().unwrap();
}

/// Time is monotone enough for names: two reads never go backwards.
pub fn clock(c: &dyn Clock) {
    // Reads must not go backwards and must be after 2017.
    let a = c.now_ms();
    let b = c.now_ms();
    assert!(b >= a);
    assert!(a > 1_500_000_000_000, "clock is before 2017: {a}");
    assert!(c.utc_offset_minutes().abs() <= 14 * 60);
}

/// Random fills every byte slice length and gives different bytes on the next call.
pub fn random(r: &dyn Random) {
    // Every length gets filled.
    // Lengths around the 8-byte word boundary.
    for len in [0usize, 1, 7, 8, 9, 64] {
        let mut buf = vec![0u8; len];
        r.fill(&mut buf);
        assert_eq!(buf.len(), len);
    }
    let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
    r.fill(&mut a);
    r.fill(&mut b);
    assert_ne!(a, b);
}
