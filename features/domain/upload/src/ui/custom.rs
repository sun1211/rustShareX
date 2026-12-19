//! Connects the custom uploader drawing to the shell (S-CU-01, window kind `custom-uploader-settings`): reads the library, keeps the
//! window's own state (search, tab, dialogs, key-value rows, status line), follows how an import and a test ended, and turns every
//! action of the user into a command, a picker or a change of its own state.
//!
//! Original: `CustomUploaderSettingsWindow` + `CustomUploaderSettingsViewModel`. Ported from: `$TS custom-uploader-settings.tsx`.
//!
//! Deviations from `$TS`, each labelled where it happens: the pickers are the platform's (the browser's file input and download are
//! not available); the test runs as a job so the window stays alive while the host answers; the result of a test is a reduced
//! S-DEST-05 (link, errors and response text); the list rows are one line ("title · host"); `Update folder... (dev)` is not
//! built because `$TS` has no such feature.

use super::custom_kv::{ARGUMENTS, HEADERS, KvSpec, PARAMETERS};
use super::custom_logic::{
    GUIDE_URL, SAMPLE_EXPRESSION, SAMPLE_RESPONSE, SAMPLE_TEXT, dict_of, effective_of, needle_of, reformat,
    shown_items, sync_rows, text_of, text_or, text_patch,
};
use super::custom_model::{Action, Draw, Local, Overlay, Reformat, Section, Status};
use super::custom_render::show_custom;
use crate::custom::{ExportedFile, Library, Written};
use crate::state::{CustomOutcome, UploadDeps, UploadEnv, UploadState};
use egui::{Ui, ViewportBuilder};
use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_sharex_json::Value as Item;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_sxcu::DestinationFlag;

/// The title of the OS window (`configure` has no translations at hand, so this is the English text of the design).
const TITLE: &str = "ShareX - Custom uploader settings";

/// What one frame reads of the library.
struct Snapshot {
    /// Every uploader and the active one per type.
    library: Library,
    /// The uploader the editor shows (its position in the list).
    effective: Option<usize>,
    /// Its members.
    item: Option<Item>,
}

impl Snapshot {
    /// Reads the library and the uploader the editor shows.
    fn read(deps: &UploadDeps, selected: Option<usize>) -> Self {
        let library = deps.custom.library();
        let effective = effective_of(selected, &library);
        let item = effective.and_then(|i| deps.custom.get(i));
        Self {
            library,
            effective,
            item,
        }
    }

    /// Whether the uploader on show holds credentials.
    fn has_secrets(&self) -> bool {
        self.effective
            .and_then(|i| self.library.items.get(i))
            .is_some_and(|s| s.has_secrets)
    }

    /// Whether any uploader holds credentials.
    fn any_secrets(&self) -> bool {
        self.library.items.iter().any(|s| s.has_secrets)
    }
}

/// The custom uploader settings window (S-CU-01).
#[derive(Default)]
pub struct CustomUploaderSettingsWindow {
    local: Local,
    /// The number of the last import or test outcome taken in (`None` until the first frame).
    seen: Option<u64>,
}

/// A request to the kernel.
fn run(cmd: &str, params: Value) -> Intent {
    Intent::Run(Request::new(cmd, Origin::Ui).params(params))
}

/// The three key-value editors, in the order they are matched to the uploader.
const EDITORS: [KvSpec; 3] = [PARAMETERS, HEADERS, ARGUMENTS];

impl CustomUploaderSettingsWindow {
    /// Takes in the import or test that ended since the last frame.
    fn follow_outcome(&mut self, view: &ReadView, deps: &UploadDeps) {
        let outcome = view.get::<UploadState>().and_then(|s| s.custom.clone());
        // The first frame only learns where the counter stands: what ended before the window opened is not its own
        let seen = *self.seen.get_or_insert(outcome.as_ref().map_or(0, |o| o.seq));
        // Only an outcome not seen before counts
        let Some(outcome) = outcome.filter(|o| o.seq > seen) else {
            // Nothing new
            return;
        };
        self.seen = Some(outcome.seq);
        // One arm per kind of outcome
        match outcome.action.as_str() {
            "import" => self.import_ended(&outcome, deps),
            "test" => self.test_ended(&outcome, deps),
            _ => {}
        }
    }

    /// An import ended: files added reset the selection, a refusal says why.
    fn import_ended(&mut self, outcome: &CustomOutcome, deps: &UploadDeps) {
        // One arm per result
        match outcome.status.as_str() {
            // Files imported: select the first of the list again
            "imported" => {
                self.local.selected = None;
                self.local.status = Status::Imported(outcome.count);
            }
            // Nothing imported: the reason the last file was refused
            "refused" => {
                let reason = deps
                    .custom_last
                    .lock()
                    .ok()
                    .and_then(|mut last| last.import_error.take())
                    .unwrap_or_default();
                self.local.status = Status::Refused(reason);
            }
            _ => {}
        }
    }

