//! A finished task shows its toast and plays its sound (notifications feature, fed by tasks).

use crate::common::{app_on, platform, shots, solid};
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_feature_notifications::NotificationsState;

/// Covers: [FS-16-04]
#[test]
fn a_completed_task_shows_its_toast_with_the_saved_file() {
    let (p, _fakes) = platform();
    let mut settings = shots(F::SAVE_IMAGE_TO_FILE);
    settings.show_toast = true;
    let mut app = app_on(p, settings);
    app.capture(1, solid(8, 8));
    let state = app.k.view().get::<NotificationsState>().unwrap().clone();
    // One toast was shown for the task, and it names the saved file
    assert_eq!(state.shown, 1, "{state:?}");
    let toast = state.current.expect("a toast is on screen");
    assert_eq!(toast.title, "Task completed");
    assert_eq!(toast.file_path.as_deref(), Some("/shots/shot.png"));
}

/// Covers: [FS-16-06]
#[test]
fn the_completion_sound_plays_when_asked() {
    let (p, fakes) = platform();
    let mut settings = shots(F::SAVE_IMAGE_TO_FILE);
    settings.play_sound = true;
    let mut app = app_on(p, settings);
    app.capture(1, solid(8, 8));
    // The sound log of the fake holds the completion sound
    assert!(!fakes.sound.played().is_empty(), "no sound was played");
}
