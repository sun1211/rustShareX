//! The after-upload window (S-PIPE-03): the formats of an upload's result with copy and open buttons and a preview.
//!
//! Original: `AfterUploadWindow` (`CreateFormats`, `CopySelectedFormat`, `UpdateActionStates`). Ported from: `$TS
//! packages/ui-dom/src/upload/after-upload-window.tsx` and `packages/core/src/services/upload-windows.ts`
//! (`afterUploadSession`). Decisions are in [`view_of`], the drawing is `show_after_upload`, and
//! [`AfterUploadWindow`] connects them to the shell: it opens for a finished upload whose result asks for the window.

use super::chrome::{
    BODY_BOTTOM, BODY_GAP, BODY_TOP, HeadSpec, MARGIN, Panes, Tone, get_panes, get_side_width,
    render_divider, render_dlg_foot, render_dlg_head, render_in,
};
use super::logic::file_uri;
use super::model::PreviewImage;
use super::render::{Draw, show_preview};
use super::upload_shell::send_title;
use crate::model::{TaskRecord, TaskState};
use crate::pipeline::is_image_file;
use egui::{Key, Pos2, Rect, RichText, Ui, Vec2};
use serde_json::json;
use std::collections::HashSet;
use sx_contracts::message::MessageArg;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx, is_close_requested};
use sx_tokens::{
    FORUM_IMAGE, FORUM_LINKED_IMAGE, HTML_IMAGE, HTML_LINKED_IMAGE, UploadInfoInput, UploadResult,
    WIKI_IMAGE, WIKI_LINKED_IMAGE, format_upload_info,
};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, GridListSpec, GridRow, button_ex, grid_list, measure_button_ex,
};

/// One format of the list: what it is and the text it copies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Stable id (`url`, `htmlImage`…).
    pub id: String,
    /// The translation key part of its group (`links`, `html`…).
    pub group: &'static str,
    /// The translation key part of its description; the user's own text for a custom row.
    pub description: String,
    /// The text copied.
    pub value: String,
    /// A row of the user's clipboard formats (`ClipboardContentFormats`): its description is the user's own text.
    pub custom: bool,
}

/// What the window shows for one finished upload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AfterUploadView {
    /// The task.
    pub task: u64,
    /// The file name for the title.
    pub name: String,
    /// The URL, or the file name when there is none.
    pub result_text: String,
    /// The formats in the original's order.
    pub rows: Vec<Row>,
    /// "Open link" applies.
    pub can_open_link: bool,
    /// "Open file" applies.
    pub can_open_file: bool,
    /// "Open containing folder" applies.
    pub can_open_folder: bool,
    /// "Copy image" applies.
    pub can_copy_image: bool,
    /// The picture of the preview.
    pub preview: Option<PreviewImage>,
    /// The local file path.
    pub file_path: Option<String>,
    /// The task asked for the window to close by itself (`AutoCloseAfterUploadForm`).
    pub auto_close: bool,
}

/// What the user did in the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterUploadAnswer {
    /// Copy this text.
    Copy(String),
    /// Run this `tasks.action` on the task.
    Action(&'static str),
    /// Copy the task's picture.
    CopyImage,
    /// Close the window.
    Close,
}

/// The selected row.
#[derive(Clone, Debug)]
pub struct AfterUploadState {
    /// The selected index; the first row at the start so Enter works at once.
    pub selected: usize,
}

impl AfterUploadState {
    /// The state of a freshly opened window.
    pub fn new(_view: &AfterUploadView) -> Self {
        Self { selected: 0 }
    }
}

/// The built-in formats in the original's `LinkFormatEnum` order: id, group, whether only an image URL has it.
const LINK_FORMATS: [(&str, &str, bool); 11] = [
    ("url", "links", false),
    ("forumImage", "forums", true),
    ("htmlImage", "html", true),
    ("wikiImage", "wiki", true),
    ("shortUrl", "links", false),
    ("forumLinkedImage", "forums", true),
    ("htmlLinkedImage", "html", true),
    ("wikiLinkedImage", "wiki", true),
    ("thumbnailUrl", "links", false),
    ("filePath", "local", false),
    ("fileUri", "local", false),
];

/// The URL's path part names a picture.
fn is_image_url(url: &str) -> bool {
    // The query and fragment never belong to the extension
    let path = url.split(['?', '#']).next().unwrap_or(url);
    is_image_file(path)
}

