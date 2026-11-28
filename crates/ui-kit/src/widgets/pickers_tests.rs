//! Kittest cases of the editor pickers: choice grid, swatch row and colour panel.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::{ChoiceCell, ColorPanelSpec, Swatch, choice_grid, color_panel, swatch_row};
use crate::icons;
use crate::theme::{Accent, Mode, Theme};
use egui::Color32;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// Applies the theme the way the shell does.
fn setup(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    icons::install(ui.ctx());
    theme
}

fn has(h: &Harness<'_, impl Sized>, id: &'static str) -> bool {
    h.query_by(move |n| n.author_id() == Some(id)).is_some()
}

/// A click on a grid cell reports its flat index across rows; a disabled cell does not react.
#[test]
fn choice_grid_reports_the_clicked_cell() {
    let mut h = Harness::new_ui_state(
        |ui, picked: &mut Option<usize>| {
            let theme = setup(ui);
            let cells = [
                ChoiceCell {
                    id: "g-a",
                    label: "A",
                    selected: false,
                    enabled: true,
                },
                ChoiceCell {
                    id: "g-b",
                    label: "B",
                    selected: true,
                    enabled: true,
                },
                ChoiceCell {
                    id: "g-c",
                    label: "C",
                    selected: false,
                    enabled: true,
                },
                ChoiceCell {
                    id: "g-d",
                    label: "D",
                    selected: false,
                    enabled: false,
                },
            ];
            // Two columns: C starts the second row
            if let Some(i) = choice_grid(ui, &theme, &cells, 2) {
                *picked = Some(i);
            }
        },
        None,
    );
    h.run();
    h.get_by(|n| n.author_id() == Some("g-c")).click();
    h.run();
    assert_eq!(*h.state(), Some(2));
    // The disabled cell keeps the earlier pick
    h.get_by(|n| n.author_id() == Some("g-d")).click();
    h.run();
    assert_eq!(*h.state(), Some(2));
}

/// Swatches publish their ids and names; a click reports the index.
#[test]
fn swatch_row_picks_a_colour() {
    // Steps of `swatch_row_picks_a_colour`, in order
    let mut h = Harness::new_ui_state(
        |ui, picked: &mut Option<usize>| {
            let theme = setup(ui);
            let swatches = [
                Swatch {
                    id: "sw-one",
                    label: "#3B82F6",
                    color: Color32::BLUE,
                    selected: true,
                },
                Swatch {
                    id: "sw-two",
                    label: "#EF4444",
                    color: Color32::RED,
                    selected: false,
                },
            ];
            // `if let Some(i) = swatch_row(ui, &theme, &swatches)`: decided here
            if let Some(i) = swatch_row(ui, &theme, &swatches) {
                *picked = Some(i);
            }
        },
        None,
    );
    h.run();
    assert!(has(&h, "sw-one") && has(&h, "sw-two"));
    h.get_by_label("#EF4444").click();
    h.run();
    assert_eq!(*h.state(), Some(1));
}

/// The colour panel shows palette, recent colours, hex and opacity; a recent pick is reported apart from a palette pick.
#[test]
fn color_panel_reports_recent_picks() {
    // Steps of `color_panel_reports_recent_picks`, in order
    let mut h = Harness::new_ui_state(
        |ui, state: &mut (String, f64, Option<usize>)| {
            let theme = setup(ui);
            let palette = [Swatch {
                id: "cp-p0",
                label: "#111111",
                color: Color32::BLACK,
                selected: false,
            }];
            let recent = [Swatch {
                id: "cp-r0",
                label: "#222222",
                color: Color32::GRAY,
                selected: false,
            }];
            let spec = ColorPanelSpec {
                id: "cp",
                hex_label: "Hex",
                opacity_label: "Opacity",
                swatches: &palette,
                recent: &recent,
            };
            let out = color_panel(ui, &theme, &spec, &mut state.0, &mut state.1);
            // Record the recent pick
            if out.picked_recent.is_some() {
                state.2 = out.picked_recent;
            }
        },
        ("#3B82F6".to_owned(), 100.0, None),
    );
    h.run();
    // `for id in ["cp-p0", "cp-r0", "cp-hex", "cp-opacity"]`: decided here
    for id in ["cp-p0", "cp-r0", "cp-hex", "cp-opacity"] {
        assert!(has(&h, id), "{id}");
    }
    h.get_by(|n| n.author_id() == Some("cp-r0")).click();
    h.run();
    assert_eq!(h.state().2, Some(0));
}
