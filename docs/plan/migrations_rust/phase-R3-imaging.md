# Phase R3 · Imaging

**Goal:** the imaging core of `$TS` (CanvasKit `Raster`, encoders, GIF, every effect, every annotation, the editor
state machine, beautifier, stitching, image tools) as pure Rust libraries on the raster engine chosen by ADR 0006,
verified pixel by pixel against the `$TS` goldens (RD15).

**Gate:** every effect (232 editor + 51 legacy) and every annotation renderer is within its manifest tolerance; every
legacy preset and `.sxie` fixture round-trips and renders equal to its golden; R3-18 budgets met (1080p adjustment
< 100 ms; 4K / 50 annotations full render < 500 ms; incremental annotation render < 8 ms).

**Rule:** effects are ported **line by line** from `$TS` (which ported the original SkiaSharp code); comment the math
(§7.1). Where the Rust engine differs from CanvasKit (e.g. blur sigma rounding), the difference is measured, recorded
in `fixtures/golden/MANIFEST.md`, and only accepted within the ADR 0006 policy.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R3-01, R3-02 · 2 → R3-03, R3-04 · 3 → R3-05..R3-13 (parallel effect batches), R3-14, R3-15, R3-17 ·
4 → R3-16, R3-18.

---

### R3-01 · `libs/raster`: the drawing engine wrapper
- **Lane:** IMG · **Size:** L · **Fit:** any
- **Depends on:** R0-11 (ADR 0006), R1-02 · **Unblocks:** all of R3 · **Parallel-safe with:** R3-02
- **Ports:** P2-01, P2-02, P2-29
- **Port from:** `$TS packages/core/src/interfaces/raster.ts`, `$TS packages/canvaskit/src/`, `$TS packages/core/src/testing/contracts/raster*`, `$TS packages/canvaskit/test/`
- **Creates / modifies:** `libs/raster/**`
- **Covers:** —
- **Steps:**
  1. Surfaces, images, paints, paths, shaders (linear/radial/sweep gradients), image filters (blur, drop shadow, colour
     matrix, morphology), mask filters, blend modes, text (fonts from `assets/fonts`, shaping per ADR 0013).
  2. `RgbaImage` ↔ engine image conversions without extra copies; premultiplied vs straight handling explicit.
  3. Port the `raster.contract` suite; gradients and colour matrices from `$TS features/color` / `imaging`.
- **Acceptance:** [ ] Contract suite green; `cargo xtask layers` shows no UI dependency
- **Verify:** `cargo test -p sx-raster`
- **Out of scope:** codecs

### R3-02 · Golden-image harness in `crates/test-support`
- **Lane:** IMG · **Size:** S · **Fit:** any
- **Depends on:** R0-09 · **Unblocks:** R3-03..R3-17 · **Parallel-safe with:** R3-01
- **Ports:** P2-03
- **Port from:** `$TS packages/core/src/testing/` (`compareImages`), golden test helpers in `$TS packages/core/test/image-effects/`
- **Creates / modifies:** `crates/test-support/src/{images,golden}.rs`
- **Covers:** —
- **Steps:** 1. `compare_images(actual, expected, Tolerance { max_channel_delta, max_differing_ratio })`, diff PNG output to `test-results/`, `assert_golden!(name, image)` reading tolerance from the manifest; `UPDATE_GOLDENS=1` only for new Rust-only goldens.
- **Acceptance:** [ ] Self-tests with known diffs
- **Verify:** `cargo test -p sx-test-support`
- **Out of scope:** —

### R3-03 · `libs/codecs`: encode/decode, prepare image, GIF encoder and quantizers
- **Lane:** IMG · **Size:** L · **Fit:** any
- **Depends on:** R3-01 · **Unblocks:** R4-07, R8-08 · **Parallel-safe with:** R3-04
- **Ports:** P2-04, P2-05
- **Port from:** `$TS packages/core/src/formats/image/`, tests `imaging/`, `formats/`; `$ORIG HelpersLib/GIF/*`, `IconConverterService`, `TaskHelpers.PrepareImage`
- **Creates / modifies:** `libs/codecs/**`
- **Covers:** F-PIPE-* (encoding), F-TASK-* unit side
- **Steps:**
  1. PNG (`png`), JPEG (quality as the original), WebP, BMP, ICO, TIFF via `image` / dedicated crates; decode limits.
  2. Prepare image: format choice, quality, auto-JPEG above size, PNG bit depth rules, metadata strip on request.
  3. GIF encoder + octree / palette / grayscale quantizers ported from `$TS` (byte-equal outputs to the oracle where
     the algorithm is deterministic).
