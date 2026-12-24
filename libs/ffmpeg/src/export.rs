//! Argv that encodes finished pictures from standard input together with the sound of the clips.
//!
//! Original: none (deviation X19, plan v8 K-09).

/// The piece of the recording a clip plays, for the sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundPiece {
    /// Where the clip starts on the timeline.
    pub at_ms: i64,
    /// Start of the piece in the recording.
    pub from_ms: i64,
    /// End of the piece in the recording.
    pub to_ms: i64,
    /// Playback speed, above 0.
    pub speed: f64,
}

/// The sound of an export.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportSound {
    /// The recording.
    pub input: String,
    /// How many sound tracks it has; all are kept.
    pub tracks: usize,
    /// The clips that are not muted.
    pub pieces: Vec<SoundPiece>,
}

/// An MP4 to write.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportArgsInput {
    /// Width and height of the pictures, both even.
    pub size: (u32, u32),
    /// Pictures per second.
    pub fps: u32,
    /// Length of the timeline.
    pub duration_ms: i64,
    /// Where the sound comes from.
    pub sound: ExportSound,
    /// The file to write.
    pub output: String,
}

/// Slowest and fastest speed one `atempo` step plays without leaving samples out.
const TEMPO: (f64, f64) = (0.5, 2.0);

/// Milliseconds as FFmpeg's seconds: `1500` gives `1.5`.
fn seconds(ms: i64) -> String {
    (ms as f64 / 1000.0).to_string()
}

/// The `atempo` steps whose product is `speed`; nothing for normal speed.
pub fn tempo_chain(speed: f64) -> String {
    let mut rest = speed;
    let mut steps = String::new();
    // Full steps while one is not enough
    while rest > TEMPO.1 || rest < TEMPO.0 {
        // Too fast goes down in steps of 2, too slow up in steps of 0.5
        let step = if rest > TEMPO.1 { TEMPO.1 } else { TEMPO.0 };
        steps.push_str(&format!(",atempo={step}"));
        rest /= step;
    }
    // Then the remainder
    if rest != 1.0 {
        steps.push_str(&format!(",atempo={rest}"));
    }
    steps
}

/// The graph that puts every piece of every track in its place and sums them into `[a]`; empty without sound.
///
/// Input 1 is the recording. `normalize=0` keeps the levels, `apad` fills the silence after the last piece.
pub fn build_export_sound(sound: &ExportSound) -> String {
    let mut graph = Vec::new();
    // Every track plays the same pieces
    for track in 0..sound.tracks {
        for piece in &sound.pieces {
            graph.push(format!(
                "[1:a:{track}]atrim=start={}:end={},asetpts=PTS-STARTPTS{},adelay={}:all=1[s{}]",
                seconds(piece.from_ms),
                seconds(piece.to_ms),
                tempo_chain(piece.speed),
                piece.at_ms,
                graph.len()
            ));
        }
    }
    // A muted or silent recording has no graph
    if graph.is_empty() {
        return String::new();
    }
    let count = graph.len();
    let labels: String = (0..count).map(|index| format!("[s{index}]")).collect();
    graph.push(format!(
        "{labels}amix=inputs={count}:normalize=0:duration=longest,apad[a]"
    ));
    graph.join(";")
}

/// The arguments: raw RGBA pictures from standard input, BT.709 H.264 and AAC into an MP4 that starts before it is loaded.
pub fn build_export_args(input: &ExportArgsInput) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut add = |parts: &[&str]| args.extend(parts.iter().map(|part| (*part).to_owned()));
    let (width, height) = input.size;
    add(&["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba"]);
    add(&[
        "-s",
        &format!("{width}x{height}"),
        "-r",
        &input.fps.to_string(),
        "-i",
        "pipe:0",
    ]);
    let sound = build_export_sound(&input.sound);
    // The picture is converted with the matrix that the tags below name. Newer FFmpeg versions take the other two tags from the
    // frames and not from the arguments, so `setparams` puts them there
    let picture = "[0:v]scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709[v]";
    // Without sound the recording is not opened
    if sound.is_empty() {
        add(&["-filter_complex", picture, "-map", "[v]"]);
    } else {
        add(&[
            "-i",
            &input.sound.input,
            "-filter_complex",
            &format!("{picture};{sound}"),
        ]);
        add(&["-map", "[v]", "-map", "[a]", "-c:a", "aac", "-b:a", "192k"]);
    }
    add(&["-c:v", "libx264", "-preset", "medium", "-crf", "20"]);
    add(&[
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
    ]);
    add(&[
        "-t",
        &seconds(input.duration_ms),
        "-movflags",
        "+faststart",
        &input.output,
    ]);
    args
}
