# Phase R9 · Tools, integration and release (v2.0.0)

**Goal:** the remaining tools, translations, OS integration, the native messaging host, CLI parity, updates,
installers, signing, the long-run performance soak, the parity audit, and the cut-over from `$TS` to the Rust app.

**Gate:** the parity audit (R9-17) signs off **every F-ID, FS-ID, S-ID and settings key** as done with its tests, or
out of scope by decision; `cargo xtask trace` enforce mode green for the whole desktop and CLI columns; architect §16
budgets met in the soak (R9-16); installers built and signed for the three OSes; **v2.0.0 tagged**; `rust_migrate`
merged into `main` (R9-18).

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R9-01..R9-08 · 2 → R9-09, R9-10, R9-11 · 3 → R9-12, R9-13, R9-14, R9-16 · 4 → R9-15 (needs every E2E
suite) · 5 → R9-17 · 6 → R9-18.

---

### R9-01 · OCR
- **Lane:** FEAT · **Size:** M · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R0-15 (ADR 0014), R2-17, R5-06 · **Parallel-safe with:** R9-02..R9-08
- **Ports:** P7-01
- **Port from:** `$TS packages/core/src/services/{ocr-service,ocr-packs-service}.ts`, `features/ocr/`, `apps/desktop/src/main/{ocr-host,adapters/tesseract-ocr}.ts`, `ui-dom/src/tools/ocr/*`; X8; screen S-TOOL OCR section
- **Creates / modifies:** `crates/platform/src/native/*/ocr.rs`, `features/domain/tools-data/src/ocr/**`
- **Covers:** F-T-* (OCR), FS-15-* (§1), OCR S-ID
- **Steps:** 1. Engines per ADR 0014; language packs downloaded on demand with the manifest (URL, SHA-256, size, licence); 2. OCR window (language, copy, auto copy, after-capture job).
- **Acceptance:** [ ] `$TS` tests ported; native contract tests per OS; in-process UI tests
- **Verify:** `cargo test -p sx-feature-tools-data -- ocr`
- **Out of scope:** —

### R9-02 · Background remover and Analyze image (AI providers)
- **Lane:** FEAT · **Size:** M · **Fit:** local-any · **Depends on:** R0-15, R3-17, R2-17, R7-01 · **Parallel-safe with:** R9-01
- **Ports:** P7-02, P7-03
- **Port from:** `$TS packages/core/src/services/{background-remover-service,image-analysis-service}.ts`, `features/tools/{background-removal,analyze-image}/`, `packages/node/src/onnx-ml-runtime.ts`, `apps/desktop/src/main/analyze-host.ts`, `ui-dom/src/tools/{background-remover,analyze-image}/*`
- **Creates / modifies:** `crates/platform/src/native/common/ml.rs` (`ort`), `features/domain/tools-data/src/{bg_removal,analyze}/**`
- **Covers:** F-T-* (bg removal, analyze), FS-15-*, their S-IDs
- **Steps:** 1. Model download (manifest, checksum) into `Models/`, inference job on the CPU pool; 2. AI providers (OpenAI, Gemini, OpenRouter) with keys from `SecureStore`, images sent only on user action.
- **Acceptance:** [ ] `$TS` tests ported (recorded exchanges for providers)
- **Verify:** `cargo test -p sx-feature-tools-data -- bg_removal analyze`
- **Out of scope:** —

### R9-03 · Colour picker, screen colour picker, ruler, mouse highlighter
- **Lane:** UI · **Size:** L · **Fit:** local-mac and local-win and local-linux · **Depends on:** R5-11, R5-03, R2-06, R2-17 · **Parallel-safe with:** R9-04
- **Ports:** P7-04, P7-05, P7-06
- **Port from:** `$TS packages/core/src/services/{color-picker-service,screen-color-picker-service,ruler-service,mouse-highlighter-service}.ts`, `apps/desktop/src/main/mouse-highlighter-host.ts`, `ui-dom/src/tools/{color-picker,ruler,mouse-highlighter}/*`; screens S-CAP-02, S-TOOL-24, S-TOOL-25, S-COM colour picker
- **Creates / modifies:** `features/domain/tools-screen/src/{color,ruler,highlighter}/**`
- **Covers:** S-CAP-02, S-TOOL-24, S-TOOL-25, F-T-* (these tools); explicit ids: F-T-04
- **Steps:** 1. Colour picker dialog (models, recent colours, formats); screen colour picker overlay (reuses capture overlay viewports, magnifier); 2. ruler overlay; 3. mouse highlighter (InputHooks, click-through overlay).
- **Acceptance:** [ ] `$TS` tests ported; in-process UI tests
- **Verify:** `cargo test -p sx-feature-tools-screen --features ui`
- **Out of scope:** —

