//! Pure look functions: widget state in, colours out. No `Ui` here, so the drawing code stays free of decisions (§8).

use crate::theme::{
    Theme,
    generated::{RADIUS_SM, SPACE_2},
};
use egui::{Color32, Sense, Stroke};

/// Opacity of a disabled control (`docs/design/design-system.md` §6).
pub const DISABLED_OPACITY: f32 = 0.35;

/// Button flavours of `docs/design/components.md` §1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Bordered control; the accent fill when `active`.
    Default,
    /// Square toolbar button: no border until hovered.
    Toolbar,
    /// Transparent until hovered or pressed.
    Picker,
    /// Never draws a background.
    Transparent,
    /// A solid red button for a destructive answer (`.btn.danger.solid`): white text, never an accent fill.
    Danger,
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

/// Colours of a button in a state (design-system §6).
pub fn get_button_look(theme: &Theme, variant: ButtonVariant, active: bool, i: Interaction) -> ButtonLook {
    let p = theme.palette();
    let a = &theme.accent;
    // Hover and press only count while enabled
    let hot = i.hovered && i.enabled;
    let down = i.pressed && i.enabled;
    // Neutral background of the state
    let neutral = if down {
        p.control_pressed
    } else if hot {
        p.control_hover
    } else {
        p.control_bg
    };
    // Variant decides the resting fill and border
    let (mut fill, mut border) = match variant {
        ButtonVariant::Default => (
            neutral,
            // Hover darkens the border only on bordered buttons
            if hot {
                p.control_border_hover
            } else {
                p.control_border
            },
        ),
        ButtonVariant::Toolbar => (
            // Toolbar buttons show a background only while hot
            if hot || down {
                neutral
            } else {
                Color32::TRANSPARENT
            },
            Color32::TRANSPARENT,
        ),
        ButtonVariant::Picker => (
            // Pickers use the disabled-bg shade as their hover fill
            if hot || down {
                p.control_disabled
            } else {
                Color32::TRANSPARENT
            },
            Color32::TRANSPARENT,
        ),
        ButtonVariant::Transparent => (Color32::TRANSPARENT, Color32::TRANSPARENT),
        ButtonVariant::Danger => (
            // `.btn.task-cancel`: the cancel red, a lighter red (`#EF4444`) while hot, no border
            if hot || down {
                Color32::from_rgb(0xEF, 0x44, 0x44)
            } else {
                p.task_cancel
            },
            Color32::TRANSPARENT,
        ),
    };
    // The danger button's text is white on its red fill
    let mut text = if variant == ButtonVariant::Danger {
        Color32::WHITE
    } else {
        p.text
    };
    // Active buttons take the accent and ignore hover, except Transparent which never has a background and Danger which
    // keeps its red
    if active && !matches!(variant, ButtonVariant::Transparent | ButtonVariant::Danger) {
        fill = a.start;
        border = a.border;
        text = a.foreground;
    }
    ButtonLook {
        fill: get_dimmed(fill, i.enabled),
        border: get_dimmed(border, i.enabled),
        text: get_dimmed(text, i.enabled),
        focus: get_focus_stroke(theme, i.focused),
    }
}

/// Fill and knob of a checkbox / switch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToggleLook {
    /// Box or track fill.
    pub fill: Color32,
    /// Box or track border.
    pub border: Color32,
    /// Check mark or knob.
    pub mark: Color32,
    /// Label colour.
    pub text: Color32,
    /// Keyboard focus ring.
    pub focus: Stroke,
}

/// Colours of a checkbox or switch in a state: accent when on, control colours when off.
pub fn get_toggle_look(theme: &Theme, on: bool, i: Interaction) -> ToggleLook {
    let p = theme.palette();
    let a = &theme.accent;
    // On state is the accent right to its edge (`.check.on .box { border-color: transparent }`); off state follows the
    // control hover colours
    let (fill, border, mark) = if on {
        (a.start, Color32::TRANSPARENT, a.foreground)
    } else if i.hovered && i.enabled {
        (p.control_hover, p.control_border_hover, p.text_secondary)
    } else {
        (p.control_bg, p.control_border, p.text_secondary)
    };
    ToggleLook {
        fill: get_dimmed(fill, i.enabled),
        border: get_dimmed(border, i.enabled),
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

/// Colours of a field: the accent border while focused, the error colour when invalid, dimmed when disabled.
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
    FieldLook {
        fill: get_dimmed(p.control_bg, i.enabled),
        border: get_dimmed(border, i.enabled),
        text: get_dimmed(p.text, i.enabled),
        hint: get_dimmed(p.text_tertiary, i.enabled),
        focus: get_focus_stroke(theme, i.focused),
    }
}

/// Colours of a row in a menu, list or popup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowLook {
    /// Row background.
    pub fill: Color32,
    /// Label colour.
    pub text: Color32,
    /// Shortcut and secondary text colour.
    pub secondary: Color32,
}

/// Colours of a row: the subtle accent when highlighted (pointer or keyboard), the accent text when selected.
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
        text: get_dimmed(text, enabled),
        secondary: get_dimmed(p.text_tertiary, enabled),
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
    /// Filled part of the track.
    pub fill: Color32,
    /// Thumb.
    pub thumb: Color32,
    /// Thumb outline.
    pub thumb_border: Color32,
    /// Value label colour.
    pub text: Color32,
    /// Keyboard focus ring.
    pub focus: Stroke,
}

/// Colours of a slider: accent track fill, a lighter thumb while hovered or dragged.
pub fn get_slider_look(theme: &Theme, i: Interaction) -> SliderLook {
    let p = theme.palette();
    let a = &theme.accent;
    // The thumb brightens on hover and while dragged
    let thumb = if (i.hovered || i.pressed) && i.enabled {
        a.hover
    } else {
        a.start
    };
    SliderLook {
        track: get_dimmed(p.control_border, i.enabled),
        fill: get_dimmed(a.start, i.enabled),
        thumb: get_dimmed(thumb, i.enabled),
        thumb_border: get_dimmed(a.border, i.enabled),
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
    // Selected radios take the accent ring and a foreground dot on it
    let (ring, dot) = if selected {
        (theme.accent.start, theme.accent.foreground)
    } else if i.hovered && i.enabled {
        (p.control_border_hover, Color32::TRANSPARENT)
    } else {
        (p.control_border, Color32::TRANSPARENT)
    };
    (get_dimmed(ring, i.enabled), get_dimmed(dot, i.enabled))
}
