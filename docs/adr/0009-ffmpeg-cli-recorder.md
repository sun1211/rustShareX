# 0009 · FFmpeg CLI is the recorder; argv only from `libs/ffmpeg`; FFmpeg source per OS

- **Status:** Proposed
- **Date:** 2026-11-26
- **Card:** R2-10
- **Deciders:** owner (+ agent copilot-cli)

## Context

The original records the screen by running an FFmpeg executable and building its command line in
`ScreenRecordingOptions.GetFFmpegArgs` (Windows: gdigrab/ddagrab and DirectShow). `$TS` kept that design (`$TS` ADRs
0009 and 0018) and added avfoundation (macOS) and x11grab + pulse (Linux) inputs. Convention §0.2 forbids a shell and
allows external programs only through `ProcessRunner` with an argv array built by a library. Spike S3
(`docs/reseach/spikes/S3-ffmpeg.md`) ran on macOS only, so the non-Windows inputs are documented equivalents, not
measured facts. The oracle corpus `fixtures/oracle/ffmpeg/recording-args.json` holds 336 argv cases from `$TS`.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. FFmpeg CLI child process, argv built in `libs/ffmpeg` | Parity with the original; no native link; codecs stay out of our licence; oracle argv comparable byte for byte | Needs a binary on disk; progress comes from a pipe |
| B. Link libav* (`ffmpeg-next`) | In-process frames | C build story on three OSes, GPL/LGPL linking, no parity with the original argv |
| C. Native capture + Rust encoders | No binary | Months of work, not parity |

## Decision

Option A.

- Every FFmpeg argv is produced by `libs/ffmpeg` (`ArgumentBuilder`, never a joined string); user-written arguments
  and custom commands are tokenized once (`split_user_args`, Windows-style quoting, no backslash escapes) and tokens
  such as `$output$` are expanded per element afterwards, so a path with spaces never splits.
- OS differences are data (`CapturePlatform` passed in), not `cfg!` branches. Windows: gdigrab/ddagrab/dshow;
  macOS: avfoundation with a crop filter; Linux: x11grab + pulse. Wayland is out of scope for v1 (as in `$TS` ADR
  0018).
- FFmpeg itself is a user-chosen or downloaded binary (checksum verified, plan D14), never linked and never bundled
  by the build; the recorder checks it with `-version` and the encoder list before first use (`libs/ffmpeg` parsers).
- Intermediate GIF output uses one `-lavfi` graph with `palettegen`/`paletteuse` (as the original), the lossless
  intermediate is x264 ultrafast `-qp 0`.

## Consequences

- Recording cards (R8-01, R8-03) only run argv; a wrong command is fixed in one library and checked against the oracle.
- macOS and Linux inputs stay `partial` until spike S3 is re-run on those systems by the owner.
- Watch: the oracle argv test (`oracle_recording_argv_equal`) must stay at 336/336.
