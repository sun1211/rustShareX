//! The video thumbnailer: one frame per slice, an optional combined sheet.
//!
//! Original: `VideoThumbnailer`. Ported from: `$TS packages/core/src/services/video-thumbnailer-service.ts`.
//! The frame limit of 30 s (`THUMBNAIL_FRAME_TIMEOUT_MS`) is not enforced: the process API blocks in `wait`.

use crate::converter::{ffmpeg_request, file_name, probe};
use crate::run::{RunError, run};
use crate::video_tools::{Failure, Refusal, SheetRequest, VideoDeps};
use std::path::Path;
use sx_contracts::cancel::Cancel;
use sx_ffmpeg::build_thumbnail_args;
use sx_tools_data::video::{
    ThumbnailResultOptions, VideoThumbnailOptions, normalize_thumbnail_options, thumbnail_frame_name,
    thumbnail_output_directory, thumbnail_result_paths, thumbnail_seek_seconds, video_info_text,
};

/// The sentence when no frame came out.
const NO_THUMBNAILS: &str =
    "No thumbnails were created. Check that the video is valid and FFmpeg can read it.";

/// The argv prefix of a frame grab: no banner, no stdin, errors only.
const FRAME_PREFIX: [&str; 4] = ["-hide_banner", "-nostdin", "-v", "error"];

/// Joins a folder and a file name with the folder's own separator.
fn join(folder: &str, name: &str) -> String {
    // No folder: the name stands alone
    if folder.is_empty() {
        return name.to_owned();
    }
    // A folder that already ends with a separator needs none
    if folder.ends_with(['/', '\\']) {
        return format!("{folder}{name}");
    }
    // Backslash only when the folder uses backslashes exclusively
    let separator = if folder.contains('\\') && !folder.contains('/') {
        '\\'
    } else {
        '/'
    };
    format!("{folder}{separator}{name}")
}

/// Creates the thumbnails of `media`. Returns the files handed on (the sheet, or the frames).
pub fn create(
    deps: &VideoDeps,
    media: &str,
    options: &VideoThumbnailOptions,
    cancel: &dyn Cancel,
    on_progress: &mut dyn FnMut(f64),
) -> Result<Vec<String>, Failure> {
    // A stop that came first starts nothing
    if cancel.is_cancelled() {
        return Err(Failure::Refused(Refusal::Cancelled));
    }
    // No FFmpeg is a refusal, so the window can offer the download
    let Some(ffmpeg) = deps.ffmpeg.ensure() else {
        return Err(Failure::Refused(Refusal::Ffmpeg));
    };
    // The limits of the options apply here too, whatever the caller sent
    let options = normalize_thumbnail_options(options);
    // The duration decides the seek times; without one nothing can be grabbed
    let Some(info) = probe(deps, media, cancel).filter(|i| i.duration_seconds > 0.0) else {
        return Err(Failure::Failed(NO_THUMBNAILS.to_owned()));
    };
    let folder = thumbnail_output_directory(&options, media, &*deps.expand);
    // The folder may not exist yet; a failure here shows as missing frames below
    if !folder.is_empty() {
        let _ = deps.fs.create_dir_all(Path::new(&folder));
    }
    let count = options.thumbnail_count;
    let mut frames: Vec<String> = Vec::new();
    let mut stamps: Vec<u64> = Vec::new();
    // One frame per slice
    for index in 0..count {
        // A stop ends the run before the next grab
        if cancel.is_cancelled() {
            return Err(Failure::Refused(Refusal::Cancelled));
        }
        let seconds = thumbnail_seek_seconds(
            index,
            count,
            info.duration_seconds,
            options.random_frame,
            &mut || (deps.random)(),
        );
        let path = join(
            &folder,
            &thumbnail_frame_name(media, seconds, &options.image_format),
        );
        let mut args: Vec<String> = FRAME_PREFIX.map(str::to_owned).to_vec();
        args.extend(build_thumbnail_args(media, seconds as f64, &path));
        // The exit code is not read: a frame counts when its file exists, like the original
        match run(
            &*deps.process,
            ffmpeg_request(ffmpeg.clone(), args),
            cancel,
            None,
            &mut |_| {},
        ) {
            // A stop ends the run as a cancelled refusal
            Err(RunError::Cancelled) => return Err(Failure::Refused(Refusal::Cancelled)),
            // A grab that could not start gives no frame
            Err(RunError::StartFailed) => {}
            Ok(_) => {
                // Seeking past the end writes no file: that frame is skipped
                if deps.fs.stat(Path::new(&path)).is_ok() {
                    frames.push(path);
                    stamps.push(seconds);
                }
            }
        }
        on_progress((f64::from(index + 1) / f64::from(count) * 100.0).round());
    }
    // Nothing came out: one failure with the original's sentence
    if frames.is_empty() {
        return Err(Failure::Failed(NO_THUMBNAILS.to_owned()));
    }
    let outcome = thumbnail_result_paths(
        &folder,
        media,
        &frames,
        &ThumbnailResultOptions {
            filename_suffix: options.filename_suffix.clone(),
            image_format: options.image_format.clone(),
            keep_screenshots: options.keep_screenshots,
            combine_screenshots: options.combine_screenshots,
        },
    );
    // Separate frames are the result as they are
    if !options.combine_screenshots {
        return Ok(outcome.results);
    }
    // The sheet shows the video's details when asked
    let info_text = options.add_video_info.then(|| video_info_text(&info));
    let request = SheetRequest {
        frames: frames.clone(),
        timestamps_seconds: stamps,
        info_text,
        options: options.clone(),
        media_name: file_name(media).to_owned(),
    };
    // A sheet that cannot be drawn or written keeps the frames, so nothing the user could use is lost
    let sheet_failure = || Failure::Failed("The thumbnail sheet could not be created.".to_owned());
    let bytes = deps.composer.compose(&request).map_err(|_| sheet_failure())?;
    // No sheet in the outcome is a failed sheet
    let Some(sheet) = outcome.results.first() else {
        // The frames stay on disk
        return Err(sheet_failure());
    };
    deps.fs
        .write_atomic(Path::new(sheet), &bytes, false)
        .map_err(|_| sheet_failure())?;
    // The single frames go once the sheet exists; a frame that cannot be deleted is left behind
    for path in &outcome.delete_after {
        let _ = deps.fs.delete(Path::new(path));
    }
    Ok(outcome.results)
}
