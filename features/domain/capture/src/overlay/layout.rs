//! Planning of the overlay windows: one per display, what changed since the last sync, which displays show.
//!
//! Original: none (WinForms makes one form over the whole virtual screen). Ported from: `$TS`
//! `apps/desktop/src/main/overlays/overlay-plan.ts` (plan P3-11) and `adapters/displays.ts` (`scaleDipRect`,
//! `physicalToDipRect`): a window is placed in points of its own display, the selection stays in virtual physical pixels.

use super::state::{PhysRect, Pt};
use sx_geometry::Rect;

/// One overlay window's display.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlaySpec {
    /// The display id.
    pub display_id: String,
    /// Physical bounds in the virtual screen.
    pub bounds: PhysRect,
    /// Device pixels per point.
    pub scale_factor: f64,
}

impl OverlaySpec {
    /// The spec of the `index`th (from 0) display of a grab: the fixture and the `$TS` name displays from 1, and the same
    /// name serves the window that is asked for before the grab and the one drawn after it.
    pub fn numbered(index: usize, bounds: PhysRect, scale_factor: f64) -> Self {
        Self {
            display_id: (index + 1).to_string(),
            bounds,
            scale_factor,
        }
    }
}

/// What a sync of the windows has to do.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct OverlayDiff {
    /// New displays.
    pub create: Vec<OverlaySpec>,
    /// Same display, different bounds or scale (resolution or DPI change).
    pub recreate: Vec<OverlaySpec>,
    /// Displays that vanished.
    pub destroy: Vec<String>,
}

/// One window per display: new displays get one, vanished displays lose theirs, changed bounds or scale recreate it.
pub fn diff_overlays(current: &[OverlaySpec], desired: &[OverlaySpec]) -> OverlayDiff {
    let known = |id: &str| current.iter().find(|c| c.display_id == id);
    OverlayDiff {
        create: desired
            .iter()
            .filter(|d| known(&d.display_id).is_none())
            .cloned()
            .collect(),
        recreate: desired
            .iter()
            .filter(|d| {
                known(&d.display_id).is_some_and(|c| c.bounds != d.bounds || c.scale_factor != d.scale_factor)
            })
            .cloned()
            .collect(),
        destroy: current
            .iter()
            .filter(|c| !desired.iter().any(|d| d.display_id == c.display_id))
            .map(|c| c.display_id.clone())
            .collect(),
    }
}

/// Union of all display bounds: selections may span monitors.
pub fn union_bounds(bounds: &[PhysRect]) -> PhysRect {
    // No displays: an empty rectangle
    let Some(first) = bounds.first() else {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    };
    bounds.iter().skip(1).fold(*first, |all, b| all.union(b))
}

/// The display containing a physical point, else the first (the cursor may sit on a gap between displays).
pub fn display_at(specs: &[OverlaySpec], point: Pt) -> Option<&OverlaySpec> {
    specs
        .iter()
        .find(|s| {
            let b = s.bounds;
            point.x >= b.x && point.x < b.x + b.width && point.y >= b.y && point.y < b.y + b.height
        })
        .or(specs.first())
}

/// The displays that show for a request: all of them, or only the one under the cursor in ActiveMonitor mode.
pub fn displays_to_show(specs: &[OverlaySpec], active_monitor_only: bool, cursor: Pt) -> Vec<OverlaySpec> {
    // Everything shows unless the mode limits it
    if !active_monitor_only {
        return specs.to_vec();
    }
    display_at(specs, cursor).cloned().into_iter().collect()
}

/// Where a display's window sits in points: its physical origin over the primary display's factor, its size over its own.
///
/// The virtual screen is laid out in primary-factor pixels (R5-02), while a window is sized by the display it is on; this is
/// the `$TS` `scaleDipRect` inverted for placement. Returns `(x, y, width, height)`.
pub fn window_rect_points(spec: &OverlaySpec, primary_scale: f64) -> (f64, f64, f64, f64) {
    // A non-positive or non-finite primary scale would divide by zero: use 1
    let primary = if primary_scale.is_finite() && primary_scale > 0.0 {
        primary_scale
    } else {
        1.0
    };
    // The same guard for the display's own scale
    let own = if spec.scale_factor.is_finite() && spec.scale_factor > 0.0 {
        spec.scale_factor
    } else {
        1.0
    };
    (
        spec.bounds.x / primary,
        spec.bounds.y / primary,
        spec.bounds.width / own,
        spec.bounds.height / own,
    )
}

