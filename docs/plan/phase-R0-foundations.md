# Phase R0 · Foundations and spikes

**Goal:** a real, empty Cargo workspace with every check of the convention running in CI on three OSes; the ADRs that
everything else depends on; the fixtures and the `$TS` oracle corpus; and the spikes that settle the risky stack
choices before code is written on top of them.

**Gate:** `cargo xtask ci` green on Windows, macOS, Linux; ADRs 0001–0005 accepted; spike reports RS1–RS8 merged in
`docs/reseach/spikes-rust/` with ADRs 0004, 0006, 0007, 0008, 0012, 0013, 0014 accepted; `fixtures/` and
`fixtures/oracle/` committed with manifests.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R0-01, R0-02 · 2 → R0-03..R0-06, R0-08, R0-09, spikes R0-10, R0-12..R0-16 (parallel) · 3 → R0-07,
R0-11 (needs the R0-09 goldens) · 4 → R0-17 (needs the R0-10 and R0-11 skeletons).

---

### R0-01 · Workspace scaffold
- **Lane:** INFRA · **Size:** M · **Fit:** any
- **Depends on:** — · **Unblocks:** everything · **Parallel-safe with:** R0-02
- **Ports:** P0-01, P0-03, P0-06
- **Port from:** `$TS package.json`, `tsconfig.base.json` (strictness intent), `.editorconfig`, `.gitattributes`
- **Creates / modifies:** `Cargo.toml` (workspace, `[workspace.dependencies]`, `[workspace.lints]`, profiles),
  `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `.cargo/config.toml` (`xtask` alias),
  `crates/{contracts,kernel,platform,test-support}/` with `lib.rs` + crate docs, `xtask/` (empty command dispatcher),
  `NOTICE`; **Hot files:** all root manifests
- **Covers:** —
- **Steps:**
  1. Workspace with `resolver = "3"`, edition 2024, pinned stable toolchain with `rustfmt`, `clippy`, `llvm-tools`.
  2. `[workspace.lints]`: the deny list of convention §7 (`unwrap_used`, `expect_used`, `panic`, `todo`,
     `indexing_slicing` (per-crate opt-in), `print_stdout`, `print_stderr`, `dbg_macro`,
     `wildcard_enum_match_arm`, `undocumented_unsafe_blocks`, `missing_docs`); every crate inherits `lints.workspace = true`.
  3. Profiles: `dev` (opt-level 1 for deps), `release` (lto = "thin", codegen-units = 1, strip), `e2e` (inherits
     release, debug assertions on).
  4. Four skeleton crates with `#![forbid(unsafe_code)]` (platform: only at the trait level) and a doc header.
  5. `xtask` binary with sub-commands stubbed (`ci`, `layers`, …) that exit 0 with "not implemented" until their card.
  6. Verify the `$ORIG` pin: `xtask orig-check` checks that `git rev-parse 6f1119d1:docs/reseach/shareX_old` equals
     the tree id committed in `xtask/orig-pin.toml` (`f40d43e760a10967eddce19db2e0e79b0cc0bd23`) and that
     `docs/reseach/shareX_old/` is **absent** from this branch (it is read from the pin, never re-added). A shallow
     clone without `6f1119d1` fails with the fetch command to run (the missing part of `$TS` P0-01).
- **Acceptance:**
  - [ ] `cargo build --workspace` and `cargo test --workspace` pass on the three OSes
  - [ ] `cargo clippy --workspace -- -D warnings` passes with the deny list active
  - [ ] `cargo xtask orig-check` passes, fails on a wrong tree id, and fails when `docs/reseach/shareX_old/` reappears
- **Verify:** `cargo xtask ci` (stubs) · `cargo xtask orig-check`
- **Out of scope:** CI files (R0-07), real checks (R0-03..R0-06)

