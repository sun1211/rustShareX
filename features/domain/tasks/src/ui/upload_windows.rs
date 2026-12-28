//! The upload windows that only ask or show: the manual uploads (S-UPL-01 clipboard, S-UPL-02 URL, S-UPL-03 Shorten URL,
//! S-UPL-04 text), the response window (S-DEST-05), the server trust prompt (S-NEW-10) and the drop window (S-SHELL-11).
//!
//! Original: `ClipboardUploadWindow`, `UploadResponseForm`, `DropForm`. Ported from: `$TS
//! packages/ui-dom/src/upload/{entry-windows,response-window,server-trust-prompt,drop-window}.tsx` and
//! `packages/core/src/services/upload-windows.ts` (`responseViewOf`, `formatJsonText`, `formatXmlText`). Each window is a
//! pure function from its view and state to the answer the user gave; none uploads by itself.

use super::chrome::{
    BODY_BOTTOM, BODY_GAP, BODY_TOP, HeadSpec, MARGIN, Tone, get_foot, render_dlg_foot, render_dlg_head,
    render_in,
};
use super::render::{Draw, render_heading};
use egui::{Align, Key, Layout, Margin, Pos2, Rect, RichText, Ui, Vec2};
use sx_contracts::message::MessageArg;
use sx_name_pattern::is_supported_input_url;
use sx_shell::escape::{confirm_escape, is_escape_pressed};
use sx_shell::kinds::ViewportKind;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, DialogHead, HeadTile, TextAreaSpec, TextFieldSpec, TextKind, TileTone,
    ToggleKind, TreeNode, button, button_ex, button_tree, dialog_head, drop_tile, field, mono_box, text_area,
    text_area_filling, text_field, toggle, value_box,
};

/// The width of the section list of the response window (`.nav { width: 200px; padding: 12px }`) and its padding.
const NAV_W: f32 = 176.0;
/// The padding around the section list: with its width, 208 px to the panel (the 8 px of `.h` included).
const NAV_PAD: Margin = Margin {
    left: 12,
    right: 20,
    top: 12,
    bottom: 12,
};
/// The padding of the panel (`.p16`).
const PANEL_PAD: Margin = Margin::same(16);
/// The space between the rows of the panel (`.g12`) and between its buttons (`.g6`).
const PANEL_GAP: f32 = 12.0;
/// The space between two buttons.
const BUTTON_GAP: f32 = 6.0;

/// The id of a widget of the window `window`: `s-upl-<window>-<parts…>`.
fn wid(window: &str, parts: &[&str]) -> String {
    let mut all = vec!["upl", window];
    all.extend_from_slice(parts);
    a11y::make_id(&all)
}

/// Cancel when Esc was pressed this frame.
fn escape(ui: &Ui) -> bool {
    ui.input(|i| i.key_pressed(Key::Escape))
}

/// Cancel when the user pressed Esc and answered Yes to the question: for the windows that start an upload.
fn confirmed_escape(ui: &Ui, draw: &Draw<'_>) -> bool {
    confirm_escape(ui.ctx(), draw.theme, draw.i18n, is_escape_pressed(ui.ctx()))
}

/// Publishes the screen id (`s-upl-01`..) as the window's root, so a test can tell which window is on screen.
fn render_root(ui: &Ui, id: &str) {
    a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, id);
}

// ---------------------------------------------------------------- clipboard upload (S-UPL-01)

/// What the clipboard holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardContent {
    /// A picture of this size.
    Image {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
    /// Text.
    Text(String),
    /// File paths.
    Files(Vec<String>),
    /// Nothing usable.
    Empty,
}

/// How the clipboard window was answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardAnswer {
    /// Upload (true) or cancel (false).
    pub upload: bool,
    /// The "don't show again" box.
    pub dont_show_again: bool,
}

/// The summary line of the clipboard content.
#[must_use]
pub fn clipboard_summary(draw: &Draw<'_>, content: &ClipboardContent) -> String {
    match content {
        ClipboardContent::Image { width, height } => draw.i18n.tr_args(
            "upl.clipboard.image",
            &[
                ("width", MessageArg::Text(width.to_string())),
                ("height", MessageArg::Text(height.to_string())),
            ],
            None,
        ),
        // The original shows the plain length, with no digit grouping
        ClipboardContent::Text(text) => draw.i18n.tr_args(
            "upl.clipboard.text",
            &[("length", MessageArg::Text(text.chars().count().to_string()))],
            None,
        ),
        ClipboardContent::Files(files) => draw.i18n.tr_args(
            "upl.clipboard.files",
            &[("count", MessageArg::Text(files.len().to_string()))],
            None,
        ),
        ClipboardContent::Empty => draw.i18n.tr("upl.clipboard.empty"),
    }
}

/// The URI the clipboard picture is loaded under: the window hands the PNG to egui's loaders once per opening, the preview
/// draws it by this name.
pub const CLIPBOARD_PICTURE_URI: &str = "bytes://sx-upl-clipboard-preview.png";

/// The largest area the picture preview takes: as wide as the text preview, 260 high like the `$TS` preview box.
const PICTURE_MAX: egui::Vec2 = egui::vec2(460.0, 260.0);

/// The preview of the content: the picture, the text read-only, the file list, or the summary where there is nothing to show.
fn render_clipboard_preview(ui: &mut Ui, draw: &Draw<'_>, content: &ClipboardContent, summary: &str) {
    // Each kind of clipboard content has its own preview; the text box is named by the summary line (`aria-label={summary}`)
    match content {
        ClipboardContent::Image { .. } => render_clipboard_picture(ui),
        ClipboardContent::Text(text) => render_clipboard_text(ui, draw, summary, text),
        ClipboardContent::Files(files) => render_clipboard_files(ui, files),
        ClipboardContent::Empty => render_clipboard_empty(ui, draw, summary),
    }
}

