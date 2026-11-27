# Migration report: ShareX `$TS` (TypeScript/Electron) → native Rust

**Status:** for owner review · **Date:** 2026-11-22 · **Branch:** `rust_migrate` (from `main` @ `6f1119d1`, `$TS`
v1.1.0) · **Code written:** none.

This report explains what the current project is, what the Rust rebuild will be, how the migration is staged and
verified, what can go wrong, and which decisions are needed before card R0-01 starts. The design itself is in
[`../architect.md`](../architect.md), the rules in [`../convention.md`](../convention.md), the cards in the phase files.

---

## 1. Summary

**What can go wrong, and what this plan does about it (read this if nothing else):**

| # | Risk | Why it matters | What the plan does |
|---|---|---|---|
| 1 | **The rewrite silently loses behaviour** that `$TS` fixed over 541 commits | Parity was the hardest part of `$TS` (410 F-IDs, 205 flow scenarios, 115 screens) | `$TS` becomes the **oracle**: its 3,675 unit-level and 1,019 E2E cases are ported one for one with the same ids; an oracle corpus of `$TS` outputs (R0-09) checks data-shaped behaviour differentially; `cargo xtask trace` enforces coverage; every `$TS` card has exactly one Rust owner |
| 2 | **egui cannot do the overlays fast enough** (transparent, always-on-top, one per display, < 150 ms) | Region capture is ShareX's core value | Spike RS1 (R0-10) before any UI code, with a fallback (raw winit + wgpu overlay windows) |
| 3 | **Effects look different** after changing the rasterizer | 283 effects and 19 annotations; users' presets must render the same | Recommend `skia-safe` (same Skia as the original and `$TS`); spike RS2 measures parity vs the `$TS` goldens before R3 |
| 4 | **Complex scripts and RTL** (ar, fa, he, hi, th) render wrongly in egui | 29 languages are a parity item | Spike RS4; ADR 0013; D-entry if a language cannot ship at v2.0 |
| 5 | **E2E loses its harness**: Playwright drove the DOM; egui has none | 1,019 E2E cases are the parity proof | Control channel + AccessKit inspection (architect §7.13), proven by spike RS5 before R5 |
| 6 | **`$TS` users lose secrets** when moving to v2 | `$TS` encrypts `Secrets.json` with Electron `safeStorage` | RD11: import by decrypting with the per-OS Chromium key; re-entry report as fallback (R4-02) |
| 7 | **Native OS code is the long tail** (window lists, input, system audio, permissions, tray on Linux, Wayland) | 76 of 152 cards need a real OS; most need all three | Spikes RS1/RS3/RS6/RS7 first; native code only in `crates/platform` behind fakes so features never wait for it |
| 8 | **The two products diverge** during the migration | `$TS` keeps shipping fixes on `main` | RD7: bug fixes on `main` add a regression test there; the Rust card owning that area ports it (PROGRESS log + handoff) |
| 9 | **Scope creep** into "while we're at it" redesigns | Delays parity | D18/RD6 parity-first rule; additions need a label and an X-row |
| 10 | **Effort is large**: ≈ 270 agent sessions nominal, 76 cards need local machines | Calendar depends on local-machine availability, not on agent count | §9 estimate; local cards scheduled as their own lane; libraries and kernel (cloud-friendly) run first |

**Decisions needed now** (§8): scope (RD1), UI stack (RD2), raster engine (RD3), native code without helpers (RD5),
parity target (RD6), parallel rewrite (RD7), version and upgrade channel (RD10, RD12), secrets import (RD11), work mode
(RD13), golden source (RD15), `$TS` freeze (RD16), reference machines (RD17).

---

## 2. What this branch contains

### 2.1 Removed (still complete on `main` @ `6f1119d1`)

