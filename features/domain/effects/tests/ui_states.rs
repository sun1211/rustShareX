//! One test per screen state of the image effects window (S-FX-01 window, S-FX-02 packager, S-FX-03 confirmation), ported
//! from `$TS packages/ui-dom/test/image-effects-window.test.tsx`. Each draws the screen in a kittest harness, reaches
//! the state the way a user would and reads the accessibility tree; the session and the real packaging service run
//! unmocked on the in-memory file system.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Call, FakeHost};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_effects::PresetsState;
use sx_feature_effects::EFFECTS_EN;
use sx_feature_effects::session::{Action, EffectsSession, Outgoing};
use sx_feature_effects::ui::{Draw, build_view, show_effects};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_raster::RgbaImage;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What a test draws and what the screen reported.
struct Rig {
    session: EffectsSession,
    host: FakeHost,
    i18n: I18n,
    theme: Theme,
    outgoing: Vec<Outgoing>,
}

impl Rig {
    fn new(tool_mode: bool) -> Self {
        // The catalogs the shell loads for this window
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "effects", EFFECTS_EN).unwrap();
        let picture = RgbaImage::new(64, 48, vec![200; 64 * 48 * 4]).unwrap();
        let state = PresetsState {
            presets: Vec::new(),
            selected: 0,
        };
        let mut session = EffectsSession::new(&state, tool_mode.then_some(picture), tool_mode);
        session.refresh();
        Self {
            session,
            host: FakeHost::new(),
            i18n,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            outgoing: Vec::new(),
        }
    }

    /// One frame: draw, then carry out what the user did (the window's debounce is not part of the screen).
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        let view = build_view(&self.session);
        let draw = Draw {
            theme: &self.theme,
            i18n: &self.i18n,
            view: &view,
            texture: None,
        };
        let frame = show_effects(ui, &draw);
        // Visit each item in turn
        for action in frame.actions {
            self.session.apply(action, &self.host);
        }
        // A change renders at once here
        if self.session.dirty {
            self.session.dirty = false;
            self.session.refresh();
        }
        self.outgoing.extend(self.session.take_outgoing());
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    h.run();
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

fn label(h: &Harness<'_, Rig>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    format!("{:?}", node.accesskit_node().label())
}

/// The last saved selection and the names of the presets.
fn saved(rig: &Rig) -> Option<PresetsState> {
    rig.outgoing.iter().rev().find_map(|o| match o {
        Outgoing::SavePresets(state) => Some(state.clone()),
        Outgoing::StartFile(_) | Outgoing::Close => None,
    })
}

fn names(state: &PresetsState) -> Vec<String> {
    state.presets.iter().map(|p| p.name.clone()).collect()
}

/// Covers: [F-FX-03][S-FX-01] preset commands: add, rename, duplicate, move up and remove are each saved
#[test]
fn preset_commands_are_saved() {
    let mut h = harness(Rig::new(false));
    // A fresh list has one unnamed preset
    assert!(has(&h, "s-fx-preset-0"));
    click(&mut h, "s-fx-preset-add");
    assert_eq!(saved(h.state()).unwrap().presets.len(), 2);
    // The rename goes through the name field
    h.get_by(|n| n.author_id() == Some("s-fx-preset-name")).click();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-fx-preset-name"))
        .type_text("Logo");
    h.run();
    assert_eq!(names(&saved(h.state()).unwrap())[1], "Logo");
    click(&mut h, "s-fx-preset-duplicate");
    assert_eq!(saved(h.state()).unwrap().presets.len(), 3);
    click(&mut h, "s-fx-preset-up");
    assert_eq!(saved(h.state()).unwrap().selected, 1);
    click(&mut h, "s-fx-preset-remove");
    assert_eq!(saved(h.state()).unwrap().presets.len(), 2);
}

/// Covers: [F-FX-03][S-FX-01] effects: add Brightness from the Adjustments menu, edit Value, disable, move and remove
#[test]
fn effect_commands_edit_the_preset() {
    let mut h = harness(Rig::new(false));
    click(&mut h, "s-fx-effect-add");
    click(&mut h, "s-fx-add-legacybrightness");
    let state = saved(h.state()).unwrap();
    assert_eq!(state.presets[0].effects[0].effect_id, "legacy.Brightness");
    // The options panel shows its parameter editor
    assert!(has(&h, "s-fx-param-value"));
    h.get_by(|n| n.author_id() == Some("s-fx-param-value")).click();
    h.run();
    // Select the shown 0.0 so the typed text replaces it
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by(|n| n.author_id() == Some("s-fx-param-value"))
        .type_text("40");
    h.run();
    // Leaving the field commits what was typed
    click(&mut h, "s-fx-effect-0");
    let value = &saved(h.state()).unwrap().presets[0].effects[0].params;
    assert!(format!("{value:?}").contains("40"), "{value:?}");
    click(&mut h, "s-fx-effect-enabled-0");
    assert!(!saved(h.state()).unwrap().presets[0].effects[0].enabled);
    click(&mut h, "s-fx-effect-remove");
    assert!(saved(h.state()).unwrap().presets[0].effects.is_empty());
}

