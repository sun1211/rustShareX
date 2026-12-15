//! The customised editor toolbar is saved with the settings and the next start shows it (plan E3, gap G9).
//!
//! Spec (all cited from `$TS` = commit `6f1119d1`, and the original ShareX 21 beside it):
//!
//! * Where: `ImageEditorOptions.ToolbarItems`, a list of `{ Id, BeginGroup, IsVisible, Hotkey }`
//!   (original `ImageEditorToolbarItemOptions.cs:28-34`; `$TS packages/core/src/domain/models/generated/settings.ts:3064-3072`).
//!   In the settings document it sits at `DefaultTaskSettings.ToolsSettings.ImageEditorOptions.ToolbarItems`
//!   (`$TS apps/desktop/e2e/editor-tools.test.ts:90`).
//! * What: every item in toolbar order, hidden ones too: `toolbarToOptions` = `items.map(item => ({ id, beginGroup,
//!   isVisible: !isVisibilityEditable || isVisible, hotkey: isHotkeyEditable ? hotkey.trim() : "" }))`
//!   (`$TS packages/core/src/features/editor/tools.ts:110-112`; original `ToolbarCustomizationItemViewModel.ToOptions`, lines 202-211).
//! * When: OK in the customisation dialog (`$TS toolbar-customization.tsx:133` `onChange(toolbarToOptions(saved))`; original
//!   `MainViewModel.ToolbarCustomization.cs:63` `ApplyToolbarCustomizationItems(items, persist: true)`). Cancel leaves the saved
//!   toolbar alone (`$TS apps/desktop/e2e/cov-e-editor-panels.test.ts:251`).
//! * Reset: `toolbar-customization.tsx:95` `setDraft(createDefaultToolbar())`; OK then stores that default list
//!   (`$TS apps/desktop/e2e/editor-tool-matrix.test.ts:571-577`).
//! * Restart: the editor reads the stored list when it opens, `core.setToolbar(createToolbarFromOptions(options.toolbarItems))`
//!   (`$TS packages/ui-dom/src/editor/use-editor-options.ts:19`). `createToolbarFromOptions`
//!   (`$TS tools.ts:86-108`; original `CreateFromOptions`, lines 218-243): nothing stored means the default toolbar; stored items
//!   with a known id come first in stored order (ids match without regard to case); unknown ids are dropped; every definition
//!   the list did not mention is appended with its defaults (`$TS packages/core/test/editor/editor-core.test.ts:805-809`).
//!
//! The editor window, the hub and the options hook are the real ones the desktop app wires; the settings document is the real
//! catalog on native files in a temporary personal folder; a restart is a second `compose` on the same folder. Only the OS side
//! of the editor host (files, dialogs, clipboard, printer, network) is the fake. The tests live here because the write needs the
//! settings document and the window, which no feature crate can see together.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::editor_host::settings_hook;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_editor::background::BackgroundHost;
use sx_feature_editor::host::{EditorHost, EditorPlatform, EditorServices};
use sx_feature_editor::hub::{EditorHub, SessionRequest};
use sx_feature_editor::ui::EditorWindow;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::{ReadView, Request};
use sx_platform::bundle::Platform;
use sx_platform::fake::{
    MemoryFileSystem, MemorySecureStore, RecordingClipboard, RecordingPrinter, ReplayHttpClient,
    ScriptedDialogs,
};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;
use sx_raster::RgbaImage;
use sx_shell::intents::Intents;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// One toolbar item: id, begins a group, shown, hotkey. The default rows are the original's `ItemDefinitions`
/// (`ToolbarCustomizationItemViewModel.cs:48-73`): 23 items, a group starts at Select and at Crop.
type Row = (&'static str, bool, bool, &'static str);

/// The default toolbar of a fresh install, in order.
const DEFAULT_ROWS: [Row; 23] = [
    ("File", false, true, ""),
    ("Select", true, true, "V"),
    ("Rectangle", false, true, "R"),
    ("Ellipse", false, true, "E"),
    ("Line", false, true, "L"),
    ("Arrow", false, true, "A"),
    ("Freehand", false, true, "F"),
    ("Text", false, true, "T"),
    ("SpeechBalloon", false, true, "O"),
    ("Step", false, true, "N"),
    ("Image", false, true, "I"),
    ("Emoji", false, true, "J"),
    ("Cursor", false, true, "K"),
    ("Highlight", false, true, "H"),
    ("SmartEraser", false, true, "W"),
    ("Blur", false, true, "B"),
    ("Pixelate", false, true, "P"),
    ("Magnify", false, true, "M"),
    ("Spotlight", false, true, "S"),
    ("Crop", true, true, "C"),
    ("CutOut", false, true, "U"),
    ("Background", false, true, ""),
    ("ImageEffects", false, true, ""),
];

