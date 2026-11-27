# Phase R6 · Editor and image UI

**Goal:** the image editor (annotate in task and standalone), the effects window, the Background panel, pin to screen
and the image viewer on top of `libs/editor-core`, `libs/annotations`, `libs/effects` and `libs/beautify`.

**Gate:** R6-07 green on three OSes (every editor tool, command, shortcut and image operation; every flow-14 scenario
and S-ED/S-FX/S-PIN/S-VIEW screen with baselines); editor pointer move < 8 ms per move at 4K with 50 annotations (13
with shadows, the issue-001 scene); annotate-in-task flow green; trace enforce for owned ids.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R6-01 · 2 → R6-02, R6-05, R6-06 · 3 → R6-03, R6-04 · 4 → R6-07.

---

### R6-01 · Editor viewport host: canvas, render cache, interaction, document lifecycle
- **Lane:** UI · **Size:** L · **Fit:** local-any
- **Depends on:** R3-16, R5-06, R5-08 · **Unblocks:** R6-02..R6-04 · **Parallel-safe with:** —
- **Ports:** P4-01, P4-03
- **Port from:** `$TS ui-dom/src/editor/{canvas,interactions,session,editor-view.tsx}`, `apps/desktop/src/main/{editor-host,editor-sessions,editor-transcode,editor-window-size}.ts`, `renderer/editor-window.tsx`; `$TS docs/issue/001_editor-realtime-performance.md`
- **Creates / modifies:** `features/domain/editor/**`
- **Covers:** F-ED-*, FS-14-* (canvas/interaction rows), S-ED-01
- **Steps:**
  1. Document per editor session (`editor.open{source}`, `editor.close`, dirty, `EditorClosed{result}`); kernel undo
     mapped from editor-core history.
  2. Layered render cache on the CPU pool: base, finished annotations (per-annotation cached layers incl. shadows),
     active annotation; dirty-rectangle updates; textures uploaded only for changed tiles.
  3. Pointer/keyboard → `editor.pointer` / `editor.key` commands; zoom/pan as view state; window fit rules.
- **Acceptance:** [ ] Budget met on the issue-001 scene (bench in the handoff); in-process tests
- **Verify:** `cargo test -p sx-feature-editor --features ui` · `cargo bench -p sx-feature-editor`
- **Out of scope:** toolbars

