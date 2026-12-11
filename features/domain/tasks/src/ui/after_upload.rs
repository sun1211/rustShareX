//! The after-upload window (S-PIPE-03): the formats of an upload's result with copy and open buttons and a preview.
//!
//! Original: `AfterUploadWindow` (`CreateFormats`, `CopySelectedFormat`, `UpdateActionStates`). Ported from: `$TS
//! packages/ui-dom/src/upload/after-upload-window.tsx` and `packages/core/src/services/upload-windows.ts`
//! (`afterUploadSession`). Decisions are in [`view_of`], the drawing is `show_after_upload`, and
//! [`AfterUploadWindow`] connects them to the shell: it opens for a finished upload whose result asks for the window.

use super::logic::file_uri;
use super::model::PreviewImage;
use super::render::{Draw, show_preview};
use super::upload_shell::send_title;
use crate::model::{TaskRecord, TaskState};
use crate::pipeline::is_image_file;
use egui::{Key, RichText, Ui};
use serde_json::json;
use std::collections::HashSet;
use sx_contracts::message::MessageArg;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tokens::{
    FORUM_IMAGE, FORUM_LINKED_IMAGE, HTML_IMAGE, HTML_LINKED_IMAGE, UploadInfoInput, UploadResult,
    WIKI_IMAGE, WIKI_LINKED_IMAGE, format_upload_info,
};
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, ListItem, button, list_box};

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

/// A button answering `answer`.
fn render_action(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    answer: AfterUploadAnswer,
) -> Option<AfterUploadAnswer> {
    let r = button(
        ui,
        theme,
        &wid(&[id]),
        label,
        ButtonVariant::Default,
        primary,
        enabled,
    );
    r.clicked().then_some(answer)
}

/// The room the column keeps under the list for the buttons (up to three lines when they wrap), Close and the gaps.
const FOOTER_RESERVE: f32 = 170.0;

/// The least height the list keeps, however small the window is.
const MIN_LIST_HEIGHT: f32 = 120.0;

/// The height of the list: what the column has left above its footer, so the buttons and Close stay inside the window
/// while the list scrolls.
fn get_list_height(available: f32) -> f32 {
    (available - FOOTER_RESERVE).max(MIN_LIST_HEIGHT)
}

/// The list of formats; a click selects, a double click copies. Returns the copied row, if any.
fn render_rows(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterUploadView,
    state: &mut AfterUploadState,
) -> Option<usize> {
    let labels: Vec<String> = view.rows.iter().map(|r| row_label(draw, r)).collect();
    // An id such as `custom-0` is two words of the widget id (`row-custom-0`)
    let ids: Vec<String> = view
        .rows
        .iter()
        .map(|r| wid(&std::iter::once("row").chain(r.id.split('-')).collect::<Vec<_>>()))
        .collect();
    let items: Vec<ListItem<'_>> = labels
        .iter()
        .zip(&ids)
        .map(|(label, id)| ListItem { id, label })
        .collect();
    // The list scrolls inside the room above the footer
    let shown = egui::ScrollArea::vertical()
        .max_height(get_list_height(ui.available_height()))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            list_box(
                ui,
                draw.theme,
                &wid(&["formats"]),
                &draw.i18n.tr("pipe.afterupload.formats"),
                &items,
                Some(state.selected),
            )
        });
    // A click or key moves the selection
    if let Some(i) = shown.inner {
        state.selected = i;
    }
    // A double click inside the visible list copies the selected row
    let double = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary))
        && ui.rect_contains_pointer(shown.inner_rect);
    double.then_some(state.selected)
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

