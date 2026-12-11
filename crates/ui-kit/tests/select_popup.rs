//! The select popup stays inside the window however many options it has (ui-kit `select`, UI policy "tall menus: maximum height
//! and scroll"; used by the Amazon S3 region list of the destination window, S-DEST-01, and every long option list).
//!
//! `select` shows its rows in a `ScrollArea` capped at the window height minus 2 * `SPACE_8`, so 40 rows make a popup that fits
//! the window and the lower options are reached by scrolling. The popup is measured through the area egui keeps for it
//! (`Memory::area_rect` of the popup id), which is the real size of the popup whether or not its rows are clipped.
//! The tests FAIL while the popup has no maximum height.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Popup, Rect, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_ui_kit::icons;
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::widgets::{SelectOption, SelectSpec, select};

/// The height of the window of the test, in points.
const WINDOW_HEIGHT: f32 = 400.0;

/// What the test keeps between frames: the selection and the popup's rectangle as egui last laid it out.
struct State {
    /// The selected option.
    selected: Option<usize>,
    /// The popup area of the select, once it is open.
    popup: Option<Rect>,
}

/// The labels of the 40 options.
fn labels() -> Vec<String> {
    (0..40).map(|n| format!("Option {n}")).collect()
}

/// Opens the select of 40 options in the 400 pt window and returns the rectangle egui keeps for its popup (the frame included).
fn opened_popup() -> Rect {
    let labels = labels();
    // The options live as long as the harness: the spec borrows them
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let mut harness = Harness::builder()
        .with_size(Vec2::new(400.0, WINDOW_HEIGHT))
        .build_ui_state(
            |ui, state: &mut State| {
                // The theme and the icons, as the shell sets them once
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                let spec = SelectSpec {
                    id: "s-many",
                    label: "Many",
                    options: &options,
                    placeholder: "Choose",
                    enabled: true,
                    width: 180.0,
                };
                let response = select(ui, &theme, &spec, &mut state.selected);
                // The rectangle egui keeps for the popup of this select (none until it was opened)
                let popup_id = Popup::default_response_id(&response);
                state.popup = ui.ctx().memory(|m| m.area_rect(popup_id));
            },
            State {
                selected: None,
                popup: None,
            },
        );
    harness.run();
    // 1. Open the select
    harness.get_by(|n| n.author_id() == Some("s-many")).click();
    harness.run();
    // 2. The popup is there and its first option is shown
    let popup = harness.state().popup.expect("the popup has an area");
    assert!(
        harness
            .query_by(|n| n.author_id() == Some("s-many-opt-0"))
            .is_some(),
        "the popup shows no options"
    );
    popup
}

/// Covers: [F-WIDGETS-SELECT][S-DEST-01] a select with 40 options in a 400 pt window opens a popup no taller than the window
#[test]
fn a_select_with_40_options_opens_a_popup_that_fits_the_window() {
    let popup = opened_popup();
    // The popup fits the window: not taller than it, and not below its bottom edge
    assert!(
        popup.height() <= WINDOW_HEIGHT,
        "the popup is {} high in a {WINDOW_HEIGHT} high window",
        popup.height()
    );
    assert!(
        popup.max.y <= WINDOW_HEIGHT,
        "the popup ends at y {} below the window bottom {WINDOW_HEIGHT}",
        popup.max.y
    );
}

/// Covers: [F-WIDGETS-SELECT][S-DEST-01] the scrolling part of a select popup is at most the window height minus 2 * SPACE_8 high
///
/// Without the cap egui only clips the popup to the screen, so its area is the whole 400 pt; with it the rows scroll inside
/// 400 - 2 * 8 (`SPACE_8` = 8, `theme/generated.rs`) = 384 pt, and the area is those 384 pt plus the popup frame: 6 pt margin
/// and 1 pt stroke on each side.
#[test]
fn a_select_popup_scrolls_inside_the_window_height_minus_two_space_8() {
    let popup = opened_popup();
    // 384 pt of rows + 2 * (6 + 1) pt of frame
    assert_eq!(popup.height(), 398.0, "the popup area {popup:?}");
}