- **Acceptance:** [ ] All `$TS` cases pass; GIF outputs equal the oracle; fuzz targets for decoders
- **Verify:** `cargo test -p sx-codecs`
- **Out of scope:** video

### R3-04 · `libs/effects` framework: catalog, parameters, presets, `.sxie`, legacy model
- **Lane:** IMG · **Size:** M · **Fit:** any
- **Depends on:** R3-01, R2-01, R2-07 · **Unblocks:** R3-05..R3-13 · **Parallel-safe with:** R3-03
- **Ports:** P2-06
- **Port from:** `$TS packages/core/src/features/image-effects/{catalog,define,parameters,preset,preset-editor,package-assets,types}.ts` + `helpers/`, tests `image-effects/`
- **Creates / modifies:** `libs/effects/src/{catalog,params,preset,package,helpers}.rs`
- **Covers:** F-FX-* unit side
- **Steps:** 1. Effect trait (`id` = original id, parameter schema, `apply`), catalog with batch markers (hot file), preset model keeping the legacy `$type` form, `.sxie` import/export with assets, preset editor operations.
- **Acceptance:** [ ] All `$TS` framework cases pass; every preset fixture round-trips
- **Verify:** `cargo test -p sx-effects -- framework`
- **Out of scope:** effect bodies

### R3-05 · Effects: Adjustments (32)
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Unblocks:** R6-03, R6-05 · **Parallel-safe with:** R3-06..R3-13
- **Ports:** P2-07 · **Port from:** `$TS packages/core/src/features/image-effects/adjustments/` + tests; `$ORIG ShareX.ImageEditor/Core/ImageEffects/Adjustments/*`
- **Creates / modifies:** `libs/effects/src/adjustments/**`, catalog block `adjustments`
- **Covers:** F-FX-*, F-ED-* (effect rows) unit side
- **Steps:** 1. Port each effect with its parameter schema and comments; 2. golden test default + edge per effect.
- **Acceptance:** [ ] 32 effects within tolerance; `$TS` tests ported
- **Verify:** `cargo test -p sx-effects -- adjustments`
- **Out of scope:** —

### R3-06 · Effects: Manipulations (34)
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Unblocks:** R6-03 · **Parallel-safe with:** other batches
- **Ports:** P2-08 · **Port from:** `$TS …/image-effects/manipulations/` + tests; `$ORIG …/ImageEffects/Manipulations/*`
- **Creates / modifies:** `libs/effects/src/manipulations/**`
- **Covers:** F-FX-* unit side
- **Steps / Acceptance / Verify:** as R3-05 (34 effects; `cargo test -p sx-effects -- manipulations`)
- **Out of scope:** —

### R3-07 · Effects: Drawings (13) and drawing helpers
- **Lane:** IMG · **Size:** M · **Fit:** any · **Depends on:** R3-04, R3-02 · **Unblocks:** R6-03 · **Parallel-safe with:** other batches
- **Ports:** P2-09 · **Port from:** `$TS …/image-effects/drawings/` + tests; `$ORIG …/ImageEffects/Drawings/*`
- **Creates / modifies:** `libs/effects/src/drawings/**`
- **Covers:** F-FX-* unit side
- **Steps / Acceptance / Verify:** as R3-05 (13 effects incl. text watermark, image, particles with `.sxie` assets)
- **Out of scope:** —

### R3-08 · Effects: Filters batch 1 (31)
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Unblocks:** R6-03 · **Parallel-safe with:** other batches
- **Ports:** P2-10 · **Port from:** `$TS …/image-effects/filters/` (batch 1 list in `$TS docs/plan/01-master-parity/phase-2-imaging-core.md` P2-10) + tests
- **Creates / modifies:** `libs/effects/src/filters/**` (batch-1 files), catalog block `filters-1`
- **Covers:** F-FX-* unit side
- **Steps / Acceptance / Verify:** as R3-05 (`cargo test -p sx-effects -- filters_1`)
- **Out of scope:** —

