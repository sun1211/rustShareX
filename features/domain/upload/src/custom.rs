//! The custom uploader library of the settings window (S-CU-01): the list in `UploadersConfig.CustomUploadersList` with the five
//! "selected" indexes, import and export of `.sxcu` files, a test upload through the real engine, and the URL syntax test.
//!
//! Original: `CustomUploaderSettingsViewModel`. Ported from: `$TS custom-uploader-service.ts`. The window shows and edits; every
//! rule lives here. Items are the settings document's own values (`Name`, `RequestURL`, …), so patches use the schema names.

use crate::config::UploadersStore;
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;
use sx_platform::time::Random;
use sx_sharex_json::{Eol, Number, Object, Value, WriteOptions, read_json, write_json};
use sx_sxcu::{
    DestinationFlag, Item, NoPrompts, ParserOptions, ResponseInfo, decode_sxcu, encode_sxcu,
    format_destination_flags, has_inline_secrets, host_name_of_url, parse_template, prepare_import,
};

/// A 1 × 1 PNG: the picture the image and file tests upload (the original uploads the ShareX logo).
const TEST_PICTURE: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00,
    0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xcf, 0xc0, 0x50, 0x0f, 0x00, 0x04,
    0x85, 0x01, 0x80, 0x84, 0xa9, 0x8c, 0x21, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42,
    0x60, 0x82,
];

/// The text members an update may set.
const STRING_FIELDS: [&str; 8] = [
    "Name",
    "RequestURL",
    "FileFormName",
    "Data",
    "URL",
    "ThumbnailURL",
    "DeletionURL",
    "ErrorMessage",
];
/// The dictionaries an update may set.
const DICT_FIELDS: [&str; 3] = ["Parameters", "Headers", "Arguments"];
/// The HTTP methods of the window.
const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
/// The bodies the engine knows.
const BODIES: [&str; 6] = [
    "None",
    "MultipartFormData",
    "FormURLEncoded",
    "JSON",
    "XML",
    "Binary",
];

/// The refusal of an opened `.sxcu` file that cannot be read.
// Ported: $TS apps/desktop/src/main/intent-handlers.ts `import-custom-uploader`
pub const OPEN_UNREADABLE: &str = "The custom uploader file could not be read.";
/// The refusal of an export without a selected uploader (the original's first check).
pub const EXPORT_NO_SELECTION: &str = "Select a custom uploader to export.";
/// The refusal of an export without a request URL (the original's second check).
pub const EXPORT_NO_URL: &str = "Request URL must be configured before exporting.";
/// The refusal of an export without a destination type (the original's third check).
pub const EXPORT_NO_TYPE: &str = "At least one destination type must be selected before exporting.";

/// One destination type: the flag, the key of its selected index, and the task-settings member and value that make it the default.
struct Kind {
    flag: DestinationFlag,
    selected: &'static str,
    destination: &'static str,
    custom: &'static str,
}

/// The five destination types in bit order.
const KINDS: [Kind; 5] = [
    Kind {
        flag: DestinationFlag::ImageUploader,
        selected: "CustomImageUploaderSelected",
        destination: "ImageDestination",
        custom: "CustomImageUploader",
    },
    Kind {
        flag: DestinationFlag::TextUploader,
        selected: "CustomTextUploaderSelected",
        destination: "TextDestination",
        custom: "CustomTextUploader",
    },
    Kind {
        flag: DestinationFlag::FileUploader,
        selected: "CustomFileUploaderSelected",
        destination: "FileDestination",
        custom: "CustomFileUploader",
    },
    Kind {
        flag: DestinationFlag::UrlShortener,
        selected: "CustomURLShortenerSelected",
        destination: "URLShortenerDestination",
        custom: "CustomURLShortener",
    },
    Kind {
        flag: DestinationFlag::UrlSharingService,
        selected: "CustomURLSharingServiceSelected",
        destination: "URLSharingServiceDestination",
        custom: "CustomURLSharingService",
    },
];

/// A `.sxcu` file handed to an import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SxcuFile {
    /// The file name (only `.sxcu` is imported).
    pub name: String,
    /// The file text.
    pub text: String,
}