/// The clipboard picture, shrunk to the preview area and never enlarged.
fn render_clipboard_picture(ui: &mut Ui) {
    // The window loaded the bytes under this name when the prompt opened
    let response = ui.add(egui::Image::new(CLIPBOARD_PICTURE_URI).max_size(PICTURE_MAX));
    a11y::annotate(ui.ctx(), &response, &wid("clipboard", &["preview", "image"]));
}

/// The text that says there is nothing to preview.
fn render_clipboard_empty(ui: &mut Ui, draw: &Draw<'_>, summary: &str) {
    ui.label(RichText::new(summary).color(draw.theme.palette().text_secondary));
}

/// The height of the preview of the clipboard (`textarea.mono-box { height: 260px }`).
const PREVIEW_HEIGHT: f32 = 260.0;

/// The clipboard text in the read-only mono box (`.mono-box`, 260 px high, as wide as the body).
fn render_clipboard_text(ui: &mut Ui, draw: &Draw<'_>, label: &str, text: &str) {
    let id = wid("clipboard", &["preview", "text"]);
    mono_box(
        ui,
        draw.theme,
        (&id, label),
        (ui.available_width(), PREVIEW_HEIGHT),
        text,
    );
}

/// One line per file.
fn render_clipboard_files(ui: &mut Ui, files: &[String]) {
    // A file name per line
    for file in files {
        ui.label(file);
    }
}

/// Draws the clipboard upload window: the head with the summary, the preview, the box (only the main window's variant) and the footer
/// with *Cancel* and *Upload* (cloud-upload icon, primary; disabled when there is nothing to upload). `dont_show` is the state of the box.
pub fn show_clipboard_upload(
    ui: &mut Ui,
    draw: &Draw<'_>,
    content: &ClipboardContent,
    offer_box: bool,
    dont_show: &mut bool,
) -> Option<ClipboardAnswer> {
    // The root marker of the window (S-UPL-01)
    render_root(ui, ViewportKind::ClipboardUpload.root_a11y_id());
    // Steps: the head, the body in its rectangle, then the footer bar at the bottom
    let summary = clipboard_summary(draw, content);
    let window = ui.max_rect();
    let bar = get_foot(window);
    let head = HeadSpec {
        icon: Icon::Clipboard,
        tone: Tone::Accent,
        title: &draw.i18n.tr("upl.clipboard.heading"),
        subtitle: &summary,
        mono: false,
        panel: false,
    };
    let bottom = render_dlg_head(ui, draw, window, &head);
    let body = Rect::from_min_max(
        Pos2::new(window.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(window.right() - MARGIN, bar.top() - BODY_BOTTOM),
    );
    render_in(ui, body, "clipboard-body", |ui| {
        // The preview and the box are a body gap apart
        ui.spacing_mut().item_spacing.y = BODY_GAP;
        render_clipboard_preview(ui, draw, content, &summary);
        render_dont_show(ui, draw, offer_box, dont_show);
    });
    let (cancel, upload) = render_dlg_foot(ui, draw, bar, |row| {
        // Right to left: the main button is the right-most
        let upload = render_footer_button(
            row,
            draw,
            (&wid("clipboard", &["upload"]), &draw.i18n.tr("upl.upload")),
            (Some(Icon::CloudUpload), true, *content != ClipboardContent::Empty),
        );
        let cancel = render_footer_button(
            row,
            draw,
            (&wid("clipboard", &["cancel"]), &draw.i18n.tr("upl.cancel")),
            (None, false, true),
        );
        (cancel, upload)
    });
    // Esc is a cancel
    let cancelled = cancel || confirmed_escape(ui, draw);
    let answer = |upload: bool| ClipboardAnswer {
        upload,
        dont_show_again: *dont_show,
    };
    upload
        .then(|| answer(true))
        .or_else(|| cancelled.then(|| answer(false)))
}

/// A footer button of 34 px: `(icon, primary, enabled)` are the glyph before the label, the accent fill and whether it reacts. Returns whether
/// it was clicked.
pub(super) fn render_footer_button(
    row: &mut Ui,
    draw: &Draw<'_>,
    (id, label): (&str, &str),
    (icon, primary, enabled): (Option<Icon>, bool, bool),
) -> bool {
    let spec = ButtonSpec {
        id,
        label,
        icon,
        hint: None,
        variant: ButtonVariant::Default,
        active: primary,
        enabled,
        height: H_MD,
    };
    button_ex(row, draw.theme, &spec).clicked()
}

/// The "don't show this window again" box, offered by the main window's variant only.
fn render_dont_show(ui: &mut Ui, draw: &Draw<'_>, offer: bool, on: &mut bool) {
    // The other variants have no box
    if offer {
        toggle(
            ui,
            draw.theme,
            &wid("clipboard", &["dontshow"]),
            &draw.i18n.tr("upl.dontshow"),
            on,
            ToggleKind::Checkbox,
            true,
        );
    }
}

// ---------------------------------------------------------------- URL upload and Shorten URL (S-UPL-02/03)

/// What the URL window is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlPurpose {
    /// Download the URL and upload the file (S-UPL-02).
    Upload,
    /// Shorten the URL (S-UPL-03).
    Shorten,
}