### R0-02 · ADRs 0001–0005, dependency register, docs index
- **Lane:** DOCS · **Size:** M · **Fit:** any + human (acceptance)
- **Depends on:** — · **Unblocks:** R0-03, R1-* · **Parallel-safe with:** R0-01
- **Ports:** P0-09, P3-25
- **Port from:** `$TS docs/adr/README.md`, `$TS docs/desktop/convention.md`
- **Creates / modifies:** `docs/adr/0001…0005-*.md`, `docs/dependencies.md`, `docs/README.md` (links), `docs/adr/README.md` statuses
- **Covers:** —
- **Steps:**
  1. Write ADR 0001 (licence), 0002 (architecture + deviations T1–T8), 0003 (web/mobile out of scope), 0005 (Contract
     codec rule) from architect §13/§19 and the report; ADR 0004 as `Proposed` pending RS1. The other reserved ADRs
     are written by the card named in the "Written by" column of `docs/adr/README.md`.
  2. `docs/dependencies.md`: table (crate, version policy, licence, allowed users, build story) seeded with the RD6
     crates; marks C/C++ build dependencies (`skia-safe`, `rusqlite` bundled, `ort`).
  3. Owner reviews and accepts 0001, 0002, 0003, 0005.
- **Acceptance:**
  - [ ] Five ADR files exist; 0001/0002/0003/0005 `Accepted`
  - [ ] Every crate named in architect §19.3 (SD1–SD6) and §6 of the report has a row in `docs/dependencies.md`
- **Verify:** docs review
- **Out of scope:** spike-dependent ADRs

### R0-03 · `xtask` structural checks: layers, boundaries, contracts, duplicates, deny
- **Lane:** INFRA · **Size:** M · **Fit:** any
- **Depends on:** R0-01, R0-02 · **Unblocks:** R0-07 · **Parallel-safe with:** R0-04, R0-05, R0-06
- **Ports:** P0-05
- **Port from:** `$TS .dependency-cruiser.cjs` (rules intent)
- **Creates / modifies:** `xtask/src/{layers,boundaries,contracts,duplicates}.rs`, `xtask/layers.toml` (crate → layer table)
- **Covers:** —
- **Steps:**
  1. `layers`: read `cargo metadata`; map each workspace crate to its layer by path (architect A.2); fail when a
     dependency points up, or when `egui|eframe|winit|wgpu` is reachable from L0–L3 (transitively).
  2. `boundaries`: feature → feature, core → domain, lib → kernel/platform/feature, the library order of architect §5.4,
     native OS crates outside `crates/platform`.
  3. `contracts`: `syn` scan of `crates/contracts` for `fn` items with non-trivial bodies.
  4. `duplicates`: static scan of command id / job handler / viewport id string literals in `contributions.rs` files
     (the start-up check is authoritative; this catches it before running).
  5. Wire `cargo deny check` into `xtask ci`.
  6. Self-tests: fixture crates under `xtask/tests/fixtures/` for each violation (the `$TS lint-fixtures` idea).
- **Acceptance:**
  - [ ] Each check fails on its violation fixture and passes on the workspace
- **Verify:** `cargo test -p xtask` · `cargo xtask layers && cargo xtask boundaries`
- **Out of scope:** comments, ui-rule, trace

### R0-04 · Comment checker (convention §7.1) and its four enforcement points
- **Lane:** INFRA · **Size:** M · **Fit:** any
- **Depends on:** R0-01 · **Unblocks:** every code card · **Parallel-safe with:** R0-03, R0-05, R0-06
- **Ports:** —
- **Port from:** `$TS tools/check-comments.mjs`, `$TS tools/comment-baseline.json`, `$TS .githooks/pre-commit`
- **Creates / modifies:** `xtask/src/comments.rs`, `xtask/comment-baseline.toml` (empty), `.githooks/pre-commit`,
  `.claude/settings.json` (PostToolUse hook `cargo xtask comments --hook`), `xtask/tests/fixtures/comments/`
- **Covers:** —
- **Steps:**
  1. `syn` visitor per function: count statements; require a comment on/above each `if`, `if let`, `match`, `for`,
     `while`, `loop`, `let … else`, early `return` in functions of 3+ statements (run rule for same-kind one-liners).
  2. Regex constructions need a comment within 4 lines; `unsafe` blocks need `// SAFETY:`.
  3. Density: `ceil(statements / 12)` comment lines for functions of 5+ statements; doc comments excluded.
  4. Modes: whole repo, `--staged` (pre-commit), `--hook` (reads the Claude hook JSON from stdin, checks the edited
     file, prints violations for the agent).
  5. Baseline file that may only shrink (`--update-baseline` refuses to add entries).
