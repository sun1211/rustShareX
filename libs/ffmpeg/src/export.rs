//! Argv that encodes finished pictures from standard input together with the sound of the clips.
//!
//! Original: none (deviation X19, plan v8 K-09).

/// How one sound track of a piece sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackLevel {
    /// Loudness, 1 = as it is; at 0 the track is left out.
    pub volume: f64,
    /// Bring it to a common loudness first.
    pub normalize: bool,
}

impl Default for TrackLevel {
    fn default() -> Self {
        Self {
            volume: 1.0,
            normalize: false,
        }
    }
}

/// The piece of the recording a clip plays, for the sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundPiece {
    /// Where the clip starts on the timeline.
    pub at_ms: i64,
    /// Start of the piece in the recording.
    pub from_ms: i64,
    /// End of the piece in the recording.
    pub to_ms: i64,
    /// Playback speed, above 0.
    pub speed: f64,
    /// How each track sounds; a track without an entry sounds as recorded.
    pub levels: Vec<TrackLevel>,
}

impl SoundPiece {
    /// How the track with this number sounds.
    fn level(&self, track: usize) -> TrackLevel {
        self.levels.get(track).copied().unwrap_or_default()
    }
}

/// A sound file over the recording.
#[derive(Clone, Debug, PartialEq)]
pub struct Music {
    /// The file.
    pub input: String,
    /// Where it starts in the video.
    pub at_ms: i64,
    /// How long it is heard, from its beginning.
    pub length_ms: i64,
    /// Loudness, 1 = as it is.
    pub volume: f64,
    /// Bring it to a common loudness first.
    pub normalize: bool,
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
    /// The sounds put over it.
    pub music: Vec<Music>,
}

/// How the pictures are packed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Packing {
    /// H.264 of a steady quality, however large it becomes.
    #[default]
    Steady,
    /// H.264 with so many bits per second.
    Rate {
        /// Bits per second.
        bits: u64,
        /// The effort of the encoder.
        preset: &'static str,
    },
    /// Every pixel as it is, for a file that another step reads.
    Lossless,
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
    /// How the pictures are packed.
    pub packing: Packing,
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

/// The rate every sound is brought to; `loudnorm` answers at a much higher one.
const SAMPLE_RATE: u32 = 48_000;

/// How many inputs of the arguments belong to the recording: one when a piece of it is heard.
fn recording_inputs(sound: &ExportSound) -> usize {
    let heard = |piece: &SoundPiece| (0..sound.tracks).any(|track| piece.level(track).volume > 0.0);
    usize::from(sound.pieces.iter().any(heard))
}

/// The filters that make a sound as loud as chosen; nothing for a sound that stays as it is.
fn loudness(level: TrackLevel) -> String {
    let mut filters = String::new();
    // The common loudness comes before the volume the user chose
    if level.normalize {
        filters.push_str(&format!(",loudnorm,aresample={SAMPLE_RATE}"));
    }
    // Full volume needs no filter
    if level.volume != 1.0 {
        filters.push_str(&format!(",volume={}", level.volume));
    }
    filters
}

/// The graph that puts every piece of every track and all music in its place and sums them into `[a]`; empty without sound.
///
/// Input 1 is the recording when it is heard; the music files follow. `normalize=0` keeps the levels, `apad` fills the first piece
/// with silence up to `duration_ms`. Without that end FFmpeg makes silence for ever, and now and then its scheduler then waits for
/// the pictures without reading them (seen with 9.0.2: 4 of 24 runs never ended).
pub fn build_export_sound(sound: &ExportSound, duration_ms: i64) -> String {
    sound_graph(sound, duration_ms, 1)
}

