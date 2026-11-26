//! Skeleton for the RS8 baseline: eframe + tray icon + 2 parked overlay viewports (+ optional skia).
//! Usage: skeleton [visible|hidden]   (main window shown or not at start)
//! Prints marker lines the harness (`measure.py`) waits for.
use eframe::egui::{self, ViewportBuilder, ViewportCommand, ViewportId};
use std::sync::Arc;
use std::time::Instant;

struct App {
    start: Instant,
    frame: u32,
    // Held so the tray icon lives as long as the app.
    _tray: tray_icon::TrayIcon,
}

fn tray_icon_image() -> tray_icon::Icon {
    // 32x32 solid blue square, enough for the tray.
    let rgba: Vec<u8> = (0..32 * 32).flat_map(|_| [30u8, 120, 220, 255]).collect();
    tray_icon::Icon::from_rgba(rgba, 32, 32).unwrap()
}

#[cfg(feature = "skia")]
fn skia_touch() {
    // Create a 4K raster surface and draw once: proves skia is linked and usable.
    let mut s = skia_safe::surfaces::raster_n32_premul((3840, 2160)).unwrap();
    s.canvas().clear(skia_safe::Color::WHITE);
    println!("SKIA_OK {}x{}", s.width(), s.height());
}

fn overlay(ctx: &egui::Context, name: &str) {
    // Parked overlay: created at start, transparent, undecorated, never drawn until shown.
    ctx.show_viewport_deferred(
        ViewportId::from_hash_of(name),
        ViewportBuilder::default()
            .with_title(name)
            .with_transparent(true)
            .with_decorations(false)
            .with_mouse_passthrough(true)
            .with_visible(false)
            .with_inner_size([1920.0, 1080.0]),
        |ui, _class| {
            ui.label("overlay");
        },
    );
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.frame == 0 {
            overlay(&ctx, "overlay-1");
            overlay(&ctx, "overlay-2");
            println!("FIRST_FRAME_MS {:.1}", self.start.elapsed().as_secs_f64() * 1e3);
        } else {
            // Keep the viewports declared every frame, as egui requires.
            overlay(&ctx, "overlay-1");
            overlay(&ctx, "overlay-2");
        }
        ui.label("ShareX skeleton");
        if self.frame == 1 {
            println!("OVERLAYS_DECLARED_MS {:.1}", self.start.elapsed().as_secs_f64() * 1e3);
        }
        self.frame += 1;
        // Reactive repaint: nothing requested, so idle CPU should be ~0.
        let _ = ViewportCommand::Focus;
    }
}

fn main() -> eframe::Result {
    let start = Instant::now();
    let hidden = std::env::args().nth(1).as_deref() == Some("hidden");
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size([480.0, 320.0]).with_visible(!hidden),
        ..Default::default()
    };
    eframe::run_native(
        "rs8",
        opts,
        Box::new(move |cc| {
            // The tray is created inside the event loop, as tray-icon requires on macOS.
            let tray = tray_icon::TrayIconBuilder::new()
                .with_icon(tray_icon_image())
                .with_tooltip("rs8 skeleton")
                .build()
                .expect("tray");
            println!("TRAY_READY_MS {:.1}", start.elapsed().as_secs_f64() * 1e3);
            #[cfg(feature = "skia")]
            skia_touch();
            // Make sure a first frame is drawn even when the main window is hidden.
            cc.egui_ctx.request_repaint();
            let _ = Arc::new(0);
            Ok(Box::new(App { start, frame: 0, _tray: tray }))
        }),
    )
}
