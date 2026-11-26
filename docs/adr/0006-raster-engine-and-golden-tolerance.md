# 0006 · Raster engine (skia-safe) and golden tolerance policy

- **Status:** Accepted
- **Date:** 2026-11-27
- **Card:** R0-11
- **Deciders:** owner (+ agent copilot-cli)

## Context

`libs/raster` (R3-01) is the drawing engine under effects, annotations and text. The oracle goldens in
`fixtures/oracle/effects/**` were produced by CanvasKit (Skia) on the CPU. Spike RS2
(`docs/reseach/spikes-rust/RS2-raster.md`, macOS arm64, real runs) compared `skia-safe` 0.158 and `tiny-skia` 0.12 +
`cosmic-text` 0.19 on parity against those goldens, speed, binary size and build time.

Evidence: shadow, glow and draw_line are bit-exact on `skia-safe` (dmax 0) and wrong on `tiny-skia` (shadow dmax 45,
glow dmax 255, two hash mismatches); blur σ 40 is 167 ms vs 424 ms, rounded corners 6 vs 45 ms, the 4K scene with 50
annotations 49 vs 191 ms (both under the 500 ms R3 gate); `tiny-skia` has no image/colour filters or text, so they
were hand written. Binary and clean build are comparable (2.04 MB / 24 s vs 2.31 MB / 35 s).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. `skia-safe` (CPU raster) | Same engine as the oracle: exact parity for blur, shadow, glow, line; image and colour filters, path ops, text built in; 1–7× faster | C++ dependency: prebuilt Skia download at build time (network), source build needs ninja; MIT + BSD-3 licences (accepted by `cargo deny`) |
| B. `tiny-skia` + `cosmic-text` | Pure Rust, no download | No image or colour filters, no blur; manual tint and blur had premultiply/edge bugs; shadow and glow not parity; slower; anti-aliased output differs from CanvasKit |
| C. Both behind a trait | Escape hatch | Two engines to keep in parity; double goldens |

## Decision

Option A. `libs/raster` (package `sx-raster`) wraps `skia-safe` (default features) and exposes only its own types
(`Surface`, `Image`, `Paint`, `Path`, `Shader`, `ImageFilter`, `ColorFilter`, `Font`); no Skia type appears in a
public signature, so the engine can be replaced behind the crate. `tiny-skia` + `cosmic-text` stay the documented
fallback (not in the workspace). Rules the wrapper enforces:

- Pixels cross the boundary as straight RGBA8; images are premultiplied on upload with Skia's rounding, because an
  unpremultiplied upload makes blur premultiply twice (measured: dmax 24 → 0 on `gaussian_blur/default`).
- Sizes are limited to 32 767 per edge and 2^28 pixels; zero size, non-finite numbers and bad buffers return a
  `RasterError`, never a panic.
- Colour matrix offsets are on the 0..255 scale like the `$TS` adapter (the wrapper divides them by 255).

Golden tolerance policy: exact (`Tolerance::EXACT`) for engine-identical and integer effects (solid fills, shadow,
glow, line); ≤ 1 channel level (`Tolerance::FLOAT`) for matrix effects; blur and convolution max ≤ 4 and mean ≤ 1.0
where the oracle is not engine-identical; anti-aliased output by a different rasterizer is a Rust-only golden in
`fixtures/golden/`, never a loosened oracle golden.

## Consequences

- Builds need network access for the first Skia download (cache it in CI); an offline or restricted build needs
  `skia-bindings` environment overrides or the fallback.
- Effects that are plain pixel loops in `$TS` (rounded corners, pixelate, colour matrix, gradient overlay) live in
  `libs/effects` and must port the same arithmetic; the spike showed both engines differ from the oracle identically
  there, so the difference is in the loop, not the engine. The `$TS` gradient-overlay byte-alpha quirk needs a decision
  in its card.
- A 1080p blur is 120–170 ms on either engine, above the < 100 ms adjustment gate: `libs/effects` needs a
  downscale-blur path or preview cache.
- Text parity is NOT VERIFIED until bundled fonts exist (`assets/fonts`) and a text golden is added.
- Watch: Skia version bumps (re-run `cargo test -p sx-raster` goldens), `cargo deny` on the `skia-bindings` build
  dependencies (duplicate `winnow` is a warning only).
