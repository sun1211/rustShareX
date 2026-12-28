//! Pure look functions: widget state in, colours out. No `Ui` here, so the drawing code stays free of decisions (§8).

use crate::theme::{
    Theme,
    generated::{RADIUS_SM, SPACE_2},
};
use egui::{Color32, Sense, Stroke};

/// Opacity of a disabled control: `.btn[disabled]`, `.check.disabled`, `.menu .mi.dis` are all `opacity: .4`
/// (`sharex-design.html:293`, `:336`).
pub const DISABLED_OPACITY: f32 = 0.4;

/// Side padding of `.btn` (`padding: 0 14px`): the kit has no 14 px spacing token, so the number lives here.
pub const SPACE_14: f32 = 14.0;
/// Side padding of `.btn.lg` (`padding: 0 18px`).
pub const SPACE_18: f32 = 18.0;
/// The 1 px border of `.btn`, which sits outside the padding.
pub const BUTTON_BORDER: f32 = 1.0;

/// Button flavours: Electron's `ButtonVariant` (`$TS packages/ui-dom/src/primitives/button.tsx`) and the kit classes they map to
/// (`sharex-design.html:267-303`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    /// `.btn`: bordered control; the accent gradient when `active` (`.btn.active`).
    Default,
    /// `.btn.primary`: the accent gradient, no border.
    Primary,
    /// `.btn.ghost`: no fill and no border until hovered.
    Ghost,
    /// `.btn.subtle`: accent tint and accent text.
    Subtle,
    /// `.btn.danger`: error-tinted fill and border, error text (a destructive action that is not the main one).
    Danger,
    /// `.btn.danger.solid`: the solid cancel red, white text, never an accent fill.
    DangerSolid,
    /// `.btn.task-cancel`: same red as `DangerSolid`.
    TaskCancel,
    /// `.btn.task-continue`: the solid continue green, white text.
    TaskContinue,
    /// `.btn.tool`: square toolbar button; active is the accent tint.
    Toolbar,
    /// Electron's `picker` variant, which the kit draws as `.btn.ghost`.
    Picker,
    /// Electron's `transparent` variant, which the kit draws as `.btn.ghost`.
    Transparent,
}

/// What the pointer and keyboard are doing to a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Interaction {
    /// Pointer over it.
    pub hovered: bool,
    /// Pointer button held on it.
    pub pressed: bool,
    /// Keyboard focus.
    pub focused: bool,
    /// Whether the user may operate it.
    pub enabled: bool,
}

/// Colours of one button state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonLook {
    /// Background fill.
    pub fill: Color32,
    /// 1px border.
    pub border: Color32,
    /// Label and glyph colour.
    pub text: Color32,
    /// Keyboard focus ring (2px accent), fully transparent when not focused.
    pub focus: Stroke,
    /// The accent gradient (start, end) painted instead of `fill`, when the state has one.
    pub gradient: Option<(Color32, Color32)>,
}

/// Reads the interaction state off a response.
pub fn get_interaction(response: &egui::Response, enabled: bool) -> Interaction {
    Interaction {
        hovered: response.hovered(),
        pressed: response.is_pointer_button_down_on(),
        focused: response.has_focus(),
        enabled,
    }
}

/// Whether the keyboard moved the focus last (`:focus-visible`): a key press says yes, a pointer press says no, and with neither the
/// answer of the previous pass stands.
pub fn get_keyboard_focus(previous: bool, key_pressed: bool, pointer_pressed: bool) -> bool {
    // A key press wins over a press of the pointer in the same pass; with neither nothing changes
    if key_pressed {
        true
    } else if pointer_pressed {
        false
    } else {
        previous
    }
}