/// The toolbar after the user moved Ellipse above Rectangle, began a group at Line, hid Arrow and recorded G for Rectangle.
/// A hidden item keeps its hotkey in the stored list (`toolbarToOptions` only blanks hotkeys that cannot be edited).
const CUSTOM_ROWS: [Row; 23] = [
    ("File", false, true, ""),
    ("Select", true, true, "V"),
    ("Ellipse", false, true, "E"),
    ("Rectangle", false, true, "G"),
    ("Line", true, true, "L"),
    ("Arrow", false, false, "A"),
    ("Freehand", false, true, "F"),
    ("Text", false, true, "T"),
    ("SpeechBalloon", false, true, "O"),
    ("Step", false, true, "N"),
    ("Image", false, true, "I"),
    ("Emoji", false, true, "J"),
    ("Cursor", false, true, "K"),
    ("Highlight", false, true, "H"),
    ("SmartEraser", false, true, "W"),
    ("Blur", false, true, "B"),
    ("Pixelate", false, true, "P"),
    ("Magnify", false, true, "M"),
    ("Spotlight", false, true, "S"),
    ("Crop", true, true, "C"),
    ("CutOut", false, true, "U"),
    ("Background", false, true, ""),
    ("ImageEffects", false, true, ""),
];

/// What the toolbar row draws by default: a divider before each group except File's, then the history buttons after a divider.
const DEFAULT_DRAWN: [&str; 30] = [
    "tb-File",
    "|",
    "tb-Select",
    "tb-Rectangle",
    "tb-Ellipse",
    "tb-Line",
    "tb-Arrow",
    "tb-Freehand",
    "tb-Text",
    "tb-SpeechBalloon",
    "tb-Step",
    "tb-Image",
    "tb-Emoji",
    "tb-Cursor",
    "tb-Highlight",
    "tb-SmartEraser",
    "tb-Blur",
    "tb-Pixelate",
    "tb-Magnify",
    "tb-Spotlight",
    "|",
    "tb-Crop",
    "tb-CutOut",
    "tb-Background",
    "tb-ImageEffects",
    "|",
    "tb-undo",
    "tb-redo",
    "tb-delete",
    "tb-delete-all",
];

/// What the toolbar row draws for `CUSTOM_ROWS`: Ellipse before Rectangle, a divider before Line, no Arrow.
const CUSTOM_DRAWN: [&str; 30] = [
    "tb-File",
    "|",
    "tb-Select",
    "tb-Ellipse",
    "tb-Rectangle",
    "|",
    "tb-Line",
    "tb-Freehand",
    "tb-Text",
    "tb-SpeechBalloon",
    "tb-Step",
    "tb-Image",
    "tb-Emoji",
    "tb-Cursor",
    "tb-Highlight",
    "tb-SmartEraser",
    "tb-Blur",
    "tb-Pixelate",
    "tb-Magnify",
    "tb-Spotlight",
    "|",
    "tb-Crop",
    "tb-CutOut",
    "tb-Background",
    "tb-ImageEffects",
    "|",
    "tb-undo",
    "tb-redo",
    "tb-delete",
    "tb-delete-all",
];

/// A fresh empty personal folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharex-editor-toolbar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch");
    dir
}

/// The settings document as the file holds it: rows turned into `{ Id, BeginGroup, IsVisible, Hotkey }` objects.
fn stored(rows: &[Row]) -> Value {
    // One object per row, with the settings keys of `ImageEditorToolbarItemOptions`
    Value::Array(
        rows.iter()
            .map(|(id, group, visible, hotkey)| {
                json!({ "Id": id, "BeginGroup": group, "IsVisible": visible, "Hotkey": hotkey })
            })
            .collect(),
    )
}

/// A saved `ApplicationConfig.json` that holds only this toolbar list, as an earlier run would have left it.
fn leave_a_saved_toolbar(personal: &Path, list: &Value) {
    let document = json!({
        "DefaultTaskSettings": { "ToolsSettings": { "ImageEditorOptions": { "ToolbarItems": list } } }
    });
    std::fs::write(personal.join("ApplicationConfig.json"), document.to_string())
        .expect("write the settings file");
}

