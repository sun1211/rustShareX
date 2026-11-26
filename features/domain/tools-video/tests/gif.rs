//! The GIF maker and trimmer on the test kernel with an in-memory file system and a fake raster.
//!
//! The GIF bytes are hand-made blocks with a dummy LZW payload (the same builder as `libs/tools-data/tests/gif.rs`):
//! the byte-level parser reads only the block structure.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::image::RgbaImage;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_tools_video::gif::{GifState, GifTools, MakerStatusView, TrimStatusView};
use sx_feature_tools_video::handles::{GifRaster, RasterError};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, robustness};
use sx_platform::fake::MemoryFileSystem;
use sx_tools_data::gif::parse_gif;

/// One frame of a hand-made GIF: delay in centiseconds, packed graphic-control byte, rectangle.
struct RawFrame {
    delay: u16,
    packed: u8,
    rect: [u8; 4],
}

/// A frame covering the 8x8 screen.
fn frame(delay: u16) -> RawFrame {
    RawFrame {
        delay,
        packed: 0,
        rect: [0, 0, 8, 8],
    }
}

/// Graphic control, image descriptor, LZW size, one data sub-block, terminator.
fn frame_bytes(f: &RawFrame) -> Vec<u8> {
    let [left, top, width, height] = f.rect;
    vec![
        0x21,
        0xf9,
        4,
        f.packed,
        (f.delay & 0xff) as u8,
        (f.delay >> 8) as u8,
        0,
        0,
        0x2c,
        left,
        0,
        top,
        0,
        width,
        0,
        height,
        0,
        0,
        2,
        1,
        0x44,
        0,
    ]
}

/// An 8x8 GIF with no color tables.
fn raw_gif(frames: &[RawFrame], extra: &[u8]) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    // Header, then the 8x8 screen descriptor, then the extra blocks.
    out.extend([8, 0, 8, 0, 0, 0, 0]);
    out.extend(extra);
    // Each frame follows in order.
    for f in frames {
        out.extend(frame_bytes(f));
    }
    out.push(0x3b);
    out
}

/// Delays 10, 20, 30 cs with a loop block.
fn three_frames() -> Vec<u8> {
    let mut loop_block = vec![0x21, 0xff, 11];
    loop_block.extend(b"NETSCAPE2.0");
    loop_block.extend([3, 1, 3, 0, 0]);
    raw_gif(&[frame(10), frame(20), frame(30)], &loop_block)
}

/// Decodes to one 1x1 picture per frame, encodes to a marked byte string.
struct FakeRaster;

impl GifRaster for FakeRaster {
    fn decode(&self, gif: &[u8]) -> Result<Vec<RgbaImage>, RasterError> {
        let parsed = parse_gif(gif).map_err(|_| RasterError("decode".into()))?;
        Ok((0..parsed.frames.len())
            .map(|i| RgbaImage {
                width: 1,
                height: 1,
                data: Arc::from(vec![i as u8, 0, 0, 255]),
            })
            .collect())
    }

    fn encode(
        &self,
        frames: &[RgbaImage],
        delays_cs: &[u32],
        _looped: bool,
        _repeat: u32,
    ) -> Result<Vec<u8>, RasterError> {
        // The marker lists the delays that were kept.
        Ok(format!("ENC:{}:{delays_cs:?}", frames.len()).into_bytes())
    }

    fn make(
        &self,
        images: &[Vec<u8>],
        delay_ms: u32,
        looped: bool,
        repeat: u32,
    ) -> Result<Vec<u8>, RasterError> {
        Ok(format!("MADE:{}:{delay_ms}:{looped}:{repeat}", images.len()).into_bytes())
    }

    fn preview(&self, images: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, RasterError> {
        Ok(images.to_vec())
    }

    fn png(&self, frame: &RgbaImage) -> Result<Vec<u8>, RasterError> {
        Ok(frame.data.to_vec())
    }
}

struct Rig {
    k: TestKernel,
    fs: MemoryFileSystem,
    tools: Arc<sx_feature_tools_video::gif::GifEnvData>,
}

impl Rig {
    fn new() -> Self {
        // The file system is shared between the kernel's feature and the test.
        let fs = MemoryFileSystem::new();
        let feature = GifTools::new(Arc::new(fs.clone()), Arc::new(FakeRaster));
        // The handle serves the pictures of the windows.
        let tools = feature.handle();
        let k = TestKernel::with(KernelBuilder::new().add(feature))
            .start()
            .unwrap();
        Self { k, fs, tools }
    }

