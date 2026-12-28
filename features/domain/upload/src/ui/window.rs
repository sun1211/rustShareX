//! Connects the destination settings drawing to the shell: keeps the page on show, the masked settings of the window and the state of
//! the cards, follows the outcomes of the account and page steps, and turns every action of the user into a command.
//!
//! Original: `DestinationSettingsWindow` + `DestinationSettingsViewModel`. Ported from: `$TS destination-settings.tsx`.

use super::logic::{appended, duplicate_of, stored_folder, without};
use super::model::{Action, Browser, Draw, ListOp, Local, Step};
use super::render::show_destinations;
use crate::mega::Folder;
use crate::page_model::{Card, page_cards};
use crate::pages::{CATEGORIES, first_page_of, page_by_id};
use crate::state::{AccountOutcome, DestOutcome, UploadEnv, UploadState};
use egui::{Ui, ViewportBuilder};
use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_contracts::shared::uploaders_document::{UploadersDocument, UploadersDraft};
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

/// The title of the OS window (`configure` has no translations at hand, so this is the English text of the design).
const TITLE: &str = "ShareX - Destination settings";

/// The masked settings the window shows, with what they were read at.
struct Cached {
    /// The revisions of the edited document, the loaded document and the ended steps.
    key: (u64, u64, u64),
    /// `upload.config.view`.
    config: Value,
    /// The address an upload of `example.png` gets under the S3 settings.
    preview: String,
}

/// The destination settings window (S-DEST-01).
pub struct DestinationSettingsWindow {
    local: Local,
    cards: Vec<Card>,
    cached: Option<Cached>,
    seen_nav: u64,
    seen_account: u64,
    seen_dest: u64,
}

impl Default for DestinationSettingsWindow {
    fn default() -> Self {
        // The window opens on the first page of the first category
        let first = CATEGORIES
            .first()
            .and_then(|c| first_page_of(c.id))
            .map_or("", |p| p.id);
        let mut window = Self {
            local: Local::default(),
            cards: Vec::new(),
            cached: None,
            seen_nav: 0,
            seen_account: 0,
            seen_dest: 0,
        };
        window.go(first);
        window
    }
}

/// A request to the kernel.
fn run(cmd: &str, params: Value) -> Intent {
    Intent::Run(Request::new(cmd, Origin::Ui).params(params))
}

impl DestinationSettingsWindow {
    /// Shows another page: its cards are built once, not every frame.
    fn go(&mut self, id: &str) {
        // An unknown page id keeps the page on show (a bad deep link)
        if let Some(page) = page_by_id(id) {
            self.local.page = page.id.to_owned();
            self.cards = page_cards(page);
            // `$TS` mounts the page's editors anew whenever a page is chosen, so a folder browser starts empty again (the
            // hint "Select Refresh", no path, no failure) instead of showing what an earlier visit left
            self.local.browsers.clear();
        }
    }

    /// Follows a request to open the window on a page, once.
    fn follow_nav(&mut self, view: &ReadView) {
        // Only a request not seen before moves the page
        let Some(nav) = view
            .get::<UploadState>()
            .and_then(|s| s.dest_nav.clone())
            .filter(|n| n.seq != self.seen_nav)
        else {
            // No new request
            return;
        };
        self.seen_nav = nav.seq;
        // A request without a page keeps the one on show
        if !nav.page.is_empty() {
            self.go(&nav.page);
        }
    }

    /// Reads the settings again when a revision moved.
    fn refresh(&mut self, view: &ReadView) {
        let revision = |draft: Option<u64>, doc: Option<u64>, done: Option<u64>| {
            (draft.unwrap_or(0), doc.unwrap_or(0), done.unwrap_or(0))
        };
        let key = revision(
            view.get::<UploadersDraft>().map(|d| d.revision),
            view.get::<UploadersDocument>().map(|d| d.revision),
            view.get::<UploadState>().map(|s| s.done_seq),
        );
        // The view and the preview are rebuilt only when something changed
        if self.cached.as_ref().is_some_and(|c| c.key == key) {
            return;
        }
        // Without the services there is nothing to show yet
        let Some(env) = view.get::<UploadEnv>() else {
            return;
        };
        let config = sx_sharex_json::from_value::<Value>(&env.0.config.view()).unwrap_or(Value::Null);
        let preview = env
            .0
            .hosts
            .as_ref()
            .map(|h| h.s3_preview_url())
            .unwrap_or_default();
        self.cached = Some(Cached { key, config, preview });
    }

