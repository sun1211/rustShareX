//! One-way import of a Recordly project (RL-AP-10): the file is read, never written.

use crate::cursor::CursorStyle;
use crate::project::{Project, ProjectError};
use crate::regions::{Annotation, AnnotationKind};
use serde_json::{Map, Value, json};
use sx_http_codec::url_encoding::percent_decode;

/// Pictures that come with Recordly and the picture of the desktop: names, not files of the user (`$RL` `wallpapers.ts`).
const OWN_WALLPAPERS: [&str; 3] = ["/wallpapers/", "wallpapers/", "desktop-wallpaper"];

/// The path behind a `file://` address; everything else stays as it is.
fn path_of(text: &str) -> String {
    // Only addresses need work
    let Some(address) = text.strip_prefix("file://") else {
        // A path already
        return text.to_owned();
    };
    let path = percent_decode(address).unwrap_or_else(|_| address.to_owned());
    // Without a slash it begins with the name of a server
    let Some(local) = path.strip_prefix('/') else {
        return format!("//{path}");
    };
    // A drive letter has no slash before it
    if local.as_bytes().get(1) == Some(&b':') {
        local.to_owned()
    } else {
        path
    }
}

/// The webcam as this app stores it: the corner of older files is a position, their zoom scale a switch.
fn rename_webcam(webcam: &mut Map<String, Value>) {
    // The newer name wins when both are there
    if let Some(corner) = webcam.get("corner").cloned() {
        webcam.entry("positionPreset").or_insert(corner);
    }
    // Any scale meant that the webcam follows the zoom
    if let Some(scale) = webcam.get("zoomScaleEffect").and_then(Value::as_f64) {
        webcam.entry("reactToZoom").or_insert(json!(scale > 0.0));
    }
}

/// The picture of an annotation: older steps kept it beside an empty content.
fn picture_of(annotation: &Annotation, stored: &[Value]) -> Option<String> {
    let of = |one: &&Value| one.get("id").and_then(Value::as_str) == Some(&annotation.id);
    let picture = stored.iter().find(of)?.get("imageContent")?.as_str()?;
    (annotation.kind == AnnotationKind::Image && annotation.content.is_empty()).then(|| picture.to_owned())
}

impl Project {
    /// Reads a `.recordly` file. Most names are the same in both apps; what only Recordly has gets the default here. Its undo steps
    /// are left out. A picture inside the file stays in the content of its annotation as a `data:` address.
    ///
    /// # Errors
    /// [`ProjectError`].
    pub fn from_recordly(text: &str) -> Result<Self, ProjectError> {
        let mut root: Value = serde_json::from_str(text)?;
        // Before the reader looks at it
        if let Some(webcam) = root.pointer_mut("/editor/webcam").and_then(Value::as_object_mut) {
            rename_webcam(webcam);
        }
        let mut project = Self::from_json(&root.to_string())?;
        project.history = None;
        project.video_path = path_of(&project.video_path);
        let editor = &mut project.editor;
        let usual = crate::frame::FrameLook::default().wallpaper;
        let is_own = OWN_WALLPAPERS
            .iter()
            .any(|own| editor.frame.wallpaper.starts_with(own));
        // Those are not on this computer
        editor.frame.wallpaper = if is_own {
            usual
        } else {
            path_of(&editor.frame.wallpaper)
        };
        let cursor = root.pointer("/editor/cursorStyle").and_then(Value::as_str);
        // Its two names of the light cursor
        if matches!(cursor, Some("tahoe-inverted" | "mono")) {
            editor.cursor.cursor_style = CursorStyle::Inverted;
        }
        editor.webcam.source_path = editor.webcam.source_path.as_deref().map(path_of);
        // Sounds are files beside the project
        for sound in &mut editor.audio {
            sound.audio_path = path_of(&sound.audio_path);
        }
        let stored = root
            .pointer("/editor/annotationRegions")
            .and_then(Value::as_array);
        // Only pictures have a second content
        for annotation in &mut editor.annotations {
            // Kept when the content is there
            if let Some(picture) = picture_of(annotation, stored.map_or(&[], Vec::as_slice)) {
                annotation.content = picture;
            }
        }
        Ok(project)
    }
}