/// `ToolbarItems` as `ApplicationConfig.json` holds it; an empty list when the file or the member is missing.
fn saved_toolbar(personal: &Path) -> Value {
    // A missing file is "nothing saved yet"; any other read failure is a broken test setup
    let text = match std::fs::read_to_string(personal.join("ApplicationConfig.json")) {
        Ok(text) => text,
        // Nothing was saved yet
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return json!([]),
        Err(e) => panic!("ApplicationConfig.json is unreadable: {e}"),
    };
    let document: Value = serde_json::from_str(&text).expect("ApplicationConfig.json is JSON");
    // Three levels down; a missing level or member is an empty list
    document["DefaultTaskSettings"]["ToolsSettings"]["ImageEditorOptions"]["ToolbarItems"]
        .as_array()
        .map_or_else(|| json!([]), |list| Value::Array(list.clone()))
}

/// One run of the app: the real catalog on native files in `personal` with its settings loaded, and the editor options hook
/// the shell calls every frame (run once at start, which seeds the editor hub from the saved settings).
struct Run {
    composed: Composed,
    hook: FrameHook,
}

/// Starts the app on `personal` the way the shell does: compose, load the settings, first frame of the hooks.
fn start(personal: &Path) -> Run {
    let mut platform = Platform::unsupported(Arc::new(NativeFileSystem), Arc::new(NativePaths::detect()));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let mut composed = compose(platform, personal, &|_| None).expect("compose");
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    let mut hook = settings_hook(composed.editor.clone());
    // The first frame with settings seeds the editor hub from the saved document
    hook(&mut composed.dispatcher);
    Run { composed, hook }
}

impl Run {
    /// One shell frame of the editor options hook: what the window announced becomes settings writes.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// Saves the application settings to their file now.
    fn save_settings(&mut self) {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.save", Origin::Ui).params(json!({ "kind": "application" })))
            .expect("save");
    }
}

/// Fixed save path; the toolbar tests never save a picture.
struct Services;

impl EditorServices for Services {
    fn default_save_path(&self, _width: u32, _height: u32) -> String {
        "/shots/pattern.png".to_owned()
    }

    fn pin(&self, _image: &RgbaImage) -> bool {
        true
    }

    fn upload(&self, _png: &[u8]) {}

    fn print(&self, _png: &[u8]) {}
}

/// No wallpaper, no picker.
struct NoBackground;

impl BackgroundHost for NoBackground {
    fn offers_wallpaper(&self) -> bool {
        false
    }

    fn read_wallpaper(&self) -> Option<(RgbaImage, sx_beautify::WallpaperLayout)> {
        None
    }

    fn pick_image(&self) -> Option<(String, RgbaImage)> {
        None
    }
}

/// The editor window and what the shell hands it each frame.
struct Rig {
    window: EditorWindow,
    theme: Theme,
    i18n: I18n,
    view: ReadView,
    intents: Intents,
}

impl Rig {
    /// One frame of the window, as the shell draws it.
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &self.view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
    }
}

/// Opens a standalone editor session on a small picture and draws the window connected to the app's own editor hub.
fn open_editor(run: &Run) -> Harness<'static, Rig> {
    let platform = EditorPlatform {
        fs: Arc::new(MemoryFileSystem::new()),
        dialogs: Arc::new(ScriptedDialogs::new()),
        clipboard: Arc::new(RecordingClipboard::new()),
        printer: Arc::new(RecordingPrinter::new()),
        http: Arc::new(ReplayHttpClient::new(Vec::new())),
    };
    let host = Arc::new(EditorHost::new(platform, Arc::new(Services)));
    let hub: EditorHub = run.composed.editor.clone();
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
        .unwrap();
    // The e2e probe lets a test open the customisation dialog (`editor.core` op "customize")
    hub.enable_probe();
    hub.open(SessionRequest {
        image: Some(RgbaImage::new(40, 30, vec![200; 40 * 30 * 4]).unwrap()),
        ..SessionRequest::default()
    });
    let rig = Rig {
        window: EditorWindow::connected(false, hub, host, Arc::new(NoBackground)),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
        view: run.composed.dispatcher.view(),
        intents: Intents::default(),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    // The canvas asks for a frame after every input, so the harness runs a fixed number of frames
    h.run_steps(3);
    h
}

/// Whether a widget with this id is on screen.
fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Clicks the widget with this id and lets the window answer.
fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(3);
}

