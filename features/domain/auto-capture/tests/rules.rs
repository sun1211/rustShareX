//! Pure rules of auto capture: countdown, delays, clamps, region joining and cropping.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::image::RgbaImage;
use sx_contracts::shared::task_list::{TaskList, TaskPhase, TaskRow};
use sx_feature_auto_capture::model::Region;
use sx_feature_auto_capture::rules::{
    accept_region, clamp_repeat, countdown, is_busy, next_delay_ms, run_flags,
};
use sx_feature_auto_capture::shot::{Screen, crop_region, join_frames};
use sx_geometry::Rect;
use sx_platform::capture::CapturedFrame;

fn frame(x: f64, y: f64, w: u32, h: u32, fill: u8) -> CapturedFrame {
    CapturedFrame {
        image: RgbaImage {
            width: w,
            height: h,
            data: Arc::from(vec![fill; (w * h * 4) as usize]),
        },
        bounds: Rect::new(x, y, f64::from(w), f64::from(h)),
        scale_factor: 1.0,
    }
}

/// Covers: [F-AUTO-01]
#[test]
fn repeat_time_is_clamped_and_nan_is_refused() {
    // Below, above and inside the range; then values that are not times.
    assert_eq!(clamp_repeat(0.0), Some(1.0));
    assert_eq!(clamp_repeat(999_999.0), Some(86_400.0));
    assert_eq!(clamp_repeat(2.5), Some(2.5));
    assert_eq!(clamp_repeat(f64::NAN), None);
    assert_eq!(clamp_repeat(f64::INFINITY), None);
}

/// Covers: [F-AUTO-01]
#[test]
fn next_delay_is_the_repeat_time_with_a_floor() {
    // Normal, tiny, negative, NaN and huge repeat times.
    assert_eq!(next_delay_ms(3.0), 3000);
    assert_eq!(next_delay_ms(0.05), 100);
    assert_eq!(next_delay_ms(-4.0), 100);
    assert_eq!(next_delay_ms(f64::NAN), 100);
    assert_eq!(next_delay_ms(1e12), 86_400_000);
}

/// Covers: [F-AUTO-02]
#[test]
fn countdown_rounds_up_and_never_exceeds_a_hundred_percent() {
    let c = countdown(3000, 0);
    assert_eq!((c.seconds_left, c.percent), (3, 0.0));
    let c = countdown(3000, 2100);
    assert_eq!(c.seconds_left, 1);
    assert!((c.percent - 70.0).abs() < 1e-9);
    let c = countdown(3000, 9000);
    assert_eq!((c.seconds_left, c.percent), (0, 100.0));
    // An empty interval counts nothing.
    assert_eq!(countdown(0, 0).percent, 0.0);
}

/// Covers: [F-AUTO-03]
#[test]
fn run_flags_remove_annotation_only() {
    let all = AfterCaptureTasks::ANNOTATE_IMAGE | AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD;
    assert_eq!(
        run_flags(all.bits()),
        AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD.bits()
    );
}

/// Covers: [F-AUTO-02]
#[test]
fn busy_means_a_queued_or_running_task() {
    // Only queued and running tasks count as busy.
    let row = |phase| TaskRow {
        id: TaskId(1),
        name: String::new(),
        phase,
        percent: 0,
    };
    assert!(!is_busy(&TaskList::default()));
    assert!(is_busy(&TaskList {
        rows: vec![row(TaskPhase::Queued)]
    }));
    assert!(is_busy(&TaskList {
        rows: vec![row(TaskPhase::Running)]
    }));
    assert!(!is_busy(&TaskList {
        rows: vec![
            row(TaskPhase::Completed),
            row(TaskPhase::Failed),
            row(TaskPhase::Cancelled)
        ]
    }));
}

/// Covers: [F-AUTO-03]
#[test]
fn regions_need_both_sides_positive() {
    let r = |width, height| Region {
        x: 0,
        y: 0,
        width,
        height,
    };
    assert!(accept_region(r(10, 5)).is_some());
    assert!(accept_region(r(0, 5)).is_none());
    assert!(accept_region(r(10, -1)).is_none());
}

/// Covers: [F-AUTO-03]
#[test]
fn frames_join_with_negative_origin_and_crop_across_the_seam() {
    // Left display at -4..0 (value 1), right display at 0..4 (value 2), each 2 rows high.
    let screen = join_frames(&[frame(-4.0, 0.0, 4, 2, 1), frame(0.0, 0.0, 4, 2, 2)]).unwrap();
    assert_eq!(
        (screen.image.width, screen.image.height, screen.origin_x),
        (8, 2, -4)
    );
    // A region straddling x = 0 holds both values.
    let crop = crop_region(
        &screen,
        Region {
            x: -1,
            y: 0,
            width: 2,
            height: 1,
        },
    )
    .unwrap();
    assert_eq!((crop.width, crop.height), (2, 1));
    assert_eq!(&crop.data[..], &[1, 1, 1, 1, 2, 2, 2, 2]);
}

/// Covers: [F-AUTO-03]
#[test]
fn crop_is_clamped_to_the_screen_and_empty_outside() {
    // Partly outside is clamped; fully outside is empty.
    let screen: Screen = join_frames(&[frame(0.0, 0.0, 4, 4, 9)]).unwrap();
    let crop = crop_region(
        &screen,
        Region {
            x: 2,
            y: 2,
            width: 100,
            height: 100,
        },
    )
    .unwrap();
    assert_eq!((crop.width, crop.height), (2, 2));
    assert!(
        crop_region(
            &screen,
            Region {
                x: 10,
                y: 10,
                width: 5,
                height: 5
            }
        )
        .is_none()
    );
    assert!(
        crop_region(
            &screen,
            Region {
                x: -5,
                y: 0,
                width: 5,
                height: 5
            }
        )
        .is_none()
    );
}

/// Covers: [F-AUTO-03]
#[test]
fn joining_refuses_no_frames_and_a_wrong_buffer() {
    assert!(join_frames(&[]).is_none());
    let mut bad = frame(0.0, 0.0, 2, 2, 1);
    bad.image.data = Arc::from(vec![0u8; 3]);
    assert!(join_frames(&[bad]).is_none());
}
