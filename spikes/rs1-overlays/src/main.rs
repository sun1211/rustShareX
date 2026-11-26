//! RS1 spike (R0-10): eframe app with one hidden, transparent, borderless, always-on-top viewport per display.
//! A fake hotkey grabs every display, uploads the pictures as textures and shows the overlays; the program measures
//! the press → first frame latency (inside egui and as seen on screen), pixel exactness, and the Esc path.
//! Usage: rs1_overlays [runs] [out_dir] [--esc]

use eframe::egui::{self, Color32, Pos2, Rect, ViewportCommand, ViewportId};
use rs1_lib::{DisplayInfo, Grab, crop_rect, crop_rgba, displays, grab_cgdisplay};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Marker painted by every overlay so an outside observer can tell the overlay is on screen: an 8x8 point magenta
/// square at (0, 100) in display-local points (below the menu bar and the notch).
const MARKER_Y: f64 = 100.0;
const MARKER: f64 = 8.0;

#[derive(Default)]
struct PerOverlay {
    texture: Option<egui::TextureHandle>,
    frames: u64,
    first_ui: Option<Duration>,
    second_ui: Option<Duration>,
    outer_rect: Option<Rect>,
    ppp: Option<f32>,
    focused: Option<bool>,
}

struct Shared {
    infos: Vec<DisplayInfo>,
    overlays: Mutex<Vec<PerOverlay>>,
    trigger: Mutex<Option<Instant>>,
    active: AtomicBool,
    esc_seen_ns: AtomicU64,
}

fn park() -> bool {
    // Park mode: overlays stay on screen but transparent and click-through; showing = drawing + capturing input.
    std::env::var_os("RS1_PARK").is_some()
}

fn overlay_id(i: usize) -> ViewportId {
    ViewportId::from_hash_of(("rs1-overlay", i))
}

struct App {
    shared: Arc<Shared>,
}

/// Content of one overlay viewport: the grabbed picture 1:1, the marker and the Esc handling.
fn draw_overlay(ui: &mut egui::Ui, shared: &Shared, idx: usize) {
    let now = Instant::now();
    let active = shared.active.load(Ordering::SeqCst);
    let since_trigger = shared.trigger.lock().unwrap().map(|t| now.duration_since(t));
    let mut overlays = shared.overlays.lock().unwrap();
    let ov = &mut overlays[idx];
    if active {
        // Count frames drawn while active; stamp the first two against the trigger time.
        ov.frames += 1;
        if ov.frames == 1 {
            ov.first_ui = since_trigger;
            ov.outer_rect = ui.input(|i| i.viewport().outer_rect);
            ov.ppp = ui.input(|i| i.viewport().native_pixels_per_point);
            ov.focused = ui.input(|i| i.viewport().focused);
        } else if ov.frames == 2 {
            ov.second_ui = since_trigger;
        }
        // Escape is only recorded here; the driver thread hides the overlays.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            shared.esc_seen_ns.store(since_trigger.map_or(1, |d| d.as_nanos() as u64), Ordering::SeqCst);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
        let rect = ui.max_rect();
        if let (true, Some(tex)) = (active, &ov.texture) {
            // Whole texture over the whole viewport, so one texel is one physical pixel.
            ui.painter().image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            let marker = Rect::from_min_size(Pos2::new(rect.min.x, rect.min.y + MARKER_Y as f32), egui::vec2(MARKER as f32, MARKER as f32));
            ui.painter().rect_filled(marker, 0.0, Color32::from_rgb(255, 0, 255));
        }
    });
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent so a transparent overlay never flashes a grey frame.
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Declare one overlay viewport per display on every pass; created hidden, shown on demand.
        for (i, info) in self.shared.infos.iter().enumerate() {
            let shared = self.shared.clone();
            ui.ctx().show_viewport_deferred(
                overlay_id(i),
                egui::ViewportBuilder::default()
                    .with_title(format!("rs1 overlay {i}"))
                    .with_visible(park())
                    .with_mouse_passthrough(park())
                    .with_transparent(true)
                    .with_decorations(false)
                    .with_always_on_top()
                    .with_taskbar(false)
                    .with_resizable(false)
                    .with_has_shadow(false)
                    .with_position([info.x as f32, info.y as f32])
                    .with_inner_size([info.w_pt as f32, info.h_pt as f32]),
                move |ui, _class| draw_overlay(ui, &shared, i),
            );
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_gray(30))).show(ui, |ui| {
            ui.colored_label(Color32::WHITE, "RS1 overlay spike: root window (the driver thread runs the scenario)");
        });
    }
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    s[s.len() / 2]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Reads one pixel at `(x, y)` points from the composited display; `None` when the capture fails.
fn sample_pixel(display: u32, x: f64, y: f64) -> Option<[u8; 3]> {
    use core_graphics::display::CGDisplay;
    use core_graphics::geometry::{CGPoint, CGRect, CGSize};
    let img = CGDisplay::new(display).image_for_rect(CGRect::new(&CGPoint::new(x, y), &CGSize::new(1.0, 1.0)))?;
    let data = img.data();
    let b = data.bytes();
    // BGRA order.
    Some([b[2], b[1], b[0]])
}

