//! The task menu actions that need a file of the task: the clipboard copies of the file, the thumbnail and the text, the
//! tool windows (beautify, effects, pin, analyze, trim video, trim GIF) and the combine of the selected pictures (BUG-11).
//!
//! Original: `UploadInfoManager` (the entries of the thumbnail list menu) and `UploadInfoStatus` (the kind of file each
//! entry needs). Ported from: `$TS packages/core/src/services/task-actions-service.ts` (the `copy-*`, `beautify-image`,
//! `add-effects`, `pin`, `trim-*`, `analyze-image` and `combine-*` cases) and `apps/desktop/src/main/index.ts` (what each
//! hook does). An action whose file is gone or of the wrong kind answers `not-applicable` and changes nothing.

use super::{ActionOutput, start_picture_task};
use crate::model::TaskRecord;
use crate::state::TasksDeps;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_codecs::{PngOptions, decode_image, encode_png};
use sx_kernel::effects::Effect;
use sx_kernel::{CommandRequest, Ctx};
use sx_tools_image::{CombinerAlignment, CombinerOptions, CombinerOrientation, combine_images};

/// Extensions of picture files (`$TS` `TASK_IMAGE_EXTENSIONS`, the lists the task menu follows).
const IMAGE_EXTENSIONS: [&str; 9] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "ico"];
/// Extensions of video files (`$TS` `TASK_VIDEO_EXTENSIONS`).
const VIDEO_EXTENSIONS: [&str; 8] = ["mp4", "webm", "mkv", "mov", "avi", "wmv", "flv", "m4v"];
/// Extensions of text files (`$TS` `TASK_TEXT_EXTENSIONS`).
const TEXT_EXTENSIONS: [&str; 15] = [
    "txt", "log", "md", "json", "xml", "csv", "html", "htm", "css", "js", "ts", "cs", "ini", "yaml", "yml",
];
/// The eight bytes every PNG starts with.
const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// The kind of file an action needs.
#[derive(Clone, Copy)]
enum Needs {
    /// Any existing file.
    Any,
    /// A picture (`isImageFile`).
    Image,
    /// A video (`isVideoFile`).
    Video,
    /// A GIF (`isGifFile`).
    Gif,
    /// A text file (`isTextFile`).
    Text,
}

/// What a copy puts on the clipboard.
#[derive(Clone, Copy)]
enum Put {
    /// The file, as a file list.
    File,
    /// The picture of the file, as a PNG.
    Picture,
    /// The text of the file.
    Text,
}

/// The extension of a path, lower case, read the way the task menu reads it (`task_menu::extension_of`, `$TS` `extensionOf`),
/// so that an entry the menu lists is an action that applies.
fn extension_of(path: &str) -> String {
    // The query string or fragment is not part of the file name
    let name = path.split(['?', '#']).next().unwrap_or("");
    let separator = name.rfind(['/', '\\']);
    // A dot only inside a folder name is no extension: it must come after the last folder separator
    match name.rfind('.') {
        Some(dot) if separator.is_none_or(|s| dot > s) => name.get(dot + 1..).unwrap_or("").to_lowercase(),
        Some(_) | None => String::new(),
    }
}

/// The path when it is an existing file of the kind `needs` (`UploadInfoStatus.IsFileExist`, `IsImageFile`, ...).
fn fitting_file(d: &TasksDeps, path: &Option<String>, needs: Needs) -> Option<String> {
    let path = path.as_deref().filter(|p| !p.is_empty())?;
    let extension = extension_of(path);
    // A file name without an extension is no file of the menu's kinds
    if extension.is_empty() {
        return None;
    }
    // The file must exist, and a folder is no file
    if !d.fs.stat(Path::new(path)).is_ok_and(|stat| !stat.is_dir) {
        return None;
    }
    // Each kind has its extension list; a GIF is also a picture
    let fits = match needs {
        Needs::Any => true,
        Needs::Image => IMAGE_EXTENSIONS.contains(&extension.as_str()),
        Needs::Video => VIDEO_EXTENSIONS.contains(&extension.as_str()),
        Needs::Gif => extension == "gif",
        Needs::Text => TEXT_EXTENSIONS.contains(&extension.as_str()),
    };
    fits.then(|| path.to_owned())
}

