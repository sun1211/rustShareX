//! Reads what the editor can open: a recording session, a project file or a plain video (RL-AP-08).

use std::path::Path;
use sx_platform::fs::FileSystem;
use sx_studio_model::{Editor, Project, SessionManifest};

/// The end of a session manifest's name.
const SESSION: &str = ".session.json";
/// The end of a project file's name (ADR 0025).
const PROJECT: &str = ".sxstudio";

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
    };
    // A project brings its edits
    if path.ends_with(PROJECT) {
        let mut project = Project::from_json(&text()?).ok()?;
        project.video_path = beside(path, &project.video_path);
        // The path of its video is absolute now
        return Some(project);
    }
    // A new recording starts with the frame that suits what was recorded
    if path.ends_with(SESSION) {
        let manifest = SessionManifest::from_json(&text()?)?;
        let mut project = fresh(beside(path, &manifest.video_file_name));
        project.editor.frame.padding = manifest.capture_source_kind.default_padding();
        // A window gets padding, a screen fills the canvas
        return Some(project);
    }
    Some(fresh(path.to_owned()))
}