- **Acceptance:**
  - [ ] Fixtures: each rule has a failing and a passing example
  - [ ] Hook prints the violation with file:line for an edited `.rs` file and is silent for other files
- **Verify:** `cargo test -p xtask -- comments` · `cargo xtask comments`
- **Out of scope:** —

### R0-05 · Traceability checker `xtask trace` and the Ports rule
- **Lane:** INFRA · **Size:** L · **Fit:** any
- **Depends on:** R0-01 · **Unblocks:** every card's acceptance · **Parallel-safe with:** R0-03, R0-04, R0-06
- **Ports:** P1-33
- **Port from:** `$TS tools/check-trace.mjs`, `$TS tools/trace/`, `$TS tools/trace-exemptions.json`, `$TS docs/plan/01-master-parity/tools/gen_trace.py`
- **Creates / modifies:** `xtask/src/trace/{ids,tags,ports,matrix}.rs`, `xtask/src/{status,port_count}.rs`,
  `xtask/trace-exemptions.toml`, `docs/testing-matrix.md` (generated), `docs/adr/0018-*.md`
- **Covers:** —
- **Steps:**
  1. Read F-IDs (inventory), FS-IDs (flow tables), S-IDs (design index), settings keys (settings reference) with
     their `$TS` owner cards and the "user-visible" / "needs E2E" markers exactly as `check-trace.mjs` does.
  2. Read the Rust cards (`docs/plan/phase-R*.md`): id, status (from `STATUS.md`), **Ports** line → map `$TS` card →
     Rust card; `--check-ports` fails if a `$TS` card is unmapped and not listed in `module-map.md` §4.
  3. Scan `**/*.rs` for `/// Covers: [ID]…` above `#[test]`/`#[test_case]` items; classify unit vs E2E by path
     (`apps/desktop/tests/e2e/` = E2E).
  4. Report vs enforce mode per id (owning Rust card done → enforce); `--card <id>` limits to one card.
  5. Carry over `$TS` exemptions after review (each needs a reason; the D11 ids stay).
  6. Write `docs/testing-matrix.md`.
  7. `cargo xtask status`: regenerate `docs/plan/STATUS.md` from the phase files, keeping Status, Owner and Notes;
     `cargo xtask port-count --card <id>`: `$TS` case count of the card's **Port from** test files vs the Rust
     cases tagged for it (test-migration.md §2 rule 3).
  8. Ranges in `module-map.md` §4 (`P8-00 … P8-09`) expand to every card in between.
  9. ADR 0018 (test tags and trace ownership) from testing.md §6.
- **Acceptance:**
  - [ ] On the current repo: 410 F, 205 FS, 115 S ids read; every `$TS` card mapped or dropped (`--check-ports` green)
  - [ ] A test tagged `/// Covers: [F-RGN-07]` under `apps/desktop/tests/e2e` counts as E2E for F-RGN-07
- **Verify:** `cargo test -p xtask -- trace` · `cargo xtask trace --check-ports`
- **Out of scope:** —

### R0-06 · UI rule checker (convention §8)
- **Lane:** INFRA · **Size:** S · **Fit:** any
- **Depends on:** R0-01 · **Unblocks:** UI cards · **Parallel-safe with:** R0-03..R0-05
- **Ports:** P0-04
- **Port from:** `$TS eslint.render.config.js` (intent), `$TS tools/lint-fixtures/`
- **Creates / modifies:** `xtask/src/ui_rule.rs`, `xtask/tests/fixtures/ui_rule/`
- **Covers:** —
- **Steps:**
  1. Find drawing functions: in `features/*/src/ui/**`, `crates/shell`, `crates/ui-kit`, any fn with a parameter of type
     `&mut Ui` / `&mut egui::Ui` / `&egui::Context`, recursing into closures passed to them.
  2. Fail on `if`/`match` arms with more than one statement (except early `return`), and on `if`/`match` expressions
     used as call arguments; allow `let … else { return }`.
  3. Exempt `egui::Painter`-only functions (no widget calls) and functions marked with an ADR comment.
