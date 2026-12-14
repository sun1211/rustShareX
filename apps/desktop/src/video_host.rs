//! The desktop's video tool adapters: FFmpeg frame extraction for the player, the GIF raster over the codecs, the
//! contact sheet composer, the FFmpeg locator, the host of the six windows and their registration.
//!
//! Original: `VideoConverterForm`, `VideoThumbnailForm`, `AnimatedGIFCreatorForm`. Ported from: `$TS` video tools.
//! Decision OI-B2: the player decodes by asking FFmpeg for one PNG frame at a time through the process seam.

use crate::logging::Logger;
use crate::tool_options::DocOptions;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_catalog::{RecordingLocator, VideoAdapters};
use sx_codecs::gif::{
    AnimatedGifBuilder, AnimatedGifOptions, decode_gif, gif_frames_to_rgba, quantize_adaptive,
};
use sx_codecs::{JpegOptions, PngOptions, decode_image, encode_jpeg, encode_png};
use sx_contracts::image::RgbaImage as ContractImage;
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_recording::ffmpeg::state::FfmpegDeps as RecordingFfmpeg;
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::handles::{FfmpegDeps, FfmpegLocator, GifRaster, RasterError};
use sx_feature_tools_video::ui::converter::VideoConverterWindow;
use sx_feature_tools_video::ui::gif_maker::GifMakerWindow;
use sx_feature_tools_video::ui::gif_trimmer::GifTrimmerWindow;
use sx_feature_tools_video::ui::host::{Frame, FrameSource, PickKind, VideoHost};
use sx_feature_tools_video::ui::player::VideoPlayerWindow;
use sx_feature_tools_video::ui::thumbnailer::VideoThumbnailerWindow;
use sx_feature_tools_video::ui::trimmer::VideoTrimmerWindow;
use sx_feature_tools_video::video_tools::{SheetComposer, SheetRequest, VideoDeps};
use sx_platform::bundle::Platform;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::launcher::Launcher;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_raster::RgbaImage;
use sx_shell::{Shell, ViewportKind};
use sx_tools_data::video::VideoThumbnailOptions;

/// The widest frame the player asks FFmpeg for.
const PLAYER_FRAME_WIDTH: u32 = 960;

/// The widest preview frame of the GIF maker.
const PREVIEW_WIDTH: u32 = 320;