/// The text each format copies, by id.
fn value_of(id: &str, record: &TaskRecord, info: &UploadInfoInput) -> String {
    let result = &record.result;
    let file = record.file_path.clone().unwrap_or_default();
    // One arm per format
    match id {
        "url" => result.url.clone().unwrap_or_default(),
        "shortUrl" => result.shortened_url.clone().unwrap_or_default(),
        "thumbnailUrl" => result.thumbnail_url.clone().unwrap_or_default(),
        "filePath" => file,
        // A local path as `file://` text
        "fileUri" => record.file_path.as_deref().map(file_uri).unwrap_or_default(),
        "forumImage" => format_upload_info(FORUM_IMAGE, info),
        "htmlImage" => format_upload_info(HTML_IMAGE, info),
        "wikiImage" => format_upload_info(WIKI_IMAGE, info),
        "forumLinkedImage" => format_upload_info(FORUM_LINKED_IMAGE, info),
        "htmlLinkedImage" => format_upload_info(HTML_LINKED_IMAGE, info),
        "wikiLinkedImage" => format_upload_info(WIKI_LINKED_IMAGE, info),
        // Every id of the table is handled above
        _ => String::new(),
    }
}

/// How long the window stays open before it closes by itself, in seconds (Original: `AfterUploadWindow._closeTimer`, 60 s from
/// opening; `$TS` `AFTER_UPLOAD_AUTO_CLOSE_MS`).
pub const AFTER_UPLOAD_AUTO_CLOSE_SECS: f64 = 60.0;

/// Whether the window closes by itself now: the task asked (`AutoCloseAfterUploadForm`) and the minute is over.
pub fn auto_close_due(auto_close: bool, open_for_secs: f64) -> bool {
    auto_close && open_for_secs >= AFTER_UPLOAD_AUTO_CLOSE_SECS
}

/// What the window shows for `record`.
pub fn view_of(record: &TaskRecord) -> AfterUploadView {
    let url = record.result.url.clone().unwrap_or_default();
    let info = UploadInfoInput {
        result: Some(UploadResult {
            url: record.result.url.clone(),
            shortened_url: record.result.shortened_url.clone(),
            thumbnail_url: record.result.thumbnail_url.clone(),
            deletion_url: record.result.deletion_url.clone(),
        }),
        file_name: Some(record.file_name.clone()),
        file_path: record.file_path.clone(),
        thumbnail_file_path: None,
        upload_duration_ms: None,
    };
    let image_url = is_image_url(&url);
    // Every format with text; the picture ones only for a picture URL (a linked thumbnail without a thumbnail URL still
    // has its markup, as in the original)
    let built_in = LINK_FORMATS
        .iter()
        .filter(|(_, _, image_only)| image_url || !image_only)
        .map(|(id, group, _)| Row {
            id: (*id).to_owned(),
            group,
            description: id.to_ascii_lowercase(),
            value: value_of(id, record, &info),
            custom: false,
        });
    // The user's clipboard formats follow, again only for a picture URL
    let custom = record
        .result
        .custom_formats
        .iter()
        .enumerate()
        .filter(|_| image_url)
        .map(|(index, (description, format))| Row {
            id: format!("custom-{index}"),
            group: "custom",
            description: description.clone(),
            value: format_upload_info(format, &info),
            custom: true,
        });
    // Rows without text are skipped
    let rows = built_in
        .chain(custom)
        .filter(|row| !row.value.is_empty())
        .collect();
    let has_file = record.file_path.is_some();
    let is_picture = record.file_path.as_deref().is_some_and(is_image_file);
    AfterUploadView {
        task: record.id.0,
        name: record.file_name.clone(),
        // Without a URL the file name stands in for the result
        result_text: if url.is_empty() {
            record.file_name.clone()
        } else {
            url.clone()
        },
        rows,
        can_open_link: !url.is_empty(),
        can_open_file: has_file,
        can_open_folder: has_file,
        can_copy_image: is_picture,
        preview: record
            .file_path
            .clone()
            .filter(|p| is_image_file(p))
            .map(|path| PreviewImage {
                path,
                width: record.result.image_size.map(|(width, _)| width),
                height: record.result.image_size.map(|(_, height)| height),
            }),
        file_path: record.file_path.clone(),
        auto_close: record.result.auto_close_window,
    }
}

/// The key of a group's translated name.
fn group_key(group: &str) -> String {
    format!("pipe.afterupload.group.{group}")
}