    fn ui(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    fn state(&self) -> GifState {
        self.k.view().get::<GifState>().unwrap().clone()
    }

    /// Seeds `/g/in.gif` and opens it.
    fn open(&mut self, bytes: &[u8]) {
        self.fs.seed(Path::new("/g/in.gif"), bytes);
        self.ui("gif_tools.open", json!({ "path": "/g/in.gif" }));
    }

    fn file(&self, path: &str) -> Vec<u8> {
        use sx_platform::fs::FileSystem;
        self.fs.read(Path::new(path)).unwrap()
    }
}

/// Covers: [F-T-23]
#[test]
fn opening_selects_all_frames_and_serves_their_pictures() {
    // Three frames, 60 cs long: all selected; frame(i) is the PNG, an index past the end is None.
    let mut r = Rig::new();
    r.open(&three_frames());
    let s = r.state();
    assert!(s.opened);
    assert_eq!((s.frame_count, s.first, s.end_exclusive), (3, 0, 3));
    assert!((s.duration - 0.6).abs() < 1e-9);
    assert_eq!(r.tools.frame(1), Some(vec![1, 0, 0, 255]));
    assert_eq!(r.tools.frame(3), None);
}

/// Covers: [F-T-23]
#[test]
fn invalid_and_unsupported_gifs_are_reported() {
    // Text is not a GIF; a failed open keeps the window closed.
    let mut r = Rig::new();
    r.open(b"not a gif at all");
    assert!(!r.state().opened);
    assert_eq!(
        r.state().trim_status,
        TrimStatusView::Failed {
            message: "This is not a valid animated GIF.".into()
        }
    );
    assert_eq!(r.tools.frame(0), None);
}

/// Covers: [F-T-23]
#[test]
fn a_lossless_cut_copies_the_frames_with_their_delays() {
    // Frames 1..3 keep their delays 20 and 30; the file lands through a temporary file.
    let mut r = Rig::new();
    r.open(&three_frames());
    r.ui("gif_tools.select_frames", json!({ "first": 1 }));
    r.ui("gif_tools.set_trim_output", json!({ "path": "/g/out.gif" }));
    assert_eq!(r.ui("gif_tools.trim", json!({}))["started"], true);
    assert_eq!(r.state().trim_status, TrimStatusView::Saved);
    let cut = parse_gif(&r.file("/g/out.gif")).unwrap();
    let delays: Vec<u16> = cut.frames.iter().map(|f| f.delay).collect();
    assert_eq!(delays, vec![20, 30]);
}

/// Covers: [F-T-23]
#[test]
fn a_reencoded_cut_keeps_the_original_delays_of_the_range() {
    // The raster is asked for frames 0..2 with delays 10 and 20.
    let mut r = Rig::new();
    r.open(&three_frames());
    r.ui("gif_tools.select_frames", json!({ "last": 1 }));
    r.ui("gif_tools.set_reencode", json!({ "reencode": true }));
    r.ui("gif_tools.set_trim_output", json!({ "path": "/g/out.gif" }));
    r.ui("gif_tools.trim", json!({}));
    assert_eq!(r.file("/g/out.gif"), b"ENC:2:[10, 20]".to_vec());
}

/// Covers: [F-T-23]
#[test]
fn guards_refuse_before_anything_is_written() {
    // Overwriting the source and a wrong extension are refused with the service's messages.
    let mut r = Rig::new();
    r.open(&three_frames());
    let before = r.file("/g/in.gif");
    r.ui("gif_tools.set_trim_output", json!({ "path": "/g/in.gif" }));
    r.ui("gif_tools.trim", json!({}));
    assert_eq!(
        r.state().trim_status,
        TrimStatusView::Failed {
            message: "Choose a different file name; the original GIF is never overwritten.".into()
        }
    );
    assert_eq!(r.file("/g/in.gif"), before);
    r.ui("gif_tools.set_trim_output", json!({ "path": "/g/out.png" }));
    r.ui("gif_tools.trim", json!({}));
    assert_eq!(
        r.state().trim_status,
        TrimStatusView::Failed {
            message: "The output file must be a .gif file.".into()
        }
    );
    assert!(!r.fs.exists(Path::new("/g/out.png")));
}

/// Covers: [F-T-23]
#[test]
fn selection_never_becomes_empty_and_cancel_when_idle_does_nothing() {
    // The end moves past the start; times snap to frame boundaries; cancel without a run is a no-op.
    let mut r = Rig::new();
    r.open(&three_frames());
    r.ui("gif_tools.select_frames", json!({ "first": 2, "last": 0 }));
    let s = r.state();
    assert!(s.end_exclusive > s.first);
    let times = r.ui("gif_tools.select_times", json!({ "start": 0.1, "end": 0.3 }));
    assert_eq!(times["start"], 0.1);
    assert_eq!(r.state().first, 1);
    assert_eq!(r.ui("gif_tools.cancel_trim", json!({}))["cancelled"], false);
    assert!(
        r.k.dispatch_as(
            Origin::Ui,
            "gif_tools.select_times",
            json!({ "start": "x", "end": 1 })
        )
        .is_err()
    );
}

/// Covers: [F-T-23]
#[test]
fn the_animated_gif_trimmer_job_opens_the_window() {
    // The tools-menu job reaches the window command.
    let mut r = Rig::new();
    assert!(
        r.k.dispatcher()
            .registry()
            .handler_for(JobKind::AnimatedGifTrimmer)
            .is_some()
    );
    r.ui("gif_tools.open_window", json!({}));
    assert_eq!(r.state().window_opens, 1);
}

/// Covers: [F-T-22]
#[test]
fn the_maker_validates_in_the_original_order_with_its_messages() {
    // One image, then a small delay, then a negative repeat: each is refused and nothing is written.
    let mut r = Rig::new();
    r.fs.seed(Path::new("/g/a.png"), b"a");
    r.fs.seed(Path::new("/g/b.png"), b"b");
    r.ui("gif_tools.add_images", json!({ "paths": ["/g/a.png"] }));
    r.ui("gif_tools.create", json!({}));
    assert_eq!(
        r.state().maker_status,
        MakerStatusView::Failed {
            message: "Add at least two images.".into()
        }
    );
    r.ui("gif_tools.add_images", json!({ "paths": ["/g/b.png"] }));
    r.ui("gif_tools.create", json!({ "delay": 9 }));
    assert_eq!(
        r.state().maker_status,
        MakerStatusView::Failed {
            message: "The frame delay must be at least 10 ms.".into()
        }
    );
    r.ui("gif_tools.create", json!({ "repeatCount": -1 }));
    assert_eq!(
        r.state().maker_status,
        MakerStatusView::Failed {
            message: "The repeat count cannot be negative.".into()
        }
    );
    assert!(!r.fs.exists(Path::new("/g/a.gif")));
}

/// Covers: [F-T-22]
#[test]
fn the_maker_names_the_output_after_the_first_image_and_writes_through_the_raster() {
    // a.png + b.png → /g/a.gif with the chosen delay; the reorder moves b first.
    let mut r = Rig::new();
    r.fs.seed(Path::new("/g/a.png"), b"a");
    r.fs.seed(Path::new("/g/b.png"), b"b");
    r.ui(
        "gif_tools.add_images",
        json!({ "paths": ["/g/a.png", "/g/b.png"] }),
    );
    assert_eq!(r.state().maker_output, "/g/a.gif");
    r.ui(
        "gif_tools.configure",
        json!({ "delay": 250, "looped": false, "repeatCount": 3 }),
    );
    r.ui("gif_tools.create", json!({}));
    assert_eq!(r.state().maker_status, MakerStatusView::Created);
    assert_eq!(r.file("/g/a.gif"), b"MADE:2:250:false:3".to_vec());
    // A preview shows both frames.
    r.ui("gif_tools.preview", json!({}));
    assert_eq!(r.state().preview_count, 2);
    assert_eq!(r.tools.preview_frames(), vec![b"a".to_vec(), b"b".to_vec()]);
    r.ui("gif_tools.move_image", json!({ "index": 1, "direction": -1 }));
    r.ui("gif_tools.remove_image", json!({ "index": 5 }));
    assert_eq!(r.state().image_count, 2);
}

/// Covers: [F-T-22]
#[test]
fn a_missing_image_fails_the_creation_without_a_file() {
    // The second image does not exist.
    let mut r = Rig::new();
    r.fs.seed(Path::new("/g/a.png"), b"a");
    r.ui(
        "gif_tools.add_images",
        json!({ "paths": ["/g/a.png", "/g/missing.png"] }),
    );
    r.ui("gif_tools.create", json!({}));
    assert!(matches!(r.state().maker_status, MakerStatusView::Failed { .. }));
    assert!(!r.fs.exists(Path::new("/g/a.gif")));
}

/// Covers: [F-T-22]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    // Every command, every origin, junk shapes.
    let mut r = Rig::new();
    let report = robustness::run(&mut r.k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    assert_eq!(
        report.dispatched,
        r.k.registry_len() * Origin::ALL.len() * robustness::junk_params().len()
    );
}
