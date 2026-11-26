//! cosmic-text 0.19 (rustybuzz shaping + bidi): shaped width per sample and a PNG for visual comparison.
//! Usage: cosmic <out.png>
use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache};
use rs4_text::SAMPLES;
use std::time::Instant;

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "cosmic.png".into());
    let t0 = Instant::now();
    // Load the same pan-Unicode face egui used, plus system fonts for per-script fallback.
    let mut fs = FontSystem::new();
    fs.db_mut().load_font_file(rs4_text::ARIAL_UNICODE).ok();
    println!("FONT_SYSTEM_MS {:.1} faces {}", t0.elapsed().as_secs_f64() * 1e3, fs.db().len());
    let mut cache = SwashCache::new();
    let (w, h) = (760usize, 900usize);
    // Opaque dark background (alpha must be 255 or viewers blend the PNG with white).
    let mut pixels: Vec<u8> = [30u8, 30, 30, 255].repeat(w * h);
    let mut y = 10.0f32;
    let t1 = Instant::now();
    for (lang, rtl, text) in SAMPLES {
        let mut buf = Buffer::new(&mut fs, Metrics::new(20.0, 28.0));
        buf.set_size(Some(700.0), None);
        buf.set_text(text, &Attrs::new(), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut fs, false);
        let mut width = 0.0f32;
        let mut glyphs = 0;
        let mut any_rtl = false;
        for run in buf.layout_runs() {
            width = width.max(run.line_w);
            glyphs += run.glyphs.len();
            any_rtl |= run.rtl;
        }
        println!("COSMIC {lang} width {width:.1} glyphs {glyphs} rtl_detected {any_rtl} expected_rtl {rtl}");
        let yy = y as i32;
        buf.draw(&mut fs, &mut cache, Color::rgb(235, 235, 235), |x, gy, _, _, c| {
            let (px, py) = (x, gy + yy);
            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                let i = (py as usize * w + px as usize) * 4;
                let a = c.a() as u32;
                for k in 0..3 {
                    let src = [c.r(), c.g(), c.b()][k] as u32;
                    pixels[i + k] = ((src * a + pixels[i + k] as u32 * (255 - a)) / 255) as u8;
                }
                pixels[i + 3] = 255;
            }
        });
        y += 30.0;
    }
    println!("COSMIC_ALL_SHAPE_MS {:.1}", t1.elapsed().as_secs_f64() * 1e3);
    image::save_buffer(&out, &pixels, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
    println!("SAVED {out}");
}