/// How the URL window was answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UrlAnswer {
    /// The trimmed URL to use.
    Submit(String),
    /// Nothing.
    Cancel,
}

/// The screen id of the Shorten URL window; it has no window kind of its own, the URL window is shown for it.
const SHORTEN_ROOT: &str = "s-upl-03";

/// The screen id of the URL window: S-UPL-02 uploads, S-UPL-03 shortens.
fn get_url_root(purpose: UrlPurpose) -> &'static str {
    match purpose {
        UrlPurpose::Upload => ViewportKind::UrlUpload.root_a11y_id(),
        UrlPurpose::Shorten => SHORTEN_ROOT,
    }
}

/// The trimmed URL and whether it can be submitted.
#[must_use]
pub fn url_check(value: &str) -> (String, bool) {
    let url = value.trim().to_owned();
    let valid = is_supported_input_url(&url);
    (url, valid)
}

/// What the URL window says for a purpose: the head icon, the keys of its texts and whether the head has a prompt line.
fn get_url_head(purpose: UrlPurpose) -> (Icon, &'static str, bool) {
    // Upload has a prompt under its title and the link icon; Shorten has the title alone and the chain-link icon
    match purpose {
        UrlPurpose::Upload => (Icon::Link, "upload", true),
        UrlPurpose::Shorten => (Icon::Link2, "shorten", false),
    }
}

/// Draws the URL window: the head, the labelled field, the error for typed unsupported text, and the footer with *Cancel* and the action
/// (primary; disabled until the URL is supported).
pub fn show_url_upload(
    ui: &mut Ui,
    draw: &Draw<'_>,
    purpose: UrlPurpose,
    value: &mut String,
) -> Option<UrlAnswer> {
    // The root marker of the window (S-UPL-02 or S-UPL-03)
    render_root(ui, get_url_root(purpose));
    // The keys, the icon and the prompt of the window follow what the job does
    let (icon, key, prompted) = get_url_head(purpose);
    // Steps: the head, the body in its rectangle, then the footer bar at the bottom
    let window = ui.max_rect();
    let bar = get_foot(window);
    // Only the upload window has the prompt line under its title
    let subtitle = if prompted {
        draw.i18n.tr(&format!("upl.url.{key}.prompt"))
    } else {
        String::new()
    };
    let head = HeadSpec {
        icon,
        tone: Tone::Accent,
        title: &draw.i18n.tr(&format!("upl.url.{key}.heading")),
        subtitle: &subtitle,
        mono: false,
        panel: false,
    };
    let bottom = render_dlg_head(ui, draw, window, &head);
    let body = Rect::from_min_max(
        Pos2::new(window.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(window.right() - MARGIN, bar.top() - BODY_BOTTOM),
    );
    let (url, valid) = url_check(value);
    // An empty field is not flagged; only typed, unsupported text is
    let invalid = !url.is_empty() && !valid;
    let entered = render_in(ui, body, "url-body", |ui| {
        // The field and the error line under it are a body gap apart
        ui.spacing_mut().item_spacing.y = BODY_GAP;
        let entered = render_url_field(ui, draw, (key, invalid), value, valid);
        render_url_error(ui, draw, invalid);
        entered
    });
    let (cancel, submit) = render_dlg_foot(ui, draw, bar, |row| {
        // Right to left: the main button is the right-most
        let submit = render_footer_button(
            row,
            draw,
            (
                &wid("url", &["submit"]),
                &draw.i18n.tr(&format!("upl.url.{key}.action")),
            ),
            (None, true, valid),
        );
        let cancel = render_footer_button(
            row,
            draw,
            (&wid("url", &["cancel"]), &draw.i18n.tr("upl.cancel")),
            (None, false, true),
        );
        (cancel, submit)
    });
    // A submit wins over a cancel of the same frame
    (submit || entered)
        .then_some(UrlAnswer::Submit(url))
        .or_else(|| (cancel || confirmed_escape(ui, draw)).then_some(UrlAnswer::Cancel))
}

/// The URL field with its "URL" label above it; returns whether Enter submitted a supported URL (it does nothing for an unsupported one).
fn render_url_field(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (key, invalid): (&str, bool),
    value: &mut String,
    valid: bool,
) -> bool {
    let hint = draw.i18n.tr(&format!("upl.url.{key}.hint"));
    // The label is the literal "URL" of the old window
    let response = field(ui, draw.theme, "URL", None, |ui| {
        let spec = TextFieldSpec {
            id: &wid("url", &["input"]),
            label: "URL",
            hint: &hint,
            kind: TextKind::Single,
            invalid,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, draw.theme, &spec, value)
    });
    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && valid
}

/// The validation line under the field.
fn render_url_error(ui: &mut Ui, draw: &Draw<'_>, invalid: bool) {
    // Nothing to say about a valid or empty field
    if invalid {
        ui.label(RichText::new(draw.i18n.tr("upl.url.invalid")).color(draw.theme.palette().error));
    }
}

// ---------------------------------------------------------------- text upload (S-UPL-04)

/// How the text window was answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextAnswer {
    /// The text as typed.
    Submit(String),
    /// Nothing.
    Cancel,
}

