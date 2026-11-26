//! The video converter and the media probe.
//!
//! Original: `VideoConverterForm`, `VideoConverterOptions`, `FFmpegCLIManager.GetVideoInfo`. Ported from:
//! `$TS packages/core/src/services/video-tools-service.ts` (`probe`, `convert`).

use crate::run::{RunError, last_error_line, run};
use crate::video_tools::{Failure, Refusal, VideoDeps};
use sx_contracts::cancel::Cancel;
use sx_ffmpeg::parse::parse_media_info;
use sx_ffmpeg::{ConverterOptions, build_converter_args};
use sx_platform::process::SpawnRequest;
use sx_tools_data::video::VideoSummary;

/// The argv prefix of a conversion: quiet banner, no stdin, progress on stdout.
const CONVERT_PREFIX: [&str; 5] = ["-hide_banner", "-nostdin", "-progress", "pipe:1", "-nostats"];

/// A spawn request for FFmpeg with these arguments.
pub fn ffmpeg_request(program: String, args: Vec<String>) -> SpawnRequest {
    SpawnRequest {
        program,
        args,
        env: Vec::new(),
        cwd: None,
    }
}

/// The part of a path after its last separator of either style.
pub fn file_name(path: &str) -> &str {
    // Both separators are folder marks, as the original accepts both
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// What FFmpeg reports about a video (`ffmpeg -hide_banner -i file`, which always ends in an error exit); `None`
/// when FFmpeg is missing or the file is no media.
pub fn probe(deps: &VideoDeps, path: &str, cancel: &dyn Cancel) -> Option<VideoSummary> {
    let ffmpeg = deps.ffmpeg.ensure()?;
    let args = ["-hide_banner", "-i", path].map(str::to_owned).to_vec();
    // Any exit code is normal here; only the printed details matter
    let finished = run(
        &*deps.process,
        ffmpeg_request(ffmpeg, args),
        cancel,
        None,
        &mut |_| {},
    )
    .ok()?;
    let info = parse_media_info(&finished.log)?;
    Some(VideoSummary {
        file_name: file_name(path).to_owned(),
        duration_seconds: info.duration_ms as f64 / 1000.0,
        bitrate_kbps: info.bitrate_kbps,
        video_codec: info.video_codec,
        width: info.width,
        height: info.height,
        fps: info.fps,
        audio_codec: info.audio_codec,
    })
}

/// Converts `options.input_file_path` to `options.output_file_path`. Returns the written file.
pub fn convert(
    deps: &VideoDeps,
    options: &ConverterOptions,
    cancel: &dyn Cancel,
    on_progress: &mut dyn FnMut(f64),
) -> Result<String, Failure> {
    // A stop that came first starts nothing
    if cancel.is_cancelled() {
        return Err(Failure::Refused(Refusal::Cancelled));
    }
    // No FFmpeg is a refusal, so the window can offer the download instead of an error
    let Some(ffmpeg) = deps.ffmpeg.ensure() else {
        return Err(Failure::Refused(Refusal::Ffmpeg));
    };
    // The duration gives the progress its scale; an unreadable input just runs without one
    let duration_ms = probe(deps, &options.input_file_path, cancel)
        .map(|info| (info.duration_seconds * 1000.0) as u64)
        .filter(|ms| *ms > 0);
    let mut args: Vec<String> = CONVERT_PREFIX.map(str::to_owned).to_vec();
    args.extend(build_converter_args(options));
    let mut last = None;
    let finished = run(
        &*deps.process,
        ffmpeg_request(ffmpeg, args),
        cancel,
        duration_ms,
        &mut |percent| {
            last = Some(percent);
            on_progress(percent);
        },
    );
    // The run decides: stopped, not started, failed or done
    match finished {
        Err(RunError::Cancelled) => Err(Failure::Refused(Refusal::Cancelled)),
        Err(RunError::StartFailed) => Err(Failure::Failed("FFmpeg could not be started.".to_owned())),
        Ok(done) if done.code != Some(0) => Err(Failure::Failed(last_error_line(&done.log))),
        Ok(_) => {
            // A finished conversion ends at 100 whatever the last block said
            if last.is_none_or(|p| p < 100.0) {
                on_progress(100.0);
            }
            Ok(options.output_file_path.clone())
        }
    }
}
