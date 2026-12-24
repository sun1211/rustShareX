//! GIF palette filter.
//!
//! Original: `VideoConverter` `palettegen`/`paletteuse`; options `FFmpegOptions.GIF*`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/gif-args.ts`.

/// The `palettegen` + `paletteuse` graph: the palette is generated and applied inside one filter graph.
pub fn build_gif_palette_filter(stats_mode: &str, dither: &str, bayer_scale: f64) -> String {
    // The bayer scale only exists for the bayer dither
    let bayer = if dither == "bayer" {
        format!(":bayer_scale={bayer_scale}")
    } else {
        String::new()
    };
    format!("palettegen=stats_mode={stats_mode}[palette],[0:v][palette]paletteuse=dither={dither}{bayer}")
}

/// `-lavfi "<filter>"` as argv.
pub fn gif_palette_args(stats_mode: &str, dither: &str, bayer_scale: f64) -> Vec<String> {
    vec![
        "-lavfi".to_owned(),
        build_gif_palette_filter(stats_mode, dither, bayer_scale),
    ]
}

/// A GIF to write from a finished video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GifInput {
    /// The video, with the pictures per second and the size of the GIF.
    pub input: String,
    /// Another size, or that of the video.
    pub size: Option<(u32, u32)>,
    /// Colours of the palette, at most 256.
    pub colors: u32,
    /// Smooth between the colours; without it equal parts stay equal, which packs better.
    pub dither: bool,
    /// Start over at the end.
    pub looped: bool,
    /// The file to write.
    pub output: String,
}

/// The arguments for a GIF: the palette of the whole video is found first and applied in the same graph.
pub fn build_gif_args(gif: &GifInput) -> Vec<String> {
    let scale = gif.size.map_or_else(String::new, |(width, height)| {
        format!("scale={width}:{height}:flags=lanczos,")
    });
    // Without dithering equal parts stay equal
    let dither = if gif.dither { "sierra2_4a" } else { "none" };
    // Only what changes is stored again
    let graph = format!(
        "[0:v]{scale}split[a][b];[a]palettegen=max_colors={}:stats_mode=full[p];\
         [b][p]paletteuse=dither={dither}:diff_mode=rectangle",
        gif.colors
    );
    // 0 is for ever, -1 is once
    let looped = if gif.looped { "0" } else { "-1" };
    let words = [
        "-y",
        "-v",
        "error",
        "-nostdin",
        "-i",
        &gif.input,
        "-an",
        "-filter_complex",
        &graph,
    ];
    let end = ["-loop", looped, "-f", "gif", &gif.output];
    words.into_iter().chain(end).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-REC-12] [FS-11-03]
    #[test]
    fn gif_filter_uses_palettegen_and_paletteuse() {
        // Ported: args.test.ts "[F-REC-12][FS-11-03] gif uses palettegen/paletteuse"
        assert_eq!(
            build_gif_palette_filter("diff", "bayer", 3.0),
            "palettegen=stats_mode=diff[palette],[0:v][palette]paletteuse=dither=bayer:bayer_scale=3"
        );
        // Any other dither has no bayer scale
        assert_eq!(
            build_gif_palette_filter("full", "sierra2_4a", 2.0),
            "palettegen=stats_mode=full[palette],[0:v][palette]paletteuse=dither=sierra2_4a"
        );
        assert_eq!(gif_palette_args("full", "sierra2_4a", 2.0)[0], "-lavfi");
    }

    /// Covers: [F-RL-EX-03]
    #[test]
    fn a_gif_from_a_video_has_one_palette() {
        // A full GIF first, a smaller one after it
        let gif = GifInput {
            input: "a.mkv".into(),
            size: None,
            colors: 256,
            dither: true,
            looped: true,
            output: "a.gif".into(),
        };
        assert_eq!(
            build_gif_args(&gif).join(" "),
            "-y -v error -nostdin -i a.mkv -an -filter_complex [0:v]split[a][b];[a]palettegen=max_colors=256:stats_mode=full[p];\
             [b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle -loop 0 -f gif a.gif"
        );
        let small = GifInput {
            size: Some((640, 360)),
            colors: 64,
            dither: false,
            looped: false,
            ..gif
        };
        let args = build_gif_args(&small).join(" ");
        assert!(args.contains("[0:v]scale=640:360:flags=lanczos,split") && args.contains("dither=none"));
        assert!(args.contains("max_colors=64") && args.contains("-loop -1"));
    }
}
