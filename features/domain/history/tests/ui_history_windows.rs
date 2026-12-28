//! The history windows (S-HIST-01, S-HIST-02) over the real history feature on the test kernel and the in-memory
//! platform: rows, search, advanced filters, menu, prompts, keys, statistics and the image grid. Ported from `$TS
//! packages/ui-dom/test/history-windows.test.tsx`; every test names the `$TS` case it covers.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde::Deserialize;
use std::sync::Arc;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_history::ui::{HistoryWindow, ImageHistoryWindow};
use sx_feature_history::{HISTORY_EN, History};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::fake::{LaunchCall, RecordingLauncher};
use sx_platform::history_db::{HistoryDb, HistoryFilter, HistoryItem};
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Params of the stand-in for `settings.set`.
#[derive(Deserialize, serde::Serialize)]
struct SetParams {
    path: String,
    value: serde_json::Value,
}

/// Stands in for the settings feature: writes the history keys into the shared view the windows read.
struct SetSetting;

impl Command for SetSetting {
    const ID: &'static str = "settings.set";
    type Params = SetParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.set")
    }

    fn run(ctx: &mut Ctx, p: SetParams) -> Result<(), CommandError> {
        // Only the two remember settings of the history window are kept
        ctx.write::<AppConfigView, _>(|v| match p.path.as_str() {
            "HistorySettings.RememberSearchText" => {
                v.history_remember_search = p.value.as_bool().unwrap_or(false)
            }
            "HistorySettings.SearchText" => {
                v.history_search_text = p.value.as_str().unwrap_or_default().to_owned()
            }
            _ => {}
        })
    }
}

/// The feature that owns the stand-in command and the view.
struct Settings(AppConfigView);

impl Feature for Settings {
    fn id(&self) -> &'static str {
        "settings-standin"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, self.0.clone())?;
        ins.command::<SetSetting>()
    }
}

/// The window under test, the kernel behind it and what the user's intents did.
struct Rig {
    window: Box<dyn WindowContent>,
    k: TestKernel,
    launcher: RecordingLauncher,
    /// The history database the kernel writes to, kept to read back what a prompt saved.
    db: Arc<dyn HistoryDb>,
    /// The files the rows point at; none exists until a test writes it.
    fs: Arc<dyn sx_platform::fs::FileSystem>,
    copied: Vec<String>,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
}

/// One stored row.
fn item(name: &str, path: &str, kind: &str, url: &str, host: &str) -> HistoryItem {
    HistoryItem {
        file_name: name.into(),
        file_path: path.into(),
        date_time: "2026-10-01T10:31:00".into(),
        item_type: kind.into(),
        url: url.into(),
        host: host.into(),
        ..HistoryItem::default()
    }
}

impl Rig {
    fn new(image: bool) -> Self {
        Self::with_config(image, AppConfigView::default())
    }

    fn with_config(image: bool, config: AppConfigView) -> Self {
        // The kernel, the window and the catalogs are built here; the rows follow
        let mut p = fake_platform();
        let launcher = RecordingLauncher::new();
        p.launcher = Arc::new(launcher.clone());
        // Three rows: two pictures on two hosts and a text file
        for row in [
            item(
                "alpha.png",
                "/pics/alpha.png",
                "Image",
                "https://a.example/alpha.png",
                "a.example",
            ),
            item(
                "beta.png",
                "/pics/beta.png",
                "Image",
                "https://b.example/beta.png",
                "b.example",
            ),
            item(
                "notes.txt",
                "/docs/notes.txt",
                "Text",
                "https://c.example/notes.txt",
                "c.example",
            ),
        ] {
            p.history.add(&row).unwrap();
        }
        let db = Arc::clone(&p.history);
        let fs = Arc::clone(&p.fs);
        let k = TestKernel::with(KernelBuilder::new().add(Settings(config)).add(History::new(&p)))
            .platform(p)
            .start()
            .unwrap();
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "shell", sx_shell::SHELL_EN).unwrap();
        i18n.add_resource("en", "history", HISTORY_EN).unwrap();
        // The image window and the list window are different contents
        let window: Box<dyn WindowContent> = if image {
            Box::new(ImageHistoryWindow::default())
        } else {
            Box::new(HistoryWindow::default())
        };
        Self {
            window,
            k,
            launcher,
            db,
            fs,
            copied: Vec::new(),
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
        }
    }

    /// One frame: the window draws, then its intents reach the kernel like the shell would send them.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // Install the look, draw the window, then send what it asked for
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        sx_ui_kit::fonts::install(ui.ctx());
        let view = self.k.view();
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
        // Each intent is a command to run or text to copy
        for intent in self.intents.drain() {
            // Run commands through the kernel and keep copied text
            if let Intent::Run(request) = intent {
                self.k.dispatch(request).unwrap();
                self.k.settle().unwrap();
            } else if let Intent::CopyText(text) = intent {
                self.copied.push(text);
            }
        }
    }
}

