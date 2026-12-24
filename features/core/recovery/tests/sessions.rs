//! Unfinished recordings of the Studio: found at the start, opened or thrown into the trash (plan v8 U-10).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_recovery::{Recovery, RecoveryState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;

/// What the stand-in for the recorder received.
#[derive(Clone, Default, serde::Serialize)]
struct Asked(Vec<Value>);

struct Recover;
impl Command for Recover {
    const ID: &'static str = "recording.recover";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.recover")
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<Asked, _>(|asked| asked.0.push(p))
    }
}

struct Recorder;
impl Feature for Recorder {
    fn id(&self) -> &'static str {
        "recording"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(false, Asked::default())?;
        ins.command::<Recover>()
    }
}

struct Rig {
    k: TestKernel,
    fs: Arc<MemoryFileSystem>,
    folder: PathBuf,
}

/// A killed recording, a finished one, and files of others that begin like the killed one; the app has just started.
fn rig() -> Rig {
    let mut platform = fake_platform();
    let fs = Arc::new(MemoryFileSystem::new());
    platform.fs = fs.clone();
    let folder = platform.paths.documents().join("ShareX").join("Screenshots");
    // Two recordings; only the first one was cut off
    for (name, text) in [
        (
            "Rec-1.session.json",
            r#"{"version":2,"videoFileName":"Rec-1.mkv","state":"recording"}"#,
        ),
        ("Rec-1.part0.mkv", "a"),
        ("Rec-1.part0.system.pcm", "a"),
        ("Rec-1.part1.mkv", "a"),
        ("Rec-1.mkv.cursor.json.part", "a"),
        ("Rec-1.notes.txt", "mine"),
        ("Rec-10.mkv", "another"),
        (
            "Rec-10.session.json",
            r#"{"version":2,"videoFileName":"Rec-10.mkv"}"#,
        ),
    ] {
        fs.seed(&folder.join(name), text.as_bytes());
    }
    let feature = Recovery::new(&platform, "/test/Recovery");
    let mut k = TestKernel::with(KernelBuilder::new().add(feature).add(Recorder))
        .platform(platform)
        .start()
        .unwrap();
    k.dispatch_as(Origin::Launch, "recovery.scan", json!({ "sessions": true }))
        .unwrap();
    k.settle().unwrap();
    Rig { k, fs, folder }
}

impl Rig {
    fn sessions(&self) -> Vec<String> {
        self.k.view().get::<RecoveryState>().unwrap().sessions.clone()
    }

    fn path(&self, name: &str) -> String {
        self.folder.join(name).to_string_lossy().into_owned()
    }

    fn ui(&mut self, id: &str, params: Value) -> Result<(), CommandError> {
        self.k.dispatch_as(Origin::Ui, id, params)?;
        self.k.settle().unwrap();
        Ok(())
    }
}

/// IT-U10-1, IT-U10-2: only the unfinished recording is offered; opening it asks the recorder to finish it, once.
/// Covers: [F-RL-REC-13]
#[test]
fn an_unfinished_recording_is_offered_and_opened() {
    let mut r = rig();
    let path = r.path("Rec-1.session.json");
    assert_eq!(r.sessions(), std::slice::from_ref(&path));
    r.ui("recovery.open_session", json!({ "path": path })).unwrap();
    assert_eq!(r.k.view().get::<Asked>().unwrap().0, [json!({ "path": path })]);
    assert!(r.sessions().is_empty());
    // Not offered any more, and one that never was
    for name in ["Rec-1.session.json", "Rec-10.session.json"] {
        let path = r.path(name);
        r.ui("recovery.open_session", json!({ "path": path }))
            .unwrap_err();
        r.ui("recovery.discard_session", json!({ "path": path }))
            .unwrap_err();
    }
}

/// IT-U10-3: discarding moves the files of this recording to the trash and leaves every other file alone.
/// Covers: [F-RL-REC-13]
#[test]
fn a_discarded_recording_goes_to_the_trash() {
    let mut r = rig();
    let path = r.path("Rec-1.session.json");
    r.ui("recovery.discard_session", json!({ "path": path })).unwrap();
    let mut trashed: Vec<String> =
        r.fs.trashed()
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
    // The session file goes last, so that a refusal keeps the offer
    assert_eq!(trashed.pop().as_deref(), Some("Rec-1.session.json"));
    trashed.sort();
    assert_eq!(
        trashed,
        [
            "Rec-1.mkv.cursor.json.part",
            "Rec-1.part0.mkv",
            "Rec-1.part0.system.pcm",
            "Rec-1.part1.mkv"
        ]
    );
    let left = r.fs.list(Path::new(&r.folder)).unwrap();
    let left: Vec<String> = left.into_iter().map(|entry| entry.name).collect();
    assert_eq!(left, ["Rec-1.notes.txt", "Rec-10.mkv", "Rec-10.session.json"]);
    assert_eq!(r.k.view().get::<RecoveryState>().unwrap().last_error, None);
}

/// A later scan of the folder, while a recording may be under way, neither looks for recordings nor forgets the offer.
/// Covers: [F-RL-REC-13]
#[test]
fn only_the_start_looks_for_recordings() {
    let mut r = rig();
    let first = r.sessions();
    // A recording that started after the app did
    r.fs.seed(
        &r.folder.join("Rec-2.session.json"),
        br#"{"version":2,"videoFileName":"Rec-2.mkv","state":"recording"}"#,
    );
    r.ui("recovery.scan", json!({})).unwrap();
    assert_eq!(r.sessions(), first);
}
