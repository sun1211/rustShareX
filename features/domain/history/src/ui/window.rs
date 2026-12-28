//! Connects the history drawing to the shell: re-asks the store when the filters or the stored rows change, and turns
//! every answer of the user into a command.
//!
//! Original: `HistoryForm`, `ImageHistoryForm`. Ported from: `$TS packages/ui-dom/src/history/history-window.tsx`,
//! `image-history-window.tsx`, `use-history-actions.tsx`.

use super::logic::{
    Action, EditDraft, Filters, ImageOpen, ImageSettings, ImportDraft, Selection, action_for_key,
    actions_for, copy_text, default_open, image_open, import_status, is_favorite, is_picture, launch_of,
    name_of, size_text, suggestion_pool, window_title,
};
use super::overlays::{
    EditAnswer, ImportEvent, SettingsOutcome, render_edit_item, render_import, render_open_prompt,
    render_settings,
};
use super::render::{
    ConfirmAnswer, Draw, ListEvents, PreviewSpec, PromptAnswer, SIDE_WIDTH, SideOutcome, SidePane, TileLook,
    ToolbarEvent, ToolbarState, get_heading, menu_labels, render_delete_prompt, render_list,
    render_placeholder, render_root_id, render_side, render_stats, render_text_prompt, render_tiles,
    render_toolbar,
};
use crate::commands::query::QueryParams;
use crate::model::{ImagePaging, RowDto};
use crate::state::{HistoryState, Preview, ThumbStatus};
use egui::{Key, Pos2, Rect, Ui, UiBuilder, Vec2, ViewportCommand};
use serde_json::json;
use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_history_format::image_history_visible_count;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

/// The prompt that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Prompt {
    /// Edit the tag of one row.
    Tag(i64),
    /// Rename the file of one row.
    Rename(i64),
    /// Delete these rows, and their files when `files`.
    Delete { ids: Vec<i64>, files: bool },
    /// Ask before opening this file (the image window, for a file it cannot show).
    Open { id: i64, path: String },
}

/// What the store holds for the window this frame.
struct Snapshot {
    rows: Vec<RowDto>,
    total: usize,
    loading: bool,
    changes: u64,
    statistics: Option<String>,
    /// How the last mutation ended: whether it failed and how many rows it touched.
    failed: bool,
    touched: usize,
    /// The answers of the import overlay's folder picker.
    browse_seq: u64,
    browsed: Option<String>,
    /// The name of the last mutation.
    op: Option<String>,
    /// Which thumbnail sources were checked, by file path.
    thumbs: BTreeMap<String, ThumbStatus>,
    /// The picture of the preview card, once it was made.
    preview: Option<Preview>,
}

/// The picture of the preview card on the graphics card.
struct PreviewTexture {
    made_from: Arc<sx_raster::RgbaImage>,
    texture: egui::TextureHandle,
}

/// The picture of the preview card: what was asked for and what is shown.
#[derive(Default)]
struct PreviewCard {
    /// The file the picture was asked for, and the stored rows' change counter at that moment.
    asked: Option<(String, u64)>,
    /// The picture shown now.
    texture: Option<PreviewTexture>,
}

impl PreviewCard {
    /// Asks for the picture of a file and remembers that it did.
    fn ask(&mut self, wanted: (String, u64), cx: &mut WindowCx<'_>) {
        cx.intents
            .push(run("history.preview", json!({ "path": wanted.0 })));
        self.asked = Some(wanted);
    }

    /// Asks for the picture of `path` when the card does not wait for it already, and gives a new answer to the graphics card.
    fn follow(&mut self, ctx: &egui::Context, path: &str, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // A stored change can mean a changed file, so it is read again then
        let wanted = (path.to_owned(), snap.changes);
        // Each file is asked for once
        if self.asked.as_ref() != Some(&wanted) {
            self.ask(wanted, cx);
        }
        let made = snap.preview.as_ref().filter(|p| p.path == path);
        // Nothing yet, or no picture in the file
        let Some(picture) = made.and_then(|p| p.picture.as_ref()) else {
            self.texture = None;
            return;
        };
        // The same picture keeps its texture
        if self
            .texture
            .as_ref()
            .is_some_and(|t| Arc::ptr_eq(&t.made_from, picture))
        {
            // It is on the graphics card already
            return;
        }
        let size = [picture.width() as usize, picture.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, picture.data());
        self.texture = Some(PreviewTexture {
            made_from: Arc::clone(picture),
            texture: ctx.load_texture("hist-preview", pixels, egui::TextureOptions::LINEAR),
        });
    }
}

/// What the body of the window draws this frame.
struct Pane<'a> {
    rows: &'a [RowDto],
    selection: &'a Selection,
    preview: &'a PreviewSpec<'a>,
    /// Rows are left that the next batch would load.
    more_rows: bool,
    /// Whether a row's file is missing (`None` while it is still being checked).
    missing: &'a dyn Fn(&RowDto) -> Option<bool>,
}

/// The tiles of the image window: they have the whole area (the Electron window has no preview column).
fn render_grid_pane(
    ui: &mut Ui,
    draw: &Draw<'_>,
    pane: &Pane<'_>,
    s: &ImageSettings,
    menu: &dyn Fn(usize) -> Vec<super::render::MenuLabel>,
) -> (ListEvents, SideOutcome) {
    let look = TileLook {
        size: egui::vec2(s.width as f32, s.height as f32),
        header: &s.header,
        watch_end: s.autoload && pane.more_rows,
        missing: pane.missing,
    };
    let events = render_tiles(ui, draw, pane.rows, pane.selection, menu, &look);
    // No side column, so nothing was asked of it
    (events, SideOutcome::default())
}

