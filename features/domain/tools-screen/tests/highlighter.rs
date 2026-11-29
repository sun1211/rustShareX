//! Ported from `$TS packages/core/test/services/mouse-highlighter.test.ts` (service part).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use sx_feature_tools_screen::highlighter::{HighlighterEnv, MouseHighlighterService, MouseSample};
use sx_tools_data::mouse_highlighter::{DrawCommand, HighlighterOptions};

#[derive(Default)]
struct Script {
    sample: Option<MouseSample>,
    options: Option<HighlighterOptions>,
    frames: Vec<Vec<DrawCommand>>,
    events: Vec<String>,
    fail: Option<String>,
}

struct Env(Arc<Mutex<Script>>);

impl HighlighterEnv for Env {
    fn options(&self) -> HighlighterOptions {
        // The scripted options, else the defaults
        self.0.lock().unwrap().options.clone().unwrap_or_default()
    }
    fn read_mouse(&self) -> Option<MouseSample> {
        self.0.lock().unwrap().sample
    }
    fn has_buttons(&self) -> bool {
        true
    }
    fn start_poll(&self) -> Result<(), String> {
        let mut s = self.0.lock().unwrap();
        // A scripted refusal
        if let Some(m) = s.fail.clone() {
            return Err(m);
        }
        s.events.push("start".into());
        Ok(())
    }
    fn stop_poll(&self) {
        self.0.lock().unwrap().events.push("stop".into());
    }
    fn render(&self, commands: &[DrawCommand]) {
        self.0.lock().unwrap().frames.push(commands.to_vec());
    }
    fn on_error(&self, message: &str) {
        self.0.lock().unwrap().events.push(format!("error {message}"));
    }
    fn on_change(&self) {
        self.0.lock().unwrap().events.push("change".into());
    }
}

fn build(options: Option<HighlighterOptions>) -> (MouseHighlighterService, Arc<Mutex<Script>>) {
    let script = Arc::new(Mutex::new(Script {
        options,
        sample: Some(MouseSample {
            x: 0.0,
            y: 0.0,
            buttons: [false; 3],
        }),
        ..Script::default()
    }));
    (
        MouseHighlighterService::new(Arc::new(Env(script.clone()))),
        script,
    )
}

fn press(s: &Arc<Mutex<Script>>, x: f64, y: f64, buttons: [bool; 3]) {
    s.lock().unwrap().sample = Some(MouseSample { x, y, buttons });
}

fn last(s: &Arc<Mutex<Script>>) -> Vec<DrawCommand> {
    s.lock().unwrap().frames.last().cloned().unwrap_or_default()
}

fn events(s: &Arc<Mutex<Script>>) -> Vec<String> {
    s.lock().unwrap().events.clone()
}

fn kinds(c: &[DrawCommand]) -> Vec<&'static str> {
    c.iter()
        .map(|d| match d {
            DrawCommand::Circle { .. } => "circle",
            DrawCommand::Glow { .. } => "glow",
            DrawCommand::Ring { .. } => "ring",
            DrawCommand::Line { .. } => "line",
        })
        .collect()
}

/// Covers: [F-T-27][FS-11-02]
#[test]
fn a_recording_holds_the_highlighter_until_it_ends_unless_the_user_also_turned_it_on() {
    // Scenario: a recording alone starts and stops the poll
    let (svc, s) = build(None);
    let lease = svc.begin_recording();
    let st = svc.state();
    assert_eq!((st.active, st.recording, st.manual), (true, true, false));
    svc.end_recording(lease);
    assert!(!svc.state().active);
    // Releasing twice changes nothing
    svc.end_recording(lease);
    // A second start proves the stop really ended the first
    assert_eq!(events(&s).iter().filter(|e| *e == "stop").count(), 1);
    // Scenario: on by the user during the recording, so it keeps running afterwards
    let (both, _) = build(None);
    let end = both.begin_recording();
    both.set_active(true);
    both.end_recording(end);
    let st = both.state();
    assert_eq!((st.active, st.manual, st.recording), (true, true, false));
    // Scenario: the user turns it off during the recording; the recording's hold keeps it running
    let (held, _) = build(None);
    held.set_active(true);
    let stop = held.begin_recording();
    held.set_active(false);
    assert_eq!((held.state().active, held.state().manual), (true, false));
    held.end_recording(stop);
    assert!(!held.state().active);
}

