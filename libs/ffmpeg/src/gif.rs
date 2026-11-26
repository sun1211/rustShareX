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
}