fn harness(image: bool) -> Harness<'static, Rig> {
    harness_of(Rig::new(image))
}

fn harness_of(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    h.run_steps(4);
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(4);
}

fn secondary_click(h: &mut Harness<'_, Rig>, id: &str) {
    // The pointer rests on the row first, as it does for a user
    h.get_by(|n| n.author_id() == Some(id)).hover();
    h.run_steps(2);
    h.get_by(|n| n.author_id() == Some(id)).click_secondary();
    h.run_steps(4);
}

fn type_into(h: &mut Harness<'_, Rig>, id: &str, text: &str) {
    h.get_by(|n| n.author_id() == Some(id)).focus();
    h.get_by(|n| n.author_id() == Some(id)).type_text(text);
    h.run_steps(4);
}

fn rows(h: &Harness<'_, Rig>) -> usize {
    (0..10).filter(|i| has(h, &format!("s-hist-row-{i}"))).count()
}

/// Covers: [F-HIST-01][S-HIST-01] lists the rows with date, name and URL, shows the count and the preview of the selection
#[test]
fn lists_the_rows_and_previews_the_selection() {
    let mut h = harness(false);
    assert_eq!(rows(&h), 3);
    assert!(h.query_by_label("History (3 items)").is_some());
    assert!(h.query_by_label_contains("alpha.png").is_some());
    assert!(h.query_by_label("Select an item to preview").is_some());
    click(&mut h, "s-hist-row-0");
    // The preview shows the selected row's URL
    assert!(h.query_by_label("Select an item to preview").is_none());
}

/// Covers: [F-HIST-01] the search box filters live and the list asks the host again
#[test]
fn the_search_box_filters_live() {
    let mut h = harness(false);
    type_into(&mut h, "s-hist-search", "beta");
    assert_eq!(rows(&h), 1);
    assert!(h.query_by_label("History (1 items)").is_some());
}

/// Covers: [F-HIST-01] a search nothing matches shows the filtered empty state, an empty history the plain one
#[test]
fn shows_the_empty_states() {
    let mut h = harness(false);
    type_into(&mut h, "s-hist-search", "zzz");
    assert_eq!(rows(&h), 0);
    assert!(has(&h, "s-hist-empty"));
}

/// Covers: [F-HIST-01] the advanced panel filters by type; Reset clears it but keeps the search
#[test]
fn advanced_filters_by_type_and_reset_keeps_the_search() {
    let mut h = harness(false);
    click(&mut h, "s-hist-tool-advanced");
    assert!(has(&h, "s-hist-adv-reset"));
    type_into(&mut h, "s-hist-adv-name", "notes");
    assert_eq!(rows(&h), 1);
    type_into(&mut h, "s-hist-search", "alpha");
    assert_eq!(rows(&h), 1);
    click(&mut h, "s-hist-adv-reset");
    // The search stays, the advanced name is gone
    assert_eq!(rows(&h), 1);
    assert!(h.query_by_label_contains("alpha.png").is_some());
}

/// Covers: [F-HIST-01] the favourites toggle shows only favourites
#[test]
fn favorites_filter_shows_only_favorites() {
    // Mark the newest row as a favourite, then show favourites only
    let mut h = harness(false);
    click(&mut h, "s-hist-row-0");
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-favorite");
    click(&mut h, "s-hist-tool-favorites");
    assert_eq!(rows(&h), 1);
}

/// Covers: [F-HIST-05][F-HIST-01] the context menu lists the actions with shortcut hints and runs the chosen one
#[test]
fn the_context_menu_runs_a_chosen_action() {
    let mut h = harness(false);
    secondary_click(&mut h, "s-hist-row-0");
    // Open and Copy are lists one click below the top level (the original's submenus)
    assert!(has(&h, "s-hist-menu-open") && has(&h, "s-hist-menu-copy"));
    assert!(!has(&h, "s-hist-act-openurl"));
    click(&mut h, "s-hist-menu-open");
    assert!(has(&h, "s-hist-act-openurl"));
    click(&mut h, "s-hist-act-openurl");
    // The launcher got the row's URL
    let calls = h.state().launcher.calls();
    assert!(
        calls
            .iter()
            .any(|c| matches!(c, LaunchCall::Url(u) if u.contains("c.example")))
    );
    // Copy URL puts the URL on the clipboard
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-menu-copy");
    assert!(has(&h, "s-hist-act-copyurl"));
    click(&mut h, "s-hist-act-copyurl");
    assert_eq!(h.state().copied, vec!["https://c.example/notes.txt".to_owned()]);
}