/// What the toolbar row draws, left to right: tool and panel buttons by id, `|` for a divider.
fn drawn_toolbar(h: &Harness<'_, Rig>) -> Vec<String> {
    h.query_all_by(|n| {
        let id = n.author_id();
        id.is_some_and(|i| i.starts_with("tb-") || i == "editor-toolbar-separator")
    })
    .map(|n| {
        // A divider between groups, a button by its id
        match n.accesskit_node().author_id() {
            Some("editor-toolbar-separator") => "|".to_owned(),
            Some(id) => id.to_owned(),
            None => String::new(),
        }
    })
    .collect()
}

/// The items the editor holds, hidden ones too: id, begins a group, shown, hotkey.
fn editor_items(h: &mut Harness<'_, Rig>) -> Vec<(String, bool, bool, String)> {
    h.state_mut()
        .window
        .state_mut()
        .core
        .toolbar_items()
        .iter()
        .map(|i| (i.id.clone(), i.begin_group, i.is_visible, i.hotkey.clone()))
        .collect()
}

/// Rows as owned values, for comparing with `editor_items`.
fn owned(rows: &[Row]) -> Vec<(String, bool, bool, String)> {
    rows.iter()
        .map(|(id, group, visible, hotkey)| ((*id).to_owned(), *group, *visible, (*hotkey).to_owned()))
        .collect()
}

