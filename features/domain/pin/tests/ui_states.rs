//! One kittest per pin screen state (S-PIN-01, S-PIN-02, S-PIN-03).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::TextureOptions;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Arc;
use sx_capture_math::pin::{PinSettings, initial_pin_state, resolve_pin_settings};
use sx_feature_pin::ui::model::{OptionsDraft, build_pinned_view, build_startup_view};
use sx_feature_pin::ui::render::{
    Look, OptionsAction, PinAction, StartupAction, render_options, render_pinned, render_startup,
};
use sx_feature_pin::{PIN_EN, PinEntry, PinMessage, PinPicture, StartupState};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Translations and theme the shell gives a window.
fn rig() -> (I18n, Theme) {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "pin", PIN_EN).unwrap();
    (i18n, Theme::new(Mode::Dark, Accent::default_accent()))
}

/// Applies the theme and icons like the shell does before a window draws.
fn prepare(ui: &egui::Ui, theme: &Theme) {
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn settings() -> PinSettings {
    resolve_pin_settings(None)
}

fn entry(minimized: bool) -> PinEntry {
    // A pin entry over a 4x4 picture
    let picture = PinPicture::new(200, 100, Arc::new(vec![255; 200 * 100 * 4])).unwrap();
    let settings = settings();
    let mut state = initial_pin_state(&settings);
    state.minimized = minimized;
    PinEntry {
        id: 1,
        picture,
        state,
        settings,
        requested: None,
        bounds: None,
    }
}

struct Startup {
    state: StartupState,
    actions: Vec<StartupAction>,
}

fn startup(error: Option<PinMessage>) -> Harness<'static, Startup> {
    // Renders the start-up window with an optional error
    let state = StartupState {
        open: true,
        hidden: false,
        error,
        pick_file: false,
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 240.0))
        .build_ui_state(
            |ui, s: &mut Startup| {
                let (i18n, theme) = rig();
                prepare(ui, &theme);
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let actions = render_startup(ui, &look, &build_startup_view(&s.state));
                s.actions.extend(actions);
            },
            Startup {
                state,
                actions: Vec::new(),
            },
        );
    h.input_mut().focused = true;
    h.run();
    h
}

/// Covers: [S-PIN-01] the start-up offers region, clipboard and file, with no error line
#[test]
fn startup_offers_three_sources_without_error() {
    let h = startup(None);
    assert!(has(&h, "pin-startup-screen") && has(&h, "pin-startup-clipboard") && has(&h, "pin-startup-file"));
    assert!(!has(&h, "pin-startup-error"));
}

/// Covers: [S-PIN-01] a failed attempt shows its error line
#[test]
fn startup_shows_the_error_line() {
    let h = startup(Some(PinMessage::NoClipboardImage));
    assert!(has(&h, "pin-startup-error"));
}

/// Covers: [S-PIN-01] each button reports its source
#[test]
fn startup_buttons_report_their_source() {
    // Each source button reports its own action
    let mut h = startup(None);
    h.get_by(|n| n.author_id() == Some("pin-startup-clipboard"))
        .click();
    h.run();
    h.get_by(|n| n.author_id() == Some("pin-startup-screen")).click();
    h.run();
    assert_eq!(
        h.state().actions,
        vec![StartupAction::Clipboard, StartupAction::Region]
    );
}

struct Pinned {
    entry: PinEntry,
    inside: bool,
    actions: Vec<PinAction>,
    texture: Option<egui::TextureHandle>,
}