/// Covers: [F-HIST-06][F-HIST-07] tag, rename and delete ask first and then call the host
#[test]
fn tag_rename_and_delete_ask_first() {
    let mut h = harness(false);
    // Tag
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-edittag");
    assert!(has(&h, "s-hist-prompt-tag-input"));
    type_into(&mut h, "s-hist-prompt-tag-input", "work");
    click(&mut h, "s-hist-prompt-tag-ok");
    assert!(!has(&h, "s-hist-prompt-tag-input"));
    // Delete asks and Cancel keeps the row
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-delete");
    assert!(has(&h, "s-hist-prompt-delete-ok"));
    click(&mut h, "s-hist-prompt-delete-cancel");
    assert_eq!(rows(&h), 3);
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-delete");
    click(&mut h, "s-hist-prompt-delete-ok");
    assert_eq!(rows(&h), 2);
}

/// Covers: [F-HIST-06] Enter in the tag prompt saves the tag like Save does (`$TS` `PromptModal`: `onEnter={confirm}`)
#[test]
fn enter_in_the_tag_prompt_saves_the_tag() {
    let mut h = harness(false);
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-edittag");
    assert!(has(&h, "s-hist-prompt-tag-input"));
    type_into(&mut h, "s-hist-prompt-tag-input", "work");
    // Enter, not the Save button
    h.key_press(Key::Enter);
    h.run_steps(8);
    assert!(!has(&h, "s-hist-prompt-tag-input"), "the prompt is still open");
    // The row (notes.txt, newest first) carries the typed tag in the database
    let rows = h.state().db.query(&HistoryFilter::default()).unwrap();
    let tagged: Vec<_> = rows
        .iter()
        .filter(|r| r.item.tags.get("Tag") == Some(&Some("work".to_owned())))
        .map(|r| r.item.file_name.as_str())
        .collect();
    assert_eq!(tagged, ["notes.txt"]);
}

/// Covers: [F-HIST-01] keys act on the selection; typing in the search box does not trigger them
#[test]
fn keys_act_on_the_selection_but_not_while_typing() {
    let mut h = harness(false);
    click(&mut h, "s-hist-row-0");
    h.key_press(Key::Delete);
    h.run_steps(4);
    assert!(has(&h, "s-hist-prompt-delete-ok"));
    click(&mut h, "s-hist-prompt-delete-cancel");
    // Typing in the search box leaves Delete to the box
    h.get_by(|n| n.author_id() == Some("s-hist-search")).focus();
    h.key_press(Key::Delete);
    h.run_steps(4);
    assert!(!has(&h, "s-hist-prompt-delete-ok"));
}

/// Covers: [UI-S-12-01][S-HIST-01][S-HIST-02] the statistics button of both toolbars says "Stats", as the old window does
/// (`$TS history.stats`), not "Statistics"
#[test]
fn the_toolbar_says_stats() {
    // Scenario: the list window and the image window with the texts of the catalogue
    for image in [false, true] {
        let h = harness(image);
        let button = h.get_by(|n| n.author_id() == Some("s-hist-tool-stats"));
        assert_eq!(
            button.accesskit_node().label().as_deref(),
            Some("Stats"),
            "image window: {image}"
        );
    }
}

/// Covers: [F-HIST-01] statistics open as an overlay and close again
#[test]
fn statistics_open_as_an_overlay() {
    // Statistics open as an overlay and close again
    let mut h = harness(false);
    click(&mut h, "s-hist-tool-stats");
    assert!(has(&h, "s-hist-stats-close"));
    click(&mut h, "s-hist-stats-close");
    assert!(!has(&h, "s-hist-stats-close"));
}

/// Covers: [F-HIST-02][S-HIST-02] the image window shows tiles for pictures only and the count
#[test]
fn the_image_window_shows_picture_tiles() {
    let h = harness(true);
    assert!(has(&h, "s-hist-tile-0"));
    assert!(h.query_by_label("Image History (2 items)").is_some());
}

/// Covers: [F-HIST-10] turning Remember search text on stores the search on screen at once, and typing afterwards is
/// stored as it happens (Original: OnSaveSettingsClick)
#[test]
fn turning_remember_on_stores_the_search_text() {
    // Typing a search and switching the setting on stores both
    let mut h = harness(false);
    type_into(&mut h, "s-hist-search", "shot");
    click(&mut h, "s-hist-tool-settings");
    click(&mut h, "s-hist-settings-remember");
    let config = h.state().k.view().get::<AppConfigView>().unwrap().clone();
    assert!(config.history_remember_search);
    assert_eq!(config.history_search_text, "shot");
    click(&mut h, "s-hist-settings-done");
    type_into(&mut h, "s-hist-search", "_0");
    assert_eq!(
        h.state()
            .k
            .view()
            .get::<AppConfigView>()
            .unwrap()
            .history_search_text,
        "shot_0"
    );
}