| Removed | What it was |
|---|---|
| `apps/` (desktop, cli), `packages/` (core, protocol, react, ui-dom, canvaskit, node, tokens, i18n) | The TS/Electron implementation |
| `tools/`, `spikes/`, `fixtures/`, `package.json`, `pnpm-*`, `tsconfig.base.json`, ESLint/Prettier/dependency-cruiser configs, `.npmrc`, `.nvmrc`, `.githooks/`, `.github/` | JS tooling, CI, fixtures (fixtures come back through R0-08 in the Rust layout) |
| `docs/architect.md`, `docs/convention.md`, `docs/plan/` (01-master-parity, 02-performance), `docs/testing/`, `docs/adr/`, `docs/desktop/`, `docs/cli/`, `docs/issue/`, `docs/release/`, `docs/user-guide.md`, dated `docs/review/*` folders, `docs/design/v2/INTEGRATION.md` | TS-specific design, plans, reviews and guides (lessons are carried into the new docs; read the originals on `main`) |

Ignored build output of `main` (`node_modules/`, `dist/`) may still sit in the working tree; it stays git-ignored.

### 2.2 Kept (platform-neutral reference material)

| Kept | Why |
|---|---|
| `docs/reseach/` (research and the TS spike reports) | Research; spike S3 (FFmpeg) is reused. The original source `$ORIG` (`shareX_old/`, 1,803 files) was removed from this branch by the owner and is read from `6f1119d1:docs/reseach/shareX_old/` |
| `docs/flow/` (19 flows, 205 FS-IDs, deviations X1–X16) | Behaviour reference; acceptance checklists |
| `docs/design/` (115 S-IDs, catalog, design system, components, `v2/sharex-design.html` + icons) | Screen inventory and the visual design the theme is generated from |
| `docs/review/sharex-functionality-inventory.md`, `sharex-settings-reference.md` | 410 F-IDs; every settings key with secret/kind/platform flags |
| `LICENSE`, `.editorconfig`, `.gitattributes` | — |

### 2.3 New

`CLAUDE.md` / `AGENTS.md` (Rust rules), `docs/README.md`, `docs/architect.md`, `docs/convention.md`,
`docs/testing.md`, `docs/adr/` (index + template, 19 reserved ADRs), `docs/plan/` (this report, README, protocol,
STATUS, module map, test migration, 10 phase files, 152 cards), `.gitignore` for Rust, `.claude/settings.json` without
the Node comment hook (R0-04 adds the Rust one).

---

## 3. Analysis of the current project (`$TS`)

### 3.1 Size and shape

| Part | Files | Lines | Tests |
|---|---|---|---|
| `@sharex/core` | 583 | 75.5k | 184 files, 2,194 cases |
| `@sharex/ui-dom` | 235 | 25.4k | 72 files, 640 cases |
| `apps/desktop` (main, renderer, overlay, imaging, native host) | 144 | 13.6k | 466 unit cases + 182 E2E files / 1,019 cases / 348 visual baselines |
| `@sharex/node`, `canvaskit`, `protocol`, `react`, `tokens`, `i18n` | 59 | 5.2k | 320 cases |
| `apps/cli` | 22 | 1.5k | 54 cases |
| **Total** | **~1,040** | **~121k** | **3,675 unit-level + 1,019 E2E** |

Plan status on `main`: 217 cards — 122 `done`, 58 `partial`, 2 `in-review`, 35 `todo` (most `todo` are web/mobile,
spikes and original-fixture exports). Released as v1.1.0.

### 3.2 Architecture of `$TS`, and what transfers

| `$TS` layer | Transfers to Rust as | Effort |
|---|---|---|
| `core/domain`, `formats`, pure `features` (≈ 60k lines) | Libraries, **translated** algorithm by algorithm with their tests | Largest by volume, lowest risk |
| `core/services` + stores (≈ 12k) | Kernel features (commands, slices, jobs, reactions) — **redesigned**: services called each other directly; features talk through commands and events | Medium; design-heavy in `tasks` |
| `core/interfaces` + fakes + contract suites | Platform traits + fakes + contract suites (almost 1:1) | Low |
| `@sharex/node` + desktop adapters + Swift helper + PowerShell/C# helper | Native code in `crates/platform` (in process, no helpers) | High: per-OS work |
| `@sharex/ui-dom` + renderer/overlay (React) | egui feature UIs — **rewritten**; behaviour and checklists from the design docs | High: 115 screens |
| `@sharex/protocol`, `@sharex/react`, preload, IPC, imaging utility process | **Dropped** (single process) | Saves work |
| Playwright E2E | Same scenarios over the control channel | High, but scenarios and expected outputs exist |