- **Acceptance:** [ ] Fixtures for the ❌/✅ examples of convention §8.2 fail/pass
- **Verify:** `cargo test -p xtask -- ui_rule`
- **Out of scope:** —

### R0-07 · CI workflows and PR template
- **Lane:** INFRA · **Size:** M · **Fit:** any + local-any (runner checks)
- **Depends on:** R0-03, R0-04, R0-05, R0-06 · **Unblocks:** gate · **Parallel-safe with:** spikes
- **Ports:** P0-02, P0-08
- **Port from:** `$TS .github/workflows/{ci,e2e,release,bench}.yml`, `$TS .github/pull_request_template.md`
- **Creates / modifies:** `.github/workflows/{ci,e2e,native,fuzz,release}.yml`, `.github/pull_request_template.md`
- **Covers:** —
- **Steps:**
  1. `ci.yml` on push/PR to `rust_migrate`: matrix (windows-latest, macos-14, ubuntu-22.04), `rust-cache`,
     `cargo xtask ci`, `cargo nextest run --workspace`, `cargo llvm-cov` report.
  2. `native.yml`: native contract suites (`--features native-tests -- --ignored`) per OS (Linux under xvfb +
     a D-Bus session for portals/secret service).
  3. `e2e.yml`: build `sharex --features e2e`, run `cargo xtask e2e` per OS (xvfb on Linux), upload `test-results/`.
  4. `fuzz.yml` weekly (nightly toolchain), `release.yml` placeholder (R9-11).
  5. PR template from AGENT_PROTOCOL §7.
- **Acceptance:** [ ] All workflows green on an empty-but-real workspace on the three OSes
- **Verify:** CI run links in the handoff
- **Out of scope:** signing (R9-12)

### R0-08 · Fixtures: import from `$TS` and the original
- **Lane:** DATA · **Size:** L · **Fit:** any + local-win (original exports)
- **Depends on:** R0-01 · **Unblocks:** R2-*, R3-*, R7-* · **Parallel-safe with:** R0-09, spikes
- **Ports:** P0-10, P0-11
- **Port from:** `$TS packages/core/fixtures/`, `$TS packages/core/test/**/fixtures`, `$TS fixtures/{display-layouts,fake-ffmpeg}`,
  `$TS tools/{gen-display-fixtures,fetch-sxcu-corpus}.mjs`, `$TS docs/release/parity-audit.md` (fixture gaps)
- **Creates / modifies:** `fixtures/**` (architect A.1 list), `fixtures/MANIFEST.md`, `fixtures/golden/MANIFEST.md`,
  `xtask/src/fixtures.rs` (`fetch-sxcu-corpus`, `gen-display-layouts`)
- **Covers:** —
- **Steps:**
  1. Copy every `$TS` fixture set into the Rust layout; one MANIFEST row per file group (source = `$TS 6f1119d1` or
     original version, what it covers).
  2. Port the two fixture tools to `xtask` (display layouts PNG + JSON; public `.sxcu` corpus fetch, git-ignored
     output as in `$TS`).
  3. Turn `$TS fixtures/fake-ffmpeg` into a documented behaviour table (what each scripted run prints) for
     `FakeProcessRunner` (R1-11) and a small Rust test binary `fixtures/fake-ffmpeg/` built by `xtask`.
  4. Original exports (local-win): if a Windows machine with ShareX 21 is available, export settings, workflows,
     uploaders config, history DB and `.sxb` per the `$TS` P0-10 card text; otherwise record the gap in the manifest.
  5. `fixtures/ts-install/`: a `$TS` v1.1.0 personal folder after a scripted session (placeholder secrets).
- **Acceptance:**
  - [ ] Every `$TS` fixture file present with a manifest row; none contains a real secret (grep check in `xtask ci`)
  - [ ] `fixtures/ts-install/` exists with its manifest row
- **Verify:** `cargo xtask fixtures --check`
- **Out of scope:** golden images (R0-09)

