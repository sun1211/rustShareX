//! Toast click actions (`$ORIG NotificationWindow.CanExecute/ExecuteAction`, flow 16 §1): which actions a toast can run
//! and which single host call each one maps to.

use sx_contracts::flags::ToastClickAction;

/// What a toast knows about its task.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToastContext {
    /// The result URL.
    pub url: Option<String>,
    /// The result file path.
    pub file_path: Option<String>,
    /// The file is an image (annotate, copy image and pin need one).
    pub is_image_file: bool,
}

impl ToastContext {
    /// The file path when it is present and not empty.
    fn file(&self) -> Option<&str> {
        self.file_path.as_deref().filter(|path| !path.is_empty())
    }

    /// The URL when it is present and not empty.
    fn url(&self) -> Option<&str> {
        self.url.as_deref().filter(|url| !url.is_empty())
    }
}

/// The one host call a click action maps to, with its argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToastCall {
    /// Close the toast.
    Close,
    /// Open the annotation editor on the file.
    Annotate(String),
    /// Copy the image file to the clipboard.
    CopyImage(String),
    /// Copy the file to the clipboard.
    CopyFile(String),
    /// Copy the file path to the clipboard.
    CopyFilePath(String),
    /// Copy this text to the clipboard.
    CopyText(String),
    /// Open the file.
    OpenFile(String),
    /// Open the folder of the file.
    OpenFolder(String),
    /// Open the URL.
    OpenUrl(String),
    /// Upload the file.
    Upload(String),
    /// Pin the image to the screen.
    Pin(String),
    /// Ask, then delete the file.
    DeleteFile(String),
}

/// Whether the click action can run for this toast.
#[must_use]
pub fn can_execute_toast_action(action: ToastClickAction, ctx: &ToastContext) -> bool {
    let has_file = ctx.file().is_some();
    let has_url = ctx.url().is_some();
    // One availability rule per action
    match action {
        ToastClickAction::CloseNotification => true,
        ToastClickAction::AnnotateImage
        | ToastClickAction::CopyImageToClipboard
        | ToastClickAction::PinToScreen => has_file && ctx.is_image_file,
        ToastClickAction::CopyFile
        | ToastClickAction::CopyFilePath
        | ToastClickAction::OpenFile
        | ToastClickAction::OpenFolder
        | ToastClickAction::Upload
        | ToastClickAction::DeleteFile => has_file,
        // These take a URL or fall back to the file
        ToastClickAction::CopyUrl | ToastClickAction::OpenUrl => has_url || has_file,
    }
}

/// Buttons whose action is unavailable are hidden.
#[must_use]
pub fn available_toast_buttons(buttons: &[ToastClickAction], ctx: &ToastContext) -> Vec<ToastClickAction> {
    buttons
        .iter()
        .copied()
        .filter(|action| can_execute_toast_action(*action, ctx))
        .collect()
}

/// The single host call for a click, or `None` when the action cannot run.
#[must_use]
pub fn toast_call(action: ToastClickAction, ctx: &ToastContext) -> Option<ToastCall> {
    // An unavailable click does nothing
    if !can_execute_toast_action(action, ctx) {
        return None;
    }
    // File actions get "" when the task has no file
    let file = ctx.file().unwrap_or("").to_string();
    // Each click maps to exactly one host handler
    Some(match action {
        ToastClickAction::CloseNotification => ToastCall::Close,
        ToastClickAction::AnnotateImage => ToastCall::Annotate(file),
        ToastClickAction::CopyImageToClipboard => ToastCall::CopyImage(file),
        ToastClickAction::CopyFile => ToastCall::CopyFile(file),
        ToastClickAction::CopyFilePath => ToastCall::CopyFilePath(file),
        // CopyUrl copies the URL, else the file path
        ToastClickAction::CopyUrl => ToastCall::CopyText(ctx.url().map_or(file, str::to_string)),
        ToastClickAction::OpenFile => ToastCall::OpenFile(file),
        ToastClickAction::OpenFolder => ToastCall::OpenFolder(file),
        // OpenUrl without a URL opens the file
        ToastClickAction::OpenUrl => ctx.url().map_or(ToastCall::OpenFile(file), |url| {
            ToastCall::OpenUrl(url.to_string())
        }),
        ToastClickAction::Upload => ToastCall::Upload(file),
        ToastClickAction::PinToScreen => ToastCall::Pin(file),
        ToastClickAction::DeleteFile => ToastCall::DeleteFile(file),
    })
}
