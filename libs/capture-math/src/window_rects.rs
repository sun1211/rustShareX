//! Window and control rectangles for the region overlay and z-order hit testing.
//!
//! Original: `WindowsRectangleList`, `SimpleWindowInfo`. Ported from: `$TS features/capture/window-rects.ts`.

use std::collections::HashSet;
use sx_geometry::{Physical, Point, Rect};

/// One window (or control, when nested) as the platform reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowCandidate {
    /// Platform handle.
    pub handle: String,
    /// Visible.
    pub visible: bool,
    /// DWM-cloaked (other virtual desktops, suspended apps).
    pub cloaked: bool,
    /// Window class name.
    pub class_name: String,
    /// Tool window with no-activate: never the app the user means.
    pub tool_window_no_activate: bool,
    /// Frame rectangle.
    pub rect: Rect<Physical>,
    /// Client area, when it differs from the frame.
    pub client_rect: Option<Rect<Physical>>,
    /// Child windows in z-order.
    pub children: Vec<WindowCandidate>,
}

/// A rectangle the overlay can hover and select.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowRectangle {
    /// Platform handle.
    pub handle: String,
    /// Rectangle.
    pub rect: Rect<Physical>,
    /// True for top-level windows, false for client areas and controls.
    pub is_window: bool,
}

/// Options of the list.
#[derive(Clone, Debug, Default)]
pub struct WindowRectangleOptions {
    /// `IncludeChildWindows` (DetectControls).
    pub include_child_windows: bool,
    /// `IgnoreHandleList` (the capture overlays themselves).
    pub ignore_handles: HashSet<String>,
    /// `IgnoreClassNameList`; `None` uses [`DEFAULT_IGNORED_CLASS_NAMES`].
    pub ignore_class_names: Option<Vec<String>>,
}

/// The default ignored class (the NVIDIA overlay).
pub const DEFAULT_IGNORED_CLASS_NAMES: [&str; 1] = ["CEF-OSC-WIDGET"];

/// `Rectangle.IsValid()`: positive width and height.
fn is_valid(r: &Rect<Physical>) -> bool {
    r.width > 0.0 && r.height > 0.0
}

/// `Rectangle.Contains(Rectangle)`.
fn contains_rect(outer: &Rect<Physical>, inner: &Rect<Physical>) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

/// Walk state.
struct Walk<'a> {
    options: &'a WindowRectangleOptions,
    ignored_classes: Vec<String>,
    collected: Vec<WindowRectangle>,
    parents: HashSet<String>,
}

impl Walk<'_> {
    /// Visits a window; `clip` is the parent's rectangle for controls and `None` for top-level windows.
    fn visit(&mut self, w: &WindowCandidate, clip: Option<&Rect<Physical>>) {
        // Overlays of ShareX itself and invisible windows never count
        if self.options.ignore_handles.contains(&w.handle) || !w.visible {
            return;
        }
        let is_window = clip.is_none();
        let class_ignored =
            !w.class_name.is_empty() && self.ignored_classes.contains(&w.class_name.to_lowercase());
        // Top-level windows have extra filters: cloaked ones, ignored classes, and non-activatable tool windows
        if is_window && (w.cloaked || class_ignored || w.tool_window_no_activate) {
            return;
        }
        // Controls are clipped to the visible part of their parent
        let rect = clip.map_or(w.rect, |parent| w.rect.intersect(parent));
        // Nothing visible left after clipping
        if !is_valid(&rect) || (!is_window && rect.is_empty()) {
            return;
        }
        // Children first (a control is in front of its window); a handle is expanded only once
        if self.options.include_child_windows && self.parents.insert(w.handle.clone()) {
            // Each child is clipped to this window's rectangle
            for child in &w.children {
                self.visit(child, Some(&rect));
            }
        }
        // The client area is offered separately when it differs from the frame
        if let Some(client) = w
            .client_rect
            .filter(|c| is_valid(c) && *c != rect)
            .filter(|_| is_window)
        {
            self.collected.push(WindowRectangle {
                handle: w.handle.clone(),
                rect: client,
                is_window: false,
            });
        }
        self.collected.push(WindowRectangle {
            handle: w.handle.clone(),
            rect,
            is_window,
        });
    }
}

