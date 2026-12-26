# 0014. OCR engines per OS

- **Status:** Proposed (evidence: RS6 on macOS; the engines of Windows and Linux are built, their accuracy is not measured)
- **Date:** 2026-05
- **Card:** R0-15
- **Deciders:** owner

## Context
`$TS` OCR uses Tesseract with 28 tessdata_fast packs and a pre-scale. The port needs offline OCR on three OSes without losing language coverage.

## Options
1. Tesseract everywhere (static or system).
2. Native engine per OS (Vision, Windows.Media.Ocr) with Tesseract fallback.
3. `ocrs` (pure Rust).

## Decision
Option 2 behind an `OcrEngine` trait in `crates/platform`: macOS Apple Vision `accurate` (99.4 % over 14 fixtures, 54 ms, no packs);
Windows Windows.Media.Ocr (NOT VERIFIED, to be measured on Windows); Linux and every language the native engine lacks (he, fa, hu)
use Tesseract with the X8 pack manifest and the 2x pre-scale (93.9 %, 163 ms). `ocrs` is not adopted (Latin only, 206 ms).
ONNX (`ort`) loaded dynamically (`load-dynamic`) for background removal, not for OCR.

Linux runs the `tesseract` program instead of linking the library: nothing has to be compiled, and a crash cannot take the app with it.
The picture and the text go through pipes. A downloaded pack in the app's Tessdata folder wins over the data of the distribution. Without
the program the OCR window says which package is missing.

## Consequences
- Vision "fast" level is never used (37 %).
- Packs are downloaded only for Tesseract languages.
- A Windows measurement is required before this is Accepted.
- Evidence: `docs/reseach/spikes-rust/RS6-ocr-ml.md`.
