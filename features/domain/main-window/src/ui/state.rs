//! The interaction state of the main window: selection, drag, open popup, context menu (S-SHELL-01).
//!
//! Original: `MainWindow` code-behind fields. Ported from: `$TS main-window.tsx` state hooks. Plain data plus pure
//! transitions; drawing code reads it and `events` changes it.

use crate::selection::{ClickModifiers, EMPTY_SELECTION, Selection, select_on_click, select_on_context};
use crate::ui::pictures::Pictures;
use crate::ui::popup::{RowHover, path_after_hover};
use std::collections::HashMap;
use std::ops::Range;

/// A context menu waiting on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenu {
    /// Where the pointer was.
    pub pos: (f32, f32),
    /// The tasks it acts on (empty for the empty-area menu).
    pub ids: Vec<String>,
    /// The submenus entered.
    pub path: Vec<String>,
}

/// The open navigation popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavPopup {
    /// The navigation entry that owns it.
    pub nav: String,
    /// The nested submenus entered.
    pub path: Vec<String>,
}

/// Everything the main window remembers between frames.
#[derive(Debug)]
pub struct MainState {
    /// The selected tiles.
    pub selection: Selection,
    /// The tile being dragged.
    pub drag: Option<String>,
    /// The tile the drag hovers.
    pub combine_over: Option<String>,
    /// The open navigation popup (a submenu or the tools flyout).
    pub nav: Option<NavPopup>,
    /// The entry whose popup a hover switch opened (its click keeps it open).
    pub hover_switched: Option<String>,
    /// The open context menu.
    pub context: Option<ContextMenu>,
    /// Always on top.
    pub topmost: bool,
    /// The Tools flyout is in edit mode.
    pub tools_editing: bool,
    /// The tile range the last frame drew.
    pub drawn: Range<usize>,
    /// The tiles whose picture may load now.
    pub near: Range<usize>,
    /// Where each drawn tile sits this frame.
    pub rects: HashMap<String, egui::Rect>,
    /// The pictures of the tiles, loaded as the tiles come near the screen.
    pub pictures: Pictures,
}

impl Default for MainState {
    fn default() -> Self {
        Self {
            selection: EMPTY_SELECTION,
            drag: None,
            combine_over: None,
            nav: None,
            hover_switched: None,
            context: None,
            topmost: false,
            tools_editing: false,
            drawn: 0..0,
            near: 0..0,
            rects: HashMap::new(),
            pictures: Pictures::default(),
        }
    }
}

impl MainState {
    /// A click on tile `id`; `order` is the visible tile order.
    pub fn click_tile(&mut self, id: &str, order: &[String], mods: ClickModifiers) {
        self.selection = select_on_click(&self.selection, id, order, mods);
        // A click elsewhere ends any context menu
        self.context = None;
    }

    /// A right click on tile `id`: it joins the selection unless it is selected already, then the menu opens.
    pub fn context_tile(&mut self, id: &str, pos: (f32, f32)) {
        self.selection = select_on_context(&self.selection, id);
        self.nav = None;
        self.context = Some(ContextMenu {
            pos,
            ids: self.selection.selected.clone(),
            path: Vec::new(),
        });
    }

    /// A right click on the empty area.
    pub fn context_background(&mut self, pos: (f32, f32)) {
        self.nav = None;
        self.context = Some(ContextMenu {
            pos,
            ids: Vec::new(),
            path: Vec::new(),
        });
    }

    /// Every tile selected (Ctrl/Cmd+A).
    pub fn select_all(&mut self, order: &[String]) {
        self.selection = Selection {
            selected: order.to_vec(),
            anchor: order.first().cloned(),
        };
    }

    /// A click on a navigation entry with a popup: open it, or close it when it is the open one.
    pub fn toggle_nav(&mut self, nav: &str) {
        self.context = None;
        let switched = self.hover_switched.take().as_deref() == Some(nav);
        let is_open = self.nav.as_ref().is_some_and(|p| p.nav == nav);
        // Clicking the open entry closes it, unless the hover just switched to it
        self.nav = if is_open && !switched {
            None
        } else {
            Some(NavPopup {
                nav: nav.to_owned(),
                path: Vec::new(),
            })
        };
    }

    /// The pointer moved onto a navigation entry.
    pub fn hover_nav(&mut self, nav: &str, has_popup: bool) {
        let open = self.nav.as_ref().map(|p| p.nav.as_str());
        let next = crate::ui::popup::nav_after_hover(open, nav, has_popup);
        // Hovering the open entry keeps its nested path
        if next.as_deref() == open {
            return;
        }
        // The popup follows the hovered entry only while one is open
        self.hover_switched = next.clone();
        self.nav = next.map(|nav| NavPopup {
            nav,
            path: Vec::new(),
        });
    }

    /// Whether level `depth` of the open popup is shown (0 = the first).
    pub fn is_level_open(&self, depth: usize) -> bool {
        // The navigation popup wins when both exist (they never do together)
        let path = match (&self.nav, &self.context) {
            (Some(popup), _) => &popup.path,
            (None, Some(menu)) => &menu.path,
            (None, None) => return false,
        };
        depth <= path.len()
    }

    /// The pointer entered or clicked a row of the open popup (navigation or context). Returns whether the open path changed.
    pub fn hover_row(&mut self, hover: &RowHover) -> bool {
        // The navigation popup wins when both exist (they never do together)
        let path = match (&mut self.nav, &mut self.context) {
            (Some(popup), _) => &mut popup.path,
            (None, Some(menu)) => &mut menu.path,
            // Nothing is open, so nothing changes
            (None, None) => return false,
        };
        let next = path_after_hover(path, hover);
        let changed = *path != next;
        *path = next;
        changed
    }

    /// Closes every popup and menu.
    pub fn close_popups(&mut self) {
        self.nav = None;
        self.context = None;
        self.tools_editing = false;
    }

    /// Whether a popup or menu is open.
    pub fn has_popup(&self) -> bool {
        self.nav.is_some() || self.context.is_some()
    }

    /// Ends a drag.
    pub fn end_drag(&mut self) {
        self.drag = None;
        self.combine_over = None;
    }

    /// Drops ids that left the list from the selection and the drag.
    pub fn prune(&mut self, order: &[String]) {
        self.selection = crate::selection::prune_selection(&self.selection, order);
        // The dragged tile may have been removed
        if self.drag.as_ref().is_some_and(|d| !order.contains(d)) {
            self.end_drag();
        }
    }
}
