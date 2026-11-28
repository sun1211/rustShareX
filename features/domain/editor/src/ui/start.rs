//! The start screen (S-ED-02) and the New image dialog (S-ED-03) as plain data, decided before drawing.
//! `start_render` turns a [`StartView`] into widgets (convention §8).

use crate::start::{NewImageDraft, StartScreen};

/// What the user did on the start screen or its dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartAction {
    /// Opens the New image dialog.
    NewDialog,
    /// Opens a file through the host's dialog.
    OpenFile,
    /// Loads the clipboard picture.
    Clipboard,
    /// Shows the URL box.
    UrlOpen,
    /// The URL text changed.
    UrlText(String),
    /// Starts the download.
    UrlLoad,
    /// Hides the URL box.
    UrlCancel,
    /// Opens a recent file.
    Recent(String),
    /// Leaves the editor.
    Exit,
    /// The width text changed.
    NewWidth(String),
    /// The height text changed.
    NewHeight(String),
    /// Transparent or solid.
    NewSolid(bool),
    /// The colour text changed.
    NewColor(String),
    /// Makes the picture.
    NewOk,
    /// Closes the dialog.
    NewCancel,
}

/// The URL box as drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UrlView {
    /// The typed URL.
    pub text: String,
    /// A download is running.
    pub busy: bool,
    /// Load is allowed (a non-empty box, no download running); a bad URL is reported after the click.
    pub can_load: bool,
}

/// The New image dialog as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewImageView {
    /// The fields as typed.
    pub draft: NewImageDraft,
    /// OK is allowed.
    pub can_ok: bool,
}

/// Everything the start screen draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartView {
    /// Message key of the error line, with its detail.
    pub error: Option<(&'static str, String)>,
    /// The URL box, when shown.
    pub url: Option<UrlView>,
    /// Recent files, newest first.
    pub recent: Vec<String>,
    /// The New image dialog, when open.
    pub new_image: Option<NewImageView>,
}

/// The view of the start state.
#[must_use]
pub fn build_start(start: &StartScreen, new_image: Option<&NewImageDraft>, recent: &[String]) -> StartView {
    StartView {
        error: start.error.as_ref().map(|e| (e.key(), e.detail().to_owned())),
        url: start.url.as_ref().map(|u| UrlView {
            text: u.text.clone(),
            busy: u.busy,
            can_load: !u.busy && !u.text.trim().is_empty(),
        }),
        recent: recent.to_vec(),
        new_image: new_image.map(|d| NewImageView {
            draft: d.clone(),
            can_ok: d.blank().is_some(),
        }),
    }
}

/// Applies the actions that only touch the start state; returns the rest for the host.
pub fn apply_start_action(
    start: &mut StartScreen,
    new_image: &mut Option<NewImageDraft>,
    action: StartAction,
) -> Option<StartAction> {
    // Each action is local state or a host call
    match action {
        StartAction::NewDialog => *new_image = Some(NewImageDraft::default()),
        StartAction::NewCancel => *new_image = None,
        StartAction::UrlCancel => start.close_url_box(),
        StartAction::UrlText(text) => {
            // Typing only matters while the box is open
            if let Some(url) = start.url.as_mut() {
                url.text = text;
            }
        }
        StartAction::NewWidth(text) => edit_draft(new_image, |d| d.width = text),
        StartAction::NewHeight(text) => edit_draft(new_image, |d| d.height = text),
        StartAction::NewSolid(solid) => edit_draft(new_image, |d| d.solid = solid),
        StartAction::NewColor(text) => edit_draft(new_image, |d| d.color = text),
        // The host owns these
        other @ (StartAction::OpenFile
        | StartAction::Clipboard
        | StartAction::UrlOpen
        | StartAction::UrlLoad
        | StartAction::Recent(_)
        | StartAction::Exit
        | StartAction::NewOk) => return Some(other), // handed back to the caller
    }
    None
}

/// Edits the open dialog's draft.
fn edit_draft(new_image: &mut Option<NewImageDraft>, edit: impl FnOnce(&mut NewImageDraft)) {
    // A closed dialog has nothing to edit
    if let Some(draft) = new_image.as_mut() {
        edit(draft);
    }
}
