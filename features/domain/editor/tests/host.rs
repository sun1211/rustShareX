//! The editor's host services: save, save as, open, clipboard, print, pin, upload and the URL download. Ported from
//! `$TS apps/desktop/test/editor-host.test.ts` (the encoder is the Rust codec, so the host takes pixels, not bytes).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use sx_feature_editor::host::{
    DownloadError, EditorHost, EditorPlatform, EditorServices, SaveRequest, format_of_path, is_picture_path,
    save_format_of_path,
};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{
    Exchange, MemoryFileSystem, RecordingClipboard, RecordingPrinter, ReplayHttpClient, ScriptedDialogs,
};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;

/// What the services were asked for.
#[derive(Default)]
struct Calls {
    sizes: Vec<(u32, u32)>,
    actions: Vec<String>,
}

/// Services that record their calls and answer with the pattern path `/shots/2024-03/pattern.png`.
struct Services(Arc<Mutex<Calls>>);

impl EditorServices for Services {
    fn default_save_path(&self, width: u32, height: u32) -> String {
        self.0.lock().unwrap().sizes.push((width, height));
        "/shots/2024-03/pattern.png".to_owned()
    }

    fn pin(&self, image: &RgbaImage) -> bool {
        self.0
            .lock()
            .unwrap()
            .actions
            .push(format!("pin:{}", image.width()));
        true
    }

    fn upload(&self, png: &[u8]) {
        self.0
            .lock()
            .unwrap()
            .actions
            .push(format!("upload:{}", png.len() > 8));
    }

    fn print(&self, png: &[u8]) {
        self.0
            .lock()
            .unwrap()
            .actions
            .push(format!("print:{}", png.len() > 8));
    }
}

/// The fakes of one test.
struct Rig {
    host: EditorHost,
    fs: MemoryFileSystem,
    dialogs: ScriptedDialogs,
    clipboard: RecordingClipboard,
    printer: RecordingPrinter,
    calls: Arc<Mutex<Calls>>,
}

/// A host over in-memory platform pieces; `http` is the scripted network.
fn rig(http: Vec<Exchange>) -> Rig {
    let (fs, dialogs, clipboard, printer) = (
        MemoryFileSystem::new(),
        ScriptedDialogs::new(),
        RecordingClipboard::new(),
        RecordingPrinter::new(),
    );
    let calls = Arc::new(Mutex::new(Calls::default()));
    let platform = EditorPlatform {
        fs: Arc::new(fs.clone()),
        dialogs: Arc::new(dialogs.clone()),
        clipboard: Arc::new(clipboard.clone()),
        printer: Arc::new(printer.clone()),
        http: Arc::new(ReplayHttpClient::new(http)),
    };
    Rig {
        host: EditorHost::new(platform, Arc::new(Services(Arc::clone(&calls)))),
        fs,
        dialogs,
        clipboard,
        printer,
        calls,
    }
}

/// A flat 4 x 5 picture.
fn picture() -> RgbaImage {
    RgbaImage::new(4, 5, vec![120; 4 * 5 * 4]).unwrap()
}

/// The PNG bytes of a picture.
fn png_of(image: &RgbaImage) -> Vec<u8> {
    sx_feature_editor::session::encode_editor_image(image, "png").unwrap()
}

/// Covers: [F-ED-02][FS-14-02]
#[test]
fn formats_follow_the_extension_jpg_is_jpeg_and_unknown_reads_as_png() {
    let formats: Vec<&str> = ["a.PNG", "b.jpg", "c.jpeg", "d.tif", "e.xyz", "noext"]
        .iter()
        .map(|p| format_of_path(p))
        .collect();
    assert_eq!(formats, ["png", "jpeg", "jpeg", "tiff", "png", "png"]);
}

/// Covers: [F-ED-02][FS-14-02]
#[test]
fn save_writes_to_the_known_path_or_the_screenshots_folder_and_pattern_without_asking() {
    let t = rig(vec![]);
    let known = t
        .host
        .save_image(&SaveRequest {
            image: picture(),
            path: Some("/known/a.png".to_owned()),
            save_as: false,
        })
        .unwrap();
    assert_eq!(known.as_deref(), Some("/known/a.png"));
    let pattern = t
        .host
        .save_image(&SaveRequest {
            image: picture(),
            path: None,
            save_as: false,
        })
        .unwrap();
    assert_eq!(pattern.as_deref(), Some("/shots/2024-03/pattern.png"));
    // No dialog was shown and the picture size reached the name pattern
    assert!(t.dialogs.shown().is_empty());
    assert_eq!(t.calls.lock().unwrap().sizes, [(4, 5)]);
    // Both files are real PNGs on the fake disk
    for path in ["/known/a.png", "/shots/2024-03/pattern.png"] {
        let bytes = t.fs.read(Path::new(path)).unwrap();
        assert_eq!(bytes[1..4], *b"PNG", "{path}");
    }
}

