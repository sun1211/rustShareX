//! RS6 benchmark: every engine over every fixture; prints accuracy and latency as a markdown table.
//! Run: `cargo run --release --bin ocrbench`

use rs6_ocr_ml::{Ocrs, accuracy, tesseract, vision};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const RUNS: usize = 5;

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

/// Vision language tag for a Tesseract code; empty = automatic detection.
fn vision_tag(tess: &str) -> &'static str {
    match tess {
        "eng" => "en-US",
        "fra" => "fr-FR",
        "rus" => "ru-RU",
        "jpn" => "ja-JP",
        "chi_sim" => "zh-Hans",
        "kor" => "ko-KR",
        "ara" => "ar-SA",
        "tha" => "th-TH",
        "hin" => "hi-IN",
        _ => "",
    }
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixtures = root.join("fixtures");
    let tessdata = root.join("tessdata");
    let truth: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixtures.join("truth.json")).unwrap()).unwrap();
    let mut names: Vec<&String> = truth.as_object().unwrap().keys().collect();
    names.sort();

    let supported = vision::supported_languages();
    println!("Vision supports {} languages: {}", supported.len(), supported.join(" "));

    let t = Instant::now();
    let ocrs = Ocrs::load(&root.join("models")).expect("ocrs models");
    println!("ocrs model load: {:?}", t.elapsed());

    println!("\n| fixture | lang | Vision accurate | Vision fast | Tesseract 5 (fast pack) | Tesseract 5 x2 | ocrs |");
    println!("|---|---|---|---|---|---|---|");
    let mut sums = [(0.0f64, 0usize); 5];
    let mut latency = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for (index, name) in names.iter().enumerate() {
        let png: PathBuf = fixtures.join(format!("{name}.png"));
        let bytes = std::fs::read(&png).unwrap();
        let reference = truth[name.as_str()]["text"].as_str().unwrap();
        let lang = truth[name.as_str()]["lang"].as_str().unwrap();
        let tag = vision_tag(lang);
        // Explicit language when the OS lists it, automatic detection otherwise.
        let explicit: Vec<&str> = if !tag.is_empty() && supported.iter().any(|s| s == tag) { vec![tag] } else { vec![] };

        // The `$TS` pipeline enlarges small text before Tesseract (OCROptions.ScaleFactor); same here at 2x.
        let scaled = root.join("target").join(format!("{name}-x2.png"));
        let source = image::open(&png).unwrap();
        source.resize_exact(source.width() * 2, source.height() * 2, image::imageops::FilterType::Lanczos3).save(&scaled).unwrap();

        let engines: [(&str, Box<dyn Fn() -> Result<String, String> + '_>); 5] = [
            ("vision-accurate", Box::new(|| vision::recognize(&bytes, &explicit, true))),
            ("vision-fast", Box::new(|| vision::recognize(&bytes, &explicit, false))),
            ("tesseract", Box::new(|| tesseract(&png, lang, &tessdata))),
            ("tesseract-x2", Box::new(|| tesseract(&scaled, lang, &tessdata))),
            ("ocrs", Box::new(|| if lang == "eng" { ocrs.recognize(&png) } else { Err("latin only".into()) })),
        ];
        let mut cells = Vec::new();
        for (i, (_, run)) in engines.iter().enumerate() {
            // The very first call of an engine is its cold latency, reported apart.
            let mut times = Vec::new();
            let mut text = Err(String::new());
            for _ in 0..RUNS {
                let t = Instant::now();
                text = run();
                times.push(t.elapsed());
                if text.is_err() {
                    break;
                }
            }
            match text {
                Ok(text) => {
                    let acc = accuracy(reference, &text);
                    sums[i].0 += acc;
                    sums[i].1 += 1;
                    let med = median(times.clone());
                    latency[i].push(med);
                    if index == 0 {
                        println!("(cold first call, {}: {:?})", ["vision-accurate", "vision-fast", "tesseract", "tesseract-x2", "ocrs"][i], times[0]);
                    }
                    cells.push(format!("{:.1} % / {} ms", acc * 100.0, med.as_millis()));
                }
                Err(e) => cells.push(format!("n/a ({})", e.lines().next().unwrap_or("").chars().take(30).collect::<String>())),
            }
        }
        println!("| {name} | {lang} | {} |", cells.join(" | "));
    }
    println!("\n| engine | fixtures read | mean accuracy | median latency |");
    println!("|---|---|---|---|");
    for (i, label) in ["Vision accurate", "Vision fast", "Tesseract 5", "Tesseract 5 x2", "ocrs"].iter().enumerate() {
        let (sum, n) = sums[i];
        let mut l = latency[i].clone();
        l.sort();
        let med = l.get(l.len() / 2).map(|d| d.as_millis().to_string()).unwrap_or_default();
        println!("| {label} | {n} | {:.1} % | {med} ms |", if n > 0 { sum / n as f64 * 100.0 } else { 0.0 });
    }
    let _ = Path::new("");
}