/// The PNG of a picture file: a PNG as it is, any other picture decoded and encoded (the clipboard takes PNG only).
/// Shared with `clipboard.copy_image` (BUG-13), which copies the same picture files.
pub(super) fn png_of(bytes: Vec<u8>) -> Option<Vec<u8>> {
    // A PNG needs no work
    if bytes.starts_with(&PNG_SIGNATURE) {
        return Some(bytes);
    }
    // A JPEG (thumbnail) or any other format: decode with the file's orientation, then encode as PNG
    let image = decode_image(&bytes, true).ok()?;
    encode_png(&image, &PngOptions::default()).ok()?.bytes
}

/// Puts the content of `path` on the clipboard; a file that cannot be read or a clipboard that refuses is a quiet no-op,
/// as for the other copies.
fn put(d: &TasksDeps, path: &str, what: Put) {
    // One arm per kind of content
    match what {
        Put::File => {
            let _ = d.clipboard.write_files(&[PathBuf::from(path)]);
        }
        Put::Picture => {
            // Only a picture that can be read and turned into a PNG is copied
            if let Some(png) = d.fs.read(Path::new(path)).ok().and_then(png_of) {
                let _ = d.clipboard.write_image(&png);
            }
        }
        Put::Text => {
            // The text exactly as the file has it (a byte that is no UTF-8 reads as the replacement character)
            if let Ok(bytes) = d.fs.read(Path::new(path)) {
                let _ = d.clipboard.write_text(&String::from_utf8_lossy(&bytes));
            }
        }
    }
}

/// `copy-file`, `copy-thumbnail-file`, `copy-image`, `copy-thumbnail-image` and `copy-text` on the first selected task
/// (`$TS` `task-actions-service.ts:228-259`).
pub(super) fn copy(ctx: &mut Ctx, d: &Arc<TasksDeps>, action: &str, first: &TaskRecord) -> ActionOutput {
    // Where the content comes from, what kind of file it must be and what goes on the clipboard
    let (path, needs, what) = match action {
        "copy-file" => (&first.file_path, Needs::Any, Put::File),
        "copy-thumbnail-file" => (&first.result.thumbnail_path, Needs::Any, Put::File),
        "copy-image" => (&first.file_path, Needs::Image, Put::Picture),
        // The thumbnail is a JPEG file of its own: any existing thumbnail can be copied
        "copy-thumbnail-image" => (&first.result.thumbnail_path, Needs::Any, Put::Picture),
        "copy-text" => (&first.file_path, Needs::Text, Put::Text),
        // Not one of the copies of this module
        _ => return ActionOutput::no("not-available-yet"),
    };
    // A file that is gone or of the wrong kind copies nothing
    let Some(path) = fitting_file(d, path, needs) else {
        return ActionOutput::no("not-applicable");
    };
    // The clipboard is written as a recorded effect
    let d = Arc::clone(d);
    ctx.effect(Effect {
        name: "tasks.copy_menu",
        run: Box::new(move |_env| {
            put(&d, &path, what);
            None
        }),
        failure: None,
    });
    ActionOutput::ok()
}

/// `beautify-image`, `add-effects`, `pin`, `analyze-image`, `trim-video` and `trim-gif` on the first selected task: the
/// commands the History window sends for its own rows (`$TS` `task-actions-service.ts:279-300`, `index.ts:512-515, 540-543`).
pub(super) fn open_tool(ctx: &mut Ctx, d: &Arc<TasksDeps>, action: &str, first: &TaskRecord) -> ActionOutput {
    // The kind of file, the command that opens the window first (the trimmers) and the command that loads the file
    let (needs, window, open, member) = match action {
        "beautify-image" => (Needs::Image, None, "editor.beautify", "file"),
        "add-effects" => (Needs::Image, None, "effects.open", "file"),
        "pin" => (Needs::Image, None, "pin.from_file", "file"),
        "analyze-image" => (Needs::Image, None, "tools_image.analyze.start", "file"),
        "trim-video" => (
            Needs::Video,
            Some("video_trimmer.open_window"),
            "video_trimmer.open",
            "path",
        ),
        "trim-gif" => (
            Needs::Gif,
            Some("gif_tools.open_window"),
            "gif_tools.open",
            "path",
        ),
        // Not one of the tools of this module
        _ => return ActionOutput::no("not-available-yet"),
    };
    // A file that is gone or of the wrong kind opens nothing
    let Some(file) = fitting_file(d, &first.file_path, needs) else {
        return ActionOutput::no("not-applicable");
    };
    // The trimmers open their window first, then load the file
    if let Some(window) = window {
        ctx.enqueue(CommandRequest {
            id: window.into(),
            params: json!({}),
        });
    }
    // The command takes the file under its own member name
    let mut params = Map::new();
    params.insert(member.to_owned(), Value::String(file));
    ctx.enqueue(CommandRequest {
        id: open.into(),
        params: Value::Object(params),
    });
    ActionOutput::ok()
}