/// The digits of `n` grouped by thousands with commas (the original's `{0:N0}` in English).
#[must_use]
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    // Walk the digits from the left, a comma before every group of three counted from the right
    for (i, c) in digits.chars().enumerate() {
        let left = digits.len() - i;
        // A comma goes before every group of three digits, counted from the right
        if i > 0 && left.is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The room between the text area and the count line under it (`.dlg-body { gap: 14px }`).
const TEXT_GAP: f32 = 14.0;

/// The height of the count line (`.small`).
const COUNT_LINE: f32 = 16.0;

/// The text area's and the count line's rectangles inside `body`: the count line takes the bottom, the area everything
/// above it less the gap.
fn get_text_rects(body: Rect) -> (Rect, Rect) {
    let count = Rect::from_min_max(Pos2::new(body.left(), body.bottom() - COUNT_LINE), body.max);
    let area = Rect::from_min_max(
        body.min,
        Pos2::new(body.right(), (count.top() - TEXT_GAP).max(body.top() + 1.0)),
    );
    (area, count)
}

/// The text area, as big as `rect`, with the text it edits.
fn render_text_area(ui: &mut Ui, draw: &Draw<'_>, text: &mut String, rect: Rect) {
    let label = draw.i18n.tr("upl.text.heading");
    let spec = TextAreaSpec {
        id: &wid("text", &["input"]),
        label: &label,
        hint: "",
        rows: 14,
        read_only: false,
        mono: true,
        enabled: true,
        width: rect.width(),
    };
    text_area_filling(ui, draw.theme, &spec, rect.height(), text);
}

/// The character count, at the right end of its line.
fn render_text_count(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    let count = draw.i18n.tr_args(
        "upl.text.count",
        &[("n", MessageArg::Text(grouped(text.chars().count())))],
        None,
    );
    // Right aligned, the text in the middle of its line
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(
            RichText::new(count)
                .size(12.0)
                .color(draw.theme.palette().text_tertiary),
        );
    });
}

/// The footer bar: Cancel and Upload at the right end; Upload is disabled while the text is empty.
fn render_text_foot(ui: &mut Ui, draw: &Draw<'_>, text: &str, bar: Rect) -> Option<TextAnswer> {
    render_dlg_foot(ui, draw, bar, |row| {
        // Right to left: the main button is the right-most
        let upload = button(
            row,
            draw.theme,
            &wid("text", &["upload"]),
            &draw.i18n.tr("upl.upload"),
            ButtonVariant::Default,
            true,
            !text.is_empty(),
        );
        let cancel = button(
            row,
            draw.theme,
            &wid("text", &["cancel"]),
            &draw.i18n.tr("upl.cancel"),
            ButtonVariant::Default,
            false,
            true,
        );
        upload
            .clicked()
            .then(|| TextAnswer::Submit(text.to_owned()))
            .or_else(|| cancel.clicked().then_some(TextAnswer::Cancel))
    })
}

/// Draws the text window: the head, the area that fills the window, the character count and the footer with Cancel and
/// Upload (disabled while empty).
pub fn show_text_upload(ui: &mut Ui, draw: &Draw<'_>, text: &mut String) -> Option<TextAnswer> {
    // The root marker of the window (S-UPL-04)
    render_root(ui, ViewportKind::TextUpload.root_a11y_id());
    // Steps: the head, the body blocks in their rectangles, then the footer bar at the bottom
    let window = ui.max_rect();
    let bar = get_foot(window);
    let head = HeadSpec {
        icon: Icon::FileText,
        tone: Tone::Accent,
        title: &draw.i18n.tr("upl.text.heading"),
        subtitle: &draw.i18n.tr("upl.text.prompt"),
        mono: false,
        panel: false,
    };
    let bottom = render_dlg_head(ui, draw, window, &head);
    let body = Rect::from_min_max(
        Pos2::new(window.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(window.right() - MARGIN, bar.top() - BODY_BOTTOM),
    );
    let (area, count) = get_text_rects(body);
    render_in(ui, area, "text-area", |ui| render_text_area(ui, draw, text, area));
    render_in(ui, count, "text-count", |ui| render_text_count(ui, draw, text));
    let answer = render_text_foot(ui, draw, text, bar);
    answer.or_else(|| confirmed_escape(ui, draw).then_some(TextAnswer::Cancel))
}

// ---------------------------------------------------------------- response window (S-DEST-05)

/// What a response window shows, from whichever source recorded it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResponseSource {
    /// Shortened URL.
    pub shortened_url: Option<String>,
    /// Result URL.
    pub url: Option<String>,
    /// Thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    pub deletion_url: Option<String>,
    /// The errors of the task.
    pub errors: Vec<String>,
    /// HTTP status.
    pub status: Option<u16>,
    /// The URL the response came from.
    pub response_url: Option<String>,
    /// Response headers in order.
    pub headers: Vec<(String, String)>,
    /// Response body.
    pub response_text: Option<String>,
}

/// The state of a response: ok, error, none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponseState {
    /// A response came back.
    Ok,
    /// The task failed.
    Error,
    /// Nothing was recorded.
    None,
}

/// The content of the response window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResponseView {
    /// Which summary line applies.
    pub state: ResponseState,
    /// Shortened URL, empty when absent.
    pub shortened_url: String,
    /// Result URL.
    pub url: String,
    /// Thumbnail URL.
    pub thumbnail_url: String,
    /// Deletion URL.
    pub deletion_url: String,
    /// The error text.
    pub error: String,
    /// The URL the response came from.
    pub response_url: String,
    /// Status, URL, headers (redacted) and text as one block.
    pub info_text: String,
    /// The body.
    pub response_text: String,
}

/// Whether a header carries credentials or a session (shown as `<redacted>`, convention §13).
#[must_use]
pub fn is_sensitive_header(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    // The fixed names, or an `x-` header that names a token, key or secret
    matches!(
        lower.as_str(),
        "set-cookie" | "authorization" | "proxy-authenticate" | "www-authenticate"
    ) || (lower.starts_with("x-") && ["token", "key", "secret"].iter().any(|word| lower.contains(word)))
}

