# 0025 · Studio recording (deviation X19)

- **Status:** Proposed. The decisions marked ASSUMED take the recommended option of plan v8 §5.2 until the owner answers
- **Date:** 2026-12-24
- **Card:** plan v8 P-03 (`docs/plan/v8/PLAN.md`)
- **Deciders:** owner (+ agent)

## Context

ShareX has no recorder that keeps raw tracks and no video editor. Plan v8 adds both after the behaviour of Recordly
(`Recordly-analysis.md`). Rule 4 of `CLAUDE.md` allows no unlabelled additions, so the scope needs a label, ids and a
record of what was decided.

Two numbers of the plan were taken when it was executed: ADR 0024 is the UI stack and X14 is `GetValidFileName` (X15 to X18
are taken too). This ADR is 0025 and the deviation is **X19**; the ids stay `F-RL-<requirement>` as planned.

## Decision

The new scope is `X19 Studio recording`. Every test of it carries an id `F-RL-<requirement>` (for example
`F-RL-REC-01`). `cargo xtask trace` reads the requirements from `docs/plan/v8/REQUIREMENTS.md`, their cards from
`PLAN.md` and the card states from `TASKS.md` there; one test of any kind covers a requirement, and an unknown `F-RL-` id
is an error.

| # | Decision | Chosen | State |
|---|---|---|---|
| D1 | Port the AGPL code or write new code | Clean-room from the spec and cited constants | ASSUMED |
| D2 | Label of the scope | Plan v8, `F-RL-*`, one deviation (X19) | ASSUMED |
| D3 | Studio and the classic recorder | A separate job; the classic recorder is unchanged | ASSUMED |
| D4 | Scene renderer | skia on the CPU through `sx-raster` | ASSUMED |
| D5 | Frame decoder (closes OI-B2) | FFmpeg CLI with a rawvideo pipe | ASSUMED |
| D6 | Project file | JSON `<name>.sxstudio`, version 1 | ASSUMED |
| D7 | Caption engine and model download | whisper.cpp and a model, downloaded after a prompt, checksum checked | ACCEPTED (owner, 2026-12-25) |
| D8 | Cursor art | An own vector set, plus licensed community themes | ASSUMED |
| D9 | Recording container | One `.mkv` per segment with separate streams; the webcam as a second output of the same FFmpeg | ASSUMED |
| D10 | HUD | A new pill window for Studio only | ASSUMED |
| D11 | Native capture and the Wayland portal (new dependencies) | ScreenCaptureKit on macOS (U-46): the stream goes to FFmpeg as Matroska over a private Unix socket; Windows and Wayland later | ACCEPTED (owner, 2026-12-25) |
| D12 | Import of `.recordly` projects | One way, the old file stays as it is | ACCEPTED (owner, 2026-12-25) |
| D13 | Real runs | macOS now; Windows and Linux are NOT VERIFIED | ASSUMED |
| D14 | Where the work happens | Worktree `~/sharex-v8`, branch `v8/studio`, from `rust_migrate` @ `0a66c357` (the plan named `b2975fc5`, which does not hold the plan or the own frame loop) | ASSUMED |
| D15 | Double-click samples | Not written; read as a click | ASSUMED |
| D16 | Start under the countdown | FFmpeg starts with the countdown and the offset is stored | ASSUMED |
| D17 | A speed region over a clip with its own speed | The speeds multiply | ASSUMED |
| D18 | Minimum clip duration | 100 ms, the value of the reference app (`timeline/core/time.ts:55`) | ASSUMED |

**Clean-room rule (R19).** New code is written from `Recordly-analysis.md` and the constants the cards cite. Source text,
cursor images and wallpapers of Recordly are never copied. Citing a constant or a rule is fine.

## Consequences

- No Apple or Microsoft cursor art and no unlicensed wallpaper ships (RL-AP-09); a community theme ships only with its
  licence file.
- The classic recorder's argv and behaviour are pinned by its existing tests; a Studio change that alters them is a bug.
- macOS: `crates/platform` gets `ScreenStreamer` and `Feed`, and the feature `objc2-core-video` of crates that were linked already (ADR 0020).
  Only the input of the Studio argv changes; segments, pause, the `q` that stops, the sounds and the crash safety stay as they were. When
  the stream does not start, or the first segment fails with it, FFmpeg's own device records.
- The Wayland portal (U-47) and Windows (the rest of U-46) need new dependencies and machines.