### 3.3 Problems in `$TS` the Rust design removes

| Problem (source on `main`) | Cause | Rust answer |
|---|---|---|
| ~1 s to first main-window paint on Windows (issue 002) | Electron + Node module load + renderer start | Native start, target < 400 ms to tray |
| ~240 MB idle; up to ~1 GB after heavy use until fixed; ~100 MB per extra renderer (issue 005, plan 02 DP-5..DP-7) | Chromium renderers, V8 high-water marks | One process, blobs released on last reference; target < 80 MB idle |
| 1.1 s PowerShell/C# compile at every Windows start (DP-3) | Window helper as a script | In-process `windows` crate calls |
| Editor 12.5 s full render / 332 ms per move at 4K before fixes (issue 001) | Render → readback → canvas through React | Cached layer textures, CPU pool, < 8 ms target |
| macOS permission lost after each build (issue 004) | Ad-hoc signing | Still a signing problem: R9-12 (Developer ID) — not solved by Rust itself |
| IPC schemas, bridge, binary frames | Process split | Gone |

### 3.4 Assets that make the port tractable

- **Behaviour is fully written down:** flows, screens, functions, settings, deviations — independent of TS.
- **Tests encode parity decisions:** each `$TS` case has a behaviour sentence and ids; translating them is mechanical.
- **`$TS` can produce expected outputs** for inputs nobody wrote by hand (oracle corpus, R0-09).
- **Recorded HTTP exchanges** for every destination, display-layout fixtures, fake FFmpeg behaviours.
- **The same Skia engine** if RD3 is accepted: `$TS` CanvasKit goldens stay meaningful.

---

## 4. Target architecture in one page

Single native process (architect §3–§4): `crates/contracts` (L0) ← `crates/platform` + `libs/*` (L1) ←
`crates/kernel` (L2) ← `features/*` (L3) ← `crates/{ui-kit,shell,control}` + feature `ui` (L4) ← `apps/{desktop,cli,
native-host}` (L5). Every action is a command run through one dispatcher pipeline; jobs (CPU/I/O pools) and effects
run after commit and report back as commands; the UI draws from a read view and pushes intents; the OS is reached
only through platform traits with fakes.

ShareX needs eight deviations from the template (architect §19.2), recorded in ADR 0002:

| # | Deviation | One-line reason |
|---|---|---|
| T1 | Origins `Hotkey`, `Launch`, `NativeMessage`, `Watch`, `Timer` | ShareX is driven by OS events |
| T2 | Documents = editor sessions; tasks = app slice rows | Tasks have no undo and run concurrently |
| T3 | Settings persist as the original Contract files | Lossless import/export |
| T4 | Interactive pipeline steps are `AwaitingUser` task states | No dialogs in commands |
| T5 | Kernel inbox + scheduler | Hotkeys, watchers, callbacks, timers |
| T6 | Kernel blob table | Large images must not be copied |
| T7 | Extra binaries (CLI, native host); FFmpeg child process | Browser-launched host; CLI parity |
| T8 | Pre-created hidden overlay viewports | Hotkey → overlay budget |

The hardest design point is the **task pipeline** (`WorkerTask`): a long, partly interactive, cancellable sequence. It
becomes a pure planner (`libs/pipeline-plan`, ported from `$TS`) plus a state machine in the `tasks` feature where each
step is a job and each completion is a command; persist-before-risk is an invariant (I16) proven by property tests.

---

## 5. Migration strategy

1. **Rewrite in parallel, not in place** (RD7). A strangler inside Electron (napi-rs replacing core modules) was
   considered and rejected: the target removes the process split, the IPC layer and React entirely, so every
   intermediate state would carry both architectures and their costs. `$TS` stays shippable on `main` until v2.0.0.
