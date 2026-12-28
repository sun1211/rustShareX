//! The overlay takes the keyboard (card I7-03): a window system drops a focus request for a window that is still hidden, so
//! the request has to reach the window after the one that shows it. The renderer below stands in for the frame loop: it runs
//! the content of an immediate viewport and applies that viewport's commands at once, as the loop does, before the commands
//! the root pass queued.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Context, RawInput, ViewportCommand, ViewportId, ViewportIdMap, ViewportInfo};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sx_contracts::image::RgbaImage;
use sx_feature_capture::overlay::hub::OverlayHub;
use sx_feature_capture::overlay::options::RegionCaptureOptions;
use sx_feature_capture::ports::{RegionSelector, SelectMode, SelectRequest};
use sx_feature_capture::ui::overlay::{Look, OverlayWindows, window_name};
use sx_geometry::Rect;
use sx_kernel::i18n::I18n;
use sx_platform::capture::CapturedFrame;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The show and focus commands of one window, in the order the window system gets them.
type Log = Arc<Mutex<Vec<ViewportCommand>>>;

/// What the frame loop knows of a window it made.
fn made() -> ViewportInfo {
    ViewportInfo {
        native_pixels_per_point: Some(1.0),
        ..ViewportInfo::default()
    }
}

/// Keeps the show and focus commands.
fn record(log: &Log, commands: &[ViewportCommand]) {
    let kept = commands
        .iter()
        .filter(|c| matches!(c, ViewportCommand::Focus | ViewportCommand::Visible(true)));
    log.lock().unwrap().extend(kept.cloned());
}

/// Covers: [F-RGN-04] [I7-03] the overlay of a capture from the tray asks for the keyboard after it is shown, and only once.
#[test]
fn the_overlay_asks_for_the_keyboard_after_its_window_is_shown() {
    // 1. A request for one display, waiting for its answer on the flow's thread
    let hub = Arc::new(OverlayHub::new(None));
    let selector = Arc::clone(&hub);
    let flow = thread::spawn(move || {
        let frames = [CapturedFrame {
            image: RgbaImage {
                width: 4,
                height: 4,
                data: vec![7; 64].into(),
            },
            bounds: Rect::new(0.0, 0.0, 4.0, 4.0),
            scale_factor: 1.0,
        }];
        selector.select(&SelectRequest {
            frames: &frames,
            mode: SelectMode::Rectangle,
            allow_annotation: false,
            live: false,
            options: &RegionCaptureOptions::default(),
            last_region: None,
        })
    });
    let end = Instant::now() + Duration::from_secs(5);
    // Poll until the request is published
    while hub.session().is_none() {
        assert!(Instant::now() < end, "no session within 5 s");
        thread::sleep(Duration::from_millis(2));
    }
    let id = ViewportId::from_hash_of(window_name("1").as_str());
    let log: Log = Arc::default();
    // 2. The pretend loop
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    let inner = Arc::clone(&log);
    Context::set_immediate_viewport_renderer(move |ctx, viewport| {
        let (mut content, this) = (viewport.viewport_ui_cb, viewport.ids.this);
        let mut viewports = ViewportIdMap::default();
        viewports.insert(this, made());
        let input = RawInput {
            viewport_id: this,
            viewports,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| content(ui));
        output.textures_delta.clear();
        // The commands of the window's own pass are applied as soon as it ends
        if let Some(own) = output.viewport_output.get(&this) {
            record(&inner, &own.commands);
        }
    });
    let mut windows = OverlayWindows::new(Arc::clone(&hub), Box::new(|_| {}), Box::new(|| {}));
    let look = Look {
        theme: &Theme::new(Mode::Dark, Accent::default_accent()),
        i18n: &I18n::new(),
    };
    // 3. Four root passes: the first makes the window hidden, the later ones draw it
    for pass in 0..4 {
        let mut viewports = ViewportIdMap::default();
        viewports.insert(ViewportId::ROOT, ViewportInfo::default());
        // The window exists from the second pass on
        if pass > 0 {
            viewports.insert(id, made());
        }
        let input = RawInput {
            viewport_id: ViewportId::ROOT,
            viewports,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |_| windows.show(&ctx, &look));
        output.textures_delta.clear();
        // What the root pass queued for the window comes after the window's own commands
        if let Some(of_window) = output.viewport_output.get(&id) {
            record(&log, &of_window.commands);
        }
    }
    hub.cancel();
    flow.join().unwrap();
    // 4. Shown first, then asked for the keyboard, once
    assert_eq!(
        *log.lock().unwrap(),
        [ViewportCommand::Visible(true), ViewportCommand::Focus]
    );
}
