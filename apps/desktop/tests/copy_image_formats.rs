//! The command `clipboard.copy_image` (the History window's "Copy image" and the toast's "copy image" button) puts a PNG of
//! the picture file on the clipboard, whatever the picture's format is (BUG-13).
//!
//! Bug: the command wrote the file's raw bytes and the clipboard write takes PNG only (`Clipboard::write_image`), so a JPG, GIF
//! or BMP file was silently not copied; only a PNG file worked.
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `ClipboardHelpers`):
//! - Original `ShareX.HelpersLib/Helpers/ClipboardHelpers.cs:107-126` `CopyImageFromFile(path)`: only an existing file;
//!   `SkiaImageHelpers.LoadImage(path)` decodes it, whatever its format, and `CopyImage(bmp, fileName)` (`:67-88`) puts the
//!   decoded picture on the clipboard as a PNG (plus a DIB). A file that cannot be decoded is caught and the call answers
//!   `false`: nothing is copied, no exception reaches the caller. (`UploadInfoManager`, `HistoryWindow`, `ImageHistoryWindow`
//!   and `NotificationWindow` all call it.)
//! - `$TS` `packages/core/src/services/clipboard-service.ts:47` `copyImage: (image) => clipboard.writeImage(image.bytes)` and
//!   the toast hook `apps/desktop/src/main/index.ts:521` pass the file's raw bytes on as they are, so `$TS` has no conversion
//!   of its own: it does not say a JPG should stay uncopied, and the original is the reference for the other formats.
//!   The history e2e `apps/desktop/e2e/history-actions.test.ts:307` and the toast e2e `task-toast-actions.test.ts:127`
//!   ("CopyImageToClipboard puts the picture on the clipboard") expect the picture on the clipboard.
//! - The Rust contract `crates/platform/src/clipboard.rs:33` `Clipboard::write_image(png)`: the clipboard holds a PNG, so the
//!   copy must hand it a PNG with the file's pixels. The sibling menu action `copy-image` of `tasks.action`
//!   (`features/domain/tasks/src/commands/menu_actions.rs`, `png_of`) already converts, so the same file copies from the
//!   main window's menu and not from the History window.
//!
//! Real: `compose()`, the real `clipboard.copy_image` command and its effect. Faked, at the OS boundary only: the file system
//! (in memory) and the clipboard (which refuses bytes that are no PNG, as the macOS one does).
//!
//! Covers: [F-PIPE-02] [FS-06-09] [FS-17-07]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sharex_desktop::compose::{Composed, compose};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_codecs::gif::encode_gif;
use sx_codecs::{BmpBitDepth, JpegOptions, JpegSubsampling, PngOptions, encode_bmp, encode_jpeg, encode_png};
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore, RecordingClipboard};
use sx_raster::RgbaImage;

/// What the clipboard held before the copy: only a copy of a picture can replace it.
const BEFORE: &str = "before";
/// Red, green, blue and yellow, the four quadrants of the test picture.
const RED: [u8; 4] = [220, 20, 20, 255];
const GREEN: [u8; 4] = [10, 200, 30, 255];
const BLUE: [u8; 4] = [20, 40, 230, 255];
const YELLOW: [u8; 4] = [240, 220, 20, 255];

/// A 16 x 16 picture of four 8 x 8 quadrants: red top left, green top right, blue bottom left, yellow bottom right.
fn quadrants() -> RgbaImage {
    let mut data = Vec::with_capacity(16 * 16 * 4);
    // Row by row, left to right: the colour follows the quadrant the pixel is in
    for y in 0..16 {
        for x in 0..16 {
            // The quadrant of the pixel: left or right half, top or bottom half
            data.extend(match (x < 8, y < 8) {
                (true, true) => RED,
                (false, true) => GREEN,
                (true, false) => BLUE,
                (false, false) => YELLOW,
            });
        }
    }
    RgbaImage::new(16, 16, data).unwrap()
}

/// The pixels to check, with the colour the file has there: the middle of every quadrant (a lossy format blurs the edges).
fn quadrant_samples() -> Vec<((u32, u32), [u8; 4])> {
    vec![
        ((4, 4), RED),
        ((12, 4), GREEN),
        ((4, 12), BLUE),
        ((12, 12), YELLOW),
    ]
}