/// `GetWindowInfoList`: walks the windows front to back; each window adds its controls (clipped), then its client
/// area, then itself. Controls and client areas fully inside an earlier (higher) entry are dropped.
pub fn build_window_rectangles(
    windows: &[WindowCandidate],
    options: &WindowRectangleOptions,
) -> Vec<WindowRectangle> {
    // The configured class names, or the default list
    let ignored_classes: Vec<String> = match &options.ignore_class_names {
        Some(names) => names.iter().map(|c| c.to_lowercase()).collect(),
        None => DEFAULT_IGNORED_CLASS_NAMES
            .iter()
            .map(|c| c.to_lowercase())
            .collect(),
    };
    let mut walk = Walk {
        options,
        ignored_classes,
        collected: Vec::new(),
        parents: HashSet::new(),
    };
    // Top-level windows in z-order, frontmost first
    for w in windows {
        walk.visit(w, None);
    }
    let mut result: Vec<WindowRectangle> = Vec::new();
    // Walk in collection order so "earlier" means "in front"
    for entry in walk.collected {
        // Windows are always kept; only non-windows can be hidden
        let visible = entry.is_window
            || !result
                .iter()
                .any(|earlier| contains_rect(&earlier.rect, &entry.rect));
        // Hidden controls are dropped
        if visible {
            result.push(entry);
        }
    }
    result
}

/// `ContainsPoint`: half-open containment on a rectangle with positive size.
pub fn rectangle_contains_point(r: &Rect<Physical>, p: Point<Physical>) -> bool {
    r.width > 0.0 && r.height > 0.0 && r.contains(p)
}

/// The topmost rectangle under a point (the list is front to back).
pub fn hit_test_window_rectangles(
    list: &[WindowRectangle],
    point: Point<Physical>,
) -> Option<&WindowRectangle> {
    list.iter()
        .find(|entry| rectangle_contains_point(&entry.rect, point))
}

