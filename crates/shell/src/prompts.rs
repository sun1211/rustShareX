//! Shell prompts: the data and logic of S-COM-01..05, S-DEST-03, S-DEST-04, S-DEST-06 and S-NEW-10 (architect §9.12,
//! plan R5-06, C4).
//!
//! Original: `MessageBox`, `InputBoxWindow`, `OutputBoxWindow`, `ErrorWindow`, `ParserSelectWindow`, `EmailWindow`,
//! `YouTubeVideoOptionsWindow`. Ported from: `$TS packages/ui-dom/src/dialogs/*`, `upload/option-windows.tsx`,
//! `upload/server-trust-prompt.tsx`. Nothing here draws: a [`PromptQueue`] holds the requests, the draw phase
//! shows the front one (see `prompts_view`) and pushes the answer back as an intent.

use std::collections::VecDeque;
use sx_kernel::dispatcher::Request;

/// A new column of the parser select starts after this many buttons (original `ParserSelectWindow`).
pub const PARSER_SELECT_COLUMN_SIZE: usize = 10;

/// Which buttons a message box shows (the original `MessageBoxButtons`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MessageBoxButtons {
    /// OK.
    #[default]
    Ok,
    /// OK, Cancel.
    OkCancel,
    /// Abort, Retry, Ignore.
    AbortRetryIgnore,
    /// Yes, No, Cancel.
    YesNoCancel,
    /// Yes, No.
    YesNo,
    /// Retry, Cancel.
    RetryCancel,
    /// Cancel, Try again, Continue.
    CancelTryContinue,
}

/// The answer of a message box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageBoxResult {
    /// OK.
    Ok,
    /// Cancel.
    Cancel,
    /// Abort.
    Abort,
    /// Retry.
    Retry,
    /// Ignore.
    Ignore,
    /// Yes.
    Yes,
    /// No.
    No,
    /// Try again.
    TryAgain,
    /// Continue.
    Continue,
}

impl MessageBoxResult {
    /// The word used in control ids (`s-com-01-yes`).
    pub fn slug(self) -> &'static str {
        // One word per answer
        match self {
            Self::Ok => "ok",
            Self::Cancel => "cancel",
            Self::Abort => "abort",
            Self::Retry => "retry",
            Self::Ignore => "ignore",
            Self::Yes => "yes",
            Self::No => "no",
            Self::TryAgain => "try-again",
            Self::Continue => "continue",
        }
    }

    /// The translation key of the button label.
    pub fn label_key(self) -> &'static str {
        // One key per answer
        match self {
            Self::Ok => "common.ok",
            Self::Cancel => "common.cancel",
            Self::Abort => "common.abort",
            Self::Retry => "common.retry",
            Self::Ignore => "common.ignore",
            Self::Yes => "common.yes",
            Self::No => "common.no",
            Self::TryAgain => "common.tryAgain",
            Self::Continue => "common.continue",
        }
    }
}

impl MessageBoxButtons {
    /// The buttons of the set, left to right (the original's order).
    pub fn results(self) -> &'static [MessageBoxResult] {
        use MessageBoxResult::{Abort, Cancel, Continue, Ignore, No, Ok, Retry, TryAgain, Yes};
        // One row per set
        match self {
            Self::Ok => &[Ok],
            Self::OkCancel => &[Ok, Cancel],
            Self::AbortRetryIgnore => &[Abort, Retry, Ignore],
            Self::YesNoCancel => &[Yes, No, Cancel],
            Self::YesNo => &[Yes, No],
            Self::RetryCancel => &[Retry, Cancel],
            Self::CancelTryContinue => &[Cancel, TryAgain, Continue],
        }
    }

    /// What Esc answers: Cancel, else No, else the lone OK; sets without one (Abort/Retry/Ignore) ignore Esc.
    pub fn escape_result(self) -> Option<MessageBoxResult> {
        let set = self.results();
        // Cancel first, then No, then the lone OK
        if set.contains(&MessageBoxResult::Cancel) {
            Some(MessageBoxResult::Cancel)
        } else if set.contains(&MessageBoxResult::No) {
            Some(MessageBoxResult::No)
        } else if self == Self::Ok {
            Some(MessageBoxResult::Ok)
        } else {
            None
        }
    }
}

