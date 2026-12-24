//! `cargo xtask studio-sync <video.mkv> [--repaint MS]`: whether the clicks in the telemetry of a Studio recording are at the times of its video
//! (plan v8 I-01).
//!
//! Original: none (deviation X19). The recording shows the window of `TOOLS/pattern`, which is green and turns magenta while a mouse button is held.
//! The first magenta picture is the click as the video has it.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How far apart a click and its picture may be: one picture of 30 a second.
const FRAME_MS: f64 = 1000.0 / 30.0;
/// Red difference (V) of the middle between green (34) and magenta (222).
const MIDDLE: f64 = 128.0;

/// The time in ms and the mean red difference of every picture, from the text of FFmpeg's `signalstats`.
fn read_stats(text: &str) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut time = 0.0;
    // A line with the time, then a line for each number
    for line in text.lines() {
        // The time of the picture
        if let Some((_, after)) = line.split_once("pts_time:") {
            time = after.trim().parse::<f64>().unwrap_or_default() * 1000.0;
        }
        // Its mean red difference ends the picture
        if let Some(value) = line.strip_prefix("lavfi.signalstats.VAVG=") {
            out.push((time, value.trim().parse().unwrap_or_default()));
        }
    }
    out
}

/// The times at which green becomes magenta.
fn find_flips(stats: &[(f64, f64)]) -> Vec<f64> {
    stats
        .windows(2)
        .filter_map(|pair| match pair {
            [before, after] if before.1 < MIDDLE && after.1 >= MIDDLE => Some(after.0),
            _ => None,
        })
        .collect()
}

/// The times of the clicks in a telemetry file, moved by the countdown that the video has before them.
fn read_clicks(telemetry: &Value, start_offset_ms: f64) -> Vec<f64> {
    let samples = telemetry["samples"].as_array().cloned().unwrap_or_default();
    samples
        .iter()
        .filter(|sample| sample["interactionType"] == "click")
        .filter_map(|sample| sample["timeMs"].as_f64())
        .map(|time| time + start_offset_ms)
        .collect()
}

/// One line per click with its picture and their distance, less `repaint_ms`; `Err` when one is more than a picture away.
fn compare(clicks: &[f64], flips: &[f64], repaint_ms: f64) -> Result<String, String> {
    // Every click has one picture
    if clicks.is_empty() || clicks.len() != flips.len() {
        return Err(format!(
            "{} clicks in the telemetry, {} in the video: {clicks:?} {flips:?}",
            clicks.len(),
            flips.len()
        ));
    }
    let far = |pair: (&f64, &f64)| pair.1 - pair.0 - repaint_ms;
    let mut table = String::from("click ms | picture ms | distance ms\n");
    // In the order of the recording
    for (click, flip) in clicks.iter().zip(flips) {
        table.push_str(&format!(
            "{click:8.0} | {flip:10.0} | {:11.1}\n",
            far((click, flip))
        ));
    }
    let worst = clicks
        .iter()
        .zip(flips)
        .map(|pair| far(pair).abs())
        .fold(0.0, f64::max);
    // The table shows which one
    if worst > FRAME_MS {
        return Err(format!("{table}worst {worst:.1} ms, allowed {FRAME_MS:.1} ms"));
    }
    Ok(format!("{table}worst {worst:.1} ms, allowed {FRAME_MS:.1} ms"))
}

/// The numbers of every picture of `video`.
fn measure(video: &Path) -> Result<Vec<(f64, f64)>, String> {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(video)
        .args([
            "-an",
            "-vf",
            "signalstats,metadata=print:file=-",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    // A video that cannot be read has no pictures
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(read_stats(&String::from_utf8_lossy(&output.stdout)))
}

/// A JSON file.
fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// Runs the comparison on a recording and the files beside it.
pub fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: cargo xtask studio-sync <video.mkv> [--repaint MS]";
    let video = PathBuf::from(args.first().ok_or(usage)?);
    let repaint = args
        .iter()
        .position(|arg| arg == "--repaint")
        .and_then(|at| args.get(at + 1));
    let repaint: f64 = repaint.map_or(Ok(0.0), |text| text.parse().map_err(|_| usage.to_owned()))?;
    let telemetry = read_json(Path::new(&format!("{}.cursor.json", video.display())))?;
    // A recording without a session had no countdown
    let session = read_json(&video.with_extension("session.json")).unwrap_or_default();
    let offset = session["startOffsetMs"].as_f64().unwrap_or_default();
    let flips = find_flips(&measure(&video)?);
    println!("{}", compare(&read_clicks(&telemetry, offset), &flips, repaint)?);
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A video that turns magenta at pictures 60 and 120 of 30 a second is read as flips at 2 and 4 s, and clicks at those times fit;
    /// a click that is two pictures late, or one without a picture, does not. Covers: [F-RL-REC-02][F-RL-REC-04]
    #[test]
    fn flips_at_known_pictures_are_found() {
        let video = std::env::temp_dir().join(format!("sx-sync-{}.mkv", std::process::id()));
        let source = "color=0x00FF00:s=64x64:r=30:d=6,drawbox=c=0xFF00FF:t=fill:enable='between(n,60,65)+between(n,120,125)',format=yuv420p";
        let made = Command::new("ffmpeg")
            .args([
                "-v", "error", "-y", "-f", "lavfi", "-i", source, "-c:v", "libx264",
            ])
            .arg(&video)
            .status();
        // Without FFmpeg there is nothing to read
        if made.is_err() {
            eprintln!("skipped: no ffmpeg installed");
            return;
        }
        let flips = find_flips(&measure(&video).unwrap());
        std::fs::remove_file(video).unwrap();
        assert_eq!(
            flips.iter().map(|time| time.round()).collect::<Vec<f64>>(),
            [2000.0, 4000.0]
        );
        // The clicks are 10 ms before their pictures
        let telemetry = json!({ "samples": [
            { "timeMs": 500, "interactionType": "move" }, { "timeMs": 990, "interactionType": "click" }, { "timeMs": 2990, "interactionType": "click" }
        ] });
        let clicks = read_clicks(&telemetry, 1000.0);
        assert!(compare(&clicks, &flips, 0.0).is_ok());
        assert!(
            compare(&[1990.0, 3930.0], &flips, 0.0)
                .unwrap_err()
                .contains("worst 70.0 ms")
        );
        assert!(compare(&[1990.0, 3930.0], &flips, 40.0).is_ok());
        assert!(compare(&[1990.0], &flips, 0.0).is_err());
    }
}