/// The hover rectangle: the window clipped to the captured area, `None` when nothing is left.
pub fn hover_rectangle_in(window: Rect<Physical>, area: Rect<Physical>) -> Option<Rect<Physical>> {
    let clipped = window.intersect(&area);
    (!clipped.is_empty()).then_some(clipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64, w: f64, h: f64) -> Rect<Physical> {
        Rect::new(x, y, w, h)
    }

    fn win(handle: &str, rect: Rect<Physical>) -> WindowCandidate {
        WindowCandidate {
            handle: handle.into(),
            visible: true,
            cloaked: false,
            class_name: "Normal".into(),
            tool_window_no_activate: false,
            rect,
            client_rect: None,
            children: Vec::new(),
        }
    }

    fn off() -> WindowRectangleOptions {
        WindowRectangleOptions::default()
    }

    fn handles(list: &[WindowRectangle]) -> Vec<&str> {
        list.iter().map(|w| w.handle.as_str()).collect()
    }

    /// Covers: [F-RGN-15]
    #[test]
    fn lists_windows_front_to_back_and_skips_unwanted_ones() {
        // Ported: capture.test.ts "lists windows front to back and skips invisible, cloaked, tool and ignored ones"
        let mut overlay = win("overlay", r(0.0, 0.0, 1920.0, 1080.0));
        overlay.tool_window_no_activate = true;
        let mut hidden = win("hidden", r(0.0, 0.0, 10.0, 10.0));
        // Each unwanted window differs from a normal one in one property
        hidden.visible = false;
        let mut cloaked = win("cloaked", r(0.0, 0.0, 10.0, 10.0));
        cloaked.cloaked = true;
        let mut nvidia = win("nvidia", r(0.0, 0.0, 10.0, 10.0));
        nvidia.class_name = "cef-osc-widget".into();
        let windows = [
            overlay,
            win("top", r(100.0, 100.0, 500.0, 400.0)),
            hidden,
            cloaked,
            nvidia,
            win("ours", r(0.0, 0.0, 10.0, 10.0)),
            win("zero", r(0.0, 0.0, 0.0, 10.0)),
            win("back", r(0.0, 0.0, 1920.0, 1080.0)),
        ];
        let options = WindowRectangleOptions {
            ignore_handles: HashSet::from(["ours".to_owned()]),
            ..off()
        };
        let list = build_window_rectangles(&windows, &options);
        assert_eq!(handles(&list), ["top", "back"]);
        assert!(list.iter().all(|w| w.is_window));
    }

    /// Covers: [F-RGN-15]
    #[test]
    fn offers_the_client_area_before_the_window() {
        let mut w = win("w", r(0.0, 0.0, 400.0, 300.0));
        w.client_rect = Some(r(8.0, 30.0, 384.0, 262.0));
        assert_eq!(
            build_window_rectangles(&[w.clone()], &off()),
            vec![
                WindowRectangle {
                    handle: "w".into(),
                    rect: r(8.0, 30.0, 384.0, 262.0),
                    is_window: false
                },
                WindowRectangle {
                    handle: "w".into(),
                    rect: r(0.0, 0.0, 400.0, 300.0),
                    is_window: true
                },
            ]
        );
        // A client area equal to the frame is not repeated
        w.client_rect = Some(r(0.0, 0.0, 400.0, 300.0));
        assert_eq!(build_window_rectangles(&[w], &off()).len(), 1);
    }

    /// Covers: [F-RGN-15]
    #[test]
    fn includes_controls_clipped_to_their_parent() {
        // Ported: capture.test.ts "includes controls clipped to their parent when DetectControls is on"
        let mut hidden_child = win("invisibleChild", r(0.0, 0.0, 50.0, 50.0));
        hidden_child.visible = false;
        let mut parent = win("w", r(0.0, 0.0, 400.0, 300.0));
        parent.children = vec![
            win("button", r(350.0, 250.0, 200.0, 100.0)),
            hidden_child,
            win("outside", r(900.0, 900.0, 50.0, 50.0)),
        ];
        assert_eq!(
            handles(&build_window_rectangles(&[parent.clone()], &off())),
            ["w"]
        );
        let with = WindowRectangleOptions {
            include_child_windows: true,
            ..off()
        };
        assert_eq!(
            build_window_rectangles(&[parent], &with),
            vec![
                WindowRectangle {
                    handle: "button".into(),
                    rect: r(350.0, 250.0, 50.0, 50.0),
                    is_window: false
                },
                WindowRectangle {
                    handle: "w".into(),
                    rect: r(0.0, 0.0, 400.0, 300.0),
                    is_window: true
                },
            ]
        );
    }

    /// Covers: [F-RGN-15]
    #[test]
    fn drops_controls_hidden_behind_a_window_in_front() {
        // The first button lies inside the front window, the second does not
        let front = win("front", r(0.0, 0.0, 500.0, 500.0));
        let mut back = win("back", r(100.0, 100.0, 800.0, 800.0));
        back.children = vec![
            win("hiddenButton", r(120.0, 120.0, 50.0, 50.0)),
            win("visibleButton", r(600.0, 600.0, 100.0, 100.0)),
        ];
        let with = WindowRectangleOptions {
            include_child_windows: true,
            ..off()
        };
        assert_eq!(
            handles(&build_window_rectangles(&[front, back], &with)),
            ["front", "visibleButton", "back"]
        );
    }

    /// Covers: [F-RGN-15]
    #[test]
    fn expands_a_handle_only_once() {
        // The same window listed twice contributes its control once
        let mut parent = win("w", r(0.0, 0.0, 400.0, 300.0));
        parent.children = vec![win("c", r(10.0, 10.0, 20.0, 20.0))];
        let with = WindowRectangleOptions {
            include_child_windows: true,
            ..off()
        };
        let list = build_window_rectangles(&[parent.clone(), parent], &with);
        assert_eq!(list.iter().filter(|e| e.handle == "c").count(), 1);
    }

    /// Covers: [FS-05-10]
    #[test]
    fn hit_tests_with_half_open_edges_and_clips_the_hover() {
        // Ported: capture.test.ts "hit-tests with half-open edges and clips the hover to the captured area"
        let list = vec![
            WindowRectangle {
                handle: "a".into(),
                rect: r(10.0, 10.0, 100.0, 100.0),
                is_window: true,
            },
            WindowRectangle {
                handle: "b".into(),
                rect: r(0.0, 0.0, 500.0, 500.0),
                is_window: true,
            },
        ];
        let at = |x, y| hit_test_window_rectangles(&list, Point::new(x, y)).map(|w| w.handle.as_str());
        assert_eq!(at(10.0, 10.0), Some("a"));
        assert_eq!(at(110.0, 50.0), Some("b"));
        assert_eq!(at(600.0, 600.0), None);
        assert!(!rectangle_contains_point(
            &r(0.0, 0.0, 0.0, 5.0),
            Point::new(0.0, 0.0)
        ));
        let area = r(0.0, 0.0, 1920.0, 1080.0);
        assert_eq!(
            hover_rectangle_in(r(-50.0, -50.0, 100.0, 100.0), area),
            Some(r(0.0, 0.0, 50.0, 50.0))
        );
        assert_eq!(hover_rectangle_in(r(2000.0, 0.0, 10.0, 10.0), area), None);
    }
}