/// Builds the response window's content; credentials in the headers are redacted.
#[must_use]
pub fn response_view_of(source: &ResponseSource) -> ResponseView {
    // The headers, the state and the panels shown follow what the upload returned
    // One "name: value" line per header, the value hidden when it is a credential
    let headers: Vec<String> = source
        .headers
        .iter()
        .map(|(name, value)| {
            // Credentials never reach the screen
            let shown = if is_sensitive_header(name) {
                "<redacted>"
            } else {
                value
            };
            format!("{name}: {shown}")
        })
        .collect();
    let has_response = source.response_text.is_some() || source.status.is_some();
    // Errors win over a response, a response over nothing
    let state = if !source.errors.is_empty() {
        ResponseState::Error
    } else if has_response {
        ResponseState::Ok
    } else {
        ResponseState::None
    };
    let text = source.response_text.clone().unwrap_or_default();
    let response_url = source.response_url.clone().unwrap_or_default();
    let status = source.status.map(|s| s.to_string()).unwrap_or_default();
    let mut info = vec![
        format!("Status code: {status}"),
        format!("Response URL: {response_url}"),
        "Headers:".to_owned(),
    ];
    info.extend(headers);
    info.extend([String::new(), "Response text:".to_owned(), text.clone()]);
    ResponseView {
        state,
        shortened_url: source.shortened_url.clone().unwrap_or_default(),
        url: source.url.clone().unwrap_or_default(),
        thumbnail_url: source.thumbnail_url.clone().unwrap_or_default(),
        deletion_url: source.deletion_url.clone().unwrap_or_default(),
        error: source.errors.join("\n"),
        response_url,
        info_text: info.join("\n"),
        response_text: text,
    }
}

/// Pretty-prints JSON with two-space indents; `None` when the text is not JSON.
#[must_use]
pub fn format_json_text(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    serde_json::to_string_pretty(&value).ok()
}

/// Pretty-prints XML with two-space indents; `None` when the text cannot be split into balanced tags.
#[must_use]
pub fn format_xml_text(text: &str) -> Option<String> {
    let trimmed = text.trim();
    // Text that does not start with a tag is no markup
    if !trimmed.starts_with('<') {
        return None;
    }
    let mut lines: Vec<String> = Vec::new();
    let mut depth: usize = 0;
    let mut rest = trimmed;
    // One token per step: a tag up to its `>`, or the text up to the next `<`
    while !rest.is_empty() {
        let is_tag = rest.starts_with('<');
        // A tag runs to its closing bracket, text to the next tag
        let end = if is_tag {
            rest.find('>').map(|i| i + 1)?
        } else {
            rest.find('<').unwrap_or(rest.len())
        };
        let token = &rest[..end];
        rest = &rest[end..];
        let closing = token.starts_with("</");
        let self_contained = token.ends_with("/>") || token.starts_with("<?") || token.starts_with("<!");
        // A closing tag with nothing open is not well-formed
        if closing && depth == 0 {
            return None;
        }
        // Closing tags outdent before they print
        if closing {
            depth -= 1;
        }
        let piece = token.trim();
        // Whitespace between tags carries nothing
        if !piece.is_empty() {
            lines.push(format!("{}{piece}", "  ".repeat(depth)));
        }
        // Opening tags indent what follows
        if is_tag && !closing && !self_contained {
            depth += 1;
        }
    }
    // Tags left open are not well-formed
    (depth == 0).then(|| lines.join("\n"))
}

/// The open section and the editable body of the response window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResponseUiState {
    /// 0 Result, 1 Response info, 2 Response text.
    pub section: usize,
    /// The body as shown (formatting replaces it).
    pub text: String,
    /// "Formatting failed." after a rejected format.
    pub message: String,
}

impl ResponseUiState {
    /// A fresh state on the Result section.
    #[must_use]
    pub fn new(view: &ResponseView) -> Self {
        Self {
            section: 0,
            text: view.response_text.clone(),
            message: String::new(),
        }
    }
}

/// What the user asked of the response window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResponseAnswer {
    /// Copy this text.
    Copy(String),
    /// Open the task's URL (`tasks.action open-url`).
    OpenUrl,
    /// Open the URL the response came from.
    OpenResponseUrl,
}

/// The summary under the heading.
fn response_summary(draw: &Draw<'_>, state: ResponseState) -> String {
    match state {
        ResponseState::Ok => draw.i18n.tr("resp.summary.ok"),
        ResponseState::Error => draw.i18n.tr("resp.summary.error"),
        ResponseState::None => draw.i18n.tr("resp.summary.none"),
    }
}

/// One small button of the response window; true when clicked.
fn response_button(ui: &mut Ui, draw: &Draw<'_>, id: &str, key: &str, enabled: bool) -> bool {
    response_icon_button(ui, draw, (id, key, None), enabled)
}

/// [`response_button`] with a glyph in front of its text (`.btn.sm` with an `.ic`).
fn response_icon_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, key, icon): (&str, &str, Option<Icon>),
    enabled: bool,
) -> bool {
    let (id, label) = (wid("response", &[id]), draw.i18n.tr(key));
    let spec = ButtonSpec {
        id: &id,
        label: &label,
        icon,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_SM,
    };
    button_ex(ui, draw.theme, &spec).clicked()
}

