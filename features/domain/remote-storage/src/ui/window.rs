//! Connects the browser drawing to the shell: loads the folder when the window opens, keeps the sort, search and selection,
//! and turns every answer of the user into a command.
//!
//! Original: `RemoteStorageBrowserWindow`. Ported from: `$TS packages/ui-dom/src/tools/remote-storage/remote-storage-window.tsx`.

use super::logic::{
    Action, NameError, actions_for, can_go_up, delete_key, next_sort, status_of, up_path, valid_name,
};
use super::render::{
    Draw, RowEvents, STATUS_H, TopEvents, menu_labels, render_delete_prompt, render_drop, render_empty,
    render_header, render_location_row, render_provider_row, render_rows, render_status, render_text_prompt,
};
use crate::model::{BrowserColumn, RemoteItem, child_path, filter_items, parent_folder, sort_items};
use crate::state::RemoteState;
use egui::{Ui, Vec2, ViewportCommand};
use serde_json::json;
use sx_contracts::message::MessageArg;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

/// The prompt that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Prompt {
    /// Name of the folder to make.
    Create,
    /// New name of an item.
    Rename(RemoteItem),
    /// Delete an item; a folder waits for the answer about its content first.
    Delete(RemoteItem),
    /// The local path of an upload.
    Upload,
    /// The local path to save an item to.
    Download(RemoteItem),
}

impl Prompt {
    /// The widget id part and the title key of the prompt.
    fn texts(&self) -> (&'static str, &'static str) {
        // One pair per prompt
        match self {
            Self::Create => ("create", "rs-prompt-create-title"),
            Self::Rename(_) => ("rename", "rs-prompt-rename-title"),
            Self::Delete(_) => ("delete", "rs-delete-title"),
            Self::Upload => ("upload", "rs-prompt-upload-title"),
            Self::Download(_) => ("download", "rs-prompt-download-title"),
        }
    }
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

/// A request to the kernel.
fn run(cmd: &str, params: serde_json::Value) -> Intent {
    Intent::Run(Request::new(cmd, Origin::Ui).params(params))
}

/// The text of a name argument.
fn name_arg(name: &str) -> [(&str, MessageArg); 1] {
    [("name", MessageArg::Text(name.to_owned()))]
}

/// The remote storage browser (S-DEST-07).
#[derive(Default)]
pub struct RemoteStorageWindow {
    sort: Option<(BrowserColumn, bool)>,
    search: String,
    selected: Option<String>,
    prompt: Option<Prompt>,
    input: String,
    note: Option<String>,
    problem: Option<String>,
    // The open request (`RemoteState::seq`) the folder was last listed for; none before the first listing
    listed_for: Option<u64>,
    seen_seq: u64,
    seen_url: u64,
}

impl RemoteStorageWindow {
    /// The sort in force: the name, ascending, until a header is clicked.
    fn order(&self) -> (BrowserColumn, bool) {
        self.sort.unwrap_or((BrowserColumn::Name, true))
    }

    /// The items on screen: filtered and sorted.
    fn visible(&self, state: &RemoteState) -> Vec<RemoteItem> {
        let (column, ascending) = self.order();
        sort_items(&filter_items(&state.items, &self.search), column, ascending)
    }

    /// The root of the provider on screen.
    fn root(state: &RemoteState) -> String {
        state
            .providers
            .iter()
            .find(|p| p.id == state.provider)
            .map(|p| p.root.clone())
            .unwrap_or_default()
    }

    /// The index of the selected item, if it is still listed.
    fn selected_index(&self, items: &[RemoteItem]) -> Option<usize> {
        let path = self.selected.as_deref()?;
        items.iter().position(|i| i.path == path)
    }

    /// Asks for a listing: of the folder given, or of the one on screen.
    fn load(&mut self, cx: &mut WindowCx<'_>, params: serde_json::Value) {
        self.selected = None;
        self.note = None;
        self.problem = None;
        cx.intents.push(run("remote_storage.load", params));
    }

    /// Sends one operation on the provider on screen.
    fn act(
        &mut self,
        cx: &mut WindowCx<'_>,
        state: &RemoteState,
        mut params: serde_json::Value,
        note: String,
    ) {
        params["provider"] = json!(state.provider);
        self.note = Some(note);
        self.problem = None;
        cx.intents.push(run("remote_storage.act", params));
    }

