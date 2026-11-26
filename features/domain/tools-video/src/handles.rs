//! What the video tools B need from outside the crate, as small handles (R8-01 ffmpeg manager and R3-03 imaging are
//! built elsewhere; the real implementations plug in here).

use serde::{Serialize, Serializer};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::image::RgbaImage;
use sx_ffmpeg::parse::media::{MediaInfo, parse_media_info};
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessOutput, ProcessRunner, SpawnRequest};

/// Finds FFmpeg, offering the download when it is missing (`FfmpegManager.ensure`, R8-01).
pub trait FfmpegLocator: Send + Sync {
    /// The program to run; `None` when it is missing and the user declined to install it.
    fn ensure(&self) -> Option<String>;
}

/// Why a raster step failed; the text is the answer the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RasterError(pub String);

/// The picture work of the GIF tools (R3-03 imaging: GIF decode, quantize and encode, PNG encode).
pub trait GifRaster: Send + Sync {
    /// Every frame of a GIF, composited onto the full canvas.
    fn decode(&self, gif: &[u8]) -> Result<Vec<RgbaImage>, RasterError>;
    /// A GIF of `frames` with the delays (centiseconds), looping as given.
    fn encode(
        &self,
        frames: &[RgbaImage],
        delays_cs: &[u32],
        looped: bool,
        repeat: u32,
    ) -> Result<Vec<u8>, RasterError>;
    /// A GIF of the encoded images (PNG, JPEG…), every frame `delay_ms` long.
    fn make(
        &self,
        images: &[Vec<u8>],
        delay_ms: u32,
        looped: bool,
        repeat: u32,
    ) -> Result<Vec<u8>, RasterError>;
    /// The frames the maker shows, as PNG bytes, scaled down to the preview size.
    fn preview(&self, images: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, RasterError>;
    /// One frame as PNG bytes.
    fn png(&self, frame: &RgbaImage) -> Result<Vec<u8>, RasterError>;
}

/// The platform pieces the FFmpeg-driven tools use; jobs do not get the platform bundle, so features hold these.
pub struct FfmpegDeps {
    /// Files (the cut goes through a temporary file).
    pub fs: Arc<dyn FileSystem>,
    /// Runs FFmpeg without a shell.
    pub process: Arc<dyn ProcessRunner>,
    /// Finds FFmpeg.
    pub ffmpeg: Arc<dyn FfmpegLocator>,
}

/// A slice holder for handles: shown as nothing in `state.inspect`.
pub struct Hidden<T>(pub Arc<T>);

impl<T> Clone for Hidden<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Serialize for Hidden<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold no data worth showing.
        serializer.serialize_unit()
    }
}

/// Why an FFmpeg run did not give a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// FFmpeg is missing and the user declined the download.
    NoFfmpeg,
    /// The process could not be started or waited for.
    Spawn(String),
}

/// Runs FFmpeg with `args` to the end and returns what it printed.
pub fn run_ffmpeg(deps: &FfmpegDeps, args: Vec<String>) -> Result<ProcessOutput, RunError> {
    // 1. Without FFmpeg nothing can run.
    let program = deps.ffmpeg.ensure().ok_or(RunError::NoFfmpeg)?;
    // 2. Start it; the arguments reach the process unquoted.
    let mut process = deps
        .process
        .spawn(SpawnRequest {
            program,
            args,
            env: Vec::new(),
            cwd: None,
        })
        .map_err(|e| RunError::Spawn(e.to_string()))?;
    // 3. Wait for the end and collect the output.
    process.wait().map_err(|e| RunError::Spawn(e.to_string()))
}

/// The text FFmpeg printed, stderr then stdout, as one string (invalid bytes replaced).
pub fn log_of(output: &ProcessOutput) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    )
}

/// `ffmpeg -hide_banner -i path`: the details of a media file; `Ok(None)` when it is not readable media.
pub fn probe(deps: &FfmpegDeps, path: &str) -> Result<Option<MediaInfo>, RunError> {
    // `-i` without an output exits with an error but prints the details, so the exit code is ignored.
    let output = run_ffmpeg(deps, vec!["-hide_banner".into(), "-i".into(), path.into()])?;
    Ok(parse_media_info(&log_of(&output)))
}

/// The last line of the log that says what went wrong, else the last line (`lastErrorLine` of the `$TS` service).
pub fn last_error_line(log: &str) -> String {
    let lines: Vec<&str> = log.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    const WORDS: [&str; 6] = ["error", "invalid", "unable", "no such", "not found", "failed"];
    // Prefer a line that names the problem, searching from the end.
    let named = lines.iter().rev().find(|l| {
        let lower = l.to_lowercase();
        WORDS.iter().any(|w| lower.contains(w)) || lower.contains("unknown")
    });
    named
        .or(lines.last())
        .map_or_else(|| "FFmpeg failed.".to_owned(), |l| (*l).to_owned())
}

/// Whether a file exists (any kind).
pub fn exists(fs: &Arc<dyn FileSystem>, path: &str) -> bool {
    fs.stat(Path::new(path)).is_ok()
}
