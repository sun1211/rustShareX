<p align="center">
  <img src="docs/images/hero.png" alt="ShareX: Capture it. Mark it. Share it. A selected part of a sample dashboard with a rectangle, an arrow, a step number and a pixelated name drawn on the screen." width="900">
</p>

<h1 align="center">ShareX (Rust)</h1>

<p align="center"><b>Screen capture, file sharing and productivity tool</b></p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue"></a>
  <img alt="Version 0.1.0" src="https://img.shields.io/badge/version-0.1.0-brightgreen">
  <img alt="Rust 1.100" src="https://img.shields.io/badge/rust-1.100-b7410e">
  <img alt="Platforms: macOS, Windows, Linux" src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey">
</p>

<p align="center">
  <a href="#features">Features</a> · <a href="#resource-use">Resource use</a> · <a href="#clone-and-build">Build it</a> · <a href="#first-start">First start</a> · <a href="#status">Status</a>
</p>

ShareX captures any part of your screen, lets you mark it, and saves, copies or uploads it in one go. It waits in the menu bar or tray and starts with a
hotkey. This is a native version of [ShareX](https://github.com/ShareX/ShareX), written from scratch in Rust: one small process that uses
25 MB of memory and no CPU while it waits. It is free, open source, has no advertisements and needs no account.

<p align="center">
  <img src="docs/images/flow.png" alt="1. Press a hotkey. 2. Drag an area. 3. Draw on it. 4. The rest is automatic: saved to disk, uploaded, link copied." width="900">
</p>

## Features

### Screen capture

| | Method | What it captures |
|---|---|---|
| <img src="docs/images/icons/scan.svg" width="20" height="20" alt=""> | **Region** | Any area you drag, with a magnifier and pixel coordinates |
| <img src="docs/images/icons/app-window.svg" width="20" height="20" alt=""> | **Window** | The active window, or the one you point at |
| <img src="docs/images/icons/monitor.svg" width="20" height="20" alt=""> | **Monitor** | The monitor in use, or one you choose |
| <img src="docs/images/icons/maximize.svg" width="20" height="20" alt=""> | **Full screen** | All monitors |
| <img src="docs/images/icons/history.svg" width="20" height="20" alt=""> | **Last region** | The same area again, without selecting it |
| <img src="docs/images/icons/crop.svg" width="20" height="20" alt=""> | **Custom region** | A fixed area from your settings |
| <img src="docs/images/icons/scroll-text.svg" width="20" height="20" alt=""> | **Scrolling capture** | A long page or list, scrolled and joined into one picture |
| <img src="docs/images/icons/timer.svg" width="20" height="20" alt=""> | **Auto capture** | A region or the screen again and again, at an interval you set |

Draw on the screen **before** you capture: rectangle, ellipse, arrow, line, freehand, text, step numbers, blur, pixelate and highlight. You can
also set a delay and choose if the cursor is in the picture. Point at a window and it is framed; a click captures it.

### Image editor

<p align="center">
  <img src="docs/images/editor.png" alt="The image editor: a picture marked with a rectangle, an arrow and a step number" width="900">
</p>

Mark what matters and hide what is private: shapes, arrows, text, speech balloons, step numbers, emojis, images, highlight, blur, pixelate, magnify,
spotlight, smart eraser, crop and cut out, plus image effects and a beautifier with backgrounds and shadows.

### After capture and upload

Choose once what happens after each capture. ShareX then does it by itself: copy, save, edit, add effects, pin to the screen, print, recognize text, scan QR codes, run your own
programs, upload.

- **Upload** images, text, files, folders, the clipboard or a URL to Imgur, Amazon S3, Google Drive, Google Cloud Storage, Azure, Backblaze B2, Dropbox,
  OneDrive, Box, FTP, Pastebin, Gist, YouTube and many more, or to your own service with ShareX custom uploaders.
- **After the upload:** copy or open the link, shorten it, or show it as a QR code.
- **History** of all captures and uploads, with search, tags, favorites and statistics.
- **Safe:** each capture is on disk before it is edited or uploaded. Passwords and tokens are kept in the credential store of your system.

### Tools

<p align="center">
  <img src="docs/images/toolbox.png" alt="The Tools panel and the color picker" width="900">
</p>

| | Group | Tools |
|---|---|---|
| <img src="docs/images/icons/pipette.svg" width="20" height="20" alt=""> | **Screen** | Color picker, screen color picker, ruler, pin to screen, mouse highlighter |
| <img src="docs/images/icons/image.svg" width="20" height="20" alt=""> | **Images** | Editor, effects, beautifier, background remover, combiner, splitter, comparer, converter, resizer, watermark, thumbnailer, viewer, icon converter |
| <img src="docs/images/icons/film.svg" width="20" height="20" alt=""> | **Video** | Converter, trimmer, thumbnailer, player, animated GIF maker and trimmer |
| <img src="docs/images/icons/scan-text.svg" width="20" height="20" alt=""> | **Data** | Text recognition (OCR), QR code, hash check, metadata, folder index, image analysis |
| <img src="docs/images/icons/settings-2.svg" width="20" height="20" alt=""> | **System** | Clipboard viewer, inspect window, borderless window, monitor test, network monitor |

### Workflows and hotkeys

<p align="center">
  <img src="docs/images/automate.png" alt="The hotkey list and the menu of after capture tasks" width="900">
</p>

Give every job its own hotkey, and every hotkey its own settings: for example "capture a region, blur it, upload it, copy the link".

### Screen recording and Studio

<p align="center">
  <img src="docs/images/studio.png" alt="The Studio: zoom, camera bubble, caption and timeline" width="900">
</p>

Beside screenshots, ShareX records the screen as **video or GIF**, with system sound and microphone, pause and resume.

The **Studio** is an addition of this version. It turns a recording into a finished video: zooms that follow your clicks, a smooth cursor, camera
bubble, backgrounds, texts, speed changes and cuts on a timeline. Captions can be made from speech on your own computer. It exports MP4 up to 4K, or GIF.

<details>
<summary><b>More screenshots</b></summary>
<br>

The real app with made-up sample content. Click a picture to enlarge it.

<table>
  <tr>
    <td width="50%" valign="top"><b>Point at a window to capture it</b><br><a href="docs/images/region-window.jpg"><img src="docs/images/region-window.jpg" alt="Point at a window to capture it"></a></td>
    <td width="50%" valign="top"><b>Region capture</b><br><a href="docs/images/region-capture.jpg"><img src="docs/images/region-capture.jpg" alt="Region capture"></a></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><b>Main window</b><br><a href="docs/images/main-window.png"><img src="docs/images/main-window.png" alt="Main window"></a></td>
    <td width="50%" valign="top"><b>Capture menu</b><br><a href="docs/images/capture-menu.png"><img src="docs/images/capture-menu.png" alt="Capture menu"></a></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><b>Studio: export</b><br><a href="docs/images/studio-export.png"><img src="docs/images/studio-export.png" alt="Studio: export"></a></td>
    <td width="50%" valign="top"><b>After capture tasks</b><br><a href="docs/images/after-capture.png"><img src="docs/images/after-capture.png" alt="After capture tasks"></a></td>
  </tr>
</table>

</details>

<sub>The top picture and the four steps are drawings of the capture screen; all other pictures show the real app with made-up sample content.</sub>

## Resource use

<p align="center">
  <img src="docs/images/stats.png" alt="25 MB of memory in the menu bar, 0 % CPU while idle, 90 ms from hotkey to overlay, 45 MB program size" width="900">
</p>

<details>
<summary><b>All measurements</b></summary>
<br>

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

</details>

**Measure it yourself** (quit ShareX first):

```sh
cargo xtask resource --report    # builds the release app, measures about 7 minutes, prints the table
```

## Requirements

| Needed for | What | How to get it |
|---|---|---|
| Running on macOS | macOS 12 or newer (tested on macOS 27, Apple silicon) | |
| Running on Windows | Windows 10 or newer (tested on Windows Server 2025; recording system sound is not tested) | |
| Running on Linux | X11 or Wayland; a password store such as GNOME Keyring or KWallet | |
| Building on macOS | Xcode command line tools | `xcode-select --install` |
| Building on Windows | Visual Studio Build Tools with "Desktop development with C++" | [visualstudio.microsoft.com](https://visualstudio.microsoft.com/downloads/) |
| Building on Linux (Debian, Ubuntu) | C compiler and libraries | `sudo apt install build-essential pkg-config libdbus-1-dev libwayland-dev libxkbcommon-dev libfreetype-dev libfontconfig1-dev` |
| Building | Rust through rustup; the right version (1.100) is installed by itself | [rustup.rs](https://rustup.rs) |
| Building the `.app`, speech captions | CMake | `brew install cmake` |
| Screen recording, Studio, video tools | FFmpeg | Your package manager (`brew`, `winget`, `apt`), or let ShareX download it when it is needed |
| Text recognition on Linux | Tesseract | `sudo apt install tesseract-ocr` |
| System sound and microphone list on Linux | `pactl` and `parec` | `sudo apt install pulseaudio-utils` (also works with PipeWire) |
| Background remover | ONNX Runtime library | Set `ORT_DYLIB_PATH` to its file |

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

On Windows the program is `target\release\sharex-desktop.exe`.

**Or make a macOS app** (macOS only) with icon, browser helper and speech program inside:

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

The two you need most:

```sh
cargo test --workspace    # all unit and integration tests
cargo xtask e2e           # end-to-end, drives the real app
```

<details>
<summary><b>All test, benchmark and check commands</b></summary>
<br>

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
| The real services of your system instead of fakes | `cargo test -p sx-platform --features native-tests` |
| Fuzzing (needs nightly Rust and `cargo-fuzz`) | `cd fuzz && cargo +nightly fuzz run sharex_json` |

End-to-end tests open windows on your screen, so leave the computer alone while they run. They also update the results in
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

</details>

<details>
<summary><b>All cargo commands</b></summary>
<br>

**Build and run**

| What | Command |
|---|---|
| Check that everything compiles | `cargo check --workspace --all-targets` |
| Build everything (debug) | `cargo build --workspace` |
| Build the app (release) | `cargo build --release -p sharex-desktop` |
| Build and run the app | `cargo run -p sharex-desktop` |
| Run it without touching your ShareX data | `cargo run -p sharex-desktop -- -sandbox -NoHotkeys` |
| Run the command-line tool | `cargo run -p sharex-cli -- --help` |
| Build the helper for the browser extension | `cargo build --release -p sharex-native-host` |
| Make `ShareX.app` (macOS, needs CMake) | `cargo xtask package` |
| Build the speech program (macOS, needs CMake) | `cargo xtask whisper` |
| Code documentation | `cargo doc --workspace --no-deps --open` |

**Tests**

| What | Command |
|---|---|
| All unit and integration tests | `cargo test --workspace` |
| The same with `cargo-nextest` | `cargo nextest run --workspace` |
| One crate | `cargo test -p sx-feature-capture` |
| The real services of your system | `cargo test -p sx-platform --features native-tests` |
| End-to-end: all suites | `cargo xtask e2e` |
| End-to-end: one suite (repeat `--suite` for more) | `cargo xtask e2e --suite capture_overlay` |
| End-to-end: visual suites (macOS) | `cargo xtask e2e --visual` |
| End-to-end: save new reference pictures | `cargo xtask e2e --visual --update-baselines` |
| End-to-end: only the cases that need a quiet computer | `cargo xtask e2e --quiet` |
| End-to-end: with the real start and release of the window system | `cargo xtask e2e --lifecycle` |
| List the fuzz targets, run one (nightly Rust, `cargo-fuzz`) | `cd fuzz && cargo +nightly fuzz list`, `cargo +nightly fuzz run sxcu` |

**Benchmarks and measurements**

| What | Command |
|---|---|
| Resource use, full report | `cargo xtask resource --report` (`--full` for more runs) |
| One measurement | `cargo xtask resource --scenario idle-tray` |
| Compare the last measurements with the limits | `cargo xtask resource --check` |
| Show how busy the computer is | `cargo xtask resource --quiet-check` |
| Speed against the limits | `cargo xtask budget` (`--no-run` judges the last run, `--update` saves new values) |
| Compare the screens with the old app | `cargo xtask parity` after `cargo xtask e2e --suite layout_parity` |
| Check click times in a Studio recording | `cargo xtask studio-sync <video.mkv>` |

**Code checks**

| What | Command |
|---|---|
| Format the code, or only check it | `cargo fmt --all`, `cargo fmt --all -- --check` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Everything together | `cargo xtask ci` (`--no-e2e` leaves out the end-to-end suites) |
| Crates depend only on lower layers | `cargo xtask layers` |
| UI and system libraries only in the crates meant for them | `cargo xtask boundaries` |
| The contracts crate holds only types and traits | `cargo xtask contracts` |
| No feature id is registered twice | `cargo xtask duplicates` |
| Licenses and sources of dependencies (needs `cargo-deny`) | `cargo xtask deny` |
| Step comments in the code | `cargo xtask comments` |
| No decisions in drawing code | `cargo xtask ui-rule` |
| Every setting shown is used | `cargo xtask settings-readers` |
| Rules that keep resource use low | `cargo xtask resource-rules` |
| Translations | `cargo xtask i18n` |
| Which features the tests cover | `cargo xtask trace` (`--verbose` lists the gaps) |
| Test data | `cargo xtask fixtures --check` |
| The original source is unchanged * | `cargo xtask orig-check` |
| Ported tests of one task * | `cargo xtask port-count --card <id>` |

**Generated files and clean-up**

| What | Command |
|---|---|
| Settings code | `cargo xtask gen-config` (`--check` only compares) |
| Theme and icon code | `cargo xtask gen-theme` (`--check` only compares) |
| Task status board | `cargo xtask status` (`--check` only compares) |
| Translations from the original ShareX * | `cargo xtask i18n-import` (`--check` only compares) |
| Display layouts for tests | `cargo xtask fixtures gen-display-layouts` |
| Download public custom uploaders for tests | `cargo xtask fixtures fetch-sxcu-corpus` |
| Build the fake FFmpeg for tests | `cargo xtask fixtures build-fake-ffmpeg` |
| List, then remove all generated files | `cargo xtask clean --dry-run`, `cargo xtask clean` |
| Remove only `target/` | `cargo clean` |

\* Needs commit `6f1119d1` of the old app, which is not on GitHub.

</details>

More commands: [`docs/development.md`](docs/development.md).

## First start

1. ShareX opens its main window and stays in the menu bar or tray when you close it. GNOME shows tray icons only with the AppIndicator extension.
2. On a Mac, macOS asks for permissions when a feature needs them. **Screen Recording** is needed for every capture; **Accessibility** for clicks in
   Studio recordings and for detecting windows; **Camera** and **Microphone** only if you record them. Restart ShareX if macOS says so.
3. The hotkeys are listed in the main window; change them under **Hotkey settings**.

Settings, history and captures are in `~/Documents/ShareX`; set `SHAREX_PERSONAL_FOLDER` to use another folder. After a new build macOS may
ask for the permissions again, because the signature changed.

On Windows 11 the Print Screen key opens the Snipping Tool. To give the key to ShareX, turn off "Use the Print screen key to open screen capture"
in the Windows keyboard settings and start ShareX again.

A Linux desktop on X11 keeps some of the Print keys for its own screenshot tool. ShareX marks such a hotkey with a red cross. Remove the key in
the desktop's keyboard settings and start ShareX again, or choose another one in **Hotkey settings**.

| Desktop | Print | Alt+Print | Shift+Print | Ctrl+Print | Ctrl+Shift+Print |
|---|---|---|---|---|---|
| GNOME 46 (Ubuntu) | GNOME | ShareX | GNOME | ShareX | ShareX |
| XFCE 4.18 | XFCE | XFCE | XFCE | ShareX | ShareX |
| MATE 1.26 | MATE | MATE | ShareX | ShareX | ShareX |
| KDE Plasma 5 (from its settings, not tried) | KDE | ShareX | KDE | ShareX | ShareX |
| Cinnamon 6 (from its settings, not tried) | Cinnamon | Cinnamon | Cinnamon | Cinnamon | Cinnamon |

On Wayland a program cannot catch hotkeys itself. Give a key in your desktop's keyboard settings the command `sharex-desktop -PrintScreen`. Screen recording does not work
on Wayland yet; it needs an X11 session.

## Status

**0.1.0 is the first release of the Rust version**, used every day on one Apple silicon Mac; Windows and Linux are new.

- **Tested:** more than 5,800 automatic tests pass, and more than 1,000 more drive the real app on macOS and on Linux
  ([results](apps/desktop/tests/e2e/E2E-REPORT.md), with the few that fail).
- **Not tested yet:** Intel Macs, a Studio recording with a real camera, and each upload service with a real account (they are tested with recorded answers).
- **Known problems:** a menu icon can be missing while a second ShareX window is open; the Destinations menu shows internal names
  instead of titles; the image history shows placeholders instead of thumbnails.
- **Languages:** 28 translations; the Studio is in English only.
- **Not there yet:** a download, automatic updates, start with the system and the browser extension on Windows and Linux.

## License

[GPL-3.0-only](LICENSE), like the original. Notices of included software: [`NOTICE`](NOTICE).