/// One URL of the Result panel: its label over a read-only box, nothing when absent.
fn render_response_url(ui: &mut Ui, draw: &Draw<'_>, (key, label_key): (&str, &str), value: &str) {
    // The original shows only the values that exist
    if value.is_empty() {
        return;
    }
    let label = draw.i18n.tr(label_key);
    let id = wid("response", &[key]);
    field(ui, draw.theme, &label, None, |ui| {
        let width = ui.available_width();
        value_box(ui, draw.theme, (&id, &label), value, width)
    });
}

/// The Result panel: the copy row, the URLs and the error.
fn render_result_panel(ui: &mut Ui, draw: &Draw<'_>, view: &ResponseView) -> Vec<ResponseAnswer> {
    let mut answers = Vec::new();
    // The design's action row: Copy URL, Copy shortened URL, Open URL, Copy thumbnail URL, Copy deletion URL
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(BUTTON_GAP);
        let copies = [
            ("url", "resp.copy.url", &view.url),
            ("shortenedurl", "resp.copy.shortened", &view.shortened_url),
        ];
        render_copy_buttons(ui, draw, &copies, &mut answers);
        // Open URL only makes sense with a URL
        let has_url = !view.url.is_empty() || !view.shortened_url.is_empty();
        let open = ("open-url", "resp.open.url", Some(Icon::ExternalLink));
        // Open URL is offered only when there is a URL
        if has_url && response_icon_button(ui, draw, open, true) {
            answers.push(ResponseAnswer::OpenUrl);
        }
        let more = [
            ("thumbnailurl", "resp.copy.thumbnail", &view.thumbnail_url),
            ("deletionurl", "resp.copy.deletion", &view.deletion_url),
        ];
        render_copy_buttons(ui, draw, &more, &mut answers);
    });
    let urls = [
        ("shortened-url", "resp.shortened.url", &view.shortened_url),
        ("url", "resp.url", &view.url),
        ("thumbnail-url", "resp.thumbnail.url", &view.thumbnail_url),
        ("deletion-url", "resp.deletion.url", &view.deletion_url),
    ];
    // One labelled box per URL the upload returned
    for (key, label, value) in urls {
        render_response_url(ui, draw, (key, label), value);
    }
    render_response_error(ui, draw, &view.error);
    answers
}

/// The Copy buttons of the URLs that exist.
fn render_copy_buttons(
    ui: &mut Ui,
    draw: &Draw<'_>,
    copies: &[(&str, &str, &String)],
    answers: &mut Vec<ResponseAnswer>,
) {
    // Absent URLs have no button
    for (id, key, value) in copies {
        let copy = (&*format!("copy-{id}"), *key, Some(Icon::Copy));
        // An empty value has nothing to copy
        if !value.is_empty() && response_icon_button(ui, draw, copy, true) {
            answers.push(ResponseAnswer::Copy((*value).clone()));
        }
    }
}

/// The error line; only a failed task has one.
fn render_response_error(ui: &mut Ui, draw: &Draw<'_>, error: &str) {
    // No error, no line
    if !error.is_empty() {
        ui.label(
            RichText::new(format!("{} {error}", draw.i18n.tr("resp.error")))
                .color(draw.theme.palette().error),
        );
    }
}

/// The info panel: Copy response info, Open response URL and the read-only text.
fn render_info_panel(ui: &mut Ui, draw: &Draw<'_>, view: &ResponseView) -> Vec<ResponseAnswer> {
    let mut answers = Vec::new();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        let copy = ("copy-info", "resp.copy.info", Some(Icon::Copy));
        // Copy puts the info text on the clipboard
        if response_icon_button(ui, draw, copy, true) {
            answers.push(ResponseAnswer::Copy(view.info_text.clone()));
        }
        let open = (
            "open-response-url",
            "resp.open.response.url",
            Some(Icon::ExternalLink),
        );
        // The response URL may be unknown
        if response_icon_button(ui, draw, open, !view.response_url.is_empty()) {
            answers.push(ResponseAnswer::OpenResponseUrl);
        }
    });
    let label = draw.i18n.tr("resp.section.info");
    let spec = TextAreaSpec {
        id: &wid("response", &["info", "text"]),
        label: &label,
        hint: "",
        rows: 16,
        read_only: true,
        mono: true,
        enabled: true,
        width: ui.available_width(),
    };
    text_area(ui, draw.theme, &spec, &mut view.info_text.clone());
    answers
}

/// The text panel: the format buttons, Copy response and the editable body.
fn render_text_panel(ui: &mut Ui, draw: &Draw<'_>, state: &mut ResponseUiState) -> Vec<ResponseAnswer> {
    // The buttons come first, then the editable body
    // Each button answers or reformats
    let mut answers = Vec::new();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(BUTTON_GAP);
        // A text the formatter rejects stays as it is and says so
        if response_button(ui, draw, "format-json", "resp.format.json", true) {
            apply_format(draw, state, format_json_text(&state.text));
        }
        // Format as XML
        if response_button(ui, draw, "format-xml", "resp.format.xml", true) {
            apply_format(draw, state, format_xml_text(&state.text));
        }
        let copy = ("copy-text", "resp.copy.response", Some(Icon::Copy));
        // Copy the text as it stands
        if response_icon_button(ui, draw, copy, true) {
            answers.push(ResponseAnswer::Copy(state.text.clone()));
        }
        ui.label(RichText::new(&state.message).color(draw.theme.palette().error));
    });
    let label = draw.i18n.tr("resp.section.text");
    let spec = TextAreaSpec {
        id: &wid("response", &["text"]),
        label: &label,
        hint: "",
        rows: 18,
        read_only: false,
        mono: true,
        enabled: true,
        width: ui.available_width(),
    };
    text_area(ui, draw.theme, &spec, &mut state.text);
    answers
}

