//! What the preview plays (plan v8 N-01), with a real FFmpeg and speakers that write down what they get. Without an installed FFmpeg the
//! tests say so and stop.
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};
use sx_feature_studio::hub::StudioHub;
use sx_ffmpeg::{ExportSound, SoundPiece, build_playback_args};
use sx_platform::error::PlatformResult;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::sound::{Sound, SoundOutput, SoundPlayer};
use sx_studio_model::{Clip, Project, SourceAudio};

/// Bytes of one second: 48 kHz, two channels, 16 bits.
const SECOND: usize = 48_000 * 4;

fn ffmpeg() -> Option<&'static str> {
    let found = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    if found.is_none() {
        eprintln!("skipped: no FFmpeg installed");
    }
    found
}

fn recording() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../fixtures/studio/screen-720p30-10s.mkv"
    );
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// How strong the tone of `hertz` is in one second of PCM, 0 to about 1 (Goertzel, left channel).
fn tone(pcm: &[u8], hertz: f64) -> f64 {
    let step = 2.0 * std::f64::consts::PI * hertz / 48_000.0;
    let (mut before, mut last) = (0.0, 0.0);
    let frames = pcm.as_chunks::<4>().0;
    // The filter runs over every frame
    for frame in frames {
        let value = f64::from(i16::from_le_bytes([frame[0], frame[1]])) / 32_768.0;
        (before, last) = (last, value + 2.0 * step.cos() * last - before);
    }
    let power = before * before + last * last - 2.0 * step.cos() * before * last;
    2.0 * power.max(0.0).sqrt() / frames.len().max(1) as f64
}

/// One opening of the speakers.
#[derive(Clone, Default)]
struct Heard {
    pcm: Vec<u8>,
    /// Where the picture was when the sound began.
    began: Option<u64>,
    /// When it was silenced.
    ended: Option<Instant>,
}

/// Speakers that write down what they get. `live`: they play in real time, so that a writer has to wait.
#[derive(Default)]
struct Speaker {
    heard: Arc<Mutex<Vec<Heard>>>,
    hub: OnceLock<Weak<StudioHub>>,
    live: bool,
    /// They need this long to open.
    slow: Duration,
}

struct Output {
    heard: Arc<Mutex<Vec<Heard>>>,
    hub: Weak<StudioHub>,
    number: usize,
    live: bool,
    started: bool,
}

impl SoundPlayer for Speaker {
    fn play(&self, _sound: &Sound) -> PlatformResult<()> {
        Ok(())
    }
    fn open_output(&self) -> PlatformResult<Box<dyn SoundOutput>> {
        std::thread::sleep(self.slow);
        let mut heard = self.heard.lock().unwrap();
        heard.push(Heard::default());
        Ok(Box::new(Output {
            heard: Arc::clone(&self.heard),
            hub: self.hub.get().unwrap().clone(),
            number: heard.len() - 1,
            live: self.live,
            started: false,
        }))
    }
}

impl SoundOutput for Output {
    fn write(&mut self, pcm: &[u8]) -> PlatformResult<()> {
        self.heard.lock().unwrap()[self.number].pcm.extend(pcm);
        // As long as it plays
        if self.live && self.started {
            std::thread::sleep(Duration::from_secs_f64(pcm.len() as f64 / SECOND as f64));
        }
        Ok(())
    }
    fn start(&mut self) -> PlatformResult<()> {
        self.started = true;
        let at = self.hub.upgrade().unwrap().position_ms();
        self.heard.lock().unwrap()[self.number].began = Some(at);
        Ok(())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.heard.lock().unwrap()[self.number].ended = Some(Instant::now());
    }
}

/// The recording in two clips; the microphone is silent in the second one, which begins at 4 s.
fn open(ffmpeg: &'static str, speaker: Speaker) -> (Arc<StudioHub>, Arc<Speaker>) {
    let clip = |id: &str, start_ms, end_ms| Clip {
        id: id.into(),
        start_ms,
        end_ms,
        source_start_ms: Some(start_ms),
        ..Clip::default()
    };
    let mut project = Project {
        video_path: recording(),
        ..Project::default()
    };
    project.editor.clips = vec![clip("a", 0, 4000), clip("b", 4000, 10_000)];
    let silent = SourceAudio {
        volume: 0.0,
        normalize: false,
    };
    assert!(project.editor.set_source_audio(Some("b"), "mic", silent));
    // As the app builds it
    let hub = StudioHub::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(move |_| Some(ffmpeg.to_owned())),
    );
    let speaker = Arc::new(speaker);
    speaker.hub.set(Arc::downgrade(&hub)).unwrap();
    hub.set_speaker(speaker.clone());
    hub.open(ffmpeg, &mut project).unwrap();
    (hub, speaker)
}