/// The seconds in an FFmpeg banner line `Duration: HH:MM:SS.cc`.
fn parse_duration(stderr: &str) -> Option<f64> {
    // The banner carries the length once per input
    let rest = stderr.split("Duration:").nth(1)?;
    let clock = rest.trim_start().split(',').next()?.trim();
    // Hours, minutes and seconds with a fraction
    let mut parts = clock.split(':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let minutes: f64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

/// Decodes video by asking FFmpeg for one frame at a time.
struct FfmpegFrames {
    process: Arc<dyn ProcessRunner>,
    ffmpeg: Arc<dyn FfmpegLocator>,
}

impl FrameSource for FfmpegFrames {
    fn length(&self, path: &str) -> Option<f64> {
        let program = self.ffmpeg.ensure()?;
        // `-i` alone prints the banner and exits with an error: the banner is all that is wanted
        let request = SpawnRequest {
            program,
            args: vec!["-hide_banner".into(), "-i".into(), path.into()],
            ..SpawnRequest::default()
        };
        let output = self.process.spawn(request).ok()?.wait().ok()?;
        parse_duration(&String::from_utf8_lossy(&output.stderr))
    }

    fn frame(&self, path: &str, seconds: f64) -> Option<Frame> {
        let program = self.ffmpeg.ensure()?;
        // One scaled PNG frame on stdout: no files are written
        let request = SpawnRequest {
            program,
            args: vec![
                "-hide_banner".into(),
                "-loglevel".into(),
                "error".into(),
                "-ss".into(),
                format!("{:.3}", seconds.max(0.0)),
                "-i".into(),
                path.into(),
                "-frames:v".into(),
                "1".into(),
                "-vf".into(),
                format!("scale='min({PLAYER_FRAME_WIDTH},iw)':-2"),
                "-f".into(),
                "image2pipe".into(),
                "-vcodec".into(),
                "png".into(),
                "-".into(),
            ],
            ..SpawnRequest::default()
        };
        let output = self.process.spawn(request).ok()?.wait().ok()?;
        // No bytes means no frame at that time
        if output.stdout.is_empty() {
            return None;
        }
        let image = decode_image(&output.stdout, false).ok()?;
        Some(Frame {
            width: image.width() as usize,
            height: image.height() as usize,
            rgba: image.into_data(),
        })
    }
}

/// Nearest-neighbour resize of an image to `width` x `height`.
fn resize(image: &RgbaImage, width: u32, height: u32) -> Option<RgbaImage> {
    // An image that already has the size is kept
    if image.width() == width && image.height() == height {
        return Some(image.clone());
    }
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    // Every output pixel reads the source pixel it covers
    for y in 0..height {
        let sy = (u64::from(y) * u64::from(image.height()) / u64::from(height.max(1))) as usize;
        // A row is the pixels of one source line
        for x in 0..width {
            let sx = (u64::from(x) * u64::from(image.width()) / u64::from(width.max(1))) as usize;
            let at = (sy * image.width() as usize + sx) * 4;
            data.extend_from_slice(image.data().get(at..at + 4)?);
        }
    }
    RgbaImage::new(width, height, data).ok()
}

/// An image scaled down to `max_width` keeping the ratio; narrower images stay as they are.
fn fit_width(image: &RgbaImage, max_width: u32) -> Option<RgbaImage> {
    // A zero limit or a narrow image needs no resize
    if max_width == 0 || image.width() <= max_width {
        return Some(image.clone());
    }
    let height = (u64::from(image.height()) * u64::from(max_width) / u64::from(image.width())).max(1) as u32;
    resize(image, max_width, height)
}

/// The GIF work over the codecs.
struct CodecGifRaster;

/// A codec failure as the sentence the window shows.
fn raster_error(error: impl std::fmt::Display) -> RasterError {
    RasterError(error.to_string())
}

/// The contract image of a raster image.
fn to_contract(image: &RgbaImage) -> ContractImage {
    ContractImage {
        width: image.width(),
        height: image.height(),
        data: Arc::from(image.data()),
    }
}

/// The raster image of a contract image.
fn from_contract(image: &ContractImage) -> Result<RgbaImage, RasterError> {
    RgbaImage::new(image.width, image.height, image.data.to_vec()).map_err(raster_error)
}

impl GifRaster for CodecGifRaster {
    fn decode(&self, gif: &[u8]) -> Result<Vec<ContractImage>, RasterError> {
        let decoded = decode_gif(gif).map_err(raster_error)?;
        let frames = gif_frames_to_rgba(&decoded).map_err(raster_error)?;
        Ok(frames.iter().map(to_contract).collect())
    }

    fn encode(
        &self,
        frames: &[ContractImage],
        delays_cs: &[u32],
        looped: bool,
        repeat: u32,
    ) -> Result<Vec<u8>, RasterError> {
        let options = AnimatedGifOptions {
            delay: 100,
            repeat,
            loop_extension: looped,
        };
        let mut builder = AnimatedGifBuilder::new(options);
        // Every frame gets its own palette and delay (the codec takes milliseconds)
        for (index, frame) in frames.iter().enumerate() {
            let indexed = quantize_adaptive(&from_contract(frame)?).map_err(raster_error)?;
            let delay = delays_cs.get(index).copied().unwrap_or(10);
            builder
                .add_frame(&indexed, Some(i64::from(delay) * 10))
                .map_err(raster_error)?;
        }
        Ok(builder.finish())
    }

    fn make(
        &self,
        images: &[Vec<u8>],
        delay_ms: u32,
        looped: bool,
        repeat: u32,
    ) -> Result<Vec<u8>, RasterError> {
        let mut frames = Vec::new();
        // Every picture decodes; the first one sets the canvas size
        for bytes in images {
            frames.push(decode_image(bytes, true).map_err(raster_error)?);
        }
        let first = frames.first().ok_or_else(|| RasterError("no images".into()))?;
        let (width, height) = (first.width(), first.height());
        let mut same = Vec::new();
        // Later pictures are scaled onto the first one's canvas
        for frame in &frames {
            same.push(resize(frame, width, height).ok_or_else(|| RasterError("resize failed".into()))?);
        }
        let delays = vec![delay_ms / 10; same.len()];
        let contract: Vec<ContractImage> = same.iter().map(to_contract).collect();
        self.encode(&contract, &delays, looped, repeat)
    }

    fn preview(&self, images: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, RasterError> {
        let mut out = Vec::new();
        // Each picture becomes a small PNG
        for bytes in images {
            let image = decode_image(bytes, true).map_err(raster_error)?;
            let small =
                fit_width(&image, PREVIEW_WIDTH).ok_or_else(|| RasterError("resize failed".into()))?;
            out.push(self.png(&to_contract(&small))?);
        }
        Ok(out)
    }

    fn png(&self, frame: &ContractImage) -> Result<Vec<u8>, RasterError> {
        let result = encode_png(&from_contract(frame)?, &PngOptions::default()).map_err(raster_error)?;
        result.bytes.ok_or_else(|| RasterError("png too large".into()))
    }
}

/// Draws the contact sheet as a grid of the frames.
struct GridComposer {
    fs: Arc<dyn sx_platform::fs::FileSystem>,
}

/// Copies `source` into `canvas` at (`left`, `top`); the canvas is `canvas_width` pixels wide.
fn blit(canvas: &mut [u8], canvas_width: usize, source: &RgbaImage, left: usize, top: usize) {
    let width = source.width() as usize;
    // One source row at a time lands on its canvas row
    for (row, line) in source.data().chunks_exact(width * 4).enumerate() {
        let at = ((top + row) * canvas_width + left) * 4;
        // A row that does not fit is dropped
        if let Some(target) = canvas.get_mut(at..at + width * 4) {
            target.copy_from_slice(line);
        }
    }
}

/// Fills a rectangle with one colour.
fn fill(canvas: &mut [u8], canvas_width: usize, rect: (usize, usize, usize, usize), color: [u8; 4]) {
    let (left, top, width, height) = rect;
    // Every row of the rectangle is painted
    for y in top..top + height {
        for x in left..left + width {
            let at = (y * canvas_width + x) * 4;
            // A pixel outside the canvas is skipped
            if let Some(pixel) = canvas.get_mut(at..at + 4) {
                pixel.copy_from_slice(&color);
            }
        }
    }
}

impl SheetComposer for GridComposer {
    fn compose(&self, request: &SheetRequest) -> Result<Vec<u8>, String> {
        let options = &request.options;
        let mut cells = Vec::new();
        // Each frame file is read, decoded and scaled to the cell width
        for path in &request.frames {
            let bytes = self.fs.read(Path::new(path)).map_err(|e| e.to_string())?;
            let image = decode_image(&bytes, false).map_err(|e| e.to_string())?;
            cells.push(fit_width(&image, options.max_thumbnail_width).ok_or("resize failed")?);
        }
        let first = cells.first().ok_or("no frames")?;
        let (cell_w, cell_h) = (first.width() as usize, first.height() as usize);
        let columns = (options.column_count as usize).clamp(1, cells.len());
        let rows = cells.len().div_ceil(columns);
        let (padding, spacing) = (options.padding as usize, options.spacing as usize);
        let width = padding * 2 + columns * cell_w + (columns - 1) * spacing;
        let height = padding * 2 + rows * cell_h + (rows - 1) * spacing;
        let mut canvas = vec![255u8; width * height * 4];
        // The cells fill the grid row by row
        for (index, cell) in cells.iter().enumerate() {
            let left = padding + (index % columns) * (cell_w + spacing);
            let top = padding + (index / columns) * (cell_h + spacing);
            // A shadow sits under the cell, offset down and right
            if options.draw_shadow {
                fill(
                    &mut canvas,
                    width,
                    (left + 3, top + 3, cell_w, cell_h),
                    [0, 0, 0, 90],
                );
            }
            blit(&mut canvas, width, cell, left, top);
            // A border is one black pixel line around the cell
            if options.draw_border {
                fill(&mut canvas, width, (left, top, cell_w, 1), [0, 0, 0, 255]);
                fill(
                    &mut canvas,
                    width,
                    (left, top + cell_h - 1, cell_w, 1),
                    [0, 0, 0, 255],
                );
                fill(&mut canvas, width, (left, top, 1, cell_h), [0, 0, 0, 255]);
                fill(
                    &mut canvas,
                    width,
                    (left + cell_w - 1, top, 1, cell_h),
                    [0, 0, 0, 255],
                );
            }
        }
        let sheet = RgbaImage::new(width as u32, height as u32, canvas).map_err(|e| e.to_string())?;
        // The format name decides the encoder; unknown names fall back to PNG
        if options.image_format.eq_ignore_ascii_case("JPEG") {
            return Ok(encode_jpeg(&sheet, &JpegOptions::default()));
        }
        let png = encode_png(&sheet, &PngOptions::default()).map_err(|e| e.to_string())?;
        png.bytes.ok_or_else(|| "png too large".to_owned())
    }
}

/// The adapters the catalog needs to add the video features.
pub fn video_adapters(platform: &Platform, os: Os, arch: Arch, path_env: String) -> VideoAdapters {
    let recording = RecordingFfmpeg::new(platform, os, arch, path_env);
    let ffmpeg: Arc<dyn FfmpegLocator> = Arc::new(RecordingLocator {
        locator: recording.locator(),
    });
    let fs = Arc::clone(&platform.fs);
    let process = Arc::clone(&platform.process);
    VideoAdapters {
        tools: VideoDeps {
            fs: Arc::clone(&fs),
            process: Arc::clone(&process),
            ffmpeg: Arc::clone(&ffmpeg),
            composer: Arc::new(GridComposer { fs: Arc::clone(&fs) }),
            // A clock-derived fraction is random enough to pick frames
            random: Arc::new(|| {
                f64::from(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.subsec_nanos()),
                ) / 1_000_000_000.0
            }),
            expand: Arc::new(|folder| folder.to_owned()),
        },
        trimmer: FfmpegDeps {
            fs: Arc::clone(&fs),
            process,
            ffmpeg,
        },
        gif_fs: fs,
        gif_raster: Arc::new(CodecGifRaster),
    }
}

/// The services of the six windows over the native dialogs and launcher.
pub struct DesktopVideoHost {
    dialogs: Arc<dyn Dialogs>,
    launcher: Arc<dyn Launcher>,
    frames: Arc<dyn FrameSource>,
    options: DocOptions<VideoThumbnailOptions>,
    /// The capture pipeline whose save folder is the screenshots folder.
    pipeline: Arc<sx_feature_tasks::pipeline::Pipeline>,
}

impl DesktopVideoHost {
    /// A host over these platform pieces.
    pub fn new(
        dialogs: Arc<dyn Dialogs>,
        launcher: Arc<dyn Launcher>,
        process: Arc<dyn ProcessRunner>,
        ffmpeg: Arc<dyn FfmpegLocator>,
        pipeline: Arc<sx_feature_tasks::pipeline::Pipeline>,
        options: DocOptions<VideoThumbnailOptions>,
    ) -> Self {
        Self {
            dialogs,
            launcher,
            frames: Arc::new(FfmpegFrames { process, ffmpeg }),
            options,
            pipeline,
        }
    }
}

/// The host over the native platform; FFmpeg is looked for the way the recorder looks for it. The thumbnailer's options
/// are kept in `options`, which follows the settings document.
pub fn native_host(
    platform: &Platform,
    path_env: String,
    pipeline: Arc<sx_feature_tasks::pipeline::Pipeline>,
    options: DocOptions<VideoThumbnailOptions>,
) -> Arc<DesktopVideoHost> {
    // The CPU architecture selects the app's own FFmpeg copy
    let arch = if cfg!(target_arch = "aarch64") {
        Arch::Arm64
    } else {
        Arch::X64
    };
    let recording = RecordingFfmpeg::new(platform, crate::compose::current_os(), arch, path_env);
    let ffmpeg: Arc<dyn FfmpegLocator> = Arc::new(RecordingLocator {
        locator: recording.locator(),
    });
    Arc::new(DesktopVideoHost::new(
        Arc::clone(&platform.dialogs),
        Arc::clone(&platform.launcher),
        Arc::clone(&platform.process),
        ffmpeg,
        pipeline,
        options,
    ))
}

/// The dialog options of one kind of pick.
fn dialog_for(kind: PickKind) -> FileDialogOptions {
    // The extension list and the title follow the kind
    let (title, extensions): (&str, &[&str]) = match kind {
        PickKind::Video => (
            "Select a video",
            &["mp4", "mkv", "avi", "mov", "webm", "wmv", "flv", "m4v", "gif"],
        ),
        PickKind::Folder => ("Select a folder", &[]),
        PickKind::Gif => ("Select a GIF", &["gif"]),
        PickKind::SaveVideo => ("Save the cut", &["mp4", "mkv", "avi", "mov", "webm"]),
        PickKind::SaveGif => ("Save the GIF", &["gif"]),
    };
    FileDialogOptions {
        title: title.to_owned(),
        extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
        ..FileDialogOptions::default()
    }
}

impl VideoHost for DesktopVideoHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        let options = dialog_for(kind);
        // Each kind uses its dialog; a failed dialog counts as cancelled
        let picked: Option<PathBuf> = match kind {
            PickKind::Video | PickKind::Gif => self.dialogs.open_files(&options).ok()?.into_iter().next(),
            PickKind::Folder => self.dialogs.pick_folder(&options).ok()?,
            PickKind::SaveVideo | PickKind::SaveGif => self.dialogs.save_file(&options).ok()?,
        };
        picked.map(|p| p.to_string_lossy().into_owned())
    }

    fn output_for(&self, input: &str) -> (String, String) {
        let path = Path::new(input);
        let folder = path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        // The name is the input's, with a suffix so the source is never overwritten
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        (folder, format!("{stem}_converted"))
    }

    fn reveal(&self, path: &str) {
        // A folder that cannot be shown is not an error worth a dialog
        let _ = self.launcher.reveal(Path::new(path));
    }

    fn thumbnail_options(&self) -> VideoThumbnailOptions {
        let mut options = self.options.get();
        // The default location is the screenshots folder as the settings give it now (original: `TaskHelpers.
        // OpenVideoThumbnailer` sets `DefaultOutputDirectory = GetScreenshotsFolder`); it is never kept from an earlier session
        options.default_output_directory = Some(self.pipeline.screenshots_folder());
        options
    }

    fn pick_images(&self) -> Vec<String> {
        let options = FileDialogOptions {
            title: "Add images".to_owned(),
            extensions: ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp"]
                .map(str::to_owned)
                .to_vec(),
            ..FileDialogOptions::default()
        };
        // A failed dialog adds nothing
        self.dialogs
            .open_files(&options)
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }

    fn frames(&self) -> Option<Arc<dyn FrameSource>> {
        Some(Arc::clone(&self.frames))
    }

    fn save_thumbnail_options(&self, options: &VideoThumbnailOptions, _last_video: &str) {
        // The frame hook writes the changed options into the settings document (without the default folder, which is the
        // screenshots folder as the settings give it now)
        self.options.set(options.clone());
    }
}

