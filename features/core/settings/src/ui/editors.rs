//! The settings editors that are more than one box: thumbnail size, clipboard formats and the integrations list.
//!
//! Original: `ApplicationSettingsWindow` (the Thumbnail size, Clipboard formats and Integration tabs). Ported from:
//! `$TS packages/ui-dom/src/settings/` (`ThumbnailSizeEditor`, `ClipboardFormatsEditor`, `IntegrationsEditor`). Pure
//! state and rules; nothing here draws.

use super::model::read_path;
use serde_json::{Value as Json, json};
use sx_sharex_json::Value;

/// The thumbnail size the original starts with.
pub const DEFAULT_THUMBNAIL: (i64, i64) = (200, 150);

/// The variables the format text can use.
pub const VARIABLES: [&str; 6] = [
    "$url",
    "$shorturl",
    "$thumbnailurl",
    "$deletionurl",
    "$filepath",
    "$filename",
];

/// A side of the stored thumbnail size, or the default when unset.
fn side(config: &Value, key: &str, default: i64) -> i64 {
    read_path(config, "thumbnailSize")
        .and_then(Value::as_object)
        .and_then(|size| size.get(key))
        .and_then(Value::as_f64)
        .map_or(default, |n| n as i64)
}

/// The stored thumbnail size as (width, height).
pub fn thumbnail_size(config: &Value) -> (i64, i64) {
    (
        side(config, "Width", DEFAULT_THUMBNAIL.0),
        side(config, "Height", DEFAULT_THUMBNAIL.1),
    )
}

/// The size document for a width and a height.
pub fn size_json(width: i64, height: i64) -> Json {
    json!({ "Width": width, "Height": height })
}

/// The size with a new width and the stored height.
pub fn with_width(config: &Value, width: i64) -> Json {
    size_json(width, thumbnail_size(config).1)
}

/// The size with a new height and the stored width.
pub fn with_height(config: &Value, height: i64) -> Json {
    size_json(thumbnail_size(config).0, height)
}

/// `text` with the variable appended.
pub fn insert_variable(text: &str, variable: &str) -> String {
    format!("{text}{variable}")
}

/// One clipboard format.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Format {
    /// The name shown in the menu.
    pub description: String,
    /// The text copied, with variables.
    pub format: String,
}

/// The stored clipboard formats.
pub fn formats(config: &Value) -> Vec<Format> {
    let text = |item: &Value, key: &str| {
        item.as_object()
            .and_then(|o| o.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    read_path(config, "clipboardContentFormats")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .map(|item| Format {
            description: text(item, "Description"),
            format: text(item, "Format"),
        })
        .collect()
}

/// The list document for a set of formats.
fn formats_json(list: &[Format]) -> Json {
    Json::Array(
        list.iter()
            .map(|f| json!({ "Description": f.description, "Format": f.format }))
            .collect(),
    )
}

/// The add/edit form: the row being edited (`None` when adding) and its texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    /// The row being edited.
    pub row: Option<usize>,
    /// The texts.
    pub value: Format,
}

/// The state of the clipboard formats editor: the selected row and the open form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormatsEditor {
    /// The selected row.
    pub selected: Option<usize>,
    /// The open form.
    pub form: Option<Form>,
}

impl FormatsEditor {
    /// Selects a row.
    pub fn select(&mut self, row: usize) {
        self.selected = Some(row);
    }

    /// Edit and Remove apply only to a selected row that exists.
    pub fn can_edit_or_remove(&self, config: &Value) -> bool {
        self.selected.is_some_and(|row| row < formats(config).len())
    }

    /// Opens the form empty.
    pub fn begin_add(&mut self) {
        self.form = Some(Form::default());
    }

    /// Opens the form on the selected row.
    pub fn begin_edit(&mut self, config: &Value) {
        let list = formats(config);
        // Only a selected row can be edited
        if let Some(row) = self.selected.filter(|r| *r < list.len()) {
            self.form = Some(Form {
                row: Some(row),
                value: list[row].clone(),
            });
        }
    }

    /// Sets the description in the open form.
    pub fn set_description(&mut self, text: &str) {
        // No form, nothing to set
        if let Some(form) = &mut self.form {
            text.clone_into(&mut form.value.description);
        }
    }

    /// Sets the format text in the open form.
    pub fn set_format(&mut self, text: &str) {
        // No form, nothing to set
        if let Some(form) = &mut self.form {
            text.clone_into(&mut form.value.format);
        }
    }

    /// Appends a variable to the open form's format text.
    pub fn insert(&mut self, variable: &str) {
        // No form, nothing to extend
        if let Some(form) = &mut self.form {
            form.value.format = insert_variable(&form.value.format, variable);
        }
    }

    /// Closes the form without saving.
    pub fn cancel(&mut self) {
        self.form = None;
    }

    /// Closes the form and returns the new list; `None` when no form was open.
    pub fn save(&mut self, config: &Value) -> Option<Json> {
        let form = self.form.take()?;
        let mut list = formats(config);
        // An edit replaces its row, an add appends
        match form.row.filter(|r| *r < list.len()) {
            Some(row) => list[row] = form.value,
            None => list.push(form.value),
        }
        Some(formats_json(&list))
    }

    /// Removes the selected row and returns the new list; `None` without a selection.
    pub fn remove(&mut self, config: &Value) -> Option<Json> {
        let mut list = formats(config);
        let row = self.selected.take().filter(|r| *r < list.len())?;
        list.remove(row);
        Some(formats_json(&list))
    }
}

/// What the OS says about an integration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegrationState {
    /// On.
    Enabled,
    /// Off.
    Disabled,
    /// On, forced by a system policy.
    EnabledByPolicy,
    /// Off, forced by a system policy.
    DisabledByPolicy,
    /// Off in the system's own startup settings.
    DisabledByUser,
    /// This platform has none.
    Unsupported,
}

/// The translation key of the note under a row; the plain states have none.
pub fn state_note(state: IntegrationState) -> Option<&'static str> {
    // Only the locked states explain themselves
    match state {
        IntegrationState::EnabledByPolicy => Some("set-int-enabled-by-policy"),
        IntegrationState::DisabledByPolicy => Some("set-int-disabled-by-policy"),
        IntegrationState::DisabledByUser => Some("set-int-disabled-by-user"),
        IntegrationState::Enabled | IntegrationState::Disabled | IntegrationState::Unsupported => None,
    }
}

/// One integration row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrationRow {
    /// Stable id (`startup`, `shell-verbs`, …).
    pub id: String,
    /// The state.
    pub state: IntegrationState,
    /// The switch is on.
    pub on: bool,
    /// The user can flip it.
    pub toggleable: bool,
}

/// The store page of a browser row of the Integration page (`$TS` `integrations-editor.tsx` `BROWSER_STORES`), and the text key of
/// its button; the other rows have none.
pub fn store_page(id: &str) -> Option<(&'static str, &'static str)> {
    // Chrome and Firefox have a store; every other integration is a plain switch
    match id {
        "chrome" => Some((
            "https://chrome.google.com/webstore/detail/sharex/nlkoigbdolhchiicbonbihbphgamnaoc",
            "set-int-chrome-store",
        )),
        "firefox" => Some((
            "https://addons.mozilla.org/en-US/firefox/addon/sharex/",
            "set-int-firefox-store",
        )),
        _ => None,
    }
}

/// The OS integrations the editor lists and switches.
pub trait IntegrationList: Send + Sync {
    /// The rows with their live state.
    fn rows(&self) -> Vec<IntegrationRow>;
    /// Switches one row; the error is the OS's reason.
    fn set(&self, id: &str, on: bool) -> Result<(), String>;
}