/// Covers: [F-ED-02][FS-14-02]
#[test]
fn save_as_asks_starting_at_the_files_path_or_the_pattern_path() {
    let t = rig(vec![]);
    t.dialogs.answer_save(Some(PathBuf::from("/chosen/out.png")));
    t.dialogs.answer_save(Some(PathBuf::from("/chosen/out.png")));
    // Both starting points: the file and the pattern
    for path in [Some("/known/a.png".to_owned()), None] {
        let saved = t
            .host
            .save_image(&SaveRequest {
                image: picture(),
                path,
                save_as: true,
            })
            .unwrap();
        assert_eq!(saved.as_deref(), Some("/chosen/out.png"));
    }
    let shown = t.dialogs.shown();
    // The first dialog starts in the file's folder with its name, the second at the pattern path
    assert_eq!(shown[0].directory.as_deref(), Some(Path::new("/known")));
    assert_eq!(shown[0].file_name.as_deref(), Some("a.png"));
    assert_eq!(shown[1].directory.as_deref(), Some(Path::new("/shots/2024-03")));
    assert_eq!(shown[1].file_name.as_deref(), Some("pattern.png"));
}

/// Covers: [F-ED-03]
#[test]
fn the_chosen_extension_decides_the_encoder() {
    let t = rig(vec![]);
    t.dialogs.answer_save(Some(PathBuf::from("/chosen/out.JPG")));
    t.host
        .save_image(&SaveRequest {
            image: picture(),
            path: None,
            save_as: true,
        })
        .unwrap();
    let jpg = t.fs.read(Path::new("/chosen/out.JPG")).unwrap();
    // A JPEG starts with FF D8
    assert_eq!(jpg[..2], [0xFF, 0xD8]);
    t.host
        .save_image(&SaveRequest {
            image: picture(),
            path: Some("/k/b.png".to_owned()),
            save_as: false,
        })
        .unwrap();
    assert_eq!(t.fs.read(Path::new("/k/b.png")).unwrap(), png_of(&picture()));
    let formats: Vec<&str> = ["a.png", "a.jpe", "a.jfif", "a.gif", "a.BMP", "a.webp"]
        .iter()
        .map(|p| save_format_of_path(p))
        .collect();
    assert_eq!(formats, ["png", "jpeg", "jpeg", "gif", "bmp", "png"]);
}

/// Covers: [F-ED-02]
#[test]
fn a_cancelled_save_dialog_writes_nothing() {
    let t = rig(vec![]);
    let saved = t
        .host
        .save_image(&SaveRequest {
            image: picture(),
            path: None,
            save_as: true,
        })
        .unwrap();
    assert_eq!(saved, None);
    assert!(!t.fs.exists(Path::new("/shots/2024-03/pattern.png")));
}

/// Covers: [F-ED-02]
#[test]
fn a_failing_disk_is_an_error_not_a_lost_picture_message() {
    let t = rig(vec![]);
    t.fs.set_failing(true);
    let error = t.host.save_image(&SaveRequest {
        image: picture(),
        path: Some("/k/b.png".to_owned()),
        save_as: false,
    });
    assert!(error.is_err());
}

/// Covers: [F-ED-02]
#[test]
fn open_reads_the_chosen_file_and_cancelling_or_a_missing_recent_file_answers_nothing() {
    let t = rig(vec![]);
    t.fs.seed(Path::new("/p/pic.png"), &png_of(&picture()));
    t.fs.seed(Path::new("/r/ok.png"), &png_of(&picture()));
    t.dialogs.answer_open(vec![PathBuf::from("/p/pic.png")]);
    let opened = t.host.open_file().unwrap();
    assert_eq!(opened.path.as_deref(), Some("/p/pic.png"));
    assert_eq!((opened.image.width(), opened.image.height()), (4, 5));
    // The user cancelled the picker
    assert!(t.host.open_file().is_none());
    assert!(t.host.read_file("/r/ok.png").is_some());
    assert!(t.host.read_file("/gone.png").is_none());
}