/// Splits the body area of the history window: the table on the left, the 300 px side column on the right.
fn get_panes(area: Rect) -> (Rect, Rect) {
    let side = Rect::from_min_max(Pos2::new(area.right() - SIDE_WIDTH, area.top()), area.max);
    let table = Rect::from_min_max(area.min, Pos2::new(side.left(), area.bottom()));
    (table, side)
}

/// The table of rows and the side column beside it (the filter panel, when open, and the preview).
fn render_list_pane(
    ui: &mut Ui,
    draw: &Draw<'_>,
    pane: &Pane<'_>,
    advanced: Option<(&mut Filters, &[RowDto])>,
    menu: &dyn Fn(usize) -> Vec<super::render::MenuLabel>,
) -> (ListEvents, SideOutcome) {
    // The table leaves room for the side column on its right
    let (table, side) = get_panes(ui.available_rect_before_wrap());
    let events = ui
        .scope_builder(UiBuilder::new().id_salt("hist-table").max_rect(table), |ui| {
            render_list(ui, draw, pane.rows, pane.selection, menu)
        })
        .inner;
    // The side column holds the preview and the filter panel
    let outcome = render_side(
        ui,
        draw,
        side,
        SidePane {
            preview: pane.preview,
            advanced,
        },
    );
    (events, outcome)
}

/// Sends the window title only when the OS window does not show it yet: every viewport command asks egui for another
/// frame, so a title sent on every frame would keep the window from ever going idle.
fn send_title(ctx: &egui::Context, title: String) {
    // The title the OS window had when this pass began (also right after a window was reopened)
    let shown = ctx.input(|i| i.viewport().title.clone());
    // A window that already shows the title needs no command
    if shown.as_deref() == Some(title.as_str()) {
        return;
    }
    ctx.send_viewport_cmd(ViewportCommand::Title(title));
}

/// A shortcut that was pressed this frame.
struct Shortcut {
    /// The action it stands for.
    action: Action,
    /// Enter alone (the default open, not the action the table lists for it).
    plain_enter: bool,
}

/// The first key event of this frame that is one of the item shortcuts. A copy that the OS turned into `Event::Copy`
/// counts as Ctrl+C; modifiers come from the event, which a control-channel key carries.
#[allow(clippy::wildcard_enum_match_arm)] // only key presses and the OS copy can be shortcuts; egui's other events are ignored
fn pressed_shortcut(ui: &Ui) -> Option<Shortcut> {
    ui.input(|i| {
        i.events.iter().find_map(|e| {
            // Only a key going down, or the OS copy, can be a shortcut
            let (key, m) = match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => (*key, *modifiers),
                egui::Event::Copy => (Key::C, egui::Modifiers::COMMAND),
                // Any other event is no shortcut
                _ => return None,
            };
            let ctrl = m.command || m.ctrl;
            action_for_key(key, ctrl, m.shift, m.alt).map(|action| Shortcut {
                action,
                plain_enter: key == Key::Enter && !ctrl && !m.shift && !m.alt,
            })
        })
    })
}

/// Queues several intents in order.
fn push_all<const N: usize>(cx: &mut WindowCx<'_>, intents: [Intent; N]) {
    // Oldest first, as the window asked for them
    for intent in intents {
        cx.intents.push(intent);
    }
}

/// A request to the kernel.
fn run(cmd: &str, params: serde_json::Value) -> Intent {
    Intent::Run(Request::new(cmd, Origin::Ui).params(params))
}

/// The loading settings that start the batches again when they change: images only, hide missing, batch size, auto-load.
type PagingKey = (bool, bool, usize, bool);

/// What the last query was asked with: the filters, the stored rows' change counter, the batches and the loading settings.
type Asked = (Filters, u64, usize, Option<PagingKey>);

/// The shared behaviour of the two windows.
struct Core {
    image: bool,
    filters: Filters,
    selection: Selection,
    advanced: bool,
    stats: bool,
    settings: bool,
    restored: bool,
    prompt: Option<Prompt>,
    input: String,
    asked: Option<Asked>,
    /// Batches of tiles loaded so far (the image window).
    pages: usize,
    /// The filters and loading settings the batches started from: a change starts again at one batch.
    paging_base: Option<(Filters, Option<PagingKey>)>,
    /// Files whose thumbnail source was asked for already.
    thumbs_asked: HashSet<String>,
    /// The picture of the preview card.
    preview: PreviewCard,
    seen_seq: Cell<u64>,
    was_closed: Cell<bool>,
    /// The window was closed (or asked to close): its content starts again when it opens.
    fresh: Cell<bool>,
    /// How many times the content started again; it salts the body's ids so the scroll position starts at the top too.
    lives: u64,
    /// The import overlay, while open.
    import: Option<ImportDraft>,
    /// The edit-item overlay, while open.
    edit: Option<EditDraft>,
}

impl Core {
    fn new(image: bool) -> Self {
        Self {
            image,
            filters: Filters::default(),
            selection: Selection::default(),
            advanced: false,
            stats: false,
            settings: false,
            restored: false,
            prompt: None,
            input: String::new(),
            asked: None,
            pages: 1,
            paging_base: None,
            thumbs_asked: HashSet::new(),
            preview: PreviewCard::default(),
            seen_seq: Cell::new(0),
            was_closed: Cell::new(true),
            fresh: Cell::new(false),
            lives: 0,
            import: None,
            edit: None,
        }
    }

