//! The frame of a tool window (`.tool-root` > `.tool-split`): an optional toolbar band, an optional left and right pane, an
//! optional footer band and the middle; and the labelled row of its cards.
//!
//! Original: none (a design-kit surface). Ported from: `$TS packages/ui-dom/src/tools/kit/tool-kit.tsx`, the `.tool-list`,
//! `.tool-main`, `.tool-side`, `.toolbar`, `.footer` rules of `theme/styles.ts` and `theme/generated/kit-css.ts`, and the
//! `.row` rule with its `@container (max-width: 400px)` form.

use super::surfaces::{classic_scroll_area, form_row_named};
use crate::theme::Theme;
use egui::{Frame, Margin, RichText, Stroke, Ui};

/// One side pane of a tool window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pane {
    /// Its width in points, the border included.
    pub width: f32,
    /// Padding on every side.
    pub pad: i8,
    /// Space between its rows.
    pub gap: f32,
}

impl Pane {
    /// The file list pane (`.tool-list`).
    pub const LIST: Self = Self {
        width: 260.0,
        pad: 12,
        gap: 8.0,
    };
    /// The options pane (`.tool-side`).
    pub const SIDE: Self = Self {
        width: 320.0,
        pad: 16,
        gap: 12.0,
    };
    /// The padded middle (`.tool-main`); its width is whatever the other panes leave.
    pub const MAIN: Self = Self {
        width: 0.0,
        pad: 16,
        gap: 8.0,
    };
}

/// Which panes and bands a tool window has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolSpec<'a> {
    /// Prefix of the panes' own ids.
    pub id: &'a str,
    /// The height of the toolbar's row, `None` for a window without the bar.
    pub toolbar: Option<f32>,
    /// The pane at the left, when the window has one.
    pub left: Option<Pane>,
    /// The pane at the right, when the window has one.
    pub right: Option<Pane>,
    /// A band of buttons at the bottom (`.footer`).
    pub footer: bool,
    /// Padding and row space of the middle.
    pub main: Pane,
}

/// The part of the frame the caller is asked to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolPart {
    /// The toolbar band.
    Toolbar,
    /// The bottom band.
    Footer,
    /// The left pane.
    Left,
    /// The right pane.
    Right,
    /// The middle.
    Centre,
}

/// The toolbar band's padding (`.toolbar { padding: 6px 10px }`).
const BAR_PAD: Margin = Margin {
    left: 10,
    right: 10,
    top: 6,
    bottom: 6,
};
/// The line along the bottom of the toolbar band (`border-bottom: 1px`), which comes after the padding.
const BAR_LINE: i8 = 1;
/// Space between the things of a toolbar band.
const BAR_GAP: f32 = 4.0;
/// The bottom band's padding (`.footer { padding: 12px 16px }`).
const FOOT_PAD: Margin = Margin {
    left: 16,
    right: 16,
    top: 12,
    bottom: 12,
};
/// Space between the buttons of the bottom band.
const FOOT_GAP: f32 = 8.0;

/// Draws the frame; `add` draws one part at a time. Bands first, so that they span the whole width, then the side panes, then
/// the middle.
pub fn tool_frame(ui: &mut Ui, theme: &Theme, spec: &ToolSpec<'_>, mut add: impl FnMut(&mut Ui, ToolPart)) {
    // The toolbar band at the top
    spec.toolbar.iter().for_each(|row| {
        render_toolbar(ui, theme, spec.id, *row, &mut add);
    });
    // The band at the bottom
    if spec.footer {
        render_footer(ui, theme, spec.id, &mut add);
    }
    // The left pane has its line at the right
    spec.left.iter().for_each(|pane| {
        let panel = egui::Panel::left(format!("{}-left", spec.id));
        render_side(ui, theme, panel, pane, (ToolPart::Left, &mut add));
    });
    // The right pane has its line at the left
    spec.right.iter().for_each(|pane| {
        let panel = egui::Panel::right(format!("{}-right", spec.id));
        render_side(ui, theme, panel, pane, (ToolPart::Right, &mut add));
    });
    render_main(ui, theme, &spec.main, &mut add);
}