/// An exported file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportedFile {
    /// `<name>.sxcu`.
    pub file_name: String,
    /// The file text.
    pub text: String,
}

/// One row of the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The position in the list.
    pub index: usize,
    /// The name, else the request host, else the original's fallback.
    pub title: String,
    /// The host of the request URL.
    pub host: String,
    /// The request URL.
    pub request_url: String,
    /// The destination types.
    pub destinations: Vec<DestinationFlag>,
    /// Holds credentials (secret-named headers, parameters or arguments): exporting it warns first.
    pub has_secrets: bool,
}

/// The list and the active uploader per destination type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    /// The uploaders.
    pub items: Vec<Summary>,
    selected: [usize; 5],
}

impl Library {
    /// The active uploader of a destination type.
    pub fn selected(&self, flag: DestinationFlag) -> usize {
        self.selected[KINDS.iter().position(|k| k.flag == flag).unwrap_or(0)]
    }
}

/// What importing files did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Files added.
    pub imported: usize,
    /// The reason each refused file gave.
    pub errors: Vec<String>,
}

/// The answers of the opened-file questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Add (and activate).
    Yes,
    /// Add only.
    No,
    /// Import nothing.
    Cancel,
}

/// A question of the opened-file import (Original: `TaskHelpers.ImportCustomUploader` message boxes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// The window caption.
    pub caption: &'static str,
    /// The question.
    pub message: String,
    /// `YesNo` or `YesNoCancel`.
    pub buttons: &'static str,
}

/// What importing one opened file did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenedImport {
    /// `added`, `activated`, `cancelled` or `refused`.
    pub status: &'static str,
    /// The new position.
    pub index: Option<usize>,
    /// Why the file was refused.
    pub message: Option<String>,
    /// Default task-settings members an activation switches to the custom uploader.
    pub task_settings: Vec<(&'static str, &'static str)>,
}

/// How a test ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestStatus {
    /// The engine ran without errors.
    Completed,
    /// The engine reported errors.
    Failed,
    /// Nothing ran (no such uploader, or a text test without text).
    Cancelled,
}

/// What the test panel shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestOutcome {
    /// How it ended.
    pub status: TestStatus,
    /// The result link (the shortened one first).
    pub url: String,
    /// The error texts.
    pub errors: Vec<String>,
    /// The response text.
    pub response_text: String,
}

/// What a test sends instead of the samples.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestInput {
    /// A file (bytes and name) for image and file tests.
    pub file: Option<(Vec<u8>, String)>,
    /// A link for shortener and sharing tests.
    pub url: Option<String>,
}

/// One upload the engine runs.
pub struct UploadRequest<'a> {
    /// `image`, `text` or `file`.
    pub data_type: &'a str,
    /// The name sent.
    pub file_name: &'a str,
    /// The content.
    pub bytes: &'a [u8],
    /// The task settings (the override of the custom uploader is on).
    pub settings: &'a Value,
}

/// What the engine answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineResult {
    /// The link (the shortened one for shorteners).
    pub url: String,
    /// The error texts.
    pub errors: Vec<String>,
    /// The response text.
    pub response_text: String,
}