    /// Opens the prompt of an action, or runs the ones that answer at once.
    fn start(
        &mut self,
        action: Action,
        item: Option<&RemoteItem>,
        cx: &mut WindowCx<'_>,
        state: &RemoteState,
    ) {
        let provider = &state.provider;
        // Each action opens its prompt; the address ones answer at once
        match (action, item) {
            (Action::CreateFolder, _) => {
                self.input = cx.i18n.tr("rs-prompt-create-default");
                self.prompt = Some(Prompt::Create);
            }
            (Action::Upload, _) => {
                self.input.clear();
                self.prompt = Some(Prompt::Upload);
            }
            (Action::Rename, Some(item)) => {
                self.input = item.name.clone();
                self.prompt = Some(Prompt::Rename(item.clone()));
            }
            (Action::Download, Some(item)) => {
                self.input = item.name.clone();
                self.prompt = Some(Prompt::Download(item.clone()));
            }
            (Action::Delete, Some(item)) => {
                // A folder is probed first so the prompt can say whether it holds anything
                if item.is_directory {
                    cx.intents.push(run(
                        "remote_storage.act",
                        json!({ "op": "probe", "provider": provider, "path": item.path }),
                    ));
                }
                self.prompt = Some(Prompt::Delete(item.clone()));
            }
            (Action::View | Action::OpenUrl, Some(item)) => cx.intents.push(run(
                "remote_storage.act",
                json!({ "op": "open_url", "provider": provider, "path": item.path }),
            )),
            (Action::CopyUrl, Some(item)) => cx.intents.push(run(
                "remote_storage.act",
                json!({ "op": "url", "provider": provider, "path": item.path }),
            )),
            // An item action without an item has nothing to act on
            (
                Action::Download
                | Action::Rename
                | Action::Delete
                | Action::View
                | Action::OpenUrl
                | Action::CopyUrl,
                None,
            ) => {}
        }
    }

    /// Follows the answer of the open prompt.
    fn finish(&mut self, ok: bool, cx: &mut WindowCx<'_>, state: &RemoteState) {
        let prompt = self.prompt.take();
        // A cancelled prompt does nothing
        let (true, Some(prompt)) = (ok, prompt) else {
            return;
        };
        let text = self.input.trim().to_owned();
        // One branch per prompt kind
        match prompt {
            Prompt::Create => self.create(cx, state, &text),
            Prompt::Rename(item) => self.rename(cx, state, &item, &text),
            Prompt::Delete(item) => {
                let note = cx.i18n.tr_args("rs-note-deleted", &name_arg(&item.name), None);
                let params = json!({ "op": "delete", "path": item.path, "isDirectory": item.is_directory });
                self.act(cx, state, params, note);
            }
            Prompt::Upload => self.upload(cx, state, &text),
            Prompt::Download(item) => {
                let note = cx.i18n.tr_args("rs-note-downloaded", &name_arg(&item.name), None);
                let params = json!({ "op": "download", "path": item.path, "local": text });
                self.act(cx, state, params, note);
            }
        }
    }

    /// The reason a name was refused, as text.
    fn name_problem(cx: &WindowCx<'_>, error: &NameError, name: &str) -> String {
        // One text per reason
        match error {
            NameError::Empty => cx.i18n.tr("rs-err-empty"),
            NameError::Slash => cx.i18n.tr("rs-err-slash"),
            NameError::Exists => cx.i18n.tr_args("rs-err-exists", &name_arg(name), None),
        }
    }

    /// Makes the folder named `text` in the folder shown.
    fn create(&mut self, cx: &mut WindowCx<'_>, state: &RemoteState, text: &str) {
        // A valid name makes the folder, an invalid one shows why
        match valid_name(text, &state.items) {
            Ok(name) => {
                let note = cx.i18n.tr_args("rs-note-created", &name_arg(&name), None);
                let params = json!({ "op": "mkdir", "path": child_path(&state.path, &name) });
                self.act(cx, state, params, note);
            }
            Err(error) => self.problem = Some(Self::name_problem(cx, &error, text)),
        }
    }