/// The list label of a row: group, description and value.
fn row_label(draw: &Draw<'_>, row: &Row) -> String {
    format!(
        "{}   {}   {}",
        draw.i18n.tr(&group_key(row.group)),
        row_description(draw, row),
        row.value
    )
}

/// The description of a row: the user's own text for a custom row, else the translated name of the format.
fn row_description(draw: &Draw<'_>, row: &Row) -> String {
    match row.custom {
        true => row.description.clone(),
        false => draw.i18n.tr(&format!("pipe.afterupload.row.{}", row.description)),
    }
}

/// The id of a widget of this window.
fn wid(parts: &[&str]) -> String {
    let mut all = vec!["pipe", "afterupload"];
    all.extend_from_slice(parts);
    a11y::make_id(&all)
}

/// The keys of the window: Enter and Cmd/Ctrl+C copy the selected row, Esc closes.
fn key_answer(ui: &Ui, view: &AfterUploadView, state: &AfterUploadState) -> Option<AfterUploadAnswer> {
    let copy = view
        .rows
        .get(state.selected)
        .map(|r| AfterUploadAnswer::Copy(r.value.clone()));
    let (enter, command_c, escape) = ui.input(|i| {
        (
            i.key_pressed(Key::Enter),
            i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
            i.key_pressed(Key::Escape),
        )
    });
    // Escape closes; Enter and copy copy the selected row
    escape
        .then_some(AfterUploadAnswer::Close)
        .or_else(|| (enter || command_c).then_some(copy).flatten())
}

/// The width of the preview column (`style={{ width: 300 }}`).
const PREVIEW_COLUMN: f32 = 300.0;

/// The height of the caption line over the list: its 14 px icon.
const CAPTION_HEIGHT: f32 = 14.0;

/// The height of a small button (`.btn.sm`).
const BUTTON_HEIGHT: f32 = H_SM;

/// The space between two small buttons, across and down (`.h.g6`).
const BUTTON_GAP: f32 = 6.0;

/// The room the block of buttons keeps under its last row.
const BUTTONS_SLACK: f32 = 8.0;

/// Where the blocks of the left column's body go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rows {
    /// The caption line.
    caption: Rect,
    /// The framed list.
    list: Rect,
    /// The block of small buttons.
    buttons: Rect,
}

/// The height of a block of `rows` rows of small buttons.
fn get_buttons_height(rows: usize) -> f32 {
    let count = rows.max(1) as f32;
    count * BUTTON_HEIGHT + (count - 1.0) * BUTTON_GAP + BUTTONS_SLACK
}

/// How many rows the buttons of these `widths` fill in `available`, wrapping as a flex row does.
fn get_button_rows(widths: &[f32], available: f32) -> usize {
    // Walk the buttons, starting a new row where one no longer fits after the others
    let (rows, _) = widths.iter().fold((1_usize, 0.0_f32), |(rows, used), width| {
        let after = used + width;
        // A button that starts the row never wraps; later ones need their gap too
        let fits = used == 0.0 || after + BUTTON_GAP <= available;
        // Fits: the row grows by the button and the gap that follows it
        match fits {
            true => (rows, after + BUTTON_GAP),
            false => (rows + 1, width + BUTTON_GAP),
        }
    });
    rows
}

/// The blocks of a body `body` big whose buttons fill `button_rows` rows: the caption on top, the buttons at the bottom,
/// the list in between with the body's 14 px gap on both sides.
fn get_rows(body: Rect, button_rows: usize) -> Rows {
    let caption = Rect::from_min_size(body.min, Vec2::new(body.width(), CAPTION_HEIGHT));
    let buttons_top = body.bottom() - get_buttons_height(button_rows);
    Rows {
        caption,
        list: Rect::from_min_max(
            Pos2::new(body.left(), caption.bottom() + BODY_GAP),
            Pos2::new(
                body.right(),
                (buttons_top - BODY_GAP).max(caption.bottom() + BODY_GAP + 1.0),
            ),
        ),
        buttons: Rect::from_min_max(Pos2::new(body.left(), buttons_top), body.max),
    }
}

/// One button of the row under the list and what pressing it answers.
struct Action {
    /// The id.
    id: String,
    /// The text.
    label: String,
    /// The glyph, if the button has one.
    icon: Option<Icon>,
    /// The accent fill.
    primary: bool,
    /// The height: a small button under the list, a control-high one in the footer.
    height: f32,
    /// Whether it reacts.
    enabled: bool,
    /// What it answers.
    answer: AfterUploadAnswer,
}