/// The options of a combine: the saved `ImageCombinerOptions` of the default task settings (`saved`, `null` when none) with
/// the orientation of the action over them; a member that is missing or of the wrong kind keeps its default (`$TS`
/// `index.ts:545-548`: the saved options first, the orientation of the action over them, the defaults only when nothing is saved).
fn combiner_options(saved: &Value, action: &str) -> CombinerOptions {
    let defaults = CombinerOptions::default();
    // A whole-number member, the default when missing or no number
    let number = |key: &str, fallback: i64| saved.get(key).and_then(Value::as_i64).unwrap_or(fallback);
    CombinerOptions {
        // The action id names the orientation, whatever orientation was saved
        orientation: if action == "combine-horizontal" {
            CombinerOrientation::Horizontal
        } else {
            CombinerOrientation::Vertical
        },
        // The members of `ImageCombinerAlignment` by name
        alignment: match saved.get("Alignment").and_then(Value::as_str) {
            Some("Center") => CombinerAlignment::Center,
            Some("RightOrBottom") => CombinerAlignment::RightOrBottom,
            Some("LeftOrTop") => CombinerAlignment::LeftOrTop,
            // A name that is no member, or none: the default
            Some(_) | None => defaults.alignment,
        },
        space: number("Space", defaults.space),
        wrap_after: number("WrapAfter", defaults.wrap_after),
        auto_fill_background: saved
            .get("AutoFillBackground")
            .and_then(Value::as_bool)
            .unwrap_or(defaults.auto_fill_background),
    }
}

/// `combine-horizontal` and `combine-vertical`: the existing pictures of the selection, in selection order, joined with the
/// saved combiner options of the default task settings (the defaults when none are saved) and the orientation of the action,
/// then run as a new image task (`$TS` `task-actions-service.ts:301-311`, `index.ts:544-548`; original
/// `TaskHelpers.CombineImages`).
pub(super) fn combine(
    ctx: &mut Ctx,
    d: &Arc<TasksDeps>,
    action: &str,
    selection: &[TaskRecord],
) -> ActionOutput {
    // The selected tasks keep their order; only the ones with an existing picture file count
    let paths: Vec<String> = selection
        .iter()
        .filter_map(|r| fitting_file(d, &r.file_path, Needs::Image))
        .collect();
    // Fewer than two pictures cannot be combined
    if paths.len() < 2 {
        return ActionOutput::no("not-applicable");
    }
    let mut images = Vec::with_capacity(paths.len());
    // Each picture is read and decoded with its orientation applied, as the combiner tool does
    for path in &paths {
        // A picture that cannot be read or decoded cannot be combined: nothing is started
        let Some(image) =
            d.fs.read(Path::new(path))
                .ok()
                .and_then(|bytes| decode_image(&bytes, true).ok())
        else {
            // The whole combine is refused
            return ActionOutput::no("not-applicable");
        };
        images.push(image);
    }
    // The options the user saved (the pipeline holds the application document's copy) with the orientation of the action
    let options = combiner_options(&d.pipeline.settings().combiner_options, action);
    // The same layout and drawing as the combiner tool window
    let Ok(Some(combined)) = combine_images(&images, &options) else {
        return ActionOutput::no("not-applicable");
    };
    // The picture runs the image pipeline like a capture; it has no settings of its own, so the default task settings
    // (the pipeline's flags) decide what happens to it
    match start_picture_task(ctx, d, combined, ("", ""), Some(&json!({})), Value::Null) {
        Ok(()) => ActionOutput::ok(),
        // Without a task list nothing could be started
        Err(_) => ActionOutput::no("not-applicable"),
    }
}
