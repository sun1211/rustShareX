//! RS1 grab benchmark: every display through every back-end, N runs, with a pixel comparison between back-ends.
//! Usage: rs1_grab [runs] [out_dir]

use rs1_lib::{DisplayInfo, Grab, displays, grab_cgdisplay, grab_sck, grab_xcap};

type Backend = fn(&DisplayInfo) -> Result<Grab, String>;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Count of differing pixels (any channel differing by more than `tol`) between two same-size RGBA buffers.
fn diff(a: &[u8], b: &[u8], tol: u8) -> usize {
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > tol)).count()
}

fn main() {
    let runs: usize = std::env::args().nth(1).and_then(|r| r.parse().ok()).unwrap_or(10);
    let out = std::env::args().nth(2).unwrap_or_else(|| ".".into());
    let infos = displays();
    println!("displays: {}", infos.len());
    for d in &infos {
        println!(
            "  id={} origin=({}, {}) size={}x{} pt, mode={}x{} px, scale={:.2}, main={}",
            d.id, d.x, d.y, d.w_pt, d.h_pt, d.pixels_w, d.pixels_h, d.scale, d.main
        );
    }
    let backends: [(&str, Backend); 3] = [("CGDisplayCreateImage", grab_cgdisplay), ("xcap 0.9", grab_xcap), ("ScreenCaptureKit", grab_sck)];
    for d in &infos {
        println!("--- display {} ({}x{} px)", d.id, d.pixels_w, d.pixels_h);
        let mut reference: Option<Grab> = None;
        for (name, f) in backends {
            // One warm-up call (permission / framework start-up), then `runs` timed calls.
            let first = f(d);
            let Ok(first) = first else {
                println!("{name:<22} FAILED: {}", first.err().unwrap());
                continue;
            };
            let times: Vec<f64> = (0..runs).filter_map(|_| f(d).ok().map(|g| g.millis)).collect();
            let blank = first.rgba.chunks_exact(4).all(|p| p == &first.rgba[..4]);
            println!(
                "{name:<22} first={:>7.1} ms  median={:>7.1} ms  min={:>7.1} ms  size={}x{}  uniform_image={blank}",
                first.millis,
                median(times.clone()),
                times.iter().cloned().fold(f64::MAX, f64::min),
                first.width,
                first.height
            );
            if let Some(r) = &reference {
                if r.width == first.width && r.height == first.height {
                    println!(
                        "{:<22} differs from CGDisplay in {} px (tol 0), {} px (tol 4), mean |d| per channel {:.2}, max {}",
                        "",
                        diff(&r.rgba, &first.rgba, 0),
                        diff(&r.rgba, &first.rgba, 4),
                        r.rgba.iter().zip(&first.rgba).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / r.rgba.len() as f64,
                        r.rgba.iter().zip(&first.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
                    );
                } else {
                    println!("{:<22} size differs from CGDisplay ({}x{})", "", r.width, r.height);
                }
            } else {
                // Keep the CGDisplay grab as the reference and store a PNG for a visual check.
                let _ = image::save_buffer(format!("{out}/grab-{}.png", d.id), &first.rgba, first.width as u32, first.height as u32, image::ColorType::Rgba8);
                reference = Some(first);
            }
        }
    }
    // The command-line tool as a baseline: one full-screen capture of every display.
    let t = std::time::Instant::now();
    let status = std::process::Command::new("screencapture").args(["-x", "-C", &format!("{out}/screencapture-main.png")]).status();
    println!("screencapture -x (CLI, main display only): {:?} in {:.1} ms", status.map(|s| s.success()), t.elapsed().as_secs_f64() * 1000.0);
}