2. **Bottom-up by risk and dependency:** spikes first (R0), then the headless framework (R1), pure libraries (R2, R3)
   that are cloud-agent friendly and testable without any OS, headless features (R4), and only then native platform
   code and UI (R5–R9).
3. **Tests first, from the oracle.** For every card: translate the `$TS` tests, then write the code. Differential
   checks against `$TS` outputs where behaviour is data.
4. **Same traceability:** the same ids, `/// Covers:` tags, `cargo xtask trace` in report → enforce mode, and phase
   gates that mirror the `$TS` ones (R5 ≈ `$TS` Phase 3 gate, R6 ≈ 4, R7 ≈ 5, R8 ≈ 6, R9 ≈ 7).
5. **Cut-over only at full parity** (R9-17 audit, R9-18): v2.0.0 replaces v1.x; settings and history files are the same
   Contract files, so an upgrade keeps them; secrets are imported (RD11).

Phase overview (README §2 has the gates):

| Phase | Content | Cards | ≈ Sessions |
|---|---|---|---|
| R0 | Workspace, xtask checks, CI, ADRs, fixtures, oracle corpus, 8 spikes | 17 | 24 |
| R1 | Contracts, kernel, platform traits + fakes | 12 | 20 |
| R2 | Pure libraries (config, JSON, name patterns, FFmpeg, metadata, planners, …) | 18 | 24 |
| R3 | Raster, codecs, 283 effects, 19 annotations, editor core, tools | 18 | 37 |
| R4 | Headless features: settings, import, tasks pipeline, history, jobs, … | 14 | 20 |
| R5 | Native platform, ui-kit, shell, control channel, capture, settings UI, 6 E2E suites | 21 | 48 |
| R6 | Editor UI, effects window, pin, viewer | 7 | 12 |
| R7 | Network, uploaders, `.sxcu`, OAuth, upload/history UI, watch folders | 17 | 32 |
| R8 | FFmpeg, devices, system audio, recorder, scrolling, video tools | 10 | 20 |
| R9 | Tools, i18n, integration, native host, CLI, packaging, signing, soak, audit, cut-over | 18 | 31 |
| **Total** | | **152** | **≈ 267** |

---

## 6. Stack choices

| Concern | Choice (Proposed) | Alternative | Decided by | Risk |
|---|---|---|---|---|
| UI | `egui` / `eframe` (wgpu), multi-viewport, AccessKit | iced, Slint, Tauri (webview) | RD2, RS1 | Overlays, text shaping |
| Raster | `skia-safe` (CPU) | `tiny-skia` + `cosmic-text` | RD3, RS2 | +~15–25 MB, C++ toolchain/prebuilt binaries |
| Image codecs | `image`, `png`, `jpeg-encoder`/`zune-jpeg`, `webp`, `gif` + ported quantizers | — | R3-03 | WebP encoder (libwebp) is C |
| Capture | Windows DXGI/WGC + GDI, macOS ScreenCaptureKit/CG, X11 XShm, Wayland portal (`ashpd`) | `xcap` | RS1, ADR 0008 | Mixed DPI, permissions |
| Hotkeys / tray / menus | `global-hotkey`, `tray-icon`, `muda` | own bindings | RS3 | Linux tray needs GTK |
| Clipboard | `arboard` + native file lists / HTML | `clipboard-rs` | R5-03 | File lists per OS |
| Secrets | `keyring` (+ OSCrypt import of `$TS` secrets) | encrypted file | RD11, ADR 0010 | Linux secret service availability |
| Database | `rusqlite` (bundled) | `sqlx` | ADR 0011 | — |
| Network | `ureq` or `reqwest` (inside platform), `suppaftp`, `russh`/`ssh2`, `lettre`, `tiny_http` | — | RS7, ADR 0007 | Cancellation mid-body |
| Zip / XML / JSONPath / XPath / regex | `zip`, `quick-xml`, own JSONPath (Newtonsoft dialect), `sxd-xpath`, `fancy-regex` | `serde_json_path` | ADR 0016 | Dialect gaps |
| QR | `rxing` (ZXing port) | `qrcode` + `rqrr` | R2-17 | — |
| OCR / ML | Windows.Media.Ocr, macOS Vision, Tesseract; `ort` | `ocrs` | RS6, ADR 0014 | Linux OCR packaging |
| Audio playback | `rodio` | platform APIs | R5-01 | — |
| i18n | `fluent` per feature | `rust-i18n` | ADR 0012 | — |
| Logging | `tracing` + redacting layer | `log` | R1-08 | — |
| Packaging | `cargo-packager` or WiX/NSIS, DMG, AppImage/deb | `cargo-bundle` | ADR 0019 | Signing (human) |
| Tests | `cargo test`/`nextest`, `insta`, `proptest`, `cargo fuzz`, `egui_kittest`, `assert_cmd`, `cargo llvm-cov` | — | R0 | — |