/// Decodes a PNG into its size and RGBA bytes; `None` when the bytes are no PNG.
fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut reader = png::Decoder::new(bytes).read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(info.buffer_size());
    // The encoder writes RGB for an opaque picture and RGBA otherwise; both are read as RGBA
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        // Other colour types are not what the encoder writes
        png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha | png::ColorType::Indexed => return None,
    };
    Some((info.width, info.height, rgba))
}

/// The composed app on fakes, the way `main` builds it, with the clipboard and the file system the tests look at.
struct App {
    composed: Composed,
    fs: MemoryFileSystem,
    clipboard: RecordingClipboard,
}

impl App {
    /// Starts the app and puts text on the clipboard.
    fn start() -> Self {
        let fs = MemoryFileSystem::new();
        let clipboard = RecordingClipboard::new();
        let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/root")));
        // The settings save splits secrets off first, so a secret store must exist
        platform.secure_store = Arc::new(MemorySecureStore::new());
        platform.clipboard = Arc::new(clipboard.clone());
        let mut composed = compose(platform, Path::new("/root/personal"), &|_| None).expect("compose");
        // The runtime the shell attaches in `Shell::new`: effects run through it
        let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
            .expect("start the runtime");
        composed.dispatcher.attach_runtime(runtime);
        composed
            .dispatcher
            .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
            .expect("load the settings");
        // The clipboard holds something else first, so only a copy can change it
        clipboard.write_text(BEFORE).unwrap();
        Self {
            composed,
            fs,
            clipboard,
        }
    }

    /// Runs what the app has queued until nothing runs: the copy is an effect of the command.
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        // Each pass handles what has arrived; handled commands may start more work
        loop {
            // Effects run on one worker; once it answered, their completions are in the inbox
            if let Some(runtime) = self.composed.dispatcher.runtime() {
                runtime.effects.flush();
            }
            // New commands ran: their jobs and effects may need another pass
            if !self.composed.dispatcher.pump(256).is_empty() {
                continue;
            }
            let running = self
                .composed
                .dispatcher
                .runtime()
                .map_or(0, |runtime| runtime.jobs.running_count());
            // Nothing arrived and nothing runs: settled
            if running == 0 {
                break;
            }
            assert!(Instant::now() < deadline, "{running} jobs did not finish");
            // A job is still on its pool: wait a moment for its completion
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Runs a command as the UI sends it and settles; the command must be accepted.
    fn run(&mut self, id: &str, params: serde_json::Value) {
        self.composed
            .dispatcher
            .dispatch(Request::new(id, Origin::Ui).params(params))
            .unwrap_or_else(|e| panic!("{id} failed: {e:?}"));
        self.settle();
    }

    /// Puts `bytes` at `path` and sends `clipboard.copy_image` for it, as the History window and the toast do.
    fn copy(&mut self, path: &str, bytes: &[u8]) {
        self.fs.seed(Path::new(path), bytes);
        self.copy_existing(path);
    }

    /// Sends `clipboard.copy_image` for `path` (the file may not exist) and runs its effect.
    fn copy_existing(&mut self, path: &str) {
        // The command itself is accepted; what it does to the clipboard is the effect
        self.run("clipboard.copy_image", json!({ "filePath": path }));
    }

    /// The picture on the clipboard decoded as a PNG: size and RGBA; `None` when there is none or it is no PNG.
    fn clipboard_picture(&self) -> Option<(u32, u32, Vec<u8>)> {
        self.clipboard
            .read_image()
            .unwrap()
            .and_then(|image| decode_png(&image.bytes))
    }
}

/// Whether two colours differ by at most `tolerance` in every channel (JPEG and GIF are lossy).
fn near(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tolerance)
}