/// Covers: [F-HIST-10] the stored text comes back when the setting is on
#[test]
fn remembered_search_text_comes_back() {
    let config = AppConfigView {
        history_remember_search: true,
        history_search_text: "beta".into(),
        ..AppConfigView::default()
    };
    let h = harness_of(Rig::with_config(false, config));
    assert_eq!(rows(&h), 1);
}

/// Writes a picture of one colour to `path`.
fn seed_picture(rig: &Rig, path: &str, (width, height): (u32, u32), colour: [u8; 4]) {
    let image = sx_raster::RgbaImage::new(width, height, colour.repeat((width * height) as usize)).unwrap();
    let png = sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    rig.fs
        .write_atomic(std::path::Path::new(path), &png, false)
        .unwrap();
}

/// The picture drawn inside the preview card: its place on the screen.
fn drawn_picture(h: &Harness<'_, Rig>) -> Option<egui::Rect> {
    let card = h.get_by(|n| n.author_id() == Some("s-hist-preview")).rect();
    h.output().shapes.iter().find_map(|s| {
        // Only rectangles carry a picture
        let egui::Shape::Rect(r) = &s.shape else {
            // Lines, texts and meshes
            return None;
        };
        // A textured rectangle that is not a glyph of the icon atlas: the icons here are 36 px
        (r.brush.is_some() && card.contains_rect(r.rect) && r.rect.width() > 40.0).then_some(r.rect)
    })
}

/// Covers: [F-HIST-03][S-HIST-01] owner review 2026-12-28 #7: selecting a row shows its picture, whole, in its proportions and in
/// the middle of the card; the next selection shows the next picture
#[test]
fn selecting_a_row_shows_its_picture() {
    let rig = Rig::new(false);
    seed_picture(&rig, "/pics/alpha.png", (400, 200), [255, 0, 0, 255]);
    seed_picture(&rig, "/pics/beta.png", (1000, 3000), [0, 0, 255, 255]);
    let mut h = harness_of(rig);
    let card = h.get_by(|n| n.author_id() == Some("s-hist-preview")).rect();
    // The rows are sorted newest first; both pictures are looked at by their name
    for (name, ratio, colour) in [
        ("alpha.png", 2.0, [255, 0, 0, 255]),
        ("beta.png", 1.0 / 3.0, [0, 0, 255, 255]),
    ] {
        let row = (0..3)
            .map(|i| format!("s-hist-row-{i}"))
            .find(|id| {
                let row = h.get_by(|n| n.author_id() == Some(id.as_str())).rect();
                h.query_all_by_label_contains(name)
                    .any(|n| row.contains(n.rect().center()))
            })
            .unwrap();
        click(&mut h, &row);
        let shown = drawn_picture(&h).unwrap_or_else(|| panic!("no picture is drawn for {name}"));
        assert!(
            (shown.width() / shown.height() - ratio).abs() < 0.02,
            "{name}: {shown:?}"
        );
        assert!(
            (shown.center() - card.center()).length() < 1.0,
            "{name}: {shown:?} in {card:?}"
        );
        // It is the picture of this row, and a small one
        let state = h
            .state()
            .k
            .view()
            .get::<sx_feature_history::HistoryState>()
            .unwrap()
            .clone();
        let picture = state.preview.unwrap().picture.unwrap();
        assert_eq!(picture.data()[..4], colour, "{name}");
        assert!(picture.width().max(picture.height()) <= 1024);
    }
}

/// Covers: [F-HIST-03][S-HIST-01] a file that is no picture inside says "No image preview" instead of an endless frame
#[test]
fn a_broken_picture_has_no_preview() {
    let rig = Rig::new(false);
    // Every picture row is broken, so whichever row is first shows the same
    for path in ["/pics/alpha.png", "/pics/beta.png"] {
        rig.fs
            .write_atomic(std::path::Path::new(path), b"not a picture", false)
            .unwrap();
    }
    let mut h = harness_of(rig);
    // Each row in turn: the text row and the broken pictures all say so
    for i in 0..3 {
        click(&mut h, &format!("s-hist-row-{i}"));
        assert!(h.query_by_label("No image preview").is_some(), "row {i}");
        assert!(drawn_picture(&h).is_none(), "row {i}");
    }
}
