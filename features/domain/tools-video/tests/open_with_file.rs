//! R-10: the jobs `VideoTrimmer`, `AnimatedGifTrimmer` and `VideoConverter` carry a file, and the window opens on it.
//!
//! Spec (`docs/flow/04-job-dispatch.md`, card R-10 in `docs/plan/v3/08-task-cards.md`): "`VideoConverter` | window with
//! input", "`VideoTrimmer` | window with input", "`AnimatedGifTrimmer` | window with input". The job handler receives the
//! members `job`, `taskSettings`, `file`, `workflow` and `mainWindow` (`features/domain/jobs/src/commands.rs`), so every
//! case below sends exactly that shape. Rows of the card: a job with a file shows that file and its length; a job without
//! one opens an empty window; a missing file opens the window in the existing "unreadable" state; a file arriving while a
//! cut (or a conversion) runs leaves the running video alone.
//!
//! The commands run on the test kernel with a scripted FFmpeg and an in-memory file system, as the existing tests of the
//! three tools do; the converter's form is the real window (`VideoConverterWindow`) drawn in a kittest harness over the
//! kernel's own view, because the converter takes the file in its window, not in the kernel state.
//! Covers: [F-T-18] [F-T-19] [F-T-23]
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod video_common;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::image::RgbaImage;
use sx_contracts::origin::Origin;
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::gif::{GifState, GifTools, TrimStatusView};
use sx_feature_tools_video::handles::{FfmpegDeps, FfmpegLocator, GifRaster, RasterError};
use sx_feature_tools_video::trimmer::{TrimmerState, TrimmerStatus, VideoTrimmer};
use sx_feature_tools_video::ui::converter::VideoConverterWindow;
use sx_feature_tools_video::ui::host::{PickKind, VideoHost};
use sx_feature_tools_video::video_tools::state::VideoState;
use sx_feature_tools_video::video_tools::{VideoDeps, VideoTools};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{KernelBuilder, ReadView};
use sx_platform::fake::{FakeProcessRunner, MemoryFileSystem, ProcessRule};
use sx_platform::process::ProcessOutput;
use sx_shell::intents::Intents;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::gif::parse_gif;
use sx_ui_kit::theme::{Accent, Mode, Theme};
use video_common::{Script, rig};

/// What FFmpeg prints for a 10 s clip (the length every readable video of these tests has).
const PROBE: &str = "Input #0, mov,mp4, from 'in.mp4':\n  Duration: 00:00:10.00, start: 0.000000, bitrate: 800 kb/s\n  \
    Stream #0:0: Video: h264 (High), yuv420p, 640x360, 800 kb/s, 30 fps, 30 tbr\n";