### R0-09 · `$TS` oracle corpus (differential expected values)
- **Lane:** DATA · **Size:** L · **Fit:** local-any (Node 22 + pnpm on a `$TS` worktree)
- **Depends on:** R0-01 · **Unblocks:** R2-*, R3-*, R7-* · **Parallel-safe with:** R0-08
- **Ports:** —
- **Port from:** `$TS` test harness (`packages/core/test/**`, `@sharex/canvaskit` CPU, `compareImages`)
- **Creates / modifies:** `fixtures/oracle/**` (data only), `fixtures/oracle/MANIFEST.md`,
  `docs/plan/handoffs/R0-09.md` (how to regenerate). The generator scripts live on a throwaway branch
  `oracle/export` off `main` and are **not** merged into `rust_migrate`
- **Covers:** —
- **Steps:**
  1. On a `$TS` worktree, add exporters that call the `$TS` code and write JSON/PNG:
     - golden PNGs for all 232 editor + 51 legacy effects × (default + edge) parameter sets, and for every annotation
       type and beautifier mode (CanvasKit CPU);
     - name-pattern evaluations (fixed clock/random) over the `$TS` test inputs + 500 generated patterns;
     - FFmpeg argv for every recording/option combination in the `$TS` tests + a generated matrix;
     - pipeline plans for every `AfterCaptureTasks` × `AfterUploadTasks` combination used in tests;
     - settings round-trip outputs (`$TS` codec written files) for every settings fixture;
     - upload request shapes per destination from the `$TS` recorded exchanges;
     - metadata reader outputs for every metadata fixture.
  2. Commit only the outputs with a manifest (generator, `$TS` commit, date, count).
- **Acceptance:**
  - [ ] Corpus counts recorded: ≥ 566 effect goldens, every annotation type, every destination
  - [ ] Regeneration steps documented and reproducible on another machine (checksums match)
- **Verify:** `cargo xtask fixtures --check-oracle`
- **Out of scope:** Rust code using it

### R0-10 · Spike RS1: egui multi-viewport overlays and capture latency
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R0-01 · **Unblocks:** ADR 0004, 0008, R5-02, R5-11 · **Parallel-safe with:** other spikes
- **Ports:** P0-14
- **Port from:** `$TS docs/reseach/spikes/s1-macos-capture-overlay.md` (kept in this branch), `$TS apps/desktop/src/main/overlays/`, `capture-warmup.ts`, `native-display-grabber.ts`
- **Creates / modifies:** `spikes/rs1-overlays/` (throwaway crate, excluded from the workspace default members),
  `docs/reseach/spikes-rust/RS1-overlays-capture.md`, ADR 0004 and 0008 drafts
- **Covers:** —
- **Steps:**
  1. eframe app with one hidden, transparent, borderless, always-on-top viewport per display, created at start.
  2. Grab every display per OS (Windows: DXGI duplication / WGC vs GDI; macOS: ScreenCaptureKit vs CGDisplay; X11:
     XShm; Wayland: portal Screenshot), measure grab time at 1080p/4K and mixed DPI.
  3. On a fake hotkey: grab → upload textures → show overlays; measure press → first visible frame (target < 150 ms).
  4. Pixel-exact crop on two displays with different scale factors; focus/keyboard in the overlay; Esc; cursor over
     the overlay; macOS full-screen spaces and menu bar; Windows taskbar; multiple monitor arrangements.
  5. Evaluate `xcap` against hand-written per-OS code.
- **Acceptance:**
  - [ ] Report with numbers per OS; ADR 0004 and 0008 drafted with the chosen approach and fallbacks
  - [ ] Go/no-go statement for egui overlays (if no-go: a raw winit + wgpu overlay window plan)
- **Verify:** report review
- **Out of scope:** production code

### R0-11 · Spike RS2: raster engine parity and performance
- **Lane:** QA · **Size:** L · **Fit:** local-any
- **Depends on:** R0-09 (goldens) · **Unblocks:** ADR 0006, R3-01 · **Parallel-safe with:** other spikes
- **Ports:** P0-15
- **Port from:** `docs/reseach/spikes/S2-canvaskit.md`, `$TS packages/canvaskit/src/`, `$TS packages/core/src/interfaces/raster.ts`
- **Creates / modifies:** `spikes/rs2-raster/`, `docs/reseach/spikes-rust/RS2-raster.md`, ADR 0006 draft
- **Covers:** —
- **Steps:**
  1. Implement the `$TS Raster` subset with `skia-safe` (CPU) and with `tiny-skia` (+ `cosmic-text` for text).
  2. Port 10 representative effects (blur, shadow, pixelate, colour matrix, rounded corners, glow, torn edge, text
     watermark, gradient background, sharpen) and 3 annotation renderers (arrow with shadow, text with outline,
     magnify).
  3. Compare against the `$TS` goldens (RS2 decides the tolerance policy per effect family).
  4. Measure: 1080p adjustment (< 100 ms), 4K full render of 50 annotations, binary size added, build time on CI,
     cross-compile story (macOS universal, Windows arm64).
