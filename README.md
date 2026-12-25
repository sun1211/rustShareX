<h1 align="center">ShareX (Rust)</h1>

<p align="center">
  <b>Capture, record, edit and share your screen, in one small native app.</b><br>
  A Rust rewrite of <a href="https://github.com/ShareX/ShareX">ShareX</a> with a Studio that turns recordings into polished videos
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue"></a>
  <img alt="Rust 1.100" src="https://img.shields.io/badge/rust-1.100-b7410e">
  <img alt="Platform: macOS 12+" src="https://img.shields.io/badge/platform-macOS%2012%2B-lightgrey">
  <img alt="Tray memory: 25 MB" src="https://img.shields.io/badge/tray%20memory-25%20MB-brightgreen">
</p>

<p align="center">
  <img src="docs/images/studio-zoom.png" alt="The Studio: a screen recording with zoom, camera bubble, caption and timeline" width="860">
</p>

ShareX lives in the menu bar. A hotkey captures a region, a window or the whole screen, or records it as video or GIF; the result can be
edited, saved, copied and uploaded in one go. This version is written from scratch in Rust: one process, no browser engine inside, and
close to nothing used while it waits.

> [!IMPORTANT]
> **It works on macOS only for now.** It builds on Windows and Linux, but capture, hotkeys and everything else that needs the system are
> not implemented there yet. There is no download yet either: you build it yourself, which takes two commands.

## Contents