/// Covers: [F-FX-03][S-FX-03] clear asks first: No keeps the effects, Yes removes them
#[test]
fn clear_asks_before_removing() {
    // Steps of `clear_asks_before_removing`, in order:
    let mut rig = Rig::new(false);
    rig.session
        .apply(Action::EffectAdd("legacy.Brightness".to_owned()), &rig.host);
    let mut h = harness(rig);
    click(&mut h, "s-fx-effect-clear");
    assert!(has(&h, "s-fx-03"));
    h.get_by_label("Clear all effects from the selected preset?");
    click(&mut h, "s-fx-confirm-no");
    assert!(!has(&h, "s-fx-03"));
    assert_eq!(h.state().session.presets.presets[0].effects.len(), 1);
    click(&mut h, "s-fx-effect-clear");
    click(&mut h, "s-fx-confirm-yes");
    assert!(h.state().session.presets.presets[0].effects.is_empty());
}

/// Covers: [F-FX-03][S-FX-02] packager: a blank name asks for one, a named preset gets defaults, Create and Open folder work
#[test]
fn packager_creates_a_package() {
    // Steps of `packager_creates_a_package`, in order:
    let mut h = harness(Rig::new(false));
    click(&mut h, "s-fx-package");
    assert!(has(&h, "s-fx-02"));
    assert!(label(&h, "s-fx-pack-status").contains("Enter a preset name before creating a package."));
    click(&mut h, "s-fx-pack-close");
    assert!(!has(&h, "s-fx-02"));
    // Name the preset and open the dialog again
    h.get_by(|n| n.author_id() == Some("s-fx-preset-name")).click();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-fx-preset-name"))
        .type_text("Logo");
    h.run();
    click(&mut h, "s-fx-package");
    let form = h.state().session.packager.clone().unwrap();
    assert_eq!(form.assets_folder, "/fx/Logo");
    assert_eq!(form.output, "/fx/Logo.sxie");
    click(&mut h, "s-fx-pack-create");
    assert!(label(&h, "s-fx-pack-status").contains("Package created successfully."));
    assert!(h.state().host.fs.exists(std::path::Path::new("/fx/Logo.sxie")));
    click(&mut h, "s-fx-pack-open-folder");
    assert!(
        h.state()
            .host
            .calls()
            .contains(&Call::OpenFolder("/fx".to_owned()))
    );
}

/// Covers: [F-FX-03][S-FX-01] tool mode shows the picture commands, preset mode only package, page and close
#[test]
fn footer_depends_on_the_mode() {
    // Steps of `footer_depends_on_the_mode`, in order:
    let tool = harness(Rig::new(true));
    // Visit each item in turn
    for id in [
        "open-image",
        "clipboard",
        "save",
        "upload",
        "package",
        "page",
        "close",
    ] {
        assert!(has(&tool, &format!("s-fx-{id}")), "{id}");
    }
    let presets = harness(Rig::new(false));
    // Visit each item in turn
    for id in ["open-image", "clipboard", "save", "upload"] {
        assert!(!has(&presets, &format!("s-fx-{id}")), "{id}");
    }
    // Visit each item in turn
    for id in ["package", "page", "close"] {
        assert!(has(&presets, &format!("s-fx-{id}")), "{id}");
    }
}