/// The members a job handler receives (`jobs.run` builds them); `file` is the job's input, `None` for a hotkey.
fn job_params(job: &str, file: Option<&str>) -> Value {
    json!({
        "job": job,
        "taskSettings": {},
        "file": file,
        "workflow": null,
        "mainWindow": false,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Video trimmer
// ---------------------------------------------------------------------------------------------------------------------

/// A locator with a fixed answer.
struct Locator(&'static str);

impl FfmpegLocator for Locator {
    fn ensure(&self) -> Option<String> {
        Some(self.0.to_owned())
    }
}

/// The video trimmer on a scripted FFmpeg.
struct Trimmer {
    k: TestKernel,
    fs: MemoryFileSystem,
}

impl Trimmer {
    /// A trimmer whose FFmpeg reads every file as a 10 s video unless `readable` is false (then it prints nothing useful).
    fn new(readable: bool) -> Self {
        let fs = MemoryFileSystem::new();
        let runner = FakeProcessRunner::with_fs(fs.clone());
        // The probe (`-hide_banner -i file`) prints the 10 s details; a cut (`-nostdin`) succeeds and writes its file
        runner.rule(ProcessRule {
            program: Some("ffmpeg".into()),
            arg: Some("-nostdin".into()),
            output: ProcessOutput {
                code: Some(0),
                ..ProcessOutput::default()
            },
            writes_last_arg: Some(b"cut".to_vec()),
        });
        // A file FFmpeg cannot read prints an error and exits 1 without a duration
        let stderr = if readable {
            PROBE.as_bytes().to_vec()
        } else {
            b"in.mp4: No such file or directory\n".to_vec()
        };
        runner.rule(ProcessRule {
            program: Some("ffmpeg".into()),
            arg: Some("-hide_banner".into()),
            output: ProcessOutput {
                code: Some(1),
                stderr,
                ..ProcessOutput::default()
            },
            writes_last_arg: None,
        });
        let deps = FfmpegDeps {
            fs: Arc::new(fs.clone()),
            process: Arc::new(runner),
            ffmpeg: Arc::new(Locator("ffmpeg")),
        };
        let k = TestKernel::with(KernelBuilder::new().add(VideoTrimmer::new(deps)))
            .start()
            .unwrap();
        Self { k, fs }
    }

    /// Dispatches `id` as the UI or a job would and runs everything it started to the end.
    fn run(&mut self, id: &str, params: Value) {
        self.k.dispatch_as(Origin::Job, id, params).unwrap();
        self.k.settle().unwrap();
    }

    fn state(&self) -> TrimmerState {
        self.k.view().get::<TrimmerState>().unwrap().clone()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// GIF trimmer
// ---------------------------------------------------------------------------------------------------------------------

/// A GIF of three 8 x 8 frames lasting 10, 20 and 30 centiseconds: 0.6 s long. Hand-made blocks (the parser reads only the
/// block structure): header, screen descriptor, NETSCAPE loop block, then per frame the graphic control extension, the
/// image descriptor, the LZW size, one data sub-block and its terminator; the trailer ends the file.
fn three_frame_gif() -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    // The 8 x 8 screen without a colour table
    out.extend([8, 0, 8, 0, 0, 0, 0]);
    // The loop block
    out.extend([0x21, 0xff, 11]);
    out.extend(b"NETSCAPE2.0");
    out.extend([3, 1, 3, 0, 0]);
    // One block per frame with its delay in centiseconds
    for delay in [10u8, 20, 30] {
        out.extend([
            0x21, 0xf9, 4, 0, delay, 0, 0, 0, 0x2c, 0, 0, 0, 0, 8, 0, 8, 0, 0, 2, 1, 0x44, 0,
        ]);
    }
    out.push(0x3b);
    out
}

/// Decodes to one pixel per frame and encodes to a marker; enough for the trimmer's open (the cut is not exercised here).
struct FakeRaster;

impl GifRaster for FakeRaster {
    fn decode(&self, gif: &[u8]) -> Result<Vec<RgbaImage>, RasterError> {
        let parsed = parse_gif(gif).map_err(|_| RasterError("decode".into()))?;
        // One 1 x 1 picture per frame
        Ok((0..parsed.frames.len())
            .map(|i| RgbaImage {
                width: 1,
                height: 1,
                data: Arc::from(vec![i as u8, 0, 0, 255]),
            })
            .collect())
    }
    fn encode(&self, frames: &[RgbaImage], _: &[u32], _: bool, _: u32) -> Result<Vec<u8>, RasterError> {
        Ok(format!("ENC:{}", frames.len()).into_bytes())
    }
    fn make(&self, images: &[Vec<u8>], _: u32, _: bool, _: u32) -> Result<Vec<u8>, RasterError> {
        Ok(format!("MADE:{}", images.len()).into_bytes())
    }
    fn preview(&self, images: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, RasterError> {
        Ok(images.to_vec())
    }
    fn png(&self, frame: &RgbaImage) -> Result<Vec<u8>, RasterError> {
        Ok(frame.data.to_vec())
    }
}

/// The GIF tools on an in-memory file system.
struct Gif {
    k: TestKernel,
    fs: MemoryFileSystem,
}

impl Gif {
    fn new() -> Self {
        let fs = MemoryFileSystem::new();
        let feature = GifTools::new(Arc::new(fs.clone()), Arc::new(FakeRaster));
        let k = TestKernel::with(KernelBuilder::new().add(feature))
            .start()
            .unwrap();
        Self { k, fs }
    }

    fn run(&mut self, id: &str, params: Value) {
        self.k.dispatch_as(Origin::Job, id, params).unwrap();
        self.k.settle().unwrap();
    }

    fn state(&self) -> GifState {
        self.k.view().get::<GifState>().unwrap().clone()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Video converter
// ---------------------------------------------------------------------------------------------------------------------

/// The converter's host: it suggests the output beside the input, named after it, and Browse answers with the video the
/// test set (none: the picker is cancelled).
#[derive(Clone, Default)]
struct ConverterHost {
    picked: Arc<std::sync::Mutex<Option<String>>>,
}

impl VideoHost for ConverterHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        // Only a video is asked of the Browse button of the input
        match kind {
            PickKind::Video => self
                .picked
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
            PickKind::Folder | PickKind::Gif | PickKind::SaveVideo | PickKind::SaveGif => None,
        }
    }
    fn output_for(&self, input: &str) -> (String, String) {
        // The folder of the input and its file name without the extension, plus the converter's suffix
        let path = Path::new(input);
        let folder = path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        (folder, format!("{stem}-converted"))
    }
    fn reveal(&self, _path: &str) {}
}

/// What the converter window draws from, swapped for the kernel's current view before every frame.
struct Shown {
    window: VideoConverterWindow,
    view: ReadView,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
}

/// The kernel of the video tools and the real converter window over it.
struct Converter {
    k: TestKernel,
    h: Harness<'static, Shown>,
    host: ConverterHost,
}

impl Converter {
    fn new() -> Self {
        // The scripted FFmpeg of the converter tests (every conversion succeeds), located at `/ff`
        let r = rig(Script::default(), Some("/ff"));
        // The kernel gets its own copy of the handles the rig built
        let k = TestKernel::with(KernelBuilder::new().add(VideoTools::new(VideoDeps {
            fs: r.deps.fs.clone(),
            process: r.deps.process.clone(),
            ffmpeg: r.deps.ffmpeg.clone(),
            composer: r.deps.composer.clone(),
            random: r.deps.random.clone(),
            expand: r.deps.expand.clone(),
        })))
        .platform(fake_platform())
        .start()
        .unwrap();
        // The texts the window draws with
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "video", VIDEO_TOOLS_EN).unwrap();
        // The real window over the host above, drawn by the shell's own content contract
        let host = ConverterHost::default();
        let shown = Shown {
            window: VideoConverterWindow::new(Arc::new(host.clone())),
            view: k.view(),
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(720.0, 640.0))
            .build_ui_state(
                |ui, s: &mut Shown| {
                    s.theme.apply(ui.ctx());
                    sx_ui_kit::icons::install(ui.ctx());
                    let mut cx = WindowCx {
                        theme: &s.theme,
                        view: &s.view,
                        i18n: &s.i18n,
                        intents: &mut s.intents,
                    };
                    s.window.show(ui, &mut cx);
                },
                shown,
            );
        h.step();
        Self { k, h, host }
    }

    /// The `VideoConverter` job: the handler command with the members the jobs feature sends.
    fn job(&mut self, file: Option<&str>) {
        self.k
            .dispatch_as(
                Origin::Job,
                "video_tools.open_converter",
                job_params("VideoConverter", file),
            )
            .unwrap();
    }

    /// The user presses Browse and the picker answers with `path`; the frames that follow are drawn.
    fn browse(&mut self, path: &str) {
        *self
            .host
            .picked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path.to_owned());
        self.h.get_by(|n| n.author_id() == Some("vc-browse")).click();
        self.frame();
    }

    /// Draws the window over the kernel's current view (two frames: the request is taken, then the form is drawn).
    fn frame(&mut self) {
        self.h.state_mut().view = self.k.view();
        self.h.step();
        self.h.step();
    }

    /// The path the input box shows.
    fn input(&self) -> String {
        let node = self.h.get_by(|n| n.author_id() == Some("vc-input"));
        node.accesskit_node().value().unwrap_or_default()
    }

    /// The suggested output folder and name the form shows.
    fn output(&self) -> (String, String) {
        let text = |id: &str| {
            let node = self.h.get_by(|n| n.author_id() == Some(id));
            node.accesskit_node().value().unwrap_or_default()
        };
        (text("vc-folder"), text("vc-name"))
    }

    /// Whether the window is asked to open by the store.
    fn wants_open(&self) -> Option<bool> {
        self.h.state().window.wants_open(&self.k.view())
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The cases
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-T-18] [F-T-19] [F-T-23] R-10 row "job with a file -> the window shows that file and its length"
#[test]
fn a_job_with_a_file_opens_the_window_on_that_file_and_its_length() {
    // 1. Video trimmer: the window state holds the file, the 10 s length and the whole range selected
    let mut t = Trimmer::new(true);
    t.fs.seed(Path::new("/v/in.mp4"), b"video");
    t.run(
        "video_trimmer.open_window",
        job_params("VideoTrimmer", Some("/v/in.mp4")),
    );
    let s = t.state();
    assert_eq!(s.window_opens, 1, "the window was asked to open once");
    assert!(s.opened, "the trimmer holds an opened video");
    assert_eq!(s.input.as_deref(), Some("/v/in.mp4"));
    assert_eq!((s.duration, s.start, s.end), (10.0, 0.0, 10.0));
    assert_eq!(
        (s.start_text.as_str(), s.end_text.as_str()),
        ("00:00.000", "00:10.000")
    );

    // 2. GIF trimmer: the file and its 3 frames, 0.6 s
    let mut g = Gif::new();
    g.fs.seed(Path::new("/g/in.gif"), &three_frame_gif());
    g.run(
        "gif_tools.open_window",
        job_params("AnimatedGifTrimmer", Some("/g/in.gif")),
    );
    let s = g.state();
    assert_eq!(s.window_opens, 1);
    assert!(s.opened);
    assert_eq!(s.source.as_deref(), Some("/g/in.gif"));
    assert_eq!(s.frame_count, 3);
    assert!(
        (s.duration - 0.6).abs() < 1e-9,
        "the GIF lasts 0.6 s, state says {}",
        s.duration
    );

    // 3. Video converter: the window is wanted and its input box holds the file, with the output suggested beside it
    let mut c = Converter::new();
    c.job(Some("/v/clip.mp4"));
    assert_eq!(c.wants_open(), Some(true));
    c.frame();
    assert_eq!(c.input(), "/v/clip.mp4");
    assert_eq!(c.output(), ("/v".to_owned(), "clip-converted".to_owned()));
}

/// Covers: [F-T-18] [F-T-19] [F-T-23] R-10 row "job without a file -> empty window"
#[test]
fn a_job_without_a_file_opens_an_empty_window() {
    // 1. Video trimmer: counted, nothing loaded, no FFmpeg run (a missing or an empty `file` are the same job)
    let mut t = Trimmer::new(true);
    t.run("video_trimmer.open_window", job_params("VideoTrimmer", None));
    t.run("video_trimmer.open_window", job_params("VideoTrimmer", Some("")));
    let s = t.state();
    assert_eq!(s.window_opens, 2);
    assert_eq!(
        (s.opened, s.input.clone(), s.status.clone()),
        (false, None, TrimmerStatus::Idle)
    );

    // 2. GIF trimmer: the same
    let mut g = Gif::new();
    g.run("gif_tools.open_window", job_params("AnimatedGifTrimmer", None));
    g.run(
        "gif_tools.open_window",
        job_params("AnimatedGifTrimmer", Some("")),
    );
    let s = g.state();
    assert_eq!(s.window_opens, 2);
    assert_eq!(
        (s.opened, s.source.clone(), s.trim_status.clone()),
        (false, None, TrimStatusView::Idle)
    );

    // 3. Converter: the window is wanted and the input box stays empty
    let mut c = Converter::new();
    c.job(None);
    assert_eq!(c.wants_open(), Some(true));
    c.frame();
    assert_eq!(c.input(), "");
    // The old callers (no `file` member at all) keep working
    c.k.dispatch_as(Origin::Ui, "video_tools.open_converter", json!({}))
        .unwrap();
    assert_eq!(c.k.view().get::<VideoState>().unwrap().converter_opens, 2);
}

/// Covers: [F-T-18] [F-T-19] [F-T-23] R-10 row "missing file -> window open with the existing unreadable state"
#[test]
fn a_missing_file_opens_the_window_in_the_unreadable_state() {
    // 1. Video trimmer: FFmpeg cannot read it; the window is asked to open and shows the existing failure text
    let mut t = Trimmer::new(false);
    t.run(
        "video_trimmer.open_window",
        job_params("VideoTrimmer", Some("/v/gone.mp4")),
    );
    let s = t.state();
    assert_eq!(s.window_opens, 1);
    assert!(!s.opened);
    assert_eq!(s.input, None);
    assert_eq!(
        s.status,
        TrimmerStatus::Failed {
            message: "The video could not be read.".to_owned()
        }
    );

    // 2. GIF trimmer: no such file is "not a valid animated GIF" (the state the window already shows for a bad file)
    let mut g = Gif::new();
    g.run(
        "gif_tools.open_window",
        job_params("AnimatedGifTrimmer", Some("/g/gone.gif")),
    );
    let s = g.state();
    assert_eq!(s.window_opens, 1);
    assert!(!s.opened);
    assert_eq!(
        s.trim_status,
        TrimStatusView::Failed {
            message: "This is not a valid animated GIF.".to_owned()
        }
    );

    // 3. Converter: the form takes the path as it is (there is no probe); the window opens and the conversion would say why
    let mut c = Converter::new();
    c.job(Some("/v/gone.mp4"));
    assert_eq!(c.wants_open(), Some(true));
    c.frame();
    assert_eq!(c.input(), "/v/gone.mp4");

    // 4. A path that cannot name a file (a NUL byte) is a refused request, not a window on a broken path
    let refused = t.k.dispatch_as(
        Origin::Job,
        "video_trimmer.open_window",
        job_params("VideoTrimmer", Some("/v/a\0b.mp4")),
    );
    assert!(refused.is_err(), "a NUL in the path must be refused");
}

/// Covers: [F-T-18] [F-T-19] [F-T-23] R-10 row "a file while a cut is running -> the running video stays"
#[test]
fn a_file_that_arrives_while_a_cut_runs_leaves_the_running_video() {
    // 1. Video trimmer: a cut of in.mp4 starts (its answer is not applied yet), then the job brings other.mp4
    let mut t = Trimmer::new(true);
    t.fs.seed(Path::new("/v/in.mp4"), b"video");
    t.fs.seed(Path::new("/v/other.mp4"), b"video");
    t.run("video_trimmer.open", json!({ "path": "/v/in.mp4" }));
    t.k.dispatch_as(Origin::Ui, "video_trimmer.start", json!({}))
        .unwrap();
    assert!(
        t.state().running,
        "the cut is running until its answer is applied"
    );
    t.k.dispatch_as(
        Origin::Job,
        "video_trimmer.open_window",
        job_params("VideoTrimmer", Some("/v/other.mp4")),
    )
    .unwrap();
    t.k.settle().unwrap();
    let s = t.state();
    assert_eq!(s.window_opens, 1, "the window still opens");
    assert_eq!(s.input.as_deref(), Some("/v/in.mp4"), "the running video stays");

    // 2. GIF trimmer: the same with a cut of in.gif
    let mut g = Gif::new();
    g.fs.seed(Path::new("/g/in.gif"), &three_frame_gif());
    g.fs.seed(Path::new("/g/other.gif"), &three_frame_gif());
    g.run("gif_tools.open", json!({ "path": "/g/in.gif" }));
    g.run("gif_tools.set_trim_output", json!({ "path": "/g/cut.gif" }));
    g.k.dispatch_as(Origin::Ui, "gif_tools.trim", json!({})).unwrap();
    assert!(
        g.state().trimming,
        "the cut is running until its answer is applied"
    );
    g.k.dispatch_as(
        Origin::Job,
        "gif_tools.open_window",
        job_params("AnimatedGifTrimmer", Some("/g/other.gif")),
    )
    .unwrap();
    g.k.settle().unwrap();
    let s = g.state();
    assert_eq!(s.window_opens, 1);
    assert_eq!(s.source.as_deref(), Some("/g/in.gif"), "the running GIF stays");

    // 3. Converter: a conversion of clip.mp4 runs, then the job brings other.mp4; the form keeps clip.mp4
    let mut c = Converter::new();
    c.job(Some("/v/clip.mp4"));
    c.frame();
    assert_eq!(c.input(), "/v/clip.mp4");
    c.k.dispatch_as(
        Origin::Ui,
        "video_tools.convert",
        json!({"input": "/v/clip.mp4", "output": "/v/clip.mkv", "codec": 0, "quality": 5.0, "useBitrate": false, "bitrate": 0.0}),
    )
    .unwrap();
    assert!(c.k.view().get::<VideoState>().unwrap().converter.is_running());
    c.job(Some("/v/other.mp4"));
    c.frame();
    assert_eq!(c.input(), "/v/clip.mp4", "the running conversion keeps its video");
    // 4. Once the conversion ended, the next job's file is taken (the lock was only for the running one)
    c.k.settle().unwrap();
    c.job(Some("/v/other.mp4"));
    c.frame();
    assert_eq!(c.input(), "/v/other.mp4");
}

/// Covers: [F-T-16] R-10 flow 04 "VideoConverter | window with input": the job gives the input once per open request; the
/// frames after it belong to the user, and a second request with another file is taken once
#[test]
fn the_converter_takes_the_jobs_file_once_and_leaves_later_frames_to_the_user() {
    let mut c = Converter::new();
    // 1. The job's file becomes the input and the output is suggested from it
    c.job(Some("/v/clip.mp4"));
    c.frame();
    assert_eq!(c.input(), "/v/clip.mp4");
    // 2. The user picks another video with Browse: that choice, and the output suggested for it, stays over the next frames
    c.browse("/v/mine.mp4");
    assert_eq!(c.input(), "/v/mine.mp4");
    assert_eq!(c.output(), ("/v".to_owned(), "mine-converted".to_owned()));
    c.frame();
    c.frame();
    assert_eq!(
        c.input(),
        "/v/mine.mp4",
        "a later frame took the job's file again"
    );
    assert_eq!(c.output(), ("/v".to_owned(), "mine-converted".to_owned()));
    // 3. A second open request with another file is taken, once: the user's next pick stays again
    c.job(Some("/v/other.mp4"));
    c.frame();
    assert_eq!(c.input(), "/v/other.mp4");
    c.browse("/v/again.mp4");
    c.frame();
    assert_eq!(
        c.input(),
        "/v/again.mp4",
        "the second request was taken more than once"
    );
}
