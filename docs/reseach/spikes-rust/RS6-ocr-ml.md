# RS6: OCR engines and ONNX runtime (card R0-15)

Machine: macOS 27.2.1, Apple silicon arm64, Rust 1.100.0. Spike: `spikes/rs6-ocr-ml/` (own workspace).
Reproduce: `cd spikes/rs6-ocr-ml && python3 gen_fixtures.py && cargo run --release --bin ocrbench` (log: `ocrbench.log`).

## Method
14 fixtures with ground truth (`fixtures/truth.json`): 6 English (body, small 12 px, noisy, low contrast, dark code, the `$TS`
`ts-ocr-hello.png`), fr, ru, ja, ko, zh-CN, ar, th, hi. Metric: character accuracy = 1 - Levenshtein / len(truth) on
whitespace-normalised text. Latency = median of warm runs. Engines: Apple Vision (`objc2-vision`, accurate and fast levels),
Tesseract 5.5.4 CLI with `tessdata_fast` packs (also with a 2x upscale, as `$TS` `scaleFactor` does), `ocrs` (pure Rust, ONNX).

## OCR results (14 fixtures)
| Engine | Fixtures read | Mean accuracy | Median latency | Notes |
|---|---|---|---|---|
| Vision accurate | 14 | 99.4 % | 54 ms | all scripts incl. ar, th, hi, zh, ja, ko; no packs |
| Vision fast | 14 | 37.0 % | 17 ms | Latin only; 0 % on non-Latin and on low-contrast English |
| Tesseract 5 (fast packs) | 14 | 88.5 % | 116 ms | Arabic 0 %, ko 82.6 %, zh 80 % |
| Tesseract 5, 2x upscale | 14 | 93.9 % | 163 ms | Arabic 40.9 %, ko 91.3 %, zh 96 % |
| ocrs | 6 (English) | 97.7 % | 206 ms | Latin only; models 2.5 + 9.7 MB; load 8-13 ms |

Cold start: Vision first call 240 ms in a warmed machine, 176-266 ms in a fresh process; the very first call ever on this Mac took
65.7 s (one-time system model preparation, not reproduced; the UI must show a busy state and never block). Tesseract process
spawn 23-44 ms. Vision supports 33 languages (en, fr, it, de, es, pt, zh-Hans/Hant, yue, ko, ja, ru, uk, th, vi, ar, tr, id, cs,
da, nl, no, ms, pl, ro, sv, fi, hi, mr); not he, fa, hu: those still need Tesseract.

## ONNX runtime (`ort` 2.0.0-rc.15, model u2netp 4.6 MB, background removal at 320 px)
| Variant | Binary | Extra files | Load | First run | Warm median | Mask centre/corner |
|---|---|---|---|---|---|---|
| static (`download-binaries`, CPU) | 27.9 MB | none (ORT cached in `~/Library/Caches/ort.pyke.io`, 81 MB build cache) | 3.96 s | 257 ms | 89 ms | 1.00 / 0.00 |
| static, CoreML EP | 27.9 MB | none | 2.79 s | 155 ms | 70 ms | 1.00 / 0.00 |
| `load-dynamic`, CPU | 1.06 MB | `libonnxruntime.1.32.0.dylib` 35.3 MB | 2.82 s | 153 ms | 66 ms | 1.00 / 0.00 |
| `load-dynamic`, CoreML EP | 1.06 MB | same | 2.81 s | 163 ms | 66 ms | 1.00 / 0.00 |

Load time is dominated by graph optimisation and is noisy between runs. The CoreML EP gives no clear win on this small model.
Dynamic loading keeps ORT out of the binary and lets the Models feature download the runtime on demand (matches `$TS`, where
the user supplies their own `.onnx` and the provider is chosen at run time).

## Findings
- Apple Vision is the best macOS engine by a wide margin and needs no downloaded packs. Use `accurate`; `fast` is unusable.
- Tesseract is the portable fallback: weak on Arabic with fast packs, good with upscale; use the `$TS` pre-scale option.
- `ocrs` is the only pure-Rust option but Latin only and slower than Tesseract; not a default.
- `ort` works for CPU and CoreML. Dynamic loading is the lower-size path.

## NOT VERIFIED
- Windows.Media.Ocr (no Windows host): `cargo run --release --bin ocrbench` on Windows after adding a `windows` crate probe.
- Linux Tesseract static/system build, DirectML/CUDA EPs, Linux ORT: run the same bins on Linux.
- Tesseract was measured through the CLI, not through `leptess`/`tesseract-sys` linked statically: `brew`-less build on CI.
- Vision cold start of 65.7 s was seen once; not reproduced.