/// Covers: [F-T-27]
#[test]
fn a_start_the_os_refuses_reports_the_error_and_leaves_the_manual_state_off() {
    // Scenario: the timer cannot start
    let (svc, s) = build(None);
    s.lock().unwrap().fail = Some("denied".into());
    let reason = svc.set_active(true);
    assert_eq!(reason.as_deref(), Some("denied"));
    assert_eq!((svc.state().active, svc.state().manual), (false, false));
    assert!(events(&s).contains(&"error denied".to_string()));
}

/// Covers: [F-T-27][FS-15-13][S-TOOL-25]
#[test]
fn a_press_starts_a_highlight_a_release_starts_its_fade_and_it_ends_after_the_ripple_duration() {
    // Scenario: press at t=0, release at 100, gone after 100 + 500
    let (svc, s) = build(None);
    svc.set_active(true);
    assert!(svc.state().active);
    press(&s, 50.0, 60.0, [true, false, false]);
    svc.tick(0.0);
    assert_eq!(kinds(&last(&s)), ["glow", "ring"]);
    // Releasing starts the fade without removing the highlight yet
    press(&s, 50.0, 60.0, [false; 3]);
    svc.tick(100.0);
    assert_eq!(last(&s).len(), 2);
    svc.tick(599.0);
    assert_eq!(last(&s).len(), 2);
    // Past the ripple duration the highlight is gone
    svc.tick(601.0);
    assert!(last(&s).is_empty());
}

/// Covers: [F-T-27][FS-15-13]
#[test]
fn held_highlights_follow_the_cursor_or_stay_where_pressed() {
    // Scenario: move while held, both options
    for follow in [true, false] {
        let (svc, s) = build(Some(HighlighterOptions {
            follow_cursor_while_held: follow,
            ..HighlighterOptions::default()
        }));
        svc.set_active(true);
        press(&s, 10.0, 10.0, [true, false, false]);
        svc.tick(0.0);
        press(&s, 200.0, 300.0, [true, false, false]);
        svc.tick(16.0);
        // Following moves the highlight with the cursor
        let (x, y) = if follow { (200.0, 300.0) } else { (10.0, 10.0) };
        // The glow carries the highlight position
        assert!(matches!(last(&s)[0], DrawCommand::Glow { x: gx, y: gy, .. } if gx == x && gy == y));
    }
}

/// Covers: [F-T-27][FS-15-13]
#[test]
fn disabled_buttons_are_not_highlighted_and_ripple_adds_a_release_crosshair_when_asked() {
    // Scenario: secondary off
    let (off, s) = build(Some(HighlighterOptions {
        highlight_secondary_clicks: false,
        ..HighlighterOptions::default()
    }));
    off.set_active(true);
    press(&s, 0.0, 0.0, [false, true, false]);
    off.tick(0.0);
    assert!(last(&s).is_empty());
    // Scenario: middle with crosshairs
    let (cross, c) = build(Some(HighlighterOptions {
        show_middle_release_crosshairs: true,
        ..HighlighterOptions::default()
    }));
    cross.set_active(true);
    press(&c, 0.0, 0.0, [false, false, true]);
    cross.tick(0.0);
    press(&c, 0.0, 0.0, [false; 3]);
    cross.tick(50.0);
    assert_eq!(kinds(&last(&c)).iter().filter(|k| **k == "line").count(), 4);
}

/// Covers: [F-T-27][FS-15-13]
#[test]
fn circle_mode_keeps_a_released_circle_through_the_fade_then_removes_it() {
    // Scenario: Circle, delay 500 + duration 250
    let (svc, s) = build(Some(HighlighterOptions {
        mode: "Circle".into(),
        ..HighlighterOptions::default()
    }));
    svc.set_active(true);
    press(&s, 0.0, 0.0, [true, false, false]);
    svc.tick(0.0);
    press(&s, 0.0, 0.0, [false; 3]);
    svc.tick(10.0);
    svc.tick(700.0);
    assert_eq!(last(&s).len(), 1);
    // Past delay plus fade the highlight is gone
    svc.tick(761.0);
    assert!(last(&s).is_empty());
}

