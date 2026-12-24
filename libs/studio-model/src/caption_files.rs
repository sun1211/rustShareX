//! Captions as the files that players read beside a video: SubRip (`.srt`) and WebVTT (`.vtt`).
//!
//! Original: none (deviation X19, plan v8 U-38).

use crate::captions::ShownCue;

/// A time as `HH:MM:SS` with milliseconds after `point`.
fn time_text(ms: i64, point: char) -> String {
    let ms = ms.max(0);
    let (hours, minutes, seconds) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
    format!("{hours:02}:{minutes:02}:{seconds:02}{point}{:03}", ms % 1000)
}

/// The lines of a caption. An empty line would end it.
fn body(cue: &ShownCue) -> String {
    let lines = cue.text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join("\n")
}

/// The captions with something to say, in the order of their time.
fn spoken(cues: &[ShownCue]) -> Vec<&ShownCue> {
    let mut cues: Vec<&ShownCue> = cues.iter().filter(|cue| !cue.text.trim().is_empty()).collect();
    cues.sort_by_key(|cue| cue.start_ms);
    cues
}

/// The captions as SubRip.
pub fn to_srt(cues: &[ShownCue]) -> String {
    let blocks = spoken(cues).into_iter().zip(1..).map(|(cue, number)| {
        let (start, end) = (time_text(cue.start_ms, ','), time_text(cue.end_ms, ','));
        format!("{number}\n{start} --> {end}\n{}\n", body(cue))
    });
    blocks.collect::<Vec<_>>().join("\n")
}

/// The captions as WebVTT, where three characters have a meaning and are written another way.
pub fn to_vtt(cues: &[ShownCue]) -> String {
    let blocks = spoken(cues).into_iter().map(|cue| {
        let (start, end) = (time_text(cue.start_ms, '.'), time_text(cue.end_ms, '.'));
        // The text is no markup
        let text = body(cue)
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        format!("\n{start} --> {end}\n{text}\n")
    });
    format!("WEBVTT\n{}", blocks.collect::<String>())
}