### R6-02 · Editor toolbars, tool options, pickers, context menu, toolbar customisation
- **Lane:** UI · **Size:** L · **Fit:** local-any · **Depends on:** R6-01 · **Parallel-safe with:** R6-05, R6-06
- **Ports:** P4-02
- **Port from:** `$TS ui-dom/src/editor/{toolbar,options,pickers}/*`, `use-editor-options.ts`; screens S-ED-*
- **Creates / modifies:** `features/domain/editor/src/ui/{toolbar,options,pickers,context_menu}.rs`
- **Covers:** S-ED-* (toolbar/picker sections), F-ED-*; explicit ids: S-ED-06
- **Steps:** 1. Every tool button and option panel; colour, arrow style, border style, corner radius, cursor type, step type pickers; context menu; tool hotkeys; customisation.
- **Acceptance:** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-editor --features ui -- toolbar`
- **Out of scope:** —

### R6-03 · Editor image operations and effects in the editor
- **Lane:** UI · **Size:** M · **Fit:** local-any · **Depends on:** R6-01, R3-05..R3-12 · **Parallel-safe with:** R6-04
- **Ports:** P4-04, P4-05
- **Port from:** `$TS ui-dom/src/editor/{operations,effects}/*`
- **Creates / modifies:** `features/domain/editor/src/ui/{operations,effects_browser}.rs`
- **Covers:** S-ED-* (operations, effect browser), F-ED-*
- **Steps:** 1. Crop, cut out, rotate, flip, resize image/canvas dialogs; 2. effect browser with live preview (keyed CPU jobs, latest wins).
- **Acceptance:** [ ] In-process tests; preview < 100 ms at 1080p
- **Verify:** `cargo test -p sx-feature-editor --features ui -- operations effects`
- **Out of scope:** —

### R6-04 · Editor windows and entry points; Background panel
- **Lane:** UI · **Size:** M · **Fit:** local-any · **Depends on:** R6-01, R3-14, R4-07 · **Parallel-safe with:** R6-03
- **Ports:** P4-06, P4-08
- **Port from:** `$TS ui-dom/src/editor/background/*`, editor start screen and dialogs; `docs/flow/14-editor-and-image-flows.md`
- **Creates / modifies:** `features/domain/editor/src/ui/{windows,background,start}.rs`
- **Covers:** FS-14-* (entry rows), S-ED-* (start screen, dialogs, background panel), F-BEA-*
- **Steps:** 1. Annotate in task (`AwaitingUser{Editor}` round trip), standalone editor (file, clipboard, URL), save / save as / copy / upload / print from the editor; 2. Background panel with wallpaper mode (`WallpaperReader`).
- **Acceptance:** [ ] In-process tests; annotate-in-task feature test (capture → edit → continue)
- **Verify:** `cargo test -p sx-feature-editor --features ui -- windows background`
- **Out of scope:** —

### R6-05 · Image effects window and packager
- **Lane:** UI · **Size:** M · **Fit:** local-any · **Depends on:** R3-04, R3-13, R5-06 · **Parallel-safe with:** R6-02, R6-06
- **Ports:** P4-07
- **Port from:** `$TS ui-dom/src/image-effects/*`, `renderer/image-effects-window.tsx`, `apps/desktop/src/main/effects-windows.ts`; screens S-FX-*
- **Creates / modifies:** `features/domain/effects/**`
- **Covers:** S-FX-*, F-FX-*
- **Steps:** 1. Presets list, effect list (51 legacy, D15), parameter editors generated from schemas, preview, `.sxie` packager dialog, confirmation dialogs.
- **Acceptance:** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-effects --features ui`
- **Out of scope:** —

### R6-06 · Pin to screen and image viewer
- **Lane:** UI · **Size:** M · **Fit:** local-any · **Depends on:** R5-06, R2-16 · **Parallel-safe with:** R6-02, R6-05
- **Ports:** P4-09, P4-10
- **Port from:** `$TS ui-dom/src/{pin,image-viewer}/*`, `apps/desktop/src/main/{pin-windows,viewer-windows}.ts`, `packages/core/src/services/{pin-service,image-viewer-service}.ts`; screens S-PIN-*, S-VIEW-01
- **Creates / modifies:** `features/domain/{pin,viewer}/**`
- **Covers:** S-PIN-*, S-VIEW-01, F-PIN-*, F-VIEW-*
- **Steps:** 1. Pinned borderless always-on-top viewports (opacity, zoom, move, shadow, options, start-up pins); 2. image viewer (navigation, zoom, fit).
- **Acceptance:** [ ] In-process tests; the PinToScreen after-capture task enabled
- **Verify:** `cargo test -p sx-feature-pin -p sx-feature-viewer --features ui`
- **Out of scope:** —

### R6-07 · E2E: editor, effects window, pin, viewer
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R6-01..R6-06, R5-07 · **Unblocks:** R6 gate · **Parallel-safe with:** —
- **Ports:** P4-12
- **Port from:** `$TS apps/desktop/e2e/{editor-*,image-effects-window,image-effects-operations,image-viewer,pin-to-screen,cov-d-image-effects,cov-d-pin-options,cov-e-editor-canvas,cov-e-editor-panels,visual-editor}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/editor/*.rs`
- **Covers:** FS-14-*, S-ED-*, S-FX-*, S-PIN-*, S-VIEW-01 (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`cargo xtask e2e --filter editor`)
- **Out of scope:** —
