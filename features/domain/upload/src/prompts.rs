//! The bridge from uploader prompts (selections, inputs, confirmations, trust questions) to dialog windows.
//!
//! Ported from: `$TS apps/desktop/src/main/adapters/uploader-prompts.ts` and the dialog sizes of `dialogs.ts`. The window host is
//! the UI layer's; here it is the [`DialogHost`] trait, so the mapping of each prompt to a dialog kind and payload is testable.

use sx_sharex_json::{Object, Value};

/// A dialog window's size and title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogSize {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The window title.
    pub title: &'static str,
}

/// Asks the UI to show a dialog and returns its answer, `None` when it was cancelled.
pub trait DialogHost {
    /// Shows a dialog of `kind` with `payload` in a window of `size`.
    fn ask(&self, kind: &str, payload: Value, size: DialogSize) -> Option<Value>;
}

/// The fixed size and title of a dialog kind (selection dialogs size themselves, see [`parser_select_size`]).
pub fn dialog_size(kind: &str) -> Option<DialogSize> {
    // One row per fixed-size dialog
    let (width, height, title) = match kind {
        "input-box" => (520, 220, "ShareX - Input"),
        "output-box" => (900, 650, "ShareX - Output"),
        "message-box" => (480, 220, "ShareX"),
        "server-trust" => (620, 440, "ShareX - Server identity"),
        "email-upload" => (620, 480, "ShareX - Send email"),
        "youtube-options" => (600, 460, "ShareX - YouTube video options"),
        _ => return None,
    };
    Some(DialogSize { width, height, title })
}

/// The size of the selection dialog for `options`: columns of ten buttons, blank options ignored.
pub fn parser_select_size(options: &[&str]) -> DialogSize {
    let shown: Vec<&str> = options.iter().copied().filter(|o| !o.trim().is_empty()).collect();
    let count = shown.len() as u32;
    let columns = count.div_ceil(10).max(1);
    let rows = count.clamp(1, 10);
    let longest = shown.iter().map(|o| o.chars().count() as u32).max().unwrap_or(0);
    // A button is as wide as its longest label plus padding
    let button = longest * 8 + 32;
    DialogSize {
        width: (columns * button + (columns - 1) * 6 + 40).max(300),
        height: 28 + 68 + 28 + rows * 34 + (rows - 1) * 6,
        title: "ShareX - Select",
    }
}

/// A one-member-per-pair object value.
fn object(pairs: &[(&str, Value)]) -> Value {
    let mut o = Object::new();
    // Insert each pair in order
    for (k, v) in pairs {
        o.insert(*k, v.clone());
    }
    Value::Object(o)
}

/// The prompts an uploader can raise, shown through a [`DialogHost`].
pub struct UploaderPrompts<'a> {
    host: &'a dyn DialogHost,
}

impl<'a> UploaderPrompts<'a> {
    /// Prompts over a dialog host.
    pub fn new(host: &'a dyn DialogHost) -> Self {
        Self { host }
    }

    /// Asks the user to pick one of `options`; the picked text, `None` on cancel.
    pub fn select(&self, options: &[&str]) -> Option<String> {
        let list = Value::Array(options.iter().map(|o| Value::String((*o).to_owned())).collect());
        let answer = self.host.ask(
            "parser-select",
            object(&[("options", list)]),
            parser_select_size(options),
        )?;
        answer.as_str().map(str::to_owned)
    }

    /// Asks for a line of text; `None` on cancel.
    pub fn input_box(&self, title: &str, initial: &str) -> Option<String> {
        let payload = object(&[
            ("title", Value::String(title.to_owned())),
            ("message", Value::String(String::new())),
            ("initial", Value::String(initial.to_owned())),
        ]);
        let size = dialog_size("input-box")?;
        self.host
            .ask("input-box", payload, size)?
            .as_str()
            .map(str::to_owned)
    }

    /// Shows a text the user can copy.
    pub fn output_box(&self, title: &str, text: &str) {
        let payload = object(&[
            ("title", Value::String(title.to_owned())),
            ("text", Value::String(text.to_owned())),
        ]);
        // The size table has the kind; without it nothing is shown
        if let Some(size) = dialog_size("output-box") {
            self.host.ask("output-box", payload, size);
        }
    }

    /// A Yes/No question; true only for "Yes".
    pub fn confirm(&self, title: &str, message: &str) -> bool {
        let payload = object(&[
            ("title", Value::String(title.to_owned())),
            ("message", Value::String(message.to_owned())),
            ("buttons", Value::String("YesNo".into())),
            ("icon", Value::String("question".into())),
        ]);
        // Without the expected shape there is nothing to do here
        let Some(size) = dialog_size("message-box") else {
            // Stop here: the rest does not apply
            return false;
        };
        // Only an explicit "Yes" confirms
        self.host
            .ask("message-box", payload, size)
            .and_then(|a| a.as_str().map(|s| s == "Yes"))
            .unwrap_or(false)
    }

    /// Asks whether to trust a server identity (SSH host key); true only for true.
    pub fn trust_server(&self, request: Value) -> bool {
        // Without the expected shape there is nothing to do here
        let Some(size) = dialog_size("server-trust") else {
            // Stop here: the rest does not apply
            return false;
        };
        // Only an explicit true trusts
        matches!(
            self.host.ask("server-trust", request, size),
            Some(Value::Bool(true))
        )
    }

    /// The email-upload window; the filled-in form, `None` on cancel.
    pub fn email_window(&self, request: Value) -> Option<Value> {
        self.host
            .ask("email-upload", request, dialog_size("email-upload")?)
    }

    /// The YouTube options window; the chosen options, `None` on cancel.
    pub fn youtube_options(&self, request: Value) -> Option<Value> {
        self.host
            .ask("youtube-options", request, dialog_size("youtube-options")?)
    }
}
