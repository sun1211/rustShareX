//! Captions from what the speech engine wrote (plan v8 U-37). The fixtures are real output of whisper.cpp.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_studio_model::{CaptionCue, CaptionWord, parse_speech, restore_times, split_phrases, spoken_spans};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/studio");
    std::fs::read_to_string(path.join(name)).unwrap()
}

/// A cue of words given as text, start and end; the text holds the space before the word.
fn cue(words: &[(&str, i64, i64)]) -> CaptionCue {
    let words: Vec<CaptionWord> = words
        .iter()
        .map(|(text, start_ms, end_ms)| CaptionWord {
            text: text.trim().into(),
            start_ms: *start_ms,
            end_ms: *end_ms,
            leading_space: text.starts_with(' '),
        })
        .collect();
    CaptionCue {
        start_ms: words[0].start_ms,
        end_ms: words.last().unwrap().end_ms,
        text: words
            .iter()
            .map(|word| word.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        words,
        ..CaptionCue::default()
    }
}

fn texts(cues: &[CaptionCue]) -> Vec<&str> {
    cues.iter().map(|cue| cue.text.as_str()).collect()
}

/// IT-U37-1 without the engine: its output becomes one caption per sentence with the words and their times in order.
/// Covers: [F-RL-LK-13]
#[test]
fn speech_becomes_captions_with_timed_words() {
    let cues = split_phrases(parse_speech(&fixture("speech-en.json")).unwrap());
    assert_eq!(
        texts(&cues),
        [
            "Welcome to this short recording, here I open the settings and choose a new color.",
            "Now the window is blue, isn't it?",
            "That is all for today.",
        ]
    );
    let first = &cues[0];
    let words: Vec<_> = first.words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(words[..5], ["Welcome", "to", "this", "short", "recording,"]);
    assert_eq!((first.words[4].start_ms, first.words[4].end_ms), (1180, 1610));
    // One after the other, inside the caption
    assert!(
        first
            .words
            .windows(2)
            .all(|pair| pair[0].end_ms <= pair[1].start_ms)
    );
    assert!(first.start_ms <= 10 && first.words.iter().all(|word| word.end_ms > word.start_ms));
    assert!(first.words.last().unwrap().end_ms <= first.end_ms);
    // The engine gave no times for the words after the silence, so none are claimed
    assert!(cues[1].words.is_empty() && cues[2].words.is_empty());
    // It really says "That" at 8.8 s
    assert!((8600..=9000).contains(&cues[2].start_ms), "{}", cues[2].start_ms);
    // Nothing lies over the next one
    assert!(cues.windows(2).all(|pair| pair[0].end_ms <= pair[1].start_ms));
}

/// U-U37-2: a language without spaces keeps the engine's pieces and gets no spaces. Covers: [F-RL-LK-13]
#[test]
fn a_language_without_spaces_gets_none() {
    let cues = parse_speech(&fixture("speech-ja.json")).unwrap();
    let words: Vec<_> = cues[0].words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(words[..4], ["今日は", "良", "い", "天"]);
    assert_eq!(cues[0].text, "今日は良い天気です 新しい設定を開きます");
}

/// U-U37-2: what the parser does with odd output. Covers: [F-RL-LK-13]
#[test]
fn odd_output_is_read_or_refused() {
    let one = |tokens: &str| {
        let json = format!(
            r#"{{"transcription":[{{"offsets":{{"from":0,"to":900}},"text":" Hi there","tokens":[{tokens}]}}]}}"#
        );
        parse_speech(&json).unwrap()
    };
    let token = |text: &str, from: i64, to: i64| {
        format!(r#"{{"text":"{text}","offsets":{{"from":{from},"to":{to}}}}}"#)
    };
    let list = |tokens: &[(&str, i64, i64)]| {
        let all: Vec<_> = tokens
            .iter()
            .map(|(text, from, to)| token(text, *from, *to))
            .collect();
        one(&all.join(","))
    };
    // Marks of the engine are no words, and a comma belongs to the word before it
    let cues = list(&[
        ("[_BEG_]", 0, 0),
        (" Hi", 0, 300),
        (",", 300, 300),
        (" the", 300, 500),
        ("re", 500, 800),
    ]);
    let words: Vec<_> = cues[0]
        .words
        .iter()
        .map(|word| (word.text.as_str(), word.end_ms))
        .collect();
    assert_eq!(words, [("Hi,", 300), ("there", 800)]);
    // A word without a length: no word times, but the text stays
    let cues = list(&[(" Hi", 0, 0), (" there", 0, 800)]);
    assert_eq!((cues[0].text.as_str(), cues[0].words.len()), ("Hi there", 0));
    // One that has room before the next word gets it
    let cues = list(&[(" Hi", 100, 100), (" there", 200, 800)]);
    let words: Vec<_> = cues[0]
        .words
        .iter()
        .map(|word| (word.start_ms, word.end_ms))
        .collect();
    assert_eq!(words, [(100, 200), (200, 800)]);
    // Half a letter in a piece: the whole text is right, the pieces are not
    let cues = list(&[(" Hi", 0, 300), (" th\u{fffd}", 300, 800)]);
    assert_eq!((cues[0].text.as_str(), cues[0].words.len()), ("Hi there", 0));
    // Nothing was said, and no output at all
    assert_eq!(parse_speech(r#"{"transcription":[]}"#), Some(Vec::new()));
    assert_eq!(
        parse_speech(r#"{"transcription":[{"offsets":{"from":5,"to":5},"text":"x"}]}"#),
        Some(Vec::new())
    );
    assert_eq!(parse_speech("{}"), None);
    assert_eq!(parse_speech("whisper: failed"), None);
}

/// Where one caption ends and the next begins (limits: `$RL` `captions/segment.ts`). Covers: [F-RL-LK-13]
#[test]
fn captions_break_at_sentences_and_pauses() {
    let split = |words: &[(&str, i64, i64)]| split_phrases(vec![cue(words)]);
    // A pause of 700 ms breaks, 699 ms does not
    let words = |gap: i64| [(" One", 0, 900), (" two", 900 + gap, 1900 + gap)];
    assert_eq!(texts(&split(&words(700))), ["One", "two"]);
    assert_eq!(texts(&split(&words(699))), ["One two"]);
    // A title is no end of a sentence, a quotation mark hides none
    let words = [
        (" Dr.", 0, 1000),
        (" No", 1000, 2000),
        (" said:", 2000, 3000),
        (" \"Go!\"", 3000, 4000),
        (" He", 4000, 5000),
    ];
    assert_eq!(texts(&split(&words)), ["Dr. No said: \"Go!\"", "He"]);
    // Two quick sentences are one caption
    let words = [(" Okay.", 0, 400), (" Great.", 500, 900)];
    assert_eq!(texts(&split(&words)), ["Okay. Great."]);
    // Without an end or a pause a caption is 12 s at most
    let long: Vec<_> = (0..20).map(|n| (" la", n * 1000, n * 1000 + 1000)).collect();
    let cues = split(&long);
    assert_eq!(
        cues.iter().map(|cue| cue.words.len()).collect::<Vec<_>>(),
        [12, 8]
    );
    // Every caption has a name of its own
    assert_eq!(
        (cues[0].id.as_str(), cues[1].id.as_str()),
        ("caption-1", "caption-2")
    );
    assert!(split_phrases(Vec::new()).is_empty());
}

/// The engine loses its place in a silence, so it hears the sound without them, and the times go back to the recording.
/// Covers: [F-RL-LK-13]
#[test]
fn silences_are_left_out_and_times_come_back() {
    // A tenth of a second stays at each side of a silence; the last one goes on to the end
    let spans = spoken_spans(&[(0, 2000), (4000, 6000), (9000, i64::MAX)], 12_000);
    assert_eq!(spans, [(1900, 4100), (5900, 9100)]);
    assert_eq!(spoken_spans(&[], 5000), [(0, 5000)]);
    // Too short to be worth a cut, and nothing but silence
    assert_eq!(spoken_spans(&[(1000, 1200)], 5000), [(0, 5000)]);
    assert!(spoken_spans(&[(0, i64::MAX)], 5000).is_empty());
    // The engine heard 5400 ms: the first word at the beginning, the third right behind the cut at 2200 ms
    let words = [
        (" One", 100, 700),
        (" two", 1500, 2200),
        (" three", 2200, 2600),
        (" four", 2100, 3000),
    ];
    let mut cues = vec![cue(&words)];
    restore_times(&mut cues, &spans);
    let times: Vec<_> = cues[0]
        .words
        .iter()
        .map(|word| (word.start_ms, word.end_ms))
        .collect();
    // A word over the cut lies where most of it is
    assert_eq!(times, [(2000, 2600), (3400, 4100), (5900, 6300), (5900, 6700)]);
    assert_eq!((cues[0].start_ms, cues[0].end_ms), (2000, 6700));
}