impl Action {
    /// The kit's description of the button.
    fn spec(&self) -> ButtonSpec<'_> {
        ButtonSpec {
            id: &self.id,
            label: &self.label,
            icon: self.icon,
            hint: None,
            variant: ButtonVariant::Default,
            active: self.primary,
            enabled: self.enabled,
            height: self.height,
        }
    }
}

/// The buttons under the list, in the original's order.
fn get_actions(draw: &Draw<'_>, view: &AfterUploadView, state: &AfterUploadState) -> Vec<Action> {
    let t = |key: &str| draw.i18n.tr(key);
    let selected = view.rows.get(state.selected).map(|r| r.value.clone());
    let action = |id: &str, key: &str, icon: Icon, enabled: bool, answer: AfterUploadAnswer| Action {
        id: wid(&[id]),
        label: t(key),
        icon: Some(icon),
        primary: false,
        height: BUTTON_HEIGHT,
        enabled,
        answer,
    };
    vec![
        action(
            "copy-image",
            "pipe.afterupload.copy.image",
            Icon::Image,
            view.can_copy_image,
            AfterUploadAnswer::CopyImage,
        ),
        // The selected format's copy is the primary button
        Action {
            primary: true,
            ..action(
                "copy",
                "pipe.afterupload.copy",
                Icon::Copy,
                selected.is_some(),
                AfterUploadAnswer::Copy(selected.unwrap_or_default()),
            )
        },
        action(
            "open-link",
            "pipe.afterupload.open.link",
            Icon::ExternalLink,
            view.can_open_link,
            AfterUploadAnswer::Action("open-url"),
        ),
        action(
            "open-file",
            "pipe.afterupload.open.file",
            Icon::File,
            view.can_open_file,
            AfterUploadAnswer::Action("open-file"),
        ),
        action(
            "open-folder",
            "pipe.afterupload.open.folder",
            Icon::FolderOpen,
            view.can_open_folder,
            AfterUploadAnswer::Action("open-folder"),
        ),
    ]
}

/// The caption over the list: the clipboard icon and the upper-case title.
fn render_caption(ui: &mut Ui, draw: &Draw<'_>) {
    let tertiary = draw.theme.palette().text_tertiary;
    // The caption line is as high as its icon, the icon and the text 6 px apart
    ui.spacing_mut().interact_size.y = CAPTION_HEIGHT;
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.horizontal(|ui| {
        ui.add(Icon::ClipboardList.image(CAPTION_HEIGHT).tint(tertiary));
        ui.label(
            RichText::new(draw.i18n.tr("pipe.afterupload.formats").to_uppercase())
                .size(11.0)
                .strong()
                .color(tertiary),
        );
    });
}

/// The list of formats in its frame, `height` high; a click selects, a double click copies. Returns the copied row, if
/// any.
fn render_formats(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterUploadView,
    state: &mut AfterUploadState,
    height: f32,
) -> Option<usize> {
    // An id such as `custom-0` is two words of the widget id (`row-custom-0`)
    let ids: Vec<String> = view
        .rows
        .iter()
        .map(|r| wid(&std::iter::once("row").chain(r.id.split('-')).collect::<Vec<_>>()))
        .collect();
    let labels: Vec<String> = view.rows.iter().map(|r| row_label(draw, r)).collect();
    let names: Vec<String> = view.rows.iter().map(|r| row_description(draw, r)).collect();
    let badges: Vec<String> = view
        .rows
        .iter()
        .map(|r| draw.i18n.tr(&group_key(r.group)))
        .collect();
    let rows: Vec<GridRow<'_>> = view
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| GridRow {
            id: &ids[i],
            label: &labels[i],
            badge: &badges[i],
            name: &names[i],
            value: &r.value,
        })
        .collect();
    let spec = GridListSpec {
        id: &wid(&["formats"]),
        label: &draw.i18n.tr("pipe.afterupload.formats"),
        rows: &rows,
        selected: Some(state.selected),
        height,
    };
    let out = grid_list(ui, draw.theme, &spec);
    // A click or key moves the selection; a double click copies the row it landed on
    out.selected.iter().for_each(|i| state.selected = *i);
    out.opened
}

/// A button answering its action.
fn render_action(ui: &mut Ui, draw: &Draw<'_>, action: &Action) -> Option<AfterUploadAnswer> {
    let response = button_ex(ui, draw.theme, &action.spec());
    response.clicked().then(|| action.answer.clone())
}

