//! Ported from: `$TS packages/core/test/app-menu/{app-menu,main-window,tray-icon}.test.ts` (tray and window behaviour).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::jobs::JobKind;
use sx_menu_model::{
    Bounds, CloseAction, CloseSettings, LeftClick, ProgressTracker, SavedBounds, TrayClicks, TrayIconOptions,
    TraySettings, average_progress, bounds_to_remember, main_window_title, plan_main_window_close,
    render_tray_icon, restored_main_bounds,
};

/// Covers: [F-UI-08][S-SHELL-01]
#[test]
fn the_title_shows_the_average_progress_with_one_decimal() {
    // Ported: "shows the average progress in the title with one decimal"
    assert_eq!(main_window_title(None), "ShareX");
    assert_eq!(main_window_title(Some(42.0)), "ShareX - 42.0%");
    // JS toFixed(1) rounds the exact tie 7.25 up
    assert_eq!(main_window_title(Some(7.25)), "ShareX - 7.3%");
    assert_eq!(main_window_title(Some(0.0)), "ShareX - 0.0%");
}

/// Covers: [F-APP-20][FS-19-11]
#[test]
fn closing_hides_to_the_tray_explains_it_once_and_really_closes_without_a_tray_or_while_exiting() {
    // Ported: "closing hides to the tray, explains it once, and really closes without a tray or while exiting"
    let base = CloseSettings {
        show_tray: true,
        first_time_minimize_to_tray: true,
        exiting: false,
        tray_available: true,
    };
    let plan = plan_main_window_close(&base);
    assert_eq!(
        (plan.action, plan.show_tray_hint, plan.clear_first_time_flag),
        (CloseAction::Hide, true, true)
    );
    let again = plan_main_window_close(&CloseSettings {
        first_time_minimize_to_tray: false,
        ..base
    });
    assert_eq!(
        (again.action, again.show_tray_hint, again.clear_first_time_flag),
        (CloseAction::Hide, false, false)
    );
    // S-NEW-05: no tray host (Linux) -> minimize, the first time with the no-tray hint
    let linux = plan_main_window_close(&CloseSettings {
        tray_available: false,
        ..base
    });
    assert_eq!(
        (linux.action, linux.show_tray_hint, linux.clear_first_time_flag),
        (CloseAction::Minimize, true, true)
    );
    assert_eq!(
        plan_main_window_close(&CloseSettings {
            show_tray: false,
            ..base
        })
        .action,
        CloseAction::Close
    );
    assert_eq!(
        plan_main_window_close(&CloseSettings {
            exiting: true,
            ..base
        })
        .action,
        CloseAction::Close
    );
}

/// Covers: [F-UI-11][FS-19-11]
#[test]
fn restores_only_what_the_user_asked_to_remember_and_ignores_malformed_values() {
    // Ported: "restores only what the user asked to remember and ignores malformed values"
    // 1. Defaults without remembering
    let none = restored_main_bounds(&SavedBounds {
        remember_position: false,
        position: Some((1.0, 2.0)),
        remember_size: false,
        size: Some((1.0, 1.0)),
    });
    assert_eq!(
        (none.x, none.y, none.width, none.height),
        (None, None, 900.0, 720.0)
    );
    // 2. Remembered position and size; width is clamped to the minimum
    let kept = restored_main_bounds(&SavedBounds {
        remember_position: true,
        position: Some((10.0, 20.0)),
        remember_size: true,
        size: Some((500.0, 600.4)),
    });
    assert_eq!(
        (kept.x, kept.y, kept.width, kept.height),
        (Some(10.0), Some(20.0), 760.0, 600.0)
    );
    // 3. A non-finite value falls back to the defaults
    let nan = restored_main_bounds(&SavedBounds {
        remember_position: true,
        position: None,
        remember_size: true,
        size: Some((f64::NAN, 1.0)),
    });
    assert_eq!((nan.x, nan.width, nan.height), (None, 900.0, 720.0));
    // Edge: the height minimum is 200
    let short = restored_main_bounds(&SavedBounds {
        remember_position: false,
        position: None,
        remember_size: true,
        size: Some((1000.0, 50.0)),
    });
    assert_eq!((short.width, short.height), (1000.0, 200.0));
}

/// Covers: [F-UI-11][FS-19-11]
#[test]
fn position_and_size_are_stored_independently() {
    // Ported: "stores position and size independently"
    let bounds = Bounds {
        x: 5.0,
        y: 6.0,
        width: 800.0,
        height: 700.0,
    };
    let position = bounds_to_remember(&bounds, true, false);
    assert_eq!((position.position, position.size), (Some((5.0, 6.0)), None));
    let size = bounds_to_remember(&bounds, false, true);
    assert_eq!((size.position, size.size), (None, Some((800.0, 700.0))));
}

fn settings(left: JobKind, double: JobKind, middle: JobKind) -> TraySettings {
    TraySettings {
        left_click: left,
        left_double_click: double,
        middle_click: middle,
    }
}