/// The same with the recording, or the first music file, as input number `first`.
fn sound_graph(sound: &ExportSound, duration_ms: i64, first: usize) -> String {
    let mut graph = Vec::new();
    // Every track plays the same pieces
    for track in 0..sound.tracks {
        for piece in sound
            .pieces
            .iter()
            .filter(|piece| piece.level(track).volume > 0.0)
        {
            graph.push(format!(
                "[{first}:a:{track}]atrim=start={}:end={},asetpts=PTS-STARTPTS{}{},adelay={}:all=1[s{}]",
                seconds(piece.from_ms),
                seconds(piece.to_ms),
                tempo_chain(piece.speed),
                loudness(piece.level(track)),
                piece.at_ms,
                graph.len()
            ));
        }
    }
    let first = first + recording_inputs(sound);
    // Each music file is an input of its own
    for (index, music) in sound.music.iter().enumerate() {
        // The common loudness comes before the volume the user chose
        let loudness = if music.normalize {
            format!(",loudnorm,aresample={SAMPLE_RATE}")
        } else {
            String::new()
        };
        graph.push(format!(
            "[{}:a:0]atrim=start=0:end={},asetpts=PTS-STARTPTS{loudness},volume={},adelay={}:all=1[s{}]",
            first + index,
            seconds(music.length_ms),
            music.volume,
            music.at_ms,
            graph.len()
        ));
    }
    // A muted or silent recording without music has no graph
    if graph.is_empty() {
        return String::new();
    }
    // One piece as long as the video makes the sum as long. After `amix` the silence is lost in FFmpeg 4.4
    if let Some(first) = graph.first_mut() {
        *first = first.replace("[s0]", &format!(",apad=whole_dur={}[s0]", seconds(duration_ms)));
    }
    let count = graph.len();
    let labels: String = (0..count).map(|index| format!("[s{index}]")).collect();
    graph.push(format!(
        "{labels}amix=inputs={count}:normalize=0:duration=longest[a]"
    ));
    graph.join(";")
}

/// The encoder of the pictures.
fn packing_args(packing: Packing) -> Vec<String> {
    let words = |text: &str| text.split(' ').map(str::to_owned).collect();
    // One encoder per kind
    match packing {
        Packing::Steady => words("-c:v libx264 -preset medium -crf 20"),
        // Moving parts may take one and a half times the rate for two seconds
        Packing::Rate { bits, preset } => words(&format!(
            "-c:v libx264 -preset {preset} -b:v {bits} -maxrate {} -bufsize {}",
            bits * 3 / 2,
            bits * 2
        )),
        Packing::Lossless => words("-c:v ffv1"),
    }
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
    let sound = build_export_sound(&input.sound, input.duration_ms);
    // The picture is converted with the matrix that the tags below name. Newer FFmpeg versions take the other two tags from the
    // frames and not from the arguments, so `setparams` puts them there
    let is_exact = input.packing == Packing::Lossless;
    // A file for the next step keeps red, green and blue
    let picture = if is_exact {
        "[0:v]format=gbrp[v]"
    } else {
        "[0:v]scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709[v]"
    };
    // Without sound no further file is opened
    if sound.is_empty() {
        add(&["-filter_complex", picture, "-map", "[v]"]);
    } else {
        // A recording that is not heard stays closed
        if recording_inputs(&input.sound) > 0 {
            add(&["-i", &input.sound.input]);
        }
        // In the order of the graph
        for music in &input.sound.music {
            add(&["-i", &music.input]);
        }
        add(&["-filter_complex", &format!("{picture};{sound}")]);
        add(&["-map", "[v]", "-map", "[a]", "-c:a", "aac", "-b:a", "192k"]);
    }
    args.extend(packing_args(input.packing));
    let mut add = |parts: &[&str]| args.extend(parts.iter().map(|part| (*part).to_owned()));
    // Only a video says how its colours are meant and has its index at the beginning
    if !is_exact {
        add(&[
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
        ]);
    }
    add(&["-t", &seconds(input.duration_ms)]);
    // A lossless file is read by the next step only
    if !is_exact {
        add(&["-movflags", "+faststart"]);
    }
    add(&[&input.output]);
    args
}