/// Reads the interaction state of a button: like [`get_interaction`], but the focus counts only after a key press. A button
/// that took the focus when its dialog opened has no ring at rest (`.btn:focus-visible`, `sharex-design.html:274`).
pub fn get_button_interaction(response: &egui::Response, enabled: bool) -> Interaction {
    let mut state = get_interaction(response, enabled);
    // A key press event or a pointer press of this pass (read before the data lock is taken)
    let (key_pressed, pointer_pressed) = response.ctx.input(|i| {
        (
            i.events
                .iter()
                .any(|event| matches!(event, egui::Event::Key { pressed: true, .. })),
            i.pointer.any_pressed(),
        )
    });
    // The last input kind is kept in the context between passes
    let key = egui::Id::unique("sx-keyboard-focus");
    let keyboard = response.ctx.data_mut(|data| {
        let now = get_keyboard_focus(
            data.get_temp::<bool>(key).unwrap_or(false),
            key_pressed,
            pointer_pressed,
        );
        data.insert_temp(key, now);
        now
    });
    // The ring needs the focus and the keyboard
    state.focused &= keyboard;
    state
}

/// Disabled controls ignore clicks but stay hoverable for tooltips.
pub fn get_sense(enabled: bool) -> Sense {
    // Enabled controls take clicks and focus
    if enabled { Sense::click() } else { Sense::hover() }
}

/// The corner radius of controls.
pub fn get_radius() -> f32 {
    RADIUS_SM
}

/// The focus ring: accent, 2px, only while focused.
pub fn get_focus_stroke(theme: &Theme, focused: bool) -> Stroke {
    // No ring when unfocused
    if focused {
        Stroke::new(SPACE_2, theme.accent.start)
    } else {
        Stroke::NONE
    }
}

/// Dims a colour for a disabled control.
pub fn get_dimmed(color: Color32, enabled: bool) -> Color32 {
    // Only disabled controls fade
    if enabled {
        color
    } else {
        color.gamma_multiply(DISABLED_OPACITY)
    }
}

/// The bare colours of one button state, before the disabled dimming.
struct Raw {
    /// Fill.
    fill: Color32,
    /// Border.
    border: Color32,
    /// Label and glyph.
    text: Color32,
    /// The gradient that replaces the fill.
    gradient: Option<(Color32, Color32)>,
}

/// The variant whose colours apply: `active` turns a plain, ghost or primary button into the primary look
/// (`.btn.primary, .btn.active`); the other variants keep their own.
fn get_effective_variant(variant: ButtonVariant, active: bool) -> ButtonVariant {
    // Only these variants take the accent when active
    match (variant, active) {
        (ButtonVariant::Default | ButtonVariant::Ghost | ButtonVariant::Picker, true) => {
            ButtonVariant::Primary
        }
        (other, _) => other,
    }
}

/// A fill from the pointer state: `down` wins over `hot` over `rest`.
fn pick(down: bool, hot: bool, rest: Color32, hover: Color32, pressed: Color32) -> Color32 {
    // Pressed beats hovered beats idle
    if down {
        pressed
    } else if hot {
        hover
    } else {
        rest
    }
}

/// Colours of the plain `.btn`.
fn get_default_colors(theme: &Theme, hot: bool, down: bool) -> Raw {
    let p = theme.palette();
    Raw {
        fill: pick(down, hot, p.control_bg, p.control_hover, p.control_pressed),
        // Hover darkens the border only on bordered buttons
        border: if hot {
            p.control_border_hover
        } else {
            p.control_border
        },
        text: p.text,
        gradient: None,
    }
}

/// Colours of `.btn.primary` / `.btn.active`: the gradient at rest, flat `accent-hover` and `accent-pressed` after.
fn get_primary_colors(theme: &Theme, hot: bool, down: bool) -> Raw {
    let a = &theme.accent;
    Raw {
        fill: pick(down, hot, a.start, a.hover, a.end),
        border: Color32::TRANSPARENT,
        text: a.foreground,
        // Only the resting button has the gradient
        gradient: (!hot && !down).then_some((a.start, a.end)),
    }
}