/// Waits until `holds`, taking the pictures as the window does.
fn until(what: &str, hub: &StudioHub, holds: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    // Polls until it holds
    while !holds() {
        let _ = hub.preview();
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Played from 3 s the sound is that of the timeline from there to its end, each track as loud as in its clip.
/// Covers: [F-RL-LK-14]
#[test]
fn the_preview_sounds_like_the_timeline() {
    // Nothing to test without FFmpeg
    let Some(ffmpeg) = ffmpeg() else { return };
    let (hub, speaker) = open(ffmpeg, Speaker::default());
    hub.seek(3000);
    hub.play(Some(true));
    let heard = || speaker.heard.lock().unwrap().clone();
    until("the whole sound", &hub, || {
        heard().first().is_some_and(|one| one.pcm.len() >= 7 * SECOND)
    });
    let pcm = heard()[0].pcm.clone();
    assert_eq!(pcm.len(), 7 * SECOND);
    let part = |second: usize| &pcm[second * SECOND..(second + 1) * SECOND];
    let levels: Vec<_> = [0, 1, 6]
        .map(|at| (tone(part(at), 440.0), tone(part(at), 880.0)))
        .to_vec();
    eprintln!("440 and 880 Hz after 0, 1 and 6 s: {levels:.3?}");
    // The system is heard all the time, the microphone until its clip ends
    assert!(levels.iter().all(|(system, _)| *system > 0.05), "{levels:?}");
    assert!(
        levels[0].1 > 0.05 && levels[1].1 < 0.002 && levels[2].1 < 0.002,
        "{levels:?}"
    );
}

/// The picture waits for speakers that open slowly: both begin together. Covers: [F-RL-LK-14]
#[test]
fn picture_and_sound_begin_together() {
    // Nothing to test without FFmpeg
    let Some(ffmpeg) = ffmpeg() else { return };
    let slow = Speaker {
        slow: Duration::from_millis(700),
        ..Speaker::default()
    };
    let (hub, speaker) = open(ffmpeg, slow);
    hub.seek(2000);
    hub.play(Some(true));
    let began = || speaker.heard.lock().unwrap().first().and_then(|one| one.began);
    until("the start", &hub, || began().is_some());
    let at = began().unwrap();
    assert!((2000..=2070).contains(&at), "the picture was at {at} ms");
}

/// Pause silences it at once; after a seek it goes on from the new place. Covers: [F-RL-LK-14]
#[test]
fn pause_and_seek_are_heard() {
    // Nothing to test without FFmpeg
    let Some(ffmpeg) = ffmpeg() else { return };
    let live = Speaker {
        live: true,
        ..Speaker::default()
    };
    let (hub, speaker) = open(ffmpeg, live);
    let heard = |number: usize| {
        speaker
            .heard
            .lock()
            .unwrap()
            .get(number)
            .cloned()
            .unwrap_or_default()
    };
    hub.play(Some(true));
    until("the sound", &hub, || heard(0).pcm.len() > SECOND);
    hub.seek(6000);
    until("the sound from 6 s", &hub, || heard(1).pcm.len() > SECOND);
    // The microphone is silent there
    let pcm = heard(1).pcm;
    assert!(tone(&pcm[..SECOND], 440.0) > 0.05 && tone(&pcm[..SECOND], 880.0) < 0.002);
    assert!(heard(0).ended.is_some());
    let asked = Instant::now();
    hub.play(Some(false));
    until("silence", &hub, || heard(1).ended.is_some());
    let took = asked.elapsed();
    assert!(took < Duration::from_millis(300), "{took:?}");
}

/// Two parts after each other are the same sound as one. Matroska keeps times in whole milliseconds, so FFmpeg may begin a part up to
/// that much early or late; apart from the shift every value is the same. Covers: [F-RL-LK-14]
#[test]
fn parts_join_without_a_gap() {
    // Nothing to test without FFmpeg
    let Some(ffmpeg) = ffmpeg() else { return };
    let sound = ExportSound {
        input: recording(),
        tracks: 1,
        pieces: vec![SoundPiece {
            to_ms: 10_000,
            speed: 1.0,
            ..SoundPiece::default()
        }],
        music: Vec::new(),
    };
    // The left channel
    let render = |from, length| -> Vec<i32> {
        let args = build_playback_args(&sound, from, length).unwrap();
        let bytes = Command::new(ffmpeg).args(args).output().unwrap().stdout;
        let frames = bytes.as_chunks::<4>().0.iter();
        frames
            .map(|frame| i32::from(i16::from_le_bytes([frame[0], frame[1]])))
            .collect()
    };
    let whole = render(1000, 4000);
    let (first, second) = (render(1000, 1500), render(2500, 2500));
    assert_eq!(
        (first.len(), second.len(), whole.len()),
        (72_000, 120_000, 192_000)
    );
    let differ = |a: &[i32], b: &[i32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).max().unwrap();
    assert!(differ(&first, &whole) <= 2);
    // One millisecond is 48 values
    let least = (-48_i64..=48)
        .map(|shift| {
            let from = usize::try_from(72_000 + shift).unwrap();
            differ(&second[..119_000], &whole[from..from + 119_000])
        })
        .min()
        .unwrap();
    assert!(least <= 2, "they differ by {least}");
}