### R9-04 · QR code tool, hash checker, metadata viewer, directory indexer windows
- **Lane:** UI · **Size:** M · **Fit:** local-any · **Depends on:** R2-12, R2-17, R5-06 · **Parallel-safe with:** R9-03
- **Ports:** P7-07, P7-08
- **Port from:** `$TS packages/core/src/services/{qr-tool-service,metadata-service,indexer-service}.ts`, `ui-dom/src/tools/{qr-code,hash-checker,metadata,directory-indexer}/*`; screens S-TOOL QR/metadata, S-TOOL-20, S-TOOL-21
- **Creates / modifies:** `features/domain/tools-data/src/{qr,hash,metadata,indexer}/ui/**`
- **Covers:** S-TOOL-20, S-TOOL-21, QR/metadata S-IDs, F-T-*
- **Steps:** 1. Windows with jobs for hashing large files (progress), QR encode/decode from screen/file/clipboard, metadata view + strip, indexer with output preview and save.
- **Acceptance:** [ ] In-process UI tests; `$TS` service tests ported
- **Verify:** `cargo test -p sx-feature-tools-data --features ui`
- **Out of scope:** —

### R9-05 · Image tools windows
- **Lane:** UI · **Size:** L · **Fit:** local-any · **Depends on:** R3-17, R5-06 · **Parallel-safe with:** R9-04
- **Ports:** P7-09
- **Port from:** `$TS packages/core/src/services/image-tools-service.ts`, `ui-dom/src/tools/image-tools/*`; screens S-TOOL-01..13 (image tools rows)
- **Creates / modifies:** `features/domain/tools-image/**`
- **Covers:** image-tool S-IDs, F-T-* (image tools)
- **Steps:** 1. Combiner, splitter, resizer, converter, thumbnailer, comparer, icon converter, watermark tool windows with CPU jobs and previews.
- **Acceptance:** [ ] In-process UI tests; `$TS` service tests ported
- **Verify:** `cargo test -p sx-feature-tools-image --features ui`
- **Out of scope:** —

### R9-06 · Window tools, clipboard viewer, monitor test, network monitor
- **Lane:** UI · **Size:** M · **Fit:** local-mac and local-win and local-linux · **Depends on:** R5-03, R2-17, R5-06 · **Parallel-safe with:** R9-05
- **Ports:** P7-10, P7-11
- **Port from:** `$TS packages/core/src/services/{window-tools-service,clipboard-viewer-service,network-monitor-service}.ts`, `features/tools/{monitor-test,network-monitor}/`, `ui-dom/src/tools/{window-tools,clipboard-viewer,monitor-test,network-monitor}/*`; screens S-TOOL-22, 23, 26, 27, 28
- **Creates / modifies:** `features/domain/tools-screen/src/{window_tools,clipboard_viewer,monitor_test,network_monitor}/**`, `crates/platform/src/native/*/net_stats.rs`
- **Covers:** S-TOOL-22, 23, 26..28, F-T-*; explicit ids: F-T-24, F-T-25, F-T-28
- **Steps:** 1. Borderless/top-most/inspect (with picker overlay), clipboard viewer (formats), monitor test patterns (full-screen viewport), network monitor (`NetworkStats`).
- **Acceptance:** [ ] In-process UI tests; `$TS` service tests ported
- **Verify:** `cargo test -p sx-feature-tools-screen --features ui -- window clipboard monitor network`
- **Out of scope:** —