    /// Takes in the account and page steps that ended since the last frame.
    fn follow_outcomes(&mut self, view: &ReadView) {
        // Without the state there is nothing to follow
        let Some(state) = view.get::<UploadState>() else {
            // Nothing ended yet
            return;
        };
        // An account step not seen before
        if let Some(outcome) = state.account.as_ref().filter(|o| o.seq > self.seen_account) {
            self.seen_account = outcome.seq;
            self.account_ended(outcome);
        }
        // A page step not seen before
        if let Some(outcome) = state.dest.as_ref().filter(|o| o.seq > self.seen_dest) {
            self.seen_dest = outcome.seq;
            let folders = view
                .get::<UploadEnv>()
                .and_then(|e| e.0.folders.lock().ok().map(|f| f.clone()))
                .unwrap_or_default();
            self.step_ended(outcome, folders);
        }
    }

    /// An account step ended: the card shows its failure, a completed code is forgotten, the browser wait is over.
    fn account_ended(&mut self, outcome: &AccountOutcome) {
        let card = self.local.accounts.entry(outcome.member.clone()).or_default();
        card.waiting = false;
        card.message = outcome
            .message
            .clone()
            .filter(|_| !outcome.ok)
            .unwrap_or_default();
        // A completed code is not kept
        if outcome.action == "complete" && outcome.ok {
            card.code.clear();
        }
    }

    /// A page step ended: a login shows its failure (or opens the MEGA prompt), a listing fills the browser.
    fn step_ended(&mut self, outcome: &DestOutcome, folders: Vec<Folder>) {
        let failure = outcome
            .message
            .clone()
            .filter(|_| !outcome.ok)
            .unwrap_or_default();
        // Original: error -26 opens "Enter current two-factor authentication code" and logs in again
        if outcome.needs_code {
            self.local.two_factor = Some(String::new());
        }
        // The prompt replaces the failure text while MEGA asks for the code
        let note = if outcome.needs_code {
            String::new()
        } else {
            failure.clone()
        };
        self.local.notes.insert(outcome.page.clone(), note);
        // The password of puush and LobFile is only for this login: it never stays in the window
        if outcome.action == "login" && outcome.ok {
            self.local
                .credentials
                .entry(outcome.page.clone())
                .and_modify(|c| c.password.clear());
        }
        // A folder listing fills its browser; the album and device lists live in the settings
        if outcome.action == "list" && matches!(outcome.page.as_str(), "onedrive" | "box" | "mega") {
            // The browser shows the folders of the listing, or none after a failure
            let browser = self.local.browsers.entry(outcome.page.clone()).or_default();
            // A failed listing leaves the browser empty
            browser.items = Some(if outcome.ok { folders } else { Vec::new() });
            browser.message = failure;
        }
    }

    /// Turns what the user did this frame into commands and changes of the window's own state.
    fn apply(&mut self, actions: Vec<Action>, cx: &mut WindowCx<'_>) {
        // One action at a time, in the order they were drawn
        for action in actions {
            // One arm per kind of action
            match action {
                Action::Go(id) => self.go(&id),
                Action::Set(path, value) => {
                    cx.intents
                        .push(run("upload.config.set", json!({ "path": path, "value": value })));
                }
                Action::Run(cmd, params) => self.run_command(cmd, params, cx),
                Action::List {
                    path,
                    class,
                    op,
                    items,
                } => self.edit_list(&path, class, &op, &items, cx),
                Action::ResetFolder { path, class } => {
                    // The class default is the root folder
                    let root = sx_config::default_value(class)
                        .ok()
                        .and_then(|v| sx_sharex_json::from_value::<Value>(&v).ok())
                        .unwrap_or_else(|| json!({}));
                    cx.intents
                        .push(run("upload.config.set", json!({ "path": path, "value": root })));
                }
                Action::PickFolder { path, class, folder } => {
                    // The picked folder is highlighted and stored
                    if let Some(service) = super::logic::browsable(class) {
                        self.local
                            .browsers
                            .entry(service.to_owned())
                            .or_default()
                            .highlighted = Some(folder.id.clone());
                    }
                    cx.intents.push(run(
                        "upload.config.set",
                        json!({ "path": path, "value": stored_folder(class, &folder) }),
                    ));
                }
                Action::Browse(service, step) => self.browse(service, step, cx),
                Action::TwoFactor(code) => {
                    self.local.two_factor = None;
                    // Only OK logs in again, with the code
                    if let Some(code) = code {
                        cx.intents
                            .push(run("upload.dest.login", json!({ "page": "mega", "code": code })));
                    }
                }
            }
        }
    }

