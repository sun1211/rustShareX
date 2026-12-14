//! The device and language combos of the task settings window list what the OS reports (FR-30, v4/03 D-8).
//!
//! Spec (`$TS` = commit `6f1119d1`): `task-settings.tsx` fills "Microphone", "System audio" and "Camera" from the media device
//! service (`media-device-service`) and "OCR language" from the OCR service; each combo starts with its "Default" entry, which
//! the window adds itself (`list_choices`). The list is asked for when the window needs it, not at start-up, and one listing
//! serves every window (the recorder setup bar and the FFmpeg options window share it).
//!
//! The tests run the real recording feature (only the OS listing is fake), the real `TaskLists` source the window reads, and
//! the real frame hook the app runs each frame.
//! Covers: [F-TASK-03] [S-TASK-01]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::task_lists::TaskLists;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use sx_contracts::os::Os;
use sx_feature_recording::Recording;
use sx_feature_recording::commands::RecordingState;
use sx_feature_recording::devices::DeviceListingSource;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_workflows::task::values::ListEntry;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::error::PlatformResult;
use sx_recording_model::devices::DeviceListings;

/// Two microphones and a camera, as FFmpeg's avfoundation listing prints them.
const LISTING: &str = "[AVFoundation indev @ 0x1] AVFoundation video devices:\n\
[AVFoundation indev @ 0x1] [0] USB Camera\n\
[AVFoundation indev @ 0x1] AVFoundation audio devices:\n\
[AVFoundation indev @ 0x1] [0] Studio Mic\n\
[AVFoundation indev @ 0x1] [1] Headset Mic\n";

/// The fake OS listing; it counts how often it was asked, lists one more microphone from the second ask on, and can be told to
/// fail.
struct Source {
    asked: AtomicUsize,
    fail: bool,
}

impl DeviceListingSource for Source {
    fn listings(&self) -> PlatformResult<DeviceListings> {
        let asked = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        // A listing that fails leaves the OS without an answer
        if self.fail {
            return Err(sx_platform::error::PlatformError::Io("no listing".into()));
        }
        // A microphone plugged in later shows up in a fresh listing
        let text = match asked >= 2 {
            true => format!("{LISTING}[AVFoundation indev @ 0x1] [2] Plugged Mic\n"),
            false => LISTING.to_owned(),
        };
        Ok(DeviceListings {
            avfoundation: Some(text),
            ..DeviceListings::default()
        })
    }
}

/// The kernel with the recording feature, the shared lists and the hook the app runs each frame.
struct Rig {
    k: TestKernel,
    lists: TaskLists,
    hook: sharex_desktop::app::FrameHook,
    os: Arc<Source>,
    ocr_asked: Arc<AtomicUsize>,
}

fn rig() -> Rig {
    rig_with(false)
}

/// The rig over an OS listing that fails when `fail`.
fn rig_with(fail: bool) -> Rig {
    let os = Arc::new(Source {
        asked: AtomicUsize::new(0),
        fail,
    });
    let platform = fake_platform();
    let recording = Recording::new(&platform, Os::Macos, Arch::Arm64, String::new())
        .with_listing_source(Arc::clone(&os) as Arc<dyn DeviceListingSource>);
    let k = TestKernel::with(KernelBuilder::new().add(recording))
        .platform(platform)
        .start()
        .unwrap();
    // The OCR host's languages, as the app passes them in
    let ocr_asked = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&ocr_asked);
    let lists = TaskLists::new(Box::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        vec![ListEntry {
            id: "en".to_owned(),
            name: "English".to_owned(),
        }]
    }));
    let hook = lists.frame_hook();
    Rig {
        k,
        lists,
        hook,
        os,
        ocr_asked,
    }
}

impl Rig {
    /// What the window draws for `source` this frame.
    fn shown(&self, source: &str) -> Vec<(String, String)> {
        (self.lists.source())(source)
            .into_iter()
            .map(|e| (e.id, e.name))
            .collect()
    }

    /// One frame of the app: the hooks run, then the jobs they started finish.
    fn frame(&mut self) {
        (self.hook)(self.k.dispatcher());
        self.k.settle().unwrap();
    }