/// Puts a formatted body in the state, or the failure message when the formatter refused.
fn apply_format(draw: &Draw<'_>, state: &mut ResponseUiState, formatted: Option<String>) {
    // A formatted text replaces the body; otherwise the user is told it could not be formatted
    match formatted {
        Some(text) => {
            state.message.clear();
            state.text = text;
        }
        None => state.message = draw.i18n.tr("resp.format.failed"),
    }
}

/// Draws the response window; returns what the user asked for.
pub fn show_response(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &ResponseView,
    state: &mut ResponseUiState,
) -> Vec<ResponseAnswer> {
    // The head, then the sections at the left and the panel of the open one at the right, touching each other
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    render_response_head(ui, draw, view.state);
    ui.horizontal_top(|ui| {
        render_response_nav(ui, draw, state);
        egui::Frame::new()
            .inner_margin(PANEL_PAD)
            .show(ui, |ui| render_response_scroll(ui, draw, view, state))
            .inner
    })
    .inner
}

/// The panel at the right, one row under the other, scrolling when it is taller than the window.
fn render_response_scroll(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &ResponseView,
    state: &mut ResponseUiState,
) -> Vec<ResponseAnswer> {
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical()
            .id_salt("response-panel")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(BUTTON_GAP, PANEL_GAP);
                // A row of small buttons is as high as they are
                ui.spacing_mut().interact_size.y = H_SM;
                render_response_panel(ui, draw, view, state)
            })
            .inner
    })
    .inner
}

/// The head of the window: the server tile, "Upload response" and the line of the task's state.
fn render_response_head(ui: &mut Ui, draw: &Draw<'_>, state: ResponseState) {
    let title = draw.i18n.tr("resp.heading");
    let summary = response_summary(draw, state);
    let tile = wid("response", &["tile"]);
    // The same head as a dialog's
    let head = DialogHead {
        text: &title,
        text_id: None,
        subtitle: Some(&summary),
        tile: Some(HeadTile {
            icon: Icon::Server,
            tone: TileTone::Accent,
            id: Some(&tile),
            label: "server",
        }),
    };
    dialog_head(ui, draw.theme, &head);
}

/// The list of the sections at the left; a press opens one.
fn render_response_nav(ui: &mut Ui, draw: &Draw<'_>, state: &mut ResponseUiState) {
    let sections = [
        ("result", Icon::CircleCheck),
        ("info", Icon::Info),
        ("text", Icon::CodeXml),
    ];
    let nodes: Vec<TreeNode> = sections
        .iter()
        .map(|(key, icon)| {
            let label = draw.i18n.tr(&format!("resp.section.{key}"));
            let mut node = TreeNode::leaf(&wid("response", &["nav", key]), &label);
            node.icon = Some(*icon);
            node
        })
        .collect();
    let open = nodes.get(state.section).map(|n| n.id.clone());
    // The list is a column of its own: the row around it lays out sideways
    let frame = egui::Frame::new().inner_margin(NAV_PAD);
    frame.show(ui, |ui| {
        ui.vertical(|ui| render_response_tree(ui, draw, &nodes, open.as_deref(), state));
    });
}

/// The rows of the section list; a press opens its section.
fn render_response_tree(
    ui: &mut Ui,
    draw: &Draw<'_>,
    nodes: &[TreeNode],
    open: Option<&str>,
    state: &mut ResponseUiState,
) {
    ui.scope(|ui| {
        ui.set_width(NAV_W);
        ui.set_min_height(ui.available_height());
        let title = draw.i18n.tr("resp.heading");
        let picked = button_tree(ui, draw.theme, &wid("response", &["nav"]), &title, nodes, open);
        // A press on a section opens it
        if let Some(section) = picked.and_then(|id| nodes.iter().position(|n| n.id == id)) {
            state.section = section;
        }
    });
}

/// The panel of the open section.
fn render_response_panel(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &ResponseView,
    state: &mut ResponseUiState,
) -> Vec<ResponseAnswer> {
    match state.section {
        0 => render_result_panel(ui, draw, view),
        1 => render_info_panel(ui, draw, view),
        _ => render_text_panel(ui, draw, state),
    }
}

// ---------------------------------------------------------------- server trust prompt (S-NEW-10)

/// Which identity differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustKind {
    /// An FTPS certificate.
    FtpsCertificate,
    /// An SSH host key.
    SshHostKey,
}

/// What the trust prompt shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustRequest {
    /// Certificate or host key.
    pub kind: TrustKind,
    /// Server host.
    pub host: String,
    /// Server port.
    pub port: u16,
    /// SHA-256 fingerprint presented now.
    pub fingerprint: String,
    /// The fingerprint trusted before; `None` on a first connection.
    pub pinned: Option<String>,
    /// Certificate subject.
    pub subject: Option<String>,
    /// Certificate issuer.
    pub issuer: Option<String>,
    /// Certificate valid from.
    pub valid_from: Option<String>,
    /// Certificate valid to.
    pub valid_to: Option<String>,
}

