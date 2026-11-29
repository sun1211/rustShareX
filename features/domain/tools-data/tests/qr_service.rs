//! The QR tool service: generate, copy, save, upload and scan.
//! Ported from: `$TS packages/core/test/services/qr-tool-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_feature_tools_data::qr::service::{QrEnv, QrGenerated, QrService};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{MemoryFileSystem, RecordingClipboard};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;
use sx_tools_data::qr::{QrStatusKey, generate_qr_code};

/// The doubles the service reaches through its environment.
#[derive(Default)]
struct Env {
    screen: Option<RgbaImage>,
    region: Option<RgbaImage>,
    tasks: Mutex<Vec<Vec<u8>>>,
}

impl QrEnv for Env {
    fn capture_screen(&self) -> Option<RgbaImage> {
        self.screen.clone()
    }
    fn capture_region(&self) -> Option<RgbaImage> {
        self.region.clone()
    }
    fn run_image_task(&self, png: &[u8]) {
        self.tasks.lock().unwrap().push(png.to_vec());
    }
}

struct Rig {
    service: QrService,
    fs: Arc<MemoryFileSystem>,
    clipboard: Arc<RecordingClipboard>,
    env: Arc<Env>,
}

fn rig(clip: Option<&str>, env: Env) -> Rig {
    let fs = Arc::new(MemoryFileSystem::new());
    let clipboard = Arc::new(RecordingClipboard::default());
    // The clipboard holds the text first
    if let Some(text) = clip {
        clipboard.write_text(text).unwrap();
    }
    let env = Arc::new(env);
    let service = QrService::new(fs.clone(), clipboard.clone(), env.clone());
    Rig {
        service,
        fs,
        clipboard,
        env,
    }
}

/// A generated code as the screen shows it.
fn code_image(text: &str) -> RgbaImage {
    let p = generate_qr_code(text, 200).unwrap();
    RgbaImage::new(p.width as u32, p.height as u32, p.data).unwrap()
}

/// Covers: [F-T-02]
#[test]
fn the_window_opens_with_the_given_text_else_valid_clipboard_text_else_empty() {
    // Scenario: explicit text; clipboard; oversized clipboard
    let given = rig(Some("clip"), Env::default())
        .service
        .initial_text(Some("given"));
    assert_eq!(given.as_deref(), Some("given"));
    let clip = rig(Some("clip"), Env::default()).service.initial_text(None);
    assert_eq!(clip.as_deref(), Some("clip"));
    let big = rig(Some(&"x".repeat(3000)), Env::default())
        .service
        .initial_text(None);
    assert_eq!(big, None);
}

/// Covers: [F-T-02]
#[test]
fn generates_a_png_of_the_effective_size_or_says_why_not() {
    // Scenario: valid text; size 0 follows the available space; empty; too large
    let r = rig(None, Env::default());
    // Stop early when the value is missing
    let QrGenerated::Code { png, side } = r.service.generate("https://getsharex.com", 256, 400) else {
        panic!("a code was expected");
    };
    assert_eq!(side, 256);
    assert_eq!(&png[..4], &[0x89, 0x50, 0x4e, 0x47]);
    let auto = r.service.generate("hello", 0, 300);
    assert!(matches!(auto, QrGenerated::Code { side: 300, .. }));
    assert_eq!(r.service.generate("", 128, 300), QrGenerated::Refused(None));
    assert_eq!(
        r.service.generate(&"x".repeat(3000), 128, 300),
        QrGenerated::Refused(Some(QrStatusKey::ContentTooLarge))
    );
}

/// Covers: [F-T-02]
#[test]
fn copy_and_upload_send_the_png_to_the_clipboard_and_the_workflow_invalid_content_does_neither() {
    // Scenario: valid and empty
    let r = rig(None, Env::default());
    assert!(r.service.copy("hello", 128, 300));
    assert!(r.service.upload("hello", 128, 300));
    assert!(!r.service.copy("", 128, 300));
    assert!(!r.service.upload("", 128, 300));
    assert_eq!(r.env.tasks.lock().unwrap().len(), 1);
    assert!(r.clipboard.read_image().unwrap().is_some());
}

/// Covers: [F-T-02]
#[test]
fn save_writes_png_jpeg_bmp_or_svg_by_the_extension() {
    // Scenario: each extension and an invalid text
    let r = rig(None, Env::default());
    // Every format is written
    for name in ["a.png", "a.jpg", "a.bmp", "a.svg"] {
        assert!(r.service.save("hello", 128, 300, &format!("/o/{name}")));
    }
    let head = |name: &str| r.fs.read(Path::new(&format!("/o/{name}"))).unwrap();
    assert_eq!(head("a.png")[..2], [0x89, 0x50]);
    assert_eq!(head("a.jpg")[..2], [0xff, 0xd8]);
    assert_eq!(head("a.bmp")[..2], [0x42, 0x4d]);
    assert!(String::from_utf8(head("a.svg")).unwrap().contains("<svg"));
    assert!(!r.service.save("", 128, 300, "/o/none.png"));
    assert!(r.fs.stat(Path::new("/o/none.png")).is_err());
}

/// Covers: [F-T-02]
#[test]
fn the_svg_has_a_size_a_white_background_and_a_dark_path() {
    // Scenario: structure of a generated SVG, and none for empty text
    let svg = sx_tools_data::qr::generate_qr_svg("hello", 200).unwrap();
    assert!(svg.contains("width=\"200\""));
    assert!(svg.contains("#ffffff"));
    assert!(svg.contains('M'));
    assert!(sx_tools_data::qr::generate_qr_svg("", 200).is_none());
}

/// Covers: [F-T-02]
#[test]
fn scans_codes_from_the_screen_a_region_and_a_file_a_cancelled_region_changes_nothing() {
    // Scenario: a generated code on the screen; region cancelled; file that cannot be read
    let code = code_image("https://example.com/a");
    let screen = rig(
        None,
        Env {
            screen: Some(code.clone()),
            ..Env::default()
        },
    );
    let found = screen.service.scan_screen().unwrap();
    assert_eq!(found.text, "https://example.com/a");
    assert_eq!((found.status, found.count), (QrStatusKey::DecodedOne, 1));
    assert!(screen.service.scan_region().is_none());
    let region = rig(
        None,
        Env {
            region: Some(code),
            ..Env::default()
        },
    );
    assert_eq!(region.service.scan_region().unwrap().count, 1);
    let blank = RgbaImage::new(10, 10, vec![255; 400]).unwrap();
    let none = rig(
        None,
        Env {
            screen: Some(blank),
            ..Env::default()
        },
    );
    let outcome = none.service.scan_screen().unwrap();
    assert_eq!((outcome.status, outcome.count), (QrStatusKey::NoQrCode, 0));
    // A file that is not there finds no code
    assert_eq!(
        screen.service.scan_image("/missing.png").status,
        QrStatusKey::NoQrCode
    );
}