/// Colours of the variants that are a tint or a solid colour, not a bordered control.
fn get_flat_colors(theme: &Theme, variant: ButtonVariant, hot: bool, down: bool) -> Raw {
    let (p, a) = (theme.palette(), &theme.accent);
    let none = Color32::TRANSPARENT;
    let on = hot || down;
    // One arm per variant, each straight from its kit rule
    match variant {
        ButtonVariant::Subtle => Raw {
            // Hover and press use the stronger tint
            fill: if on { a.subtle_hover } else { a.subtle },
            border: none,
            text: a.start,
            gradient: None,
        },
        ButtonVariant::Danger => Raw {
            // 24 % of the error colour while hot, 14 % at rest
            fill: p.error.gamma_multiply(if on { 0.24 } else { 0.14 }),
            border: p.error.gamma_multiply(0.45),
            text: p.error,
            gradient: None,
        },
        ButtonVariant::DangerSolid | ButtonVariant::TaskCancel => Raw {
            // The lighter red `#EF4444` while hot
            fill: if on {
                Color32::from_rgb(0xEF, 0x44, 0x44)
            } else {
                p.task_cancel
            },
            border: none,
            text: Color32::WHITE,
            gradient: None,
        },
        ButtonVariant::TaskContinue => Raw {
            // The lighter green `#13DD9A` while hot
            fill: if on {
                Color32::from_rgb(0x13, 0xDD, 0x9A)
            } else {
                p.task_continue
            },
            border: none,
            text: Color32::WHITE,
            gradient: None,
        },
        // Ghost and its two aliases: nothing until hovered (the other variants never get here, they have their own function)
        ButtonVariant::Ghost
        | ButtonVariant::Picker
        | ButtonVariant::Transparent
        | ButtonVariant::Default
        | ButtonVariant::Primary
        | ButtonVariant::Toolbar => Raw {
            // Ghost shows `control-hover` only while hot
            fill: if on { p.control_hover } else { none },
            border: none,
            text: p.text,
            gradient: None,
        },
    }
}

/// Colours of `.btn.tool`: secondary text, `control-hover` on hover; active is the accent tint.
fn get_tool_colors(theme: &Theme, active: bool, hot: bool, down: bool) -> Raw {
    let (p, a) = (theme.palette(), &theme.accent);
    let on = hot || down;
    // Active changes the tint and the text; hover changes the tint
    let (fill, text) = match (active, on) {
        (true, true) => (a.subtle_hover, a.start),
        (true, false) => (a.subtle, a.start),
        (false, true) => (p.control_hover, p.text),
        (false, false) => (Color32::TRANSPARENT, p.text_secondary),
    };
    Raw {
        fill,
        border: Color32::TRANSPARENT,
        text,
        gradient: None,
    }
}

/// Colours of a button in a state (`sharex-design.html:267-299`).
pub fn get_button_look(theme: &Theme, variant: ButtonVariant, active: bool, i: Interaction) -> ButtonLook {
    // Hover and press only count while enabled
    let hot = i.hovered && i.enabled;
    let down = i.pressed && i.enabled;
    let effective = get_effective_variant(variant, active);
    // The variant picks the colour set
    let raw = match effective {
        ButtonVariant::Default => get_default_colors(theme, hot, down),
        ButtonVariant::Primary => get_primary_colors(theme, hot, down),
        ButtonVariant::Toolbar => get_tool_colors(theme, active, hot, down),
        // Everything else is a tint, a solid colour or ghost
        other @ (ButtonVariant::Ghost
        | ButtonVariant::Subtle
        | ButtonVariant::Danger
        | ButtonVariant::DangerSolid
        | ButtonVariant::TaskCancel
        | ButtonVariant::TaskContinue
        | ButtonVariant::Picker
        | ButtonVariant::Transparent) => get_flat_colors(theme, other, hot, down),
    };
    ButtonLook {
        fill: get_dimmed(raw.fill, i.enabled),
        border: get_dimmed(raw.border, i.enabled),
        text: get_dimmed(raw.text, i.enabled),
        focus: get_focus_stroke(theme, i.focused),
        gradient: raw
            .gradient
            .map(|(from, to)| (get_dimmed(from, i.enabled), get_dimmed(to, i.enabled))),
    }
}

/// Fill and knob of a checkbox / switch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToggleLook {
    /// Box or track fill (the flat fallback when there is a gradient).
    pub fill: Color32,
    /// The accent gradient (start, end) that replaces the fill when on.
    pub gradient: Option<(Color32, Color32)>,
    /// Box or track border.
    pub border: Color32,
    /// Width of the border: 1.5 px on a checkbox box (`.check .box`), 1 px on a switch.
    pub border_width: f32,
    /// Check mark or knob.
    pub mark: Color32,
    /// Label colour.
    pub text: Color32,
    /// Keyboard focus ring.
    pub focus: Stroke,
}

