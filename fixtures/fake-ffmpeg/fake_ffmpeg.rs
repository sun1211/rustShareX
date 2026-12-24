//! Fake FFmpeg for the recording tests (`FakeProcessRunner` stand-in as a real binary), built by
//! `cargo xtask fixtures build-fake-ffmpeg` into `target/fake-ffmpeg/ffmpeg`.
//!
//! Original: none. Ported from: `$TS fixtures/fake-ffmpeg/ffmpeg` (a Node script); behaviour table in
//! `fixtures/fake-ffmpeg/BEHAVIOUR.md`.

use std::io::{Read, Write};
use std::time::{Duration, Instant};

/// Escapes one argv entry as a JSON string.
fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    // Escape quotes, backslashes and control characters as JSON requires.
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Value following `flag` in argv.
fn after<'a>(argv: &'a [String], flag: &str) -> Option<&'a str> {
    argv.iter().position(|a| a == flag).and_then(|i| argv.get(i + 1)).map(String::as_str)
}

/// True when `path` looks like a media or list file (a join or an encode of an existing file).
fn is_file_input(argv: &[String]) -> bool {
    // `-f concat` is a join; otherwise the input extension decides.
    if let Some(format) = after(argv, "-f") {
        return format == "concat";
    }
    let input = after(argv, "-i").unwrap_or("").to_ascii_lowercase();
    [".mp4", ".mkv", ".webm", ".avi", ".mov", ".txt"].iter().any(|ext| input.ends_with(ext))
}

/// True when the screen is the input, whatever the OS calls it.
fn is_recording(argv: &[String]) -> bool {
    let screens = ["avfoundation", "gdigrab", "x11grab", "lavfi"];
    argv.windows(2).any(|w| w[0] == "-f" && screens.contains(&w[1].as_str()))
}