/// What is wrong with the clipboard's picture: `None` when it is a PNG of `size` whose pixels at `samples` match within
/// `tolerance`, else a text that says what was found.
fn picture_problem(
    app: &App,
    size: (u32, u32),
    samples: &[((u32, u32), [u8; 4])],
    tolerance: u8,
) -> Option<String> {
    // The clipboard must hold a picture that decodes as a PNG
    let Some(picture) = app.clipboard_picture() else {
        return Some(format!(
            "no PNG on the clipboard (text: {:?}, files: {:?}, kinds written: {:?})",
            app.clipboard.read_text().unwrap(),
            app.clipboard.read_files().unwrap(),
            app.clipboard.writes()
        ));
    };
    // The size is the file's size
    if (picture.0, picture.1) != size {
        return Some(format!(
            "picture is {}x{}, wanted {}x{}",
            picture.0, picture.1, size.0, size.1
        ));
    }
    // Each sampled pixel is the file's colour
    for ((x, y), want) in samples {
        let at = ((y * picture.0 + x) * 4) as usize;
        let got = [
            picture.2[at],
            picture.2[at + 1],
            picture.2[at + 2],
            picture.2[at + 3],
        ];
        // A pixel of another colour names where it is
        if !near(got, *want, tolerance) {
            return Some(format!("pixel ({x}, {y}) is {got:?}, wanted {want:?}"));
        }
    }
    None
}