/// The icon tile of a message box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MessageBoxIcon {
    /// No tile (a plain message).
    #[default]
    None,
    /// Error: red circle with a cross.
    Error,
    /// Warning: amber triangle.
    Warning,
    /// Question: accent circle with a question mark.
    Question,
    /// Information: accent circle with an `i`.
    Information,
}

impl MessageBoxIcon {
    /// The word published as the icon's accessible name and used in its id.
    pub fn slug(self) -> &'static str {
        // One word per kind
        match self {
            Self::None => "none",
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Question => "question",
            Self::Information => "information",
        }
    }
}

/// S-COM-01.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MessageBoxRequest {
    /// Window title; "ShareX" when absent.
    pub caption: Option<String>,
    /// The message (selectable, line breaks kept).
    pub message: String,
    /// The button set.
    pub buttons: MessageBoxButtons,
    /// The icon tile.
    pub icon: MessageBoxIcon,
    /// Index of the default button in the set.
    pub default_button: usize,
}

impl MessageBoxRequest {
    /// The default button index, clamped into the set so a wrong index never panics.
    pub fn default_index(&self) -> usize {
        let last = self.buttons.results().len().saturating_sub(1);
        self.default_button.min(last)
    }
}

/// S-COM-02.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct InputBoxRequest {
    /// "ShareX - {title}"; the default title is "Input".
    pub title: Option<String>,
    /// A line above the text box.
    pub message: Option<String>,
    /// The pre-filled text.
    pub initial: String,
    /// Replaces the OK label.
    pub ok_label: Option<String>,
    /// Replaces the Cancel label.
    pub cancel_label: Option<String>,
}

/// S-COM-03.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OutputBoxRequest {
    /// "ShareX - {title}"; the default title is "Output".
    pub title: Option<String>,
    /// The read-only text.
    pub text: String,
}

/// A button of the error window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorAction {
    /// Send a bug report.
    SendBugReport,
    /// Open the log file.
    OpenLog,
    /// Go on after an unhandled exception.
    Continue,
    /// Quit after an unhandled exception.
    Quit,
    /// Acknowledge a handled error.
    Ok,
}

impl ErrorAction {
    /// The word used in control ids (`s-com-04-quit`).
    pub fn slug(self) -> &'static str {
        // One word per action
        match self {
            Self::SendBugReport => "send-bug-report",
            Self::OpenLog => "open-log",
            Self::Continue => "continue",
            Self::Quit => "quit",
            Self::Ok => "ok",
        }
    }

    /// The translation key of the button label.
    pub fn label_key(self) -> &'static str {
        // One key per action
        match self {
            Self::SendBugReport => "dialog.error.sendBugReport",
            Self::OpenLog => "dialog.error.openLogFile",
            Self::Continue => "common.continue",
            Self::Quit => "common.quit",
            Self::Ok => "common.ok",
        }
    }
}

/// S-COM-04. The details are redacted by the caller (convention §13) before they get here.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ErrorWindowRequest {
    /// The error message line.
    pub message: String,
    /// The exception text (redacted).
    pub details: String,
    /// An unhandled exception offers Continue and Quit; a handled error offers OK.
    pub unhandled: bool,
    /// Show [Send bug report] (a bug report path exists).
    pub can_send_bug_report: bool,
    /// Show [Open log file] (the log exists).
    pub has_log_file: bool,
}

/// The buttons an error window shows, left to right.
pub fn get_error_actions(request: &ErrorWindowRequest) -> Vec<ErrorAction> {
    let mut actions = Vec::new();
    // Support buttons first, each only when its target exists
    if request.can_send_bug_report {
        actions.push(ErrorAction::SendBugReport);
    }
    // The log file button exists only when there is a log to open
    if request.has_log_file {
        actions.push(ErrorAction::OpenLog);
    }
    // Then the answer: Continue and Quit for an unhandled exception, OK for a handled error
    if request.unhandled {
        actions.extend([ErrorAction::Continue, ErrorAction::Quit]);
    } else {
        actions.push(ErrorAction::Ok);
    }
    actions
}