/// The real upload engine (the task pipeline's uploader), behind a trait so the library can run tests.
pub trait UploadEngine: Send + Sync {
    /// Uploads one file.
    fn upload(&self, request: &UploadRequest<'_>) -> Result<EngineResult, String>;
    /// Shortens a link.
    fn shorten(&self, url: &str, settings: &Value) -> Result<EngineResult, String>;
    /// Shares a link.
    fn share(&self, url: &str, settings: &Value) -> Result<EngineResult, String>;
}

/// The custom uploader service.
pub struct CustomUploaderService {
    store: Arc<dyn UploadersStore>,
    engine: Arc<dyn UploadEngine>,
    random: Arc<dyn Random>,
    version: String,
    listeners: Mutex<Vec<Box<dyn Fn() + Send + Sync>>>,
}

/// The item as the codec's type.
fn item_of(value: &Value) -> Option<Item> {
    let text = write_json(value, WriteOptions { eol: Eol::Lf }).ok()?;
    decode_sxcu(&text).ok()
}

/// An item as a settings value: the schema defaults with what the file wrote on top.
fn value_of(item: &Item) -> Value {
    let mut base = sx_config::default_value("CustomUploaderItem").unwrap_or(Value::Object(Object::new()));
    let written = encode_sxcu(item)
        .ok()
        .and_then(|text| read_json(&text).ok())
        .and_then(|v| v.as_object().cloned());
    // The written members replace the defaults
    if let (Some(target), Some(source)) = (base.as_object_mut(), written) {
        // One insert per written member
        for (key, value) in source.iter() {
            target.insert(key, value.clone());
        }
    }
    base
}

/// The flags named in a `A, B` text.
fn mask_of(text: &str) -> u8 {
    text.split(',').fold(0, |mask, part| {
        let part = part.trim();
        // A known name sets its bit
        mask | DestinationFlag::ALL
            .iter()
            .find(|f| f.name().eq_ignore_ascii_case(part))
            .map_or(0, |f| f.bit())
    })
}

/// "images/texts/files/urls" of the activation question (shortener and sharing are both "urls").
fn destinations_text(mask: u8) -> String {
    let has = |f: DestinationFlag| mask & f.bit() != 0;
    let mut words = Vec::new();
    // Each type adds its word once, in the original's order
    if has(DestinationFlag::ImageUploader) {
        words.push("images");
    }
    // Only this case takes the branch
    if has(DestinationFlag::TextUploader) {
        words.push("texts");
    }
    // Only this case takes the branch
    if has(DestinationFlag::FileUploader) {
        words.push("files");
    }
    // Only this case takes the branch
    if has(DestinationFlag::UrlShortener) || has(DestinationFlag::UrlSharingService) {
        words.push("urls");
    }
    words.join("/")
}

/// The selection inside the list: 0 when it is empty.
fn clamp(value: i64, count: usize) -> usize {
    // An empty list has only 0
    if count == 0 {
        return 0;
    }
    usize::try_from(value.max(0)).unwrap_or(0).min(count - 1)
}

/// A whole number value.
fn int(value: i64) -> Value {
    Value::Number(Number::from_i64(value))
}

/// The text member of an item value.
fn text_member(item: &Value, key: &str) -> String {
    item.as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

impl CustomUploaderService {
    /// The service over the uploaders store; `version` is stamped on new items and checked on import.
    pub fn new(
        store: Arc<dyn UploadersStore>,
        engine: Arc<dyn UploadEngine>,
        random: Arc<dyn Random>,
        version: &str,
    ) -> Self {
        Self {
            store,
            engine,
            random,
            version: version.to_owned(),
            listeners: Mutex::new(Vec::new()),
        }
    }

    /// Registers a listener of the `changed` event.
    pub fn on_changed(&self, listener: Box<dyn Fn() + Send + Sync>) {
        if let Ok(mut all) = self.listeners.lock() {
            all.push(listener);
        }
    }

    /// The items of the list.
    fn list(&self) -> Vec<Value> {
        self.store
            .get()
            .as_object()
            .and_then(|o| o.get("CustomUploadersList"))
            .and_then(Value::as_array)
            .map(<[Value]>::to_vec)
            .unwrap_or_default()
    }

    /// The stored selection of a destination type.
    fn selection(obj: &Object, key: &str) -> i64 {
        obj.get(key).and_then(Value::as_f64).map_or(0, |n| n as i64)
    }

    /// Applies a change to the document, keeps the selections inside the list, saves and announces.
    fn change(&self, edit: impl FnOnce(&mut Object)) {
        let mut doc = self.store.get();
        // Only an object document can change
        let Some(obj) = doc.as_object_mut() else {
            return;
        };
        edit(obj);
        let count = obj
            .get("CustomUploadersList")
            .and_then(Value::as_array)
            .map_or(0, <[Value]>::len);
        // Every selection stays inside the list (0 when empty)
        for kind in &KINDS {
            let kept = clamp(Self::selection(obj, kind.selected), count);
            obj.insert(kind.selected, int(i64::try_from(kept).unwrap_or(0)));
        }
        self.store.replace(doc);
        self.store.save_soon();
        // Announce to every listener
        if let Ok(all) = self.listeners.lock() {
            // Once per element
            for listener in all.iter() {
                listener();
            }
        }
    }

    /// Adds an item to the end and returns its index.
    fn append(&self, item: Value) -> usize {
        // The new item's position is the old length
        let index = self.list().len();
        self.change(|obj| {
            let mut items = obj
                .get("CustomUploadersList")
                .and_then(Value::as_array)
                .map(<[Value]>::to_vec)
                .unwrap_or_default();
            items.push(item);
            obj.insert("CustomUploadersList", Value::Array(items));
        });
        index
    }

    /// The list and the selections.
    pub fn library(&self) -> Library {
        let doc = self.store.get();
        let obj = doc.as_object();
        let items = self
            .list()
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                let item = item_of(value)?;
                Some(Summary {
                    index,
                    title: item.display_name(),
                    host: host_name_of_url(&item.request_url),
                    request_url: item.request_url.clone(),
                    destinations: DestinationFlag::ALL
                        .iter()
                        .copied()
                        .filter(|f| item.has_destination(*f))
                        .collect(),
                    has_secrets: has_inline_secrets(&item),
                })
            })
            .collect();
        let mut selected = [0; 5];
        // One stored index per destination type
        for (slot, kind) in selected.iter_mut().zip(KINDS.iter()) {
            *slot = obj.map_or(0, |o| {
                usize::try_from(Self::selection(o, kind.selected)).unwrap_or(0)
            });
        }
        Library { items, selected }
    }

