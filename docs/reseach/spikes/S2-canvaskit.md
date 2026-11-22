# Spike S2: CanvasKit imaging performance (Node CPU run, partial)

Run 2026-10-19 on macOS 27.0.1 (Apple silicon), Node 24.16.0, `canvaskit-wasm` 0.40.0, by `claude-cli`.
Code: `spikes/s2-canvaskit/{bench,baseline}.mjs`, numbers in `spikes/s2-canvaskit/results.json`.
**State: partial.** Not run: SkiaSharp golden diff, WebGL in Chromium, Electron `utilityProcess`, text drawing, the three
annotation renderers (reasons below).

## Timings (median of 5, ms, CPU raster, draw + RGBA readback)

| Effect (how it is built) | 1080p | 4K |
|---|---:|---:|
| invert (`ColorFilter.MakeMatrix`) | 197 | 780 |
| grayscale (matrix) | 196 | 778 |
| brightness (matrix) | 195 | 777 |
| blur σ=8 (`ImageFilter.MakeBlur`) | 304 | 1220 |
| sharpen 3×3 (SkSL runtime shader) | 1217 | 4889 |
| pixelate (downscale + nearest upscale) | 155 | 621 |
| rotate 90° (canvas matrix) | 106 | 379 |
| gradient shader overlay | 295 | 1171 |
| path stroke (star, 12 px) | 144 | 569 |
| **threshold in plain JS on `Uint8ClampedArray`** | **5.6** | **22.5** |

- WASM load and init: **22 ms**. Process RSS after all runs: about 900 MB (4K surfaces and images are not garbage
  collected; each `Image`, `Surface`, `Paint`, `Path` needs `.delete()`).
- Split at 1080p (`baseline.mjs`): a plain `drawImage` with no filter costs **140 ms**, an invert matrix adds about
  50 ms, and the RGBA readback is only **3.8 ms**. The CPU raster pipeline of this WASM build is the cost, not the
  filter and not the copy out.

## Findings

1. **Per-pixel effects belong in plain TypeScript on `RgbaImage`, not in CanvasKit.** A typed-array loop is 35 to 190 times
   faster than the CanvasKit CPU path (5.6 vs 197 ms at 1080p), keeps the effect code in `@sharex/core` (rule 4: core
   never imports CanvasKit) and is exactly reproducible against the original's formulas.
2. **Use CanvasKit only for what has no cheap JS equivalent:** blur, shaders/gradients, path rendering, text, and
   compositing. Expect 0.1 to 0.3 s per step at 1080p on CPU; WebGL (browser/Electron renderer) is expected to be much
   faster but was not measured.
3. **`ImageFilter.MakeMatrixConvolution` is not exposed** by canvaskit-wasm 0.40. Convolutions must be JS loops or an SkSL
   runtime shader (4.9 s at 4K, so JS is preferable).
4. **`Surface.MakeRaster` does not exist in the JS API;** use `CK.MakeSurface(w, h)` (software). It returns `null` when WASM
   memory is exhausted, so a `Raster` implementation must check for it and free images eagerly.
5. **The default `canvaskit.wasm` (7.1 MB) cannot encode JPEG or WebP** (`encodeToBytes` returns null); the `full` build (8.0 MB, import `canvaskit-wasm/full`) can,
   and decodes both. The adapter uses the full build.
6. WASM load is cheap enough for the CLI and a utility process; memory, not load time, is the cost to manage.

## Draft `Raster` member list (what the ports needed)

`create(width, height)`, `fromRgba(RgbaImage)`, `toRgba()`, `size`, `drawImage(src, x, y, options)`, `drawPath(path, paint)`,
`fillRect`, `setColorMatrix(m)` (as a drawing option), `blur(sigma)`, `shader(linearGradient|radial)`, `transform(rotate, flip, scale)`,
`dispose()`. Text (`drawText`) and `readPixels` are required but text was not exercised.

## Not done, and what blocks it

| Item | Blocker |
|---|---|
| Diff against SkiaSharp goldens (step 2) | The original image editor targets `net10.0` and Avalonia; this Mac has .NET SDK 9.0.201 only. Needs the net10 SDK (or goldens exported on Windows, card P0-10). |
| WebGL in Chromium (step 1) | Needs a Playwright Chromium install and a page harness; not set up in this spike. |
| Electron `utilityProcess` (step 3) | Electron is not installed in the workspace yet (Phase 3). |
| Text and annotation renderers | Need font data and the ported annotation geometry; follow in P2-01/P2-02. |

## Proposed tolerance policy (feeds ADR 0019)

Exact (0 per channel) for per-pixel effects implemented in JS; at most 1 per channel for color-matrix effects that round
differently; filters (blur, convolution) compared with mean error ≤ 1.0 and max ≤ 4 until goldens exist.