[Features](#features) · [Screenshots](#screenshots) · [Resource use](#resource-use) · [Requirements](#requirements) ·
[Clone and build](#clone-and-build) · [First start](#first-start) · [Status](#status) · [Contributing](#contributing) · [License](#license)

## Features

- **Capture:** region, window, monitor, full screen, last region, scrolling capture and automatic capture at an interval.
- **Record:** screen as video or GIF, with system sound and microphone; pause and resume.
- **Studio:** record, then make it look good. Zooms that follow your clicks, a smooth enlarged cursor, camera bubble, backgrounds, motion
  blur, clips and speed on a timeline, texts, arrows and blur. Exports MP4 up to 4K, or GIF. Opens Recordly projects.
- **Captions from speech:** made on your computer with whisper.cpp; the sound is not sent anywhere. Exports `.srt` and `.vtt`.
- **Image editor:** shapes, arrows, steps, text, speech balloons, blur, pixelate, magnify, spotlight, smart eraser, crop, cut out,
  image effects and beautify.
- **Upload:** Imgur, Amazon S3, Google Drive, Dropbox, OneDrive, FTP, Pastebin, Gist, YouTube and many more, link shorteners, and your own
  service through ShareX custom uploaders.
- **Workflows:** choose what happens after a capture and after an upload, with own hotkeys and settings for each.
- **Tools:** OCR, QR codes, color picker, ruler, pin to screen, background remover, image combiner, splitter and converter, video
  converter and trimmer, GIF trimmer, hash check, metadata, folder index and more.
- **History** with search, tags and favorites, and a **command-line tool** (`sharex-cli`).
- **Your captures are safe:** each one is written to disk before it is edited or uploaded. Passwords and tokens go into the system
  keychain, not into settings files.
- Dark and light theme. The interface has 28 translations; the Studio is in English only so far.

## Screenshots

Pictures of the real app with made-up sample content.

**Image editor:** mark what matters, hide what is private.

![Image editor with a rectangle, an arrow and a numbered step](docs/images/image-editor.png)

**Studio export:** MP4 or GIF, up to 4K; "Save and run tasks" also uploads it.

![Export dialog of the Studio](docs/images/studio-export.png)

**Main window:** every job one click away; captures appear as thumbnails.

![Main window with the menu and the hotkeys](docs/images/main-window.png)

## Resource use

An app that waits in the menu bar all day should cost almost nothing. Compared with the first complete Rust version (December 19, 2026):

| Release build, Apple M1 | Before | Now | Change |
|---|---|---|---|
| Memory in the menu bar | 74 MB | **25 MB** | −66 % |
| Memory with the main window open | 72 MB | **46 MB** | −36 % |
| CPU while idle | 0.11 % | **0 %** | |
| Wake-ups per second while idle | 1.6 | **0** | |
| Threads while idle | 20 | **9** | −55 % |
| Hotkey to capture overlay | 247 ms | **90 ms** | −64 % |
| Open the window again | 145 ms | **57 ms** | −61 % |
| Start to main window | 310 ms | **255 ms** | −18 % |
| Start to menu bar icon | 266 ms | **223 ms** | −16 % |
| Size of the program | 54.5 MB | **45.3 MB** | −17 % |

**How:** window, graphics and interface are built only when a window is needed and released 60 seconds after the last one closes; nothing
polls while idle ([design](docs/adr/0024-ui-stack-on-demand.md)). For comparison, the older Electron version was noted at about 240 MB
in the menu bar (an earlier figure, not measured again).

**How it was measured:** the values before are medians of 3 to 20 runs on a quiet Mac with one display. The values now are from December 25
with two displays while other work ran: idle values from one run, starts as medians of 5; the hotkey value is from the day before. Start to menu bar and program
size still miss our own limits of 200 ms and 38 MB. Recording, exporting and editing need more, for example up to about 370 MB during a Full HD export.

**Measure it yourself** (quit ShareX first):

```sh
cargo xtask resource --report          # builds the release app, measures about 7 minutes, prints a table
cargo xtask resource --report --full   # more runs and longer windows, about 45 minutes
```

The report is written to `target/resource-report/report.md`.

## Requirements

| Needed for | What | How to get it |
|---|---|---|
| Running | macOS 12 or newer (tested on macOS 27, Apple silicon) | |
| Building | Xcode command line tools | `xcode-select --install` |
| Building | Rust through rustup; the right version (1.100) is installed by itself | [rustup.rs](https://rustup.rs) |
| Building the `.app`, speech captions | CMake | `brew install cmake` |
| Recording, Studio, video tools | FFmpeg | `brew install ffmpeg`, or let ShareX download it when it is needed |

The build downloads its libraries, so it needs an internet connection the first time and several gigabytes of free disk space.

## Clone and build

```sh
git clone -b rust_migrate https://github.com/sun1211/shareX_new.git
cd shareX_new
```

**Build and run** with plain Cargo:

```sh
cargo build --release -p sharex-desktop
./target/release/sharex-desktop
```

**Or make a macOS app** with icon, browser helper and speech program inside:

```sh
cargo xtask package
open target/package/ShareX.app
```

You can drag `ShareX.app` into Applications. It is signed for your own Mac only; other Macs refuse it until there is a signed release.

| Other common builds | Command |
|---|---|
| Debug build and run | `cargo run -p sharex-desktop` |
| Try it without touching your ShareX data | `cargo run -p sharex-desktop -- -sandbox -NoHotkeys` |
| Command-line tool | `cargo run -p sharex-cli -- --help` |
| Add speech captions to a plain Cargo build | `cargo xtask whisper` after the release build |
| Run the tests | `cargo test --workspace` |

## First start

1. ShareX opens its main window and stays in the menu bar when you close it.
2. macOS asks for permissions when a feature needs them. **Screen Recording** is needed for every capture; **Accessibility** for clicks in
   Studio recordings and for detecting windows; **Camera** and **Microphone** only if you record them. Restart ShareX if macOS says so.
3. The hotkeys are listed in the main window; change them under **Hotkey settings**.

Settings, history and captures are in `~/Documents/ShareX`; set `SHAREX_PERSONAL_FOLDER` to use another folder. After a new build macOS may
ask for the permissions again, because the signature changed.

## Status

Development version, used and tested on one Apple silicon Mac.

- **macOS:** all features above are built. Not yet tried by hand: a Studio recording with a real camera, and the permission dialog of
  the Studio. Intel Macs are untested. The upload services are tested with recorded answers, not with an account at each service.
- **Known problem:** a few menu icons can be missing while a second ShareX window is open.
- **Windows and Linux:** not usable yet, see the note at the top.
- **Not there yet:** a signed download and automatic updates.

Test results: [`E2E-REPORT.md`](apps/desktop/tests/e2e/E2E-REPORT.md). Studio in detail: [`REPORT.md`](docs/plan/v8/REPORT.md).

## Contributing

Start with [`docs/development.md`](docs/development.md): commands, tests and layout of the code. The rules are in
[`docs/convention.md`](docs/convention.md), the design in [`docs/architect.md`](docs/architect.md), and [`docs/README.md`](docs/README.md)
lists all documents. Run `cargo xtask ci` before you send a change.

## Credits

- [ShareX](https://github.com/ShareX/ShareX) by the ShareX Team: the original for Windows, whose behaviour this app reproduces. This is an
  independent project, not an official ShareX release.
- [Recordly](https://github.com/webadderallorg/Recordly): the model for the Studio. No code was copied.
- [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [egui](https://github.com/emilk/egui), [Skia](https://skia.org) and
  [FFmpeg](https://ffmpeg.org).

## License

[GPL-3.0-only](LICENSE), like the original. Notices of included software: [`NOTICE`](NOTICE).