fn is_magenta(p: [u8; 3]) -> bool {
    p[0] > 200 && p[1] < 60 && p[2] > 200
}

struct Cycle {
    grab_ms: f64,
    upload_call_ms: f64,
    first_ui_ms: Vec<f64>,
    second_ui_ms: Vec<f64>,
    observed_ms: Vec<Option<f64>>,
}

/// One press: optionally grab and upload, then show every overlay and wait until each is seen on screen.
fn cycle(ctx: &egui::Context, shared: &Arc<Shared>, grab: bool) -> Cycle {
    let n = shared.infos.len();
    let t0 = Instant::now();
    *shared.trigger.lock().unwrap() = Some(t0);
    shared.esc_seen_ns.store(0, Ordering::SeqCst);
    let (mut grab_ms, mut upload_call_ms) = (0.0, 0.0);
    if grab {
        // Grab all displays in parallel, one thread per display.
        let grabs: Vec<Grab> = std::thread::scope(|s| {
            let handles: Vec<_> = shared.infos.iter().map(|info| s.spawn(move || grab_cgdisplay(info).expect("grab"))).collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        grab_ms = ms(t0.elapsed());
        let t1 = Instant::now();
        let mut overlays = shared.overlays.lock().unwrap();
        for (i, g) in grabs.iter().enumerate() {
            let image = egui::ColorImage::from_rgba_unmultiplied([g.width, g.height], &g.rgba);
            // NEAREST so a texel is never blended with its neighbour.
            overlays[i].texture = Some(ctx.load_texture(format!("grab-{i}"), image, egui::TextureOptions::NEAREST));
        }
        upload_call_ms = ms(t1.elapsed());
    }
    for ov in shared.overlays.lock().unwrap().iter_mut() {
        ov.frames = 0;
        ov.first_ui = None;
        ov.second_ui = None;
    }
    shared.active.store(true, Ordering::SeqCst);
    for (i, info) in shared.infos.iter().enumerate() {
        let id = overlay_id(i);
        // Position and size again at show time, in case the window moved while hidden.
        ctx.send_viewport_cmd_to(id, ViewportCommand::OuterPosition(Pos2::new(info.x as f32, info.y as f32)));
        ctx.send_viewport_cmd_to(id, ViewportCommand::InnerSize(egui::vec2(info.w_pt as f32, info.h_pt as f32)));
        if park() {
            ctx.send_viewport_cmd_to(id, ViewportCommand::MousePassthrough(false));
        } else {
            ctx.send_viewport_cmd_to(id, ViewportCommand::Visible(true));
        }
        ctx.request_repaint_of(id);
    }
    ctx.send_viewport_cmd_to(overlay_id(0), ViewportCommand::Focus);

    // Observe the screen from outside: poll the marker pixel of each display until it turns magenta.
    let mut observed: Vec<Option<f64>> = vec![None; n];
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && observed.iter().any(Option::is_none) {
        // A window that was hidden does not redraw on its own: keep asking until the first frame lands.
        // The root must run a pass too: it declares the overlay viewports, and a viewport that is not declared in a
        // pass is dropped.
        ctx.request_repaint();
        for i in 0..n {
            ctx.request_repaint_of(overlay_id(i));
        }
        for (i, info) in shared.infos.iter().enumerate() {
            if observed[i].is_none() && sample_pixel(info.id, MARKER / 2.0, MARKER_Y + MARKER / 2.0).is_some_and(is_magenta) {
                observed[i] = Some(ms(t0.elapsed()));
            }
        }
    }
    // Let the second frame arrive.
    std::thread::sleep(Duration::from_millis(150));
    let overlays = shared.overlays.lock().unwrap();
    Cycle {
        grab_ms,
        upload_call_ms,
        first_ui_ms: overlays.iter().map(|o| o.first_ui.map_or(f64::NAN, ms)).collect(),
        second_ui_ms: overlays.iter().map(|o| o.second_ui.map_or(f64::NAN, ms)).collect(),
        observed_ms: observed,
    }
}

fn dismiss(ctx: &egui::Context, shared: &Arc<Shared>, drop_textures: bool) {
    shared.active.store(false, Ordering::SeqCst);
    for i in 0..shared.infos.len() {
        if park() {
            ctx.send_viewport_cmd_to(overlay_id(i), ViewportCommand::MousePassthrough(true));
        } else {
            ctx.send_viewport_cmd_to(overlay_id(i), ViewportCommand::Visible(false));
        }
        ctx.request_repaint_of(overlay_id(i));
    }
    if drop_textures {
        for ov in shared.overlays.lock().unwrap().iter_mut() {
            ov.texture = None;
        }
    }
    std::thread::sleep(Duration::from_millis(400));
}

/// Takes an egui screenshot of one overlay, pumping repaints until the read-back arrives.
fn egui_screenshot(ctx: &egui::Context, id: ViewportId) -> Option<Arc<egui::ColorImage>> {
    let (tx, rx) = std::sync::mpsc::channel();
    ctx.send_viewport_cmd_to(id, ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
        let _ = tx.send(img);
    })));
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(img) => return Some(img),
            Err(_) => ctx.request_repaint_of(id),
        }
    }
    None
}

