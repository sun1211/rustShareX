# Fake FFmpeg: behaviour table

Source: `$TS fixtures/fake-ffmpeg/ffmpeg` (6f1119d1), ported to `fake_ffmpeg.rs`; build with
`cargo xtask fixtures build-fake-ffmpeg` (output `target/fake-ffmpeg/ffmpeg`). `FakeProcessRunner` (R1-11) scripts the
same runs without a process; this binary is for the recording E2E (R8).

| Invocation (argv contains) | Environment | stdout / stderr | Exit | Side effect |
|---|---|---|---|---|
| any | `SHAREX_PERSONAL_FOLDER=<dir>` | — | — | appends the argv as one JSON array line to `<dir>/fake-ffmpeg.log` |
| no screen as input (`-f avfoundation`, `gdigrab`, `x11grab`, `lavfi`) | `FAKE_FFMPEG_REAL=<ffmpeg>` | those of the real FFmpeg | its own | becomes the real FFmpeg with the same argv (Studio flows, plan v8 I-02) |
| a recording | `FAKE_FFMPEG_MEDIA=<file>` | as below | 0 | writes a copy of `<file>` instead of `fake media` |
| `-version` | — | stdout `ffmpeg version 6.1.1-fake Copyright (c) 2000-2023 the FFmpeg developers` | 0 | — |
| `-encoders` | `FAKE_FFMPEG_DEVICES=1` | stdout `libx264` and `h264_videotoolbox` lines | 0 | — |
| `-list_devices` | `FAKE_FFMPEG_DEVICES=1` | stderr avfoundation listing: camera `[0] Test Camera`, `[1] Capture screen 0`, audio `[0] Test Microphone`, `[1] BlackHole 2ch` | 1 | — |
| `-list_devices`, `-encoders`, `-sources` | no devices | stdout empty line | `-encoders` 0, others 1 | — |
| file input (`-f concat`, or `-i *.mp4/.mkv/.webm/.avi/.mov/.txt`) | — | stderr one `frame=   10 …` line | 0 | writes `fake media` to the last argument |
| `-f rawvideo` from a device (the camera preview, plan v8 U-09) | — | stdout pictures of one colour in the `crop=W:H` size, 15 a second | killed, or 0 when nobody reads | — |
| anything else (a recording) | — | stderr `frame=… time=…` line every 100 ms | 0 on stop | writes `fake media` to the last argument |
| recording, stdin receives `q` | — | — | 0 | rewrites the output and exits (ignored when argv has `-i pipe:0`: raw audio) |
| several outputs, each after a `-y` (Studio, plan v8 K-04) | — | — | 0 | writes `fake media` to each of them |
| recording, nobody reads stderr or stdin was closed (the app was killed) | — | — | — | goes on, as the real one does (checked with FFmpeg 9.0.2, plan v8 N-02) |
| recording with `-t <s>` | — | — | 0 | finishes by itself after `<s>` seconds |

Deviation from `$TS`: the Rust binary writes the output file when the recording starts (std has no signal handler for
SIGINT, so a recording stopped by SIGINT still leaves a file). The `$TS` script wrote it on SIGINT. Tests that stop by
SIGINT assert the file exists, which holds in both.
