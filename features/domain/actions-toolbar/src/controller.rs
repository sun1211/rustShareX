//! The actions toolbar window controller (port of `$TS` `main/actions-toolbar.ts`, S-SHELL-09).

/// Height of the strip in points: the 46 px pill (a 36 px button, 4 px of padding, the border) and 4 px of window around it.
pub const TOOLBAR_HEIGHT: f64 = 54.0;

/// The job name of a separator entry.
const SEPARATOR: &str = "None";

/// The settings the strip reads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolbarState {
    /// The job names shown as buttons.
    pub list: Vec<String>,
    /// A locked strip keeps its position after a drag.
    pub lock_position: bool,
    /// The strip stays above other windows.
    pub stay_top_most: bool,
    /// The strip opens at startup.
    pub run_at_startup: bool,
}

/// How a strip window is opened.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenSpec {
    /// Saved position, when still on a display.
    pub at: Option<(f64, f64)>,
    /// Width in points.
    pub width: f64,
    /// Height in points.
    pub height: f64,
    /// Always on top.
    pub always_on_top: bool,
}

/// The window system, settings and event sink the controller works against.
pub trait ToolbarHost {
    /// The current settings.
    fn state(&self) -> ToolbarState;
    /// The saved position, if any.
    fn saved_position(&self) -> Option<(f64, f64)>;
    /// Whether a point lies on a display.
    fn is_on_screen(&self, x: f64, y: f64) -> bool;
    /// Opens the strip and returns the id of the new window.
    fn open_window(&mut self, spec: &OpenSpec) -> u64;
    /// The id of the open strip, `None` when closed.
    fn open_id(&self) -> Option<u64>;
    /// Closes the strip.
    fn close_window(&mut self);
    /// Sets the always-on-top flag of the strip.
    fn set_always_on_top(&mut self, on: bool);
    /// Resizes the content of the strip.
    fn set_content_size(&mut self, w: f64, h: f64);
    /// Tells the strip renderer that its state changed.
    fn emit_changed(&mut self, state: &ToolbarState);
    /// Stores a dragged position and schedules the save.
    fn save_position(&mut self, x: f64, y: f64);
}

/// The width of the strip: the handle part and one button (or separator) per entry. The old picture `s-shell-09` is 205 wide for a region, a
/// screen and a separator (`121 + 36 + 36 + 12`, the `$TS` formula with the handle part measured from the picture): the pill it holds is 2 px
/// wider than that window, so the window cuts its right border, as the old window does.
pub fn toolbar_width(list: &[String]) -> f64 {
    121.0
        + list
            .iter()
            .map(|job| if job == SEPARATOR { 12.0 } else { 36.0 }) // a separator is narrower than a button
            .sum::<f64>()
}

/// A saved position that is still on a display.
pub fn saved_position(
    pos: Option<(f64, f64)>,
    is_on_screen: impl Fn(f64, f64) -> bool,
) -> Option<(f64, f64)> {
    // A missing or vanished position lets the window manager place the strip
    pos.filter(|(x, y)| is_on_screen(*x, *y))
}

/// The strip controller.
pub struct ActionsToolbar<H: ToolbarHost> {
    host: H,
    last_emitted: Option<ToolbarState>,
}

impl<H: ToolbarHost> ActionsToolbar<H> {
    /// A controller over `host`.
    pub fn new(host: H) -> Self {
        Self {
            host,
            last_emitted: None,
        }
    }

    /// The host (tests read the recorded calls from it).
    pub fn host(&self) -> &H {
        &self.host
    }

    /// The host, mutable.
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Opens the strip where it was left.
    pub fn open(&mut self) -> u64 {
        // A new window may differ from what an earlier refresh told the old one: the next refresh applies
        self.last_emitted = None;
        let s = self.host.state();
        let at = saved_position(self.host.saved_position(), |x, y| self.host.is_on_screen(x, y));
        let spec = OpenSpec {
            at,
            width: toolbar_width(&s.list),
            height: TOOLBAR_HEIGHT,
            always_on_top: s.stay_top_most,
        };
        self.host.open_window(&spec)
    }