    /// A test ended: the status line says how, and a test that ran shows what the host answered.
    fn test_ended(&mut self, outcome: &CustomOutcome, deps: &UploadDeps) {
        self.local.testing = false;
        let answer = deps.custom_last.lock().ok().and_then(|mut last| last.test.take());
        // One arm per result
        match outcome.status.as_str() {
            "completed" => self.local.status = Status::TestCompleted,
            "cancelled" => self.local.status = Status::TestCancelled,
            _ => self.local.status = Status::TestFailed,
        }
        // A test that did not run has nothing to show; one that ran opens its answer (S-DEST-05 in the original)
        if outcome.status != "cancelled" {
            self.local.overlay = answer.map(Overlay::Result);
        }
    }

    /// Matches the key-value rows to the uploader on show.
    fn sync_editors(&mut self, snap: &Snapshot) {
        let index = snap.effective.unwrap_or(0);
        // One editor per dictionary
        for spec in &EDITORS {
            let values = dict_of(snap.item.as_ref(), spec.key);
            sync_rows(self.local.kv.entry(spec.name).or_default(), index, values);
        }
    }

    /// Turns what the user did this frame into commands and changes of the window's own state.
    fn apply(&mut self, actions: Vec<Action>, cx: &mut WindowCx<'_>, deps: &UploadDeps, snap: &Snapshot) {
        // One action at a time, in the order they were drawn
        for action in actions {
            self.apply_one(action, cx, deps, snap);
        }
    }

    /// One action of the user.
    fn apply_one(&mut self, action: Action, cx: &mut WindowCx<'_>, deps: &UploadDeps, snap: &Snapshot) {
        // One arm per kind of action
        match action {
            Action::Select(index) => self.local.selected = Some(index),
            Action::New => self.create(cx, snap),
            Action::Import => self.import(cx, deps),
            Action::Duplicate => self.duplicate(cx, snap),
            Action::ExportSelected => self.export_selected(false, deps, snap),
            Action::Remove => self.remove(cx, snap),
            Action::ExportAll => self.export_all(false, deps, snap),
            Action::ClearAsk => self.local.overlay = Some(Overlay::Clear),
            Action::Guide => open_url(deps, GUIDE_URL),
            Action::Section(section) => self.show_section(section),
            Action::Patch(patch) => update(cx, snap, patch),
            Action::Reformat(mode) => reformat_data(cx, snap, mode),
            Action::SelectKind(flag, index) => select_kind(cx, flag, index),
            Action::Test(flag) => self.test(flag, cx, snap),
            Action::SyntaxOpen => self.open_syntax(snap),
            Action::SyntaxEdit { response, expression } => self.edit_syntax(response, expression),
            Action::TextTestEdit(text) => self.local.overlay = Some(Overlay::TextTest { text }),
            Action::TextTestRun(text) => self.run_text_test(text, cx, snap),
            Action::Secrets(confirmed) => self.answer_secrets(confirmed, deps, snap),
            Action::ClearAnswer(confirmed) => self.answer_clear(confirmed, cx),
            Action::CloseOverlay => self.local.overlay = None,
            Action::CopyResult(url) => cx.intents.push(Intent::CopyText(url)),
            Action::OpenResult(url) => open_url(deps, &url),
        }
    }

    /// Shows another tab; its editors start from the library's dictionaries again (the original mounts them anew).
    fn show_section(&mut self, section: Section) {
        self.local.section = section;
        self.local.kv.clear();
    }

    /// "New": a new uploader at the end, selected; the search is cleared so it shows.
    fn create(&mut self, cx: &mut WindowCx<'_>, snap: &Snapshot) {
        self.local.search.clear();
        self.local.selected = Some(snap.library.items.len());
        self.local.status = Status::Created;
        cx.intents.push(run("upload.custom.create", Value::Null));
    }

    /// "Duplicate": a copy at the end, selected.
    fn duplicate(&mut self, cx: &mut WindowCx<'_>, snap: &Snapshot) {
        // Nothing selected: nothing to copy
        let Some(index) = snap.effective else {
            return;
        };
        self.local.selected = Some(snap.library.items.len());
        self.local.status = Status::Duplicated;
        cx.intents
            .push(run("upload.custom.duplicate", json!({ "index": index })));
    }

    /// "Remove": the selected uploader goes; the selection is cleared.
    fn remove(&mut self, cx: &mut WindowCx<'_>, snap: &Snapshot) {
        // Nothing selected: nothing to remove
        let Some(index) = snap.effective else {
            return;
        };
        self.local.selected = None;
        self.local.status = Status::Removed;
        cx.intents
            .push(run("upload.custom.remove", json!({ "index": index })));
    }