    /// The item at `index`.
    pub fn get(&self, index: usize) -> Option<Value> {
        self.list().get(index).cloned()
    }

    /// Adds an empty uploader (POST, multipart form data) and returns its index.
    pub fn create(&self) -> usize {
        let mut item = sx_config::default_value("CustomUploaderItem").unwrap_or(Value::Object(Object::new()));
        // A new item is stamped with the running version and uses the original's defaults
        if let Some(obj) = item.as_object_mut() {
            obj.insert("Version", Value::String(self.version.clone()));
            obj.insert("RequestMethod", Value::String("POST".into()));
            obj.insert("Body", Value::String("MultipartFormData".into()));
        }
        self.append(item)
    }

    /// Writes the named members of an item; false when the index or a value is wrong.
    pub fn update(&self, index: usize, patch: &Value) -> bool {
        // Without the expected shape there is nothing to do
        let (Some(mut next), Some(patch)) = (self.get(index), patch.as_object()) else {
            // No such uploader, or the patch is no object
            return false;
        };
        // Without the expected shape there is nothing to do
        let Some(target) = next.as_object_mut() else {
            // A broken item cannot be edited
            return false;
        };
        // 1. Text fields take text only
        for key in STRING_FIELDS {
            // Only the members present in the patch change
            if let Some(value) = patch.get(key) {
                // Without the expected shape there is nothing to do
                let Value::String(_) = value else {
                    // A text field takes text only
                    return false;
                };
                target.insert(key, value.clone());
            }
        }
        // 2. The three dictionaries take text values; an empty one is stored as absent
        for key in DICT_FIELDS {
            // Only the dictionaries present in the patch change
            if let Some(value) = patch.get(key) {
                // Without the expected shape there is nothing to do
                let Some(dict) = value.as_object() else {
                    // Not a dictionary
                    return false;
                };
                // Every value must be text
                if dict.iter().any(|(_, v)| v.as_str().is_none()) {
                    return false;
                }
                target.insert(
                    key,
                    // Only this case takes the branch
                    if dict.is_empty() {
                        Value::Null
                    } else {
                        value.clone()
                    },
                );
            }
        }
        // 3. Method and body must be known to the engine
        for (key, known) in [("RequestMethod", &METHODS[..]), ("Body", &BODIES[..])] {
            // Only the members present in the patch change
            if let Some(value) = patch.get(key) {
                // An unknown name is refused
                if !value.as_str().is_some_and(|s| known.contains(&s)) {
                    return false;
                }
                target.insert(key, value.clone());
            }
        }
        // 4. The flags are re-written in the file's order from the flags they name
        if let Some(value) = patch.get("DestinationType") {
            // Without the expected shape there is nothing to do
            let Some(flags) = value.as_str() else {
                // The flags are text
                return false;
            };
            target.insert(
                "DestinationType",
                Value::String(format_destination_flags(mask_of(flags))),
            );
        }
        self.change(|obj| {
            let mut items = obj
                .get("CustomUploadersList")
                .and_then(Value::as_array)
                .map(<[Value]>::to_vec)
                .unwrap_or_default();
            items[index] = next;
            obj.insert("CustomUploadersList", Value::Array(items));
        });
        true
    }