/// Covers: [F-PIPE-02] [FS-06-09] [FS-17-07]
/// Control (green today, proves the rig): a PNG file is copied, as a PNG with the file's exact pixels.
#[test]
fn control_a_png_file_is_copied_as_a_png_of_its_pixels() {
    // 1. A PNG file of the four quadrants
    let mut app = App::start();
    let png = encode_png(&quadrants(), &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    // 2. The history window's copy
    app.copy("/pics/shot.png", &png);
    // 3. The clipboard holds the 16 x 16 picture with the exact colours
    assert_eq!(picture_problem(&app, (16, 16), &quadrant_samples(), 0), None);
}

/// The picture files of the formats other than PNG, as (what the case is, the file name, the file's bytes, the tolerance of a
/// colour). A file is recognised by its content, not by its name, so the last one is JPEG bytes in a file named `.png`. The BMP is
/// lossless (exact pixels); JPEG and GIF are lossy or palette formats (a few levels of tolerance).
fn other_format_files() -> Vec<(&'static str, &'static str, Vec<u8>, u8)> {
    let picture = quadrants();
    let jpeg = encode_jpeg(
        &picture,
        &JpegOptions {
            quality: 100,
            subsampling: JpegSubsampling::S444,
        },
    );
    vec![
        (
            "BMP",
            "/pics/shot.bmp",
            encode_bmp(&picture, BmpBitDepth::Bit24),
            0,
        ),
        ("JPEG", "/pics/shot.jpg", jpeg.clone(), 8),
        (
            "GIF",
            "/pics/shot.gif",
            encode_gif(&picture, "Adaptive").unwrap(),
            8,
        ),
        // The name says PNG, the content is a JPEG
        ("JPEG named .png", "/pics/photo.png", jpeg, 8),
    ]
}

/// Covers: [F-PIPE-02] [FS-06-09] [FS-17-07]
/// Control (green today, proves the files and the expected pixels): the menu action `copy-image` of `tasks.action` already
/// copies each of these files as a PNG of its pixels, so the files are valid pictures and the colours are what a decoder finds.
#[test]
fn control_the_menu_action_copy_image_copies_each_of_these_files() {
    let mut failures = Vec::new();
    // One fresh app per case so that one failure cannot hide another
    for (what, path, bytes, tolerance) in other_format_files() {
        let mut app = App::start();
        // A finished task of the file, as the main window lists it
        app.fs.seed(Path::new(path), &bytes);
        app.run(
            "tasks.start_file",
            json!({ "task": 1, "path": path, "upload": false }),
        );
        // The menu's copy of the picture of task 1
        app.run("tasks.action", json!({ "action": "copy-image", "ids": [1] }));
        // The clipboard must hold the 16 x 16 picture of the file
        if let Some(problem) = picture_problem(&app, (16, 16), &quadrant_samples(), tolerance) {
            failures.push(format!("{what}: {problem}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of 4 files not copied:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Covers: [F-PIPE-02] [FS-06-09] [FS-17-07]
/// Bug (BUG-13): a BMP, JPEG or GIF file was not copied by `clipboard.copy_image` (the clipboard kept the text). Spec
/// (`ClipboardHelpers.CopyImageFromFile` `:107-126`): the file is decoded, whatever its format, and the picture is put on the
/// clipboard as a PNG. The same four files as the control above.
#[test]
fn a_bmp_jpeg_or_gif_file_is_copied_as_a_png_of_its_pixels() {
    let mut failures = Vec::new();
    // One fresh app per case so that one failure cannot hide another
    for (what, path, bytes, tolerance) in other_format_files() {
        let mut app = App::start();
        app.copy(path, &bytes);
        // The clipboard must hold the 16 x 16 picture of the file
        if let Some(problem) = picture_problem(&app, (16, 16), &quadrant_samples(), tolerance) {
            failures.push(format!("{what}: {problem}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of 4 files not copied:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Covers: [F-PIPE-02] [FS-06-09] [FS-17-07]
/// Boundary (spec as above): a one pixel picture of another format is copied as a one pixel PNG with that colour.
#[test]
fn a_one_pixel_bmp_file_is_copied_as_a_one_pixel_png() {
    // 1. A 1 x 1 BMP of one colour, as a finished task of the main window
    let mut app = App::start();
    let pixel = RgbaImage::new(1, 1, GREEN.to_vec()).unwrap();
    let bmp = encode_bmp(&pixel, BmpBitDepth::Bit24);
    app.fs.seed(Path::new("/pics/dot.bmp"), &bmp);
    app.run(
        "tasks.start_file",
        json!({ "task": 1, "path": "/pics/dot.bmp", "upload": false }),
    );
    // 2. Precondition: the menu action copies this file as the 1 x 1 PNG, so the file and the expected colour are right
    app.run("tasks.action", json!({ "action": "copy-image", "ids": [1] }));
    assert_eq!(
        picture_problem(&app, (1, 1), &[((0, 0), GREEN)], 0),
        None,
        "the menu action"
    );
    // 3. The clipboard holds text again, then the History window's copy of the same file
    app.clipboard.write_text(BEFORE).unwrap();
    app.copy("/pics/dot.bmp", &bmp);
    // 4. The clipboard holds the 1 x 1 PNG with that colour
    assert_eq!(
        picture_problem(&app, (1, 1), &[((0, 0), GREEN)], 0),
        None,
        "clipboard.copy_image"
    );
}

/// Covers: [F-PIPE-02] [FS-06-09] [FS-17-07]
/// Failure paths (spec `CopyImageFromFile:107-126`, a missing or undecodable file answers false and copies nothing): a file
/// that is gone, an empty file, a text file named `.jpg` and a truncated JPEG leave the clipboard as it was, and the command
/// still returns (no error reaches the window). Green today and must stay green when a decode step is added.
#[test]
fn a_file_that_is_gone_or_is_no_picture_copies_nothing_and_keeps_the_clipboard() {
    let jpeg = encode_jpeg(&quadrants(), &JpegOptions::default());
    // A JPEG cut after its first 40 bytes: the header is there, the picture is not
    let truncated = jpeg[..40].to_vec();
    let mut failures = Vec::new();
    // (what the case is, the file name, the file's bytes, `None` when the file does not exist)
    let cases: Vec<(&str, &str, Option<Vec<u8>>)> = vec![
        ("file is gone", "/pics/gone.jpg", None),
        ("empty file", "/pics/empty.bmp", Some(Vec::new())),
        (
            "text named .jpg",
            "/pics/notes.jpg",
            Some(b"this is not a picture".to_vec()),
        ),
        ("truncated JPEG", "/pics/cut.jpg", Some(truncated)),
    ];
    // One fresh app per case
    for (what, path, bytes) in cases {
        let mut app = App::start();
        // A file that exists is seeded; a missing one is only named
        match bytes {
            Some(bytes) => app.copy(path, &bytes),
            None => app.copy_existing(path),
        }
        // The clipboard still holds the text and no picture
        let (text, picture) = (
            app.clipboard.read_text().unwrap(),
            app.clipboard.read_image().unwrap(),
        );
        // Anything else names what the copy did
        if text.as_deref() != Some(BEFORE) || picture.is_some() {
            failures.push(format!(
                "{what}: clipboard text {text:?}, picture present: {}",
                picture.is_some()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of 4 cases changed the clipboard:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