    /// Renames `item` to `text` in its folder.
    fn rename(&mut self, cx: &mut WindowCx<'_>, state: &RemoteState, item: &RemoteItem, text: &str) {
        // The same name is no change
        if text == item.name {
            return;
        }
        // A valid name renames the item, an invalid one shows why
        match valid_name(text, &state.items) {
            Ok(name) => {
                let note = cx.i18n.tr_args(
                    "rs-note-renamed",
                    &[
                        ("from", MessageArg::Text(item.name.clone())),
                        ("to", MessageArg::Text(name.clone())),
                    ],
                    None,
                );
                let target = child_path(&parent_folder(&item.path), &name);
                self.act(
                    cx,
                    state,
                    json!({ "op": "rename", "path": item.path, "to": target }),
                    note,
                );
            }
            Err(error) => self.problem = Some(Self::name_problem(cx, &error, text)),
        }
    }

    /// Uploads the local file at `local` into the folder shown.
    fn upload(&mut self, cx: &mut WindowCx<'_>, state: &RemoteState, local: &str) {
        // A blank path names no file
        if local.is_empty() {
            return;
        }
        let name = local.rsplit(['/', '\\']).next().unwrap_or(local);
        let note = cx
            .i18n
            .tr_args("rs-note-uploaded", &[("count", MessageArg::Int(1))], None);
        let params = json!({ "op": "upload", "path": child_path(&state.path, name), "local": local });
        self.act(cx, state, params, note);
    }

    /// The paths of files dropped on the window this frame.
    fn dropped(ui: &Ui) -> Vec<String> {
        ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().into_owned())
                .collect()
        })
    }

    /// Follows the clicks of the list.
    fn apply_rows(
        &mut self,
        events: &RowEvents,
        items: &[RemoteItem],
        cx: &mut WindowCx<'_>,
        state: &RemoteState,
    ) {
        // A click or a right click selects the row
        if let Some(item) = events.clicked.or(events.secondary).and_then(|i| items.get(i)) {
            self.selected = Some(item.path.clone());
        }
        // A double click on a folder goes in
        if let Some(item) = events
            .opened
            .and_then(|i| items.get(i))
            .filter(|i| i.is_directory)
        {
            let params = json!({ "provider": state.provider, "path": item.path });
            self.load(cx, params);
        }
        // A picked menu entry acts on the selected row
        if let Some(action) = events.menu {
            let item = self.selected_index(items).and_then(|i| items.get(i)).cloned();
            self.start(action, item.as_ref(), cx, state);
        }
    }

    /// Follows the provider row and the location row.
    fn apply_top(&mut self, events: &TopEvents, cx: &mut WindowCx<'_>, state: &RemoteState) {
        // Another provider starts at its own root
        if let Some(provider) = events.provider.and_then(|i| state.providers.get(i)) {
            self.search.clear();
            let params = json!({ "provider": provider.id, "path": provider.root });
            self.load(cx, params);
        }
        // A toolbar button opens its prompt
        if let Some(action) = events.action {
            self.start(action, None, cx, state);
        }
        // Up goes to the parent, never above the provider's root
        if events.up {
            let params =
                json!({ "provider": state.provider, "path": up_path(&Self::root(state), &state.path) });
            self.load(cx, params);
        }
        // Refresh lists the folder on screen again
        if events.refresh {
            self.load(cx, json!({}));
        }
    }

    /// Copies a new address once.
    fn follow_store(&mut self, cx: &mut WindowCx<'_>, state: &RemoteState) {
        // Only an address not seen before is copied
        if let Some((n, url)) = state.url.as_ref().filter(|(n, _)| *n != self.seen_url) {
            self.seen_url = *n;
            cx.intents.push(Intent::CopyText(url.clone()));
        }
    }

    /// The delete question; a folder waits for the probe that says whether it holds anything.
    fn render_delete(ui: &mut Ui, draw: &Draw<'_>, item: &RemoteItem, state: &RemoteState) -> Option<bool> {
        let probe = state
            .probe
            .as_ref()
            .filter(|(path, _)| *path == item.path)
            .map(|(_, full)| *full);
        // A folder is asked about only once the probe answered
        if item.is_directory && probe.is_none() {
            return None;
        }
        render_delete_prompt(ui, draw, delete_key(item, probe), &item.name)
    }

    /// Lists the folder on the first frame after each opening of the window: the window's content outlives its OS window,
    /// so a reopening (a new open request, counted by `seq`) must list again, as `$TS` does when the window mounts.
    fn begin(&mut self, cx: &mut WindowCx<'_>, state: &RemoteState) {
        // Only a frame of an opening that was not listed yet asks
        if self.listed_for != Some(state.seq) {
            self.listed_for = Some(state.seq);
            self.load(cx, json!({}));
        }
    }

    /// The open prompt.
    fn show_prompt(&mut self, ui: &mut Ui, draw: &Draw<'_>, cx: &mut WindowCx<'_>, state: &RemoteState) {
        // Nothing is asked while no prompt is open
        let Some(prompt) = self.prompt.clone() else {
            return; // no prompt
        };
        let (part, title) = prompt.texts();
        // One drawing per prompt kind
        let answer = match &prompt {
            Prompt::Delete(item) => Self::render_delete(ui, draw, item, state),
            Prompt::Create | Prompt::Rename(_) | Prompt::Upload | Prompt::Download(_) => {
                render_text_prompt(ui, draw, part, title, &mut self.input)
            }
        };
        // An answer closes the prompt
        if let Some(ok) = answer {
            self.finish(ok, cx, state);
        }
    }
}

