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
| `rayon` | Blocking worker pool | MIT/Apache-2.0 | kernel | pure | SD3 / ADR 0007 | in use |
| `fluent-bundle`, `unic-langid` | i18n catalogs (Fluent, thread-safe bundles) | MIT/Apache-2.0 | kernel | pure | ADR 0012 / R1-08 | in use |
| `egui`, `eframe` (wgpu) | UI | MIT/Apache-2.0 | ui-kit, shell, feature `ui` modules, apps/desktop | pure (GPU drivers at run time) | SD1 / ADR 0004 | planned |
| `winit`, `wgpu` | Windowing and rendering under eframe | Apache-2.0/MIT | shell, apps/desktop | pure | ADR 0004 | planned |
| `accesskit` | UI inspection for E2E | MIT/Apache-2.0 | shell, control | pure | RS5 | planned |
| `skia-safe` | Raster, effects, annotations, text (CPU raster surface; default features = prebuilt Skia binaries) | MIT (Skia: BSD-3-Clause) | libs/raster | **C/C++** (prebuilt Skia binaries, downloaded at build time; source build needs ninja) | SD2 / ADR 0006 | in use (`libs/raster`) |
| `tiny-skia`, `cosmic-text` | Documented fallback of ADR 0006 (pure Rust raster and text); used only by `spikes/rs2-raster`, not by the workspace | BSD-3-Clause / MIT-Apache-2.0 | spikes/rs2-raster | pure | ADR 0006 | spike only (fallback) |
| `png` | Decode the PNG display fixtures of `FixtureScreenCapturer` (fake feature and tests only); decode/encode goldens and diff images | MIT/Apache-2.0 | platform (`fake`), test-support | pure | R1-11, R3-02 | in use |
| `image` | Decode PNG/JPEG/BMP/WebP/TIFF/ICO (`png`, `jpeg`, `bmp`, `webp`, `tiff`, `ico` features only; decode limits applied). Encoders for PNG/JPEG/GIF/BMP/ICO are hand-written ports of `$TS` (`jpeg-encoder` rejected: IJG licence not allowed by `deny.toml`; WebP/TIFF are decode-only) | MIT/Apache-2.0 | libs/codecs | pure | R3-03 | in use (`libs/codecs`) |
| `miniz_oxide` | zlib deflate/inflate for the hand-written PNG encoder and the PNG metadata strip | MIT/Zlib/Apache-2.0 | libs/codecs | pure | R3-03 | in use (`libs/codecs`) |
| `zune-jpeg`, `gif`, `webp` | Originally planned codec crates; not used (own GIF codec, `image` decodes the rest) | MIT/Apache-2.0 | libs/codecs | pure | R3-03 | dropped |
| `zip` | Archives, `.sxcu` bundles, backups (`deflate-flate2-zlib-rs` only: no bzip2/zstd/lzma/AES, so no C code) | MIT | libs/zip-safe | pure | SD5 / R2-07 | in use |
| `quick-xml` | XML (settings, XPath input); `libs/history-format` reads `History.xml` with it (no features) | MIT | libs | pure | SD5 / R2-09 | in use (`libs/history-format`) |
| `sxd-xpath`, `sxd-document` | XPath 1.0 for custom uploaders (`sxd-document` parses the XML the expression runs on) | MIT/Apache-2.0 | libs/sxcu | pure | ADR 0016 | in use (`libs/sxcu`) |
| `fancy-regex`, `regex` | .NET-compatible and plain regex (`regex` in use: contracts redaction, tools-data ping parsing; `fancy-regex` in use: `libs/sxcu` `{regex:}` with a backtrack limit) | MIT/Apache-2.0 | libs | pure | ADR 0016 | in use |
| `rusqlite` (bundled) | History database | MIT | features/domain/history, platform | **C** (SQLite) | ADR 0011 | planned |
| `global-hotkey`, `tray-icon`, `muda` | Hotkeys, tray, menus | MIT/Apache-2.0 | platform (`native`) | pure (Linux: GTK) | SD5 / RS3 | planned |
| `arboard` | Clipboard | MIT/Apache-2.0 | platform (`native`) | pure | SD5 | planned |
| `keyring` | `SecureStore` | MIT/Apache-2.0 | platform (`native`) | pure (Linux: secret service) | SD5 / ADR 0010 | planned |
| `rfd` | Native file dialogs | MIT | platform, shell | pure (Linux: GTK/portal) | SD5 | planned |
| `notify` | Watch folders | CC0-1.0 | platform (`native`) | pure | SD5 | planned |
| `rodio` | Sound playback | MIT/Apache-2.0 | platform (`native`) | pure (ALSA on Linux) | R5-01 | planned |
| `windows` | Win32/WinRT bindings | MIT/Apache-2.0 | platform (`native/windows`) | pure | SD6 | planned |
| `objc2`, `objc2-*` | macOS bindings | MIT | platform (`native/macos`) | pure | SD6 | planned |
| `x11rb`, `ashpd` | X11 and XDG portals | MIT/Apache-2.0, MIT | platform (`native/linux`) | pure | SD4 | planned |
| `ureq` or `reqwest` | HTTP client | MIT/Apache-2.0 | platform (`Network`) | pure (TLS: rustls) | RS7 / ADR 0007 | planned |
| `suppaftp`, `russh` (or `ssh2`), `lettre` | FTP(S), SFTP, email | MIT/Apache-2.0 | platform (`Network`) | pure (`ssh2`: **C**) | RS7 | planned |
| `tiny_http` | OAuth loopback redirect, mock servers | MIT/Apache-2.0 | platform, test-support | pure | ADR 0015 | planned |
| `rxing` | QR/barcode (ZXing port) | Apache-2.0 | libs/tools-data | pure | R2-17 | in use |
| `ort` | ONNX runtime for OCR/ML | MIT/Apache-2.0 | platform (OCR) | **C++ / prebuilt** (downloaded on demand) | ADR 0014 | planned |
| `syn`, `proc-macro2`, `walkdir` | xtask checkers | MIT/Apache-2.0 | xtask | pure | R0-03..R0-06 | planned |
| `proptest` | Property tests | Apache-2.0/MIT | dev-dependencies | pure | convention §2 | in use |
| `sha1`, `sha2`, `md-5`, `hmac` (RustCrypto) | SHA-1/256/512 and MD5 digests, HMAC (SigV4, OAuth 1.0a, PKCE, upload hashes); `sha2` also hashes hash-only effect goldens | MIT/Apache-2.0 | libs/http-codec, libs/tools-data (hash tool: md-5, sha1, sha2), test-support (`sha2`) | pure | R2-08, R3-02 | in use |
| `insta`, `assert_cmd`, `egui_kittest` | Snapshot, CLI and UI tests | Apache-2.0/MIT | dev-dependencies | pure | convention §2 | planned |
| `cargo-deny`, `cargo-nextest`, `cargo-llvm-cov`, `cargo-fuzz` | Tooling (not linked) | MIT/Apache-2.0 | CI | tools | convention §2 | planned |
| FFmpeg (binary) | Recorder and video tools, run as a child process | LGPL/GPL build | not linked | **prebuilt** (on demand, checksum, D14) | ADR 0009 | planned |