### R3-09 · Effects: Filters batch 2 (31)
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Parallel-safe with:** other batches
- **Ports:** P2-11 · **Port from:** as R3-08, batch 2 · **Creates / modifies:** batch-2 files, block `filters-2`
- **Steps / Acceptance / Verify:** as R3-05 (`… -- filters_2`)

### R3-10 · Effects: Filters batch 3 (31)
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Parallel-safe with:** other batches
- **Ports:** P2-12 · **Port from:** as R3-08, batch 3 · **Creates / modifies:** batch-3 files, block `filters-3`
- **Steps / Acceptance / Verify:** as R3-05 (`… -- filters_3`)

### R3-11 · Effects: Filters batch 4 (31)
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Parallel-safe with:** other batches
- **Ports:** P2-13 · **Port from:** as R3-08, batch 4 · **Creates / modifies:** batch-4 files, block `filters-4`
- **Steps / Acceptance / Verify:** as R3-05 (`… -- filters_4`)

### R3-12 · Effects: Filters batch 5 (29)
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Parallel-safe with:** other batches
- **Ports:** P2-14 · **Port from:** as R3-08, batch 5 · **Creates / modifies:** batch-5 files, block `filters-5`
- **Steps / Acceptance / Verify:** as R3-05 (`… -- filters_5`)

### R3-13 · Legacy `ImageEffectsLib` effects (51), 1:1
- **Lane:** IMG · **Size:** L · **Fit:** any · **Depends on:** R3-04, R3-02 · **Unblocks:** R4-07, R6-05 · **Parallel-safe with:** other batches
- **Ports:** P2-15 · **Port from:** `$TS …/image-effects/legacy/` + tests; `$ORIG ShareX.ImageEffectsLib/*` (D15)
- **Creates / modifies:** `libs/effects/src/legacy/**`, block `legacy`
- **Covers:** F-FX-* unit side
- **Steps:** 1. Port every legacy effect with every parameter; 2. after-capture preset fixtures render equal to goldens.
- **Acceptance:** [ ] 51 effects within tolerance; every legacy preset fixture renders equal
- **Verify:** `cargo test -p sx-effects -- legacy`
- **Out of scope:** —

### R3-14 · `libs/beautify`: background panel, watermark, thumbnails
- **Lane:** IMG · **Size:** M · **Fit:** any
- **Depends on:** R3-01, R3-02 · **Unblocks:** R4-07, R6-04 · **Parallel-safe with:** R3-15
- **Ports:** P2-16
- **Port from:** `$TS packages/core/src/features/{beautifier,watermark,thumbnails}/` + tests; `$ORIG MainViewModel.BackgroundState`, `ImageWatermarkService`, `CreateThumbnail`
- **Creates / modifies:** `libs/beautify/**`
- **Covers:** F-BEA-*, F-PIPE-* (watermark, thumbnail) unit side
- **Steps:** 1. Gradient/colour/transparent/image/wallpaper backgrounds, margin, padding, smart padding, radius, shadow, output ratio; watermark layout; thumbnail sizing.
- **Acceptance:** [ ] All `$TS` cases and goldens pass
- **Verify:** `cargo test -p sx-beautify`
- **Out of scope:** —

### R3-15 · `libs/annotations`: 19 annotation models and renderers, insertion assets
- **Lane:** IMG · **Size:** L · **Fit:** any
- **Depends on:** R3-01, R3-02 · **Unblocks:** R3-16, R5-11 (capture-time annotations), R6-* · **Parallel-safe with:** R3-14
- **Ports:** P2-17, P4-11
- **Port from:** `$TS packages/core/src/features/editor/{annotations,render}/` + `editor/style.ts` + tests `editor/`; `$TS` emoji/image/cursor assets; `$ORIG ShareX.ImageEditor/Core/Annotations/*`
- **Creates / modifies:** `libs/annotations/**`, `assets/{emoji,cursors,stickers}/`
- **Covers:** F-ED-* unit side
- **Steps:**
  1. Models for the 19 original `$type`s kept by `$TS` (`Arrow`, `Blur`, `Crop`, `Cursor`, `Ellipse`, `Emoji`,
     `Freehand`, `Highlight`, `Image`, `Line`, `Magnify`, `Number`, `Pixelate`, `Rectangle`, `SmartEraser`,
     `SpeechBalloon`, `Spotlight`, `Text`, `CutOut`) with the original field names (serde) and style; geometry helpers
     (arrow, curved segment, tail, cut-out, smart-eraser fill modes).
  2. Renderers with per-annotation cache keys (version) so the editor can render incrementally (issue 001 lessons:
     dirty rectangle, cached shadows/blur).