impl RemoteStorageWindow {
    /// The text of a list with no row: the search hides them, or there are none.
    fn show_empty(&self, ui: &mut Ui, draw: &Draw<'_>, state: &RemoteState) {
        let filtered = !self.search.trim().is_empty();
        render_empty(ui, draw, filtered, state.providers.is_empty());
    }

    /// The rows, or the text of an empty list.
    fn show_list(
        &mut self,
        ui: &mut Ui,
        draw: &Draw<'_>,
        (items, selected): (&[RemoteItem], Option<usize>),
        cx: &mut WindowCx<'_>,
        state: &RemoteState,
    ) {
        // An empty folder, or no account, shows its text instead of rows
        if items.is_empty() {
            return self.show_empty(ui, draw, state); // there are no rows to act on
        }
        let menu = |index: Option<usize>| {
            let item = index.and_then(|i| items.get(i));
            menu_labels(draw, &actions_for(item), item)
        };
        let events = render_rows(ui, draw, items, selected, &menu);
        self.apply_rows(&events, items, cx, state);
    }
}

impl WindowContent for RemoteStorageWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // The state is copied out of the view so the frame reads one consistent snapshot
        let state = cx
            .view
            .get::<RemoteState>()
            .map(|s| (*s).clone())
            .unwrap_or_default();
        self.begin(cx, &state);
        self.follow_store(cx, &state);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The window carries the design's title (S-DEST-07), not its kind id
        send_title(ui.ctx(), cx.i18n.tr("rs.title"));
        let items = self.visible(&state);
        let current = state
            .providers
            .iter()
            .position(|p| p.id == state.provider)
            .unwrap_or(0);
        // The bands of the window touch each other
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let mut top = TopEvents::default();
        render_provider_row(ui, &draw, &state.providers, current, state.busy, &mut top);
        let root = Self::root(&state);
        let up = can_go_up(&root, &state.path);
        render_location_row(ui, &draw, &state.path, up, state.busy, &mut self.search, &mut top);
        self.apply_top(&top, cx, &state);
        // A header click flips or switches the sort
        if let Some(column) = render_header(ui, &draw, self.order()) {
            self.sort = Some(next_sort(self.order(), column));
        }
        let selected = self.selected_index(&items);
        // The list takes what the status bar leaves at the bottom of the window
        let room = Vec2::new(ui.available_width(), (ui.available_height() - STATUS_H).max(0.0));
        ui.allocate_ui(room, |ui| {
            ui.set_min_size(room);
            self.show_list(ui, &draw, (&items, selected), cx, &state);
        });
        // Files over the window offer the upload; dropping them sends them
        if ui.input(|i| !i.raw.hovered_files.is_empty()) {
            render_drop(ui, &draw);
        }
        // Each dropped file uploads into the folder shown
        for local in Self::dropped(ui) {
            self.upload(cx, &state, &local);
        }
        let error = self.problem.as_deref().or(state.error.as_deref());
        render_status(
            ui,
            &draw,
            &status_of(state.busy, error, self.note.as_deref(), &state.items),
        );
        self.show_prompt(ui, &draw, cx, &state);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let state = view.get::<RemoteState>()?;
        // A request already followed leaves the window to the user
        if state.seq == self.seen_seq {
            return None;
        }
        Some(state.open)
    }
}