/// The toolbar band with its line along the bottom.
fn render_toolbar(ui: &mut Ui, theme: &Theme, id: &str, row: f32, add: &mut impl FnMut(&mut Ui, ToolPart)) {
    // One row on the toolbar fill, the line painted on the last pixel, under the padding
    let p = theme.palette();
    let band = egui::Panel::top(format!("{id}-toolbar"))
        .frame(Frame::new().fill(p.bg_toolbar).inner_margin(Margin {
            bottom: BAR_PAD.bottom + BAR_LINE,
            ..BAR_PAD
        }))
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = BAR_GAP;
            // The row is as high as the window's controls from its start
            ui.spacing_mut().interact_size.y = row;
            ui.horizontal(|ui| add(ui, ToolPart::Toolbar));
        });
    let rect = band.response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
}

/// The bottom band with its line along the top.
fn render_footer(ui: &mut Ui, theme: &Theme, id: &str, add: &mut impl FnMut(&mut Ui, ToolPart)) {
    // One row on the panel fill, the line painted over its first pixel
    let p = theme.palette();
    let band = egui::Panel::bottom(format!("{id}-footer"))
        .frame(Frame::new().fill(p.bg_panel).inner_margin(FOOT_PAD))
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = FOOT_GAP;
            ui.horizontal(|ui| add(ui, ToolPart::Footer));
        });
    let rect = band.response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, p.border));
}

/// One side pane: its fill, its padding, a scroll when it is too high, and the line against the middle.
fn render_side(
    ui: &mut Ui,
    theme: &Theme,
    panel: egui::Panel,
    pane: &Pane,
    (part, add): (ToolPart, &mut impl FnMut(&mut Ui, ToolPart)),
) {
    let p = theme.palette();
    let shown = panel
        .exact_size(pane.width)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.bg_panel))
        .show(ui, |ui| render_pane_rows(ui, theme, pane, (part, add)));
    let rect = shown.response.rect;
    // The line is on the edge that touches the middle
    let edge = get_inner_edge(part, rect);
    ui.painter()
        .vline(edge, rect.y_range(), Stroke::new(1.0, p.border));
}

/// Where the line of a side pane is: its right edge for the left pane, its left edge for the right one.
fn get_inner_edge(part: ToolPart, rect: egui::Rect) -> f32 {
    // Only the left pane has the middle at its right
    match part {
        ToolPart::Left => rect.right() - 0.5,
        ToolPart::Right | ToolPart::Centre | ToolPart::Toolbar | ToolPart::Footer => rect.left() + 0.5,
    }
}

/// The rows of a pane, scrolled when they do not fit.
fn render_pane_rows(
    ui: &mut Ui,
    theme: &Theme,
    pane: &Pane,
    (part, add): (ToolPart, &mut impl FnMut(&mut Ui, ToolPart)),
) {
    // The pane scrolls with the classic bar at its edge, and its padding is inside what scrolls (`.tool-side { padding: 16px;
    // overflow: auto }`), so the bar takes 15 px from the room between the padding and the edge
    let height = ui.available_height();
    classic_scroll_area(ui, theme, height, |ui| {
        Frame::new().inner_margin(pane.pad).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = pane.gap;
            add(ui, part);
        });
    });
}

/// The middle.
fn render_main(ui: &mut Ui, theme: &Theme, pane: &Pane, add: &mut impl FnMut(&mut Ui, ToolPart)) {
    let fill = theme.palette().bg_app;
    egui::CentralPanel::default()
        .frame(Frame::new().fill(fill))
        .show(ui, |ui| {
            render_pane_rows(ui, theme, pane, (ToolPart::Centre, add))
        });
}

/// Widest card whose labels go above their controls (`@container (max-width: 400px) { .row { grid-template-columns: 1fr } }`).
const STACK_AT: f32 = 400.0;
/// Space between a stacked label and its control.
const STACK_GAP: f32 = 6.0;
/// The line height of a row's label.
const LABEL_LINE: f32 = 18.0;

