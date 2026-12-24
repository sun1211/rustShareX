//! Argv that puts a second recording behind a first one.
//!
//! Original: none (deviation X19, plan v8 U-20).

/// One of the two recordings.
#[derive(Clone, Debug, PartialEq)]
pub struct CombinePart {
    /// The file.
    pub input: String,
    /// The names of its sound tracks.
    pub tracks: Vec<String>,
    /// How many pictures of it are taken, at the rate of the first recording. Its last picture and silence fill up what is missing.
    pub frames: u64,
}

/// Two recordings that become one file.
#[derive(Clone, Debug, PartialEq)]
pub struct CombineInput {
    /// The first recording; the result has its size and rate.
    pub first: CombinePart,
    /// The one behind it, fitted into that size with black around it.
    pub second: CombinePart,
    /// Width and height of the first recording.
    pub size: (u32, u32),
    /// Pictures per second of the first recording.
    pub fps: f64,
    /// The file to write.
    pub output: String,
}

/// The size that a picture of `inner` pixels gets inside `outer` without changing its shape.
pub fn fit_inside(inner: (u32, u32), outer: (u32, u32)) -> (u32, u32) {
    let (width, height) = (f64::from(outer.0), f64::from(outer.1));
    let scale = (width / f64::from(inner.0.max(1))).min(height / f64::from(inner.1.max(1)));
    let side = |full: u32| ((f64::from(full) * scale).round() as u32).max(1);
    (side(inner.0).min(outer.0), side(inner.1).min(outer.1))
}

/// The graph of one part: its picture `[v…]` and as many sounds `[a…]` as the result has, all of the same length.
fn part_graph(index: usize, part: &CombinePart, tracks: &[&String], input: &CombineInput) -> String {
    let (width, height) = input.size;
    let (fps, frames) = (input.fps, part.frames);
    let seconds = frames as f64 / fps;
    let mut graph = format!(
        "[{index}:v:0]fps={fps},scale={width}:{height}:force_original_aspect_ratio=decrease,\
         pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p,\
         tpad=stop=-1:stop_mode=clone,trim=end_frame={frames},setpts=PTS-STARTPTS[v{index}]"
    );
    // A track that this part does not have is silent
    for (track, name) in tracks.iter().enumerate() {
        let own = part.tracks.iter().position(|own| own == *name);
        let source = own.map_or_else(
            || "anullsrc=r=48000:cl=stereo".to_owned(),
            |own| format!("[{index}:a:{own}]aresample=48000,aformat=channel_layouts=stereo,apad"),
        );
        graph.push_str(&format!(";{source},atrim=end={seconds}[a{index}_{track}]"));
    }
    graph
}

/// The arguments. The result is encoded a little better than it is seen, because it is edited and encoded again.
pub fn build_combine_args(input: &CombineInput) -> Vec<String> {
    let parts = [&input.first, &input.second];
    let mut names: Vec<&String> = input.first.tracks.iter().collect();
    // The microphone goes on where the microphone was, whatever its number
    names.extend(
        input
            .second
            .tracks
            .iter()
            .filter(|name| !input.first.tracks.contains(name)),
    );
    let tracks = names.len();
    let graphs: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| part_graph(index, part, &names, input))
        .collect();
    let labels = |index: usize| {
        let sounds: String = (0..tracks).map(|track| format!("[a{index}_{track}]")).collect();
        format!("[v{index}]{sounds}")
    };
    let outputs: Vec<String> = std::iter::once("[v]".to_owned())
        .chain((0..tracks).map(|track| format!("[a{track}]")))
        .collect();
    let graph = format!(
        "{};{}{}concat=n=2:v=1:a={tracks}{}",
        graphs.join(";"),
        labels(0),
        labels(1),
        outputs.concat()
    );
    let mut args: Vec<String> = ["-y", "-v", "error", "-nostdin", "-i", &input.first.input]
        .iter()
        .chain(&["-i", &input.second.input, "-filter_complex", &graph])
        .map(|part| (*part).to_owned())
        .collect();
    // Every output of the graph goes into the file
    for output in outputs {
        args.extend(["-map".to_owned(), output]);
    }
    // The editor knows the tracks by their names
    for (track, name) in names.iter().enumerate() {
        args.extend([format!("-metadata:s:a:{track}"), format!("title={name}")]);
    }
    args.extend(
        [
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "16", "-c:a", "aac", "-b:a", "192k", "-f",
            "matroska",
        ]
        .map(str::to_owned),
    );
    args.push(input.output.clone());
    args
}