/// What Esc answers in an error window: a handled error closes like OK; an unhandled one must be answered.
pub fn get_error_escape(request: &ErrorWindowRequest) -> Option<ErrorAction> {
    (!request.unhandled).then_some(ErrorAction::Ok)
}

/// One option of a select box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectBoxOption {
    /// The id returned when chosen (also used in the control id).
    pub id: String,
    /// The button text.
    pub label: String,
}

/// S-COM-05.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SelectBoxRequest {
    /// Window title and heading.
    pub title: String,
    /// A line above the options.
    pub message: Option<String>,
    /// The options, one button each.
    pub options: Vec<SelectBoxOption>,
}

/// S-DEST-06: the `{select:a|b|c}` prompt of a custom uploader.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ParserSelectRequest {
    /// The option texts; empty ones are skipped.
    pub options: Vec<String>,
}

/// The options a parser select shows (the original skips empty texts), with their original positions.
pub fn get_parser_select_options(options: &[String]) -> Vec<(usize, &str)> {
    options
        .iter()
        .enumerate()
        // Blank options are skipped, but the others keep their position so ids stay stable
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(index, text)| (index, text.as_str()))
        .collect()
}

/// How many rows a parser select has for `count` buttons: one column of up to ten, then new columns to the right.
pub fn get_parser_select_rows(count: usize) -> usize {
    count.clamp(1, PARSER_SELECT_COLUMN_SIZE)
}

/// S-DEST-03: what the Send email window opens with, and what it answers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct EmailValues {
    /// The recipient.
    pub to: String,
    /// The subject line.
    pub subject: String,
    /// The message text.
    pub body: String,
}

/// Whether Send is enabled: the window needs an address (`$TS` `values.to.trim() === ""` disables it).
pub fn can_send_email(values: &EmailValues) -> bool {
    !values.to.trim().is_empty()
}

/// S-DEST-04: what the YouTube options window opens with, and what it answers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct YoutubeValues {
    /// The video title.
    pub title: String,
    /// The description.
    pub description: String,
    /// `Public`, `Unlisted` or `Private` (the values the YouTube API takes).
    pub visibility: String,
}

/// The visibilities of the select, in order; the value is what the upload sends.
pub const YOUTUBE_VISIBILITIES: [&str; 3] = ["Public", "Unlisted", "Private"];

/// The position of `visibility` in the select, `None` for a value the window does not list.
pub fn get_visibility_index(visibility: &str) -> Option<usize> {
    YOUTUBE_VISIBILITIES.iter().position(|v| *v == visibility)
}

/// The visibility after the select picked `index`; an index outside the list keeps `current`.
pub fn get_visibility_after(current: &str, index: Option<usize>) -> String {
    index
        .and_then(|i| YOUTUBE_VISIBILITIES.get(i))
        .map_or_else(|| current.to_owned(), |v| (*v).to_owned())
}

/// Which identity of a server changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustKind {
    /// The TLS certificate of an FTPS server.
    FtpsCertificate,
    /// The SSH host key of an SFTP server.
    SshHostKey,
}

impl TrustKind {
    /// The kind named in an uploader's request (`ftps-certificate`, anything else is a host key, like `$TS`).
    pub fn from_name(name: &str) -> Self {
        // Only the certificate has a name of its own
        if name == "ftps-certificate" {
            Self::FtpsCertificate
        } else {
            Self::SshHostKey
        }
    }
}