    /// "Import...": asks which `.sxcu` files to read and imports them (how it went comes back as an outcome).
    fn import(&mut self, cx: &mut WindowCx<'_>, deps: &UploadDeps) {
        // Without the platform pieces there is no picker
        let Some(desktop) = deps.desktop.as_ref() else {
            return;
        };
        let files = desktop.pick_import();
        // A closed picker imports nothing
        if files.is_empty() {
            return;
        }
        let files: Vec<Value> = files
            .iter()
            .map(|f| json!({ "name": f.name, "text": f.text }))
            .collect();
        cx.intents
            .push(run("upload.custom.import", json!({ "files": files })));
    }

    /// "Export selected...": the warning about credentials first, then the library's checks, then the save dialog.
    fn export_selected(&mut self, confirmed: bool, deps: &UploadDeps, snap: &Snapshot) {
        // An uploader holding credentials warns first: the file will contain them (flow 09 §1, rebuild decision of `$TS`)
        if !confirmed && snap.has_secrets() {
            self.local.overlay = Some(Overlay::Secrets { all: false });
            return;
        }
        // The library's three checks decide whether there is a file at all
        match deps.custom.export_item(snap.effective.unwrap_or(usize::MAX)) {
            Err(reason) => self.local.status = Status::ExportRefused(reason),
            Ok(file) => self.save_export(deps, &file),
        }
    }

    /// Writes one exported file where the user says.
    fn save_export(&mut self, deps: &UploadDeps, file: &ExportedFile) {
        // Without the platform pieces there is no save dialog
        let Some(desktop) = deps.desktop.as_ref() else {
            return;
        };
        // One arm per way the save can end; a closed dialog changes nothing
        match desktop.save_export(file) {
            Written::Cancelled => {}
            Written::Failed => self.local.status = Status::ExportFailed,
            Written::Saved(_) => self.local.status = Status::ExportedOne(file.file_name.clone()),
        }
    }

    /// "Export all...": the warning about credentials first, then a folder dialog and one file per uploader.
    fn export_all(&mut self, confirmed: bool, deps: &UploadDeps, snap: &Snapshot) {
        // Any uploader holding credentials warns first, as for one uploader
        if !confirmed && snap.any_secrets() {
            self.local.overlay = Some(Overlay::Secrets { all: true });
            return;
        }
        // Without the platform pieces there is no folder dialog
        let Some(desktop) = deps.desktop.as_ref() else {
            return;
        };
        let files = deps.custom.export_all();
        // One arm per way the save can end; a closed dialog changes nothing
        match desktop.save_all(&files) {
            Written::Cancelled => {}
            Written::Failed => self.local.status = Status::ExportFailed,
            Written::Saved(count) => self.local.status = Status::ExportedAll(count),
        }
    }

    /// The answer of the warning about credentials: Continue runs the export it stopped, Cancel exports nothing.
    fn answer_secrets(&mut self, confirmed: bool, deps: &UploadDeps, snap: &Snapshot) {
        let all = matches!(self.local.overlay, Some(Overlay::Secrets { all: true }));
        self.local.overlay = None;
        // Cancel exports nothing
        if !confirmed {
            return;
        }
        // The warning remembers which export asked
        if all {
            self.export_all(true, deps, snap);
        } else {
            self.export_selected(true, deps, snap);
        }
    }

    /// The answer of "Remove all custom uploaders?".
    fn answer_clear(&mut self, confirmed: bool, cx: &mut WindowCx<'_>) {
        self.local.overlay = None;
        // Only Yes removes
        if confirmed {
            self.local.selected = None;
            self.local.status = Status::Cleared;
            cx.intents.push(run("upload.custom.clear", Value::Null));
        }
    }

    /// A Test button: the text test asks for its text first, the others run at once.
    fn test(&mut self, flag: DestinationFlag, cx: &mut WindowCx<'_>, snap: &Snapshot) {
        // The text test asks for the text first (Original: Text upload window "ShareX text upload test")
        if flag == DestinationFlag::TextUploader {
            self.local.overlay = Some(Overlay::TextTest {
                text: SAMPLE_TEXT.to_owned(),
            });
            // The test runs when the dialog answers
            return;
        }
        self.start_test(flag, None, cx, snap);
    }

    /// The text test with the text the user typed.
    fn run_text_test(&mut self, text: String, cx: &mut WindowCx<'_>, snap: &Snapshot) {
        self.local.overlay = None;
        self.start_test(DestinationFlag::TextUploader, Some(text), cx, snap);
    }

