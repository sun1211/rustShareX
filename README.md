<h1 align="center">ShareX (Rust)</h1>

<h3 align="center">Screen capture, file sharing and productivity tool</h3>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue"></a>
  <img alt="Version 0.1.0" src="https://img.shields.io/badge/version-0.1.0-brightgreen">
  <img alt="Rust 1.100" src="https://img.shields.io/badge/rust-1.100-b7410e">
  <img alt="Platform: macOS 12+" src="https://img.shields.io/badge/platform-macOS%2012%2B-lightgrey">
</p>

<p align="center">
  <img src="docs/images/region-capture.jpg" alt="Region capture: a selected area with a rectangle, an arrow and a step number drawn on the screen" width="900">
</p>

ShareX captures any part of your screen, lets you mark it, and saves, copies or uploads it in one go. It waits in the menu bar and starts with a
hotkey. This is a native version of [ShareX](https://github.com/ShareX/ShareX), written from scratch in Rust: one small process that uses
25 MB of memory and no CPU while it waits. It is free, open source, has no advertisements and needs no account.

> [!IMPORTANT]
> **Version 0.1.0 works on macOS only.** It builds on Windows and Linux, but capture, hotkeys and everything else that needs the system
> are not implemented there yet.

## Contents

[Features](#features) · [Screenshots](#screenshots) · [Resource use](#resource-use) · [Requirements](#requirements) ·
[Clone and build](#clone-and-build) · [Test and benchmark](#test-and-benchmark) · [First start](#first-start) · [Status](#status) · [License](#license)

## Features

### Screen capture

| Method | What it captures |
|---|---|
| **Region** | Any area you drag, with a magnifier and pixel coordinates |
| **Window** | The active window, or the one you point at |
| **Monitor** | The monitor in use, or one you choose |
| **Full screen** | All monitors |
| **Last region** | The same area again, without selecting it |
| **Custom region** | A fixed area from your settings |
| **Scrolling capture** | A long page or list, scrolled and joined into one picture |
| **Auto capture** | A region or the screen again and again, at an interval you set |

Draw on the screen **before** you capture: rectangle, ellipse, arrow, line, freehand, text, step numbers, blur, pixelate and highlight. You can
also set a delay and choose if the cursor is in the picture. Point at a window and it is framed; a click captures it.

### Image editor

Mark what matters and hide what is private: shapes, arrows, text, speech balloons, step numbers, emojis, images, highlight, blur, pixelate, magnify,
spotlight, smart eraser, crop and cut out, plus image effects and a beautifier with backgrounds and shadows.

### After capture and upload

Choose once what happens after each capture. ShareX then does it by itself: copy, save, edit, add effects, pin to the screen, print, recognize text, scan QR codes, run your own
programs, upload.

- **Upload** images, text, files, folders, the clipboard or a URL to Imgur, Amazon S3, Google Drive, Google Cloud Storage, Azure, Backblaze B2, Dropbox,
  OneDrive, Box, FTP, Pastebin, Gist, YouTube and many more, or to your own service with ShareX custom uploaders.
- **After the upload:** copy or open the link, shorten it, or show it as a QR code.
- **History** of all captures and uploads, with search, tags, favorites and statistics.
- **Safe:** each capture is on disk before it is edited or uploaded. Passwords and tokens are kept in the macOS keychain.

### Tools

| Group | Tools |
|---|---|
| **Screen** | Color picker, screen color picker, ruler, pin to screen, mouse highlighter |
| **Images** | Editor, effects, beautifier, background remover, combiner, splitter, comparer, converter, resizer, watermark, thumbnailer, viewer, icon converter |
| **Video** | Converter, trimmer, thumbnailer, player, animated GIF maker and trimmer |
| **Data** | Text recognition (OCR), QR code, hash check, metadata, folder index, image analysis |
| **System** | Clipboard viewer, inspect window, borderless window, monitor test, network monitor |

### Workflows and hotkeys

Give every job its own hotkey, and every hotkey its own settings: for example "capture a region, blur it, upload it, copy the link".

### Screen recording and Studio

Beside screenshots, ShareX records the screen as **video or GIF**, with system sound and microphone, pause and resume.

The **Studio** is an addition of this version. It turns a recording into a finished video: zooms that follow your clicks, a smooth cursor, camera
bubble, backgrounds, texts, speed changes and cuts on a timeline. Captions can be made from speech on your own computer. It exports MP4 up to 4K, or GIF.

## Screenshots

The real app with made-up sample content. Click a picture to enlarge it.

<table>
  <tr>
    <td width="50%" valign="top"><b>Region capture: point at a window to capture it</b><br><a href="docs/images/region-window.jpg"><img src="docs/images/region-window.jpg" alt="Region capture: point at a window to capture it"></a></td>
    <td width="50%" valign="top"><b>Capture menu</b><br><a href="docs/images/capture-menu.png"><img src="docs/images/capture-menu.png" alt="Capture menu"></a></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><b>Main window with the latest captures</b><br><a href="docs/images/main-window.png"><img src="docs/images/main-window.png" alt="Main window with the latest captures"></a></td>
    <td width="50%" valign="top"><b>Image editor</b><br><a href="docs/images/image-editor.png"><img src="docs/images/image-editor.png" alt="Image editor"></a></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><b>After capture tasks</b><br><a href="docs/images/after-capture.png"><img src="docs/images/after-capture.png" alt="After capture tasks"></a></td>
    <td width="50%" valign="top"><b>Tools</b><br><a href="docs/images/tools.png"><img src="docs/images/tools.png" alt="Tools"></a></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><b>Color picker</b><br><a href="docs/images/color-picker.png"><img src="docs/images/color-picker.png" alt="Color picker"></a></td>
    <td width="50%" valign="top"><b>Hotkeys</b><br><a href="docs/images/hotkeys.png"><img src="docs/images/hotkeys.png" alt="Hotkeys"></a></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><b>Studio: zoom, camera bubble, caption and timeline</b><br><a href="docs/images/studio-zoom.png"><img src="docs/images/studio-zoom.png" alt="Studio: zoom, camera bubble, caption and timeline"></a></td>
    <td width="50%" valign="top"><b>Studio: export</b><br><a href="docs/images/studio-export.png"><img src="docs/images/studio-export.png" alt="Studio: export"></a></td>
  </tr>
</table>

## Resource use

Release build on an Apple M1, macOS 27, measured on December 25, 2026:

| What | Measured |
|---|---|
| Memory in the menu bar | **25 MB** |
| Memory with the main window open | **46 MB** |
| CPU while idle | **0 %** |
| Wake-ups per second while idle | **0** |
| Threads while idle | 9 |
| Hotkey to capture overlay | 90 ms |
| Open the window again | 57 ms |
| Start to main window | 255 ms |
| Start to menu bar icon | 223 ms |
| CPU time in the first 5 seconds | 0.19 s |
| Size of the program | 45 MB |

Starts are medians of 5, idle values are from one run of a minute, and other work ran on the Mac meanwhile; the hotkey value (median of 10) is from the day before.
Editing, recording and exporting need more, for example up to about 370 MB during a Full HD export. Window and graphics are built only when needed and
released 60 seconds after the last window closes.

**Measure it yourself** (quit ShareX first):

```sh
cargo xtask resource --report    # builds the release app, measures about 7 minutes, prints the table
```

## Requirements

| Needed for | What | How to get it |
|---|---|---|
| Running | macOS 12 or newer (tested on macOS 27, Apple silicon) | |
| Building | Xcode command line tools | `xcode-select --install` |
| Building | Rust through rustup; the right version (1.100) is installed by itself | [rustup.rs](https://rustup.rs) |
| Building the `.app`, speech captions | CMake | `brew install cmake` |
| Screen recording, Studio, video tools | FFmpeg | `brew install ffmpeg`, or let ShareX download it when it is needed |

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

## Test and benchmark

**Tests**

| What | Command |
|---|---|
| All unit and integration tests | `cargo test --workspace` |
| Integration tests only | `cargo test --workspace --test '*'` |
| Unit tests only | `cargo test --workspace --lib --bins` |
| One crate, for example capture | `cargo test -p sx-feature-capture` |
| End-to-end: all suites, drives the real app | `cargo xtask e2e` |
| End-to-end: one suite | `cargo xtask e2e --suite capture_overlay` |
| Visual: compares windows with saved pictures (macOS) | `cargo xtask e2e --visual` |
| The real macOS services instead of fakes | `cargo test -p sx-platform --features native-tests -- --ignored` |
| Fuzzing (needs nightly Rust and `cargo-fuzz`) | `cd fuzz && cargo +nightly fuzz run sharex_json` |

End-to-end tests open windows on your screen, so leave the Mac alone while they run. They also update the results in
[`E2E-REPORT.md`](apps/desktop/tests/e2e/E2E-REPORT.md).

**Benchmarks**

| What | Command |
|---|---|
| Resource use: memory, CPU, start times, size | `cargo xtask resource --report` |
| The same with more runs | `cargo xtask resource --report --full` |
| One measurement of the release build, for example idle in the menu bar | `cargo xtask resource --scenario idle-tray` |
| Speed of effects, drawing and image encoding, against the limits | `cargo xtask budget` |

**Code checks**

| What | Command |
|---|---|
| Format | `cargo fmt --all -- --check` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Everything together, with end-to-end tests (slow, needs `cargo-deny`) | `cargo xtask ci` |

More commands: [`docs/development.md`](docs/development.md).

## First start

1. ShareX opens its main window and stays in the menu bar when you close it.
2. macOS asks for permissions when a feature needs them. **Screen Recording** is needed for every capture; **Accessibility** for clicks in
   Studio recordings and for detecting windows; **Camera** and **Microphone** only if you record them. Restart ShareX if macOS says so.
3. The hotkeys are listed in the main window; change them under **Hotkey settings**.

Settings, history and captures are in `~/Documents/ShareX`; set `SHAREX_PERSONAL_FOLDER` to use another folder. After a new build macOS may
ask for the permissions again, because the signature changed.

## Status

**0.1.0 is the first release of the Rust version**, used and tested on one Apple silicon Mac.

- **Tested:** more than 5,800 automatic tests pass, and more than 1,100 more drive the real app
  ([results](apps/desktop/tests/e2e/E2E-REPORT.md), with the few that fail).
- **Not tested yet:** Intel Macs, a Studio recording with a real camera, and each upload service with a real account (they are tested with recorded answers).
- **Known problems:** a menu icon can be missing while a second ShareX window is open; the Destinations menu shows internal names
  instead of titles; the image history shows placeholders instead of thumbnails.
- **Languages:** 28 translations; the Studio is in English only.
- **Not there yet:** Windows and Linux, a download signed for other Macs, automatic updates.

## License

[GPL-3.0-only](LICENSE), like the original. Notices of included software: [`NOTICE`](NOTICE).
