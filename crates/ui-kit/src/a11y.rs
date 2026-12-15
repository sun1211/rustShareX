//! Stable accessibility ids and AccessKit annotations (convention §8, `docs/design/components.md`).
//!
//! Every widget takes a stable `s-…` id from its caller (never derived from translated text) and publishes it as the
//! AccessKit `author_id`, so E2E tests and screen-reader scripts find controls independently of the UI language.

use egui::{Context, Response, accesskit};

/// Every id starts with this.
pub const ID_PREFIX: &str = "s-";

/// Whether `id` is a valid stable id: `s-` then lower-case ASCII words joined by single hyphens.
pub fn is_valid_id(id: &str) -> bool {
    // Prefix, then at least one character
    let Some(rest) = id.strip_prefix(ID_PREFIX) else {
        return false;
    };
    // Words of lower-case letters and digits, never empty (no leading, trailing or doubled hyphen)
    !rest.is_empty()
        && rest.split('-').all(|word| {
            !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// Builds `s-<part>-<part>…`, turning each part into a valid word (lower case, other characters dropped).
pub fn make_id(parts: &[&str]) -> String {
    let mut id = String::from(ID_PREFIX.trim_end_matches('-'));
    // One word per part, empty words skipped
    for part in parts {
        let word: String = part
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        // A part with no usable characters adds nothing
        if !word.is_empty() {
            id.push('-');
            id.push_str(&word);
        }
    }
    id
}

/// Publishes the stable id of a widget as the AccessKit author id.
pub fn annotate(ctx: &Context, response: &Response, id: &str) {
    // Returns `None` when AccessKit is off or the widget is hidden: nothing to publish then
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_author_id(id.to_owned()));
}

/// Overrides the AccessKit role of a widget (e.g. `Switch` for a toggle drawn as a checkbox).
pub fn set_role(ctx: &Context, response: &Response, role: accesskit::Role) {
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_role(role));
}

/// Publishes a numeric value range (progress bars, sliders).
pub fn set_range(ctx: &Context, response: &Response, min: f64, max: f64, value: Option<f64>) {
    let _ = ctx.accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(min);
        node.set_max_numeric_value(max);
        // An indeterminate bar publishes no value
        if let Some(v) = value {
            node.set_numeric_value(v);
        }
    });
}

/// Publishes the accessible name of a widget.
pub fn set_label(ctx: &Context, response: &Response, label: &str) {
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_label(label.to_owned()));
}

/// Publishes the numeric step of a spin button or slider.
pub fn set_step(ctx: &Context, response: &Response, step: f64) {
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_numeric_value_step(step));
}

/// Publishes the text value of a widget (the selected option of a combo box).
pub fn set_value(ctx: &Context, response: &Response, value: &str) {
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_value(value.to_owned()));
}

/// Publishes whether a popup owner (combo box, menu button) is expanded.
pub fn set_expanded(ctx: &Context, response: &Response, expanded: bool) {
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_expanded(expanded));
}

/// Publishes the selected state of a tab or list option.
pub fn set_selected(ctx: &Context, response: &Response, selected: bool) {
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_selected(selected));
}

/// Publishes the keyboard shortcut of a command (menu items).
pub fn set_shortcut(ctx: &Context, response: &Response, shortcut: &str) {
    let _ = ctx.accesskit_node_builder(response.id, |node| {
        node.set_keyboard_shortcut(shortcut.to_owned())
    });
}

/// Publishes a description (helper text under a switch row).
pub fn set_description(ctx: &Context, response: &Response, description: &str) {
    let _ = ctx.accesskit_node_builder(response.id, |node| node.set_description(description.to_owned()));
}

/// Gives a container `Ui` (group, list, dialog) its role, name and stable id.
pub fn describe_ui(ui: &egui::Ui, role: accesskit::Role, label: &str, id: &str) {
    let _ = ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(role);
        node.set_label(label.to_owned());
        node.set_author_id(id.to_owned());
    });
}

/// Gives the node of a container the rectangle it was drawn in, in points. `describe_ui` runs before the contents are laid
/// out and cannot know it; a picture of the container (the e2e capture of a dialog card) is cropped to this rectangle.
pub fn set_bounds(ctx: &egui::Context, id: egui::Id, rect: egui::Rect) {
    let _ = ctx.accesskit_node_builder(id, |node| {
        // egui's rectangle in points is accesskit's `x0 y0 x1 y1`
        node.set_bounds(accesskit::Rect {
            x0: f64::from(rect.min.x),
            y0: f64::from(rect.min.y),
            x1: f64::from(rect.max.x),
            y1: f64::from(rect.max.y),
        });
    });
}

/// Gives a container `Ui` a role and stable id but no name (menus, whose items name them).
pub fn describe_unnamed_ui(ui: &egui::Ui, role: accesskit::Role, id: &str) {
    let _ = ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(role);
        node.set_author_id(id.to_owned());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-A11Y-IDS] valid ids.
    #[test]
    fn valid_ids_are_accepted() {
        assert!(is_valid_id("s-upload-start"));
        assert!(is_valid_id("s-a"));
        assert!(is_valid_id("s-tab-2"));
    }

    /// Covers: [F-A11Y-IDS] malformed ids are rejected: prefix, case, spaces, hyphens, translated text.
    #[test]
    fn invalid_ids_are_rejected() {
        for bad in [
            "", "s-", "s", "upload", "S-upload", "s-Upload", "s--a", "s-a-", "s-a b", "s-a_b", "s-é", "x-a",
        ] {
            assert!(!is_valid_id(bad), "{bad:?}");
        }
    }

    /// Covers: [F-A11Y-IDS] `make_id` always yields a valid id from messy parts and never keeps unicode text.
    #[test]
    fn make_id_normalises() {
        assert_eq!(make_id(&["settings", "Save"]), "s-settings-save");
        assert_eq!(make_id(&["a b", "C_d"]), "s-ab-cd");
        // Parts with nothing usable are skipped; the result is still a prefix only, which is not valid
        assert_eq!(make_id(&["é", ""]), "s");
        assert!(!is_valid_id(&make_id(&[])));
        assert!(is_valid_id(&make_id(&["x"])));
    }
}
