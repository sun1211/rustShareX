//! The export argv (plan v8 K-09; expected values from `Recordly-analysis.md` lines 352-366 and the card).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_ffmpeg::{
    ExportArgsInput, ExportSound, SoundPiece, build_export_args, build_export_sound, tempo_chain,
};

fn sound(tracks: usize) -> ExportSound {
    // Clips {0-2 s at normal speed, 5-6 s at double speed}; the second starts where the first ends
    let piece = |at_ms, from_ms, to_ms, speed| SoundPiece {
        at_ms,
        from_ms,
        to_ms,
        speed,
    };
    ExportSound {
        input: "/r/a.mkv".into(),
        tracks,
        pieces: vec![piece(0, 0, 2000, 1.0), piece(2000, 5000, 6000, 2.0)],
    }
}

fn input(tracks: usize) -> ExportArgsInput {
    ExportArgsInput {
        size: (1280, 720),
        fps: 30,
        duration_ms: 2500,
        sound: sound(tracks),
        output: "/r/a.mp4".into(),
    }
}

/// U-K09-2. Covers: [F-RL-EX-08]
#[test]
fn every_piece_is_cut_sped_up_and_put_in_its_place() {
    assert_eq!(
        build_export_sound(&sound(1)),
        "[1:a:0]atrim=start=0:end=2,asetpts=PTS-STARTPTS,adelay=0:all=1[s0];\
         [1:a:0]atrim=start=5:end=6,asetpts=PTS-STARTPTS,atempo=2,adelay=2000:all=1[s1];\
         [s0][s1]amix=inputs=2:normalize=0:duration=longest,apad[a]"
    );
    // Two tracks give four pieces
    assert!(build_export_sound(&sound(2)).contains("[s0][s1][s2][s3]amix=inputs=4"));
    assert_eq!(build_export_sound(&sound(0)), "");
}

/// One step plays 0.5 to 2 times; other speeds are products. Covers: [F-RL-EX-08]
#[test]
fn a_speed_outside_one_step_is_a_chain() {
    // Normal speed needs no step
    assert_eq!(tempo_chain(1.0), "");
    assert_eq!(tempo_chain(1.5), ",atempo=1.5");
    assert_eq!(tempo_chain(2.0), ",atempo=2");
    assert_eq!(tempo_chain(5.0), ",atempo=2,atempo=2,atempo=1.25");
    assert_eq!(tempo_chain(0.25), ",atempo=0.5,atempo=0.5");
}

/// U-K09-1. Covers: [F-RL-EX-07]
#[test]
fn the_mp4_is_bt709_and_starts_before_it_is_loaded() {
    let args = build_export_args(&input(1)).join(" ");
    let graph = build_export_sound(&sound(1));
    assert_eq!(
        args,
        format!(
            "-y -v error -f rawvideo -pix_fmt rgba -s 1280x720 -r 30 -i pipe:0 -i /r/a.mkv -filter_complex \
             [0:v]scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709[v];{graph} -map [v] -map [a] \
             -c:a aac -b:a 192k -c:v libx264 -preset medium -crf 20 \
             -colorspace bt709 -color_primaries bt709 -color_trc bt709 -t 2.5 -movflags +faststart /r/a.mp4"
        )
    );
    // Without sound the recording is not an input
    let silent = build_export_args(&input(0)).join(" ");
    assert!(
        !silent.contains("/r/a.mkv") && !silent.contains("aac"),
        "{silent}"
    );
}