/// Covers: [F-ED-02]
#[test]
fn copy_goes_to_the_clipboard_and_paste_reads_a_clipboard_picture_or_nothing() {
    let t = rig(vec![]);
    // Nothing on the clipboard yet
    assert!(t.host.read_clipboard_image().is_none());
    t.host.copy_image(&picture()).unwrap();
    let pasted = t.host.read_clipboard_image().unwrap();
    assert_eq!((pasted.image.width(), pasted.image.height()), (4, 5));
    assert_eq!(pasted.path, None);
    // The clipboard now holds the PNG the editor wrote
    assert!(t.clipboard.read_image().unwrap().is_some());
}

/// Covers: [F-ED-02]
#[test]
fn paste_prefers_a_copied_picture_file_over_the_bitmap_skipping_non_pictures_and_missing_files() {
    let t = rig(vec![]);
    t.fs.seed(
        Path::new("/d/shot.JPG"),
        &sx_feature_editor::session::encode_editor_image(&picture(), "jpeg").unwrap(),
    );
    t.clipboard
        .write_image(&png_of(&RgbaImage::new(2, 2, vec![9; 16]).unwrap()))
        .unwrap();
    t.clipboard
        .write_files(&[PathBuf::from("/d/notes.txt"), PathBuf::from("/d/shot.JPG")])
        .unwrap();
    // The picture file wins over the bitmap (a text file before it is skipped)
    let pasted = t.host.read_clipboard_image().unwrap();
    assert_eq!(pasted.path.as_deref(), Some("/d/shot.JPG"));
    assert_eq!((pasted.image.width(), pasted.image.height()), (4, 5));
    // The copied file was deleted since: nothing is read from it
    t.clipboard.write_files(&[PathBuf::from("/d/gone.png")]).unwrap();
    assert!(t.host.read_clipboard_image().is_none());
}

/// Covers: [F-ED-02]
#[test]
fn reads_picture_files_only_so_a_path_cannot_read_any_file() {
    // Set up, act, then check the result
    let t = rig(vec![]);
    t.fs.seed(Path::new("/pics/a.PNG"), &png_of(&picture()));
    t.fs.seed(Path::new("/etc/passwd"), b"root:x:0:0");
    t.fs.seed(Path::new("/home/u/.ssh/id_rsa"), b"secret");
    assert!(t.host.read_file("/pics/a.PNG").is_some());
    assert!(t.host.read_file("/etc/passwd").is_none());
    assert!(t.host.read_file("/home/u/.ssh/id_rsa").is_none());
    assert!(is_picture_path("x.webp") && !is_picture_path("x.txt"));
}

/// Covers: [F-ED-03]
#[test]
fn print_pin_upload_and_the_url_download_reach_their_services() {
    let png = png_of(&picture());
    let t = rig(vec![Exchange::ok("GET", "https://example.com/a.png", 200, &png)]);
    t.host.print_image(&picture()).unwrap();
    // The print service (the options window) decides, so the host does not print itself
    assert_eq!(t.printer.jobs().len(), 0);
    assert!(t.host.pin_image(&picture()));
    t.host.upload_image(&picture()).unwrap();
    let downloaded = t.host.download_image("https://example.com/a.png").unwrap();
    assert_eq!((downloaded.image.width(), downloaded.image.height()), (4, 5));
    assert_eq!(
        t.calls.lock().unwrap().actions,
        ["print:true", "pin:4", "upload:true"]
    );
    // The URL box is prefilled from the clipboard text
    t.clipboard.write_text("https://example.com/a.png").unwrap();
    assert_eq!(
        t.host.read_clipboard_text().as_deref(),
        Some("https://example.com/a.png")
    );
}

/// Covers: [F-ED-02]
#[test]
fn a_download_that_is_not_an_http_url_a_picture_or_reachable_names_what_went_wrong() {
    let t = rig(vec![
        Exchange::ok("GET", "https://example.com/page", 200, b"<html>"),
        Exchange::ok("GET", "https://example.com/missing.png", 404, b""),
    ]);
    // Only http and https are fetched, and nothing is sent for anything else
    assert_eq!(
        t.host.download_image("ftp://example.com/a.png").unwrap_err(),
        DownloadError::InvalidUrl
    );
    assert_eq!(
        t.host.download_image("not a url").unwrap_err(),
        DownloadError::InvalidUrl
    );
    // A page is not a picture
    assert_eq!(
        t.host.download_image("https://example.com/page").unwrap_err(),
        DownloadError::NotAnImage
    );
    // A failing status is reported with the status
    assert_eq!(
        t.host
            .download_image("https://example.com/missing.png")
            .unwrap_err(),
        DownloadError::Failed("Response status code does not indicate success: 404.".to_owned())
    );
}