### R9-07 · Actions toolbar, quick task menu editor, print
- **Lane:** UI · **Size:** M · **Fit:** local-any · **Depends on:** R2-18, R5-09, R5-01 · **Parallel-safe with:** R9-06
- **Ports:** P7-12, P7-13
- **Port from:** `$TS ui-dom/src/{actions-toolbar,print}/*`, `apps/desktop/src/main/actions-toolbar.ts`, `packages/core/src/services/print-service.ts`, `features/print/`; screens S-SHELL-09, S-SHELL-10, S-SHELL-13, S-COM print + preview
- **Creates / modifies:** `features/domain/{actions-toolbar,print}/**`
- **Covers:** S-SHELL-09, 10, 13, print S-IDs, F-UI-*, F-T-* (print)
- **Steps:** 1. Floating actions toolbar viewport + editor; quick task menu editor; 2. print dialog + preview via `Printer`; SendImageToPrinter after-capture task enabled.
- **Acceptance:** [ ] In-process UI tests; re-enable `pending(R9-07)` cases of R5-20
- **Verify:** `cargo test -p sx-feature-actions-toolbar -p sx-feature-print --features ui`
- **Out of scope:** —

### R9-08 · Translations and theme options
- **Lane:** DATA · **Size:** L · **Fit:** any · **Depends on:** R0-13 (ADR 0012/0013), R1-08 · **Parallel-safe with:** wave 1
- **Ports:** P7-14, P7-15, P0-19
- **Port from:** `$TS packages/i18n/src/{en,languages,validate}.ts`, `$TS tools/validate-translations.mjs`, `$ORIG */Localization/*.resx`
- **Creates / modifies:** `xtask/src/i18n_import.rs`, `xtask/src/i18n.rs` (extends the R1-08 English checks to every
  language), every feature's `i18n/<lang>.ftl`, `features/core/appearance/src/ui/**`
- **Covers:** F-THEME-*, translation rows of F-UI (E2E in R9-14)
- **Steps:** 1. `xtask i18n-import`: `$TS` English catalog → per-feature `en.ftl`; original `.resx` (29 languages) → `.ftl` by key mapping; 2. `xtask i18n` validation rules of `$TS` (missing/unexpected keys, placeholders, English copies with approvals); 3. live language switch; theme options (system/light/dark, accent).
- **Acceptance:** [ ] All 29 languages imported where the original has them; RTL/complex scripts per ADR 0013 (or D-entry); `xtask i18n` green
- **Verify:** `cargo xtask i18n`
- **Out of scope:** —

### R9-09 · OS integration and native messaging host
- **Lane:** APP · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-01, R2-13, R4-05 · **Parallel-safe with:** R9-10
- **Ports:** P7-16, P7-17
- **Port from:** `$TS packages/core/src/services/{integration-service,native-messaging-service}.ts`, `features/integration/`, `apps/desktop/src/main/{os-integration,login-item,adapters/fake-integration}.ts`, `apps/desktop/src/native-messaging-host/*`, `apps/desktop/build.nativehost.mjs`; `docs/flow/18-cli-native-messaging-integration.md`; X13, X16
- **Creates / modifies:** `crates/platform/src/native/*/integration.rs`, `features/domain/integration/**`, `apps/native-host/**`
- **Covers:** F-INT-*, FS-18-* (integration, native messaging), S-COM-08, S-COM-09
- **Steps:** 1. File associations (`.sxcu`, `.sxie`, `.sxb`), shell verbs / Send To / "Upload with ShareX" (Windows registry, macOS Services/Quick Action, Linux `.desktop` actions), run at login (macOS SMAppService incl. DP-2 login launch = silent), delayed registration (X16); 2. `sharex-native-host`: framing, schema, forward to the running app (origin `NativeMessage`) or start it; browser manifests per browser per OS.
- **Acceptance:** [ ] `$TS` tests ported; native contract tests; manual evidence per OS
- **Verify:** `cargo test -p sx-feature-integration -p sharex-native-host`
- **Out of scope:** installers (R9-11)

