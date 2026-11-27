//! Keyboard helpers shared by the widgets: arrow keys are consumed here so egui's own focus movement and text
//! editing never see them twice.

use egui::{Key, Modifiers, Ui};

/// The direction of a pair of presses: `+1` for the forward key, `-1` for the backward one, `0` for neither or both.
pub(crate) fn get_delta(forward: bool, backward: bool) -> isize {
    // A press of both keys cancels out
    isize::from(forward) - isize::from(backward)
}

/// Consumes the down/right and up/left arrows and returns the direction they asked for.
pub(crate) fn take_arrows(ui: &Ui) -> isize {
    let forward = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
    let backward = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
    get_delta(forward, backward)
}

/// Consumes the left and right arrows (tab lists run horizontally) and returns the direction.
pub(crate) fn take_horizontal_arrows(ui: &Ui) -> isize {
    let forward = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight));
    let backward = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft));
    get_delta(forward, backward)
}

/// The keys a roving group (tabs, radios) reacted to in one pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct GroupKeys {
    /// `+1` next, `-1` previous, `0` none.
    pub delta: isize,
    /// Home was pressed.
    pub home: bool,
    /// End was pressed.
    pub end: bool,
}

/// Consumes the group keys when the group owns the focus (`active`); horizontal groups use Left/Right, others Up/Down.
pub(crate) fn take_group_keys(ui: &Ui, active: bool, horizontal: bool) -> GroupKeys {
    // Keys of an unfocused group belong to someone else
    if !active {
        return GroupKeys::default();
    }
    GroupKeys {
        delta: get_axis_delta(ui, horizontal),
        home: take_key(ui, Key::Home),
        end: take_key(ui, Key::End),
    }
}

/// The arrow direction on the group's axis.
fn get_axis_delta(ui: &Ui, horizontal: bool) -> isize {
    // Tab lists run left to right, everything else top to bottom
    if horizontal {
        take_horizontal_arrows(ui)
    } else {
        take_arrows(ui)
    }
}

/// Consumes one key press and reports whether it happened.
pub(crate) fn take_key(ui: &Ui, key: Key) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
}

#[cfg(test)]
mod tests {
    use super::get_delta;

    /// Covers: [F-WIDGETS-KEYS] forward, backward and both-or-neither directions.
    #[test]
    fn delta_follows_the_pressed_keys() {
        assert_eq!(get_delta(true, false), 1);
        assert_eq!(get_delta(false, true), -1);
        // Both or neither press is no move
        assert_eq!(get_delta(true, true), 0);
        assert_eq!(get_delta(false, false), 0);
    }
}
