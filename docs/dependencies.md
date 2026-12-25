# Dependency register

One row per external crate (convention §5.2). A crate enters `[workspace.dependencies]` only in the card that first
uses it, together with its row here (or a status change from `planned` to `in use`). Licences must pass `deny.toml`
(GPL-3.0-compatible). **Build story:** *pure* = Rust only · *C/C++* = compiles or links C/C++ code · *prebuilt* =
downloads a binary at build or run time. Versions: latest stable at first use, pinned by `Cargo.lock`.

Seeded from architect §19.3 (SD1–SD6) and report §6. Status `planned` = chosen, not yet in a manifest.

| Crate | Purpose | Licence | Allowed users | Build story | Decided by | Status |
|---|---|---|---|---|---|---|
| `serde`, `serde_json` | Contract and JSON codec | MIT/Apache-2.0 | contracts (`serde`), kernel, libs, features | pure | ADR 0005 | in use |
| `toml` | Parse `xtask/layers.toml` (parse feature only) | MIT/Apache-2.0 | xtask | pure | ADR 0005 | in use |
| `miniz_oxide` | zlib for PNG fixtures in `xtask` (deflate/inflate); inflate of PNG zTXt/iTXt/iCCP text in `libs/metadata` | MIT/Zlib/Apache-2.0 | xtask, libs/metadata | pure | ADR 0005 / R2-12 | in use |
| `bitflags` | Flag sets (`AfterCaptureTasks`) | MIT/Apache-2.0 | contracts | pure | convention §7 | in use |
| `thiserror` | Typed errors | MIT/Apache-2.0 | all crates | pure | convention §10 | in use |
| `tracing` | Structured logging API (command span in the dispatcher) | MIT | kernel, platform, features, apps | pure | R1-05 | in use |
| `tracing-subscriber` | Redacting log layer | MIT | kernel, apps | pure | R1-08 | in use |
| `fluent-bundle`, `unic-langid` | i18n catalogs (Fluent, thread-safe bundles) | MIT/Apache-2.0 | kernel | pure | ADR 0012 / R1-08 | in use |
| `egui` (with `egui-winit`, `egui-wgpu`) | UI | MIT/Apache-2.0 | ui-kit, shell, control, ui-host, feature `ui` modules, apps/desktop | pure (GPU drivers at run time) | SD1 / ADR 0004, 0024 | in use (egui 0.37, `egui_extras` svg). The frame loop is `vendor/ui-host-native`, a copy of `eframe` 0.37.0 this repository owns (`CHANGES.md`); `eframe` is not a dependency |
| `winit`, `wgpu` | Windowing and rendering under the frame loop | Apache-2.0/MIT | shell, apps/desktop | pure | ADR 0004 | in use (winit is also a direct, optional dependency of apps/desktop on macOS, pulled in by the `e2e` feature only, to start the e2e app without activating it; same version and features as the frame loop's) |
| `accesskit` | UI inspection for E2E | MIT/Apache-2.0 | shell, control | pure | RS5 | planned |
| `skia-safe` | Raster, effects, annotations, text (CPU raster surface; default features = prebuilt Skia binaries) | MIT (Skia: BSD-3-Clause) | libs/raster | **C/C++** (prebuilt Skia binaries, downloaded at build time; source build needs ninja) | SD2 / ADR 0006 | in use (`libs/raster`) |
| `tiny-skia`, `cosmic-text` | Documented fallback of ADR 0006 (pure Rust raster and text); used only by `spikes/rs2-raster`, not by the workspace | BSD-3-Clause / MIT-Apache-2.0 | spikes/rs2-raster | pure | ADR 0006 | spike only (fallback) |
| `png` | Decode the PNG display fixtures of `FixtureScreenCapturer` (fake feature and tests only); decode/encode goldens and diff images; encode the `ui.screenshot` reply of the control channel; encode the picture the macOS/Linux `lp` printer stages (`native-shell`, R9-07) | MIT/Apache-2.0 | platform (`fake`, `native-shell`), test-support, control | pure | R1-11, R3-02, R9-07 | in use |
| `image` | Decode PNG/JPEG/BMP/WebP/TIFF/ICO (`png`, `jpeg`, `bmp`, `webp`, `tiff`, `ico` features only; decode limits applied). Encoders for PNG/JPEG/GIF/BMP/ICO are hand-written ports of `$TS` (`jpeg-encoder` rejected: IJG licence not allowed by `deny.toml`; WebP/TIFF are decode-only) | MIT/Apache-2.0 | libs/codecs | pure | R3-03 | in use (`libs/codecs`) |
| `miniz_oxide` | zlib deflate/inflate for the hand-written PNG encoder and the PNG metadata strip | MIT/Zlib/Apache-2.0 | libs/codecs | pure | R3-03 | in use (`libs/codecs`) |
| `zune-jpeg`, `gif`, `webp` | Originally planned codec crates; not used (own GIF codec, `image` decodes the rest) | MIT/Apache-2.0 | libs/codecs | pure | R3-03 | dropped |
| `zip` | Archives, `.sxcu` bundles, backups (`deflate-flate2-zlib-rs` only: no bzip2/zstd/lzma/AES, so no C code) | MIT | libs/zip-safe | pure | SD5 / R2-07 | in use |
| `resvg` | Draws `docs/design/icon/icon.svg` into the pixels of the tray icon and the Dock icon (`default-features = false`: no text, no embedded raster images). Same version and features as `egui_extras` (ui-kit) already pulls in, so `Cargo.lock` gains no package | Apache-2.0/MIT | libs/menu-model | pure | owner request: the macOS icon is the logo of the design | in use (`libs/menu-model`) |
| `quick-xml` | XML (settings, XPath input); `libs/history-format` reads `History.xml` with it (no features) | MIT | libs | pure | SD5 / R2-09 | in use (`libs/history-format`) |
| `sxd-xpath`, `sxd-document` | XPath 1.0 for custom uploaders (`sxd-document` parses the XML the expression runs on) | MIT/Apache-2.0 | libs/sxcu, libs/uploaders | pure | ADR 0016 | in use (`libs/sxcu`, `libs/uploaders` destinations that answer XML) |
| `fancy-regex`, `regex` | .NET-compatible and plain regex (`regex` in use: contracts redaction, tools-data ping parsing; `fancy-regex` in use: `libs/sxcu` `{regex:}` with a backtrack limit) | MIT/Apache-2.0 | libs | pure | ADR 0016 | in use |
| `rusqlite` (bundled) | History database | MIT | features/domain/history, platform | **C** (SQLite) | ADR 0011 | in use (platform `native/shell`, R5-01) |
| `global-hotkey`, `tray-icon`, `muda` | Hotkeys, tray, menus | MIT/Apache-2.0; on Linux `tray-icon` brings `ksni` (Unlicense), and of `global-hotkey` only the names and types are used: its X11 manager wakes the processor 20 times a second, so the grabs are our own (`native/linux/hotkeys.rs`) | platform (`native`) | pure (Linux: GTK) | SD5 / RS3 | in use (platform `native/desktop`, R5-04) |
| `arboard` | Clipboard | MIT/Apache-2.0 | platform (`native`) | pure | SD5 | in use (platform `native/desktop/clipboard.rs`, Linux and Windows; macOS uses `NSPasteboard`) |
| `keyring` | `SecureStore` | MIT/Apache-2.0 | platform (`native`) | pure (Linux: secret service) | SD5 / ADR 0010 | in use (R5-04) |
| `rfd` | Native file dialogs | MIT | platform, shell | pure (Linux: GTK/portal) | SD5 | in use (platform, R5-01) |
| `notify` | Watch folders (its dependency `xxhash-rust` is BSL-1.0, allowed in `deny.toml`: OSI-approved, GPL-3.0 compatible) | CC0-1.0 | platform (`native`) | pure | SD5 | in use (R5-01) |
| `interprocess`, `fs4`, `rustix` | Single-instance local socket, file locks, process groups (unix) | MIT/Apache-2.0 | platform (`native/shell`) | pure | R5-01 | in use |
| `memmap2` | Read-only memory map of the system font, so its 7.9 MB are file-backed pages and not heap (`NativeFileMapper`, one `unsafe` block with its `// SAFETY:` comment) | MIT/Apache-2.0 | platform (`native/memory`, feature `file-map`) | pure | plan v6 card L6 (`FileMapper`) | in use |
| `libc` | `mmap` and `munmap` for the large-block allocator (`LargeAllocator`, macOS), `localtime_r` for the local time zone offset (`native/time_zone`, unix), the process's thread list (`native/memory/threads`, macOS); each `unsafe` block has its `// SAFETY:` comment | MIT/Apache-2.0 | platform (`native/memory`, `native/time_zone`) | pure | plan v6 cards L4, S1, C4 | in use |
| `rodio` | Sound playback: not used; built-in WAVs are embedded and played by a detached OS player | MIT/Apache-2.0 | platform (`native`) | pure (ALSA on Linux) | R5-01 | dropped |
| `windows`, `windows-core` | Win32/WinRT bindings (`windows-core` is named by the code `implement` generates) | MIT/Apache-2.0 | platform (`native/windows`) | pure | SD6 | in use (R5-02, R5-03, R8-02) |
| `objc2`, `objc2-*` | macOS bindings (`objc2`, `objc2-app-kit`, `objc2-foundation`, `objc2-core-foundation`, `objc2-core-graphics`) | MIT | platform (`native/macos`) | pure | SD6 | in use (R5-02, R5-03) |
| `objc2-vision` | macOS OCR: Apple Vision `VNRecognizeTextRequest` at the `accurate` level, no language packs (only the request, handler and observation features are enabled) | Zlib OR Apache-2.0 OR MIT | platform (`native/macos/ocr.rs`) | pure | ADR 0014 / D5 | in use (D5) |
| `x11rb` | X11: monitors, screen pixels, cursor, windows, input | MIT/Apache-2.0 | platform (`native/linux`) | pure | SD4 / ADR 0008 | in use (R5-02, R5-03) |
| `ashpd` | XDG desktop portal: screenshots on Wayland (only the `screenshot` part). Its `zbus` brings `blocking`, held at 1.6.2 in `Cargo.lock`: in 1.7.0 an idle thread never ends and wakes twice a second. Before `cargo update` raises it, run the `idle-real` measurement (T2b) | MIT | platform (`native/linux/wayland.rs`) | pure | SD4 / ADR 0008 | in use (R5-02) |
| `wayland-client`, `wayland-protocols` | The outputs of a Wayland compositor and their changes (both were in `Cargo.lock` through `winit`) | MIT | platform (`native/linux/wayland.rs`) | pure | ADR 0008 | in use (R5-02) |
| `ureq` (3, rustls + platform-verifier) | HTTP client | MIT/Apache-2.0 | platform (`native/common/net`) | pure (TLS: rustls, ring) | RS7 / ADR 0007 / R7-01 | in use |
| `webpki-roots` (via `ureq`), `rcgen`, `rustls` | Bundled roots (CDLA-Permissive-2.0, allowed in `deny.toml`); test-only self-signed TLS server | CDLA-Permissive-2.0; MIT/Apache-2.0 | platform (dev-dependencies for `rcgen`, `rustls`) | pure | R7-01 | in use |
| `suppaftp`, `russh` (or `ssh2`), `lettre` | FTP(S), SFTP, email | MIT/Apache-2.0 | platform (`Network`) | pure (`ssh2`: **C**) | RS7 | planned |
| `tiny_http` | OAuth loopback redirect, mock servers | MIT/Apache-2.0 | platform (dev-dependency for the R7-01 test server); OAuth receiver planned | pure | ADR 0015 / R7-01 | in use (tests) |
| `rxing` | QR/barcode (ZXing port) | Apache-2.0 | libs/tools-data | pure | R2-17 | in use |
| `ort` | ONNX runtime for the background remover (`load-dynamic`: the library is loaded from `ORT_DYLIB_PATH`, nothing is downloaded or linked; the GPU provider is CoreML, DirectML or CUDA) | MIT/Apache-2.0 | platform (`native/common/ml.rs`) | **C++ / prebuilt** (supplied by the owner of the machine) | ADR 0014, ADR 0020 | in use (D5) |
| `objc2-screen-capture-kit`, `objc2-core-media`, `objc2-core-audio-types`, `block2` | macOS system audio: ScreenCaptureKit stream, audio sample buffers and completion-handler blocks (only the features the capture touches are enabled) | Zlib OR Apache-2.0 OR MIT; MIT (`block2`) | platform (`native/macos/system_audio.rs`) | pure | ADR 0020 | in use (D5) |
| `syn`, `proc-macro2`, `walkdir` | xtask checkers | MIT/Apache-2.0 | xtask | pure | R0-03..R0-06 | planned |
| `proptest` | Property tests | Apache-2.0/MIT | dev-dependencies | pure | convention §2 | in use |
| `sha1`, `sha2`, `md-5`, `hmac` (RustCrypto) | SHA-1/256/512 and MD5 digests, HMAC (SigV4, OAuth 1.0a, PKCE, upload hashes); `sha2` also hashes hash-only effect goldens | MIT/Apache-2.0 | libs/http-codec, libs/tools-data (hash tool: md-5, sha1, sha2), test-support (`sha2`) | pure | R2-08, R3-02 | in use |
| `aes-gcm`, `scrypt` (RustCrypto) | Password cipher of settings backups: AES-256-GCM, key from the password by scrypt, the blob of `$TS` (`salt \| iv \| tag \| ciphertext`) | MIT/Apache-2.0 | libs/config (`backup::secrets_cipher`) | pure | ADR 0021 / R-17 | in use |
| `criterion` | Benchmarks of codecs, effects, annotations (budgets in `xtask/budgets/imaging.toml`) | Apache-2.0/MIT | dev-dependencies of the bench crates | pure | R3-18 / E §B | in use |
| `insta`, `assert_cmd`, `egui_kittest` | Snapshot, CLI and UI tests | Apache-2.0/MIT | dev-dependencies | pure | convention §2 | planned |
| `cargo-deny`, `cargo-nextest`, `cargo-llvm-cov`, `cargo-fuzz` | Tooling (not linked) | MIT/Apache-2.0 | CI | tools | convention §2 | planned |
| FFmpeg (binary) | Recorder and video tools, run as a child process | LGPL/GPL build | not linked | **prebuilt** (on demand, checksum, D14) | ADR 0009 | planned |