/// The small buttons under the list; they wrap onto the next line when the column is too narrow.
fn render_buttons(ui: &mut Ui, draw: &Draw<'_>, actions: &[Action]) -> Vec<Option<AfterUploadAnswer>> {
    // Rows of the buttons' own height, 6 px apart both ways
    ui.spacing_mut().interact_size.y = BUTTON_HEIGHT;
    ui.spacing_mut().item_spacing = Vec2::splat(BUTTON_GAP);
    ui.horizontal_wrapped(|ui| actions.iter().map(|a| render_action(ui, draw, a)).collect())
        .inner
}

/// The footer bar: Close at the right end.
fn render_foot(ui: &mut Ui, draw: &Draw<'_>, bar: Rect) -> Option<AfterUploadAnswer> {
    render_dlg_foot(ui, draw, bar, |row| {
        render_action(
            row,
            draw,
            &Action {
                id: wid(&["close"]),
                label: draw.i18n.tr("pipe.afterupload.close"),
                icon: None,
                primary: false,
                height: H_MD,
                enabled: true,
                answer: AfterUploadAnswer::Close,
            },
        )
    })
}

/// The left column: head, caption, the formats, the buttons and the footer with Close.
fn render_left(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterUploadView,
    state: &mut AfterUploadState,
    panes: &Panes,
) -> Vec<Option<AfterUploadAnswer>> {
    // Steps: the head, then the body blocks in their rectangles, then the footer
    let head = HeadSpec {
        icon: Icon::CircleCheck,
        tone: Tone::Success,
        title: &draw.i18n.tr("pipe.afterupload.heading"),
        subtitle: &view.result_text,
        mono: true,
        panel: true,
    };
    let bottom = render_dlg_head(ui, draw, panes.side, &head);
    let body = Rect::from_min_max(
        Pos2::new(panes.side.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(panes.side.right() - MARGIN, panes.foot.top() - BODY_BOTTOM),
    );
    let actions = get_actions(draw, view, state);
    let widths: Vec<f32> = actions.iter().map(|a| measure_button_ex(ui, &a.spec())).collect();
    let rows = get_rows(body, get_button_rows(&widths, body.width()));
    render_in(ui, rows.caption, "afterupload-caption", |ui| {
        render_caption(ui, draw)
    });
    let copied = render_in(ui, rows.list, "afterupload-list", |ui| {
        render_formats(ui, draw, view, state, rows.list.height())
    });
    let mut answers = render_in(ui, rows.buttons, "afterupload-buttons", |ui| {
        render_buttons(ui, draw, &actions)
    });
    answers.push(render_foot(ui, draw, panes.foot));
    // A double click copies its row
    answers.push(
        copied
            .and_then(|i| view.rows.get(i))
            .map(|r| AfterUploadAnswer::Copy(r.value.clone())),
    );
    answers
}

/// The right column: the picture, or the text that there is none.
fn render_right(ui: &mut Ui, draw: &Draw<'_>, view: &AfterUploadView, rect: Rect) {
    let empty = draw.i18n.tr("pipe.afterupload.no.preview");
    // The preview's own menu is not an answer of this window
    render_in(ui, rect, "afterupload-preview", |ui| {
        let _ = show_preview(ui, draw, view.preview.as_ref(), &empty);
    });
}

/// Draws the window and returns what the user did this frame.
pub fn show_after_upload(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterUploadView,
    state: &mut AfterUploadState,
) -> Option<AfterUploadAnswer> {
    // Keys answer first; otherwise the two columns are drawn and their answers joined
    let keys = key_answer(ui, view, state);
    let area = ui.max_rect();
    let panes = get_panes(area, get_side_width(area.width(), PREVIEW_COLUMN));
    let mut answers = vec![keys];
    answers.extend(render_left(ui, draw, view, state, &panes));
    render_divider(ui, draw, panes.divider);
    render_right(ui, draw, view, panes.preview);
    answers.into_iter().flatten().next()
}

/// The shell intent an answer stands for.
pub fn intent_of(view: &AfterUploadView, answer: &AfterUploadAnswer) -> Intent {
    // One request or shell intent per answer
    match answer {
        AfterUploadAnswer::Copy(text) => Intent::CopyText(text.clone()),
        AfterUploadAnswer::Action(action) => Intent::Run(
            Request::new("tasks.action", Origin::Ui).params(json!({ "action": action, "ids": [view.task] })),
        ),
        AfterUploadAnswer::CopyImage => Intent::Run(
            Request::new("clipboard.copy_image", Origin::Ui)
                .params(json!({ "filePath": view.file_path.clone().unwrap_or_default() })),
        ),
        AfterUploadAnswer::Close => Intent::CloseViewport(ViewportKind::AfterUpload),
    }
}

/// The task whose upload asks for the window: the newest finished one that has a URL and was not dismissed (every
/// dismissed upload stays dismissed, not only the last one).
fn pending(view: &ReadView, dismissed: &HashSet<u64>) -> Option<TaskRecord> {
    let state = view.get::<crate::state::TasksState>()?;
    state
        .queue
        .records
        .iter()
        .filter(|r| r.state == TaskState::Completed && r.result.show_window && r.result.url.is_some())
        .filter(|r| !dismissed.contains(&r.id.0))
        .max_by_key(|r| r.id.0)
        .cloned()
}

/// The window content registered for [`ViewportKind::AfterUpload`].
#[derive(Default)]
pub struct AfterUploadWindow {
    shown: Option<(AfterUploadView, AfterUploadState)>,
    /// The egui time in seconds at which the window started to show the current upload.
    opened_at: f64,
    dismissed: HashSet<u64>,
}

/// The view of an upload and the state of its list, the first row selected.
fn fresh_view(record: &TaskRecord) -> (AfterUploadView, AfterUploadState) {
    let view = view_of(record);
    let state = AfterUploadState::new(&view);
    (view, state)
}

impl AfterUploadWindow {
    /// Closes the window of an upload for good: it does not come back for this upload.
    fn close_for(&mut self, task: u64, ctx: &egui::Context, cx: &mut WindowCx<'_>) {
        self.dismissed.insert(task);
        cx.intents.push(Intent::CloseViewport(ViewportKind::AfterUpload));
        // The shell applies the intent in its next frame, and without input none would come
        sx_ui_kit::repaint::for_intent(ctx);
    }

    /// Starts the window on a new upload: a new list with its first row selected, and its minute from `now`.
    fn begin(&mut self, record: &TaskRecord, now: f64) {
        self.shown = Some(fresh_view(record));
        self.opened_at = now;
    }

    /// Closes the window a minute after it opened when the task asked for it, and asks for a frame at that moment, because
    /// without input no frame would come (Original: `_closeTimer`).
    fn close_when_due(&mut self, ctx: &egui::Context, cx: &mut WindowCx<'_>, now: f64) {
        // Nothing shown: nothing to close
        let Some((view, _)) = &self.shown else {
            // Nothing to do
            return;
        };
        // The task did not ask: the window stays until the user closes it
        if !view.auto_close {
            return;
        }
        let open_for = now - self.opened_at;
        // The minute is over: close, and do not come back for this upload
        if auto_close_due(view.auto_close, open_for) {
            // Closed: no wake-up is needed
            return self.close_for(view.task, ctx, cx);
        }
        // Not yet: wake up when it is
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(
            AFTER_UPLOAD_AUTO_CLOSE_SECS - open_for,
        ));
    }
}