    /// Starts the content again, as a window opened new: no search, no panels, no selection (a remembered search returns).
    fn start_fresh(&mut self) {
        // Every input and panel goes back to its first state
        self.filters = Filters::default();
        self.selection = Selection::default();
        // A new life gets new ids, so the list and the grid forget how far they were scrolled
        self.lives += 1;
        self.advanced = false;
        self.stats = false;
        self.settings = false;
        self.restored = false;
        self.prompt = None;
        self.input.clear();
        self.import = None;
        self.edit = None;
        self.asked = None;
        self.preview = PreviewCard::default();
    }

    /// The store's wish for this window: each open or close request is followed once.
    fn wish(&self, view: &ReadView) -> Option<bool> {
        let state = view.get::<HistoryState>()?;
        // Each window follows its own wish
        let (open, seq) = if self.image {
            (state.image_open, state.image_seq)
        } else {
            (state.history_open, state.history_seq)
        };
        // A request already followed leaves the window to the user
        if seq == self.seen_seq.get() {
            return None;
        }
        self.seen_seq.set(seq);
        self.was_closed.set(!open);
        // A closed window forgets what it showed; the next one starts again
        if !open {
            self.fresh.set(true);
        }
        Some(open)
    }

    /// The rows and counters of the store.
    fn snapshot(view: &ReadView) -> Snapshot {
        let state = view.get::<HistoryState>();
        Snapshot {
            rows: state.as_ref().map(|s| s.rows.clone()).unwrap_or_default(),
            total: state.as_ref().map_or(0, |s| s.total),
            loading: state.as_ref().is_some_and(|s| s.loading),
            changes: state.as_ref().map_or(0, |s| s.changes),
            failed: state.as_ref().is_some_and(|s| s.last_failed),
            touched: state.as_ref().map_or(0, |s| s.last_count),
            browse_seq: state.as_ref().map_or(0, |s| s.browse_seq),
            browsed: state.as_ref().and_then(|s| s.browsed_folder.clone()),
            op: state.as_ref().and_then(|s| s.last_op.clone()),
            thumbs: state.as_ref().map(|s| s.thumbnails.clone()).unwrap_or_default(),
            preview: state.as_ref().and_then(|s| s.preview.clone()),
            statistics: state.and_then(|s| s.statistics.clone()),
        }
    }

    /// The image window's settings from the shared settings view (the original's defaults until it loads).
    fn image_settings(view: &ReadView) -> ImageSettings {
        let group = view
            .get::<AppConfigView>()
            .map_or(serde_json::Value::Null, |c| c.image_history_settings.clone());
        ImageSettings::from_value(&group)
    }

    /// Asks the store again when the inputs or the stored rows changed since the last ask.
    fn refresh(&mut self, snap: &Snapshot, settings: Option<&ImageSettings>, cx: &mut WindowCx<'_>) {
        // A new filter or a changed loading setting starts again at one batch
        let paging_key = settings.map(|s| (s.image_only, s.hide_missing, s.batch as usize, s.autoload));
        let base = (self.filters.clone(), paging_key);
        // Changed inputs reset the batches
        if self.paging_base.as_ref() != Some(&base) {
            self.pages = 1;
            self.paging_base = Some(base);
        }
        let key = (self.filters.clone(), snap.changes, self.pages, paging_key);
        // A window that was closed starts from a fresh query
        if self.was_closed.replace(false) {
            self.asked = None;
        }
        // Nothing changed, nothing to ask
        if self.asked.as_ref() == Some(&key) {
            return;
        }
        let image = settings.map(|s| ImagePaging {
            image_only: s.image_only,
            hide_missing: s.hide_missing,
            batch_size: s.batch as usize,
            pages: self.pages,
        });
        let params = QueryParams {
            filter: self.filters.params(),
            image,
        };
        cx.intents.push(run("history.query", json!(params)));
        self.asked = Some(key);
    }

    /// Asks for the thumbnail source status of every shown file not asked about yet.
    fn check_thumbnails(&mut self, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // One check per file path; the store keeps the answer
        for row in rows.iter().filter(|r| !r.item.file_path.is_empty()) {
            // A path asked once is not asked again
            if self.thumbs_asked.insert(row.item.file_path.clone()) {
                cx.intents
                    .push(run("history.thumbnail", json!({ "path": row.item.file_path })));
            }
        }
    }

    /// The next batch is due near the end of the grid, once the rows of the current batches have arrived.
    fn load_more(&mut self, snap: &Snapshot, settings: &ImageSettings) {
        let expected = image_history_visible_count(snap.total, settings.batch as usize, self.pages);
        // Only when auto-load is on, rows are left and the current batches are all in
        if settings.autoload && snap.rows.len() == expected && snap.rows.len() < snap.total && !snap.loading {
            self.pages += 1;
        }
    }

