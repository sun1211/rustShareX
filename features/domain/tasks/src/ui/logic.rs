//! The rules of the dialogs, free of drawing (ported from `$TS pipeline-dialogs.tsx` helpers and the original's
//! `OnWindowKeyDown` of the file-exists form).

use super::model::BeforeUploadView;
use serde::Deserialize;
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;

/// The flag the Copy button narrows a run to.
pub const COPY_ONLY: &str = "CopyImageToClipboard";

/// The after-capture flags that are not offered in the window (they open the dialogs themselves).
const MENU_FLAGS: [&str; 2] = ["ShowQuickTaskMenu", "ShowAfterCaptureWindow"];

/// The after-capture flags the window lists.
pub fn window_after_capture_flags() -> Vec<&'static str> {
    // Every flag but the two that open a dialog
    AFTER_CAPTURE_NAMES
        .iter()
        .copied()
        .filter(|f| !MENU_FLAGS.contains(f))
        .collect()
}

/// Whether the window lists `flag` (the two dialog-opening flags are left out).
pub fn is_window_flag(flag: &str) -> bool {
    !MENU_FLAGS.contains(&flag)
}

/// The after-upload flags the window lists.
pub fn window_after_upload_flags() -> [&'static str; 6] {
    AFTER_UPLOAD_NAMES
}

/// One switch per name of `names`: set when the comma-separated `text` names it (case-insensitive).
pub fn flag_set(text: &str, names: &[&str]) -> Vec<bool> {
    // Tokens of the text, trimmed
    let tokens: Vec<&str> = text.split(',').map(str::trim).collect();
    names
        .iter()
        .map(|n| tokens.iter().any(|t| t.eq_ignore_ascii_case(n)))
        .collect()
}

/// The text form of `on` over `names`: set names joined by ", " in order, or "None".
pub fn join_flags(names: &[&str], on: &[bool]) -> String {
    let set: Vec<&str> = names
        .iter()
        .zip(on)
        .filter(|(_, on)| **on)
        .map(|(n, _)| *n)
        .collect();
    // The empty set has its own name in the original
    match set.is_empty() {
        true => "None".to_owned(),
        false => set.join(", "),
    }
}

/// Splits `file` into its stem and its extension with the dot.
pub fn split_extension(file: &str) -> (String, String) {
    // A dot after the first character starts the extension
    match file.rfind('.').filter(|i| *i > 0) {
        Some(i) => (file[..i].to_owned(), file[i..].to_owned()),
        None => (file.to_owned(), String::new()),
    }
}

/// A quick task preset (a task settings preset of the original).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickPreset {
    /// The preset's own name, when set.
    #[serde(default)]
    pub name: String,
    /// After-capture flags, as text.
    pub after_capture_tasks: String,
    /// After-upload flags, as text.
    pub after_upload_tasks: String,
}

impl QuickPreset {
    /// A preset of `name` with the given flag texts.
    pub fn new(name: &str, after_capture: &str, after_upload: &str) -> Self {
        Self {
            name: name.to_owned(),
            after_capture_tasks: after_capture.to_owned(),
            after_upload_tasks: after_upload.to_owned(),
        }
    }
}

/// The names of the flags in `text`, none for "None" or empty.
fn names_of(text: &str) -> Vec<&str> {
    text.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("None"))
        .collect()
}

/// A preset without capture tasks is only a divider in the menu.
pub fn is_separator_preset(preset: &QuickPreset) -> bool {
    names_of(&preset.after_capture_tasks).is_empty()
}

/// The menu text of a preset: its name, else the tasks spelled out with the after-upload part after a bullet.
pub fn quick_task_label(preset: &QuickPreset, humanize: &dyn Fn(&str) -> String) -> String {
    // A named preset shows its name
    if !preset.name.is_empty() {
        return preset.name.clone();
    }
    let spell = |text: &str| {
        names_of(text)
            .into_iter()
            .map(humanize)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let capture = spell(&preset.after_capture_tasks);
    let upload = spell(&preset.after_upload_tasks);
    // The upload part follows only when there is one
    match upload.is_empty() {
        true => capture,
        false => format!("{capture} • {upload}"),
    }
}

/// An upload destination to pick.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    /// Stable id, `category:Host`.
    pub id: String,
    /// The host's name.
    pub host: String,
    /// The custom uploader's name, when it is one.
    #[serde(default)]
    pub custom_name: Option<String>,
}

