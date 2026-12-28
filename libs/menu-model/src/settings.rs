//! The menu data the application settings give, and the settings a chosen menu entry writes (F-UI-06, F-UI-12,
//! FS-19-02, FS-19-09).
//!
//! Original: `MainMenuBuilder` reads `Program.Settings` and the default task settings; the menu handlers write them.
//! Ported from: `$TS apps/desktop/src/main/menu-model.ts` (`buildMenuContext`) and `menu-actions.ts` (`runMenuAction`).
//! Pure functions over the application document's own casing (`DisableUpload`, `DefaultTaskSettings.AfterCaptureJob`).

use crate::destinations::{CatalogEntry, DestinationDefaults, DestinationKind, build_destination_lists};
use crate::model::{MenuAction, MenuContext};
use crate::tools::with_tool_visibility;
use serde_json::{Map, Value, json};
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES, AfterCaptureTasks, AfterUploadTasks};

/// Top-level keys of the application document that the menus and the main window read, copied by
/// [`pick_menu_settings`]. None holds a secret or a path: they are switches, names and numbers.
pub const MENU_SETTING_KEYS: [&str; 22] = [
    "DisableUpload",
    "DisableHotkeys",
    "HiddenTools",
    "ThemeOptions",
    "ShowThumbnailTitle",
    "ThumbnailTitleLocation",
    "ThumbnailSize",
    "ThumbnailClickAction",
    "ShowMostRecentTaskFirst",
    "ShowTray",
    "UseWhiteShareXIcon",
    "TrayIconProgressEnabled",
    "TrayLeftClickAction",
    "TrayLeftDoubleClickAction",
    "TrayMiddleClickAction",
    "FirstTimeMinimizeToTray",
    "RecentTasksShowInTrayMenu",
    "TrayAutoExpandCaptureMenu",
    "HistorySaveTasks",
    "HistoryCheckURL",
    "StudioAutoZoom",
    "StudioHideHud",
];

/// The destination members of `DefaultTaskSettings`, by menu category.
const DESTINATION_KEYS: [(DestinationKind, &str); 5] = [
    (DestinationKind::Image, "ImageDestination"),
    (DestinationKind::Text, "TextDestination"),
    (DestinationKind::File, "FileDestination"),
    (DestinationKind::Shortener, "URLShortenerDestination"),
    (DestinationKind::Sharing, "URLSharingServiceDestination"),
];

/// The choice that sends images or text to a file host instead of a host of their own.
const FILE_UPLOADER: &str = "FileUploader";

/// The file destination behind [`FILE_UPLOADER`], by menu category.
const FILE_DESTINATION_KEYS: [(DestinationKind, &str); 2] = [
    (DestinationKind::Image, "ImageFileDestination"),
    (DestinationKind::Text, "TextFileDestination"),
];

/// The file destination of a document that names none (the original's default).
const DEFAULT_FILE_DESTINATION: &str = "Dropbox";

/// A setting a menu entry changes: the dotted path in the application document and its new value.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingWrite {
    /// Dotted path (`DefaultTaskSettings.AfterCaptureJob`).
    pub path: String,
    /// The new value.
    pub value: Value,
}

/// The part of the application document the menus read, in the document's own casing.
pub fn pick_menu_settings(application: &Value) -> Value {
    let mut out = Map::new();
    // The plain top-level members
    for key in MENU_SETTING_KEYS {
        // A member the document lacks keeps its default in the reader
        if let Some(value) = application.get(key) {
            out.insert(key.to_owned(), value.clone());
        }
    }
    // The default task settings: flags, destinations, capture options and the effect preset names
    if let Some(defaults) = application.get("DefaultTaskSettings") {
        let mut picked = Map::new();
        let plain = ["AfterCaptureJob", "AfterUploadJob"]
            .into_iter()
            .chain(DESTINATION_KEYS.iter().map(|(_, key)| *key))
            .chain(FILE_DESTINATION_KEYS.iter().map(|(_, key)| *key));
        // Each flag string and destination name
        for key in plain {
            // A member the document lacks keeps its default in the reader
            if let Some(value) = defaults.get(key) {
                picked.insert(key.to_owned(), value.clone());
            }
        }
        // Only the two capture options the Capture menu shows
        if let Some(capture) = defaults.get("CaptureSettings") {
            let mut options = Map::new();
            // Each option the document has
            for key in ["ShowCursor", "ScreenshotDelay"] {
                // A member the document lacks keeps its default in the reader
                if let Some(value) = capture.get(key) {
                    options.insert(key.to_owned(), value.clone());
                }
            }
            picked.insert("CaptureSettings".to_owned(), Value::Object(options));
        }
        // The preset names (not the effects) and the selected index
        if let Some(image) = defaults.get("ImageSettings") {
            let names: Vec<Value> = image
                .get("ImageEffectPresets")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|preset| json!({ "Name": preset.get("Name").cloned().unwrap_or(Value::Null) }))
                .collect();
            let selected = image
                .get("SelectedImageEffectPreset")
                .cloned()
                .unwrap_or(Value::Null);
            picked.insert(
                "ImageSettings".to_owned(),
                json!({ "ImageEffectPresets": names, "SelectedImageEffectPreset": selected }),
            );
        }
        // The Actions list as labels: a program's name, else the file name of its path (`$TS` `p.name ?? p.path ?? ""`); the
        // programs, their folders and arguments stay out of the view
        if let Some(programs) = defaults.get("ExternalPrograms").and_then(Value::as_array) {
            let labels: Vec<Value> = programs
                .iter()
                .map(|program| {
                    let text = |key: &str| program.get(key).and_then(Value::as_str);
                    // A name that is there wins, even when it is empty
                    let label = text("Name").map(str::to_owned).unwrap_or_else(|| {
                        // Without a name the program's own file name stands in
                        text("Path")
                            .and_then(|path| path.rsplit(['/', '\\']).next())
                            .unwrap_or_default()
                            .to_owned()
                    });
                    Value::String(label)
                })
                .collect();
            picked.insert("ExternalProgramNames".to_owned(), Value::Array(labels));
        }
        out.insert("DefaultTaskSettings".to_owned(), Value::Object(picked));
    }
    Value::Object(out)
}