    /// Runs a command, with the bookkeeping of the cards that wait for its answer.
    fn run_command(&mut self, cmd: &'static str, params: Value, cx: &mut WindowCx<'_>) {
        // The browser flow shows its wait until the step ends
        if cmd == "upload.account.connect" {
            let member = params["member"].as_str().unwrap_or_default().to_owned();
            let card = self.local.accounts.entry(member).or_default();
            card.waiting = true;
            card.message.clear();
        }
        cx.intents.push(run(cmd, params));
    }

    /// Add, Duplicate or Remove on a list: the new list is written whole.
    fn edit_list(&mut self, path: &str, class: &str, op: &ListOp, items: &[Value], cx: &mut WindowCx<'_>) {
        let id = self.list_id(path);
        // The new list and the position to select afterwards
        let (list, selected) = match op {
            // A new default item at the end, selected
            ListOp::Add => (appended(items, default_item(class)), items.len()),
            // A copy of the item with " (copy)" after its name, selected
            ListOp::Duplicate(at) => {
                let name = items
                    .get(*at)
                    .map(|i| super::logic::item_label(i, *at))
                    .unwrap_or_default();
                let copy = items.get(*at).map(|i| {
                    duplicate_of(
                        i,
                        &cx.i18n.tr_args(
                            "dest-list-copy",
                            &[("name", sx_contracts::message::MessageArg::Text(name))],
                            None,
                        ),
                    )
                });
                (appended(items, copy.unwrap_or(Value::Null)), items.len())
            }
            // Without the item; the one before it is selected
            ListOp::Remove(at) => (without(items, *at), at.saturating_sub(1)),
        };
        self.local.lists.insert(id, selected);
        cx.intents
            .push(run("upload.config.set", json!({ "path": path, "value": list })));
    }

    /// The control id the selection of the list at `path` is kept under.
    fn list_id(&self, path: &str) -> String {
        // The card control of this list on the page on show
        self.cards
            .iter()
            .flat_map(|c| c.controls.iter())
            .find(|c| c.path.as_deref() == Some(path))
            .map(|c| c.id.clone())
            .unwrap_or_else(|| path.to_owned())
    }

    /// Moves a folder browser and lists the folder it lands on.
    fn browse(&mut self, service: &'static str, step: Step, cx: &mut WindowCx<'_>) {
        // The move changes the path; the highlight goes with it
        let browser = self.local.browsers.entry(service.to_owned()).or_default();
        step_path(browser, step);
        browser.highlighted = None;
        let parent = browser.path.last().map(|f| f.id.clone()).unwrap_or_default();
        cx.intents.push(run(
            "upload.dest.list",
            json!({ "page": service, "parentId": parent }),
        ));
    }
}

/// The new path of a browser after a move.
fn step_path(browser: &mut Browser, step: Step) {
    // One move per button
    match step {
        Step::Refresh => {}
        // Into the highlighted folder (nothing without one)
        Step::Open => {
            let into = browser.items.as_ref().and_then(|items| {
                items
                    .iter()
                    .find(|f| browser.highlighted.as_deref() == Some(f.id.as_str()))
                    .cloned()
            });
            browser.path.extend(into);
        }
        // One folder up
        Step::Back => {
            browser.path.pop();
        }
        // Back to the root
        Step::Root => browser.path.clear(),
    }
}

/// A new item of a list class: its defaults.
fn default_item(class: &str) -> Value {
    sx_config::default_value(class)
        .ok()
        .and_then(|v| sx_sharex_json::from_value::<Value>(&v).ok())
        .unwrap_or_else(|| json!({}))
}

impl WindowContent for DestinationSettingsWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        self.follow_nav(cx.view);
        self.follow_outcomes(cx.view);
        self.refresh(cx.view);
        // Until the services answer, the window shows nothing
        let Some(cached) = self.cached.as_ref() else {
            return;
        };
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            config: &cached.config,
            cards: &self.cards,
            preview: &cached.preview,
        };
        self.local.busy = cx.view.get::<UploadState>().is_some_and(|s| s.running > 0);
        let actions = show_destinations(ui, &draw, &mut self.local);
        self.apply(actions, cx);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let nav = view.get::<UploadState>()?.dest_nav.as_ref()?;
        // A request already followed leaves the window to the user
        (nav.seq != self.seen_nav).then_some(true)
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder.with_title(TITLE)
    }
}