/// A list of expected ids as owned strings.
fn strings(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// Opens the customisation dialog (S-ED-08) the way the e2e probe does.
fn open_dialog(h: &mut Harness<'_, Rig>, hub: &EditorHub) {
    hub.push_command(json!({ "op": "customize" }));
    h.run_steps(3);
    // The dialog is up when its OK button is
    assert!(has(h, "tbc-save"), "the customisation dialog did not open");
}

/// The user's edits of the example: Ellipse above Rectangle, a group at Line, Arrow hidden, G recorded for Rectangle.
fn customise(h: &mut Harness<'_, Rig>) {
    click(h, "tbc-up-Ellipse");
    click(h, "tbc-group-Line");
    click(h, "tbc-visible-Arrow");
    // The hotkey box records the next key press while it has the focus (a kittest click does not move the focus there)
    h.get_by(|n| n.author_id() == Some("tbc-hotkey-Rectangle"))
        .focus();
    h.run_steps(2);
    h.key_press(egui::Key::G);
    h.run_steps(3);
    // The box shows what was recorded
    let shown = h
        .get_by(|n| n.author_id() == Some("tbc-hotkey-Rectangle"))
        .accesskit_node()
        .label()
        .unwrap_or_default();
    assert!(shown.contains('G'), "the hotkey box did not record G: {shown:?}");
}

/// Covers: [F-ED-30][S-ED-08][FS-14-07]
/// Spec: nothing stored means the default toolbar (`createToolbarFromOptions`: "Nothing stored: the default toolbar").
#[test]
fn nothing_saved_shows_the_default_toolbar() {
    let personal = scratch("default");
    let run = start(&personal);
    let mut h = open_editor(&run);
    // The editor draws the 23 default items, groups split at Select and Crop
    assert_eq!(drawn_toolbar(&h), strings(&DEFAULT_DRAWN), "the drawn toolbar");
    assert_eq!(editor_items(&mut h), owned(&DEFAULT_ROWS), "the editor's items");
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-ED-30][S-ED-08][FS-14-07]
/// Bug (G9): the saved toolbar lived in the window only, so the next start showed the default one again.
/// Scenario: customise, OK; the settings document gets the whole list; a new start shows exactly that toolbar.
#[test]
fn a_customised_toolbar_is_saved_and_the_next_start_shows_it() {
    let personal = scratch("round-trip");
    // 1. First run: customise and press OK
    let mut run = start(&personal);
    let mut h = open_editor(&run);
    let hub = run.composed.editor.clone();
    open_dialog(&mut h, &hub);
    customise(&mut h);
    click(&mut h, "tbc-save");
    // The dialog closed and the editor follows at once
    assert!(!has(&h, "tbc-save"), "OK closes the dialog");
    assert_eq!(
        drawn_toolbar(&h),
        strings(&CUSTOM_DRAWN),
        "the toolbar right after OK"
    );
    // 2. The options hook writes it into the settings, and the file gets it
    run.frame();
    run.save_settings();
    assert_eq!(
        saved_toolbar(&personal),
        stored(&CUSTOM_ROWS),
        "ImageEditorOptions.ToolbarItems in ApplicationConfig.json"
    );
    // 3. Restart: a new app on the same folder, a new editor
    drop(h);
    drop(run);
    let run = start(&personal);
    let mut h = open_editor(&run);
    assert_eq!(
        drawn_toolbar(&h),
        strings(&CUSTOM_DRAWN),
        "the toolbar after a restart"
    );
    assert_eq!(
        editor_items(&mut h),
        owned(&CUSTOM_ROWS),
        "the items after a restart"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-ED-30][S-ED-08][FS-14-07]
/// Spec: Cancel leaves the saved toolbar alone; the draft never reaches the editor or the settings.
#[test]
fn cancelling_the_dialog_changes_nothing() {
    let personal = scratch("cancel");
    let mut run = start(&personal);
    let mut h = open_editor(&run);
    let hub = run.composed.editor.clone();
    run.frame();
    let before = saved_toolbar(&personal);
    // Edit the draft, then cancel
    open_dialog(&mut h, &hub);
    click(&mut h, "tbc-up-Ellipse");
    click(&mut h, "tbc-visible-Arrow");
    click(&mut h, "tbc-cancel");
    assert!(!has(&h, "tbc-save"), "Cancel closes the dialog");
    // The editor still shows the default toolbar and the settings did not move
    assert_eq!(
        drawn_toolbar(&h),
        strings(&DEFAULT_DRAWN),
        "the toolbar after Cancel"
    );
    run.frame();
    run.save_settings();
    assert_eq!(saved_toolbar(&personal), before, "Cancel writes nothing");
    // A restart shows the default toolbar too
    drop(h);
    drop(run);
    let run = start(&personal);
    let h = open_editor(&run);
    assert_eq!(
        drawn_toolbar(&h),
        strings(&DEFAULT_DRAWN),
        "the toolbar after a restart"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-ED-30][S-ED-08][FS-14-07]
/// Spec: Reset puts the default items in the draft; OK stores that whole default list, and the next start shows the default.
#[test]
fn reset_then_ok_saves_the_default_toolbar() {
    let personal = scratch("reset");
    // A customised toolbar was saved by an earlier run
    leave_a_saved_toolbar(&personal, &stored(&CUSTOM_ROWS));
    let mut run = start(&personal);
    let mut h = open_editor(&run);
    let hub = run.composed.editor.clone();
    open_dialog(&mut h, &hub);
    click(&mut h, "tbc-reset");
    click(&mut h, "tbc-save");
    // The settings now hold the 23 default items, not an empty list and not the customised one
    run.frame();
    run.save_settings();
    assert_eq!(
        saved_toolbar(&personal),
        stored(&DEFAULT_ROWS),
        "ImageEditorOptions.ToolbarItems after Reset and OK"
    );
    // A restart shows the default toolbar
    drop(h);
    drop(run);
    let run = start(&personal);
    let h = open_editor(&run);
    assert_eq!(
        drawn_toolbar(&h),
        strings(&DEFAULT_DRAWN),
        "the toolbar after a restart"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-ED-30][S-ED-08][FS-14-07]
/// Spec (`CreateFromOptions`): stored items with a known id come first in stored order, ids match without regard to case,
/// an unknown id is dropped, and every definition the list did not mention follows with its defaults.
/// Scenario: the file holds `blur` (hidden, Q, group) and `Nope` only.
#[test]
fn a_saved_list_with_an_unknown_id_and_missing_items_is_completed() {
    let personal = scratch("unknown");
    leave_a_saved_toolbar(
        &personal,
        &json!([
            { "Id": "blur", "BeginGroup": true, "IsVisible": false, "Hotkey": "Q" },
            { "Id": "Nope", "BeginGroup": false, "IsVisible": true, "Hotkey": "" }
        ]),
    );
    let run = start(&personal);
    let mut h = open_editor(&run);
    // Blur first with its stored settings, then the other 22 definitions in default order; Nope is gone
    let mut expected: Vec<Row> = vec![("Blur", true, false, "Q")];
    expected.extend(DEFAULT_ROWS.iter().filter(|r| r.0 != "Blur"));
    assert_eq!(editor_items(&mut h), owned(&expected), "the editor's items");
    // Blur is hidden, so the row is the default one without it
    let drawn = drawn_toolbar(&h);
    assert!(
        !drawn.contains(&"tb-Blur".to_owned()),
        "a hidden item is not drawn: {drawn:?}"
    );
    assert!(
        drawn.contains(&"tb-Ellipse".to_owned()),
        "an item the list did not mention is drawn: {drawn:?}"
    );
    let _ = std::fs::remove_dir_all(&personal);
}