/// The bit set of a flags string (`"CopyImageToClipboard, SaveImageToFile"`); unknown names and `None` add nothing.
fn bits_of(text: &str, names: &[&str]) -> u32 {
    let mut bits = 0;
    // Names are comma separated, in any case
    for word in text.split(',').map(str::trim) {
        // The bit of a name is its position
        if let Some(index) = names.iter().position(|n| n.eq_ignore_ascii_case(word)) {
            bits |= 1 << index;
        }
    }
    bits
}

/// The flags string of a bit set, in bit order, as the original stores it; no bit is `None`.
fn text_of_bits(bits: u32, names: &[&str]) -> String {
    let words: Vec<&str> = names
        .iter()
        .enumerate()
        .filter(|(index, _)| bits & (1 << index) != 0)
        .map(|(_, name)| *name)
        .collect();
    // An empty set reads `None` in the original's enum text
    if words.is_empty() {
        "None".to_owned()
    } else {
        words.join(", ")
    }
}

/// A member of `DefaultTaskSettings`.
fn default_of<'a>(settings: &'a Value, key: &str) -> Option<&'a Value> {
    settings.get("DefaultTaskSettings")?.get(key)
}

/// A text member of `DefaultTaskSettings`, empty when absent.
fn default_text(settings: &Value, key: &str) -> String {
    default_of(settings, key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A member of `DefaultTaskSettings.CaptureSettings`.
fn capture_of<'a>(settings: &'a Value, key: &str) -> Option<&'a Value> {
    default_of(settings, "CaptureSettings")?.get(key)
}