### R9-10 · Command-line parity: desktop flags and `sharex-cli`
- **Lane:** APP · **Size:** L · **Fit:** local-any · **Depends on:** R4-12, R7-05, R7-03, R3-04, R2-17 · **Parallel-safe with:** R9-09
- **Ports:** P7-18, P10-01, P10-02
- **Port from:** `$TS apps/cli/src/**` + `apps/cli/test`, `apps/cli/e2e`; `$TS docs/cli/{README,convention}.md` (on `main`); `$ORIG ShareXCLIManager`
- **Creates / modifies:** `apps/cli/src/commands/**`, `apps/cli/tests/**`, `docs/cli.md`
- **Covers:** F-INT-* (CLI), FS-18-* (CLI), F-HK-13, F-UP-17, F-UP-18, F-CU-18, F-T-32, F-FX-01/02/05 (CLI side)
- **Steps:** 1. Every `$TS` command (`upload`, `shorten`, `share`, `sxcu test`, `action run|list`, `effects apply`, `hash`, `name`, `qr`, `image …`, `index`, `metadata`, `history list|search`, `ocr`, `config path|import`) with the same flags, `--json`, exit codes, window answers as flags; 2. secrets from the OS keychain (now possible) **and** `SHAREX_SECRETS`/`SHAREX_SECRETS_FILE` for CI compatibility; 3. desktop: every original flag forwarded through single instance; 4. packaging of `sharex-cli` per OS.
- **Acceptance:** [ ] Every `$TS` CLI unit and e2e case ported (`assert_cmd`); `config import` added (the `$TS` gap)
- **Verify:** `cargo test -p sharex-cli`
- **Out of scope:** —

### R9-11 · Update checker, auto-update, installers and packaging tests
- **Lane:** APP · **Size:** L · **Fit:** local-mac and local-win and local-linux · **Depends on:** R4-14, R7-01 · **Parallel-safe with:** R9-10
- **Ports:** P7-19, P7-20
- **Port from:** `$TS apps/desktop/{electron-builder.yml,build/,scripts/}`, `apps/desktop/src/main/{updater,update-host}.ts`, `ui-dom/src/update/*`; `$TS docs/release/*` (on `main`); screen S-COM update
- **Creates / modifies:** `packaging/{windows,macos,linux}/**`, `crates/platform/src/native/*/updater.rs`, `.github/workflows/release.yml`, update S-ID UI, `docs/adr/0019-*.md`
- **Covers:** F-UPD-*, update S-IDs
- **Steps:** 1. Packaging per ADR 0019 (Windows MSI/NSIS via `cargo-packager` or WiX; macOS `.app` + DMG, hardened runtime, entitlements for screen recording/accessibility; Linux AppImage + deb + `.desktop`/metainfo); 2. `Updater`: download, verify signature/checksum, stage, apply on quit; 3. packaging smoke tests (install → start → `--version` → uninstall) in CI.
- **Acceptance:** [ ] Installers built in CI for 3 OSes; update E2E against a fake feed
- **Verify:** `release.yml` dry run
- **Out of scope:** signing certificates (R9-12)

### R9-12 · Signing and notarization
- **Lane:** APP · **Size:** S · **Fit:** human
- **Depends on:** R9-11 · **Parallel-safe with:** R9-13..R9-16
- **Ports:** P7-21
- **Port from:** `$TS docs/issue/004_macos-permission-lost-after-new-build.md`, `$TS docs/release/macos-*.md`
- **Creates / modifies:** CI secrets (owner), `packaging/*` signing config
- **Covers:** —
- **Steps:** 1. Windows Authenticode; macOS Developer ID + notarization + stapling (keeps TCC grants across updates, issue 004); Linux repository signing if published.
- **Acceptance:** [ ] Signed installers; a macOS update keeps Screen Recording permission
- **Verify:** manual checklist
- **Out of scope:** —