/// The button row under the list.
fn render_buttons(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterUploadView,
    state: &AfterUploadState,
) -> Vec<Option<AfterUploadAnswer>> {
    let t = |key: &str| draw.i18n.tr(key);
    let selected = view.rows.get(state.selected).map(|r| r.value.clone());
    ui.horizontal_wrapped(|ui| {
        vec![
            render_action(
                ui,
                draw.theme,
                "copy-image",
                &t("pipe.afterupload.copy.image"),
                false,
                view.can_copy_image,
                AfterUploadAnswer::CopyImage,
            ),
            render_action(
                ui,
                draw.theme,
                "copy",
                &t("pipe.afterupload.copy"),
                true,
                selected.is_some(),
                AfterUploadAnswer::Copy(selected.clone().unwrap_or_default()),
            ),
            render_action(
                ui,
                draw.theme,
                "open-link",
                &t("pipe.afterupload.open.link"),
                false,
                view.can_open_link,
                AfterUploadAnswer::Action("open-url"),
            ),
            render_action(
                ui,
                draw.theme,
                "open-file",
                &t("pipe.afterupload.open.file"),
                false,
                view.can_open_file,
                AfterUploadAnswer::Action("open-file"),
            ),
            render_action(
                ui,
                draw.theme,
                "open-folder",
                &t("pipe.afterupload.open.folder"),
                false,
                view.can_open_folder,
                AfterUploadAnswer::Action("open-folder"),
            ),
        ]
    })
    .inner
}

/// The left column: heading, the formats, the buttons and Close.
fn render_left(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterUploadView,
    state: &mut AfterUploadState,
) -> Vec<Option<AfterUploadAnswer>> {
    // The left column shows the heading, the result text, the format list and the buttons
    let p = draw.theme.palette();
    ui.label(
        RichText::new(draw.i18n.tr("pipe.afterupload.heading"))
            .strong()
            .size(16.0)
            .color(p.text),
    );
    ui.label(
        RichText::new(&view.result_text)
            .monospace()
            .color(p.text_secondary),
    );
    ui.add_space(8.0);
    ui.label(RichText::new(draw.i18n.tr("pipe.afterupload.formats")).color(p.text_secondary));
    let double = render_rows(ui, draw, view, state);
    let mut answers = render_buttons(ui, draw, view, state);
    ui.add_space(8.0);
    answers.push(render_action(
        ui,
        draw.theme,
        "close",
        &draw.i18n.tr("pipe.afterupload.close"),
        false,
        true,
        AfterUploadAnswer::Close,
    ));
    answers.push(
        double
            .and_then(|i| view.rows.get(i))
            .map(|r| AfterUploadAnswer::Copy(r.value.clone())),
    );
    answers
}

/// The right column: the picture, or the text that there is none.
fn render_right(ui: &mut Ui, draw: &Draw<'_>, view: &AfterUploadView) {
    let empty = draw.i18n.tr("pipe.afterupload.no.preview");
    // The preview's own menu is not an answer of this window
    let _ = show_preview(ui, draw, view.preview.as_ref(), &empty);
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
    let left_width = (ui.available_width() - 316.0).max(240.0);
    let mut answers = vec![keys];
    ui.horizontal_top(|ui| {
        answers.extend(
            ui.vertical(|ui| {
                ui.set_width(left_width);
                render_left(ui, draw, view, state)
            })
            .inner,
        );
        ui.vertical(|ui| {
            ui.set_width(300.0);
            render_right(ui, draw, view);
        });
    });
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
    dismissed: HashSet<u64>,
}

/// The view of an upload and the state of its list, the first row selected.
fn fresh_view(record: &TaskRecord) -> (AfterUploadView, AfterUploadState) {
    let view = view_of(record);
    let state = AfterUploadState::new(&view);
    (view, state)
}

impl WindowContent for AfterUploadWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Nothing pending: nothing to draw
        let Some(record) = pending(cx.view, &self.dismissed) else {
            return;
        };
        // A new upload starts a new list with its first row selected
        if self.shown.as_ref().is_none_or(|(v, _)| v.task != record.id.0) {
            self.shown = Some(fresh_view(&record));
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
        let answer = show_after_upload(ui, &draw, view, state);
        // Closing dismisses this upload so the window does not come back for it
        if answer == Some(AfterUploadAnswer::Close) {
            self.dismissed.insert(view.task);
        }
        answer.iter().for_each(|a| cx.intents.push(intent_of(view, a)));
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(pending(view, &self.dismissed).is_some())
    }
}