/// A labelled row (`.row`): the label beside the control in a wide card, above it in a narrow one. The label is a node, the
/// control keeps its own accessible name.
pub fn tool_row<R>(ui: &mut Ui, theme: &Theme, label: &str, add_control: impl FnOnce(&mut Ui) -> R) -> R {
    // A narrow card stacks label and control
    if ui.available_width() <= STACK_AT {
        render_stacked(ui, theme, label, add_control)
    } else {
        render_beside(ui, theme, label, add_control)
    }
}

/// Space between the controls of one row (`.row .ctl { gap: 8px }`).
const CONTROL_GAP: f32 = 8.0;

/// The label in its column, the controls beside it with their own gap rather than the label's. The row is as high as what it
/// holds (a slider's line is lower than a box).
fn render_beside<R>(ui: &mut Ui, theme: &Theme, label: &str, add_control: impl FnOnce(&mut Ui) -> R) -> R {
    let full = ui.spacing().interact_size.y;
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        let row = form_row_named(ui, theme, label, |ui| {
            // Inside the row the controls keep their usual height and gap
            ui.spacing_mut().interact_size.y = full;
            ui.spacing_mut().item_spacing.x = CONTROL_GAP;
            add_control(ui)
        });
        row.inner
    })
    .inner
}

/// The label above the control.
fn render_stacked<R>(ui: &mut Ui, theme: &Theme, label: &str, add_control: impl FnOnce(&mut Ui) -> R) -> R {
    // A row label is secondary text on the body line (`.row > .lbl`)
    let ink = theme.palette().text_secondary;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = STACK_GAP;
        ui.add(egui::Label::new(
            RichText::new(label)
                .font(crate::fonts::font(13.0, 500))
                .color(ink)
                .line_height(Some(LABEL_LINE)),
        ));
        add_control(ui)
    })
    .inner
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::theme::{Accent, Mode};
    use crate::widgets::{SegmentSpec, SliderSpec, segmented_choice, slider_row};
    use egui::accesskit::{Role, Toggled};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    /// The theme every frame is drawn with.
    fn theme(ui: &egui::Ui) -> Theme {
        let theme = Theme::new(Mode::Dark, Accent::default_accent());
        theme.apply(ui.ctx());
        theme
    }

    /// Covers: [UI-S-10-05] The panes of the old `.tool-split`: a 260 px list with 12 px of padding at the left, a 320 px side
    /// pane with 16 px at the right, the middle between them.
    #[test]
    fn the_panes_have_the_old_widths_and_paddings() {
        let spec = ToolSpec {
            id: "t",
            toolbar: None,
            left: Some(Pane::LIST),
            right: Some(Pane::SIDE),
            footer: false,
            main: Pane::MAIN,
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(980.0, 650.0))
            .build_ui_state(
                move |ui, seen: &mut Vec<(Option<ToolPart>, egui::Rect)>| {
                    let theme = theme(ui);
                    seen.clear();
                    // The harness has its own margin: the whole room is measured first
                    seen.push((None, ui.max_rect()));
                    // Every part reports the room it was given
                    tool_frame(ui, &theme, &spec, |ui, part| {
                        seen.push((Some(part), ui.max_rect()));
                    });
                },
                Vec::new(),
            );
        h.run_steps(3);
        let room = |part| h.state().iter().find(|(p, _)| *p == part).unwrap().1;
        let all = room(None);
        // Where a part starts and ends, measured from the window's left edge
        let span = |part| {
            let r = room(Some(part));
            (r.left() - all.left(), r.right() - all.left())
        };
        let wide = all.width();
        // Left: from the padding to the padding inside 260
        assert_eq!(span(ToolPart::Left), (12.0, 248.0));
        // Right: 320 wide against the right edge, 16 px in
        assert_eq!(span(ToolPart::Right), (wide - 304.0, wide - 16.0));
        // The middle lies between the two panes with its own 16 px
        assert_eq!(span(ToolPart::Centre), (276.0, wide - 336.0));
    }

    /// Covers: [UI-S-10-06] A row's label goes above its control in a narrow card and beside it in a wide one.
    #[test]
    fn a_row_stacks_in_a_narrow_card_only() {
        // The same row drawn at the width of a side card and of a middle card
        let draw = |width: f32| {
            let mut h = Harness::builder()
                .with_size(egui::vec2(width, 200.0))
                .build_ui(|ui| {
                    let theme = theme(ui);
                    tool_row(ui, &theme, "Width:", |ui| {
                        let control = ui.button("box");
                        crate::a11y::annotate(ui.ctx(), &control, "s-t-box");
                    });
                });
            h.run_steps(3);
            // Both are read from the tree: the label by its words, the control by its id
            let label = h.get_by_label("Width:").rect();
            let control = h.get_by(|n| n.author_id() == Some("s-t-box")).rect();
            (label, control)
        };
        let (label, control) = draw(300.0);
        assert!(control.top() >= label.bottom(), "{label:?} {control:?}");
        let (label, control) = draw(700.0);
        assert!(control.left() > label.right(), "{label:?} {control:?}");
    }

    /// Covers: [UI-S-10-09] In a wide row the controls sit 8 px apart (`.row .ctl { gap: 8px }`), not the 16 px of the label's
    /// gap; a row holding the slider is one 18 px line, as the old `.slider` row is.
    #[test]
    fn a_wide_rows_controls_are_8_apart_and_its_slider_row_is_one_line() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(700.0, 200.0))
            .build_ui_state(
                |ui, row: &mut f32| {
                    let theme = theme(ui);
                    tool_row(ui, &theme, "Folder:", |ui| {
                        ui.horizontal(|ui| {
                            // Two controls next to each other, as a field and its Browse button are
                            for id in ["s-t-one", "s-t-two"] {
                                let control = ui.button(id);
                                crate::a11y::annotate(ui.ctx(), &control, id);
                            }
                        });
                    });
                    let top = ui.cursor().top();
                    tool_row(ui, &theme, "Quality:", |ui| {
                        let spec = SliderSpec {
                            id: "s-t-slider",
                            label: "Quality",
                            min: 0.0,
                            max: 100.0,
                            step: 1.0,
                            suffix: "",
                            show_value: true,
                            enabled: true,
                            width: 300.0,
                        };
                        slider_row(ui, &theme, &spec, &mut 50.0);
                    });
                    // What the slider's row took, without the space after it
                    *row = ui.cursor().top() - top - ui.spacing().item_spacing.y;
                },
                0.0_f32,
            );
        h.run_steps(3);
        let rect = |id: &'static str| h.get_by(move |n| n.author_id() == Some(id)).rect();
        let gap = rect("s-t-two").left() - rect("s-t-one").right();
        assert_eq!(gap, 8.0);
        assert_eq!(*h.state(), 18.0);
    }

    /// Covers: [UI-S-10-07] The choice of a tool window is a radio group whose picked option is checked.
    #[test]
    fn a_choice_is_a_radio_group() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(300.0, 100.0))
            .build_ui_state(
                |ui, at: &mut usize| {
                    let theme = theme(ui);
                    let specs = ["Text", "Image"].map(|label| SegmentSpec {
                        // One id per option
                        id: if label == "Text" { "s-t-text" } else { "s-t-image" },
                        label,
                        icon: None,
                        enabled: true,
                    });
                    segmented_choice(ui, &theme, "s-t", "Type:", &specs, at);
                },
                0_usize,
            );
        h.run_steps(3);
        // The role and the checked state an assistive tool sees
        let checked = |h: &Harness<'_, usize>, id: &'static str| {
            let node = h.get_by(move |n| n.author_id() == Some(id));
            let node = node.accesskit_node();
            (node.role(), node.toggled())
        };
        assert_eq!(checked(&h, "s-t-text"), (Role::RadioButton, Some(Toggled::True)));
        assert_eq!(
            checked(&h, "s-t-image"),
            (Role::RadioButton, Some(Toggled::False))
        );
        // A click on the other option moves the check
        h.get_by(|n| n.author_id() == Some("s-t-image")).click();
        h.run_steps(3);
        assert_eq!(*h.state(), 1);
        assert_eq!(checked(&h, "s-t-image"), (Role::RadioButton, Some(Toggled::True)));
    }
}