    /// Copies an item to the end.
    pub fn duplicate(&self, index: usize) -> Option<usize> {
        let item = self.get(index)?;
        Some(self.append(item))
    }

    /// Removes an item; the selections shift as in the original (`FixSelection`).
    pub fn remove(&self, index: usize) -> bool {
        let count = self.list().len();
        // No such uploader
        if index >= count {
            return false;
        }
        let reset = count.saturating_sub(2);
        self.change(|obj| {
            let mut items = obj
                .get("CustomUploadersList")
                .and_then(Value::as_array)
                .map(<[Value]>::to_vec)
                .unwrap_or_default();
            items.remove(index);
            // The removed one resets to the last, later ones move up
            for kind in &KINDS {
                let selected = Self::selection(obj, kind.selected);
                let at = i64::try_from(index).unwrap_or(0);
                // Only this case takes the branch
                let moved = if selected == at {
                    i64::try_from(reset).unwrap_or(0)
                } else if selected > at {
                    selected - 1
                } else {
                    selected
                };
                obj.insert(kind.selected, int(moved));
            }
            obj.insert("CustomUploadersList", Value::Array(items));
        });
        true
    }

    /// Removes every uploader.
    pub fn clear(&self) {
        self.change(|obj| obj.insert("CustomUploadersList", Value::Array(Vec::new())));
    }

    /// Makes an uploader the active one of a destination type; false for an index outside the list.
    pub fn set_selected(&self, flag: DestinationFlag, index: usize) -> bool {
        // Only an uploader of the list can be the active one
        if index >= self.list().len() {
            return false;
        }
        // Without the expected shape there is nothing to do
        let Some(kind) = KINDS.iter().find(|k| k.flag == flag) else {
            // Every flag has a row
            return false;
        };
        self.change(|obj| obj.insert(kind.selected, int(i64::try_from(index).unwrap_or(0))));
        true
    }

    /// Adds `.sxcu` files to the end of the list (Original: `ImportFiles`).
    pub fn import_files(&self, files: &[SxcuFile]) -> ImportReport {
        let mut report = ImportReport::default();
        // Only `.sxcu` files count
        for file in files.iter().filter(|f| f.name.to_lowercase().ends_with(".sxcu")) {
            // A refused file reports its reason and the others go on
            match prepare_import(&file.text, &self.version) {
                Ok(prepared) => {
                    self.append(value_of(&prepared.item));
                    report.imported += 1;
                }
                Err(e) => report.errors.push(e.to_string()),
            }
        }
        report
    }

