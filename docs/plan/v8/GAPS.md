## 6. Step 2 · Gap check (pre-read; P-04 confirms each row with evidence)

Rows come from reading `$SX` at `b2975fc5`. Step 2 re-checks every row in batches of 10 units and saves the evidence
in `$LOG/gaps/`. Rows may change severity; new differences become NEW rows.

### 6.1 Gap table

| id | unit/variant | type | sev | spec value (source) | current value | evidence | common cause | req |
|---|---|---|---|---|---|---|---|---|
| G-01 | Studio job | STRUCT | S3 | separate job (`$A:224`) | none; jobs `ScreenRecorder*` only | `crates/contracts/src/jobs.rs:96-107` | CC6 | RL-REC-01 |
| G-02 | capture without cursor | BEHAV | S1 | cursor hidden (`$A:96`) | argv supports it, recorder always sets `draw_cursor: true` | `libs/ffmpeg/src/recording.rs:92,218,261,290,316`; `libs/recording-model/src/options_model.rs:524` | CC2 | RL-REC-02 |
| G-03 | telemetry file | STRUCT | S3 | `.cursor.json` v2 (`$A:250-263`) | none; mouse hook exists (`MouseEvent::Move/Down/Up`), cursor snapshot gives image + position, no shape type | `crates/platform/src/input.rs:48-66`; `crates/platform/src/capture.rs:103-120` | CC1 | RL-REC-03/04/14 |
| G-04 | separate tracks | BEHAV | S2 | separate tracks + manifest (`$A:97`) | audio mixed, camera burned in | `libs/ffmpeg/src/mix.rs`; `libs/ffmpeg/src/camera.rs:1-5`; `libs/recording-model/src/extras.rs:1-5` | CC2 | RL-REC-05 |
| G-05 | mark-zoom hotkey | STRUCT | S3 | Ctrl/Cmd+Alt+Z while recording (`$A:94`) | none; `GlobalHotkeys` trait exists | `crates/platform/src/input.rs:26-37` | CC1 | RL-REC-06 |
| G-06 | HUD pill | LOOK | S3 | pill + popovers (`$A:90`) | setup bar, recorder bar and border windows | `apps/desktop/src/recorder_host.rs:17-20` | CC6 | RL-REC-07 |
| G-07 | unified picker | BEHAV | S2 | display/window/area in one overlay (`$A:89`) | region overlay with window detection (separate modes) | `features/domain/capture/src/overlay/` | — (own) | RL-REC-08 |
| G-08 | HUD hidden from capture | STRUCT | S3 | excluded while recording (`$A:92`) | no capture-exclusion trait | `crates/platform/src/windows.rs:67-85` | — (own) | RL-REC-09 |
| G-09 | floating webcam preview | STRUCT | S3 | `$A:93` | none | — | CC2 | RL-REC-10 |
| G-10 | warm start | BEHAV | S2 | start under countdown (`$A:179`) | countdown, then FFmpeg; state goes to recording on the first progress line | `docs/flow/11-screen-recording.md` §3.3.1, §3.3.4 | CC2 | RL-REC-11 |
| G-11 | missing audio toast | BEHAV | S1 | continue + toast (`$A:185`) | source left out silently | `libs/recording-model/src/extras.rs:1-3` | — (own) | RL-REC-12 |
| G-12 | session persistence/recovery | BEHAV | S2 | `$A:99`, R16 | recovery feature exists for image tasks; no Studio session | `features/core/recovery/src/lib.rs:1-6` | CC5 | RL-REC-13 |
| G-13 | Accessibility check | BEHAV | S2 | `$A:100` | permissions feature exists; no Studio rule | `features/core/permissions/src/rules.rs` | — (own) | RL-REC-15 |
| G-14 | timeline model | STRUCT | S3 | clips, regions, mapping (`$A:326-331`) | trimmer cuts one range to a new file | `features/domain/tools-video/src/trimmer/mod.rs:1-4` | CC5 | RL-TL-01..13 |
| G-15 | frame decoder | STRUCT | S4 | frame at time t for preview/export | none (OI-B2 open) | `docs/plan/completion/PLAN.md:1668`; `features/domain/tools-video/src/player/mod.rs:1-6` | CC3 | RL-EX-01 |
| G-16 | scene renderer | STRUCT | S3 | `$A:352-358` | `libs/beautify` renders background/padding/corner/shadow for still images only; no per-side padding or background blur | `libs/beautify/src/options.rs:49-71` | CC4 | RL-LK-01..16 |
| G-17 | editor window | STRUCT | S3 | `$A:188-211` | none | — | CC6 | RL-AP-07 |
| G-18 | export pipeline | STRUCT | S3 | decode → scene → encode (`$A:355-357`) | FFmpeg argv builders, GIF two-pass; no frame pipe encode | `libs/ffmpeg/src/{builder,gif,codecs}.rs` | CC7 | RL-EX-01..08 |
| G-19 | project file + autosave | STRUCT | S3 | `$A:265-284`, `$A:152` | none | — | CC5 | RL-AP-01..03 |
| G-20 | shortcuts | STRUCT | S2 | 9 actions + conflicts (`$A:154`) | global hotkey model with conflicts (`libs/hotkeys-model/src/conflicts.rs`); no editor shortcut set | `libs/hotkeys-model/src/` | — (own) | RL-AP-06 |
| G-21 | captions | STRUCT | S3 | `$A:132` | none | — | — (own, D7) | RL-LK-13, RL-EX-05 |
| G-22 | home / library | STRUCT | S3 | `$A:150-151` | history window (images and files) | `features/domain/history/` | — (own) | RL-AP-04/05 |
| G-23 | native backends / Wayland | STRUCT | S3 | `$A:98`, `$A:345` | FFmpeg only (X7) | `docs/flow/11-screen-recording.md` | — (D11) | RL-REC-16/17 |