/// The arguments that write `length_ms` of the sound from `from_ms` on as raw PCM (signed 16 bits, stereo, 48 kHz) to standard output;
/// `None` when it is silent there. Each piece is an input of its own that starts where it is heard, so that a late place in a long
/// recording is there as fast as an early one.
pub fn build_playback_args(sound: &ExportSound, from_ms: i64, length_ms: i64) -> Option<Vec<String>> {
    let until = from_ms + length_ms;
    // Input arguments and the filters of each sound that is heard in this part
    let mut inputs: Vec<[String; 6]> = Vec::new();
    let mut graph: Vec<String> = Vec::new();
    let mut add = |file: &str, track: usize, (start, end): (i64, i64), filters: String, at_ms: i64| {
        let words = ["-ss", &seconds(start), "-t", &seconds(end - start), "-i", file];
        inputs.push(words.map(str::to_owned));
        let index = graph.len();
        graph.push(format!(
            "[{index}:a:{track}]asetpts=PTS-STARTPTS{filters},adelay={}:all=1[s{index}]",
            (at_ms - from_ms).max(0)
        ));
    };
    // Every track plays the same pieces
    for track in 0..sound.tracks {
        for piece in &sound.pieces {
            let level = piece.level(track);
            // From the time of the video to that of the recording
            let source =
                |time: i64| piece.from_ms + ((time - piece.at_ms) as f64 * piece.speed).round() as i64;
            let start = source(from_ms).max(piece.from_ms);
            let end = source(until).min(piece.to_ms);
            // Silent, over already or not yet there
            if level.volume <= 0.0 || end <= start {
                continue;
            }
            let filters = tempo_chain(piece.speed) + &loudness(level);
            add(&sound.input, track, (start, end), filters, piece.at_ms);
        }
    }
    // Music runs with the clock of the video
    for music in &sound.music {
        let start = (from_ms - music.at_ms).max(0);
        let end = (until - music.at_ms).min(music.length_ms);
        // Over already or not yet there
        if end <= start {
            continue;
        }
        let level = TrackLevel {
            volume: music.volume,
            normalize: music.normalize,
        };
        add(&music.input, 0, (start, end), loudness(level), music.at_ms);
    }
    // Silence needs no process
    if graph.is_empty() {
        return None;
    }
    let count = graph.len();
    let labels: String = (0..count).map(|index| format!("[s{index}]")).collect();
    let length = seconds(length_ms);
    graph.push(format!(
        "{labels}amix=inputs={count}:normalize=0:duration=longest,apad=whole_dur={length}[a]"
    ));
    let mut args: Vec<String> = ["-v", "error", "-nostdin"].map(str::to_owned).to_vec();
    args.extend(inputs.into_iter().flatten());
    args.extend(["-filter_complex".to_owned(), graph.join(";")]);
    let rate = SAMPLE_RATE.to_string();
    let output = [
        "-map", "[a]", "-t", &length, "-ac", "2", "-ar", &rate, "-f", "s16le", "pipe:1",
    ];
    args.extend(output.map(str::to_owned));
    Some(args)
}

/// The arguments that write only the sound, `duration_ms` long, as AAC.
pub fn build_sound_args(sound: &ExportSound, duration_ms: i64, output: &str) -> Vec<String> {
    let graph = sound_graph(sound, duration_ms, 0);
    let recording = (recording_inputs(sound) > 0).then_some(&sound.input);
    let mut args: Vec<String> = ["-y", "-v", "error", "-nostdin"].map(str::to_owned).to_vec();
    // In the order of the graph
    for input in recording
        .into_iter()
        .chain(sound.music.iter().map(|music| &music.input))
    {
        args.extend(["-i".to_owned(), input.clone()]);
    }
    let length = seconds(duration_ms);
    args.extend(
        [
            "-filter_complex",
            &graph,
            "-map",
            "[a]",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-t",
            &length,
            "-f",
            "ipod",
            output,
        ]
        .map(str::to_owned),
    );
    args
}