All crates must be GPL-3.0-compatible (`cargo deny`, R0-03) and listed in `docs/dependencies.md` (R0-02).

---

## 7. Risk register

| # | Risk | P | I | Mitigation | Owner card |
|---|---|---|---|---|---|
| K1 | egui overlays miss 150 ms or misbehave across monitors/spaces | M | H | RS1 first; winit+wgpu fallback; overlays pre-created | R0-10, R5-11 |
| K2 | Raster parity misses tolerance for some effect families | M | M | Same Skia; per-family tolerance policy in ADR 0006; fix effect by effect | R0-11, R3-* |
| K3 | RTL / complex scripts unsupported in egui text | H | M | RS4; `parley`/`cosmic-text` integration; D-entry per language if needed | R0-13, R9-08 |
| K4 | Control channel / AccessKit too weak for the 1,019 E2E cases | L | H | RS5; `platform.fake.*` for OS-level steps | R0-14, R5-07 |
| K5 | Linux tray + hotkeys + Wayland portals unreliable | H | M | Capability data hides what fails (D19 best-effort); manual evidence | R0-12, R5-04 |
| K6 | System audio per OS without helper processes | M | M | `$TS` P6-06a design reused; in-process ScreenCaptureKit/WASAPI/PipeWire | R8-02 |
| K7 | Wayland recording without MediaRecorder | M | L | Portal ScreenCast → PipeWire → FFmpeg/GStreamer; best-effort | R8-03 |
| K8 | Video player without a browser | M | M | FFmpeg decode to textures; scope to the original player's features | R8-08 |
| K9 | `$TS` secrets cannot be decrypted on some Linux setups | M | L | Re-entry report; no data loss | R4-02 |
| K10 | `$TS` keeps changing during the migration | H | M | Regression test on `main` + PROGRESS log entry; owning Rust card ports it; freeze `$TS` features after R5 | owner |
| K11 | Effort overrun on L cards (UI, native) | H | M | Split rule (> L → split); local lane planning; gates per phase | all |
| K12 | Binary/installer size grows with Skia, fonts, ONNX | M | L | Size budget in `xtask budget`; ONNX and FFmpeg downloaded on demand | R0-17, R9-16 |
| K13 | Golden images were never checked against the original SkiaSharp output | M | M | RD15: `$TS` goldens primary; add original goldens if a Windows export is done (R0-08 step 4) | R0-08, R0-09 |
| K14 | Agents ignore the new rules (comments, UI rule) | M | M | Checkers in hook, pre-commit, `xtask ci`, CI (same four points as `$TS`) | R0-04, R0-06 |

P = probability, I = impact (L/M/H).

---

## 8. Decisions for the owner

Each has a recommendation; the plan assumes it until the owner says otherwise. Mark the answer in this table or in
the ADR the decision becomes.