- **Acceptance:** [ ] Every annotation golden within tolerance; incremental render equals full render
- **Verify:** `cargo test -p sx-annotations`
- **Out of scope:** interaction (R3-16)

### R3-16 · `libs/editor-core`: tools, interaction state machine, history, image operations
- **Lane:** IMG · **Size:** L · **Fit:** any
- **Depends on:** R3-15, R3-04 · **Unblocks:** R6-* · **Parallel-safe with:** R3-17
- **Ports:** P2-18
- **Port from:** `$TS packages/core/src/features/editor/{editor-core,tools,handles,history,image-operations,hotkeys,tool-options,session,effects-browser,events}.ts` + tests (`$TS packages/core/test/editor/editor-core.test.ts`, `$TS packages/core/test/editor/tool-options.test.ts`, `$TS packages/core/test/editor/effects-browser.test.ts`, `$TS packages/core/test/editor/session.test.ts`); `$ORIG ShareX.ImageEditor/Core/{Editor,History}`
- **Creates / modifies:** `libs/editor-core/**`
- **Covers:** F-ED-*, FS-14-* (editor logic) unit side
- **Steps:**
  1. `EditorCore` as a pure state machine (pointer events in, state + dirty regions out), single selection, handles,
     rotation, hit testing, tool hotkeys.
  2. History mementos (50, 5 canvas snapshots) designed to map onto kernel document undo (R1-07) without copies
     (`Arc` canvas).
  3. Crop / cut-out / rotate / flip / resize canvas with annotation transforms; effects browser model.
- **Acceptance:** [ ] All `$TS` editor cases pass; FS-14 unit scenarios tagged
- **Verify:** `cargo test -p sx-editor-core`
- **Out of scope:** UI (R6)

### R3-17 · `libs/stitching` and `libs/tools-image`
- **Lane:** IMG · **Size:** L · **Fit:** any
- **Depends on:** R3-01, R3-03 · **Unblocks:** R8-05, R9-05, R9-02 · **Parallel-safe with:** R3-16
- **Ports:** P2-19, P2-23, P2-24
- **Port from:** `$TS packages/core/src/features/scrolling-capture/`, `features/tools/{image,image-comparer,icon-converter.ts,background-removal}/` + tests; `$ORIG ScrollingCaptureManager`, `ShareX.Tools/Tools/*`
- **Creates / modifies:** `libs/stitching/**`, `libs/tools-image/**`
- **Covers:** F-SCR-*, F-T-* (image tools) unit side
- **Steps:** 1. Frame comparison and stitching on `RgbaImage`; 2. combiner, splitter, resizer, converter, thumbnailer, comparer, icon converter, background-removal pre/post processing.
- **Acceptance:** [ ] All `$TS` cases and goldens pass
- **Verify:** `cargo test -p sx-stitching -p sx-tools-image`
- **Out of scope:** model inference (R9-02)

### R3-18 · Imaging benchmarks and budgets
- **Lane:** IMG · **Size:** S · **Fit:** local-any
- **Depends on:** R3-05..R3-16 · **Unblocks:** R3 gate · **Parallel-safe with:** —
- **Ports:** P2-28
- **Port from:** `$TS packages/core/bench/*` (or `apps/desktop/bench` imaging rows), `$TS docs/issue/001_editor-realtime-performance.md`
- **Creates / modifies:** `libs/{effects,annotations,editor-core,codecs}/benches/*.rs` (criterion), `xtask/src/budget.rs` rows
- **Covers:** —
- **Steps:** 1. Benches for 1080p adjustments, 4K PNG encode, 4K / 50 annotations full and incremental render, GIF quantize; 2. budgets in `xtask budget` (fail CI on regression > 20 %).
- **Acceptance:** [ ] Budgets of the phase gate met on the reference machine; numbers in the handoff next to `$TS` numbers
- **Verify:** `cargo bench -p sx-effects` · `cargo xtask budget --imaging`
- **Out of scope:** app-level budgets (R9-16)