/// Count of differing pixels and the largest channel delta, ignoring the marker square.
fn diff_excluding_marker(a: &[u8], b: &[u8], w: usize, scale: f64, skip_top: bool) -> (usize, usize) {
    let (my0, my1) = ((MARKER_Y * scale) as usize, ((MARKER_Y + MARKER) * scale) as usize);
    let mx1 = (MARKER * scale) as usize;
    let mut diffs = 0;
    let mut max_delta = 0usize;
    for (i, (p, q)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
        let (x, y) = (i % w, i / w);
        // Skip the marker rectangle (only the overlay draws it) and the menu bar strip (the OS draws it above us).
        if (x < mx1 && (my0..my1).contains(&y)) || (skip_top && y < 40) {
            continue;
        }
        let d = p[..3].iter().zip(&q[..3]).map(|(x, y)| x.abs_diff(*y) as usize).max().unwrap();
        if d > 0 {
            diffs += 1;
            max_delta = max_delta.max(d);
        }
    }
    (diffs, max_delta)
}

fn driver(ctx: egui::Context, shared: Arc<Shared>, runs: usize, out: String, esc: bool) {
    // Wait for the windows to exist.
    std::thread::sleep(Duration::from_millis(2500));
    println!("displays: {}", shared.infos.len());
    for (i, d) in shared.infos.iter().enumerate() {
        println!("  overlay {i}: display id={} origin=({}, {}) {}x{} pt scale {:.2}", d.id, d.x, d.y, d.w_pt, d.h_pt, d.scale);
    }

    // A) cold flow: grab + upload + show. Run 0 is the first show ever and is excluded from the medians.
    let (mut firsts, mut obs, mut grabs) = (vec![], vec![], vec![]);
    for run in 0..runs {
        let c = cycle(&ctx, &shared, true);
        let worst_first = c.first_ui_ms.iter().cloned().fold(0.0, f64::max);
        let worst_obs = c.observed_ms.iter().flatten().cloned().fold(0.0, f64::max);
        println!(
            "cold run {run}: grab {:.1} ms, upload call {:.1} ms, first overlay frame {:?} ms, second {:?} ms, seen on screen {:?} ms",
            c.grab_ms,
            c.upload_call_ms,
            c.first_ui_ms.iter().map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>(),
            c.second_ui_ms.iter().map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>(),
            c.observed_ms.iter().map(|v| v.map(|x| (x * 10.0).round() / 10.0)).collect::<Vec<_>>()
        );
        if run > 0 {
            firsts.push(worst_first);
            obs.push(worst_obs);
            grabs.push(c.grab_ms);
        }
        dismiss(&ctx, &shared, true);
        std::thread::sleep(Duration::from_millis(600));
    }
    if !obs.is_empty() {
        println!(
            "COLD (runs 1..): grab median {:.1} ms; slowest overlay first frame median {:.1} ms (max {:.1}); seen on screen median {:.1} ms (max {:.1})",
            median(&grabs), median(&firsts), firsts.iter().cloned().fold(0.0, f64::max), median(&obs), obs.iter().cloned().fold(0.0, f64::max)
        );
    }

    // B) warm flow: textures stay uploaded, only the windows are shown again.
    let _ = cycle(&ctx, &shared, true);
    dismiss(&ctx, &shared, false);
    let (mut wfirst, mut wobs) = (vec![], vec![]);
    for run in 0..runs {
        let c = cycle(&ctx, &shared, false);
        wfirst.push(c.first_ui_ms.iter().cloned().fold(0.0, f64::max));
        wobs.push(c.observed_ms.iter().flatten().cloned().fold(0.0, f64::max));
        println!("warm run {run}: first overlay frame {:?} ms, seen on screen {:?} ms", c.first_ui_ms, c.observed_ms);
        dismiss(&ctx, &shared, false);
        std::thread::sleep(Duration::from_millis(300));
    }
    println!(
        "WARM (textures resident): first frame median {:.1} ms, seen on screen median {:.1} ms (max {:.1})",
        median(&wfirst), median(&wobs), wobs.iter().cloned().fold(0.0, f64::max)
    );

    // C) pixel exactness: grab with all overlays hidden, show that grab, compare egui render and the composited screen.
    dismiss(&ctx, &shared, true);
    let reference: Vec<Grab> = shared.infos.iter().map(|d| grab_cgdisplay(d).unwrap()).collect();
    {
        let mut overlays = shared.overlays.lock().unwrap();
        for (i, g) in reference.iter().enumerate() {
            let image = egui::ColorImage::from_rgba_unmultiplied([g.width, g.height], &g.rgba);
            overlays[i].texture = Some(ctx.load_texture(format!("exact-{i}"), image, egui::TextureOptions::NEAREST));
        }
    }
    let _ = cycle(&ctx, &shared, false);
    std::thread::sleep(Duration::from_millis(500));
    for (i, g) in reference.iter().enumerate() {
        let info = &shared.infos[i];
        // 1) egui's own render of the overlay surface.
        match egui_screenshot(&ctx, overlay_id(i)) {
            Some(img) if img.size == [g.width, g.height] => {
                let rgba: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
                let (d, m) = diff_excluding_marker(&g.rgba, &rgba, g.width, info.scale, false);
                println!("EXACT display {i}: egui render {:?} vs grab: {d} px differ (max channel delta {m})", img.size);
            }
            Some(img) => println!("EXACT display {i}: egui render size {:?} != grab {}x{}", img.size, g.width, g.height),
            None => println!("EXACT display {i}: egui screenshot timed out"),
        }
        // 2) the composited screen as the OS shows it (the overlay is on top).
        let screen = grab_cgdisplay(info).unwrap();
        let (d, m) = diff_excluding_marker(&g.rgba, &screen.rgba, g.width, info.scale, false);
        let (d2, m2) = diff_excluding_marker(&g.rgba, &screen.rgba, g.width, info.scale, true);
        println!("EXACT display {i}: composited screen vs grab: {d} of {} px differ (max channel delta {m}); below the 40 px menu strip: {d2} differ (max {m2})", g.width * g.height);
        let first = g.rgba.chunks_exact(4).zip(screen.rgba.chunks_exact(4)).position(|(p, q)| p[..3] != q[..3]);
        println!("          first differing pixel index {:?} (row {:?})", first, first.map(|k| k / g.width));
        // 3) crop: the same logical selection cut from the grab and from the composited screen.
        let sel = (100.5, 120.25, 333.75, 257.5);
        let rect = crop_rect(sel, info.scale, g.width, g.height);
        let a = crop_rgba(&g.rgba, g.width, rect);
        let b = crop_rgba(&screen.rgba, g.width, rect);
        let differing = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p[..3] != q[..3]).count();
        println!("          crop {sel:?} pt at scale {:.1} -> {rect:?} px: {differing} px differ", info.scale);
    }
    let _ = &out;
    for (i, ov) in shared.overlays.lock().unwrap().iter().enumerate() {
        let info = &shared.infos[i];
        println!(
            "GEOMETRY overlay {i}: outer_rect {:?}, ppp {:?}, focused {:?}; display rect ({}, {}) {}x{}",
            ov.outer_rect, ov.ppp, ov.focused, info.x, info.y, info.w_pt, info.h_pt
        );
    }

    if esc {
        // D) Esc path: stay up until an external Escape arrives (the script injects it).
        println!("ESC: overlays up, waiting for Escape (10 s)...");
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) && shared.esc_seen_ns.load(Ordering::SeqCst) == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        let seen = shared.esc_seen_ns.load(Ordering::SeqCst);
        println!("ESC: {}", if seen == 0 { "NOT received by any overlay".to_owned() } else { format!("received {:.0} ms after the trigger", seen as f64 / 1e6) });
    }
    dismiss(&ctx, &shared, true);
    println!("DONE");
    ctx.send_viewport_cmd(ViewportCommand::Close);
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runs: usize = args.first().and_then(|r| r.parse().ok()).unwrap_or(6);
    let out = args.get(1).cloned().unwrap_or_else(|| ".".into());
    let esc = args.iter().any(|a| a == "--esc");
    let infos = displays();
    let shared = Arc::new(Shared {
        overlays: Mutex::new((0..infos.len()).map(|_| PerOverlay::default()).collect()),
        infos,
        trigger: Mutex::new(None),
        active: AtomicBool::new(false),
        esc_seen_ns: AtomicU64::new(0),
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([520.0, 120.0]).with_position([300.0, 300.0]),
        ..Default::default()
    };
    let app_shared = shared.clone();
    eframe::run_native(
        "rs1-overlays",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let s = app_shared.clone();
            std::thread::spawn(move || driver(ctx, s, runs, out, esc));
            Ok(Box::new(App { shared: app_shared }))
        }),
    )
}
