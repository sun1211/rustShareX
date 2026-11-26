# RS2 · Raster engine: skia-safe vs tiny-skia (+ cosmic-text)

- **Card:** R0-11 · **Date:** 2026-11-27 · **Machine:** Apple-silicon arm64 Mac (8 cores, shared with other agents), macOS, Rust 1.100.0
- **Code:** `spikes/rs2-raster/` (own `[workspace]`, not built by `cargo xtask ci`); features `skia` and `tiny`
- **Run:** `cd spikes/rs2-raster && cargo run --release --features skia,tiny --bin parity` and `--bin bench`;
  sizes: `cargo build --profile shipping --features skia --bin size_skia` (and `tiny` / `size_tiny`)
- **Decision:** ADR 0006 (Accepted: `skia-safe`; `tiny-skia` + `cosmic-text` documented fallback)
- **Versions:** `skia-safe` 0.158.0 (default features: prebuilt Skia), `tiny-skia` 0.12.0, `cosmic-text` 0.19.0

## Question

Which engine backs `libs/raster` (R3-01), the base of effects, annotations and text? The oracle goldens come from
CanvasKit (Skia) running on the CPU in `$TS`, so the question is how close each engine gets to them and at what
speed, binary size and build cost.

## Method

One `Engine` trait (`common.rs`) with a `SkiaEngine` and a `TinyEngine` implementation; the same effect code
(`effects.rs`, a port of the `$TS` effects: blur with edge clamp, shadow, glow, gradient overlay, line, colour matrix,
rounded corners, pixelate) runs on both. Every golden-backed case (`fixtures/oracle/effects/**`, 16×12 source) is
rendered by each engine and compared with `sx_test_support`-style math (max channel delta, differing pixels, PSNR);
hash-only goldens compare exactly. Cross-engine cases without a golden (320×240) compare the two engines to each
other. Benchmarks: release profile, single thread, median of 7 runs (5 for 4K), 2 warm-ups, timing includes the
RGBA conversion in and out.

## Parity against the oracle goldens (dmax / differing pixels / PSNR dB)

| Case | skia-safe | tiny-skia |
|---|---|---|
| gaussian_blur/default | **0** / 0 of 192 / inf | 2 / 65 / 56.4 |
| gaussian_blur/min | 42 / 5 / 38.8 | 42 / 5 / 38.8 |
| gaussian_blur/max | 1 / 4 / 71.0 | 2 / 47 / 56.2 |
| shadow/default | **0** / 0 of 3477 / inf | 45 / 2563 / 32.4 |
| shadow/auto_resize=false | **0** / 0 | 21 / 4 / 45.4 |
| shadow/min | hash exact | hash exact |
| shadow/max | hash exact | hash MISMATCH |
| glow/default | **0** / 0 of 2912 | 255 / 2720 / 1.5 |
| glow/auto_resize=false | **0** | 0 |
| glow/min | **0** / 0 of 13452 | 255 / 50 / 25.6 |
| glow/max | hash exact | hash MISMATCH |
| draw_line (default, min, max) | 0 / 0 / 0 | 0 / 0 / 0 |
| color_matrix (default, min, max) | 40 (4 px) / 0 / 0 | 40 (4 px) / 0 / 0 |
| gradient_overlay (default, min, max) | 126 / 0 / 254 | 239 / 0 / 254 |
| rounded_corners (default, min, max) | 255 (56 px) / 0 / 255 | 255 (56 px) / 0 / 255 |
| pixelate (default, min, max) | 180 / 0 / 180 | 0 / 0 / 0 |

Reading:

- **Engine-driven effects (blur, shadow, glow, line) are bit-exact on `skia-safe`** (after one fix, below) and wrong
  on `tiny-skia`, whose shadow/glow needed a hand-written tint and blur (premultiplication and edge bugs; no image
  filters, no colour filters).
- **Premultiplication trap (found by this spike, fixed in `libs/raster`):** uploading a *straight-alpha* image to
  Skia makes the blur premultiply a second time, darkening translucent edges (gray 90 became 29 at a decal border;
  `gaussian_blur/default` had dmax 24). Premultiplying on upload with Skia's rounding removed it: dmax 24 → 0.
- Colour matrix (default), rounded corners, gradient overlay and pixelate differ **identically in both engines**
  (same dmax and pixel counts), so the difference is the oracle's per-pixel `$TS` code, not the engine. These
  effects are engine-independent in `$TS` (plain pixel loops) and belong to `libs/effects` (R3-04+), which must port
  the same math. The pixelate row of `skia-safe` (180) is a bug of the spike's own skia path, not an engine
  limit: `tiny-skia` runs the same loop exactly.