- **Acceptance:** [ ] Report with diff numbers, timings and sizes; ADR 0006 drafted (engine + tolerance policy)
- **Verify:** report review
- **Out of scope:** production code

### R0-12 · Spike RS3: tray, global hotkeys, menus, single instance with eframe
- **Lane:** QA · **Size:** M · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R0-01 · **Unblocks:** R5-04, R5-01 · **Parallel-safe with:** other spikes
- **Ports:** — · **Also uses:** P0-18
- **Port from:** `$TS apps/desktop/src/main/{tray,tray-menu,single-instance,adapters/electron-global-hotkeys}.ts`, `docs/reseach/spikes/s5-macos-platform.md`
- **Creates / modifies:** `spikes/rs3-shell-os/`, `docs/reseach/spikes-rust/RS3-tray-hotkeys.md`
- **Covers:** —
- **Steps:**
  1. `tray-icon` + `muda` + `global-hotkey` inside the eframe event loop on each OS (Linux: GTK requirement of
     `tray-icon`, AppIndicator vs StatusNotifier; Wayland GlobalShortcuts portal via `ashpd`).
  2. macOS: menu-bar-only app (no Dock icon) toggle, app menu, Dock menu; Windows: tray left/double/middle click.
  3. Single instance + argv forwarding (`interprocess` local socket / named pipe), macOS "open document" events.
  4. Hotkey registration failures (in use) reported per binding.
- **Acceptance:** [ ] Report with a working matrix per OS and the chosen crates; open issues listed
- **Verify:** report review
- **Out of scope:** —

### R0-13 · Spike RS4: text, fonts, RTL and complex scripts in egui; Fluent
- **Lane:** QA · **Size:** M · **Fit:** local-any
- **Depends on:** R0-01 · **Unblocks:** ADR 0012, 0013, R5-05, R9-08 · **Parallel-safe with:** other spikes
- **Ports:** —
- **Port from:** `$TS packages/i18n/src/languages.ts` (29 languages incl. ar, fa, he, hi, th, ja, ko, zh)
- **Creates / modifies:** `spikes/rs4-text/`, `docs/reseach/spikes-rust/RS4-text-i18n.md`, ADR 0012/0013 drafts
- **Covers:** —
- **Steps:**
  1. Render sample strings of all 29 languages in egui with bundled Noto subsets and system-font fallback.
  2. Check shaping and bidi (Arabic, Persian, Hebrew, Hindi, Thai) in labels, text edits and menus; evaluate egui's
     current text pipeline vs a `parley`/`cosmic-text` integration.
  3. Fluent: plurals, placeholders, fallback to English, live language switch (X11 deviation).
  4. Font size cost (binary) and first-frame time with CJK fonts.
- **Acceptance:** [ ] Report: languages that render correctly; the plan for the rest (fallback or D-entry)
- **Verify:** report review
- **Out of scope:** —

### R0-14 · Spike RS5: control channel, AccessKit inspection, input injection, screenshots
- **Lane:** QA · **Size:** M · **Fit:** local-any
- **Depends on:** R0-01 · **Unblocks:** R5-07 · **Parallel-safe with:** other spikes
- **Ports:** —
- **Port from:** `$TS apps/desktop/src/main/test-api.ts`, `$TS apps/desktop/e2e/support/*`
- **Creates / modifies:** `spikes/rs5-control/`, `docs/reseach/spikes-rust/RS5-control-channel.md`
- **Covers:** —
- **Steps:**
  1. eframe app with two viewports; TCP server thread → UI thread bridge; `ui.inspect` from the AccessKit tree;
     `ui.clickId` as injected egui events; `ui.screenshot` via `ViewportCommand::Screenshot`.
  2. Settled detection (no repaint requested, no pending intents).
  3. Run on xvfb (Linux) and headless CI macOS/Windows runners; measure round-trip time per call.
