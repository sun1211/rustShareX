//! Reads what the editor can open: a recording session, a project file or a plain video (RL-AP-08).

use std::path::Path;
use sx_cursor_telemetry::{Sample, from_json, telemetry_path};
use sx_platform::fs::FileSystem;
use sx_studio_model::{Editor, Project, SessionManifest, Trim};

/// The end of a session manifest's name.
const SESSION: &str = ".session.json";
/// The end of a project file's name (ADR 0025).
pub const PROJECT: &str = ".sxstudio";
/// The end of the name of a Recordly project; it is only read (RL-AP-10).
pub const RECORDLY: &str = ".recordly";

/// The name shown for `path`: the file name without its ending.
pub fn display_name(path: &str) -> String {
    let name = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Only the known double ending is longer than one dot
    match name.strip_suffix(SESSION) {
        Some(name) => name.to_owned(),
        None => Path::new(&name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

/// A file in the folder of `path`; an absolute `name` stays as it is.
fn beside(path: &str, name: &str) -> String {
    Path::new(path)
        .with_file_name(name)
        .to_string_lossy()
        .into_owned()
}

/// `path` is a project file.
pub fn is_project(path: &str) -> bool {
    path.ends_with(PROJECT)
}

/// `path` is a new recording, not something the user worked on before.
pub fn is_fresh(path: &str) -> bool {
    path.ends_with(SESSION)
}

/// How long the recording `video` ran before the time zero of its telemetry: the part under the countdown, as its session says.
fn countdown_ms(fs: &dyn FileSystem, video: &str) -> i64 {
    let video = Path::new(video);
    let session = video.with_file_name(display_name(&video.to_string_lossy()) + SESSION);
    let manifest = fs
        .read(&session)
        .ok()
        .and_then(|bytes| SessionManifest::from_json(&String::from_utf8_lossy(&bytes)));
    // The session of another video says nothing about this one
    manifest
        .filter(|manifest| {
            video
                .file_name()
                .is_some_and(|name| name == manifest.video_file_name.as_str())
        })
        .map_or(0, |manifest| manifest.start_offset_ms.max(0))
}

/// The telemetry of the recording `video` at the times of the video; empty when it has none or it cannot be read.
pub fn read_telemetry(fs: &dyn FileSystem, video: &str) -> Vec<Sample> {
    let mut samples = fs
        .read(Path::new(&telemetry_path(video)))
        .ok()
        .and_then(|bytes| from_json(&String::from_utf8_lossy(&bytes)).ok())
        .unwrap_or_default();
    let before = countdown_ms(fs, video) as f64;
    // The countdown is in the video, not in the telemetry
    for sample in &mut samples {
        sample.time_ms += before;
    }
    samples
}

/// The project behind `path`; `None` when the file cannot be read or says nothing useful.
pub fn read_project(fs: &dyn FileSystem, path: &str) -> Option<Project> {
    let text = || {
        fs.read(Path::new(path))
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
    };
    let fresh = |video_path: String| Project {
        project_id: display_name(path),
        video_path,
        editor: Editor::from_value(&serde_json::Value::Null),
        history: None,
        source_ms: 0,
    };
    // A project brings its edits
    if is_project(path) {
        let mut project = Project::from_json(&text()?).ok()?;
        project.video_path = beside(path, &project.video_path);
        // The path of its video is absolute now
        return Some(project);
    }
    // One of Recordly brings its edits too, but it is not a file to save into
    if path.ends_with(RECORDLY) {
        let mut project = Project::from_recordly(&text()?).ok()?;
        project.video_path = beside(path, &project.video_path);
        // Its length is not in the file
        return Some(project);
    }
    // A new recording starts with the frame that suits what was recorded
    if path.ends_with(SESSION) {
        let manifest = SessionManifest::from_json(&text()?)?;
        let mut project = fresh(beside(path, &manifest.video_file_name));
        project.editor.frame.padding = manifest.capture_source_kind.default_padding();
        // A recorded camera is in the picture from the start
        if let Some(camera) = &manifest.webcam_file_name {
            let webcam = &mut project.editor.webcam;
            webcam.enabled = true;
            webcam.source_path = Some(beside(path, camera));
            webcam.time_offset_ms = manifest.time_offset_ms;
        }
        // What ran under the countdown is not shown; the clip can still be made longer at its start
        if manifest.start_offset_ms > 0 {
            project.editor.legacy_trims.push(Trim {
                id: "countdown".to_owned(),
                start_ms: 0,
                end_ms: manifest.start_offset_ms,
            });
        }
        // A window gets padding, a screen fills the canvas
        return Some(project);
    }
    Some(fresh(path.to_owned()))
}
