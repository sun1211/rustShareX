//! egui 0.37 text pipeline: render all 29 samples, print galley widths, save a screenshot.
//! Usage: eguirender <none|arial|system> <out.png>
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, RichText};
use rs4_text::{SAMPLES, SYSTEM_FALLBACKS};
use std::sync::Arc;
use std::time::Instant;

struct App {
    start: Instant,
    frame: u32,
    out: String,
    text_edit: String,
}

fn install_fonts(ctx: &egui::Context, mode: &str) -> usize {
    let mut defs = FontDefinitions::default();
    let mut bytes = 0usize;
    if mode != "none" {
        // `arial` = one big pan-Unicode face; `system` = per-script system faces then Arial Unicode.
        let noto: Vec<(&str, u32)> = ["NotoSans.ttf", "NotoSansArabic.ttf", "NotoSansHebrew.ttf", "NotoSansThai.ttf", "NotoSansDevanagari.ttf", "NotoSansSC.otf", "NotoSansJP.otf", "NotoSansKR.otf", "NotoSansTC.otf"]
            .iter().map(|f| (&*Box::leak(format!("fonts/{f}").into_boxed_str()), 0)).collect();
        let list: Vec<(&str, u32)> = match mode {
            "arial" => vec![("/Library/Fonts/Arial Unicode.ttf", 0)],
            "noto" => noto,
            "noto-nocjk" => noto[..5].to_vec(),
            _ => SYSTEM_FALLBACKS.to_vec(),
        };
        for (i, (path, index)) in list.iter().enumerate() {
            // A missing system face is skipped, not fatal.
            let Ok(data) = std::fs::read(path) else {
                eprintln!("skip missing font {path}");
                continue;
            };
            bytes += data.len();
            let name = format!("sys{i}");
            defs.font_data.insert(
                name.clone(),
                Arc::new(FontData::from_blob(Arc::new(data), *index)),
            );
            // Appended after the built-in Latin fonts, so Latin keeps egui's default look.
            defs.families.get_mut(&FontFamily::Proportional).unwrap().push(name);
        }
    }
    ctx.set_fonts(defs);
    bytes
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (lang, _rtl, text) in SAMPLES {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(*lang).monospace());
                    ui.label(RichText::new(*text).size(20.0));
                });
                if self.frame == 2 {
                    // Width of the laid-out galley, to compare with cosmic-text's shaped width.
                    let galley = ctx.fonts_mut(|f| {
                        f.layout_no_wrap(text.to_string(), FontId::proportional(20.0), egui::Color32::WHITE)
                    });
                    println!("EGUI_WIDTH {lang} {:.1}", galley.size().x);
                }
            }
            ui.separator();
            ui.text_edit_singleline(&mut self.text_edit);
        });
        if self.frame == 0 {
            println!("FIRST_FRAME_MS {:.1}", self.start.elapsed().as_secs_f64() * 1e3);
            self.text_edit = "مرحبا بالعالم Hello שלום".into();
        }
        if self.frame == 3 {
            // The callback runs when the renderer delivers the frame; it saves the PNG and exits.
            let out = self.out.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
                move |img| {
                    let [w, h] = img.size;
                    // Force opaque alpha: the swapchain copy may carry alpha < 255.
                    let mut raw = img.as_raw().to_vec();
                    raw.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                    image::save_buffer(&out, &raw, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
                    println!("SAVED {out} {w}x{h}");
                    std::process::exit(0);
                },
            )));
        }
        self.frame += 1;
        if self.frame > 200 {
            std::process::exit(2);
        }
        ctx.request_repaint();
    }
}

fn main() -> eframe::Result {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "none".into());
    let out = std::env::args().nth(2).unwrap_or_else(|| "egui.png".into());
    let start = Instant::now();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "rs4",
        opts,
        Box::new(move |cc| {
            let bytes = install_fonts(&cc.egui_ctx, &mode);
            println!("MODE {mode} FONT_BYTES {bytes}");
            Ok(Box::new(App { start, frame: 0, out, text_edit: String::new() }))
        }),
    )
}