/// S-NEW-10: the identity of a server the user is asked to trust.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerTrustRequest {
    /// Which identity is shown.
    pub kind: TrustKind,
    /// The server.
    pub host: String,
    /// Its port, when known.
    pub port: Option<u16>,
    /// The SHA-256 fingerprint it shows now.
    pub fingerprint: String,
    /// The fingerprint trusted before; `None` on a first connection.
    pub pinned: Option<String>,
    /// FTPS only: the certificate subject.
    pub subject: Option<String>,
    /// FTPS only: the certificate issuer.
    pub issuer: Option<String>,
    /// FTPS only: the start of the validity.
    pub valid_from: Option<String>,
    /// FTPS only: the end of the validity.
    pub valid_to: Option<String>,
}

/// What a prompt asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptKind {
    /// S-COM-01.
    Message(MessageBoxRequest),
    /// S-COM-02.
    Input(InputBoxRequest),
    /// S-COM-03.
    Output(OutputBoxRequest),
    /// S-COM-04.
    Error(ErrorWindowRequest),
    /// S-COM-05.
    Select(SelectBoxRequest),
    /// S-DEST-06.
    ParserSelect(ParserSelectRequest),
    /// S-DEST-03: the defaults of the email.
    Email(EmailValues),
    /// S-DEST-04: the defaults of the video.
    Youtube(YoutubeValues),
    /// S-NEW-10.
    ServerTrust(ServerTrustRequest),
}

impl PromptKind {
    /// The window size the old app gives this kind (`$TS apps/desktop/src/main/dialogs.ts` `DIALOG_SIZES`), `None` for a kind
    /// that is drawn at the shell's dialog size.
    pub fn default_size(&self) -> Option<(u32, u32)> {
        // One size per kind of the old table; the kinds not listed are drawn at the shell's dialog size
        match self {
            Self::Message(_) => Some((480, 220)),
            Self::Input(_) => Some((520, 220)),
            Self::Output(_) => Some((900, 650)),
            Self::Select(_) => Some((480, 360)),
            Self::Error(_) => Some((760, 560)),
            Self::ParserSelect(_) | Self::Email(_) | Self::Youtube(_) | Self::ServerTrust(_) => None,
        }
    }

    /// The screen id, which is also the accessibility id of the prompt's root node.
    pub fn screen_id(&self) -> &'static str {
        // One screen per kind
        match self {
            Self::Message(_) => "s-com-01",
            Self::Input(_) => "s-com-02",
            Self::Output(_) => "s-com-03",
            Self::Error(_) => "s-com-04",
            Self::Select(_) => "s-com-05",
            Self::ParserSelect(_) => "s-dest-06",
            Self::Email(_) => "s-dest-03",
            Self::Youtube(_) => "s-dest-04",
            Self::ServerTrust(_) => "s-new-10",
        }
    }
}

/// What the user answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptAnswer {
    /// The pressed message box button.
    Message(MessageBoxResult),
    /// The input text, or `None` when cancelled.
    Input(Option<String>),
    /// The output box was closed.
    Output,
    /// The pressed error window button.
    Error(ErrorAction),
    /// The chosen option id, or `None` when dismissed.
    Select(Option<String>),
    /// The chosen option text, or `None` when dismissed.
    ParserSelect(Option<String>),
    /// The edited email, or `None` when cancelled.
    Email(Option<EmailValues>),
    /// The edited video details, or `None` when cancelled.
    Youtube(Option<YoutubeValues>),
    /// True only for Trust and continue; Cancel upload, Esc and a closed window answer false.
    ServerTrust(bool),
}

/// The answer Esc (or the window's close button) gives, or `None` when the prompt must be answered with a button.
pub fn get_escape_answer(kind: &PromptKind) -> Option<PromptAnswer> {
    // Each prompt kind decides what dismissing means
    match kind {
        PromptKind::Message(r) => r.buttons.escape_result().map(PromptAnswer::Message),
        PromptKind::Input(_) => Some(PromptAnswer::Input(None)),
        PromptKind::Output(_) => Some(PromptAnswer::Output),
        PromptKind::Error(r) => get_error_escape(r).map(PromptAnswer::Error),
        PromptKind::Select(_) => Some(PromptAnswer::Select(None)),
        PromptKind::ParserSelect(_) => Some(PromptAnswer::ParserSelect(None)),
        PromptKind::Email(_) => Some(PromptAnswer::Email(None)),
        PromptKind::Youtube(_) => Some(PromptAnswer::Youtube(None)),
        PromptKind::ServerTrust(_) => Some(PromptAnswer::ServerTrust(false)),
    }
}

