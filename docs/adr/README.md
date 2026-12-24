# Architecture decision records

One file per decision: `NNNN-kebab-title.md`, from [`0000-template.md`](0000-template.md). Status: `Proposed`,
`Accepted`, `Superseded by NNNN`, `Rejected`.

Required for (convention §17): a new top-level folder, a new workspace dependency, a Contract change, a boundary
exception, a disabled lint or checker rule, a new platform trait, a template deviation, any deviation from the
convention.

The TypeScript project's ADRs (0001–0022, on `main`) are history. Decisions that still hold are restated here as Rust
ADRs; the card in **Written by** writes each file (and lists it in its **Creates / modifies** line). A `Pending`
ADR is drafted by its spike and accepted by the owner before the cards that depend on it start.

## Reserved numbers

| ADR | Decision | Source | Status | Written by |
|---|---|---|---|---|
| 0001 | GPL-3.0; port code, effects, icons, sounds, translations of the original and of `$TS` with attribution in `NOTICE` | `$TS` ADR 0001 | Proposed | R0-02 |
| 0002 | Native Rust single-process architecture (`docs/architect.md`) and its ShareX deviations T1–T8 | architect §19.2 | Proposed | R0-02 |
| 0003 | Web and mobile are out of scope; libraries stay portable (no OS/UI code) | plan RD1 | Proposed | R0-02 |
| 0004 | UI = egui/eframe multi-viewport; overlays as pre-created parked viewports | RD2, spike RS1 | Accepted (macOS); eframe's loop replaced by ADR 0024 | R0-10 |
| 0005 | Contract codec: typed serde structs + `extra` map + `KnownOrRaw<T>`; original key names | `$TS` ADR 0012, architect §13 | Proposed | R0-02 |
| 0006 | Raster engine (skia-safe vs tiny-skia) and golden tolerance policy | RD3, spike RS2, `$TS` ADR 0019 | Accepted | R0-11 |
| 0007 | No async runtime below the platform; blocking I/O pool; network stack choice | RD4, spike RS7 | Pending | R0-16 |
| 0008 | Capture backend per OS | architect SD4, spike RS1 | Accepted (macOS only) | R0-10 |
| 0009 | FFmpeg CLI is the recorder; argv only from `libs/ffmpeg`; FFmpeg source per OS | `$TS` ADRs 0009, 0018 | Proposed | R2-10 |
| 0010 | Secrets only in `SecureStore` (`keyring`); DPAPI import on Windows; `$TS` `Secrets.json` import | `$TS` ADR 0010, plan RD11 | Proposed | R4-02 |
| 0011 | History in SQLite with the original schema (`rusqlite`, bundled) | `$TS` ADR 0014 | Proposed | R4-09 |
| 0012 | i18n with Fluent, per-feature `.ftl`, imported from `.resx` and `$TS` English catalog | `$TS` ADR 0015, spike RS4 | Pending | R0-13 |
| 0013 | Text shaping and fonts (RTL and complex scripts: ar, fa, he, hi, th) | spike RS4 | Pending | R0-13 |
| 0014 | OCR engines per OS | spike RS6, deviation X8 | Pending | R0-15 |
| 0015 | OAuth app registrations and redirect handling | `$TS` ADR 0020 (X12) | Proposed | R7-04 |
| 0016 | Custom uploader dialects: JSONPath, XPath 1.0, .NET-regex compatibility in Rust | `$TS` ADR 0021 | Pending | R7-03 |
| 0017 | FTPS/SFTP trust on first use | `$TS` ADR 0022 (X9) | Proposed | R7-01 |
| 0018 | Test tags as `/// Covers:` doc comments; trace ownership through `Ports:` | testing.md §6 | Proposed | R0-05 |
| 0019 | Packaging, signing and update channel per OS | plan R9 | Pending | R9-11 |
| 0020 | ONNX runtime (`ort`, load-dynamic) and ScreenCaptureKit system audio dependencies (macOS) | ADR 0014, plan 08 Q1 | Proposed | D5 |
| 0021 | Password cipher of settings backups (`aes-gcm`, `scrypt`, format of `$TS`) | plan 08 Q2 | Proposed | R-17 |
| 0022 | Platform trait for the macOS menu bar and Dock menu (`AppMenus`) | plan 08 Q6 | Proposed | R-19 |
| 0023 | A run's effective task settings travel with its task | v4/03 FR-21 | Proposed | FR-21 |
| 0024 | The UI stack exists only while a window is wanted (own frame loop) | plan v6 design B, v7 K7-08/K7-09/I7-03 | Accepted; the only loop since D-18 | K7-09 |
| 0025 | Studio recording: scope label X19, ids `F-RL-*`, decisions D1 to D18 | plan v8 §5.2 | Proposed | v8 P-03 |
