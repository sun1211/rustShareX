//! The destinations a window offers and the account an override picks (FS-10-04, FS-10-05).
//!
//! Ported from: `$TS upload-service.ts` (`listDestinationChoices`, `customUploaderName`). Original: `AfterCaptureWindow` /
//! `BeforeUploadWindow` destination options and `BetweenOrDefault` for the FTP and custom-uploader overrides.

use sx_sharex_json::Value;
use sx_uploaders::registry::{Registry, uploader_meta, uploaders_of_kind};
use sx_uploaders::types::{ConfigSource, UploaderKind};

/// What kind of data the window is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataKind {
    /// A screenshot or other image.
    Image,
    /// Text.
    Text,
    /// Any other file.
    File,
}

/// One destination a window offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationChoice {
    /// The registry id.
    pub id: String,
    /// The display label.
    pub label: String,
    /// For the custom uploader: the name of the uploader that would be used.
    pub custom_name: Option<String>,
}

/// The facts of a custom uploader the window shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomUploaderRef {
    /// The name, possibly empty.
    pub name: String,
    /// The request URL; its host names an uploader without a name.
    pub request_url: String,
}

/// The custom uploaders and each kind's selected index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomUploaders {
    /// `CustomUploadersList`.
    pub list: Vec<CustomUploaderRef>,
    /// `CustomImageUploaderSelected`.
    pub image: i64,
    /// `CustomTextUploaderSelected`.
    pub text: i64,
    /// `CustomFileUploaderSelected`.
    pub file: i64,
    /// `CustomURLShortenerSelected`.
    pub shortener: i64,
}

/// A task's overrides of the custom uploader and the FTP account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    /// `OverrideCustomUploader`.
    pub custom: bool,
    /// `CustomUploaderIndex`.
    pub custom_index: i64,
    /// `OverrideFTP`.
    pub ftp: bool,
    /// `FTPIndex`.
    pub ftp_index: i64,
}

impl CustomUploaders {
    /// Reads the list and the selections from the uploaders document.
    pub fn from_doc(doc: &Value) -> Self {
        // Without the expected shape there is nothing to do here
        let Some(obj) = doc.as_object() else {
            // Stop here: the rest does not apply
            return Self::default();
        };
        let int = |key: &str| obj.get(key).and_then(Value::as_f64).map_or(0, |n| n as i64);
        let list = obj
            .get("CustomUploadersList")
            .and_then(Value::as_array)
            .unwrap_or(&[])
            .iter()
            .map(|item| {
                let text = |key: &str| {
                    item.as_object()
                        .and_then(|o| o.get(key))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned()
                };
                CustomUploaderRef {
                    name: text("Name"),
                    request_url: text("RequestURL"),
                }
            })
            .collect();
        Self {
            list,
            image: int("CustomImageUploaderSelected"),
            text: int("CustomTextUploaderSelected"),
            file: int("CustomFileUploaderSelected"),
            shortener: int("CustomURLShortenerSelected"),
        }
    }
}

/// `BetweenOrDefault(0, count - 1)`: the index when in range, else the first item.
pub fn between_or_default(wanted: i64, count: usize) -> usize {
    // In range: use it; anything else falls back to the first
    match usize::try_from(wanted) {
        Ok(i) if i < count => i,
        Ok(_) | Err(_) => 0,
    }
}

/// The item an override or the selection picks, `None` for an empty list.
pub fn pick<T>(items: &[T], over: Option<i64>, selected: i64) -> Option<&T> {
    // A task override wins and is clamped; otherwise the stored selection counts as it is
    let index = match over {
        Some(i) => between_or_default(i, items.len()),
        None => usize::try_from(selected).unwrap_or(0),
    };
    items.get(index)
}

/// `CustomUploaderItem.ToString`: the name, else the host of the request URL.
fn display_name(item: &CustomUploaderRef) -> Option<String> {
    // A named uploader shows its name
    if !item.name.is_empty() {
        return Some(item.name.clone());
    }
    // The host sits between "://" and the next ':', '/', '?' or '#'
    let rest = item.request_url.split_once("://")?.1;
    let host = rest.split([':', '/', '?', '#']).next().unwrap_or("");
    Some(host.to_owned()).filter(|h| !h.is_empty())
}

/// The selected custom uploader of a destination kind; a task that overrides it picks its own.
fn custom_name(custom: &CustomUploaders, kind: UploaderKind, over: Option<&Overrides>) -> Option<String> {
    // Each kind remembers its own selection
    let selected = match kind {
        UploaderKind::Image => custom.image,
        UploaderKind::Text => custom.text,
        UploaderKind::File => custom.file,
        UploaderKind::Shortener | UploaderKind::Sharing => custom.shortener,
    };
    let wanted = over.filter(|o| o.custom).map(|o| o.custom_index);
    pick(&custom.list, wanted, selected).and_then(display_name)
}

/// Implemented destinations with valid settings that fit the data type: image → image hosts then file hosts, text → text then
/// file, anything else → file hosts.
pub fn list_destination_choices(
    registry: &Registry,
    config: &dyn ConfigSource,
    custom: &CustomUploaders,
    data: DataKind,
    over: Option<&Overrides>,
) -> Vec<DestinationChoice> {
    // A destination of the registry is ready when its own check accepts the settings
    destination_choices(
        &|id| registry.get(id).is_some_and(|d| d.check_config(config)),
        custom,
        data,
        over,
    )
}

/// The same list for any readiness rule `is_ready` (the real destinations of the engine check themselves, the registry holds
/// none of them).
pub fn destination_choices(
    is_ready: &dyn Fn(&str) -> bool,
    custom: &CustomUploaders,
    data: DataKind,
    over: Option<&Overrides>,
) -> Vec<DestinationChoice> {
    // One arm per case
    let kinds: &[UploaderKind] = match data {
        DataKind::Image => &[UploaderKind::Image, UploaderKind::File],
        DataKind::Text => &[UploaderKind::Text, UploaderKind::File],
        DataKind::File => &[UploaderKind::File],
    };
    let mut found = Vec::new();
    // Every registered destination of the fitting kinds whose settings are complete
    for kind in kinds {
        // The audited destinations of the kind, in the original's order
        for meta in uploaders_of_kind(*kind) {
            // "File uploader" redirects are not destinations of their own
            if meta.redirect {
                continue;
            }
            // Only destinations whose settings pass their check are offered
            if !is_ready(meta.id) {
                continue;
            }
            found.push(DestinationChoice {
                id: meta.id.to_owned(),
                label: uploader_meta(meta.id).map_or(meta.label, |m| m.label).to_owned(),
                // Only this case takes the branch
                custom_name: if meta.custom {
                    custom_name(custom, *kind, over)
                } else {
                    None
                },
            });
        }
    }
    found
}