/// The rectangle of the widget with this id.
fn rect_of(h: &Harness<'_, Rig>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Covers: [UI-F-12-01][S-FX-01] the bottom bar of a tool window has the seven buttons of the old window in its order: Open
/// image, Load from clipboard, Package preset, Image effects page on the left, then (after the spacer) Save image, Upload image
/// and Close on the right; the picture buttons are 28 px high with a glyph, Close is the plain 34 px one
/// Spec: `$TS image-effects-window.tsx:360-380` (`footer`: `renderToolActions("load")`, Package, Page, `spacer`,
/// `renderToolActions("output")`, Close). Plan A9 said the four picture buttons were missing: they are drawn in a tool window
/// (`isTool`), the old picture had them too; the Rust picture was taken with the Add menu open.
#[test]
fn the_bottom_bar_has_the_seven_buttons_in_the_old_order() {
    let h = harness(Rig::new(true));
    // The ids, left to right as the old window draws them
    let order = [
        "s-fx-open-image",
        "s-fx-clipboard",
        "s-fx-package",
        "s-fx-page",
        "s-fx-save",
        "s-fx-upload",
        "s-fx-close",
    ];
    // Each button is right of the one before it, on the same row
    for pair in order.windows(2) {
        let (a, b) = (rect_of(&h, pair[0]), rect_of(&h, pair[1]));
        assert!(a.max.x <= b.min.x + 0.5, "{} is not left of {}", pair[0], pair[1]);
        assert!(
            (a.center().y - b.center().y).abs() < 1.5,
            "{} and {} are on different rows",
            pair[0],
            pair[1]
        );
    }
    // The spacer pushes the output group to the right edge: a wide gap after the page button, none inside the groups
    let gap = rect_of(&h, "s-fx-save").min.x - rect_of(&h, "s-fx-page").max.x;
    assert!(gap > 100.0, "gap between the groups {gap}");
    let inner = rect_of(&h, "s-fx-clipboard").min.x - rect_of(&h, "s-fx-open-image").max.x;
    assert!(inner < 20.0, "gap inside the left group {inner}");
    // The picture buttons are small (28 px), Close is the plain control height (34 px)
    for id in &order[..6] {
        assert!(
            (rect_of(&h, id).height() - 28.0).abs() < 0.5,
            "{id} height {}",
            rect_of(&h, id).height()
        );
    }
    assert!(
        (rect_of(&h, "s-fx-close").height() - 34.0).abs() < 0.5,
        "close height"
    );
    // The words of the actions whose function is the same in the old window
    assert!(has_label(&h, "s-fx-package", "Package preset…"));
    assert!(has_label(&h, "s-fx-page", "Image effects page…"));
    assert!(has_label(&h, "s-fx-save", "Save image…"));
    assert!(has_label(&h, "s-fx-upload", "Upload image"));
}

/// Whether the widget with this id reads `want`.
fn has_label(h: &Harness<'_, Rig>, id: &str, want: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .as_deref()
        == Some(want)
}

/// Covers: [F-FX-04][S-FX-01] upload runs the result as an image task, save-as starts at the last saved file
#[test]
fn upload_and_save_use_the_result() {
    // Steps of `upload_and_save_use_the_result`, in order:
    let mut h = harness(Rig::new(true));
    click(&mut h, "s-fx-upload");
    assert!(h.state().outgoing.contains(&Outgoing::StartFile(
        "/tmp-staged/image-effects-result.png".to_owned()
    )));
    click(&mut h, "s-fx-save");
    click(&mut h, "s-fx-save");
    let calls = h.state().host.calls();
    assert!(calls.contains(&Call::Save(None)));
    assert!(calls.contains(&Call::Save(Some("/out/result.png".to_owned()))));
}

/// Covers: [F-FX-03][S-FX-01] a dropped package becomes a new selected preset and is saved
#[test]
fn dropped_package_becomes_a_preset() {
    // Steps of `dropped_package_becomes_a_preset`, in order:
    let mut rig = Rig::new(false);
    // A real package made through the packager
    rig.session
        .apply(Action::PresetRename("Logo".to_owned()), &rig.host);
    rig.session
        .apply(Action::EffectAdd("legacy.Brightness".to_owned()), &rig.host);
    rig.session.apply(Action::PackOpen, &rig.host);
    rig.session.apply(Action::PackCreate, &rig.host);
    rig.session.apply(Action::PackClose, &rig.host);
    let _ = rig.session.take_outgoing();
    rig.session
        .apply(Action::Import("/fx/Logo.sxie".to_owned()), &rig.host);
    rig.outgoing.extend(rig.session.take_outgoing());
    let state = saved(&rig).unwrap();
    assert_eq!(state.selected, 1);
    assert_eq!(names(&state), ["Logo", "Logo"]);
    let h = harness(rig);
    assert!(has(&h, "s-fx-preset-1"));
}

/// Covers: [F-FX-03][S-FX-01] gradient editor: Edit opens the stops, Add adds one, Done closes it
#[test]
fn gradient_state_edits_the_stops() {
    let mut rig = Rig::new(false);
    rig.session
        .apply(Action::EffectAdd("legacy.DrawBackground".to_owned()), &rig.host);
    let mut h = harness(rig);
    // The editor is closed until asked for
    assert!(!has(&h, "s-fx-gradient-done"));
    click(&mut h, "s-fx-param-gradient");
    assert!(has(&h, "s-fx-gradient-done"));
    let before = h.state().session.presets.presets[0].effects[0].params.clone();
    click(&mut h, "s-fx-gradient-add");
    assert_ne!(h.state().session.presets.presets[0].effects[0].params, before);
    click(&mut h, "s-fx-gradient-done");
    assert!(!has(&h, "s-fx-gradient-done"));
}

/// Covers: [F-FX-03][S-FX-01] options panel: the sentence shows until an effect is selected, then its editors
#[test]
fn options_state_follows_the_selection() {
    // Steps of `options_state_follows_the_selection`, in order:
    let mut rig = Rig::new(false);
    rig.session
        .apply(Action::EffectAdd("legacy.Brightness".to_owned()), &rig.host);
    rig.session.apply(Action::EffectSelect(0), &rig.host);
    let h = harness(rig);
    assert!(label(&h, "s-fx-options-head").contains("Brightness"));
    assert!(has(&h, "s-fx-param-value"));
}