    /// Does what the user did in the list this frame.
    fn apply_events(&mut self, events: ListEvents, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // A right-click moves the selection onto its row unless the row is selected already
        if let Some(i) = events.secondary.filter(|i| !self.selection.items.contains(i)) {
            self.selection.select_only(i);
        }
        // A click follows the modifiers it carried
        if let Some((i, ctrl, shift)) = events.clicked {
            self.selection.click(i, ctrl, shift, false);
        }
        // A double click opens the item's URL, else its file
        if let Some(i) = events.opened {
            self.selection.select_only(i);
            self.double_click(rows, cx);
        }
        // A picked menu entry acts on the selection
        if let Some(action) = events.menu {
            self.perform(action, rows, cx);
        }
    }

    /// The double click and Enter (`TryOpen`): the shortened URL, else the URL, else the file.
    fn double_click(&mut self, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // A double click acts on the selected row
        let selected = self.selected(rows);
        // Nothing selected: nothing to open
        let Some(row) = selected.first() else {
            // No row, no action
            return;
        };
        // The image window opens by the file kind: picture in the viewer, text and video at once, others after a question
        if self.image {
            self.open_by_kind(row, rows, cx);
            return;
        }
        // A row with nothing to open does nothing
        if let Some(action) = default_open(row) {
            self.perform(action, rows, cx);
        }
    }

    /// The image window's open (`OpenSelectedItem`): by the extension of the row's file.
    fn open_by_kind(&mut self, row: &RowDto, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // A row without a file has nothing to open
        let Some(kind) = image_open(row) else {
            // No file, no action
            return;
        };
        // A picture goes to the viewer, text and video open in their app, anything else asks first
        match kind {
            ImageOpen::Viewer => self.perform(Action::OpenImage, rows, cx),
            ImageOpen::Open => self.perform(Action::OpenFile, rows, cx),
            ImageOpen::Ask => {
                self.prompt = Some(Prompt::Open {
                    id: row.id,
                    path: row.item.file_path.clone(),
                });
            }
        }
    }

