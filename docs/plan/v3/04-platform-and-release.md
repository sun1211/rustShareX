# 04 · Platform, apps and release

Back to [README](README.md). Measured on `rust_migrate` @ `7f71eb2b`, 2026-11-29.

## 1. OS services (`crates/platform`)

The native `Platform` is assembled in `crates/platform/src/native/platform.rs`. There is one native backend folder,
`native/macos/` (11 files, ≈ 2,300 lines), plus shared code in `native/common`, `native/desktop` and `native/shell`.
**There is no Windows and no Linux backend:** on those systems every service answers `Unsupported`
(`native/unsupported.rs`).

| Service | macOS | Windows | Linux | Used by |
|---|---|---|---|---|
| files, watcher, paths, launcher, process (+ `next_line` streaming) | native | — | — | everything; watch folders; FFmpeg |
| dialogs, sound, policy, single instance | native | — | — | shell, notifications, start-up |
| history DB | native (SQLite) | — | — | history |
| capture, displays, windows, cursor, clipboard, permissions | native | — | — | capture, tools, pin |
| tray, hotkeys, secure store (Keychain) | native | — | — | shell, workflows, upload accounts |
| HTTP, FTP/FTPS (explicit), SFTP, SMTP, OAuth loopback, network stats | native | — | — | uploads, remote storage, network monitor |
| printer | native (CUPS `lp`) | — | — | print |
| **input hooks** | native on macOS (listen-only mouse event tap) | — | — | mouse highlighter, click-driven capture features |
| **OS integration** (context menu, login item, file types, browser host registration) | `Unsupported` | — | — | integration feature (also not installed in the app: 02 §1 G6) |
| **updater** | `Unsupported` | — | — | update check and install |
| **media devices, system audio** | native on macOS (AVFoundation listing; ScreenCaptureKit audio, macOS 13+) | — | — | camera, microphone and system-audio recording |
| **OCR, ML** | native on macOS (Apple Vision; ONNX Runtime through `ort`, library from `ORT_DYLIB_PATH`) | — | — | OCR, background remover, analyze image |

Also open on macOS: implicit FTPS (the server library has no implicit mode) and every run against a real FTP, SFTP,
SMTP or OAuth provider (`docs/plan/completion/NOT-VERIFIED.md`, C-32).

## 2. Windows and Linux (lane D)

Not started. To match `$TS`, which runs on all three:

1. A Windows backend and a Linux backend (X11 and Wayland) for every row of §1: plan steps D-4..D-11 (cards R5-01..R5-04,
   R7-01, R8-02).
2. Build and CI on both (D-1, D-2; open issue OI-D1 says keep the branch local, so CI must run on owner machines).
3. Every E2E suite green on all three OSes (D-15). 29 cards require it; 24 of them are not done.
4. Open issues: OI-D2 (a Windows machine with the original ShareX 21 for exports and goldens) and OI-D3 (which Linux
   distribution and desktop count).

## 3. Apps

| App | `$TS` | Rust | Left |
|---|---|---|---|
| Desktop | Electron app with launch flags | `apps/desktop` (`sharex`): runs on macOS; `-silent`, `-sandbox`, `-multi` work | the rest of the desktop flags (R9-10): `-AutoClose` and others are ignored E2E cases in `app_lifecycle.rs` |
| CLI | `apps/cli` with 14 verbs: `action`, `config`, `effects`, `hash`, `history`, `image`, `metadata`, `name`, `ocr`, `qr`, `share`, `shorten`, `sxcu`, `upload` | `apps/cli` (`sharex-cli`): `commands`, `inspect`, `config path`, and any kernel command id with JSON params; 5 tests | the 14 verbs with their `$TS` options and output (R9-10; the 52 `apps/cli/test` cases) |
| Native messaging host | browser extension host | `apps/native-host` exists (97 lines) | registration with browsers (needs the integration service, G6) and a real browser check (NOT VERIFIED) |

## 4. Release

| Item | State | Card |
|---|---|---|
| Update check and in-place update | no UI, updater `Unsupported` | R9-11 |
| Installers (pkg/dmg, MSI/Inno, AppImage/deb) | not started | R9-11 |
| Signing and notarization | not started; needs the owner | R9-12 |
| Performance soak vs `$TS` (memory, threads, idle CPU over hours) | not started | R9-16 |
| Visual parity sign-off | not started; open issue OI-B3 | R9-15 |
| Parity audit and user guide | not started | R9-17 |
| Cut-over (v2.0.0, merge to `main`) | not started | R9-18 |

## 5. Localization and theme

- Languages: Rust ships 29 (`crates/shell/i18n/*.ftl` and the per-feature `i18n/` folders, imported from the
  original ShareX by `cargo xtask i18n-import`). `$TS` ships English only (`packages/i18n/src/en.ts`), so Rust is
  **ahead** here.
- Theme: dark and light, with the OS preference overridable (`Theme::apply`). Matching the `$TS` palette and spacing
  is part of the visual parity work (01-screens §6).