/// Covers: [F-UI-13][FS-19-03]
#[test]
fn without_a_double_click_action_the_left_click_acts_at_once() {
    // Ported: "without a double-click action the left click acts at once"
    let s = settings(JobKind::RectangleRegion, JobKind::None, JobKind::OCR);
    let mut clicks = TrayClicks::default();
    assert_eq!(clicks.left(&s, 500), LeftClick::Run(JobKind::RectangleRegion));
    // No timer is pending, so a timer event does nothing
    assert_eq!(clicks.timer_elapsed(), None);
}

/// Covers: [F-UI-13][FS-19-03]
#[test]
fn a_single_click_waits_and_a_second_click_inside_the_interval_runs_the_double_action() {
    // Ported: "with a double-click action a single click waits for the interval, a second click inside it runs the double action"
    let s = settings(JobKind::RectangleRegion, JobKind::OpenMainWindow, JobKind::OCR);
    let mut clicks = TrayClicks::default();
    // 1. Single click: nothing runs yet, a 500 ms timer; after it fires the single action runs
    assert_eq!(clicks.left(&s, 500), LeftClick::Wait { ms: 500 });
    assert_eq!(clicks.timer_elapsed(), Some(JobKind::RectangleRegion));
    // 2. Double click: the second click cancels the timer and runs only the double action
    assert_eq!(clicks.left(&s, 500), LeftClick::Wait { ms: 500 });
    assert_eq!(clicks.left(&s, 500), LeftClick::Run(JobKind::OpenMainWindow));
    assert_eq!(clicks.timer_elapsed(), None);
}

/// Covers: [F-UI-13][FS-19-03]
#[test]
fn the_middle_click_runs_its_action() {
    // Ported: "the middle click runs its action"
    let s = settings(
        JobKind::None,
        JobKind::None,
        JobKind::ClipboardUploadWithContentViewer,
    );
    assert_eq!(
        TrayClicks::default().middle(&s),
        JobKind::ClipboardUploadWithContentViewer
    );
}

/// Covers: [F-UI-14][F-TASK-09][FS-07-06][FS-19-08]
#[test]
fn average_progress_ignores_unknown_values() {
    // Ported: "averages known progress values and ignores unknown ones"
    assert_eq!(average_progress(&[]), None);
    assert_eq!(average_progress(&[None]), None);
    assert_eq!(average_progress(&[Some(10.0), Some(20.0), None]), Some(15));
    assert_eq!(average_progress(&[Some(33.0), Some(34.0)]), Some(34));
}

/// Covers: [F-UI-14][F-TASK-09][FS-07-06][FS-19-08]
#[test]
fn the_tracker_reports_a_change_only_when_the_value_differs() {
    // Ported: "reports a change only when the value differs from the last one"
    let mut tracker = ProgressTracker::default();
    let changes: Vec<bool> = [Some(10), Some(10), Some(11), None, None]
        .into_iter()
        .map(|v| tracker.update(v))
        .collect();
    assert_eq!(changes, [true, false, true, true, false]);
}

fn px(image: &sx_contracts::image::RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * image.width + x) * 4) as usize;
    [
        image.data[at],
        image.data[at + 1],
        image.data[at + 2],
        image.data[at + 3],
    ]
}

fn icon(progress: Option<f64>, white: bool, template: bool) -> sx_contracts::image::RgbaImage {
    render_tray_icon(&TrayIconOptions {
        size: 32,
        progress,
        white,
        template,
    })
}

/// Covers: [F-UI-14]
#[test]
fn the_plain_icon_is_a_blue_disc_with_transparent_corners() {
    // Ported: "plain icon: blue disc, transparent corners; white and template variants change the colour"
    let plain = icon(None, false, false);
    assert_eq!(px(&plain, 16, 16), [9, 170, 255, 255]);
    assert_eq!(px(&plain, 0, 0), [0, 0, 0, 0]);
    assert_eq!(px(&icon(None, true, false), 16, 16), [255, 255, 255, 255]);
    assert_eq!(px(&icon(None, false, true), 16, 16), [0, 0, 0, 255]);
}

/// Covers: [F-UI-14]
#[test]
fn the_ring_fills_clockwise_from_the_top() {
    // Ported: "the ring fills clockwise from the top: 50 % lights the right side, not the left"
    let half = icon(Some(50.0), false, false);
    // Ring colour #1074C1 on the right, dimmed on the left; the centre keeps the body colour
    assert_eq!(px(&half, 30, 16), [16, 116, 193, 255]);
    assert_eq!(px(&half, 1, 16)[3], 90);
    assert_eq!(px(&half, 16, 16), [9, 170, 255, 255]);
}

/// Covers: [F-UI-14]
#[test]
fn zero_dims_the_whole_ring_and_out_of_range_values_are_clamped() {
    // Ported: "0 % dims the whole ring and 100 % lights all of it; out-of-range values are clamped"
    assert_eq!(px(&icon(Some(0.0), false, false), 30, 16)[3], 90);
    assert_eq!(px(&icon(Some(100.0), false, false), 1, 16)[3], 255);
    assert_eq!(px(&icon(Some(250.0), false, false), 1, 16)[3], 255);
    // Edge: the buffer holds exactly width * height * 4 bytes
    assert_eq!(icon(None, false, false).data.len(), 32 * 32 * 4);
}
