//! The export argv (plan v8 K-09; expected values from `Recordly-analysis.md` lines 352-366 and the card).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_ffmpeg::{
    ExportArgsInput, ExportSound, Music, Packing, SoundPiece, TrackLevel, build_export_args,
    build_export_sound, build_playback_args, build_sound_args, tempo_chain,
};

fn sound(tracks: usize) -> ExportSound {
    // Clips {0-2 s at normal speed, 5-6 s at double speed}; the second starts where the first ends
    let piece = |at_ms, from_ms, to_ms, speed| SoundPiece {
        at_ms,
        from_ms,
        to_ms,
        speed,
        levels: Vec::new(),
    };
    ExportSound {
        input: "/r/a.mkv".into(),
        tracks,
        pieces: vec![piece(0, 0, 2000, 1.0), piece(2000, 5000, 6000, 2.0)],
        music: Vec::new(),
    }
}

fn input(tracks: usize) -> ExportArgsInput {
    ExportArgsInput {
        size: (1280, 720),
        fps: 30,
        duration_ms: 2500,
        sound: sound(tracks),
        packing: Packing::Steady,
        output: "/r/a.mp4".into(),
    }
}

/// U-K09-2. Covers: [F-RL-EX-08]
#[test]
fn every_piece_is_cut_sped_up_and_put_in_its_place() {
    assert_eq!(
        build_export_sound(&sound(1), 2500),
        "[1:a:0]atrim=start=0:end=2,asetpts=PTS-STARTPTS,adelay=0:all=1,apad=whole_dur=2.5[s0];\
         [1:a:0]atrim=start=5:end=6,asetpts=PTS-STARTPTS,atempo=2,adelay=2000:all=1[s1];\
         [s0][s1]amix=inputs=2:normalize=0:duration=longest[a]"
    );
    // Two tracks give four pieces
    assert!(build_export_sound(&sound(2), 2500).contains("[s0][s1][s2][s3]amix=inputs=4"));
    assert_eq!(build_export_sound(&sound(0), 2500), "");
}