| # | Question | Options | Recommendation | Blocks |
|---|---|---|---|---|
| RD1 | Scope of the Rust plan | (a) desktop + CLI + native host; (b) also web/mobile later in this plan | **(a)**; libraries stay portable for a future target | R0-02 |
| RD2 | UI toolkit | (a) egui/eframe; (b) Slint; (c) iced | **(a)** (template stack, AccessKit for E2E), confirmed by RS1/RS5 | R5 |
| RD3 | Raster engine | (a) `skia-safe`; (b) `tiny-skia` | **(a)** unless RS2 shows (b) within tolerance and size wins matter more | R3 |
| RD5 | Native code | (a) in-process `windows`/`objc2-*`/`x11rb`/`ashpd`, no helper processes; (b) keep the `$TS` Swift and PowerShell/C# helpers | **(a)**: no start-up compile (DP-3), one process | R5 |
| RD6 | Parity target | (a) `$TS` v1.1.0 (= original + X-rows); (b) the original only | **(a)**; undocumented `$TS` differences follow the original | all |
| RD7 | Migration mode | (a) parallel rewrite, cut-over at parity; (b) incremental inside Electron | **(a)** | all |
| RD10 | Version | (a) 2.0.0; (b) continue 1.x | **(a)** | R9-18 |
| RD11 | `$TS` secrets | (a) import via OSCrypt; (b) ask users to re-enter | **(a)** with (b) as fallback | R4-02 |
| RD12 | Upgrade path for `$TS` users | (a) last 1.x shows a download notice; (b) electron-updater installs the Rust app | **(a)**: simpler, no updater tricks across stacks | R9-18 |
| RD13 | Work mode | (a) direct mode on `rust_migrate`; (b) card mode with PRs | **(a)**, (b) when several agents run in parallel | R0 |
| RD15 | Golden source | (a) `$TS` CanvasKit outputs; (b) wait for original SkiaSharp exports | **(a)**, add (b) when a Windows export exists | R3 |
| RD16 | Freeze of `$TS` features | (a) bug fixes only on `main` from now; (b) features continue | **(a)**: every new `$TS` feature doubles the work | owner |
| RD17 | Reference machines for budgets | Which Mac, Windows PC and Linux box | The ones used for `$TS` issues 002/005 | R0-17 |

---

## 9. Effort and schedule

- **Nominal:** 152 cards ≈ 267 agent sessions (S = ½, M = 1, L = 2½). Expect **+30–50 %** for review rework, spike
  surprises and L-card overruns: **≈ 350–400 sessions**.
- **Lanes:** 76 cards are cloud-friendly (`any`): libraries, kernel, features, uploaders, effects, checks. 76 need local
  machines or the owner (`local-*`, `human`), and most of those need evidence from all three OSes.
- **Calendar is bound by the local lane.** With one local agent per OS working in parallel and 6–8 cloud agents, the
  critical path is R0 spikes → R1 → R4 tasks → R5 shell/overlay → R6/R7/R8 in parallel → R9. A rough order of
  magnitude is 3–5 months of steady work; the R0 spikes (≈ 2 weeks) will tighten this estimate, and R0-17 should
  publish a revised one.
- **Early value:** R2/R3 libraries and `sharex-cli` (R4-12, R9-10) are usable long before the desktop app.

---

## 10. What happens next

1. Owner reviews this report and answers §8 (or accepts the recommendations).
2. R0-01 (workspace) and R0-02 (ADRs 0001–0005) in parallel; then R0-03..R0-06 (checks) and R0-08/R0-09 (fixtures and
   oracle) while the local spikes R0-10..R0-17 run on the three OSes.
3. R0 gate review: spike reports and ADRs 0004, 0006, 0007, 0008, 0012–0014 accepted; budgets in architect §16
   confirmed or revised.
4. R1 starts; R2/R3 library cards start as soon as R0-08/R0-09 and R1-02 are in.

### Review checklist for this report

- [ ] §2: the removed and kept lists are what you intended (anything else to keep, e.g. `docs/user-guide.md`?)
- [ ] §4: deviations T1–T8 are acceptable as template changes
- [ ] §6: stack choices, especially RD2/RD3 and the network crates
- [ ] §7: anything missing from the risk register
- [ ] §8: decisions answered
- [ ] §9: effort acceptable; reference machines named
- [ ] Phase files: card granularity right (152 cards; L cards split further?)