- **Acceptance:** [ ] Report: works on all three CI runners; round-trip numbers; limitations
- **Verify:** report review
- **Out of scope:** —

### R0-15 · Spike RS6: OCR engines and ONNX runtime
- **Lane:** QA · **Size:** M · **Fit:** local-mac and local-win
- **Depends on:** R0-01 · **Unblocks:** ADR 0014, R9-01, R9-02 · **Parallel-safe with:** other spikes
- **Ports:** —
- **Port from:** `$TS apps/desktop/src/main/adapters/tesseract-ocr.ts`, `$TS packages/core/src/services/{ocr-service,ocr-packs-service,background-remover-service}.ts`, `$TS packages/node/src/onnx-ml-runtime.ts`
- **Creates / modifies:** `spikes/rs6-ocr-ml/`, `docs/reseach/spikes-rust/RS6-ocr-ml.md`, ADR 0014 draft
- **Covers:** —
- **Steps:**
  1. Windows.Media.Ocr (original engine, via `windows`), macOS Vision (`objc2-vision`), Tesseract (system or
     static build) on Linux and as a fallback; `ocrs` as a pure-Rust option; accuracy on the `$TS` OCR fixtures.
  2. `ort` with the `$TS` background-removal model: load-dynamic vs static, download size, CPU time.
- **Acceptance:** [ ] Report and ADR 0014 draft; language-pack story per engine (X8 manifest kept)
- **Verify:** report review
- **Out of scope:** —

### R0-16 · Spike RS7: network stack, cancellation and progress
- **Lane:** QA · **Size:** M · **Fit:** local-any
- **Depends on:** R0-01 · **Unblocks:** ADR 0007, R7-01 · **Parallel-safe with:** other spikes
- **Ports:** —
- **Port from:** `$TS packages/node/src/{node-http-client,ftp-client,sftp-client,smtp-client,loopback-oauth-receiver}.ts`
- **Creates / modifies:** `spikes/rs7-net/`, `docs/reseach/spikes-rust/RS7-network.md`, ADR 0007 draft
- **Covers:** —
- **Steps:**
  1. Compare `ureq` (blocking) and `reqwest` (blocking/async inside the platform) for: streaming multipart upload with
     progress, cancel mid-body and mid-response, proxy (HTTP/SOCKS, `ProxyInfo`), timeouts, rustls vs native TLS,
     HTTP/2.
  2. FTP/FTPS (`suppaftp`), SFTP (`russh` + `russh-sftp` vs `ssh2`), SMTP (`lettre`); TOFU pinning hooks.
  3. OAuth loopback listener (`tiny_http`).
- **Acceptance:** [ ] Report and ADR 0007 draft (crates, TLS choice, cancellation design)
- **Verify:** report review
- **Out of scope:** —

### R0-17 · Spike RS8: start-up, memory and size baseline vs `$TS`
- **Lane:** QA · **Size:** M · **Fit:** local-mac and local-win
- **Depends on:** R0-10, R0-11 (skeleton parts) · **Unblocks:** architect §16 budgets, R9-16 · **Parallel-safe with:** —
- **Ports:** —
- **Port from:** `$TS apps/desktop/bench/*` (start-up, soak, windows-real), `$TS docs/issue/002`, `005` (methods)
- **Creates / modifies:** `spikes/rs8-baseline/`, `docs/reseach/spikes-rust/RS8-baseline.md`, architect §16 table update
- **Covers:** —
- **Steps:**
  1. Measure `$TS` v1.1.0 on the reference machines with its own benches (start → tray, idle footprint, after
     100 4K captures, idle CPU) so both sides use the same machines.
  2. Measure a skeleton eframe app with tray, 2 hidden overlay viewports, skia linked: start → tray, idle RSS/
     footprint, binary/installer size.
  3. Confirm or revise the Rust targets in architect §16 (owner approves).
- **Acceptance:** [ ] Both measurement sets in the report; §16 targets approved
- **Verify:** report review
- **Out of scope:** —
