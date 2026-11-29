//! The screen colour picker service. Ported from `$TS packages/core/test/services/color-picker-services.test.ts`
//! (the screen colour picker half).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use sx_color::Rgba;
use sx_feature_tools_screen::screen_picker::{
    FrozenShot, PickMode, PickOutcome, PickerEnv, ScreenColorPickerService, ScreenFreezer, ScreenPick,
    ScreenPickerOptions,
};

/// A 4 x 2 picture: the first pixel is orange (255, 128, 0), the rest white.
fn picture() -> Arc<Vec<u8>> {
    // White everywhere, then the first pixel is set to orange
    let mut data = vec![255u8; 4 * 2 * 4];
    data[1] = 128;
    data[2] = 0;
    Arc::new(data)
}

fn shot(display: &str, scale: f64, origin: (i32, i32)) -> FrozenShot {
    FrozenShot {
        width: 4,
        height: 2,
        rgba: picture(),
        scale_factor: scale,
        display: display.to_owned(),
        origin,
    }
}

struct Freezer(Vec<FrozenShot>);

impl ScreenFreezer for Freezer {
    fn capture(&self) -> Vec<FrozenShot> {
        self.0.clone()
    }
}

#[derive(Default)]
struct Env {
    options: Mutex<Option<ScreenPickerOptions>>,
    copied: Mutex<Vec<String>>,
    toasts: Mutex<Vec<String>>,
}

impl PickerEnv for Env {
    fn options(&self) -> ScreenPickerOptions {
        self.options.lock().unwrap().clone().unwrap()
    }

    fn copy_text(&self, text: &str) {
        self.copied.lock().unwrap().push(text.to_owned());
    }

    fn notify(&self, text: &str) {
        self.toasts.lock().unwrap().push(text.to_owned());
    }
}

fn options(format: &str, info: &str, magnifier: bool) -> ScreenPickerOptions {
    ScreenPickerOptions {
        format: format.to_owned(),
        format_ctrl: "$r255, $g255, $b255".to_owned(),
        info_text: info.to_owned(),
        show_magnifier: magnifier,
    }
}

fn setup(shots: Vec<FrozenShot>, o: ScreenPickerOptions) -> (ScreenColorPickerService, Arc<Env>) {
    let env = Arc::new(Env::default());
    *env.options.lock().unwrap() = Some(o);
    (
        ScreenColorPickerService::new(Arc::new(Freezer(shots)), env.clone()),
        env,
    )
}

const ORANGE: Rgba = Rgba {
    r: 255,
    g: 128,
    b: 0,
    a: 255,
};

/// Covers: [F-T-04][FS-15-07][S-CAP-02]
#[test]
fn begin_freezes_the_screen_and_exposes_the_frame_a_failed_capture_reports_false() {
    // Scenario: ok with and without the magnifier, then no capture
    let (t, _) = setup(vec![shot("", 2.0, (0, 0))], options("$HEX", "#$HEX @$x,$y", true));
    assert!(t.frame(None).is_none());
    assert!(t.begin(PickMode::Copy));
    let frame = t.frame(None).unwrap();
    assert_eq!(
        (
            frame.width,
            frame.height,
            frame.scale_factor,
            frame.show_magnifier
        ),
        (4, 2, 2.0, true)
    );
    let (off, _) = setup(vec![shot("", 1.0, (0, 0))], options("$HEX", "", false));
    assert!(off.begin(PickMode::Copy));
    assert!(!off.frame(None).unwrap().show_magnifier);
    assert!(!setup(vec![], options("$HEX", "", true)).0.begin(PickMode::Copy));
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02]
#[test]
fn sampling_gives_the_colour_and_the_info_text_under_the_pointer_nothing_outside_the_picture() {
    // Scenario: inside and outside
    let (t, _) = setup(vec![shot("", 2.0, (0, 0))], options("$HEX", "#$HEX @$x,$y", true));
    assert!(t.sample(0, 0, None).is_none());
    t.begin(PickMode::Copy);
    let s = t.sample(0, 0, None).unwrap();
    assert_eq!((s.color, s.info_text.as_str()), (ORANGE, "#FF8000 @0,0"));
    assert_eq!(t.sample(3, 1, None).unwrap().info_text, "#FFFFFF @3,1");
    assert!(t.sample(4, 0, None).is_none());
    assert!(t.sample(0, -1, None).is_none());
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02]
#[test]
fn a_click_copies_format_ctrl_click_copies_format_ctrl_tells_the_user_and_settles_the_result() {
    // Scenario: plain click then Ctrl click in two picks
    let (t, env) = setup(vec![shot("", 2.0, (0, 0))], options("$HEX", "", true));
    t.begin(PickMode::Copy);
    assert_eq!(t.outcome(), PickOutcome::Pending);
    let pick = t.finish(0, 0, false, None).unwrap();
    assert_eq!(
        pick,
        ScreenPick {
            color: ORANGE,
            x: 0,
            y: 0,
            ctrl: false
        }
    );
    assert_eq!(t.outcome(), PickOutcome::Picked(pick));
    t.begin(PickMode::Copy);
    t.finish(0, 0, true, None);
    assert_eq!(
        *env.copied.lock().unwrap(),
        vec!["FF8000".to_owned(), "255, 128, 0".to_owned()]
    );
    assert_eq!(
        *env.toasts.lock().unwrap(),
        vec![
            "Copied to clipboard: FF8000".to_owned(),
            "Copied to clipboard: 255, 128, 0".to_owned()
        ]
    );
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02]
#[test]
fn return_mode_only_reports_a_click_outside_picks_nothing_cancel_settles_with_nothing() {
    // Scenario: eyedropper, outside click, cancel
    let (t, env) = setup(vec![shot("", 2.0, (0, 0))], options("$HEX", "", true));
    t.begin(PickMode::Return);
    assert!(t.finish(9, 9, false, None).is_none());
    assert_eq!(t.outcome(), PickOutcome::Pending);
    t.finish(1, 0, false, None);
    assert!(env.copied.lock().unwrap().is_empty());
    t.begin(PickMode::Return);
    t.cancel();
    assert_eq!(t.outcome(), PickOutcome::Cancelled);
    // A cancel after the pick ended keeps the pick
    t.begin(PickMode::Return);
    t.finish(0, 0, false, None);
    t.cancel();
    assert!(matches!(t.outcome(), PickOutcome::Picked(_)));
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02]
#[test]
fn every_display_is_frozen_and_picks_are_in_virtual_screen_pixels_of_their_display() {
    // Scenario: a Retina display (scale 2) at 0,0 and a scale-1 display whose origin is 2560,0
    let (t, env) = setup(
        vec![shot("retina", 2.0, (0, 0)), shot("external", 1.0, (2560, 0))],
        options("$HEX $x,$y", "@$x,$y", false),
    );
    assert!(t.begin(PickMode::Copy));
    assert_eq!(t.displays(), vec!["retina".to_owned(), "external".to_owned()]);
    assert_eq!(t.frame(None).unwrap().scale_factor, 2.0);
    assert_eq!(t.frame(Some("external")).unwrap().scale_factor, 1.0);
    assert_eq!(t.sample(1, 1, Some("external")).unwrap().info_text, "@2561,1");
    assert_eq!(t.sample(1, 1, None).unwrap().info_text, "@1,1");
    let pick = t.finish(0, 0, false, Some("external")).unwrap();
    assert_eq!(
        pick,
        ScreenPick {
            color: ORANGE,
            x: 2560,
            y: 0,
            ctrl: false
        }
    );
    assert_eq!(*env.copied.lock().unwrap(), vec!["FF8000 2560,0".to_owned()]);
}
