//! Connects the history drawing to the shell: re-asks the store when the filters or the stored rows change, and turns
//! every answer of the user into a command.
//!
//! Original: `HistoryForm`, `ImageHistoryForm`. Ported from: `$TS packages/ui-dom/src/history/history-window.tsx`,
//! `image-history-window.tsx`, `use-history-actions.tsx`.

use super::logic::{Action, Filters, Selection, actions_for, copy_text, is_favorite, launch_of, name_of};
use super::render::{
    ConfirmAnswer, Draw, ListEvents, PromptAnswer, ToolbarEvent, menu_labels, render_advanced,
    render_delete_prompt, render_empty, render_heading, render_list, render_loading, render_preview,
    render_search, render_settings, render_stats, render_text_prompt, render_tiles, render_toolbar,
};
use crate::commands::query::QueryParams;
use crate::model::{ImagePaging, RowDto};
use crate::state::HistoryState;
use egui::{Key, Ui};
use serde_json::json;
use std::cell::Cell;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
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
}

/// What the store holds for the window this frame.
struct Snapshot {
    rows: Vec<RowDto>,
    total: usize,
    loading: bool,
    changes: u64,
    statistics: Option<String>,
}

/// A request to the kernel.
fn run(cmd: &str, params: serde_json::Value) -> Intent {
    Intent::Run(Request::new(cmd, Origin::Ui).params(params))
}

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
    asked: Option<(Filters, u64)>,
    seen_seq: Cell<u64>,
    was_closed: Cell<bool>,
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
            seen_seq: Cell::new(0),
            was_closed: Cell::new(true),
        }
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
            statistics: state.and_then(|s| s.statistics.clone()),
        }
    }

    /// Asks the store again when the inputs or the stored rows changed since the last ask.
    fn refresh(&mut self, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        let key = (self.filters.clone(), snap.changes);
        // A window that was closed starts from a fresh query
        if self.was_closed.replace(false) {
            self.asked = None;
        }
        // Nothing changed, nothing to ask
        if self.asked.as_ref() == Some(&key) {
            return;
        }
        let image = self.image.then_some(ImagePaging {
            image_only: true,
            hide_missing: false,
            batch_size: 0,
            pages: 1,
        });
        let params = QueryParams {
            filter: self.filters.params(),
            image,
        };
        cx.intents.push(run("history.query", json!(params)));
        self.asked = Some(key);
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

    /// The double click: the URL when the row has one, else the file.
    fn double_click(&mut self, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // A double click acts on the selected row
        let selected = self.selected(rows);
        // Nothing selected: nothing to open
        let Some(row) = selected.first() else {
            // No row, no action
            return;
        };
        // A row with a URL opens it, any other row opens its file
        let action = if row.item.url.is_empty() {
            Action::OpenFile
        } else {
            Action::OpenUrl
        };
        self.perform(action, rows, cx);
    }

    /// The selected rows.
    fn selected<'r>(&self, rows: &'r [RowDto]) -> Vec<&'r RowDto> {
        self.selection.items.iter().filter_map(|i| rows.get(*i)).collect()
    }

    /// Performs `action` on the selection.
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
        if let Some(text) = copy_text(action, first) {
            cx.intents.push(Intent::CopyText(text));
            // Copying ends the action
            return;
        }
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
            // The open and copy actions were handled above
            Action::OpenUrl
            | Action::OpenShortUrl
            | Action::OpenThumbnailUrl
            | Action::OpenDeletionUrl
            | Action::OpenFile
            | Action::OpenFolder
            | Action::CopyUrl
            | Action::CopyShortUrl
            | Action::CopyThumbnailUrl
            | Action::CopyDeletionUrl
            | Action::CopyPath
            | Action::CopyName
            | Action::CopyFolder => {}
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

    /// Keys of the window: arrows move the selection, the item shortcuts act on it.
    fn handle_keys(&mut self, ui: &Ui, rows: &[RowDto], cx: &mut WindowCx<'_>) {
        // Typing in a box or a prompt owns the keys
        if self.prompt.is_some() || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (down, up, modifiers) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowUp),
                i.modifiers,
            )
        });
        // Arrows step one row
        if down {
            self.selection.step(1, rows.len());
        }
        // Up and down arrows move the selection
        if up {
            self.selection.step(-1, rows.len());
        }
        let ctrl = modifiers.command || modifiers.ctrl;
        // The first key pressed this frame that maps to an action wins
        let action = [Key::Enter, Key::C, Key::Delete].into_iter().find_map(|key| {
            let pressed = ui.input(|i| i.key_pressed(key));
            super::logic::action_for_key(key, ctrl, modifiers.shift).filter(|_| pressed)
        });
        // A mapped key runs its action once
        if let Some(action) = action {
            self.perform(action, rows, cx);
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
        // The window asks for its rows, draws the chrome and then the body
        self.restore(cx.view);
        let snap = Self::snapshot(cx.view);
        self.refresh(&snap, cx);
        self.selection.retain_below(snap.rows.len());
        self.handle_keys(ui, &snap.rows, cx);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        render_heading(ui, &draw, self.image, snap.total);
        self.show_controls(ui, &draw, &snap, cx);
        self.show_body(ui, &draw, &snap, cx);
        self.show_overlays(ui, &draw, &snap, cx);
    }

    /// The search box and the toolbar.
    fn show_controls(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        ui.horizontal(|ui| {
            // A changed search text is stored while the switch is on
            if render_search(ui, draw, &mut self.filters.search) {
                self.remember_inputs(cx);
            }
            // The image window has the search box only
            if !self.image {
                self.apply_toolbar(
                    render_toolbar(ui, draw, self.advanced, self.filters.favorites),
                    cx,
                );
            }
        });
        // The advanced panel sits under the toolbar while it is on
        if self.advanced && !self.image {
            render_advanced(ui, draw, &mut self.filters, &snap.rows);
        }
    }

    /// Follows a toolbar press.
    fn apply_toolbar(&mut self, event: Option<ToolbarEvent>, cx: &mut WindowCx<'_>) {
        // Which button was pressed
        // Each toolbar button toggles its panel or opens an overlay
        match event {
            Some(ToolbarEvent::Advanced) => self.advanced = !self.advanced,
            Some(ToolbarEvent::Favorites) => {
                self.filters.favorites = !self.filters.favorites;
                self.remember_inputs(cx);
            }
            Some(ToolbarEvent::Settings) => self.settings = true,
            Some(ToolbarEvent::Statistics) => {
                self.stats = true;
                cx.intents.push(run("history.statistics", json!({})));
            }
            None => {}
        }
    }

    /// The list (or grid) and the preview.
    fn show_body(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // An empty or loading list shows its text instead
        if snap.rows.is_empty() {
            self.show_placeholder(ui, draw, snap);
        } else {
            self.show_rows(ui, draw, snap, cx);
        }
    }

    /// The rows with their menu and the preview of the selection.
    fn show_rows(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // The menu shows the actions the clicked rows allow
        // The rows and the preview share one horizontal block
        let selected = self.selected(&snap.rows);
        let selection = &self.selection;
        let rows = &snap.rows;
        // A selected row offers the menu of the whole selection, any other row its own
        let menu = |index: usize| {
            // A selected row offers the menu of the whole selection
            let targets: Vec<&RowDto> = if selection.items.contains(&index) {
                selection.items.iter().filter_map(|i| rows.get(*i)).collect()
            } else {
                rows.get(index).into_iter().collect()
            };
            let favorite = targets.first().is_some_and(|r| is_favorite(r));
            menu_labels(draw, &actions_for(&targets), favorite)
        };
        let preview_row = selected.first().map(|r| (*r).clone());
        let events = ui
            .horizontal_top(|ui| {
                // The image window shows tiles, the list window a table
                let events = if self.image {
                    render_tiles(ui, draw, &snap.rows, &self.selection, &menu)
                } else {
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width() - 300.0);
                        render_list(ui, draw, &snap.rows, &self.selection, &menu)
                    })
                    .inner
                };
                ui.vertical(|ui| render_preview(ui, draw, preview_row.as_ref()));
                events
            })
            .inner;
        self.apply_events(events, &snap.rows, cx);
    }

    /// The loading text or the empty block.
    fn show_placeholder(&self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot) {
        // While the first answer is on its way the list says so
        if snap.loading {
            render_loading(ui, draw);
        } else {
            render_empty(ui, draw, self.image, self.filters.is_active());
        }
    }

    /// The statistics and the prompts.
    fn show_overlays(&mut self, ui: &mut Ui, draw: &Draw<'_>, snap: &Snapshot, cx: &mut WindowCx<'_>) {
        // The statistics close when asked
        if self.stats && render_stats(ui, draw, snap.statistics.as_deref()) {
            self.stats = false;
        }
        self.show_settings(ui, draw, cx);
        self.show_prompt(ui, draw, cx);
    }

    /// The settings overlay writes the switch at once; turning it on also stores the text on screen.
    fn show_settings(&mut self, ui: &mut Ui, draw: &Draw<'_>, cx: &mut WindowCx<'_>) {
        // Nothing to draw while the overlay is closed
        if !self.settings {
            return;
        }
        let mut remember = self.remembered(cx.view).is_some_and(|(on, ..)| on);
        let (changed, closed) = render_settings(ui, draw, &mut remember);
        self.write_remember(changed, remember, cx);
        self.settings = !closed;
    }

    /// A switch that changed is written; the stored text follows when it turned on.
    fn write_remember(&mut self, changed: bool, remember: bool, cx: &mut WindowCx<'_>) {
        // Nothing changed, nothing to write
        if !changed {
            return;
        }
        self.write_setting("RememberSearchText", json!(remember), cx);
        // Turning it on also stores the text on screen
        if remember {
            self.write_setting("SearchText", json!(self.filters.search), cx);
        }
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