### 6.2 Common causes → K cards

| CC | root problem | gaps | K card |
|---|---|---|---|
| CC1 | No cursor telemetry pipeline | G-03, G-05 | K-01, K-02 |
| CC2 | The recorder has no raw multi-track mode (cursor drawn, audio mixed, camera burned in, starts after countdown) | G-02, G-04, G-09, G-10 | K-04 |
| CC3 | No frame decoder | G-15 | K-05 |
| CC4 | No video scene renderer (beautify is stills only) | G-16 | K-06, K-07 |
| CC5 | No Studio project/session model (time mapping, regions, undo, files) | G-12, G-14, G-19 | K-03 |
| CC6 | No Studio windows (job entry, HUD, editor shell) | G-01, G-06, G-17 | K-08 |
| CC7 | No frame-pipe export | G-18 | K-09 |

F group: no existing ShareX behaviour contradicts the spec (the classic recorder is out of scope, D3). F has no
cards; Step 2 may add NEW F rows.

### 6.3 Result of the evidence run (P-04, at `2e76eed4`)

Every row G-01 to G-23 was checked again; the output is in `logs/gaps/G-xx.txt`. All 23 gaps are real and no severity changes.
Line numbers that moved since the plan was written:

- G-02: the recorder sets `draw_cursor: true` at `features/domain/recording/src/recorder.rs:421` and `:443`. A real recording
  shows the pointer (`logs/P-04-run/frames.png`).
- G-23: macOS already links ScreenCaptureKit for system audio (`crates/platform/src/native/macos/system_audio.rs:28`,
  ADR 0020), so a native macOS video backend (U-46) would need more of an existing dependency, not a new one. Windows and
  Wayland still need new ones. This matters for D11.

### 6.4 Second evidence run (C-01, at `4d81c7ae`)

The command and its output for each row are added to `logs/gaps/G-xx.txt`. S0 means built and tested; the evidence is the strongest there is, and what was not run is named.

| id | old | new | evidence | open |
|---|---|---|---|---|
| G-01 | S3 | S0 | `logs/U-01-run` | — |
| G-02 | S1 | S0 on macOS | `logs/U-46-run` | the stream of the OS has no pointer (U-46); FFmpeg's device, the fallback, still draws the resting one on macOS 27.3 |
| G-03 | S3 | S0 | `logs/K-02-green.txt` | — |
| G-04 | S2 | S0 | `logs/K-08-run` | — |
| G-05 | S3 | S0 | `logs/U-03-run` | — |
| G-06 | S3 | S0 | `logs/U-05-run` | — |
| G-07 | S2 | S0 | `logs/U-04-run` | — |
| G-08 | S3 | S0 on macOS | `logs/U-06-run` | the stream leaves the pill out (U-06); Windows and Linux: the user is told that it cannot be hidden |
| G-09 | S3 | S0 | `logs/U-09-run` | a whole recording with a real camera is NOT VERIFIED |
| G-10 | S2 | S0 | `logs/U-07-run` | — |
| G-11 | S1 | S0 | `logs/U-08-run` | — |
| G-12 | S2 | S0 | `logs/I-04-run` | — |
| G-13 | S2 | S0 | `logs/U-11-breakit.txt` | the dialog of a real app without the permission is NOT VERIFIED |
| G-14 | S3 | S0 | `logs/U-33-run` | — |
| G-15 | S4 | S0 | `logs/K-05-green.txt` | — |
| G-16 | S3 | S0 | `logs/I-03-breakit.txt` | — |
| G-17 | S3 | S0 | `logs/U-34-run` | — |
| G-18 | S3 | S0 | `logs/U-41-run` | — |
| G-19 | S3 | S0 | `logs/I-05-breakit.txt` | — |
| G-20 | S2 | S0 | `logs/U-36-run` | — |
| G-21 | S3 | S1 | `logs/U-38-run`, `logs/U-37-run` | captions from speech work on macOS when `whisper-cli` is installed; the app cannot download it there (Q-WHISPER-MAC) |
| G-22 | S3 | S0 | `logs/U-43-run` | — |
| G-23 | S3 | S3 | `logs/U-46-run` | macOS built (U-46); Windows and the Wayland portal are open |
| N-01 | — | S2 | `logs/U-31-run` | NEW: the preview has no sound |

21 of 23 rows are S0 on macOS. G-21 is U-37, G-23 is open for Windows and Wayland.