/// Colours of a checkbox or switch in a state (`sharex-design.html:326-336`): the accent gradient when on; off follows the
/// kind. Electron changes nothing on hover, so neither does this.
pub fn get_toggle_look(theme: &Theme, kind: super::ToggleKind, on: bool, i: Interaction) -> ToggleLook {
    let p = theme.palette();
    let a = &theme.accent;
    // On is the accent right to its edge (`border-color: transparent`); off depends on the kind
    let (fill, border, border_width, mark, gradient) = match (kind, on) {
        (_, true) => (
            a.start,
            Color32::TRANSPARENT,
            1.0,
            a.foreground,
            Some((a.start, a.end)),
        ),
        (super::ToggleKind::Checkbox, false) => {
            (p.control_bg, p.control_border_hover, 1.5, p.text_secondary, None)
        }
        (super::ToggleKind::Switch, false) => {
            (p.control_pressed, p.control_border, 1.0, p.text_secondary, None)
        }
    };
    ToggleLook {
        fill: get_dimmed(fill, i.enabled),
        gradient: gradient.map(|(from, to)| (get_dimmed(from, i.enabled), get_dimmed(to, i.enabled))),
        border: get_dimmed(border, i.enabled),
        border_width,
        mark: get_dimmed(mark, i.enabled),
        text: get_dimmed(p.text, i.enabled),
        focus: get_focus_stroke(theme, i.focused),
    }
}

/// The next value of a toggle: flips on a click.
pub fn get_toggled(on: bool, clicked: bool) -> bool {
    // A click flips, anything else keeps
    on != clicked
}

/// Filled share of a progress bar, clamped to 0..=1; NaN counts as empty.
pub fn get_progress_fraction(value: f32) -> f32 {
    // NaN compares false everywhere, so test it first
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Brightness of a skeleton block at `time` seconds, 0.45 to 1.0: one slow breath every 1.6 s.
pub fn get_skeleton_strength(time: f64) -> f32 {
    let breath = (time / 1.6 * std::f64::consts::TAU).cos() as f32;
    egui::lerp(0.45..=1.0, (breath + 1.0) / 2.0)
}

/// Position of the sliding segment of an indeterminate bar at `time` seconds: (start, end) in 0..=1.
pub fn get_indeterminate_span(time: f64) -> (f32, f32) {
    // One sweep every 1.2s; the segment is 30% wide and clipped to the track
    let phase = (time / 1.2).fract() as f32;
    let start = phase * 1.3 - 0.3;
    (start.max(0.0), (start + 0.3).min(1.0))
}

/// Colours of a text-like field (text field, number field, select button).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldLook {
    /// Background fill.
    pub fill: Color32,
    /// 1px border.
    pub border: Color32,
    /// Entered text colour.
    pub text: Color32,
    /// Placeholder colour.
    pub hint: Color32,
    /// Keyboard focus ring.
    pub focus: Stroke,
}

/// Colours of a field: the accent border while focused, the error colour when invalid, the disabled fill and text when disabled.
pub fn get_field_look(theme: &Theme, i: Interaction, invalid: bool) -> FieldLook {
    let p = theme.palette();
    // Border priority: invalid, then focus, then hover, then rest
    let border = if invalid {
        p.error
    } else if i.focused {
        theme.accent.start
    } else if i.hovered && i.enabled {
        p.control_border_hover
    } else {
        p.control_border
    };
    // A disabled field takes the design's disabled fill and text colours and keeps its border (`.input.disabled`)
    let (fill, text, hint) = if i.enabled {
        (p.control_bg, p.text, p.text_tertiary)
    } else {
        (p.control_disabled, p.text_disabled, p.text_disabled)
    };
    FieldLook {
        fill,
        border,
        text,
        hint,
        focus: get_focus_stroke(theme, i.focused),
    }
}

/// Colours of one row of a list, menu or popup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowLook {
    /// Row background.
    pub fill: Color32,
    /// Accent gradient painted instead of `fill` (a hovered menu row).
    pub gradient: Option<(Color32, Color32)>,
    /// Label colour.
    pub text: Color32,
    /// Shortcut and secondary text colour.
    pub secondary: Color32,
    /// Colour of the detail line under a label (`.s`): the secondary text colour of the palette.
    pub detail: Color32,
    /// Leading glyph colour.
    pub icon: Color32,
    /// Colour of the 3 px bar at the left edge (the selected list row).
    pub bar: Option<Color32>,
}

