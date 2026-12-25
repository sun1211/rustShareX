//! The image viewer closes when it loses the focus (`docs/flow/14-editor-and-image-flows.md` §"Image viewer": "the window **closes when it
//! loses focus**"), also when the event "it got the focus" came in a frame that the viewer did not draw.
//! Covers: [F-VIEW-01] [FS-14-13]
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used)]

use egui_kittest::Harness;
use std::path::Path;
use std::sync::Arc;
use sx_feature_viewer::ui::ViewerWindow;
use sx_feature_viewer::{ViewerHub, ViewerRequest};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{KernelBuilder, ReadView};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The viewer with what it needs around it, and the close requests it sent.
struct Rig {
    window: ViewerWindow,
    view: ReadView,
    theme: Theme,
    i18n: I18n,
    closes: usize,
    /// The first frame of the harness, which has the focus, does not draw the viewer: that is the frame it misses.
    drawn: bool,
}

/// A viewer that shows one picture; the window has the focus when `focused`, and no focus event was delivered.
fn viewer(focused: bool) -> (Harness<'static, Rig>, TestKernel) {
    let fs = MemoryFileSystem::new();
    let picture = sx_raster::RgbaImage::new(2, 2, vec![128; 16]).unwrap();
    let png = sx_codecs::encode_indexed_png(&picture).unwrap();
    fs.write_atomic(Path::new("/p/a.png"), &png, false).unwrap();
    let fs: Arc<dyn FileSystem> = Arc::new(fs);
    let hub = ViewerHub::new();
    hub.open(fs.as_ref(), ViewerRequest::File("/p/a.png".to_owned()))
        .unwrap();
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    let k = TestKernel::with(KernelBuilder::new()).start().unwrap();
    let rig = Rig {
        window: ViewerWindow::new(hub, fs, fake_platform().dialogs),
        view: k.view(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
        closes: 0,
        drawn: false,
    };
    let mut h = Harness::builder().build_ui_state(
        |ui, rig: &mut Rig| {
            // The frame that the viewer misses
            if !rig.drawn {
                return;
            }
            let mut intents = Intents::default();
            rig.theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            rig.window.show(
                ui,
                &mut WindowCx {
                    view: &rig.view,
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    intents: &mut intents,
                },
            );
            rig.closes += intents
                .drain()
                .iter()
                .filter(|intent| matches!(intent, Intent::Run(request) if request.id == "viewer.close"))
                .count();
        },
        rig,
    );
    h.state_mut().drawn = true;
    h.input_mut().focused = focused;
    // `step`, not `run`: without an OS window the title is sent on every frame, so the harness never rests
    h.step();
    (h, k)
}

/// Delivers the loss of the focus as the OS does: the event and the state.
fn blur(h: &mut Harness<'static, Rig>) {
    h.input_mut().focused = false;
    h.input_mut().events.push(egui::Event::WindowFocused(false));
    h.step();
}

/// Covers: [F-VIEW-01][FS-14-13] a viewer with the focus closes when it loses it, whether or not it saw the event that gave it the focus
#[test]
fn a_viewer_that_missed_the_focus_event_still_closes_on_blur() {
    let (mut h, _k) = viewer(true);
    assert_eq!(h.state().closes, 0, "it stays open while it has the focus");
    blur(&mut h);
    assert_eq!(h.state().closes, 1);
}

/// Covers: [F-VIEW-01] a viewer that never had the focus stays open: a loss that comes while it opens is not its own
#[test]
fn a_viewer_that_never_had_the_focus_stays_open() {
    let (mut h, _k) = viewer(false);
    blur(&mut h);
    assert_eq!(h.state().closes, 0);
}
