//! The sound of a Recordly recording: files beside the video, which are joined with it into one file, so that clips cut the sound, too.
//!
//! Original: none (deviation X19, plan v8 U-45, owner's answer to Q-IMPORT-SOUND).

use crate::decode::FrameSource;
use crate::insert::{InsertError, media_folder};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use sx_cursor_telemetry::telemetry_path;
use sx_ffmpeg::studio::studio_sounds_args;
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};

/// Name of the joined file in the folder of the new files.
const JOINED: &str = "with-sound.mkv";
/// A start later than this is a broken number.
const MAX_DELAY_MS: f64 = 600_000.0;

/// What a file beside the video holds, by the end of its name.
struct Kind {
    /// The end of the name, after the name of the video without its ending.
    end: &'static str,
    /// `system` or `mic`.
    name: &'static str,
    /// The video of such a recording has the same sound inside, so the file takes its place.
    replaces: bool,
}

/// The files Recordly writes, best first: macOS, then its recorder of last resort, then Windows.
const KINDS: [Kind; 6] = [
    Kind {
        end: ".system.m4a",
        name: "system",
        replaces: true,
    },
    Kind {
        end: ".system.webm",
        name: "system",
        replaces: true,
    },
    Kind {
        end: ".system.wav",
        name: "system",
        replaces: false,
    },
    Kind {
        end: ".mic.m4a",
        name: "mic",
        replaces: true,
    },
    Kind {
        end: ".mic.webm",
        name: "mic",
        replaces: true,
    },
    Kind {
        end: ".mic.wav",
        name: "mic",
        replaces: false,
    },
];

/// How much later than the picture the sound `path` began, as the file beside it says.
fn delay_ms(fs: &dyn FileSystem, path: &str) -> u32 {
    let text = fs.read(Path::new(&format!("{path}.json"))).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let said: Option<Value> = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok();
    said.and_then(|said| said.get("startDelayMs")?.as_f64())
        .filter(|delay| (0.0..=MAX_DELAY_MS).contains(delay))
        .map_or(0, |delay| delay.round() as u32)
}

/// The sounds to join with `video`: at most one of the system and one of the microphone. `own`: the video has sound itself. Answers
/// also whether that sound stays.
fn choose(fs: &dyn FileSystem, video: &str, own: bool) -> (Vec<(&'static str, String, u32)>, bool) {
    let base = Path::new(video).with_extension("").to_string_lossy().into_owned();
    let there = |kind: &&Kind| {
        let stat = fs.stat(Path::new(&format!("{base}{}", kind.end)));
        stat.is_ok_and(|stat| !stat.is_dir && stat.size > 0)
    };
    let first = |name: &str| KINDS.iter().filter(|kind| kind.name == name).find(there);
    let (mut system, mic) = (first("system"), first("mic"));
    // The video of Windows has the sound of the system inside already
    if own {
        system = system.filter(|kind| kind.replaces);
    }
    // The system file says best what is inside the video; the microphone alone replaces it only when it is the same recording
    let stays = own && system.is_none() && !mic.is_some_and(|kind| kind.replaces);
    let sounds = [system, mic].into_iter().flatten().map(|kind| {
        let path = format!("{base}{}", kind.end);
        let delay = delay_ms(fs, &path);
        (kind.name, path, delay)
    });
    (sounds.collect(), stays)
}

/// Joins `video` with the sounds beside it; answers the new file, or `None` when there are none to add. Neither the video nor the sounds
/// are touched. A file joined before is used again as long as nothing it was made of is newer.
///
/// # Errors
/// [`InsertError`].
pub fn join_sounds(
    runner: &Arc<dyn ProcessRunner>,
    fs: &dyn FileSystem,
    ffmpeg: &str,
    video: &str,
) -> Result<Option<String>, InsertError> {
    let source = FrameSource::open(Arc::clone(runner), ffmpeg, Path::new(video))?;
    let (sounds, stays) = choose(fs, video, !source.sounds().is_empty());
    // The video is complete as it is
    if sounds.is_empty() {
        return Ok(None);
    }
    let output = media_folder(fs, video)?.join(JOINED);
    let joined = output.to_string_lossy().into_owned();
    let written = |path: &str| fs.stat(Path::new(path)).map_or(0, |stat| stat.modified_ms);
    let mut parts = sounds
        .iter()
        .map(|(_, path, _)| written(path))
        .chain([written(video)]);
    // Joining takes time and room, once is enough
    if fs
        .stat(&output)
        .is_ok_and(|stat| parts.all(|part| part <= stat.modified_ms))
    {
        // Its telemetry was copied with it
        return Ok(Some(joined));
    }
    let unfinished = output.with_extension("part");
    let request = SpawnRequest {
        program: ffmpeg.to_owned(),
        args: studio_sounds_args(video, stays, &sounds, &unfinished.to_string_lossy()),
        ..SpawnRequest::default()
    };
    let ended = runner.spawn(request)?.wait()?;
    // Half a file is of no use
    if ended.code != Some(0) {
        let _ = fs.delete(&unfinished);
        let said = String::from_utf8_lossy(&ended.stderr);
        // The last line of FFmpeg says what went wrong
        return Err(InsertError::Encoder(
            said.lines().last().unwrap_or_default().to_owned(),
        ));
    }
    let telemetry = telemetry_path(video);
    // The pointer is found by the name of the video
    if fs.stat(Path::new(&telemetry)).is_ok() {
        fs.copy(Path::new(&telemetry), Path::new(&telemetry_path(&joined)))?;
    }
    fs.rename(&unfinished, &output)?;
    Ok(Some(joined))
}