/// A pointer position inside a display's window (in points) as a virtual physical point.
pub fn pointer_to_virtual(spec: &OverlaySpec, local_points: (f64, f64)) -> Pt {
    // The same guard for the display's own scale when mapping the pointer back
    let own = if spec.scale_factor.is_finite() && spec.scale_factor > 0.0 {
        spec.scale_factor
    } else {
        1.0
    };
    Pt {
        x: spec.bounds.x + (local_points.0 * own).round(),
        y: spec.bounds.y + (local_points.1 * own).round(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(id: &str, x: f64, y: f64, w: f64, h: f64, scale: f64) -> OverlaySpec {
        OverlaySpec {
            display_id: id.into(),
            bounds: Rect::new(x, y, w, h),
            scale_factor: scale,
        }
    }

    fn ids(specs: &[OverlaySpec]) -> Vec<&str> {
        specs.iter().map(|s| s.display_id.as_str()).collect()
    }

    fn pair() -> [OverlaySpec; 2] {
        [
            spec("1", 0.0, 0.0, 2560.0, 1440.0, 1.0),
            spec("2", 2560.0, 0.0, 1920.0, 1080.0, 1.0),
        ]
    }

    /// Covers: [F-RGN-01] one window per display; the diff creates, recreates on a bounds or scale change, destroys vanished displays
    #[test]
    fn diff_creates_recreates_and_destroys() {
        let first = pair();
        let all = diff_overlays(&[], &first);
        assert_eq!(ids(&all.create), ["1", "2"]);
        // Same set: nothing to do
        assert_eq!(diff_overlays(&first, &first), OverlayDiff::default());
        // The right display changed resolution and a third appeared while the left vanished
        let next = [
            spec("2", 1920.0, 0.0, 1920.0, 1080.0, 2.0),
            spec("3", 5000.0, 0.0, 100.0, 100.0, 1.0),
        ];
        let diff = diff_overlays(&first, &next);
        assert_eq!(
            (ids(&diff.create), ids(&diff.recreate), diff.destroy.as_slice()),
            (vec!["3"], vec!["2"], ["1".to_owned()].as_slice())
        );
        // A pure scale change recreates too
        let scaled = [first[0].clone(), spec("2", 2560.0, 0.0, 1920.0, 1080.0, 2.0)];
        assert_eq!(ids(&diff_overlays(&first, &scaled).recreate), ["2"]);
    }

    /// Covers: [F-RGN-01] union bounds, the display under a point and ActiveMonitor mode
    #[test]
    fn union_display_at_and_active_monitor() {
        let specs = pair();
        let bounds: Vec<PhysRect> = specs.iter().map(|s| s.bounds).collect();
        assert_eq!(union_bounds(&bounds), Rect::new(0.0, 0.0, 4480.0, 1440.0));
        assert_eq!(union_bounds(&[]), Rect::new(0.0, 0.0, 0.0, 0.0));
        // Points inside either display, and one in a gap falls back to the first
        let at = |x: f64, y: f64| display_at(&specs, Pt { x, y }).map(|s| s.display_id.clone());
        assert_eq!(
            (at(100.0, 100.0), at(3000.0, 100.0), at(-50.0, -50.0)),
            (Some("1".into()), Some("2".into()), Some("1".into()))
        );
        assert_eq!(displays_to_show(&specs, false, Pt { x: 0.0, y: 0.0 }).len(), 2);
        assert_eq!(
            ids(&displays_to_show(&specs, true, Pt { x: 3000.0, y: 5.0 })),
            ["2"]
        );
        assert!(displays_to_show(&[], true, Pt { x: 0.0, y: 0.0 }).is_empty());
    }

    /// Covers: [F-RGN-01] [FS-05-11] mixed DPI: a window is placed by its own factor and a pointer maps back to virtual pixels
    #[test]
    fn mixed_dpi_windows_and_pointer_mapping() {
        // The primary is 1x and a 2x display sits to its right in primary-factor pixels (the two-mixed-dpi fixture)
        let right = spec("2", 400.0, 0.0, 600.0, 400.0, 2.0);
        assert_eq!(window_rect_points(&right, 1.0), (400.0, 0.0, 300.0, 200.0));
        // 10.4 x 20 points inside the window is 400 + 21 physical pixels across (scaled by the display's own factor)
        assert_eq!(pointer_to_virtual(&right, (10.4, 20.0)), Pt { x: 421.0, y: 40.0 });
        // A broken factor counts as 1
        assert_eq!(
            window_rect_points(&spec("x", 10.0, 20.0, 30.0, 40.0, 0.0), f64::NAN),
            (10.0, 20.0, 30.0, 40.0)
        );
    }
}