impl Destination {
    /// A destination.
    pub fn new(id: &str, host: &str, custom_name: Option<&str>) -> Self {
        Self {
            id: id.to_owned(),
            host: host.to_owned(),
            custom_name: custom_name.map(str::to_owned),
        }
    }
}

/// The radio text of a destination: the host, or "Custom [name]" for a custom uploader.
pub fn destination_label(i18n: &I18n, destination: &Destination) -> String {
    match &destination.custom_name {
        Some(name) => i18n.tr_args(
            "pipe.custom.uploader",
            &[("name", MessageArg::Text(name.clone()))],
            None,
        ),
        None => destination.host.clone(),
    }
}

/// Whether `name` can serve as the new file name: not empty and not the taken name in another case.
pub fn can_use_new_name(name: &str, stem: &str) -> bool {
    !name.is_empty() && !name.eq_ignore_ascii_case(stem)
}

/// What Enter does in the file-exists name field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnterRule {
    /// An empty name: nothing.
    Nothing,
    /// The taken name in any case: overwrite.
    Overwrite,
    /// A new name: rename.
    Rename,
}

/// The Enter rule of the file-exists form for `name`.
pub fn enter_rule(name: &str, stem: &str) -> EnterRule {
    // Empty first, then the same name, else a rename
    match (name.is_empty(), name.eq_ignore_ascii_case(stem)) {
        (true, _) => EnterRule::Nothing,
        (false, true) => EnterRule::Overwrite,
        (false, false) => EnterRule::Rename,
    }
}

/// The preview size text, `"w × h"`, when both sides are known.
pub fn size_text(width: Option<u32>, height: Option<u32>) -> Option<String> {
    width.zip(height).map(|(w, h)| format!("{w} × {h}"))
}

/// The `file://` URI of a local path, as text (the after-upload window's `fileUri` variable); pictures go through the kit's
/// cache, never through this.
pub fn file_uri(path: &str) -> String {
    sx_ui_kit::thumb::file_uri(path)
}

/// The directory part of `path`, with a trailing separator, or empty.
pub fn dir_of(path: &str) -> String {
    // Everything up to the last separator of either kind
    path.rfind(['/', '\\'])
        .map_or(String::new(), |i| path[..=i].to_owned())
}

/// The file-exists view of a taken `path`.
pub fn exists_view_of(path: &str) -> super::model::FileExistsView {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let (stem, extension) = split_extension(file);
    super::model::FileExistsView {
        path: path.to_owned(),
        unique_name: format!("{stem} (2){extension}"),
        stem,
        extension,
    }
}

/// The text of a byte count in MB (10^6 bytes, as `$TS` `megabytesText` writes it) with one decimal.
pub fn size_mb(bytes: u64) -> String {
    // Tenths of a MB, integer arithmetic only
    let tenths = bytes.saturating_mul(10) / 1_000_000;
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

/// The destination the upload would use now, when it is one of the choices.
fn get_current_destination(view: &BeforeUploadView) -> Option<&Destination> {
    view.current
        .as_ref()
        .and_then(|id| view.destinations.iter().find(|d| &d.id == id))
}

/// The words of the before-upload prompt drawn in bold: the file name and the current destination (`$TS renderEmphasis`).
pub fn before_emphasis(i18n: &I18n, view: &BeforeUploadView) -> Vec<String> {
    let target = get_current_destination(view).map(|d| destination_label(i18n, d));
    std::iter::once(view.file_name.clone()).chain(target).collect()
}

/// The prompt line of the before-upload window: it names the file and the destination the upload would use, or asks to
/// choose one when that destination is not among the choices (`$TS` `getPrompt`).
pub fn before_prompt(i18n: &I18n, view: &BeforeUploadView) -> String {
    // The prompt names the current destination, or asks to choose one
    match get_current_destination(view) {
        Some(destination) => i18n.tr_args(
            "pipe.before.prompt",
            &[
                ("name", MessageArg::Text(view.file_name.clone())),
                (
                    "destination",
                    MessageArg::Text(destination_label(i18n, destination)),
                ),
            ],
            None,
        ),
        None => i18n.tr("pipe.before.choose"),
    }
}
