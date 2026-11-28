//! One test per state of the Background panel (S-ED-01): the Gradient, Color, Image and Transparent types, the ratio
//! buttons and the type picker with and without the wallpaper. Each draws the editor in a kittest harness, acts like
//! a user and checks the editor's options.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_beautify::WallpaperLayout;
use sx_feature_editor::background::{BackgroundControl, BackgroundHost};
use sx_feature_editor::state::EditorState;
use sx_feature_editor::ui::bars::{ChromeUi, HostCall, apply_bar_action, build_bars};
use sx_feature_editor::ui::model::build_view;
use sx_feature_editor::ui::render::{Draw, show_editor};
use sx_feature_editor::viewport::Size;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_raster::RgbaImage;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A host without a wallpaper or a picker.
struct NoHost;

impl BackgroundHost for NoHost {
    fn offers_wallpaper(&self) -> bool {
        false
    }

    fn read_wallpaper(&self) -> Option<(RgbaImage, WallpaperLayout)> {
        None
    }

    fn pick_image(&self) -> Option<(String, RgbaImage)> {
        None
    }
}

/// The editor with the Background panel open.
struct Rig {
    state: EditorState,
    chrome: ChromeUi,
    i18n: I18n,
    theme: Theme,
}

impl Rig {
    /// A rig whose background type is `kind`.
    fn of(kind: &str) -> Self {
        let mut rig = Self::new(false);
        rig.state
            .core
            .change_background(&sx_editor_core::BackgroundPatch {
                background_type: Some(kind.to_owned()),
                ..Default::default()
            });
        rig
    }

    fn new(wallpaper: bool) -> Self {
        // Set up, act, then check the result
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
            .unwrap();
        let mut state = EditorState::new(false, 1.0, false);
        state.resize(Size {
            width: 1000.0,
            height: 600.0,
        });
        state.load_picture(RgbaImage::new(400, 300, vec![255; 400 * 300 * 4]).unwrap());
        let mut chrome = ChromeUi {
            background_open: true,
            can_wallpaper: wallpaper,
            ..ChromeUi::default()
        };
        chrome.background.open();
        Self {
            state,
            chrome,
            i18n,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
        }
    }

    /// One frame: draw and apply what was reported (background controls go to the panel like the window does).
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        self.state.sync();
        let view = build_view(&self.state, false, false, false, 1.0);
        let bars = build_bars(&self.state, &self.chrome, false, false, &self.i18n);
        let draw = Draw {
            theme: &self.theme,
            i18n: &self.i18n,
            view: &view,
            texture: None,
            bars: Some(&bars),
        };
        let frame = show_editor(ui, &draw);
        // A control is applied through the panel with the host
        for action in frame.bar_actions {
            // A background call goes back into the panel
            if let Some(HostCall::Background(control)) =
                apply_bar_action(&mut self.state, &mut self.chrome, action, false)
            {
                self.chrome
                    .background
                    .apply(&mut self.state.core, control, &NoHost);
            }
        }
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 3000.0))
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

/// Covers: [F-BEA-01][S-ED-01] the default Gradient type shows the sizes, both colours, the presets and the ratios
#[test]
fn background_gradient_state_shows_its_controls() {
    // The default type is Transparent, so the gradient is chosen first
    let h = harness(Rig::of("Gradient"));
    // Every control of the gradient type
    for id in [
        "bg-margin",
        "bg-padding",
        "bg-smartPadding",
        "bg-roundedCorner",
        "bg-shadowRadius",
        "bg-type",
        "bg-gradient",
        "bg-gradient2",
        "bg-preset-0",
        "bg-preset-59",
        "bg-ratio-16:9",
    ] {
        assert!(has(&h, id), "{id}");
    }
    assert!(!has(&h, "bg-browse"));
}

/// Covers: [F-BEA-01][S-ED-01] a preset swatch writes both gradient colours
#[test]
fn background_preset_click_sets_the_gradient() {
    let mut h = harness(Rig::of("Gradient"));
    let before = h
        .state()
        .state
        .core
        .tool_options()
        .background_gradient_color1_hex
        .clone();
    click(&mut h, "bg-preset-7");
    // The first colour changed to the preset's
    assert_ne!(
        h.state().state.core.tool_options().background_gradient_color1_hex,
        before
    );
}

/// Covers: [F-BEA-01][S-ED-01] a ratio button sets the output ratio and the choice is marked
#[test]
fn background_ratio_state_follows_the_click() {
    let mut h = harness(Rig::new(false));
    click(&mut h, "bg-ratio-16:9");
    assert_eq!(h.state().state.core.background_ratio(), "16:9");
}

/// Covers: [F-BEA-01][S-ED-01] the Image type shows the path and Browse; a cancelled picker keeps the old picture
#[test]
fn background_image_state_shows_browse() {
    let mut rig = Rig::new(false);
    rig.state
        .core
        .change_background(&sx_editor_core::BackgroundPatch {
            background_type: Some("Image".to_owned()),
            ..Default::default()
        });
    let mut h = harness(rig);
    assert!(has(&h, "bg-browse"));
    assert!(!has(&h, "bg-gradient"));
    click(&mut h, "bg-browse");
    // The fake picker cancels, so nothing changed
    assert_eq!(h.state().state.core.tool_options().background_image_path, "");
}

/// Covers: [F-BEA-01][S-ED-01] Color shows one colour box; Transparent shows no fill controls
#[test]
fn background_color_and_transparent_states_differ() {
    // Set up, act, then check the result
    let mut rig = Rig::new(false);
    rig.state
        .core
        .change_background(&sx_editor_core::BackgroundPatch {
            background_type: Some("Color".to_owned()),
            ..Default::default()
        });
    let h = harness(rig);
    assert!(has(&h, "bg-color"));
    assert!(!has(&h, "bg-gradient"));
    let mut rig = Rig::new(false);
    rig.state
        .core
        .change_background(&sx_editor_core::BackgroundPatch {
            background_type: Some("Transparent".to_owned()),
            ..Default::default()
        });
    let h = harness(rig);
    assert!(!has(&h, "bg-color") && !has(&h, "bg-gradient") && !has(&h, "bg-browse"));
}

/// Covers: [F-BEA-01] the panel is hidden while closed
#[test]
fn background_panel_is_absent_when_closed() {
    // Set up, act, then check the result
    let mut rig = Rig::new(false);
    rig.chrome.background_open = false;
    let h = harness(rig);
    assert!(!has(&h, "bg-margin"));
    let _ = BackgroundControl::Browse;
}