/// Becomes the program at `path`, so that its input, output and end are those of this process.
fn become_program(path: &str, argv: &[String]) -> ! {
    let mut command = std::process::Command::new(path);
    command.args(argv);
    #[cfg(unix)]
    let error = std::os::unix::process::CommandExt::exec(&mut command);
    // Windows has no such call: this process waits and passes the result on
    #[cfg(not(unix))]
    let error = match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => error,
    };
    eprintln!("{path}: {error}");
    std::process::exit(1)
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // The log lives in the app's personal folder so each launch has its own.
    if let Ok(folder) = std::env::var("SHAREX_PERSONAL_FOLDER") {
        let line = format!("[{}]\n", argv.iter().map(|a| json_string(a)).collect::<Vec<_>>().join(","));
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(std::path::Path::new(&folder).join("fake-ffmpeg.log"))
        {
            let _ = file.write_all(line.as_bytes());
        }
    }
    // With a real FFmpeg only the recording is played: everything else, such as joining, decoding and encoding, is real.
    let media = std::env::var("FAKE_FFMPEG_MEDIA").ok();
    if let Ok(real) = std::env::var("FAKE_FFMPEG_REAL")
        && !is_recording(&argv)
    {
        become_program(&real, &argv);
    }
    let devices = std::env::var("FAKE_FFMPEG_DEVICES").is_ok_and(|v| v == "1");
    let has = |flag: &str| argv.iter().any(|a| a == flag);
    // The version probe: what the app parses to accept the binary.
    if has("-version") {
        println!("ffmpeg version 6.1.1-fake Copyright (c) 2000-2023 the FFmpeg developers");
        return;
    }
    // The encoder listing offers the macOS hardware H.264 encoder when devices are enabled.
    if has("-encoders") && devices {
        println!(" V....D libx264              H.264\n V....D h264_videotoolbox   VideoToolbox H.264 Encoder");
        return;
    }
    // The device listing mimics avfoundation and ends in an error exit, as FFmpeg's listing does.
    if has("-list_devices") && devices {
        let line = |text: &str| eprintln!("[AVFoundation indev @ 0x7f] {text}");
        line("AVFoundation video devices:");
        line("[0] Test Camera");
        line("[1] Capture screen 0");
        line("AVFoundation audio devices:");
        line("[0] Test Microphone");
        line("[1] BlackHole 2ch");
        std::process::exit(1);
    }
    // Listings without devices print an empty line; `-encoders` succeeds, the others fail.
    if has("-list_devices") || has("-encoders") || has("-sources") {
        println!();
        std::process::exit(if has("-encoders") { 0 } else { 1 });
    }
    // The live preview of a camera: raw pictures of one colour at 15 a second until nobody reads them.
    if argv.windows(2).any(|w| w[0] == "-f" && w[1] == "rawvideo") && !is_file_input(&argv) {
        // `...,crop=W:H,...` of the filter is the size of the pictures
        let size = after(&argv, "-vf").and_then(|f| f.split("crop=").nth(1)).unwrap_or("2:2");
        let sides: Vec<usize> = size.split([':', ',']).take(2).filter_map(|s| s.parse().ok()).collect();
        let picture = [200u8, 100, 50, 255].repeat(sides.iter().product());
        while std::io::stdout().write_all(&picture).is_ok() {
            std::thread::sleep(Duration::from_millis(66));
        }
        return;
    }
    let Some(output) = argv.last().cloned() else { std::process::exit(1) };
    // A Studio recording writes the camera into a second file: every output stands behind a `-y`, except in the argv of
    // the thumbnailer, whose only output is the last argument.
    let mut outputs: Vec<String> = argv.windows(2).filter(|w| w[0] == "-y").map(|w| w[1].clone()).collect();
    if !outputs.contains(&output) {
        outputs.push(output);
    }
    let write_outputs = || {
        for path in &outputs {
            // The recording a test wants to see, or a file that only exists
            let _ = match &media {
                Some(media) => std::fs::copy(media, path).map(drop),
                None => std::fs::write(path, "fake media"),
            };
        }
    };
    // A file input (join list or intermediate to encode) is converted at once.
    if is_file_input(&argv) {
        eprintln!("frame=   10 fps=0.0 q=0.0 size=       1kB time=00:00:00.50 bitrate=   1kbits/s");
        write_outputs();
        return;
    }
    // A recording: the output exists from the start so a killed process still leaves a file, then
    // progress is printed every 100 ms until `q` arrives or `-t` runs out.
    write_outputs();
    let limit = after(&argv, "-t").and_then(|s| s.parse::<f64>().ok()).map(Duration::from_secs_f64);
    // Raw PCM piped into `-i pipe:0` can contain 0x71 by chance, so it is never a command.
    let stdin_is_audio = argv.windows(2).any(|w| w[0] == "-i" && w[1] == "pipe:0");
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 256];
        // Read stdin until it closes; a `q` byte stops a recording without piped audio.
        while let Ok(n) = std::io::stdin().read(&mut buf) {
            if n == 0 {
                break;
            }
            if !stdin_is_audio && buf[..n].contains(&b'q') {
                let _ = tx.send(());
                break;
            }
        }
    });
    let start = Instant::now();
    let mut frame = 0u32;
    loop {
        // `q` on stdin or the time limit finishes the file and exits 0, as FFmpeg does.
        let quit = match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(()) => true,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => false,
            // Stdin closed without `q`: keep the 100 ms cadence and wait for the limit or a signal.
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(Duration::from_millis(100));
                false
            }
        };
        if quit || limit.is_some_and(|l| start.elapsed() >= l) {
            write_outputs();
            return;
        }
        frame += 3;
        // The real FFmpeg goes on recording when nobody reads its messages any more
        let _ = writeln!(
            std::io::stderr(),
            "frame={frame:>5} fps=30 q=0.0 size=       1kB time=00:00:0{}.00 bitrate=   1kbits/s",
            (frame / 30).min(9)
        );
    }
}