/// The design-kit class a row follows: the popup row of a select, `.li` of a list box, `.tree .ti` or `.menu .mi`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// A row of a select popup.
    Popup,
    /// A row of a list box (`.li`).
    List,
    /// A row of a tree (`.tree .ti`).
    Tree,
    /// A row of a menu (`.menu .mi`).
    Menu,
}

/// Colours of a popup row: the subtle accent when highlighted (pointer or keyboard), the accent text when selected.
pub fn get_row_look(theme: &Theme, highlighted: bool, selected: bool, enabled: bool) -> RowLook {
    let p = theme.palette();
    let a = &theme.accent;
    // Only enabled rows react to the pointer or keyboard highlight
    let fill = if highlighted && enabled {
        a.subtle
    } else {
        Color32::TRANSPARENT
    };
    // The selected row reads in the accent, others in the normal text colour
    let text = if selected { a.start } else { p.text };
    RowLook {
        fill,
        gradient: None,
        text: get_dimmed(text, enabled),
        secondary: get_dimmed(p.text_tertiary, enabled),
        detail: get_dimmed(p.text_secondary, enabled),
        icon: get_dimmed(p.text_tertiary, enabled),
        bar: None,
    }
}

/// The fill of a list or tree row: the accent tint when selected (it wins over the hover), the control hover fill under the pointer, else none.
fn get_tint_fill(theme: &Theme, selected: bool, hot: bool) -> Color32 {
    // `.li.on` / `.ti.on` come after the hover rule in the CSS, so the selection wins
    if selected {
        theme.accent.subtle
    } else if hot {
        theme.palette().control_hover
    } else {
        Color32::TRANSPARENT
    }
}

/// The label colour of a tree row: the accent when selected, the text colour under the pointer, else secondary (`.tree .ti`).
fn get_tree_text(theme: &Theme, selected: bool, hot: bool) -> Color32 {
    let p = theme.palette();
    // Selected first, then hover
    if selected {
        theme.accent.start
    } else if hot {
        p.text
    } else {
        p.text_secondary
    }
}

/// Colours of a list, tree or menu row as the design CSS gives them: `.li` (hover fill, tint and bar when selected), `.tree .ti`
/// (secondary text, accent text and tint when selected) and `.menu .mi` (the accent gradient and its ink when hovered).
pub fn get_css_row_look(
    theme: &Theme,
    kind: RowKind,
    highlighted: bool,
    selected: bool,
    enabled: bool,
) -> RowLook {
    let p = theme.palette();
    let a = &theme.accent;
    // The pointer or keyboard only reaches enabled rows
    let hot = highlighted && enabled;
    // A hovered menu row is the accent gradient with the accent ink; otherwise plain text and an accent glyph
    let (menu_text, menu_icon) = if hot {
        (a.foreground, a.foreground)
    } else {
        (p.text, a.start)
    };
    // Each kind has its own fill, gradient, label and glyph colours, and bar
    let (fill, gradient, text, icon, bar) = match kind {
        // `.li`: the label keeps the text colour and the bar marks the selection
        RowKind::List => (
            get_tint_fill(theme, selected, hot),
            None,
            p.text,
            p.text_secondary,
            selected.then_some(a.start),
        ),
        // `.tree .ti`: the glyph follows the label
        RowKind::Tree => {
            let text = get_tree_text(theme, selected, hot);
            (get_tint_fill(theme, selected, hot), None, text, text, None)
        }
        // `.menu .mi`: the gradient and the accent ink on hover (the glyph inherits it), the accent glyph otherwise
        RowKind::Menu | RowKind::Popup => (
            Color32::TRANSPARENT,
            hot.then_some((a.start, a.end)),
            menu_text,
            menu_icon,
            None,
        ),
    };
    // The shortcut of a hovered menu row inherits the ink at 80 %
    let secondary = if hot && kind == RowKind::Menu {
        a.foreground.gamma_multiply(0.8)
    } else {
        p.text_tertiary
    };
    RowLook {
        fill,
        gradient,
        text: get_dimmed(text, enabled),
        secondary: get_dimmed(secondary, enabled),
        detail: get_dimmed(p.text_secondary, enabled),
        icon: get_dimmed(icon, enabled),
        bar,
    }
}