    /// Starts a test of the active uploader of a type. Deviation from `$TS`: it runs as a job (`upload.custom.runTest`), so the
    /// window keeps drawing "Testing {0}..." while the host answers instead of freezing with the UI thread.
    fn start_test(
        &mut self,
        flag: DestinationFlag,
        text: Option<String>,
        cx: &mut WindowCx<'_>,
        snap: &Snapshot,
    ) {
        // The uploader to test is the active one of the type; the window shows its name while the job runs
        let index = snap.library.selected(flag);
        let name = snap
            .library
            .items
            .get(index)
            .map(|i| i.title.clone())
            .unwrap_or_default();
        self.local.testing = true;
        self.local.status = Status::Testing(name);
        cx.intents.push(run(
            "upload.custom.runTest",
            json!({ "kind": flag.name(), "index": index, "text": text }),
        ));
    }

    /// Opens S-CU-01a over the uploader's Result URL (the sample's link while it is empty).
    fn open_syntax(&mut self, snap: &Snapshot) {
        let url = text_of(snap.item.as_ref(), "URL");
        let expression = text_or_sample(&url);
        self.local.overlay = Some(Overlay::Syntax {
            response: SAMPLE_RESPONSE.to_owned(),
            expression,
        });
    }

    /// The texts of S-CU-01a changed.
    fn edit_syntax(&mut self, response: String, expression: String) {
        // Only the overlay has these boxes
        if matches!(self.local.overlay, Some(Overlay::Syntax { .. })) {
            self.local.overlay = Some(Overlay::Syntax { response, expression });
        }
    }
}

/// The expression S-CU-01a starts with: the Result URL, or the sample's while it is empty.
fn text_or_sample(url: &str) -> String {
    // An empty Result URL shows the sample expression
    if url.is_empty() {
        SAMPLE_EXPRESSION.to_owned()
    } else {
        url.to_owned()
    }
}

/// Writes members of the selected uploader.
fn update(cx: &mut WindowCx<'_>, snap: &Snapshot, patch: Value) {
    // No uploader selected: nothing to change
    if let Some(index) = snap.effective {
        cx.intents.push(run(
            "upload.custom.update",
            json!({ "index": index, "patch": patch }),
        ));
    }
}

/// Beautify or Minify of the request data; text that cannot be reformatted stays as it is.
fn reformat_data(cx: &mut WindowCx<'_>, snap: &Snapshot, mode: Reformat) {
    let body = text_or(snap.item.as_ref(), "Body", "None");
    let data = text_of(snap.item.as_ref(), "Data");
    // Only text that parses is replaced
    if let Some(text) = reformat(&body, &data, mode) {
        update(cx, snap, text_patch("Data", &text));
    }
}

/// Makes an uploader the active one of a destination type.
fn select_kind(cx: &mut WindowCx<'_>, flag: DestinationFlag, index: usize) {
    cx.intents.push(run(
        "upload.custom.select",
        json!({ "kind": flag.name(), "index": index }),
    ));
}

/// Opens a link in the browser (nothing happens without the platform pieces).
fn open_url(deps: &UploadDeps, url: &str) {
    // Without the platform pieces there is no browser
    if let Some(desktop) = deps.desktop.as_ref() {
        desktop.open_url(url);
    }
}

/// The result of S-CU-01a's expression over its sample response, while the overlay is open.
fn syntax_result_of(local: &Local, deps: &UploadDeps) -> String {
    // Only the overlay shows a result
    match &local.overlay {
        Some(Overlay::Syntax { response, expression }) => deps.custom.test_syntax(response, expression),
        _ => String::new(),
    }
}

impl WindowContent for CustomUploaderSettingsWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Until the services answer, the window shows nothing
        let Some(env) = cx.view.get::<UploadEnv>() else {
            return;
        };
        let deps = &env.0;
        self.follow_outcome(cx.view, deps);
        let snap = Snapshot::read(deps, self.local.selected);
        self.sync_editors(&snap);
        let needle = needle_of(&self.local.search);
        let shown = shown_items(&snap.library, &needle);
        let syntax_result = syntax_result_of(&self.local, deps);
        // Copied so the drawing can borrow the window's state mutably
        let status = self.local.status.clone();
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            library: &snap.library,
            shown: &shown,
            filtered: !needle.is_empty(),
            testing: self.local.testing,
            status: &status,
            effective: snap.effective,
            summary: snap.effective.and_then(|i| snap.library.items.get(i)),
            item: snap.item.as_ref(),
            syntax_result: &syntax_result,
        };
        let actions = show_custom(ui, &draw, &mut self.local);
        // What was asked runs at the start of the next frame, so that frame has to come
        if !actions.is_empty() {
            sx_ui_kit::repaint::for_intent(ui.ctx());
        }
        self.apply(actions, cx, deps, &snap);
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        // The design's minimum size 900 x 620 has no field in `ViewportSpec` yet: it follows with plan Stage F (F1)
        builder.with_title(TITLE)
    }
}