/// Registers the six video windows and their strings.
pub fn install_video_windows(shell: &mut Shell, log: &Arc<Logger>, host: Arc<DesktopVideoHost>) {
    // A strings file that does not parse is a build error of the crate, logged here
    if shell
        .i18n_mut()
        .add_resource("en", "tools-video", VIDEO_TOOLS_EN)
        .is_err()
    {
        log.info("video tools: strings did not load");
    }
    let host: Arc<dyn VideoHost> = host;
    let windows: Vec<(ViewportKind, Box<dyn sx_shell::windows::WindowContent>)> = vec![
        (
            ViewportKind::VideoConverter,
            Box::new(VideoConverterWindow::new(Arc::clone(&host))),
        ),
        (
            ViewportKind::VideoThumbnailer,
            Box::new(VideoThumbnailerWindow::new(Arc::clone(&host))),
        ),
        (
            ViewportKind::VideoTrimmer,
            Box::new(VideoTrimmerWindow::new(Arc::clone(&host))),
        ),
        (
            ViewportKind::VideoPlayer,
            Box::new(VideoPlayerWindow::new(Arc::clone(&host))),
        ),
        (
            ViewportKind::GifMaker,
            Box::new(GifMakerWindow::new(Arc::clone(&host))),
        ),
        (ViewportKind::GifTrimmer, Box::new(GifTrimmerWindow::new(host))),
    ];
    // A kind registered twice is logged, not fatal
    for (kind, content) in windows {
        // The registry refuses a second window of one kind
        if shell.windows_mut().register(kind, content).is_err() {
            log.info("video tools: window already registered");
        }
    }
}