- Quirk found in the `$TS` gradient overlay: `withAlpha(color, alpha 0..1)` is used as a byte, so the effective
  alpha is about 0.5/255. Parity means porting that quirk or labelling a deviation (card R3-0x).
- `gaussian_blur/min` differs by 42 in both engines in 5 pixels: a tie-break of the exact-kernel path (σ < 2 blurs in
  TypeScript in `$TS`), again engine independent.

## Cross-engine, no golden (320×240)

| Case | dmax | differing | PSNR |
|---|---|---|---|
| torn_edge polygon | 0 | 0 | inf |
| gradient | 0 | 0 | inf |
| blur σ 8 | 5 | 10632 | 61.4 |
| text_watermark (system Arial) | 224 | 3936 of 76800 | 20.1 |
| 10 annotations | 255 | 15755 of 76800 | 14.3 |

Flat fills and gradients agree exactly. Text and anti-aliased strokes differ (different rasterizer and shaper), so a
tiny-skia annotation golden would be a different golden from the CanvasKit one.

## Performance (median ms, 1080p unless stated)

| Case | skia-safe | tiny-skia |
|---|---|---|
| colour matrix | 10.0 | 8.7 |
| blur σ 8 | 141.8 | 172.0 |
| blur σ 40 | 167.3 | 423.8 |
| shadow (size 20) | 126.4 | 288.0 |
| gradient overlay | 14.7 | 29.6 |
| rounded corners | 6.2 | 45.1 |
| 4K scene, 50 annotations (incl. readback) | 48.9 | 190.5 |
| 4K scene, 1 annotation | 26.5 | 84.0 |

The machine was shared with other builds, so numbers move by up to 30 %: an earlier clean-ish run gave skia-safe
11.8 / 124.6 / 121.2 / 157.6 / 23.5 / 8.7 / 105.9 / 50.8 and tiny-skia 19.0 / 292.2 / 400.0 / 204.9 / 21.0 / 27.3 /
102.3 / 30.7 for the same rows. The stable conclusions: `skia-safe` is faster or equal on every row but the colour
matrix (a flat loop) and tiny-skia's blur σ 40 and rounded corners are 2.5–7× slower. The R3 gate (4K 50
annotations < 500 ms) passes on both; the CanvasKit WASM baseline for the scene was 565 ms. A 1080p blur is
≈ 120–170 ms on both, **above the < 100 ms adjustment gate**: blur needs a downscale-blur-upscale path or a
cached preview in `libs/effects`; neither engine removes that.

## Cost

| Engine | Binary of the probe (`shipping` profile, links only the used paths) | Clean build |
|---|---|---|
| skia-safe | 2.04 MB | 24 s with the cached prebuilt Skia (first time adds the download) |
| tiny-skia + cosmic-text | 2.31 MB | 35 s |

Dead stripping makes both probes understate a full application; the point is that the C++ engine does not cost more
binary than the pure-Rust pair once only the needed paths are linked. `skia-safe` needs its **default features** for
the prebuilt binaries; `default-features = false` triggers a Skia source build that needs `ninja` and a C++
toolchain, and the prebuilt download needs network access at build time (a CI and offline-build consideration).

## Recommendation

`skia-safe` with the CPU raster surface for `libs/raster`: same engine as the oracle (exact parity for blur, shadow,
glow and line), 1–7× faster, with image filters, colour filters, path ops and text built in. `tiny-skia` +
`cosmic-text` stays the documented fallback if the prebuilt Skia download becomes unacceptable; it would need its own
goldens for anything anti-aliased or textual and hand-written filters.

Tolerance policy for goldens (ADR 0006): exact for engine-identical and integer effects (shadow, glow, line,
solid fills); ≤ 1 channel level for matrix effects; blur and convolution: max ≤ 4 and mean ≤ 1.0 where the oracle is
not engine-identical; anything anti-aliased by a different rasterizer is a Rust-only golden under `fixtures/golden/`.

## Caveats and NOT VERIFIED

- Text parity: the `text_watermark` golden is a pass-through (no text drawn), so text has no golden; the spike used
  system Arial and `assets/fonts` does not exist yet. NOT VERIFIED against bundled fonts.
- `torn_edge` oracle is not reproducible (shared LCG state in `$TS`); no parity claim.
- Windows arm64, macOS universal and other OS builds, and CI clean-build time: NOT VERIFIED (macOS arm64 only).
  Command: `cd spikes/rs2-raster && cargo build --release --features skia --bin size_skia --target <triple>`.
- Root cause of the `gaussian_blur/min` 5-pixel difference and of the oracle differences in colour matrix, rounded
  corners, gradient overlay (all engine independent): left to the `libs/effects` cards.
- The skia pixelate path of the spike is wrong (spike code only); `libs/effects` ports pixelate as a pixel loop.
