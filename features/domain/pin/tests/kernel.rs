//! The pin feature inside a real kernel: jobs, the region subscriber and the commands. Only the capture feature is
//! replaced by a stub that answers `capture.region_shot` with fixed pixels (its own tests cover the pick).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::events::capture::{RegionPickCancelled, RegionPicked};
use sx_contracts::origin::Origin;
use sx_feature_pin::{Pin, PinHub};
use sx_kernel::blobs::BlobData;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{MemoryFileSystem, RecordingClipboard};
use sx_platform::fs::FileSystem;

/// What the stub's region pick answers: nothing (a cancel) or a 4 x 2 picture at (500, 600).
static PICK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Stands in for the capture feature's `capture.region_shot`.
struct StubRegion;

impl Command for StubRegion {
    const ID: &'static str = "capture.region_shot";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.capture.region_shot")
    }

    fn run(ctx: &mut Ctx, _p: Value) -> Result<(), CommandError> {
        // The two outcomes of the real command: pixels or a cancel
        if PICK.load(std::sync::atomic::Ordering::SeqCst) {
            let blob = ctx.txn().blob_insert(BlobData::Rgba {
                width: 4,
                height: 2,
                bytes: Arc::from(vec![7; 32]),
            });
            ctx.emit(RegionPicked {
                blob,
                x: 500.0,
                y: 600.0,
                width: 4.0,
                height: 2.0,
            });
        } else {
            ctx.emit(RegionPickCancelled);
        }
        Ok(())
    }
}

struct Capture;

impl Feature for Capture {
    fn id(&self) -> &'static str {
        "capture"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.command::<StubRegion>()
    }
}

/// A 3 x 2 PNG.
fn png() -> Vec<u8> {
    let image = sx_raster::RgbaImage::new(3, 2, vec![9; 24]).unwrap();
    sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap()
}

struct Rig {
    k: TestKernel,
    hub: PinHub,
    clipboard: RecordingClipboard,
}

impl Rig {
    fn new() -> Self {
        // Builds a kernel with the pin feature over fake platform services
        let fs = MemoryFileSystem::new();
        fs.write_atomic(Path::new("/pics/a.png"), &png(), false).unwrap();
        let clipboard = RecordingClipboard::new();
        let mut p = fake_platform();
        p.fs = Arc::new(fs);
        p.clipboard = Arc::new(clipboard.clone());
        let hub = PinHub::new();
        let k = TestKernel::with(KernelBuilder::new().add(Capture).add(Pin::new(&p, hub.clone())))
            .platform(p)
            .start()
            .unwrap();
        Self { k, hub, clipboard }
    }

    fn run(&mut self, id: &str, params: Value) -> Result<(), CommandError> {
        let out = self.k.dispatch_as(Origin::Ui, id, params).map(|_| ());
        self.k.settle().unwrap();
        out
    }
}

/// Covers: [F-PIN-02] PinToScreen without a file opens the start-up window, with a file it pins the file
#[test]
fn pin_job_opens_the_startup_window_or_pins_the_file() {
    let mut r = Rig::new();
    r.run("pin.run", json!({ "taskSettings": {} })).unwrap();
    assert!(r.hub.startup().open);
    assert_eq!(r.hub.count(), 0);
    r.run("pin.run", json!({ "taskSettings": {}, "file": "/pics/a.png" }))
        .unwrap();
    assert_eq!((r.hub.count(), r.hub.startup().open), (1, false));
    // A missing file is the original's message
    let err = r
        .run("pin.run", json!({ "taskSettings": {}, "file": "/pics/none.png" }))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { ref key, .. } if key == "pin-error-load"));
}

/// Covers: [F-PIN-01][F-PIN-02] FromClipboard pins a clipboard picture and tells the user when there is none
#[test]
fn clipboard_job_pins_or_reports() {
    // A clipboard picture pins, an empty clipboard reports a message
    let mut r = Rig::new();
    let err = r
        .run("pin.from_clipboard", json!({ "taskSettings": {} }))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { ref key, .. } if key == "pin-error-clipboard"));
    r.clipboard.write_image(&png()).unwrap();
    r.run("pin.from_clipboard", json!({ "taskSettings": {} }))
        .unwrap();
    assert_eq!(r.hub.count(), 1);
}

/// Covers: [F-PIN-01][FS-14-05] FromScreen pins the picked region where it was; a cancel only ends the wait
#[test]
fn screen_job_pins_the_region_and_a_cancel_ends_the_wait() {
    let mut r = Rig::new();
    PICK.store(true, std::sync::atomic::Ordering::SeqCst);
    r.run("pin.from_screen", json!({ "taskSettings": {} })).unwrap();
    let entry = r.hub.entries().pop().unwrap();
    assert_eq!((entry.picture.width(), entry.picture.height()), (4, 2));
    assert_eq!(entry.requested.map(|p| (p.x, p.y)), Some((500, 600)));
    // A picked region nobody waits for is not pinned
    r.k.dispatch_as(Origin::Ui, "capture.region_shot", json!({}))
        .unwrap();
    r.k.settle().unwrap();
    assert_eq!(r.hub.count(), 1);
    // Cancelled: the wait ends, nothing is pinned
    PICK.store(false, std::sync::atomic::Ordering::SeqCst);
    r.run("pin.from_screen", json!({ "taskSettings": {} })).unwrap();
    assert!(!r.hub.is_awaiting_region());
    assert_eq!(r.hub.count(), 1);
}

/// Covers: [F-PIN-02] copy puts a PNG on the clipboard; close and close-all remove pins
#[test]
fn copy_close_and_close_all_commands() {
    // Copy, close and close_all act on the pins of the hub
    let mut r = Rig::new();
    r.run("pin.run", json!({ "taskSettings": {}, "file": "/pics/a.png" }))
        .unwrap();
    r.run("pin.run", json!({ "taskSettings": {}, "file": "/pics/a.png" }))
        .unwrap();
    let ids: Vec<u64> = r.hub.entries().iter().map(|e| e.id).collect();
    r.run("pin.copy", json!({ "id": ids[0] })).unwrap();
    let held = r.clipboard.read_image().unwrap().unwrap();
    assert_eq!(&held.bytes[1..4], b"PNG");
    assert!(r.run("pin.copy", json!({ "id": 99 })).is_err());
    r.run("pin.close", json!({ "id": ids[0] })).unwrap();
    assert_eq!(r.hub.count(), 1);
    r.run("pin.close_all", json!({})).unwrap();
    assert_eq!(r.hub.count(), 0);
}

/// Covers: [F-PIN-05] the job's task settings seed the options of the pin
#[test]
fn task_settings_seed_the_pin_options() {
    // Task settings seed the pin options of the hub
    let mut r = Rig::new();
    let settings =
        json!({ "ToolsSettings": { "PinToScreenOptions": { "InitialScale": 150, "Border": false } } });
    r.run(
        "pin.run",
        json!({ "taskSettings": settings, "file": "/pics/a.png" }),
    )
    .unwrap();
    let entry = r.hub.entries().pop().unwrap();
    assert_eq!((entry.state.scale, entry.settings.border), (150, false));
}