fn pinned(minimized: bool, inside: bool) -> Harness<'static, Pinned> {
    // Renders a pin with the chosen minimised and hover state
    let mut h = Harness::builder()
        .with_size(egui::vec2(260.0, 160.0))
        .build_ui_state(
            |ui, s: &mut Pinned| {
                let (i18n, theme) = rig();
                prepare(ui, &theme);
                let image = egui::ColorImage::from_rgba_unmultiplied([2, 2], &[255; 16]);
                let texture = s
                    .texture
                    .get_or_insert_with(|| ui.ctx().load_texture("t", image, TextureOptions::LINEAR));
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let frame = render_pinned(ui, &look, &build_pinned_view(&s.entry, s.inside), Some(texture));
                s.actions.extend(frame.actions);
            },
            Pinned {
                entry: entry(minimized),
                inside,
                actions: Vec::new(),
                texture: None,
            },
        );
    h.input_mut().focused = true;
    h.run();
    h
}

/// Covers: [S-PIN-02] the toolbar hides while the pointer is away
#[test]
fn pinned_hides_the_toolbar_away_from_the_pointer() {
    let h = pinned(false, false);
    assert!(has(&h, "pin"));
    assert!(!has(&h, "pin-copy") && !has(&h, "pin-close"));
}

/// Covers: [S-PIN-02] hovering shows copy, scale, options and close, and the buttons report
#[test]
fn pinned_toolbar_shows_on_hover_and_reports() {
    // The toolbar shows on hover and each button reports its action
    let mut h = pinned(false, true);
    // Every toolbar button is present while hovered
    for id in ["pin-copy", "pin-scale", "pin-options", "pin-close"] {
        assert!(has(&h, id), "{id}");
    }
    h.get_by(|n| n.author_id() == Some("pin-close")).click();
    h.run();
    h.get_by(|n| n.author_id() == Some("pin-copy")).click();
    h.run();
    assert_eq!(h.state().actions, vec![PinAction::Close, PinAction::Copy]);
}

/// Covers: [S-PIN-02] the minimised preview has no wheel/scale toolbar for a tiny picture
#[test]
fn pinned_minimized_draws_the_preview() {
    let h = pinned(true, false);
    assert!(!has(&h, "pin-copy"));
}

struct Options {
    draft: OptionsDraft,
    action: Option<OptionsAction>,
}

fn options(border: bool) -> Harness<'static, Options> {
    // Renders the options dialog with or without a border
    let mut draft = OptionsDraft::from_settings(&settings());
    draft.border = border;
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 900.0))
        .build_ui_state(
            |ui, s: &mut Options| {
                let (i18n, theme) = rig();
                prepare(ui, &theme);
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                s.action = render_options(ui, &look, &mut s.draft).or(s.action);
            },
            Options { draft, action: None },
        );
    h.input_mut().focused = true;
    h.run();
    h
}

/// Covers: [S-PIN-03] with the border off its colour is disabled
#[test]
fn options_disable_the_border_colour_without_a_border() {
    // Without a border the border colour is disabled
    let off = options(false);
    let node = off.get_by(|n| n.author_id() == Some("pin-opt-border-color"));
    assert!(node.accesskit_node().is_disabled());
    let on = options(true);
    let node = on.get_by(|n| n.author_id() == Some("pin-opt-border-color"));
    assert!(!node.accesskit_node().is_disabled());
}

/// Covers: [S-PIN-03] Save reports and a draft round-trips into the same settings
#[test]
fn options_save_reports_and_draft_round_trips() {
    // Save reports the draft and the draft round trips
    let mut h = options(true);
    h.get_by(|n| n.author_id() == Some("pin-opt-save")).click();
    h.run();
    assert_eq!(h.state().action, Some(OptionsAction::Save));
    let base = settings();
    assert_eq!(OptionsDraft::from_settings(&base).to_settings(&base), base);
}

/// The rectangle of the widget with this id.
fn rect_of<S>(h: &Harness<'_, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// The start-up window at its real size (560 x 360), filling the harness without a margin.
fn startup_window() -> Harness<'static, Startup> {
    // The old window's size plus the harness margin
    let state = StartupState {
        open: true,
        hidden: false,
        error: None,
        pick_file: false,
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(576.0, 376.0))
        .build_ui_state(
            |ui, s: &mut Startup| {
                let (i18n, theme) = rig();
                prepare(ui, &theme);
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                s.actions
                    .extend(render_startup(ui, &look, &build_startup_view(&s.state)));
            },
            Startup {
                state,
                actions: Vec::new(),
            },
        );
    h.input_mut().focused = true;
    h.run();
    h
}