    /// One `.sxcu` opened from the OS: asks "add?" without destination types, otherwise "make it the active uploader?".
    pub fn import_opened(
        &self,
        file: &SxcuFile,
        ask: &mut dyn FnMut(&Question) -> Option<Answer>,
    ) -> OpenedImport {
        let cancelled = OpenedImport {
            status: "cancelled",
            ..OpenedImport::default()
        };
        // 1. Read and migrate the file; a refused one is never asked about
        let prepared = match prepare_import(&file.text, &self.version) {
            Ok(p) => p,
            Err(e) => {
                // The reason is shown as an error
                return OpenedImport {
                    status: "refused",
                    message: Some(e.to_string()),
                    ..OpenedImport::default()
                };
            }
        };
        let caption = "ShareX - Custom uploader confirmation";
        let mut activate = false;
        // 2. Without a destination type the only question is whether to add it (closing counts as No)
        if prepared.destinations == 0 {
            let message = format!("Would you like to add \"{}\" custom uploader?", prepared.name);
            // Only Yes adds
            if ask(&Question {
                caption,
                message,
                buttons: "YesNo",
            }) != Some(Answer::Yes)
            {
                // Stop here: the rest does not apply
                return cancelled;
            }
        } else {
            let message = format!(
                "Would you like to set \"{}\" as the active custom uploader for {}?",
                prepared.name,
                destinations_text(prepared.destinations)
            );
            // Cancel (or closing the box) imports nothing; No adds without activating
            match ask(&Question {
                caption,
                message,
                buttons: "YesNoCancel",
            }) {
                Some(Answer::Yes) => activate = true,
                Some(Answer::No) => {}
                // Stop here: the rest does not apply
                Some(Answer::Cancel) | None => return cancelled,
            }
        }
        // 3. Append and, when activated, select it per destination type and name the default destinations
        let index = self.append(value_of(&prepared.item));
        let mut task_settings = Vec::new();
        // Activation only touches the types the file names
        if activate {
            // Once per element
            for kind in KINDS.iter().filter(|k| prepared.destinations & k.flag.bit() != 0) {
                self.change(|obj| obj.insert(kind.selected, int(i64::try_from(index).unwrap_or(0))));
                task_settings.push((kind.destination, kind.custom));
            }
        }
        OpenedImport {
            // Only this case takes the branch
            status: if activate { "activated" } else { "added" },
            index: Some(index),
            task_settings,
            ..OpenedImport::default()
        }
    }

    /// The file of one uploader, after the original's three checks.
    pub fn export_item(&self, index: usize) -> Result<ExportedFile, String> {
        // 1. The original's three checks, in its order
        let Some(item) = self.get(index).as_ref().and_then(item_of) else {
            return Err(EXPORT_NO_SELECTION.to_owned());
        };
        // Only this case takes the branch
        if item.request_url.trim().is_empty() {
            // Stop here: the rest does not apply
            return Err(EXPORT_NO_URL.to_owned());
        }
        // A file without destination types could not be used
        if item.destination_type == 0 {
            return Err(EXPORT_NO_TYPE.to_owned());
        }
        Self::file_of(&item).ok_or_else(|| "The file could not be written.".to_owned())
    }

    /// The `.sxcu` of an item.
    fn file_of(item: &Item) -> Option<ExportedFile> {
        Some(ExportedFile {
            file_name: item.file_name(),
            text: encode_sxcu(item).ok()?,
        })
    }

    /// One file per uploader.
    pub fn export_all(&self) -> Vec<ExportedFile> {
        self.list()
            .iter()
            .filter_map(item_of)
            .filter_map(|i| Self::file_of(&i))
            .collect()
    }

    /// The task settings that make the engine use uploader `index` for this destination type.
    fn test_settings(base: &Value, flag: DestinationFlag, index: usize) -> Value {
        let mut settings = base.clone();
        // Only an object carries members
        if let Some(obj) = settings.as_object_mut() {
            // The destination of the type becomes the custom uploader
            if let Some(kind) = KINDS.iter().find(|k| k.flag == flag) {
                obj.insert(kind.destination, Value::String(kind.custom.into()));
            }
            obj.insert("OverrideCustomUploader", Value::Bool(true));
            obj.insert("CustomUploaderIndex", int(i64::try_from(index).unwrap_or(0)));
        }
        settings
    }

    /// An engine answer as what the panel shows.
    fn outcome(result: Result<EngineResult, String>) -> TestOutcome {
        // One arm per case
        match result {
            Ok(r) => TestOutcome {
                // Original: `result.IsError ? "Test failed." : "Test completed."`, `IsError` = errors and no link back: errors
                // beside a link are a warning. DEVIATION: `EngineResult` has no `IsURLExpected`, so a result that promised no
                // link is judged as one that did (a link beside its errors completes)
                status: if r.errors.is_empty() || !r.url.is_empty() {
                    TestStatus::Completed
                } else {
                    TestStatus::Failed
                },
                url: r.url,
                errors: r.errors,
                response_text: r.response_text,
            },
            // An exception becomes an error result
            Err(message) => TestOutcome {
                status: TestStatus::Failed,
                url: String::new(),
                errors: vec![message],
                response_text: String::new(),
            },
        }
    }