    /// The user dragged the strip to `(x, y)`.
    pub fn moved(&mut self, x: f64, y: f64) {
        // A locked strip keeps its position
        if self.host.state().lock_position {
            return;
        }
        self.host.save_position(x, y);
    }

    /// Applies a changed list or flag to the open strip.
    pub fn refresh(&mut self) {
        // Nothing to refresh when the strip is closed
        if self.host.open_id().is_none() {
            return;
        }
        let s = self.host.state();
        // Every finished task changes some setting: only a change the strip shows touches the window
        if self.last_emitted.as_ref() == Some(&s) {
            return;
        }
        self.host.set_always_on_top(s.stay_top_most);
        self.host.set_content_size(toolbar_width(&s.list), TOOLBAR_HEIGHT);
        self.host.emit_changed(&s);
        self.last_emitted = Some(s);
    }

    /// The `ToggleActionsToolbar` job.
    pub fn toggle(&mut self) {
        // An open strip closes, a closed one opens
        if self.host.open_id().is_none() {
            self.open();
        } else {
            self.host.close_window();
        }
    }

    /// Closes the strip.
    pub fn close(&mut self) {
        self.host.close_window();
    }

    /// Opens the strip at startup when the setting is on.
    pub fn open_at_startup(&mut self) {
        // Only the run-at-startup setting opens it
        if self.host.state().run_at_startup {
            self.open();
        }
    }