/// The names stored in `HiddenTools`.
fn hidden_tools_of(settings: &Value) -> Vec<String> {
    settings
        .get("HiddenTools")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// The destination names stored in the default task settings.
fn destination_defaults(settings: &Value) -> DestinationDefaults {
    DestinationDefaults {
        image: default_text(settings, "ImageDestination"),
        text: default_text(settings, "TextDestination"),
        file: default_text(settings, "FileDestination"),
        shortener: default_text(settings, "URLShortenerDestination"),
        sharing: default_text(settings, "URLSharingServiceDestination"),
    }
}

/// Fills `ctx` from the application settings: the upload policy, hidden tools, the default flags, destinations,
/// capture options, hotkey state and effect presets.
pub fn apply_settings(ctx: &mut MenuContext, settings: &Value, catalog: &[CatalogEntry]) {
    // The upload policy: the `DisableUpload` setting (the policy source adds its own flag in the host)
    ctx.upload_disabled |= settings
        .get("DisableUpload")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    ctx.hotkeys_disabled = settings
        .get("DisableHotkeys")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    ctx.hidden_tools = hidden_tools_of(settings);
    // Recent items shows unless the setting is off (the original's default is on)
    ctx.show_recent = settings
        .get("RecentTasksShowInTrayMenu")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    // The Capture submenu opens by itself when the setting is on (`$TS` `autoExpandCapture`; the schema default is off)
    ctx.auto_expand_capture = settings
        .get("TrayAutoExpandCaptureMenu")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // The flag strings of the default task settings
    ctx.after_capture = AfterCaptureTasks::from_bits_truncate(bits_of(
        &default_text(settings, "AfterCaptureJob"),
        &AFTER_CAPTURE_NAMES,
    ));
    ctx.after_upload = AfterUploadTasks::from_bits_truncate(bits_of(
        &default_text(settings, "AfterUploadJob"),
        &AFTER_UPLOAD_NAMES,
    ));
    // The destination radio lists need the catalog; without one the submenu stays empty
    if !catalog.is_empty() {
        ctx.destinations = build_destination_lists(catalog, &destination_defaults(settings));
    }
    // Capture options: the original's defaults are the cursor shown and no delay
    ctx.show_cursor = Some(
        capture_of(settings, "ShowCursor")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    );
    ctx.screenshot_delay = Some(
        capture_of(settings, "ScreenshotDelay")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
    );
    // The preset list under Add image effects
    let presets = default_of(settings, "ImageSettings")
        .and_then(|i| i.get("ImageEffectPresets"))
        .and_then(Value::as_array);
    ctx.image_effect_presets = presets
        .into_iter()
        .flatten()
        .map(|p| {
            p.get("Name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    ctx.selected_image_effect_preset = default_of(settings, "ImageSettings")
        .and_then(|i| i.get("SelectedImageEffectPreset"))
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok());
}

/// One write.
fn write(path: &str, value: Value) -> SettingWrite {
    SettingWrite {
        path: path.to_owned(),
        value,
    }
}

/// The settings a chosen menu entry writes; empty for the entries that run a job or open a window instead.
pub fn setting_writes(action: &MenuAction, settings: &Value, catalog: &[CatalogEntry]) -> Vec<SettingWrite> {
    // One arm per entry that edits the settings
    match action {
        MenuAction::ToggleAfterCapture { task } => {
            // Flip one bit of the default after-capture flags
            let bits = bits_of(&default_text(settings, "AfterCaptureJob"), &AFTER_CAPTURE_NAMES);
            vec![write(
                "DefaultTaskSettings.AfterCaptureJob",
                json!(text_of_bits(bits ^ task.bits(), &AFTER_CAPTURE_NAMES)),
            )]
        }
        MenuAction::ToggleAfterUpload { task } => {
            // Flip one bit of the default after-upload flags
            let bits = bits_of(&default_text(settings, "AfterUploadJob"), &AFTER_UPLOAD_NAMES);
            vec![write(
                "DefaultTaskSettings.AfterUploadJob",
                json!(text_of_bits(bits ^ task.bits(), &AFTER_UPLOAD_NAMES)),
            )]
        }
        MenuAction::Destination { category, id } => destination_write(settings, catalog, category, id),
        MenuAction::ToggleShowCursor => {
            // The cursor shows unless the setting says otherwise, so the toggle turns it off first
            let shown = capture_of(settings, "ShowCursor")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            vec![write(
                "DefaultTaskSettings.CaptureSettings.ShowCursor",
                json!(!shown),
            )]
        }
        MenuAction::SetScreenshotDelay { seconds } => {
            vec![write(
                "DefaultTaskSettings.CaptureSettings.ScreenshotDelay",
                json!(seconds),
            )]
        }
        MenuAction::SetImageEffectPreset { index } => vec![write(
            "DefaultTaskSettings.ImageSettings.SelectedImageEffectPreset",
            json!(index),
        )],
        MenuAction::SetToolVisible { tool, visible } => {
            // The original id of the tool joins or leaves the hidden list
            let hidden = hidden_tools_of(settings);
            vec![write(
                "HiddenTools",
                json!(with_tool_visibility(&hidden, *tool, *visible)),
            )]
        }
        MenuAction::Job { .. }
        | MenuAction::Workflow { .. }
        | MenuAction::OpenWindow { .. }
        | MenuAction::ToggleHotkeys
        | MenuAction::Recent { .. }
        | MenuAction::Restart { .. }
        | MenuAction::ToggleActionsToolbar
        | MenuAction::ShowMainWindow
        | MenuAction::OpenLink { .. }
        | MenuAction::ShowAbout
        | MenuAction::CheckForUpdates
        | MenuAction::Debug { .. }
        | MenuAction::CaptureWindow { .. }
        | MenuAction::CaptureMonitor { .. }
        | MenuAction::OpenTool { .. }
        | MenuAction::Exit => Vec::new(),
    }
}

/// The host (`kind:Name`) that gets the uploads when `id` is chosen in the menu category `category`: the choice itself, or the
/// file destination behind "File uploader".
pub fn destination_in_use(settings: &Value, category: &str, id: &str) -> String {
    let behind = FILE_DESTINATION_KEYS
        .iter()
        .find(|(kind, _)| kind.name() == category && id == FILE_UPLOADER);
    // Every other choice is a host of its own
    let Some((_, key)) = behind else {
        return format!("{category}:{id}");
    };
    let name = default_text(settings, key);
    // A document without the member uses the default
    if name.is_empty() {
        return format!("file:{DEFAULT_FILE_DESTINATION}");
    }
    format!("file:{name}")
}

/// The write of a destination choice: the member of the category, only when the catalog knows the name.
fn destination_write(
    settings: &Value,
    catalog: &[CatalogEntry],
    category: &str,
    id: &str,
) -> Vec<SettingWrite> {
    let current = destination_defaults(settings);
    let next = crate::destinations::with_destination(&current, catalog, category, id);
    // An unknown category or name leaves the defaults as they were
    if next == current {
        return Vec::new();
    }
    // The member of the category holds the new name
    DESTINATION_KEYS
        .iter()
        .find(|(kind, _)| kind.name() == category)
        .map(|(_, key)| vec![write(&format!("DefaultTaskSettings.{key}"), json!(id))])
        .unwrap_or_default()
}