    /// Nothing ran: the original reports "cancelled".
    fn nothing() -> TestOutcome {
        TestOutcome {
            status: TestStatus::Cancelled,
            url: String::new(),
            errors: Vec::new(),
            response_text: String::new(),
        }
    }

    /// Runs the uploader through the engine; `input` replaces the sample picture or link, `base` is the default task settings.
    pub fn test(
        &self,
        flag: DestinationFlag,
        index: usize,
        text_input: Option<&str>,
        input: Option<&TestInput>,
        base: &Value,
    ) -> TestOutcome {
        // An unknown uploader runs nothing
        if index >= self.list().len() {
            return Self::nothing();
        }
        let settings = Self::test_settings(base, flag, index);
        // Each kind runs its own operation through the engine
        match flag {
            DestinationFlag::ImageUploader | DestinationFlag::FileUploader => {
                // Only this case takes the branch
                let data_type = if flag == DestinationFlag::ImageUploader {
                    "image"
                } else {
                    "file"
                };
                // One arm per case
                let (bytes, name) = match input.and_then(|i| i.file.as_ref()) {
                    Some((bytes, name)) => (bytes.as_slice(), name.as_str()),
                    // The sample picture
                    None => (&TEST_PICTURE[..], "Test.png"),
                };
                Self::outcome(self.engine.upload(&UploadRequest {
                    data_type,
                    file_name: name,
                    bytes,
                    settings: &settings,
                }))
            }
            DestinationFlag::TextUploader => {
                // The text test needs the text (the window asks for it)
                let Some(text) = text_input.filter(|t| !t.is_empty()) else {
                    return Self::nothing();
                };
                Self::outcome(self.engine.upload(&UploadRequest {
                    data_type: "text",
                    file_name: "Test.txt",
                    bytes: text.as_bytes(),
                    settings: &settings,
                }))
            }
            DestinationFlag::UrlShortener | DestinationFlag::UrlSharingService => {
                // The original tests URL kinds with its home page; a caller may give its own link
                let link = input
                    .and_then(|i| i.url.as_deref())
                    .unwrap_or("https://getsharex.com");
                // Only this case takes the branch
                Self::outcome(if flag == DestinationFlag::UrlShortener {
                    self.engine.shorten(link, &settings)
                } else {
                    self.engine.share(link, &settings)
                })
            }
        }
    }

    /// The URL syntax overlay: the expression applied to a response text; a failure shows as `Error` and its message.
    pub fn test_syntax(&self, response_text: &str, expression: &str) -> String {
        // Nothing to parse
        if expression.is_empty() {
            return String::new();
        }
        let response = ResponseInfo {
            is_success: true,
            response_text: response_text.to_owned(),
            response_url: "https://example.com/upload".to_owned(),
            headers: Vec::new(),
        };
        let random = Arc::clone(&self.random);
        let mut draw = move || {
            let mut bytes = [0_u8; 4];
            random.fill(&mut bytes);
            u32::from_le_bytes(bytes)
        };
        let mut prompts = NoPrompts;
        let mut options = ParserOptions {
            file_name: "example.png",
            input: "",
            response: Some(&response),
            url_encode: true,
            name_pattern: None,
            random: &mut draw,
            prompts: &mut prompts,
        };
        // The engine's own message is the answer of a failure
        parse_template(expression, &mut options).unwrap_or_else(|e| format!("Error\r\n{e}"))
    }
}

/// The text of an item member (for callers that show items).
pub fn member_text(item: &Value, key: &str) -> String {
    text_member(item, key)
}

/// How a save to disk ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    /// The user closed the picker: nothing was written.
    Cancelled,
    /// This many files were written.
    Saved(usize),
    /// A file could not be written.
    Failed,
}