/// Names one prompt so its answer can be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PromptId(pub u64);

/// One queued prompt.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    /// Its name.
    pub id: PromptId,
    /// What it asks.
    pub kind: PromptKind,
    /// A command to run again with `force` when a message box is answered Yes (the §9.12 quit/unsaved prompt).
    pub force_on_yes: Option<Request>,
    /// The size of the window in points (width, height); `None` keeps the shell's default dialog size.
    pub size: Option<(u32, u32)>,
}

/// The prompts waiting for the user, one shown at a time, and the answers nobody has taken yet.
#[derive(Debug, Default)]
pub struct PromptQueue {
    next: u64,
    queue: VecDeque<Prompt>,
    answers: Vec<(PromptId, PromptAnswer)>,
}

impl PromptQueue {
    /// Queues a prompt behind the ones already waiting; its window has the default size of its kind, if the kind has one.
    pub fn push(&mut self, kind: PromptKind, force_on_yes: Option<Request>) -> PromptId {
        let size = kind.default_size();
        self.push_sized(kind, force_on_yes, size)
    }

    /// Queues a prompt whose window has its own size (an uploader's question: the size the upload feature names).
    pub fn push_sized(
        &mut self,
        kind: PromptKind,
        force_on_yes: Option<Request>,
        size: Option<(u32, u32)>,
    ) -> PromptId {
        let id = PromptId(self.next);
        self.next += 1;
        self.queue.push_back(Prompt {
            id,
            kind,
            force_on_yes,
            size,
        });
        id
    }

    /// The prompt the user sees now.
    pub fn current(&self) -> Option<&Prompt> {
        self.queue.front()
    }

    /// How many prompts wait, the shown one included.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Whether no prompt waits.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Records the answer of prompt `id` and removes it; the prompt is returned so its follow-up can run. `None`
    /// when no such prompt waits (an answer that arrives twice is dropped).
    pub fn answer(&mut self, id: PromptId, answer: PromptAnswer) -> Option<Prompt> {
        let position = self.queue.iter().position(|p| p.id == id)?;
        let prompt = self.queue.remove(position)?;
        self.answers.push((id, answer));
        Some(prompt)
    }

    /// Takes the answer of prompt `id`, once.
    pub fn take_answer(&mut self, id: PromptId) -> Option<PromptAnswer> {
        let position = self.answers.iter().position(|(i, _)| *i == id)?;
        Some(self.answers.remove(position).1)
    }
}

/// What a prompt reports in a frame: the button's answer wins; otherwise a cancel (Esc) gives the dismiss answer.
pub fn get_dialog_answer<A>(pressed: Option<A>, cancelled: bool, escape: Option<A>) -> Option<A> {
    // A button press and Esc in one frame: the press was the user's deliberate act
    pressed.or(escape.filter(|_| cancelled))
}

/// The command to run after `answer`: a confirmation answered Yes re-runs its command with `force` (§9.12).
pub fn get_follow_up(prompt: &Prompt, answer: &PromptAnswer) -> Option<Request> {
    // Only an explicit Yes confirms; No, Esc and every other answer drop the command
    match answer {
        PromptAnswer::Message(MessageBoxResult::Yes) => prompt.force_on_yes.clone().map(Request::force),
        PromptAnswer::Message(_)
        | PromptAnswer::Input(_)
        | PromptAnswer::Output
        | PromptAnswer::Error(_)
        | PromptAnswer::Select(_)
        | PromptAnswer::ParserSelect(_)
        | PromptAnswer::Email(_)
        | PromptAnswer::Youtube(_)
        | PromptAnswer::ServerTrust(_) => None,
    }
}
