//! Selection of the thumbnail grid (Original: list-box selection with Ctrl/Shift click) as pure functions.
//!
//! Ported from: `$TS packages/ui-dom/src/main-window/selection.ts`.

/// The selected tile ids and the tile a Shift range starts from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// Selected ids in selection order.
    pub selected: Vec<String>,
    /// The last plain or Ctrl-clicked tile.
    pub anchor: Option<String>,
}

/// Nothing selected.
pub const EMPTY_SELECTION: Selection = Selection {
    selected: Vec::new(),
    anchor: None,
};

/// Modifier keys held during a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClickModifiers {
    /// Ctrl (Cmd on macOS) held.
    pub ctrl: bool,
    /// Shift held.
    pub shift: bool,
}

/// The selection after clicking `clicked`; `order` is the visible order of the tiles.
pub fn select_on_click(
    state: &Selection,
    clicked: &str,
    order: &[String],
    mods: ClickModifiers,
) -> Selection {
    // Shift: select the range between the anchor and the clicked tile (the anchor stays)
    if let (true, Some(anchor)) = (mods.shift, state.anchor.as_deref()) {
        let from = order.iter().position(|id| id == anchor);
        let to = order.iter().position(|id| id == clicked);
        // The anchor may have left the list meanwhile: then it is a plain click
        if let (Some(from), Some(to)) = (from, to) {
            // The range in visible order, either direction
            return Selection {
                selected: order[from.min(to)..=from.max(to)].to_vec(),
                anchor: state.anchor.clone(),
            };
        }
    }
    // Ctrl: toggle the tile in the selection
    if mods.ctrl {
        let mut selected = state.selected.clone();
        // Already selected: remove it, else append it
        match selected.iter().position(|id| id == clicked) {
            Some(i) => {
                selected.remove(i);
            }
            None => selected.push(clicked.to_owned()),
        }
        // The toggled tile becomes the anchor
        return Selection {
            selected,
            anchor: Some(clicked.to_owned()),
        };
    }
    // Plain click: only this tile
    Selection {
        selected: vec![clicked.to_owned()],
        anchor: Some(clicked.to_owned()),
    }
}

/// A right click keeps the selection on a selected tile, else selects that tile (list-box behaviour).
pub fn select_on_context(state: &Selection, clicked: &str) -> Selection {
    // Inside the selection nothing changes
    if state.selected.iter().any(|id| id == clicked) {
        return state.clone();
    }
    Selection {
        selected: vec![clicked.to_owned()],
        anchor: Some(clicked.to_owned()),
    }
}

/// Drops tiles that no longer exist (removed tasks).
pub fn prune_selection(state: &Selection, order: &[String]) -> Selection {
    let has = |id: &String| order.contains(id);
    let selected: Vec<String> = state.selected.iter().filter(|id| has(id)).cloned().collect();
    // The anchor survives only while its tile exists
    let anchor = state.anchor.clone().filter(has);
    Selection { selected, anchor }
}