/// Colours of a tab header.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabLook {
    /// Label colour.
    pub text: Color32,
    /// 2px underline (transparent unless selected).
    pub underline: Color32,
    /// Background (hover only).
    pub fill: Color32,
}

/// Colours of a tab: accent text and underline when selected, hover fill, dimmed when disabled.
pub fn get_tab_look(theme: &Theme, selected: bool, i: Interaction) -> TabLook {
    let p = theme.palette();
    let a = &theme.accent;
    // Selected tabs use the accent, others the secondary text without an underline
    let (text, underline) = if selected {
        (a.start, a.start)
    } else {
        (p.text_secondary, Color32::TRANSPARENT)
    };
    // Hover tints unselected tabs only
    let fill = if i.hovered && i.enabled && !selected {
        p.control_hover
    } else {
        Color32::TRANSPARENT
    };
    TabLook {
        text: get_dimmed(text, i.enabled),
        underline: get_dimmed(underline, i.enabled),
        fill,
    }
}

/// Colours of one segment of a segmented control (`.seg > span`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentLook {
    /// Label colour.
    pub text: Color32,
    /// Background of the segment (the selected one is raised).
    pub fill: Color32,
}

/// Colours of a segment: the selected one is raised with the primary text, the others show secondary text that
/// brightens under the pointer, and a disabled segment fades.
pub fn get_segment_look(theme: &Theme, selected: bool, i: Interaction) -> SegmentLook {
    let p = theme.palette();
    // `.seg > span.on { background: bg-elevated }`, the rest has none
    let fill = if selected {
        p.bg_elevated
    } else {
        Color32::TRANSPARENT
    };
    // Primary text for the selected segment and for a hovered one, secondary otherwise
    let text = if selected || (i.hovered && i.enabled) {
        p.text
    } else {
        p.text_secondary
    };
    SegmentLook {
        text: get_dimmed(text, i.enabled),
        fill,
    }
}

/// Colours of a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderLook {
    /// Empty track.
    pub track: Color32,
    /// Filled part of the track: the start of the accent gradient.
    pub fill: Color32,
    /// The end of the accent gradient of the filled part.
    pub fill_end: Color32,
    /// Thumb.
    pub thumb: Color32,
    /// Thumb outline.
    pub thumb_border: Color32,
    /// Value label colour.
    pub text: Color32,
    /// Keyboard focus ring.
    pub focus: Stroke,
}

/// Colours of a slider (`sharex-design.html:339-343`): the `control-pressed` track, the accent gradient fill, a white thumb with
/// a 2 px accent border. Electron changes nothing on hover.
pub fn get_slider_look(theme: &Theme, i: Interaction) -> SliderLook {
    let p = theme.palette();
    let a = &theme.accent;
    SliderLook {
        track: get_dimmed(p.control_pressed, i.enabled),
        fill: get_dimmed(a.start, i.enabled),
        fill_end: get_dimmed(a.end, i.enabled),
        thumb: get_dimmed(Color32::WHITE, i.enabled),
        thumb_border: get_dimmed(a.start, i.enabled),
        text: get_dimmed(p.text_secondary, i.enabled),
        focus: get_focus_stroke(theme, i.focused),
    }
}

/// Fill and text of a capsule (accent pill).
pub fn get_capsule_look(theme: &Theme) -> (Color32, Color32) {
    (theme.accent.start, theme.accent.foreground)
}

/// The radio dot colours: (ring, dot); the dot is transparent when not selected.
pub fn get_radio_look(theme: &Theme, selected: bool, i: Interaction) -> (Color32, Color32) {
    let p = theme.palette();
    // Selected: accent ring and an accent dot (`.radio.on .box::after`); otherwise the `border-hover` ring, with no hover change
    let (ring, dot) = if selected {
        (theme.accent.start, theme.accent.start)
    } else {
        (p.control_border_hover, Color32::TRANSPARENT)
    };
    (get_dimmed(ring, i.enabled), get_dimmed(dot, i.enabled))
}
