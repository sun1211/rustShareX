# 0020 · ONNX runtime and system audio dependencies (macOS)

- **Status:** Proposed
- **Date:** 2026-12-13
- **Card:** D5, R-01, R-02 (`docs/plan/v3/08-task-cards.md`, question Q1)
- **Deciders:** owner (+ agent)

## Context

Background removal needs an ONNX runtime (`MlRuntime`, flow 15 §9) and screen recording with system audio needs
ScreenCaptureKit on macOS 13+ (flow 11 §4). `$TS` uses `onnxruntime-node` and a Swift helper
(`apps/desktop/native/macos/sharex-audio.swift`). ADR 0014 already chose `ort` with `load-dynamic` for ML. The RS6 spike
(`docs/reseach/spikes-rust/RS6-ocr-ml.md`) measured it: the `load-dynamic` build is 1.06 MB and the library
(`libonnxruntime.dylib`, 35 MB) stays outside the binary.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. `ort` with `load-dynamic` and `coreml`; ScreenCaptureKit through `objc2-screen-capture-kit`, `objc2-core-media`, `objc2-core-audio-types`, `block2` | No download at build time; same object model as the other macOS backends; the helper process of `$TS` is not needed | The ONNX Runtime library must be supplied (`ORT_DYLIB_PATH`); `block2` becomes a direct dependency (already in `Cargo.lock`) |
| B. `ort` with `download-binaries` (static link) | Nothing to supply | Downloads at build time; +35 MB in the binary; breaks offline builds |
| C. Keep a Swift helper process for audio, as `$TS` | Same code as `$TS` | A second toolchain and a second process to sign and ship |

## Decision

A. In `crates/platform` (macOS only): `ort` 2.0.0-rc.15 with `std`, `load-dynamic`, `coreml`, `api-24` (accepts ONNX Runtime
1.24 or newer); `objc2-screen-capture-kit`, `objc2-core-media`, `objc2-core-audio-types` with only the features the
capture touches; `block2` for the completion handlers. The library path is `ORT_DYLIB_PATH`, else the plain name
`libonnxruntime.dylib` for the dynamic loader. A model source is judged (path, file, checksum) before the library is
opened; a library that is missing or too old is an error, never a panic. System audio refuses with `Permission`
before it asks ScreenCaptureKit (asking is what opens the system prompt).

## Consequences

- The release build must ship or locate `libonnxruntime.dylib` and set `ORT_DYLIB_PATH` (card REL, phase 7).
- Windows and Linux use the same runtime code (`native/common/ml.rs`) with `DirectML` and `CUDA` as the GPU provider; only the library
  name differs (`onnxruntime.dll`, `libonnxruntime.so`).
- System audio on Windows is WASAPI loopback (`windows` crate). On Linux it is `parec` recording the monitor of the default output, so
  PulseAudio and PipeWire both work without a new crate.
- `cargo deny` must accept the licences of the new crates (MIT or Apache-2.0, Zlib OR Apache-2.0 OR MIT).
- Check: `cargo test -p sx-platform --features native-tests --test native_macos_ml` (needs `ORT_DYLIB_PATH`) and
  `--test native_macos_system_audio` (needs the Screen Recording permission of the terminal).
