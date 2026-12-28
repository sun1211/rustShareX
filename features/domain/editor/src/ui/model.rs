//! What the editor screen shows, decided before any drawing: texts, menu rows and which parts are visible.

use crate::context_menu::{ContextMenuState, MenuEntry, context_menu_entries};
use crate::session::Screen;
use crate::state::EditorState;
use crate::viewport::image_to_screen;
use sx_annotations::AnnotationType;

/// One row of the context menu with its text resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuRow {
    /// The command id, or the separator id.
    pub id: &'static str,
    /// The translation key of the label; empty for a separator.
    pub label_key: &'static str,
    /// The shortcut hint as this OS writes it.
    pub shortcut: String,
    /// The command does not apply right now.
    pub disabled: bool,
    /// A divider line instead of a command.
    pub separator: bool,
}

/// Everything the screen draws, from the state.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorView {
    /// Which screen.
    pub screen: Screen,
    /// A task-mode session (continue and cancel instead of save).
    pub task_mode: bool,
    /// The picture's size in image pixels.
    pub image_size: (u32, u32),
    /// Zoom and offset of the picture on the canvas.
    pub zoom: f64,
    /// Where the picture's top-left corner is on the canvas.
    pub offset: (f64, f64),
    /// Selection handles at canvas-relative screen positions.
    pub handles: Vec<(f64, f64)>,
    /// The box being drawn with the Text tool, as two opposite canvas-relative corners.
    pub text_box: Option<[(f64, f64); 2]>,
    /// The context menu rows.
    pub menu: Vec<MenuRow>,
    /// The exit confirmation is open.
    pub exit_dialog: bool,
    /// The start screen and the New image dialog.
    pub start: super::start::StartView,
}

/// Builds the view of a state.
#[must_use]
pub fn build_view(state: &EditorState, task_mode: bool, mac: bool, exit_dialog: bool) -> EditorView {
    let viewport = state.viewport();
    let (width, height) = state.core.canvas_size();
    // Handles and boxes are stored in image coordinates and drawn at screen positions
    let on_canvas = |x: f64, y: f64| {
        let at = image_to_screen(viewport, crate::viewport::Pt { x, y });
        (at.x, at.y)
    };
    let handles = state
        .core
        .selection_handles()
        .iter()
        .map(|h| on_canvas(h.position.x, h.position.y))
        .collect();
    // A text without words draws nothing itself, so its box is shown while it is drawn
    let text_box = state
        .core
        .drawing_annotation()
        .filter(|a| a.annotation_type() == AnnotationType::Text)
        .map(|a| [a.start_point, a.end_point].map(|p| on_canvas(p.x, p.y)));
    let menu_state = ContextMenuState {
        can_undo: state.core.can_undo(),
        can_redo: state.core.can_redo(),
        has_selection: state.core.selected_annotation().is_some(),
        has_annotations: !state.core.annotations().is_empty(),
        // Paste also reads the system clipboard (Original: `OnPasteRequested` checks files and bitmaps first)
        can_paste: true,
        toolbars_hidden: state.toolbars_hidden,
    };
    EditorView {
        screen: state.session.screen(),
        task_mode,
        image_size: (width, height),
        zoom: viewport.zoom,
        offset: (viewport.offset_x, viewport.offset_y),
        handles,
        text_box,
        menu: context_menu_entries(menu_state, mac)
            .into_iter()
            .map(menu_row)
            .collect(),
        exit_dialog,
        start: super::start::StartView::default(),
    }
}

/// One entry as a row.
fn menu_row(entry: MenuEntry) -> MenuRow {
    match entry {
        MenuEntry::Item {
            id,
            label,
            shortcut,
            disabled,
            ..
        } => MenuRow {
            id,
            label_key: label,
            shortcut,
            disabled,
            separator: false,
        },
        MenuEntry::Separator { id } => MenuRow {
            id,
            label_key: "",
            shortcut: String::new(),
            disabled: true,
            separator: true,
        },
    }
}