    /// Runs a button's job with "stay on top" lifted so the capture or dialog is not covered.
    pub fn run_job<R>(&mut self, execute: impl FnOnce(&mut Self) -> R) -> R {
        // Only a strip that is on top needs lifting
        let lift = if self.host.state().stay_top_most {
            self.host.open_id()
        } else {
            None
        };
        // a lifted lock is restored after the job
        if lift.is_some() {
            self.host.set_always_on_top(false);
        }
        let out = execute(self);
        // Restored from the live setting, and only when the same strip is still open
        if lift.is_some() && self.host.open_id() == lift {
            let on = self.host.state().stay_top_most;
            self.host.set_always_on_top(on);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that records every call as a string.
    #[derive(Default)]
    struct Fake {
        state: ToolbarState,
        position: Option<(f64, f64)>,
        calls: Vec<String>,
        specs: Vec<OpenSpec>,
        open: Option<u64>,
        next: u64,
    }

    impl ToolbarHost for Fake {
        fn state(&self) -> ToolbarState {
            self.state.clone()
        }
        fn saved_position(&self) -> Option<(f64, f64)> {
            self.position
        }
        fn is_on_screen(&self, x: f64, _y: f64) -> bool {
            x < 5000.0
        }
        fn open_window(&mut self, spec: &OpenSpec) -> u64 {
            self.specs.push(spec.clone());
            self.next += 1;
            self.open = Some(self.next);
            self.next
        }
        fn open_id(&self) -> Option<u64> {
            self.open
        }
        fn close_window(&mut self) {
            self.calls.push("close".into());
            self.open = None;
        }
        fn set_always_on_top(&mut self, on: bool) {
            self.calls.push(format!("topmost {on}"));
        }
        fn set_content_size(&mut self, w: f64, h: f64) {
            self.calls.push(format!("size {w}x{h}"));
        }
        fn emit_changed(&mut self, _state: &ToolbarState) {
            self.calls.push("emit changed".into());
        }
        fn save_position(&mut self, x: f64, y: f64) {
            self.position = Some((x, y));
            self.calls.push("save application".into());
        }
    }

    fn toolbar(list: &[&str], top: bool) -> ActionsToolbar<Fake> {
        let state = ToolbarState {
            list: list.iter().map(|s| s.to_string()).collect(),
            stay_top_most: top,
            ..Default::default()
        };
        ActionsToolbar::new(Fake {
            state,
            ..Default::default()
        })
    }

    fn set_list(t: &mut ActionsToolbar<Fake>, list: &[&str]) {
        t.host_mut().state.list = list.iter().map(|s| s.to_string()).collect();
    }

    /// Covers: [F-UI-15] [FS-19-05] [S-SHELL-09]
    #[test]
    fn opens_where_it_was_left_sized_by_its_entries() {
        let mut t = toolbar(&["RectangleRegion", "None", "FileUpload"], true);
        t.host_mut().position = Some((40.0, 50.0));
        t.open();
        let spec = &t.host().specs[0];
        assert_eq!(
            (spec.at, spec.width, spec.height, spec.always_on_top),
            (Some((40.0, 50.0)), 205.0, 54.0, true)
        );
        // A vanished monitor or nothing saved lets the window manager place it
        assert_eq!(saved_position(Some((9000.0, 0.0)), |x, _| x < 5000.0), None);
        assert_eq!(saved_position(None, |_, _| true), None);
        assert_eq!(toolbar_width(&[]), 121.0);
    }

    /// Covers: [F-UI-15] [FS-19-05]
    #[test]
    fn a_drag_saves_the_position_unless_locked() {
        let mut t = toolbar(&[], false);
        t.open();
        t.moved(300.0, 200.0);
        assert_eq!(
            (t.host().position, t.host().calls.clone()),
            (Some((300.0, 200.0)), vec!["save application".to_string()])
        );
        // Locked: a later drag changes nothing
        t.host_mut().state.lock_position = true;
        t.moved(10.0, 10.0);
        assert_eq!(t.host().position, Some((300.0, 200.0)));
    }

    /// Covers: [F-APP-13] [PS-03]
    #[test]
    fn a_refresh_with_nothing_new_touches_nothing() {
        let mut t = toolbar(&["RectangleRegion"], false);
        t.toggle();
        t.refresh();
        assert_eq!(t.host().calls, ["topmost false", "size 157x54", "emit changed"]);
        // An identical state causes refreshes that do nothing
        t.refresh();
        assert_eq!(t.host().calls.len(), 3);
        // A longer list is applied once
        set_list(&mut t, &["RectangleRegion", "FileUpload"]);
        t.refresh();
        t.refresh();
        assert_eq!(
            t.host().calls[3..],
            ["topmost false", "size 193x54", "emit changed"]
        );
        // Stay on top changes: applied
        t.host_mut().state.stay_top_most = true;
        t.refresh();
        assert_eq!(
            t.host().calls[6..],
            ["topmost true", "size 193x54", "emit changed"]
        );
        // Closed, changed, reopened and changed back: the new window is refreshed
        t.toggle();
        set_list(&mut t, &["RectangleRegion", "FileUpload", "ScreenRecorder"]);
        t.toggle();
        set_list(&mut t, &["RectangleRegion", "FileUpload"]);
        let before = t.host().calls.len();
        t.refresh();
        assert_eq!(t.host().calls.len(), before + 3);
    }

    /// Covers: [F-APP-13]
    #[test]
    fn refresh_toggle_and_run_at_startup() {
        let mut t = toolbar(&["RectangleRegion"], false);
        // Closed: nothing happens
        t.refresh();
        assert!(t.host().calls.is_empty());
        t.toggle();
        t.refresh();
        assert_eq!(t.host().calls, ["topmost false", "size 157x54", "emit changed"]);
        t.toggle();
        assert_eq!(t.host().calls.last().map(String::as_str), Some("close"));
        // Startup opens only when set
        t.open_at_startup();
        assert_eq!(t.host().specs.len(), 1);
        t.host_mut().state.run_at_startup = true;
        t.open_at_startup();
        assert_eq!(t.host().specs.len(), 2);
    }

    /// Covers: [FS-19-05] [F-UI-15]
    #[test]
    fn a_job_lifts_stay_on_top_and_restores_it() {
        let mut t = toolbar(&["RectangleRegion"], true);
        t.open();
        let during = t.run_job(|me| me.host().calls.clone());
        assert_eq!(
            (during, t.host().calls.clone()),
            (
                vec!["topmost false".to_string()],
                vec!["topmost false".to_string(), "topmost true".to_string()]
            )
        );
    }

    /// Covers: [FS-19-05]
    #[test]
    fn a_strip_that_is_not_on_top_or_closed_meanwhile_is_left_alone() {
        let mut off = toolbar(&[], false);
        off.open();
        off.run_job(|_| ());
        assert!(off.host().calls.is_empty());
        // The job closes the strip: only the lift happens
        let mut closed = toolbar(&[], true);
        closed.open();
        closed.run_job(|me| me.close());
        assert_eq!(closed.host().calls, ["topmost false", "close"]);
    }
}