/// Covers: [UI-S-09-15][S-PIN-01] the old start-up: a head with the pin tile, then three full-width rows with icon tiles, 62 px
/// high and 8 px apart (`pin-startup.tsx:30`)
#[test]
fn the_startup_window_is_the_old_one() {
    let h = startup_window();
    assert!(h.query_all_by_label("Choose an image").next().is_some());
    // The harness keeps an 8 px margin round the window's content
    let at = |id: &str| rect_of(&h, id).translate(egui::vec2(-8.0, -8.0));
    let rows = ["pin-startup-screen", "pin-startup-clipboard", "pin-startup-file"].map(at);
    // Every row is as wide as the body and as high as the old one
    for row in rows {
        // 24 px of window padding and 20 px of body padding on each side of the 560 px window
        assert!(
            (row.left() - 44.0).abs() <= 1.0 && (row.width() - 472.0).abs() <= 1.0,
            "{row:?}"
        );
        assert!((row.height() - 62.0).abs() <= 1.0, "{row:?}");
    }
    assert!((rows[0].top() - 116.0).abs() <= 1.0, "{:?}", rows[0]);
    // The rows are the same distance apart
    for pair in rows.windows(2) {
        assert!((pair[1].top() - pair[0].bottom() - 8.0).abs() <= 0.5, "{pair:?}");
    }
}

/// Covers: [UI-S-09-16][S-PIN-03] the old options: two columns, four cards in a 2 x 2 grid on the left, *Cancel* and *Save* in
/// the middle of the right one (`pin-options.tsx:28`)
#[test]
fn the_options_window_is_the_old_grid() {
    let mut draft = OptionsDraft::from_settings(&settings());
    draft.border = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(776.0, 576.0))
        .build_ui_state(
            |ui, s: &mut Options| {
                let (i18n, theme) = rig();
                prepare(ui, &theme);
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                s.action = render_options(ui, &look, &mut s.draft).or(s.action);
            },
            Options { draft, action: None },
        );
    h.run();
    let at = |r: egui::Rect| r.translate(egui::vec2(-8.0, -8.0));
    let heading = |label: &str| {
        at(
            h.get_by(|n| n.role() == egui::accesskit::Role::Heading && n.label().as_deref() == Some(label))
                .rect(),
        )
    };
    let (size, placement) = (heading("Size and opacity"), heading("Placement"));
    let (appearance, preview) = (heading("Appearance"), heading("Minimized preview"));
    // Two cards in a row share a top edge; the second row is under the first
    assert!(
        (size.center().y - placement.center().y).abs() <= 11.0,
        "{size:?} {placement:?}"
    );
    assert!((appearance.center().y - preview.center().y).abs() <= 11.0);
    assert!(appearance.top() > size.bottom() + 100.0);
    // A title is never cut inside a word: "Appearance" stays on one 20 px line
    assert!(appearance.height() <= 21.0, "{appearance:?}");
    assert!((size.left() - appearance.left()).abs() <= 1.0);
    assert!((placement.left() - preview.left()).abs() <= 1.0);
    assert!(
        placement.left() > size.left() + 140.0 && placement.right() < 360.0,
        "{placement:?}"
    );
    // The footer column: the buttons on the middle line of the window, ending 16 + 16 px from its right edge
    let (cancel, save) = (at(rect_of(&h, "pin-opt-cancel")), at(rect_of(&h, "pin-opt-save")));
    assert!(cancel.right() < save.left(), "{cancel:?} {save:?}");
    assert!((save.center().y - 280.0).abs() <= 2.0, "{save:?}");
    assert!((760.0 - save.right() - 32.0).abs() <= 1.0, "{save:?}");
}