/// U-U17-1: two sounds over the recording, one brought to a common loudness. Covers: [F-RL-TL-07][F-RL-EX-08]
#[test]
fn music_is_cut_made_as_loud_as_chosen_and_put_in_its_place() {
    let music = |input: &str, at_ms, volume, normalize| Music {
        input: input.into(),
        at_ms,
        length_ms: 1500,
        volume,
        normalize,
    };
    let mut both = sound(1);
    both.pieces.truncate(1);
    both.music = vec![
        music("/m/a.mp3", 500, 0.5, false),
        music("/m/b.wav", 0, 1.0, true),
    ];
    assert_eq!(
        build_export_sound(&both, 2500),
        "[1:a:0]atrim=start=0:end=2,asetpts=PTS-STARTPTS,adelay=0:all=1,apad=whole_dur=2.5[s0];\
         [2:a:0]atrim=start=0:end=1.5,asetpts=PTS-STARTPTS,volume=0.5,adelay=500:all=1[s1];\
         [3:a:0]atrim=start=0:end=1.5,asetpts=PTS-STARTPTS,loudnorm,aresample=48000,volume=1,adelay=0:all=1[s2];\
         [s0][s1][s2]amix=inputs=3:normalize=0:duration=longest[a]"
    );
    // Over a recording without sound the music is the first input after the pictures
    both.tracks = 0;
    assert!(build_export_sound(&both, 2500).starts_with("[1:a:0]atrim=start=0:end=1.5"));
    let args = build_export_args(&ExportArgsInput {
        sound: both,
        ..input(0)
    });
    let files: Vec<&String> = args
        .iter()
        .zip(args.iter().skip(1))
        .filter(|(a, _)| *a == "-i")
        .map(|(_, b)| b)
        .collect();
    assert_eq!(files, ["pipe:0", "/m/a.mp3", "/m/b.wav"]);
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
    let graph = build_export_sound(&sound(1), 2500);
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

/// The dialog's rate and effort, and the exact file a GIF is made from. Covers: [F-RL-EX-02][F-RL-EX-03]
#[test]
fn the_pictures_are_packed_as_asked() {
    // The same job with another packing each time
    let with = |packing| {
        let input = ExportArgsInput { packing, ..input(0) };
        build_export_args(&input).join(" ")
    };
    let rate = with(Packing::Rate {
        bits: 6_400_000,
        preset: "veryfast",
    });
    assert!(
        rate.contains("-c:v libx264 -preset veryfast -b:v 6400000 -maxrate 9600000 -bufsize 12800000 -color"),
        "{rate}"
    );
    assert_eq!(
        with(Packing::Lossless),
        "-y -v error -f rawvideo -pix_fmt rgba -s 1280x720 -r 30 -i pipe:0 -filter_complex [0:v]format=gbrp[v] -map [v] \
         -c:v ffv1 -t 2.5 /r/a.mp4"
    );
}

/// U-U31-1: the microphone is silent in the second clip only, and quieter in the first one. Covers: [F-RL-LK-14][F-RL-EX-08]
#[test]
fn each_track_of_a_clip_has_its_own_loudness() {
    let level = |volume| TrackLevel {
        volume,
        normalize: false,
    };
    let mut two = sound(2);
    // The tracks are system and microphone
    two.pieces[0].levels = vec![level(1.0), level(0.5)];
    two.pieces[1].levels = vec![level(1.0), level(0.0)];
    let graph = build_export_sound(&two, 2500);
    assert_eq!(
        graph,
        "[1:a:0]atrim=start=0:end=2,asetpts=PTS-STARTPTS,adelay=0:all=1,apad=whole_dur=2.5[s0];\
         [1:a:0]atrim=start=5:end=6,asetpts=PTS-STARTPTS,atempo=2,adelay=2000:all=1[s1];\
         [1:a:1]atrim=start=0:end=2,asetpts=PTS-STARTPTS,volume=0.5,adelay=0:all=1[s2];\
         [s0][s1][s2]amix=inputs=3:normalize=0:duration=longest[a]"
    );
    // The same as a file of its own: the recording is the only input
    let args = build_sound_args(&two, 2500, "/r/s.m4a");
    assert_eq!(args.iter().filter(|arg| *arg == "-i").count(), 1);
    assert!(args.contains(&graph.replace("[1:a", "[0:a")));
    assert_eq!(args.last().unwrap(), "/r/s.m4a");
    // A recording with every track silent is not opened, so music is the first input
    for piece in &mut two.pieces {
        piece.levels = vec![level(0.0), level(0.0)];
    }
    two.music = vec![Music {
        input: "/m/a.mp3".into(),
        at_ms: 0,
        length_ms: 1000,
        volume: 1.0,
        normalize: false,
    }];
    assert!(build_export_sound(&two, 2500).starts_with("[1:a:0]atrim=start=0:end=1,"));
}

/// N-01: from 1 s on, 2 s long: the first piece begins in its middle, the second is cut at the end and plays twice as fast, the music
/// goes on from where it is. Each opens at its own place. Covers: [F-RL-LK-14]
#[test]
fn the_sound_of_the_preview_begins_at_the_playhead() {
    let mut one = sound(1);
    one.pieces[1].to_ms = 9000;
    one.music = vec![Music {
        input: "/m/a.mp3".into(),
        at_ms: 500,
        length_ms: 9000,
        volume: 0.5,
        normalize: false,
    }];
    // 1 s to 3 s of the video
    let args = build_playback_args(&one, 1000, 2000).unwrap().join(" ");
    let inputs = "-ss 1 -t 1 -i /r/a.mkv -ss 5 -t 2 -i /r/a.mkv -ss 0.5 -t 2 -i /m/a.mp3";
    assert!(args.contains(inputs), "{args}");
    let graph = "[0:a:0]asetpts=PTS-STARTPTS,adelay=0:all=1[s0];\
                 [1:a:0]asetpts=PTS-STARTPTS,atempo=2,adelay=1000:all=1[s1];\
                 [2:a:0]asetpts=PTS-STARTPTS,volume=0.5,adelay=0:all=1[s2];\
                 [s0][s1][s2]amix=inputs=3:normalize=0:duration=longest,apad=whole_dur=2[a]";
    assert!(args.contains(graph), "{args}");
    assert!(args.ends_with("-t 2 -ac 2 -ar 48000 -f s16le pipe:1"), "{args}");
}

/// Nothing is started where nothing is heard. Covers: [F-RL-LK-14]
#[test]
fn a_silent_part_of_the_preview_needs_no_process() {
    let mut one = sound(1);
    // The pieces end at 2.5 s
    assert_eq!(build_playback_args(&one, 2500, 1000), None);
    one.pieces[0].levels = vec![TrackLevel {
        volume: 0.0,
        normalize: false,
    }];
    assert_eq!(build_playback_args(&one, 0, 2000), None);
}