impl WindowContent for AfterUploadWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Nothing pending: nothing to draw
        let Some(record) = pending(cx.view, &self.dismissed) else {
            return;
        };
        let now = ui.input(|input| input.time);
        // A new upload starts a new list with its first row selected, and its minute from now
        if self.shown.as_ref().is_none_or(|(v, _)| v.task != record.id.0) {
            self.begin(&record, now);
        }
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The view was just made above; this only guards the type
        let Some((view, state)) = self.shown.as_mut() else {
            // Nothing to draw
            return;
        };
        // The title bar names the file (S-PIPE-03)
        send_title(
            ui.ctx(),
            cx.i18n.tr_args(
                "pipe.afterupload.title",
                &[("name", MessageArg::Text(view.name.clone()))],
                None,
            ),
        );
        let answer = show_after_upload(ui, &draw, view, state)
            // The OS close button is Close
            .or_else(|| is_close_requested(ui).then_some(AfterUploadAnswer::Close));
        // Closing dismisses this upload so the window does not come back for it
        if answer == Some(AfterUploadAnswer::Close) {
            self.dismissed.insert(view.task);
        }
        answer.iter().for_each(|a| cx.intents.push(intent_of(view, a)));
        self.close_when_due(ui.ctx(), cx, now);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(pending(view, &self.dismissed).is_some())
    }
}