    /// Frames until the recording state has listed `lists` times (the listing runs on a job).
    fn until_listed(&mut self, lists: u32) {
        let end = Instant::now() + Duration::from_secs(10);
        // One frame, look, wait a moment for the job
        loop {
            self.frame();
            // Done
            if self.k.view().get::<RecordingState>().unwrap().device_lists >= lists {
                // One more frame copies the answer into the lists
                self.frame();
                // The lists are current
                return;
            }
            assert!(Instant::now() < end, "the listing did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Covers: [F-TASK-03] the window asked for the microphones: the OS is asked once and the combo lists what it reports.
#[test]
fn the_microphone_combo_lists_the_devices_the_os_reports() {
    let mut r = rig();
    // The first draw has nothing yet and asks for the list
    assert!(r.shown("microphones").is_empty());
    r.until_listed(1);
    // The window's own "Default" entry is not part of the source
    assert_eq!(
        r.shown("microphones"),
        vec![
            ("Studio Mic".to_owned(), "Studio Mic".to_owned()),
            ("Headset Mic".to_owned(), "Headset Mic".to_owned()),
        ]
    );
    assert_eq!(
        r.shown("cameras"),
        vec![("USB Camera".to_owned(), "USB Camera".to_owned())]
    );
    assert_eq!(r.os.asked.load(Ordering::SeqCst), 1);
}

/// Covers: [F-TASK-03] nothing is listed while no window asks, and a window that draws every frame asks the OS only once.
#[test]
fn the_os_is_asked_when_a_window_needs_the_list_and_only_once() {
    let mut r = rig();
    // Frames without a window asking: no listing
    for _ in 0..3 {
        r.frame();
    }
    assert_eq!(
        r.os.asked.load(Ordering::SeqCst),
        0,
        "listed without a window asking"
    );
    // A window drawing for many frames
    for _ in 0..3 {
        let _ = r.shown("microphones");
        r.frame();
    }
    r.until_listed(1);
    // Frames after the answer draw the combo again
    for _ in 0..3 {
        let _ = r.shown("microphones");
        r.frame();
    }
    assert_eq!(r.os.asked.load(Ordering::SeqCst), 1, "asked again");
}

/// Covers: [F-TASK-03] a refresh in another window (the setup bar, the FFmpeg options) reaches this window's lists.
#[test]
fn a_refreshed_catalog_replaces_the_lists() {
    let mut r = rig();
    let _ = r.shown("microphones");
    r.until_listed(1);
    assert_eq!(r.shown("microphones").len(), 2);
    // The setup bar's Refresh lists again
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Ui,
        "recording.devices",
        serde_json::json!({ "fresh": true }),
    )
    .unwrap();
    r.until_listed(2);
    assert_eq!(r.shown("microphones").len(), 3);
}

/// Covers: [F-TASK-03] the OCR language combo lists the OCR host's languages; they are read once, on the first draw.
#[test]
fn the_ocr_language_combo_lists_the_hosts_languages_read_once() {
    let mut r = rig();
    assert!(r.shown("ocr-languages").is_empty());
    r.frame();
    r.frame();
    assert_eq!(
        r.shown("ocr-languages"),
        vec![("en".to_owned(), "English".to_owned())]
    );
    r.frame();
    assert_eq!(r.ocr_asked.load(Ordering::SeqCst), 1);
    // Without a window asking, the languages are not read at all
    assert_eq!(rig().ocr_asked.load(Ordering::SeqCst), 0);
}

/// Covers: [F-TASK-03] a source the host does not list (time zones are the window's own) stays empty and asks for nothing.
#[test]
fn an_unknown_source_stays_empty_and_asks_for_nothing() {
    let mut r = rig();
    // The window lists the time zones itself, so the host has none
    assert!(r.shown("time-zones").is_empty());
    // A frame after it asks the OS and the OCR host for nothing
    r.frame();
    assert_eq!(r.os.asked.load(Ordering::SeqCst), 0);
    assert_eq!(r.ocr_asked.load(Ordering::SeqCst), 0);
}

/// Covers: [F-TASK-03] a listing that fails is not repeated every frame the window draws (each try runs FFmpeg), and the combos
/// stay empty.
#[test]
fn a_failed_listing_is_not_asked_again_every_frame() {
    let mut r = rig_with(true);
    // The window draws on many frames and no catalog ever arrives
    for _ in 0..20 {
        let _ = r.shown("microphones");
        r.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        r.os.asked.load(Ordering::SeqCst),
        1,
        "a failing listing was repeated"
    );
    assert!(r.shown("microphones").is_empty());
}