/// The rows of the prompt as (id, translated label, value); absent fields are skipped.
fn trust_rows(draw: &Draw<'_>, request: &TrustRequest) -> Vec<(&'static str, String, String)> {
    // Both dates are needed for a validity range
    let validity = match (&request.valid_from, &request.valid_to) {
        (Some(from), Some(to)) => Some(draw.i18n.tr_args(
            "trust.valid.range",
            &[
                ("from", MessageArg::Text(from.clone())),
                ("to", MessageArg::Text(to.clone())),
            ],
            None,
        )),
        (Some(_), None) | (None, Some(_)) | (None, None) => None,
    };
    let rows = [
        ("host", "trust.host", Some(request.host.clone())),
        ("port", "trust.port", Some(request.port.to_string())),
        (
            "fingerprint",
            "trust.fingerprint",
            Some(request.fingerprint.clone()),
        ),
        ("pinned", "trust.pinned", request.pinned.clone()),
        ("subject", "trust.subject", request.subject.clone()),
        ("issuer", "trust.issuer", request.issuer.clone()),
        ("validity", "trust.validity", validity),
    ];
    // Only the fields the server presented show
    rows.into_iter()
        .filter_map(|(id, key, value)| {
            value
                .filter(|v| !v.is_empty())
                .map(|v| (id, draw.i18n.tr(key), v))
        })
        .collect()
}

/// The title: a first connection or a change.
fn trust_title(draw: &Draw<'_>, request: &TrustRequest) -> String {
    // The first connection verifies, a changed one warns
    if request.pinned.is_none() {
        draw.i18n.tr("trust.verify.title")
    } else {
        draw.i18n.tr("trust.changed.title")
    }
}

/// The explanation, by first connection or change.
fn trust_risk(draw: &Draw<'_>, request: &TrustRequest) -> String {
    // The thing trusted depends on the kind of request
    // The text names what is being trusted and why it is risky
    let what = match request.kind {
        TrustKind::FtpsCertificate => draw.i18n.tr("trust.certificate"),
        TrustKind::SshHostKey => draw.i18n.tr("trust.host.key"),
    };
    // The risk differs for a first connection and for a change
    let key = if request.pinned.is_none() {
        "trust.first.risk"
    } else {
        "trust.changed.risk"
    };
    draw.i18n.tr_args(key, &[("what", MessageArg::Text(what))], None)
}

/// Draws the trust prompt: `Some(true)` trusts and continues, `Some(false)` cancels the upload (also Esc).
pub fn show_trust_prompt(ui: &mut Ui, draw: &Draw<'_>, request: &TrustRequest) -> Option<bool> {
    render_heading(ui, draw, &trust_title(draw, request), &trust_risk(draw, request));
    // One "label: value" line per row
    for (id, label, value) in trust_rows(draw, request) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).color(draw.theme.palette().text_secondary));
            let line = ui.label(RichText::new(value).monospace());
            a11y::annotate(ui.ctx(), &line, &a11y::make_id(&["trust", id]));
        });
    }
    let (cancel, trust) = ui
        .horizontal(|ui| {
            let cancel = button(
                ui,
                draw.theme,
                &a11y::make_id(&["trust", "cancel"]),
                &draw.i18n.tr("trust.cancel"),
                ButtonVariant::Default,
                false,
                true,
            );
            // Cancel is the default: it takes the focus
            cancel.request_focus();
            let trust = button(
                ui,
                draw.theme,
                &a11y::make_id(&["trust", "continue"]),
                &draw.i18n.tr("trust.continue"),
                ButtonVariant::Default,
                true,
                true,
            );
            (cancel.clicked(), trust.clicked())
        })
        .inner;
    trust
        .then_some(true)
        .or_else(|| (cancel || escape(ui)).then_some(false))
}

// ---------------------------------------------------------------- drop window (S-SHELL-11)

/// What was dropped on the window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DroppedData {
    /// File paths.
    pub files: Vec<String>,
    /// Plain text.
    pub text: Option<String>,
}

impl DroppedData {
    /// Whether the drop holds anything to upload.
    #[must_use]
    pub fn has_data(&self) -> bool {
        !self.files.is_empty() || self.text.as_deref().is_some_and(|t| !t.is_empty())
    }
}

/// What the drop window reported this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropEvent {
    /// Something usable was dropped.
    Dropped(DroppedData),
    /// Esc closes the window.
    Close,
}

/// The opacity (0-1) of the window: the hover setting while something is dragged over it, the idle one otherwise.
#[must_use]
pub fn drop_opacity(hover: bool, idle: u8, hovering: u8) -> f32 {
    // A hovered drop window is drawn brighter than an idle one
    let value = if hover { hovering } else { idle };
    f32::from(value) / 255.0
}

/// The card that fills the drop window: the upload glyph over "Drop here" inside a dashed border.
fn render_drop_card(ui: &mut Ui, draw: &Draw<'_>, hover: bool) {
    drop_tile(
        ui,
        draw.theme,
        &a11y::make_id(&["upl", "drop", "label"]),
        (Icon::Upload, &draw.i18n.tr("upl.drop.text")),
        hover,
    );
}

/// Draws the drop window and returns what happened. `idle` and `hovering` are the 0-255 settings.
pub fn show_drop(ui: &mut Ui, draw: &Draw<'_>, idle: u8, hovering: u8) -> Option<DropEvent> {
    let hover = ui.input(|i| !i.raw.hovered_files.is_empty());
    let opacity = drop_opacity(hover, idle, hovering);
    ui.set_opacity(opacity);
    // The card: muted while idle, the accent while something is dragged over it
    render_drop_card(ui, draw, hover);
    let dropped = ui.input(|i| DroppedData {
        files: i
            .raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_string_lossy().into_owned())
            .collect(),
        text: None,
    });
    // Esc closes; a drop without data does nothing
    if escape(ui) {
        return Some(DropEvent::Close);
    }
    dropped.has_data().then_some(DropEvent::Dropped(dropped))
}