/// What the custom uploader window needs from the OS: the pickers of Import, Export and Export all, the files they read and write,
/// and the browser the guide opens in. Everything goes through the platform traits.
pub struct CustomHost {
    dialogs: Arc<dyn Dialogs>,
    fs: Arc<dyn FileSystem>,
    launcher: Arc<dyn Launcher>,
}

/// The last name of a path, as text (the name of an imported file).
fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A `.sxcu` file from its path and bytes: the name and the text.
fn sxcu_file(path: &Path, bytes: &[u8]) -> SxcuFile {
    let text = String::from_utf8_lossy(bytes);
    SxcuFile {
        name: name_of(path),
        // Addition to `$TS` (its browser decodes the file itself): Windows editors save `.sxcu` files with a byte order
        // mark, which the JSON reader does not take
        text: text.trim_start_matches('\u{feff}').to_owned(),
    }
}

impl CustomHost {
    /// A host over the platform's dialogs, files and launcher.
    pub fn new(dialogs: Arc<dyn Dialogs>, fs: Arc<dyn FileSystem>, launcher: Arc<dyn Launcher>) -> Self {
        Self {
            dialogs,
            fs,
            launcher,
        }
    }

    /// "Import...": the multi-file picker of `.sxcu` files and the text of each file; empty when the picker was closed.
    pub fn pick_import(&self) -> Vec<SxcuFile> {
        let options = FileDialogOptions {
            title: "Import custom uploaders".to_owned(),
            directory: None,
            extensions: vec!["sxcu".to_owned()],
            file_name: None,
        };
        // A picker that fails is a picker that was closed
        let paths = self.dialogs.open_files(&options).unwrap_or_default();
        paths
            .iter()
            .map(|path| {
                // An unreadable file reaches the import as an empty text, which the import refuses with its own reason
                let bytes = self.fs.read(path).unwrap_or_default();
                sxcu_file(path, &bytes)
            })
            .collect()
    }

    /// The `.sxcu` file a launch names (`-CustomUploader <file>`); `None` when it cannot be read.
    pub fn read_opened(&self, path: &Path) -> Option<SxcuFile> {
        // Ported: $TS intent-handlers.ts: an unreadable file imports nothing and says so (the caller shows `OPEN_UNREADABLE`)
        let bytes = self.fs.read(path).ok()?;
        Some(sxcu_file(path, &bytes))
    }

    /// "Export selected...": asks where to save `file` and writes it there.
    pub fn save_export(&self, file: &ExportedFile) -> Written {
        let options = FileDialogOptions {
            title: "Export custom uploader".to_owned(),
            directory: None,
            extensions: vec!["sxcu".to_owned()],
            file_name: Some(file.file_name.clone()),
        };
        // Closing the picker (or a picker that fails) writes nothing
        let Ok(Some(path)) = self.dialogs.save_file(&options) else {
            return Written::Cancelled;
        };
        // The user may have renamed the file in the picker; the status bar names what was written
        match self.fs.write_atomic(&path, file.text.as_bytes(), false) {
            Ok(()) => Written::Saved(1),
            Err(_) => Written::Failed,
        }
    }

    /// "Export all...": asks for a folder and writes every file into it (a file of the same name is replaced, as in `$TS`).
    pub fn save_all(&self, files: &[ExportedFile]) -> Written {
        let options = FileDialogOptions {
            title: "Export all custom uploaders".to_owned(),
            directory: None,
            extensions: Vec::new(),
            file_name: None,
        };
        // Closing the picker (or a picker that fails) writes nothing
        let Ok(Some(folder)) = self.dialogs.pick_folder(&options) else {
            return Written::Cancelled;
        };
        // Each uploader is its own file in the folder
        for file in files {
            // One failed write ends the export: the status says it failed rather than counting a partial set
            let written = self
                .fs
                .write_atomic(&folder.join(&file.file_name), file.text.as_bytes(), false);
            // Stop at the first file that cannot be written
            if written.is_err() {
                return Written::Failed;
            }
        }
        Written::Saved(files.len())
    }

    /// Opens a link in the browser (the guide); a launcher that fails leaves the window as it is.
    pub fn open_url(&self, url: &str) {
        // Nothing to report to the user: the browser either opens or not
        let _ = self.launcher.open_url(url);
    }
}