    /// The selected rows.
    fn selected<'r>(&self, rows: &'r [RowDto]) -> Vec<&'r RowDto> {
        self.selection.items.iter().filter_map(|i| rows.get(*i)).collect()
    }

    /// Performs `action` on the selection.
    #[allow(clippy::wildcard_enum_match_arm)] // the handled actions are listed above; the others were dealt with before the match
    fn perform(&mut self, action: Action, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        let selected = self.selected(rows);
        let ids = self.selection.ids(rows);
        // No selected row: nothing to do
        let Some(first) = selected.first() else {
            // An action needs a row
            return;
        };
        // An open action launches; a copy action fills the clipboard; the rest changes the rows
        if let Some((kind, target)) = launch_of(action, first) {
            cx.intents
                .push(run("history.launch", json!({ "kind": kind, "target": target })));
            // The row keeps its own state while the action is built
            return;
        }
        // A copy action puts text on the clipboard
        if let Some(text) = copy_text(action, &selected) {
            cx.intents.push(Intent::CopyText(text));
            // Copying ends the action
            return;
        }
        let paths: Vec<&str> = selected
            .iter()
            .map(|r| r.item.file_path.as_str())
            .filter(|p| !p.is_empty())
            .collect();
        let file = first.item.file_path.clone();
        // Each remaining action opens, edits, tags or deletes
        match action {
            Action::ToggleFavorite => cx
                .intents
                .push(run("history.toggle_favorite", json!({ "ids": ids }))),
            Action::EditTag => self.prompt = Some(Prompt::Tag(first.id)),
            Action::Rename => {
                self.input = name_of(first);
                self.prompt = Some(Prompt::Rename(first.id));
            }
            Action::Delete => self.prompt = Some(Prompt::Delete { ids, files: false }),
            Action::DeleteFile => self.prompt = Some(Prompt::Delete { ids, files: true }),
            Action::EditItem => self.edit = Some(EditDraft::of(first)),
            // The files and the content of a text file go to the clipboard through the feature
            Action::CopyFile => cx
                .intents
                .push(run("history.copy", json!({ "kind": "file", "paths": paths }))),
            Action::CopyText => cx
                .intents
                .push(run("history.copy", json!({ "kind": "text", "paths": paths }))),
            Action::CopyImage => cx
                .intents
                .push(run("clipboard.copy_image", json!({ "filePath": file }))),
            // The tools take the row's file
            Action::OpenImage | Action::ShowImagePreview => {
                cx.intents.push(run("viewer.open", json!({ "file": file })))
            }
            Action::EditImage => cx.intents.push(run("editor.open", json!({ "file": file }))),
            Action::Pin => cx.intents.push(run("pin.from_file", json!({ "file": file }))),
            Action::Upload => cx.intents.push(run("tasks.job_file", json!({ "file": file }))),
            Action::AnalyzeImage => cx
                .intents
                .push(run("tools_image.analyze.start", json!({ "file": file }))),
            // The trimmers open their window, then load the row's file
            Action::TrimVideo => push_all(
                cx,
                [
                    run("video_trimmer.open_window", json!({})),
                    run("video_trimmer.open", json!({ "path": file })),
                ],
            ),
            Action::TrimGif => push_all(
                cx,
                [
                    run("gif_tools.open_window", json!({})),
                    run("gif_tools.open", json!({ "path": file })),
                ],
            ),
            // The other actions were handled above
            _ => {}
        }
        // A tag prompt starts from the row's current value
        if matches!(self.prompt, Some(Prompt::Tag(_))) {
            self.input = first
                .item
                .tags
                .iter()
                .find(|(k, _)| k.as_str() != "Favorite")
                .map(|(k, _)| k.clone())
                .unwrap_or_default();
        }
    }

    /// Whether a box, an overlay or a prompt owns the keys.
    fn is_typing(&self, ui: &Ui) -> bool {
        self.prompt.is_some()
            || self.edit.is_some()
            || self.import.is_some()
            || self.settings
            || self.stats
            || ui.ctx().egui_wants_keyboard_input()
    }

    /// Arrow keys move the selection: up and down by a row, left and right too in the image grid.
    fn move_selection(&mut self, ui: &Ui, len: usize) {
        let pressed = |key: Key| isize::from(ui.input(|i| i.key_pressed(key)));
        // Left and right only count in the grid
        let sideways = isize::from(self.image) * (pressed(Key::ArrowRight) - pressed(Key::ArrowLeft));
        let delta = pressed(Key::ArrowDown) - pressed(Key::ArrowUp) + sideways;
        // No arrow, no move
        if delta != 0 {
            self.selection.step(delta, len);
        }
    }

    /// Keys of the window: arrows move the selection, the item shortcuts act on it.
    fn handle_keys(&mut self, ui: &Ui, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // Typing in a box and the open overlays and prompts own the keys
        if self.is_typing(ui) {
            // Nothing for the window to do
            return;
        }
        self.move_selection(ui, rows.len());
        // A mapped key runs its action once
        if let Some(pressed) = pressed_shortcut(ui) {
            self.run_shortcut(pressed, rows, cx);
        }
        // F5 asks the store again
        if ui.input(|i| i.key_pressed(Key::F5)) {
            self.asked = None;
        }
    }

    /// Runs the action of a shortcut; plain Enter is the default open, which acts like a double click.
    fn run_shortcut(&mut self, pressed: Shortcut, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // Enter without modifiers opens the way a double click does
        if pressed.plain_enter {
            self.double_click(rows, cx);
        } else {
            self.perform(pressed.action, rows, cx);
        }
    }

    /// Draws the prompt that is open and answers it.
    fn show_prompt(&mut self, ui: &mut Ui, draw: &Draw<'_>, cx: &mut WindowCx<'_>) {
        // No prompt open: nothing to draw
        let Some(prompt) = self.prompt.clone() else {
            // Nothing to show
            return;
        };
        // Each prompt kind draws its own dialog
        match prompt {
            Prompt::Tag(id) => self.show_text_prompt(ui, draw, id, false, cx),
            Prompt::Rename(id) => self.show_text_prompt(ui, draw, id, true, cx),
            Prompt::Delete { ids, files } => self.show_delete_prompt(ui, draw, &ids, files, cx),
            Prompt::Open { path, .. } => self.show_open_prompt(ui, draw, &path, cx),
        }
    }

    /// The tag prompt or the rename prompt of the row `id`.
    fn show_text_prompt(
        &mut self,
        ui: &mut Ui,
        draw: &Draw<'_>,
        id: i64,
        rename: bool,
        cx: &mut WindowCx<'_>,
    ) {
        let answer = render_text_prompt(ui, draw, rename, &mut self.input);
        // A rename sends the new name, a tag the new tag
        let request = move |text: String| {
            // A rename and a tag go to different commands
            if rename {
                run("history.rename_file", json!({ "id": id, "new_name": text }))
            } else {
                run("history.set_tag", json!({ "id": id, "tag": text }))
            }
        };
        self.finish_text(answer, request, cx);
    }

    /// The prompt that confirms deleting `ids`.
    fn show_delete_prompt(
        &mut self,
        ui: &mut Ui,
        draw: &Draw<'_>,
        ids: &[i64],
        files: bool,
        cx: &mut WindowCx<'_>,
    ) {
        let answer = render_delete_prompt(ui, draw, ids.len(), files);
        self.finish_delete(answer, ids, files, cx);
    }

    /// The "Open file?" question of the image window: Open launches the file.
    fn show_open_prompt(&mut self, ui: &mut Ui, draw: &Draw<'_>, path: &str, cx: &mut WindowCx<'_>) {
        let answer = render_open_prompt(ui, draw, path);
        // No answer yet: the question stays
        let Some(answer) = answer else {
            // Keep the question until it is answered
            return;
        };
        self.prompt = None;
        // Cancel only closes; Open launches the file
        if answer == ConfirmAnswer::Confirm {
            cx.intents
                .push(run("history.launch", json!({ "kind": "path", "target": path })));
        }
    }

    /// Closes a text prompt and sends its text when it was saved.
    fn finish_text(
        &mut self,
        answer: Option<PromptAnswer>,
        request: impl FnOnce(String) -> Intent,
        cx: &mut WindowCx<'_>,
    ) {
        // No answer yet: the prompt stays open
        let Some(answer) = answer else {
            // Keep the prompt until it is answered
            return;
        };
        self.prompt = None;
        // Cancel only closes
        if let PromptAnswer::Save(text) = answer {
            cx.intents.push(request(text));
        }
    }

    /// Closes the delete prompt and deletes when it was confirmed.
    fn finish_delete(
        &mut self,
        answer: Option<ConfirmAnswer>,
        ids: &[i64],
        files: bool,
        cx: &mut WindowCx<'_>,
    ) {
        // No answer yet: the prompt stays open
        let Some(answer) = answer else {
            // Keep the prompt until it is answered
            return;
        };
        self.prompt = None;
        // Cancel keeps the rows
        if answer == ConfirmAnswer::Confirm {
            let cmd = if files {
                "history.delete_with_files"
            } else {
                "history.delete"
            };
            // Deleting with the files uses its own command
            let params = if files {
                json!({ "ids": ids, "request_deletion_urls": false })
            } else {
                json!({ "ids": ids })
            };
            cx.intents.push(run(cmd, params));
            self.selection.items.clear();
        }
    }

    /// The remembered search text and switch of this window, from the shared settings view.
    fn remembered(&self, view: &ReadView) -> Option<(bool, String, bool)> {
        let cfg = view.get::<AppConfigView>()?;
        // Each window keeps its own switch and text; only the history window keeps favourites
        Some(if self.image {
            (
                cfg.image_history_remember_search,
                cfg.image_history_search_text.clone(),
                false,
            )
        } else {
            (
                cfg.history_remember_search,
                cfg.history_search_text.clone(),
                cfg.history_favorites,
            )
        })
    }

    /// The first frame takes the remembered search text back.
    fn restore(&mut self, view: &ReadView) {
        // Only the first frame restores
        if std::mem::replace(&mut self.restored, true) {
            return;
        }
        // A remembered search comes back with its text and favourites switch
        if let Some((true, text, favorites)) = self.remembered(view) {
            self.filters.search = text;
            self.filters.favorites = favorites;
        }
    }

    /// The settings key of this window's group.
    fn group(&self) -> &'static str {
        // The image window and the list window keep their settings under different groups
        if self.image {
            "ImageHistorySettings"
        } else {
            "HistorySettings"
        }
    }

    /// Writes one value of this window's settings group.
    fn write_setting(&self, key: &str, value: serde_json::Value, cx: &mut WindowCx<'_>) {
        cx.intents.push(run(
            "settings.set",
            json!({ "section": "application", "path": format!("{}.{key}", self.group()), "value": value }),
        ));
    }

    /// Stores the search text and favourites while the switch is on.
    fn remember_inputs(&self, cx: &mut WindowCx<'_>) {
        // Nothing is stored while the switch is off
        if !self.remembered(cx.view).is_some_and(|(on, ..)| on) {
            return;
        }
        self.write_setting("SearchText", json!(self.filters.search), cx);
        // The image window has no favourites switch
        if !self.image {
            self.write_setting("Favorites", json!(self.filters.favorites), cx);
        }
    }

    /// Draws the whole window.
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // A window that was closed shows no trace of what it showed before
        if self.fresh.replace(false) {
            self.start_fresh();
        }
        // The window asks for its rows, draws the chrome and then the body
        self.restore(cx.view);
        let snap = Self::snapshot(cx.view);
        let settings = self.image.then(|| Self::image_settings(cx.view));
        self.refresh(&snap, settings.as_ref(), cx);
        self.selection.retain_below(snap.rows.len());
        self.handle_keys(ui, &snap.rows, cx);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            image: self.image,
        };
        // The count lives in the OS window title and in the root's accessible name; the window draws no heading of its own
        let heading = get_heading(&draw, snap.total);
        render_root_id(ui, self.image, &heading);
        send_title(ui.ctx(), window_title(&cx.i18n.tr("app.name"), &heading));
        // The parts sit flush against each other: each one has its own paddings
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        self.show_toolbar(ui, &draw, &snap, cx);
        // The body's ids carry the life of the window, so a reopened window shows its rows from the top
        ui.push_id(self.lives, |ui| {
            self.show_body(ui, &draw, &snap, settings.as_ref(), cx)
        });
        self.show_overlays(ui, &draw, &snap, cx);
    }

    /// The toolbar band: the search box and the buttons.
    fn show_toolbar(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // The suggestions are filtered from the names and tag values of the rows on screen
        let options = suggestion_pool(&snap.rows);
        let state = ToolbarState {
            search: &mut self.filters.search,
            options: &options,
            advanced: self.advanced,
            favorites: self.filters.favorites,
        };
        let outcome = render_toolbar(ui, draw, state);
        // A changed search text is stored while the switch is on
        if outcome.search_changed {
            self.remember_inputs(cx);
        }
        self.apply_toolbar(outcome.event, cx);
    }

    /// Follows a toolbar press.
    fn apply_toolbar(&mut self, event: Option<ToolbarEvent>, cx: &mut WindowCx<'_>) {
        // Each toolbar button toggles its panel or opens an overlay
        match event {
            Some(ToolbarEvent::Advanced) => self.advanced = !self.advanced,
            Some(ToolbarEvent::Favorites) => {
                self.filters.favorites = !self.filters.favorites;
                self.remember_inputs(cx);
            }
            Some(ToolbarEvent::Settings) => self.settings = true,
            Some(ToolbarEvent::Import) => {
                // The overlay starts from the window's own "images only" setting
                let only_images = self.image && Self::image_settings(cx.view).image_only;
                let seen = cx.view.get::<HistoryState>().map_or(0, |s| s.browse_seq);
                self.import = Some(ImportDraft::new(only_images, seen));
            }
            Some(ToolbarEvent::Statistics) => {
                self.stats = true;
                cx.intents.push(run("history.statistics", json!({})));
            }
            None => {}
        }
    }

    /// The list (or grid) and the preview.
    fn show_body(
        &mut self,
        ui: &mut Ui,
        draw: &Draw<'_>,
        snap: &Snapshot,
        settings: Option<&ImageSettings>,
        cx: &mut WindowCx<'_>,
    ) {
        // An empty or loading list shows its text instead
        if snap.rows.is_empty() {
            self.show_placeholder(ui, draw, snap);
        } else {
            self.show_rows(ui, draw, snap, settings, cx);
        }
    }

    /// The rows with their menu and the preview of the selection.
    fn show_rows(
        &mut self,
        ui: &mut Ui,
        draw: &Draw<'_>,
        snap: &Snapshot,
        settings: Option<&ImageSettings>,
        cx: &mut WindowCx<'_>,
    ) {
        self.check_thumbnails(&snap.rows, cx);
        // The menu shows the actions the clicked rows allow
        // The rows and the preview share one horizontal block
        let selected = self.selected(&snap.rows);
        let selection = &self.selection;
        let rows = &snap.rows;
        let image = self.image;
        // A selected row offers the menu of the whole selection, any other row its own
        let menu = |index: usize| {
            // A selected row offers the menu of the whole selection
            let targets: Vec<&RowDto> = if selection.items.contains(&index) {
                selection.items.iter().filter_map(|i| rows.get(*i)).collect()
            } else {
                rows.get(index).into_iter().collect()
            };
            let favorite = targets.first().is_some_and(|r| is_favorite(r));
            menu_labels(draw, &actions_for(&targets, image), favorite)
        };
        // The preview shows a picture frame for a picture whose file exists
        let preview_row = selected.first().map(|r| (*r).clone());
        let thumbs = &snap.thumbs;
        let missing = |row: &RowDto| -> Option<bool> {
            // No file path is no file; otherwise the status tells, once it was checked
            if row.item.file_path.is_empty() {
                return Some(true);
            }
            thumbs
                .get(&row.item.file_path)
                .map(|t| matches!(t, ThumbStatus::Missing))
        };
        let picture_path = preview_row
            .as_ref()
            .filter(|r| is_picture(r) && missing(r) == Some(false))
            .map(|r| r.item.file_path.as_str());
        // The image window has no preview card
        if let Some(path) = picture_path.filter(|_| !image) {
            self.preview.follow(ui.ctx(), path, snap, cx);
        }
        let unreadable = |path: &str| {
            snap.preview
                .as_ref()
                .is_some_and(|p| p.path == path && p.picture.is_none())
        };
        let preview = PreviewSpec {
            picture: picture_path.is_some_and(|path| !unreadable(path)),
            texture: self.preview.texture.as_ref().map(|t| &t.texture),
            row: preview_row.as_ref(),
        };
        let pane = Pane {
            rows: &snap.rows,
            selection: &self.selection,
            preview: &preview,
            more_rows: snap.rows.len() < snap.total,
            missing: &missing,
        };
        // The filter panel sits in the side column of the history window while Advanced is on
        let advanced = (self.advanced && !self.image).then_some((&mut self.filters, snap.rows.as_slice()));
        // The image window shows tiles, the list window a table (the settings tell which window this is)
        let (events, side) = match settings {
            Some(s) => render_grid_pane(ui, draw, &pane, s, &menu),
            None => render_list_pane(ui, draw, &pane, advanced, &menu),
        };
        // A click on the preview picture opens the viewer on the selected row
        if side.preview_clicked {
            self.perform(Action::ShowImagePreview, &snap.rows, cx);
        }
        // Near the end of the grid the next batch is due
        if let Some(s) = settings.filter(|_| events.near_end) {
            self.load_more(snap, s);
        }
        self.apply_events(events, &snap.rows, cx);
    }

    /// The container with the loading text or the empty block; the history window keeps its side column beside it.
    fn show_placeholder(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot) {
        // The image window has no side column: its empty block has the whole area
        if self.image {
            render_placeholder(ui, draw, snap.loading, self.filters.is_active());
        } else {
            self.show_placeholder_with_side(ui, draw, snap);
        }
    }

    /// The empty list and the side column beside it.
    fn show_placeholder_with_side(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot) {
        let none = PreviewSpec {
            row: None,
            picture: false,
            texture: None,
        };
        // The list and the side column exist even without rows, and the filter panel stays reachable
        let (table, side) = get_panes(ui.available_rect_before_wrap());
        let filtered = self.filters.is_active();
        ui.scope_builder(UiBuilder::new().id_salt("hist-table").max_rect(table), |ui| {
            render_placeholder(ui, draw, snap.loading, filtered)
        });
        let advanced = self.advanced.then_some((&mut self.filters, snap.rows.as_slice()));
        render_side(
            ui,
            draw,
            side,
            SidePane {
                preview: &none,
                advanced,
            },
        );
    }

    /// The statistics, the import and edit overlays, the settings and the prompts.
    fn show_overlays(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // The statistics close when asked
        if self.stats && render_stats(ui, draw, snap.statistics.as_deref()) {
            self.stats = false;
        }
        self.show_import(ui, draw, snap, cx);
        self.show_edit(ui, draw, snap, cx);
        self.show_settings(ui, draw, cx);
        self.show_prompt(ui, draw, cx);
    }

    /// The import overlay: Browse asks the folder picker, Import runs the job, Cancel closes.
    fn show_import(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // Nothing to draw while the overlay is closed
        let Some(mut draft) = self.import.take() else {
            // No overlay open
            return;
        };
        // A folder the picker answered fills the box, once per answer
        self.take_browsed(&mut draft, snap);
        let status = import_status(
            draft.started_at,
            snap.changes,
            snap.op.as_deref(),
            snap.failed,
            snap.touched,
        );
        let event = render_import(ui, draw, &mut draft, status);
        self.follow_import(event, &mut draft, snap, cx);
        // Cancel closes; anything else keeps the overlay
        if event != Some(ImportEvent::Cancel) {
            self.import = Some(draft);
        }
    }

    /// Puts the folder the picker answered into the overlay, once per answer.
    fn take_browsed(&self, draft: &mut ImportDraft, snap: &Snapshot) {
        // A new answer fills the box; an old one leaves what the user typed
        if snap.browse_seq != draft.seen_browse {
            draft.seen_browse = snap.browse_seq;
            draft.folder = snap.browsed.clone().unwrap_or_default();
        }
    }

    /// Browse asks the picker, Import starts the job.
    fn follow_import(
        &self,
        event: Option<ImportEvent>,
        draft: &mut ImportDraft,
        snap: &Snapshot,
        cx: &mut WindowCx<'_>,
    ) {
        // What the user pressed this frame
        match event {
            Some(ImportEvent::Browse) => cx.intents.push(run("history.browse_folder", json!({}))),
            Some(ImportEvent::Run) => self.start_import(draft, snap, cx),
            _ => {}
        }
    }

    /// Starts the import job; the status waits for the store's counter to move past `snap.changes`.
    fn start_import(&self, draft: &mut ImportDraft, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        draft.started_at = Some(snap.changes);
        cx.intents.push(run(
            "history.import_folder",
            json!({ "folder": draft.folder, "only_images": draft.only_images, "skip_duplicates": draft.skip_duplicates }),
        ));
    }

    /// The edit-item overlay: Save stores the fields, Cancel keeps the row.
    fn show_edit(&mut self, ui: &mut Ui, draw: &Draw<'_>, _snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // Nothing to draw while the overlay is closed
        let Some(mut draft) = self.edit.take() else {
            // No overlay open
            return;
        };
        let answer = render_edit_item(ui, draw, &mut draft);
        // Save sends the row; the overlay closes on either answer
        if answer == Some(EditAnswer::Save) {
            cx.intents.push(run(
                "history.update",
                json!({ "id": draft.id, "item": draft.item() }),
            ));
        }
        // No answer yet keeps the overlay
        if answer.is_none() {
            self.edit = Some(draft);
        }
    }

    /// The settings overlay writes each change at once; turning remember on also stores the text on screen.
    fn show_settings(&mut self, ui: &mut Ui, draw: &Draw<'_>, cx: &mut WindowCx<'_>) {
        // Nothing to draw while the overlay is closed
        if !self.settings {
            return;
        }
        let mut remember = self.remembered(cx.view).is_some_and(|(on, ..)| on);
        let before = self.image.then(|| Self::image_settings(cx.view));
        let mut after = before.clone();
        let SettingsOutcome {
            remember_changed,
            closed,
        } = render_settings(ui, draw, &mut remember, after.as_mut());
        self.write_remember(remember_changed, remember, cx);
        // Each changed image setting is stored
        if let (Some(before), Some(after)) = (before, after) {
            self.write_image_settings(&before, &after, cx);
        }
        self.settings = !closed;
    }

    /// Writes the image settings that differ.
    fn write_image_settings(&self, before: &ImageSettings, after: &ImageSettings, cx: &mut WindowCx<'_>) {
        // The size is stored as the text `w, h`
        if (before.width, before.height) != (after.width, after.height) {
            self.write_setting("ThumbnailSize", json!(size_text(after.width, after.height)), cx);
        }
        // The header position is a name
        if before.header != after.header {
            self.write_setting("ThumbnailHeaderPosition", json!(after.header), cx);
        }
        // The batch size is a whole number
        if before.batch != after.batch {
            self.write_setting("MaxItemCount", json!(after.batch.round() as i64), cx);
        }
        // The three switches
        for (key, was, now) in [
            ("AutoLoadMoreItems", before.autoload, after.autoload),
            ("FilterMissingFiles", before.hide_missing, after.hide_missing),
            ("ImageOnly", before.image_only, after.image_only),
        ] {
            // Only a flipped switch is written
            if was != now {
                self.write_setting(key, json!(now), cx);
            }
        }
    }

    /// A switch that changed is written, and the stored text follows it: the text on screen when it turned on, none when
    /// it turned off (Original: `OnSaveSettingsClick`, `SearchText = RememberSearchText ? SearchTextBox.Text : ""`).
    fn write_remember(&mut self, changed: bool, remember: bool, cx: &mut WindowCx<'_>) {
        // Nothing changed, nothing to write
        if !changed {
            return;
        }
        self.write_setting("RememberSearchText", json!(remember), cx);
        // The text on screen is kept only while the switch is on
        let stored = if remember {
            self.filters.search.clone()
        } else {
            String::new()
        };
        self.write_setting("SearchText", json!(stored), cx);
    }
}

/// The history window (S-HIST-01).
pub struct HistoryWindow(Core);

impl Default for HistoryWindow {
    fn default() -> Self {
        Self(Core::new(false))
    }
}

impl WindowContent for HistoryWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        self.0.show(ui, cx);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        self.0.wish(view)
    }
}

/// The image history window (S-HIST-02).
pub struct ImageHistoryWindow(Core);

impl Default for ImageHistoryWindow {
    fn default() -> Self {
        Self(Core::new(true))
    }
}

impl WindowContent for ImageHistoryWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        self.0.show(ui, cx);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        self.0.wish(view)
    }
}