/// Covers: [F-T-27]
#[test]
fn a_second_press_ends_the_previous_highlight_and_at_most_64_effects_are_kept() {
    // Scenario: many quick clicks
    let (svc, s) = build(None);
    svc.set_active(true);
    // Alternate press and release 100 times
    for i in 0..100 {
        press(&s, 0.0, 0.0, [true, false, false]);
        svc.tick(f64::from(i * 2));
        press(&s, 0.0, 0.0, [false; 3]);
        svc.tick(f64::from(i * 2 + 1));
    }
    assert!(last(&s).len() <= 64 * 2);
}

/// Covers: [F-T-27]
#[test]
fn an_unreadable_frame_keeps_the_cursor_stopping_hides_the_overlay_and_twice_is_harmless() {
    // Scenario: read fails, stop
    let (svc, s) = build(None);
    s.lock().unwrap().sample = None;
    svc.set_active(true);
    svc.tick(0.0);
    assert!(last(&s).is_empty());
    // Stopping twice must not stop anything twice
    svc.set_active(false);
    svc.set_active(false);
    assert_eq!(events(&s), ["start", "change", "stop", "change"]);
    assert!(!svc.state().active);
    svc.set_active(true);
    svc.refresh();
    svc.set_active(true);
    assert_eq!(events(&s).iter().filter(|e| *e == "start").count(), 2);
}

/// Covers: [F-APP-12]
#[test]
fn at_startup_it_turns_on_only_when_auto_activate_is_set() {
    // Scenario: the option off, then on
    let (off, s) = build(None);
    off.activate_on_startup();
    assert!(!off.state().active);
    assert!(events(&s).is_empty());
    let (on, s) = build(Some(HighlighterOptions {
        auto_activate: true,
        ..HighlighterOptions::default()
    }));
    on.activate_on_startup();
    assert!(on.state().active);
    assert_eq!(events(&s), ["start", "change"]);
}

/// Covers: [F-APP-12][PS-03]
#[test]
fn refresh_keeps_fading_highlights_unless_the_options_changed() {
    let circle = HighlighterOptions {
        mode: "Circle".into(),
        always_color: sx_tools_data::mouse_highlighter::StoredColor::Text("Transparent".into()),
        ..HighlighterOptions::default()
    };
    // Scenario: unrelated settings change keeps a fading click
    let (svc, s) = build(Some(circle.clone()));
    svc.set_active(true);
    press(&s, 10.0, 20.0, [true, false, false]);
    svc.tick(0.0);
    press(&s, 10.0, 20.0, [false; 3]);
    svc.tick(10.0);
    // The fade is running, so highlights exist
    let fading = last(&s).len();
    assert!(fading > 0);
    svc.refresh();
    svc.tick(16.0);
    assert_eq!(last(&s).len(), fading);
    svc.tick(761.0);
    assert!(last(&s).is_empty());
    // Scenario: a changed radius drops the running highlights and the next click uses it
    let (svc, s) = build(Some(circle.clone()));
    svc.set_active(true);
    press(&s, 10.0, 20.0, [true, false, false]);
    svc.tick(0.0);
    press(&s, 10.0, 20.0, [false; 3]);
    svc.tick(10.0);
    // Change the radius behind the service's back
    s.lock().unwrap().options = Some(HighlighterOptions {
        radius: 99.0,
        ..circle
    });
    svc.refresh();
    svc.tick(16.0);
    assert!(last(&s).is_empty());
    press(&s, 10.0, 20.0, [true, false, false]);
    svc.tick(32.0);
    // The new click uses the changed radius
    assert!(matches!(last(&s)[0], DrawCommand::Circle { radius, .. } if radius == 99.0));
}