### R9-13 · E2E: tool windows and common dialogs
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux · **Depends on:** R9-01..R9-07, R5-07
- **Ports:** P7-24
- **Port from:** `$TS apps/desktop/e2e/{tool-windows,tools-data,tools-scenarios,tools-background-remover,image-tools,system-tools,ocr,ocr-packs,cov-a-*,cov-d-print,w3-tools-a-{analyze-indexer,image-tools,ocr-color-metadata},w3-tools-b-{actions,capture,ruler,window-tools},w3-mac-frozen-tools,visual-tools,visual-w3-tools-b,visual-common}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/tools/*.rs`
- **Covers:** FS-15-*, S-TOOL-01..13, S-TOOL-20..28, S-CAP-02, S-COM-06, S-COM-07, S-COM-07a (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter tools`)
- **Out of scope:** —

### R9-14 · E2E: OS integration, desktop CLI, native messaging, updates, translations, themes
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux · **Depends on:** R9-08..R9-11, R5-07
- **Ports:** P7-25
- **Port from:** `$TS apps/desktop/e2e/{integration-cli,update-flow,update-real-updater,cov-d-update,w3-int-integration,w3-mac-integration,host-impls,idle-release,window-host-release}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/integration/*.rs`
- **Covers:** FS-18-*, FS-01-* (§8 update), S-COM-08, S-COM-09, S-NEW-* (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter integration`)
- **Out of scope:** —

### R9-15 · Visual parity review
- **Lane:** QA · **Size:** M · **Fit:** local-any + human
- **Depends on:** all E2E suites · **Parallel-safe with:** R9-16
- **Ports:** P7-26, P0-12b
- **Port from:** `$TS apps/desktop/e2e/visual/mac/*.png` (348 baselines, on `main`), original screenshots if P0-12b is done
- **Creates / modifies:** `docs/review/visual-parity-rust.md`
- **Covers:** every S-ID (review sign-off)
- **Steps:** 1. Side-by-side sheet per S-ID: Rust baseline vs `$TS` baseline (vs original where available) in light and dark; 2. owner marks each as accepted / fix; fixes become cards.
- **Acceptance:** [ ] Every S-ID signed off
- **Verify:** review document
- **Out of scope:** —

### R9-16 · Performance soak and budgets vs `$TS`
- **Lane:** QA · **Size:** M · **Fit:** local-mac and local-win
- **Depends on:** R5–R8 gates · **Parallel-safe with:** R9-15
- **Ports:** —
- **Port from:** `$TS apps/desktop/bench/{soak,long-idle,windows-real,dev-load-diag,*.bench.test.ts}`, `$TS docs/issue/{001,002,003,005}*.md`
- **Creates / modifies:** `apps/desktop/benches/**`, `xtask/src/budget.rs` (app rows), `docs/reseach/spikes-rust/RS8-baseline.md` (final numbers)
- **Covers:** —
- **Steps:** 1. Port the soak (six phases, 4K fixture screen), long idle, start-up and Windows real-grab benches; 2. run against Rust and `$TS` on the same machines; 3. fix or ticket every budget miss.
- **Acceptance:** [ ] Architect §16 budgets met; the report compares Rust vs `$TS`
- **Verify:** `cargo xtask budget --app`
- **Out of scope:** —

### R9-17 · Parity audit, release verification, user guide
- **Lane:** DOCS · **Size:** L · **Fit:** any + human
- **Depends on:** R9-13..R9-16 · **Unblocks:** R9-18
- **Ports:** P7-23
- **Port from:** `$TS docs/release/parity-audit.md`, `$TS docs/user-guide.md` (on `main`)
- **Creates / modifies:** `docs/release/parity-audit.md`, `docs/release-verification.md` (manual checks), `docs/user-guide.md` (rewritten for v2 with Rust screenshots)
- **Covers:** all ids (audit)
- **Steps:** 1. Every F/FS/S-ID and settings key: done with tests, or out of scope with its D-entry; 2. manual verification list (real hotkeys, permissions, multi-monitor hardware, Wayland, signing, real destinations) executed per OS; 3. user guide.
- **Acceptance:** [ ] Audit signed by the owner; `cargo xtask trace` enforce for everything
- **Verify:** `cargo xtask trace`
- **Out of scope:** —

### R9-18 · Cut-over: v2.0.0 release and merge into `main`
- **Lane:** APP · **Size:** M · **Fit:** human + local-any
- **Depends on:** R9-17, R9-12 · **Unblocks:** —
- **Ports:** —
- **Port from:** `$TS` release process
- **Creates / modifies:** release notes, `main` (merge), `$TS` final 1.2.x notice (RD12) on a `release/1.x` branch
- **Covers:** —
- **Steps:** 1. Tag v2.0.0 on `rust_migrate`; publish installers; 2. last `$TS` release (1.2.x) shows "ShareX 2 is available" with the download link (RD12); 3. merge `rust_migrate` into `main` (the TS tree leaves `main`; `release/1.x` keeps it for fixes); 4. archive `$TS`-only docs references (`main@6f1119d1` stays the citation).
- **Acceptance:** [ ] v2.0.0 published; an upgrade from a `$TS` install keeps settings, history and secrets (R4-02) on each OS
- **Verify:** manual upgrade checklist per OS
- **Out of scope:** —
