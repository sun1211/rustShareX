# PLAN v8 · Studio recording: Recordly's recorder, editor and UX in shareX_Rust

Spec-driven plan template v2 · Dec 22, 2026 · @ngon\_non

Turns a spec into proven work in 4 steps. The spec wins over everything; rules win over steps.
This file holds Step 1 (requirements, decisions), a pre-read of Step 2 (gaps, to be confirmed with evidence), Step 3
(cards) and the ledger. When execution starts, P-01 copies §5 to `REQUIREMENTS.md`, §6 to `GAPS.md`, §7 to `PLAN.md`
and §11 to `TASKS.md` in this folder. Until then, this file is the only copy.

Short names used everywhere:

| Name | Meaning |
|---|---|
| `$A` | `refer_project/Recordly-analysis.md` (the spec; cited as `$A:<line>`) |
| `$RL` | `refer_project/Recordly` @ `e17a6f70` (the reference app; read only, cited as `$RL/<path>:<line>`) |
| `$SX` | this repo, branch `v8/studio` (worktree made in P-01 from `rust_migrate` @ `b2975fc5`) |
| `$LOG` | `docs/plan/v8/logs/` |
| Studio | the new recording mode: raw tracks + cursor telemetry → editor → export. The classic ShareX recorder stays unchanged |

---

## 1. Config and status

```text
goal         : shareX_Rust has a "Studio recording" mode: it records the screen without the OS cursor, plus
               30 Hz cursor telemetry and separate audio/webcam tracks; an editor opens with Recordly's
               functions and UX ($A §3 rows P1–P3, not the ✗ rows); MP4/GIF export uses one scene renderer
               (preview = export); the file goes to the existing after-capture tasks and uploaders. The classic
               recorder and every parity test are unchanged.
spec         : refer_project/Recordly-analysis.md  (+ refer_project/Recordly @ e17a6f70 for exact values)
run app      : cargo run -p sharex-desktop            (desktop app, no URL; release: target/release/sharex-desktop)
app log      : <personal>/Logs/ShareX-Log-yyyy-MM.txt (real runs: SHAREX_PERSONAL_FOLDER=$RR/p → $RR/p/Logs/)
tests        : unit cargo test -p <crate> · integration cargo test -p <crate> --test '*'
               · e2e cargo xtask e2e --suite <suite> · gate cargo xtask ci · trace cargo xtask trace --card <id>
MAX_ATTEMPTS : 2                      BATCH_SIZE : 10 units
owner        : @ngon_non  (answers QUESTIONS.md, signs off)
machine      : macOS, Apple M1 (real runs). Windows and Linux real runs are NOT VERIFIED until an owner machine runs them (§10)

STATUS       : step 1 · card — · attempt —/2 · DONE 0/69 · STUCK 0 · BLOCKED 4 · NEW 0
               needs owner: D7, D11, D12 (they block U-37, U-45, U-46, U-47 only) · next: P-01
```

## 2. Flow

```mermaid
flowchart LR
    S1[1 Requirements] --> S2[2 Gap check + baseline] --> S3[3 Plan] --> N{Next ready card?}
    N -- yes --> RUN[Run card: test red, fix, verify] --> P{Pass?}
    P -- yes --> D[DONE + checkpoint] --> N
    P -- no after 2 tries --> S[STUCK: write question, block dependents] --> N
    N -- none left --> E{All DONE?}
    E -- yes --> C[Owner sign-off]
    E -- no --> A[Stop and ask all questions]
```

Card groups, in order: **P** prerequisites → **F** behaviour fixes → **K** shared fixes (one per common cause) → **U**
units → **I** end-to-end flows → **C** close-out.

## 3. Rules

1. **R1** Spec > tests > code.
2. **R2** Tests come from the spec, never from the code. Never change a test to fit the code.
3. **R3** Make the smallest change the card needs. Reuse existing code. No new dependencies or abstractions unless the spec requires them.
4. **R4** No extra work: no refactoring, cleanup, speculative features or unrelated edits.
5. **R5** Evidence = real command output saved in `logs/`, quoted, with why it proves the point. Never the agent's own claim.
6. **R6** When unsure, ask. Never invent behaviour.
7. **R7** Never skip, merge, renumber, delete or silently drop a task. Never weaken a test.
8. **R8** Run cards in `TASKS.md` order. Skip only STUCK or BLOCKED cards and the cards that depend on them.
9. **R9** Max 2 attempts per card, then STUCK, then the next card.
10. **R10** No workaround or different approach without the owner's yes.
11. **R11** Unanswered decision: if reversible, use the recommended option, mark it `ASSUMED-Dn`, continue. If irreversible, block.
12. **R12** New gaps become NEW rows: recorded, not worked on unless a card needs them or the owner approves.
13. **R13** No irreversible action (deleting data, production deploy, force-push) without the owner's yes.
14. **R14** Never say "complete" unless every row is DONE.

Forbidden moves: R2, R4, R7. A card that can pass only by breaking one goes STUCK.

Project rules that also bind every card (from `CLAUDE.md`; they are not repeated in the cards):

15. **R15** Layers: logic in `libs/` and features without `ui`; OS access only through `crates/platform` traits; FFmpeg argv only from `libs/ffmpeg` builders, never a shell.
16. **R16** Never lose a capture: the raw Studio session is on disk before the editor opens (the `tasks`/`recovery` features own this policy).
17. **R17** egui drawing code has no inline decisions: each `if`/`match` arm is one `render_*` call. Comment every step (convention §7.1). New user-visible text goes into Fluent files (`i18n/en.ftl`).
18. **R18** Tests carry `/// Covers: [F-RL-…]` ids (the `F-RL-<req>` id of §5.1). Commits: Conventional Commits, `Refs: <card>`, no `Co-Authored-By` or AI trailer, local only, no push.
19. **R19** Clean-room (ASSUMED-D1): write new code from `$A` and the values cited from `$RL`. Never copy `$RL` source text, cursor images or wallpapers. Citing a constant or a rule is fine.
20. **R20** Real runs never touch a process the card did not start and never type into another app (`pgrep -fl sharex-desktop` lists only the card's own process before keys are injected).

## 4. Terms

| Term | Meaning |
| --- | --- |
| Unit / variant | One checkable thing in the spec (screen, endpoint, function) / one of its states (empty, error, logged-out) |
| Gap | A difference between the spec and the real app |
| Common cause | One root problem behind gaps in several units |
| Red / green | Test fails before the fix / passes after it |
| Real run | Driving the real app and saving what it shows |
| Break-it | Break the new behaviour on purpose; its test must go red |
| Baseline | All test results before any change; a regression = passed then, fails now |
| Source time / timeline time | Time in the recording / time in the edited sequence (`$A:72-75`) |
| Session | One Studio recording on disk: video, telemetry, audio streams, webcam, manifest (`$A:237-248`) |

---

## 5. Step 1 · Requirements

### 5.1 Requirements table

Type: FUNC (behaviour) · DATA (format or value) · UX (screen, interaction) · NONFUNC (timing, safety, licence).
Test level: U unit · IT integration · E e2e (control channel, fakes) · RR real run (real app, real OS).

| id | requirement (one sentence) | source | type | how to test |
|---|---|---|---|---|
| RL-REC-01 | A separate Studio recording job exists (hotkey, tray, main menu); the classic recorder jobs behave exactly as before. | `$A:16-19`, `$A:224-226`, `$A:466` | FUNC | E + baseline suites unchanged |
| RL-REC-02 | Studio captures the screen without the OS cursor on every desktop. | `$A:96`, `$A:339-348` | FUNC | IT argv + RR frame check |
| RL-REC-03 | During Studio recording a telemetry file `<video>.cursor.json` (version 2) gets a sample every 33 ms (position normalized 0..1 to the captured area, button down/up as click / right-click / middle-click / mouseup with button number, cursor shape from the 12 types, visibility), at most 108 000 pointer samples; visibility and `manual-zoom` samples are always kept. | `$A:95`, `$A:250-263`, `$RL/electron/ipc/constants.ts:29-31`, `$RL/src/shared/cursorVisualTypes.ts:2-15` | DATA | U + RR |
| RL-REC-04 | Telemetry time is recording time minus paused time, and matches the joined video within ±1 frame after pause/resume. | `$A:259`, `$A:440` | NONFUNC | U + RR (I-01) |
| RL-REC-05 | A session keeps screen video, system audio, mic audio and webcam as separate tracks, plus a manifest `{version 2, videoFileName, webcamFileName, timeOffsetMs, captureSourceKind}`. | `$A:97`, `$A:237-248` | DATA | IT + RR |
| RL-REC-06 | While recording, Ctrl/Cmd+Alt+Z adds a `manual-zoom` sample at the pointer; presses within 500 ms of the last accepted one are ignored; the hotkey exists only while recording. | `$A:94`, `$RL/electron/ipc/recording/zoomShortcut.ts:5-31` | FUNC | U + E |
| RL-REC-07 | A floating HUD pill shows Source, Audio popover (mic device, "Computer audio" toggle), Camera popover, Countdown (0/3/5/10 s), Home, Hide and Record; while recording: timer, pause/resume, stop, restart, cancel and "Finishing recording…". | `$A:90-91`, `$A:174-186`, `$RL/src/components/launch/popovers/CountdownPopover.tsx:9` | UX | E + RR |
| RL-REC-08 | One picker overlay picks a display (click on the desktop), a window (hover highlight + click) or an area (drag; 8 handles; minimum 32 px). | `$A:89`, `$RL/src/components/capture-picker/areaGeometry.ts:1-6` | UX | U geometry + E |
| RL-REC-09 | With "Hide HUD from recordings" on, the HUD is excluded from the capture while recording; an idle HUD stays visible. | `$A:92`, `$A:181-182` | FUNC | RR frame check |
| RL-REC-10 | A floating, draggable webcam preview (circle/squircle/rectangle) shows during recording. | `$A:93` | UX | E + RR |
| RL-REC-11 | Capture starts under the countdown, so the first kept frame is not late. | `$A:179-180`, `$A:450` | NONFUNC | RR timing |
| RL-REC-12 | When system audio or the mic is unavailable, recording continues without it and a toast says which. | `$A:185-186`, `$A:451` | FUNC | E with fakes |
| RL-REC-13 | The raw session is persisted before the editor opens; a crash or a lost HUD never loses it; the next start offers recovery. | `$A:99`, `$A:453`, R16 | NONFUNC | IT + RR kill test (I-04) |
| RL-REC-14 | Window captures keep telemetry relative to the window bounds while it moves, and record `captureSourceKind = window`. | `$A:261-262`, `$A:248` | DATA | U + RR |
| RL-REC-15 | On macOS, Studio checks the Accessibility permission (needed for clicks) before recording and explains what to do when it is missing. | `$A:100` | UX | E with fakes |
| RL-REC-16 | Optional native backends (ScreenCaptureKit, Windows Graphics Capture) can replace FFmpeg capture. | `$A:98`, `$A:342-343` | FUNC | RR |
| RL-REC-17 | Wayland capture works through the screencast portal with cursor metadata and evdev clicks. | `$A:345` | FUNC | RR (Linux) |
| RL-TL-01 | Clips form one ordered, contiguous sequence: split (Ctrl+B), trim start/end to the playhead (Q/W), reorder by insertion index, resize limited by the source footage, merge, delete, per-clip speed. | `$A:107`, `$A:326-331` | FUNC | U + E |
| RL-TL-02 | Timeline ↔ source mapping follows `source = sourceStartMs + (t − startMs) × speed`, using the nearest clip boundary outside every clip; splitting or left-trimming a sped-up clip moves `sourceStartMs`. | `$A:72-75`, `$A:326-331`, `$A:443`, `$RL/src/components/video-editor/types.ts:321-397` | FUNC | U |
| RL-TL-03 | Zoom regions: add (Z), drag, resize, depth 1–6 (scales 1.25/1.5/1.8/2.2/3.5/5.0, default 3), mode auto or manual, never overlapping, "Clear all" (Ctrl+Shift+Backspace). | `$A:108`, `$A:303`, `$RL/src/components/video-editor/types.ts:688-697` | FUNC | U + E |
| RL-TL-04 | "Suggest zooms" uses explicit clicks only, clusters them (gap 2500 ms, pad 500 ms), projects each kept source span separately, centres on the strongest click, never overlaps and reports `ok / no-telemetry / no-interactions / no-slots`. | `$A:288-299`, `$RL/src/components/video-editor/timeline/zoomSuggestionUtils.ts:56-60,240` | FUNC | U |
| RL-TL-05 | Speed regions at 0.25/0.5/0.75/1.25/1.5/1.75/2×, default 1.5×. | `$A:109`, `$RL/src/components/video-editor/types.ts:676-686` | FUNC | U |
| RL-TL-06 | Annotations: text, image, arrow (8 directions), blur mask; z-order; several tracks; positions may extend past the recording rectangle. | `$A:110` | FUNC | U + E |
| RL-TL-07 | Audio regions: imported audio with volume, normalize, several tracks and a waveform. | `$A:111` | FUNC | U + E |
| RL-TL-08 | Caption cues can be added on the track, edited (text, start, end), split, merged and deleted. | `$A:112` | FUNC | U + E |
| RL-TL-09 | Dragging or resizing any block snaps within 8 screen px to block edges and clip cuts; Shift+scroll pans and Ctrl+scroll zooms the timeline. | `$A:113` | UX | U + E |
| RL-TL-10 | Undo/redo of timeline edits; history is saved in the project; old projects with gaps are packed before the undo baseline. | `$A:114`, `$A:444` | FUNC | U + E |
| RL-TL-11 | Other recordings can be inserted into the timeline at a clip boundary (their telemetry is shifted). | `$A:115` | FUNC | IT + E |
| RL-TL-12 | Copy, paste, duplicate (Ctrl+Shift+D) blocks; Tab / Shift+Tab cycle annotations. | `$A:116` | UX | E |
| RL-TL-13 | Delete, Backspace and the delete shortcut remove any selected block, except inside a text field or IME composition; choosing a rail tool clears the block selection. | `$A:199-202`, `$A:448-449` | UX | E |
| RL-LK-01 | Background: built-in and runtime wallpapers, uploaded image, video wallpaper, desktop wallpaper, solid colour, gradients (with custom gradient), background blur. | `$A:122` | FUNC | U render + E |
| RL-LK-02 | Frame: padding linked or per side (window captures default 25, screens 0), corner radius, shadow intensity. | `$A:123`, `$A:452`, `$RL/src/components/video-editor/types.ts:575-587` | FUNC | U render |
| RL-LK-03 | Aspect ratio: native, 16:9, 9:16, 1:1, 4:3, 4:5, 16:10, 10:16, custom W:H (1:20 to 20:1). | `$A:124`, `$RL/src/utils/aspectRatioUtils.ts:1-10` | FUNC | U |
| RL-LK-04 | One crop editor: drag edges/corners, Shift keeps a square, pixel fields, aspect lock. | `$A:125`, `$A:215` | UX | U + E |
| RL-LK-05 | Rendered cursor: show/hide, styles, size 3.0, smoothing 0.67 (spring), motion blur 0.6, click bounce 2.5 for 230 ms, sway 0.4 (max π/18), "always default pointer". | `$A:126`, `$A:317-318`, `$RL/src/components/video-editor/types.ts:173-178` | FUNC | U render |
| RL-LK-06 | Idle hide: idle after 2000 ms, fade delay 500 ms, fade 300 ms, fade-in 150 ms, tolerance 2 px at 1920×1080; correct on the first frame after a seek. | `$A:319-321`, `$RL/src/components/video-editor/videoPlayback/cursorIdleVisibility.ts:12-20` | FUNC | U |
| RL-LK-07 | Click effects none/ripple/spotlight/echo/burst with colour `#9CA3AF`, scale 1, opacity 1, 600 ms defaults. | `$A:127`, `$A:322`, `$RL/src/components/video-editor/types.ts:72-79` | FUNC | U render |
| RL-LK-08 | Zoom transitions: in 1522.575 ms, out 1015.05 ms, overlap 500 ms, connected gap 1500 ms and glide 1000 ms; easings recordly/glide/smooth/snappy/linear; the eased-spring curve is sampled at 240 Hz into a cached profile and read by timestamp. | `$A:128`, `$A:306-309`, `$RL/src/components/video-editor/videoPlayback/zoomTransition.ts:1-70` | FUNC | U |
| RL-LK-09 | Auto zoom mode recentres the camera when the cursor is within 25 % of the zoomed view's edge; telemetry focus (source space) and picked focus (viewport space) are converted through the crop. | `$A:304-305`, `$A:312-313`, `$A:441` | FUNC | U |
| RL-LK-10 | Motion presets Focused and Cinematic set the zoom and cursor values. | `$A:129`, `$RL/src/components/video-editor/cursorMotionPresets.ts:34-80` | FUNC | U |
| RL-LK-11 | Webcam bubble: shape, soft-blur edge, 9 positions or custom X/Y, size or W/H, margin, roundness, shadow, mirror, crop, time offset, reacts to zoom, visible ranges, loop; defaults circle, bottom-right, 50, 24, 20, 0.2, mirror on, react on. | `$A:130`, `$A:333-335`, `$RL/src/components/video-editor/types.ts:220-238` | FUNC | U render |
| RL-LK-12 | Style presets save the whole look and apply it to another project (without source-specific ranges). | `$A:131` | FUNC | U + E |
| RL-LK-13 | Captions are generated on the device with word timing; 8 styles, 4 animations, position, width, rows, box. | `$A:132` | FUNC | IT + E |
| RL-LK-14 | Per clip, system and mic source audio can be muted or separated from the clip. | `$A:133` | FUNC | U + IT |
| RL-LK-15 | Loop cursor blends the last part back to the first position. | `$A:323` | FUNC | U |
| RL-LK-16 | Zoom motion blur: directional up to 41.8 px, radial 1, response 11/9 per s, safe zone 6 px. | `$A:310-311`, `$RL/src/components/video-editor/types.ts:189-197` | FUNC | U render |
| RL-EX-01 | Preview and export use one scene renderer; a frame at time t is the same in both. | `$A:23-26`, `$A:352-358` | NONFUNC | IT golden (I-03) |
| RL-EX-02 | MP4: long edge 1280/1920/2560/3840, Original, custom even size 2–8192; 24/30/60 fps; Fast/Balanced/Quality. | `$A:139`, `$RL/src/components/video-editor/exportDimensions.ts:106-110` | FUNC | U + IT |
| RL-EX-03 | GIF: 15/20/25/30 fps, loop, max height 720/1080/original, optional size optimization that keeps the original on failure. | `$A:140`, `$A:363-364`, `$RL/src/lib/exporter/types.ts:275-287` | FUNC | IT |
| RL-EX-04 | A file size estimate shows before export. | `$A:141` | UX | U + E |
| RL-EX-05 | Optional `.srt` and `.vtt` caption files next to the export. | `$A:142` | FUNC | U |
| RL-EX-06 | A finished export is a normal file job: after-capture tasks and upload destinations run unchanged. | `$A:20-22`, `$A:409-411` | FUNC | E |
| RL-EX-07 | Exports have even dimensions, BT.709 colour and `+faststart`. | `$A:365-366`, `$A:454` | DATA | IT ffprobe |
| RL-EX-08 | Audio is mixed from clips (speed, mute, volume), source tracks and audio regions. | `$A:356-357` | FUNC | IT |
| RL-AP-01 | The project file stores the video path and editor state; every field is optional and normalized; unknown enums fall back to defaults; loading never fails on old data. | `$A:265-284`, `$A:445` | DATA | U |
| RL-AP-02 | Named projects autosave every 300 ms (one save in flight), save atomically, ask to save before close, and offer relink when the recording is missing. | `$A:152`, `$RL/src/components/video-editor/project/projectAutosave.ts:1-17` | FUNC | U + E |
| RL-AP-03 | Recent projects (max 16) with a preview thumbnail. | `$A:153`, `$RL/electron/ipc/constants.ts:5-9` | FUNC | U + E |
| RL-AP-04 | Home dashboard: project grid with thumbnails and hover preview, folders with colours, sort, filters, raw recordings. | `$A:150` | UX | E |
| RL-AP-05 | Clips library: search, select, drag to timeline, move to Trash with undo (Trash on next removal or exit). | `$A:151`, `$A:455` | UX | E |
| RL-AP-06 | Nine configurable editor shortcuts with defaults and conflict detection against a fixed list; help overlay. | `$A:154`, `$RL/src/lib/shortcuts.ts:1-107` | FUNC | U + E |
| RL-AP-07 | Editor layout: header, icon rail (Scene/Cursor/Webcam/Captions/Settings), inspector with Basic/Advanced, preview, timeline; one Add menu, one crop editor, one Help menu, "Style presets" vs "Motion" names. | `$A:188-220` | UX | E + RR screenshot |
| RL-AP-08 | Project opens in the editor when started with a project or video path, otherwise Home. | `$A:169` | FUNC | E |
| RL-AP-09 | No Apple/Microsoft cursor art or unlicensed wallpapers ship; licensed community assets keep their licence files. | `$A:11-17` | NONFUNC | file check |
| RL-AP-10 | Optional one-way import of `.recordly` projects. | `$A:466` | FUNC | U |

Not requirements (the spec marks them ✗, `$A:143`, `$A:155`, `$A:20-22`): cloud share, sign-in, billing, announcements,
update channel, onboarding sign-in, extensions. They get no card. If the owner wants one, it becomes a NEW row.

### 5.2 Decision register

| # | question | options | recommended | reversible? | blocks |
|---|---|---|---|---|---|
| D1 | Port `$RL` code (AGPL) or write new code from the spec? | a) clean-room from `$A` · b) port with AGPL notices | a | yes (choosing a keeps b open) | — (ASSUMED-D1) |
| D2 | How is the new scope labelled? | a) plan v8, ids `F-RL-<req>`, deviation `X14 Studio recording` · b) parity cards | a | yes | C-02 (ASSUMED-D2) |
| D3 | Studio as a separate job, classic recorder untouched? | a) separate · b) replace | a | yes | — (ASSUMED-D3) |
| D4 | Scene renderer | a) skia CPU via `sx-raster` (no new dependency, same code headless in export) · b) wgpu | a; revisit only if K-07's 60 fps check fails | yes until K-07 is DONE | K-07 (ASSUMED-D4) |
| D5 | Frame decoder (also closes OI-B2) | a) FFmpeg CLI rawvideo pipe (no new dependency) · b) `ffmpeg-next` bindings | a | yes | K-05 (ASSUMED-D5) |
| D6 | Project file format | a) JSON `<name>.sxstudio`, version 1, `serde(default)` · b) other | a | yes before release | K-03 (ASSUMED-D6) |
| D7 | Caption engine and model download | a) whisper.cpp CLI + model download, handled like FFmpeg (download prompt, checksum) · b) `whisper-rs` · c) no captions | a | **no**: ships or downloads third-party binaries and 150–490 MB models | U-37 |
| D8 | Cursor art | a) own vector set drawn with skia paths (arrow, pointer, text, crosshair, hands, resize, not-allowed, move) + licensed community themes · b) OS cursor images captured at run time | a | yes | U-21 (ASSUMED-D8) |
| D9 | Recording container | a) one `.mkv` per segment with separate streams (video, a:system, a:mic) + webcam as a second output of the same FFmpeg process · b) one file per track | a (crash-safe, one clock) | yes | K-04 (ASSUMED-D9) |
| D10 | HUD | a) new pill window for Studio only · b) restyle the setup bar | a | yes | U-05 (ASSUMED-D10) |
| D11 | Native capture backends (SCK, WGC) and Wayland portal need new dependencies (`objc2-screen-capture-kit`, `windows` capture APIs, `ashpd`, `pipewire`, `gstreamer`) | a) add later after owner yes · b) never | a | **no** (new dependencies, R3) | U-46, U-47 |
| D12 | Import `.recordly` projects? | a) one-way import · b) no | b for now | yes, but b would defer U-45, and only the owner may defer a card (R7), so it waits for the owner | U-45 |
| D13 | Which OS gets real runs? | a) macOS now; Windows/Linux code + unit tests, real runs NOT VERIFIED · b) wait for all three | a | yes | — (ASSUMED-D13) |
| D14 | Where does work happen? | a) worktree `v8/studio` from `rust_migrate` @ `b2975fc5`; the main worktree's uncommitted changes stay untouched · b) main worktree | a | yes | P-01 (ASSUMED-D14) |
| D15 | Double-click samples | a) not emitted (the platform hook gives down/up only; every consumer treats double-click as click, `$A:291`) · b) derive from timing | a | yes | K-01 (ASSUMED-D15) |
| D16 | Warm start under the countdown with FFmpeg | a) start FFmpeg at countdown start, store `startOffsetMs` = first frame after the countdown ends; the countdown window is excluded from capture; the first clip starts at the offset · b) start after the countdown | a | yes | U-07 (ASSUMED-D16) |
| D17 | A speed region over a clip that has its own speed: how do they combine? (`$RL` keeps both: `types.ts:667-686` and `ClipRegion.speed`; the export applies regions in `src/lib/exporter/audioEncoder.ts:112-160`) | a) multiply · b) region replaces clip speed | a; U-15 first reads `audioEncoder.ts:112-160` and the playback code, and if they show b, records NEW + asks | yes | U-15 (ASSUMED-D17) |
| D18 | Minimum clip duration when resizing/trimming (`$A:107` says "minimum clip duration" without a number) | a) the value found in `$RL` `clipSequence.ts`/`clipTrim.ts` (U-12 step 0 searches and cites it) · b) 100 ms if none is found | a, else b | yes | U-12 (ASSUMED-D18) |

### 5.3 Setup proof

Done by P-01…P-04. Each must show: the app builds and runs from the worktree; the classic recorder records a file on
this Mac (proves FFmpeg, permissions and the real-run tools); the fixtures exist; the baseline is saved. Any failure
becomes a P card fix or stops the session (§9.3).

---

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

---

## 7. Step 3 · Cards

### 7.0 Shared card conventions (every card uses them; a card only lists what differs)

- **New crates** (workspace members glob already covers them): `libs/cursor-telemetry` (`sx-cursor-telemetry`),
  `libs/studio-model` (`sx-studio-model`), `libs/studio-motion` (`sx-studio-motion`), `libs/studio-scene`
  (`sx-studio-scene`), `features/domain/studio` (`sx-feature-studio`, UI behind feature `ui`). No new external
  dependency in any card unless the card's decision says so (D7, D11).
- **E2E suites** (new): `apps/desktop/tests/e2e/studio_recording.rs`, `studio_editor.rs`, `studio_export.rs`; fakes go in
  `apps/desktop/src/e2e_fakes.rs`. Screen ids `S-STU-NN`, `data-testid` = lowercase id (design rule):
  S-STU-01 HUD pill · 02 capture picker · 03 countdown · 04 floating webcam preview · 10 editor shell · 11 timeline ·
  12 preview · 13 Scene inspector · 14 Cursor inspector · 15 Webcam inspector · 16 Captions inspector · 17 Settings
  inspector · 18 export dialog · 19 Home dashboard · 20 clips library · 21 shortcuts dialog · 22 relink dialog ·
  23 crop editor · 24 Add menu · 25 Help menu.
- **Fixtures** (made in P-02, `fixtures/studio/`, each listed in `fixtures/MANIFEST.md`): committed and small:
  `screen-720p30-10s.mkv` (FFmpeg `testsrc2` + frame counter burned in, high CRF, streams: video, a:system 440 Hz
  sine, a:mic 880 Hz sine; target ≤ 2 MB), `webcam-320x240-10s.mkv`; generated on demand, not committed:
  `screen-1080p30-10s.mkv` (same recipe, for timing checks, made by the README command into `$CARGO_TARGET_DIR`), `clicks.cursor.json`
  (hand-written from `$A:250-263`: moves every 33 ms, clicks at 1000, 1200, 4000, 8000 ms, one pause of 2000 ms,
  one `manual-zoom` at 6000 ms), `project-v1.sxstudio`, `project-gaps-legacy.json` (clips with gaps),
  `session.recordly-like.json` (manifest from `$A:246`).
- **Real-run recipe RR-S** (macOS): `RR=$(mktemp -d); mkdir -p $RR/p $RR/d`;
  `SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d $BIN &` (`$BIN` = release or e2e binary from §12);
  drive it with the P-04 tools (`TOOLS/inject` keys, `TOOLS/mouse` move/click, `TOOLS/pattern` test window,
  `TOOLS/axclose`); read results with `ffprobe -show_streams`, `ffmpeg -ss <t> -frames:v 1`, `screencapture`,
  `jq`, and `grep -E 'ERROR|WARN' $RR/p/Logs/ShareX-Log-*.txt`. Save everything to `$LOG/<card>-run/`.
- **DW (standard "Done when")**: red saved in `$LOG/<card>-red.txt` and green in `$LOG/<card>-green.txt` for the
  card's tests; real run PASS with evidence (or `n/a — reason`); app log has no new ERROR/WARN lines vs the
  baseline run; `cargo xtask ci` green; every suite in `$LOG/baseline.txt` that passed still passes; break-it
  shown red; `E2E-REPORT.md` updated when an E2E case changed (CLAUDE.md rule 10).
- **V (standard Verify order)**: `cargo test -p <crate>` → `cargo test -p <crate> --test '*'` →
  `cargo xtask e2e --suite <suite>` → RR-S real run → edge cases listed in Tests → break-it → `cargo xtask ci` →
  `cargo xtask trace --card <id>` (must print a non-zero checked count, §9.4).
- Sizes: S ≤ ½ day · M ≈ 1 day · L 2–3 days · XL ≥ 4 days (split into PARTIAL commits at the listed sub-steps).

### 7.1 P · Prerequisites

#### P-01 · Worktree, branch and baseline
- **Task:** Create the `v8/studio` worktree, copy this plan in, and save the baseline of all tests.
- **Req:** setup (§5.3) · D14
- **Evidence:** main worktree has uncommitted owner changes (`git status` on 2026-12-22: `apps/desktop/src/e2e_fakes.rs`, `features/domain/capture/...`); HEAD `b2975fc5`.
- **Expected:** n/a — setup card.
- **Depends on:** —
- **Files:** `docs/plan/v8/**` only.
- **Steps:** 1 `git worktree add -b v8/studio $HOME/sharex-v8 b2975fc5` · 2 `export CARGO_TARGET_DIR=$HOME/sharex-v8-target` (system volume, see memory note on low disk) · 3 copy `docs/plan/v8/` from the main worktree; split §5/§6/§7/§11 into `REQUIREMENTS.md`, `GAPS.md`, `PLAN.md`, `TASKS.md` (text unchanged) · 4 `cargo build -p sharex-desktop` · 5 baseline: `cargo xtask ci`, then `cargo xtask e2e --suite recording_bar`, `recording_setup`, `video_tools`, `capture_overlay`, `app_lifecycle` → `$LOG/baseline.txt` · 6 commit `docs(v8): studio plan and baseline`.
- **Tests:** n/a — records the baseline; failures are recorded, not fixed (they are pre-existing).
- **Break-it:** n/a — no behaviour.
- **Real run:** `cargo run -p sharex-desktop` starts; tray icon visible (`screencapture` → `$LOG/P-01-run/tray.png`).
- **Verify:** steps 4–5 in order.
- **Done when:** baseline saved with pass/fail counts per suite; the app starts. A failing build = setup broken → stop (§9.3).
- **Size:** S

#### P-02 · Studio fixtures
- **Task:** Generate the media and JSON fixtures of §7.0 with FFmpeg and by hand from the spec.
- **Req:** test basis for all cards · R2
- **Evidence:** `fixtures/` has no `studio/` folder.
- **Expected:** telemetry shape `$A:250-263`; manifest `$A:246`; project fields `$A:265-284`.
- **Depends on:** P-01
- **Files:** `fixtures/studio/**` (incl. `README.md` with the exact FFmpeg commands), `fixtures/MANIFEST.md` (one row per file; `cargo xtask fixtures` fails on unlisted files).
- **Steps:** 1 write the FFmpeg commands (testsrc2 + `drawtext` frame number, sine audio streams, 10 s) · 2 generate the media · 3 write the JSON fixtures by hand from the spec · 4 record sizes and `ffprobe` output in the README.
- **Tests:** `cargo xtask fixtures` (manifest coverage) and `ffprobe` of each media file → `$LOG/P-02-green.txt`.
- **Break-it:** n/a — data.
- **Real run:** n/a — no app behaviour.
- **Verify:** `cargo xtask fixtures`; `ffprobe -v error -show_streams fixtures/studio/screen-720p30-10s.mkv` shows 1 video + 2 audio streams.
- **Done when:** every fixture in §7.0 exists, and its README lists the command that made it.
- **Size:** S

#### P-03 · Scope labels and decisions on record
- **Task:** Record the ASSUMED decisions and the new scope label so trace and review accept the v8 ids.
- **Req:** D1–D6, D8–D10, D13–D16 · RL-AP-09
- **Evidence:** CLAUDE.md rule 4 (no unlabelled additions); `xtask/src/trace/mod.rs:18-25` (id rules); `docs/adr/` ends at 0023.
- **Expected:** deviation `X14 Studio recording` and ids `F-RL-<req>` (D2).
- **Depends on:** P-01
- **Files:** `docs/adr/0024-studio-recording.md` (new), `docs/flow/README.md` (deviation list), `xtask/src/trace/ids.rs` only if `F-RL-` ids are rejected.
- **Steps:** 1 ADR 0024 lists D1–D16 with the chosen option, ASSUMED/BLOCKED state and the clean-room rule R19 · 2 add X14 to the deviation list · 3 run `cargo xtask trace --card P-03` on a test that carries `/// Covers: [F-RL-REC-01]`; if the id is rejected or not counted, add the `F-RL-` prefix to the id rules.
- **Tests:** T-P03-1 a scratch test with `Covers: [F-RL-REC-01]` is counted by trace (red before step 3 if the prefix is unknown).
- **Break-it:** rename the id to `F-XX-REC-01` → trace reports it unknown.
- **Real run:** n/a — docs and tooling.
- **Verify:** `cargo xtask trace --card P-03` → checked ≥ 1.
- **Done when:** ADR merged locally, trace counts `F-RL-` ids.
- **Size:** S

#### P-04 · Setup proof, real-run tools and Step 2 evidence
- **Task:** Prove the real app records on this Mac, provide the real-run tools, and confirm every gap row of §6 with evidence.
- **Req:** §5.3 · §6
- **Evidence:** v7 used `TOOLS/inject`, `TOOLS/axclose` (`docs/plan/v7/PLAN_v7_remaining_resource_targets.md:805-811`); they are not in the repo.
- **Expected:** n/a — setup.
- **Depends on:** P-01, P-02
- **Files:** `TOOLS/` in the worktree (untracked, like v7): `inject`, `axclose`, `mouse` (move/click via CGEvent), `pattern` (solid `#00FF00` window that turns `#FF00FF` while a button is down, prints its window id); `docs/plan/v8/GAPS.md`, `$LOG/gaps/`.
- **Steps:** 1 locate the v7 tools (`$HOME/sharex-v7/TOOLS`) or write them as small Swift scripts · 2 classic recording real run: start the app (RR-S), trigger `ScreenRecorder` with its hotkey, record 5 s of `TOOLS/pattern`, stop; `ffprobe` the output · 3 for each gap row G-01..G-23, open the cited file:line and save the excerpt or command output in `$LOG/gaps/G-xx.txt`; update severities in `GAPS.md` · 4 first checkpoint.
- **Tests:** n/a — evidence card.
- **Break-it:** n/a.
- **Real run:** step 2; save `ffprobe` output, one frame grab, the app log grep.
- **Verify:** steps in order.
- **Done when:** a classic recording exists and plays; every G row has an evidence file; tools respond (`TOOLS/mouse move 100 100` moves the pointer). Permission or display problems = setup broken → stop and ask (§9.3).
- **Size:** M

### 7.2 F · Behaviour fixes

None (§6.2). Step 2 may add NEW F rows.

### 7.3 K · Shared fixes (one per common cause)

#### K-01 · `libs/cursor-telemetry`: sample types and file format
- **Task:** A pure library for telemetry samples: types, v2 JSON read/write, normalization, the pause clock and the sample limit.
- **Req:** RL-REC-03, RL-REC-04 · G-03 · CC1 · D15
- **Evidence:** no crate (`ls libs/`); `crates/platform/src/input.rs:48-55` gives `Move/Down(button)/Up(button)`.
- **Expected:** `$A:250-263`; `$RL/electron/ipc/constants.ts:29-31` (version 2, 33 ms, 108 000 pointer samples); `$RL/src/shared/cursorVisualTypes.ts:2-15` (12 shapes, order is the index contract); clamp `cx`,`cy` to 0..1, missing → 0.5; negative time → 0; visibility and `manual-zoom` samples never dropped by the limit.
- **Depends on:** P-02, P-03
- **Files:** `libs/cursor-telemetry/**` (new).
- **Steps:** 1 types `Sample`, `Interaction {Move, Click, RightClick, MiddleClick, MouseUp, ManualZoom}` (no DoubleClick written, D15; reading accepts `double-click` as `Click`), `CursorShape` (12, ordered), `TelemetryFile {version: 2, samples}` · 2 `serde(default)` reading: accepts a bare array or `{samples}` like the spec · 3 `normalize()` with the clamps and limit · 4 `PauseClock { start, pause(), resume(), now_ms() }` returning recording time minus paused time · 5 `map_button(1|2|3)` → Click/RightClick/MiddleClick.
- **Tests:** T-K01-1 round trip of `fixtures/studio/clicks.cursor.json` · T-K01-2 clamps (cx −1 → 0, 2 → 1, NaN → 0.5) · T-K01-3 limit keeps 108 000 pointer samples and all visibility/manual-zoom ones · T-K01-4 pause clock: 1000 ms recording, 2000 ms pause, 500 ms → 1500 · T-K01-5 bare-array input · T-K01-6 unknown interaction string → `None`, sample kept. All unit, all red first (crate empty).
- **Break-it:** remove the paused-time subtraction → T-K01-4 red.
- **Real run:** n/a — pure library; I-01 proves it on the real app.
- **Verify:** V with `-p sx-cursor-telemetry`.
- **Done when:** DW.
- **Size:** M

#### K-02 · Telemetry recorder service
- **Task:** While a Studio recording runs, collect samples every 33 ms from `InputHooks` + `CursorSource`, normalized to the capture rectangle (or the moving window), and write `<video>.cursor.json` incrementally.
- **Req:** RL-REC-03, RL-REC-04, RL-REC-14 · G-03 · CC1
- **Evidence:** `crates/platform/src/input.rs:61-66` (`InputHooks::start/stop`), `crates/platform/src/capture.rs:103-120` (`CursorSource::snapshot` position + scale), `crates/platform/src/windows.rs:47-51` (`WindowInspector`).
- **Expected:** `$A:95`, `$A:259-262`; 33 ms cadence (`$RL/electron/ipc/constants.ts:30`); window captures relative to the window's current bounds.
- **Depends on:** K-01
- **Files:** `features/domain/recording/src/telemetry.rs` (new), `features/domain/recording/src/lib.rs` (module line), `crates/platform/src/fake/*` (scripted mouse/cursor fakes if missing).
- **Steps:** 1 `TelemetryRecorder::start(rect_or_window, clock)` subscribes `InputHooks` (button events become samples at once) · 2 a worker ticks every 33 ms: `CursorSource::snapshot` → normalize to the rectangle (window: re-read bounds through `WindowInspector` each tick) · 3 pause/resume forward to `PauseClock`; no samples while paused · 4 flush to `<video>.cursor.json.part` every 1 s; `finish()` writes the final file atomically (rename) · 5 `stop()` stops the hook (twice is fine).
- **Tests:** IT-K02-1 scripted fake moves (0,0)→(100,100) over a 200×100 rect → samples `cx` 0→0.5, `cy` 0→1, cadence 33 ms ± 5 · IT-K02-2 down/up button 2 → `right-click` then `mouseup` with `mouseButton: 2` · IT-K02-3 pause 500 ms → no samples inside, times continuous · IT-K02-4 window moved by +50 px between ticks → `cx` unchanged when the pointer moved with it · IT-K02-5 kill before finish → `.part` holds samples up to the last flush · edge: cursor hidden (`snapshot` → `None`) → a `cursorVisible: false` sample once.
- **Break-it:** normalize against the display instead of the rect → IT-K02-1 red.
- **Real run:** covered by U-01/I-01 (needs the job); here `n/a — no entry point yet`.
- **Verify:** V with `-p sx-feature-recording`.
- **Done when:** DW.
- **Size:** M

#### K-03 · `libs/studio-model`: project, session and time mapping
- **Task:** Project and session types with `serde(default)` normalizers, `.sxstudio` read/write, and the timeline ↔ source mapping.
- **Req:** RL-AP-01, RL-TL-02, RL-REC-05 (manifest type) · G-14, G-19 · CC5 · D6
- **Evidence:** no model crate; nothing reads a project.
- **Expected:** fields `$A:265-284` (renamed to snake_case in Rust, JSON keys kept camelCase); defaults `$RL/src/components/video-editor/types.ts:173-238` and `:575-587`; mapping `$RL/src/components/video-editor/types.ts:321-397` (`source = sourceStartMs + (t − startMs) × speed`; outside every clip → nearest clip boundary; speed ≤ 0 or NaN → 1); `clipsToTrims`/`trimsToClips` `:399-450`; manifest `$A:246` (version 1 or 2 accepted; window kind → padding 25, `:575-587`).
- **Depends on:** P-02, P-03
- **Files:** `libs/studio-model/**` (new).
- **Steps:** 1 region and settings types (clip, zoom, speed, annotation, audio, caption cue, webcam, cursor, background, frame, crop, aspect, export prefs) with defaults · 2 one normalizer per group: clamp numbers, unknown enum → default · 3 `Project {version: 1, project_id, video_path, editor, history}` read/write (`write` = temp file + rename) · 4 `SessionManifest` read/write · 5 mapping functions + `clips_to_trims`/`trims_to_clips` · 6 `pack_gaps()` for gap-containing primary tracks.
- **Tests:** U-K03-1 `{}` loads with every default · U-K03-2 `cursorStyle: "nope"` → default · U-K03-3 mapping: clip {0..1000, source 2000, speed 2}, t=500 → 3000 · U-K03-4 outside clips → nearest boundary · U-K03-5 speed 0 → treated as 1 · U-K03-6 trims↔clips round trip on 10 000 ms · U-K03-7 `project-gaps-legacy.json` → packed, contiguous · U-K03-8 manifest window kind → default padding 25 · U-K03-9 write is atomic (temp file never left after success).
- **Break-it:** drop the nearest-boundary rule → U-K03-4 red.
- **Real run:** n/a — pure library.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** L

#### K-04 · Raw multi-track Studio capture
- **Task:** A Studio recording plan: no OS cursor, system audio and mic as separate streams, webcam as a second output, `.mkv` segments joined with every stream kept, a manifest written; the telemetry recorder starts on the first frame and follows pause/resume.
- **Req:** RL-REC-02, RL-REC-05, RL-REC-04 · G-02, G-04 · CC2 · D9
- **Evidence:** `libs/ffmpeg/src/recording.rs:92,218,232,261,290,316` (cursor flag per backend), `libs/ffmpeg/src/mix.rs` (mixing), `libs/ffmpeg/src/camera.rs:1-5` (burned overlay), `features/domain/recording/src/recorder.rs:323,501,911,922` (`start/record/stop/pause`).
- **Expected:** `$A:96-97`, `$A:237-248`; cursor hidden on gdigrab/ddagrab/avfoundation/x11grab; streams: v, a:system, a:mic; webcam its own file; manifest `{version 2, videoFileName, webcamFileName, timeOffsetMs, captureSourceKind}`.
- **Depends on:** K-02, K-03
- **Files:** `libs/ffmpeg/src/recording.rs`, `libs/ffmpeg/src/studio.rs` (new: argv for the studio outputs), `libs/recording-model/src/plan.rs`, `features/domain/recording/src/recorder.rs`, `features/domain/recording/src/commands.rs`, `fixtures/fake-ffmpeg/{fake_ffmpeg.rs,BEHAVIOUR.md}` (the E2E fake must accept the studio argv: several `-map`s and a second output).
- **Steps:** 1 `RecordingOutput::Studio` in the plan: forces `draw_cursor = false`, extension `mkv`, no two-pass · 2 argv: `-map` the screen input to video, each audio input to its own stream (no `amix`), webcam input to a second output `<base>.webcam.mkv` · 3 segment join keeps all streams (`-map 0 -c copy`) · 4 on the first progress line, start `TelemetryRecorder` with the same clock; pause/resume forward to it · 5 write the manifest (`timeOffsetMs` = webcam first-frame offset) after the join · 6 classic outputs unchanged (golden argv tests).
- **Tests:** U-K04-1 studio argv on each OS has `draw_mouse 0` / `capture_cursor 0` / `draw_mouse=false` · U-K04-2 no `amix` and 3 `-map`s for screen+system+mic · U-K04-3 webcam is a second output · U-K04-4 join argv `-map 0 -c copy` · U-K04-5 every existing classic argv test still passes unchanged · IT-K04-6 fake runner: pause/resume produce 2 segments, telemetry `PauseClock` paused in between, manifest written.
- **Break-it:** leave `amix` in the studio argv → U-K04-2 red.
- **Real run:** after U-01 exists this is exercised by I-01; here: run the studio argv by hand on `TOOLS/pattern` (`cargo run -p sx-ffmpeg --example studio-argv` printing the argv, then run it) → `ffprobe` shows 1 video + 2 audio streams; frame grab at the pointer position is all `#00FF00` ± 8 → `$LOG/K-04-run/`.
- **Verify:** V with `-p sx-ffmpeg`, `-p sx-recording-model`, `-p sx-feature-recording`.
- **Done when:** DW + `ffprobe` shows the streams + no cursor in the frame grab.
- **Size:** L (PARTIAL commits after steps 3 and 5)

#### K-05 · Frame decoder (FFmpeg rawvideo pipe)
- **Task:** Give RGBA frames for a time `t` and for a play range, through a streaming FFmpeg process, with a small frame cache.
- **Req:** RL-EX-01 · G-15 · CC3 · D5
- **Evidence:** `docs/plan/completion/PLAN.md:1668` (OI-B2 open), `features/domain/tools-video/src/player/mod.rs:1-6` (decoding not here).
- **Expected:** frame-exact seek: the frame shown for `t` is frame `floor(t × fps)` of the source (fixture frame counter proves it); preview playback keeps up with 30 fps 1080p at preview size.
- **Depends on:** P-02
- **Files:** `libs/ffmpeg/src/decode.rs` (argv: `-ss <t> -i <file> -frames:v N -f rawvideo -pix_fmt rgba -s WxH -`), `features/domain/studio/src/decode.rs` (new: process + cache), `features/domain/studio/Cargo.toml` (new crate).
- **Steps:** 1 argv builder for single-frame and range decode (accurate seek: `-ss` after `-i` when exactness is needed, before it for speed + `-accurate_seek`) · 2 `FrameSource::frame_at(t, size)` and `play_from(t, size) -> frames` using the streaming process runner · 3 LRU cache of 64 frames · 4 cancel the running process on a new seek.
- **Tests:** IT-K05-1 `frame_at(2.0)` on the fixture → OCR-free check: the burned frame number region matches the reference crop rendered for frame 60 · IT-K05-2 `play_from(0)` delivers 30 frames per second of media in order · IT-K05-3 seek during play cancels the old process (no orphan: process count back to 1) · IT-K05-4 t past the end → last frame · U-K05-5 argv golden.
- **Break-it:** use `-ss` before `-i` without accurate seek → IT-K05-1 red on a non-keyframe time.
- **Real run:** n/a — no window yet; K-08 shows it.
- **Verify:** V with `-p sx-ffmpeg`, `-p sx-feature-studio`.
- **Done when:** DW; record decode time per frame for 1080p→960×540 in `$LOG/K-05-green.txt` (input to D4/K-07).
- **Size:** L

#### K-06 · `libs/beautify`: per-side padding and background blur
- **Task:** Extend the shared beautify options with per-side padding (linked flag) and background blur, without changing current image results.
- **Req:** RL-LK-01, RL-LK-02 · G-16 · CC4
- **Evidence:** `libs/beautify/src/options.rs:49-71` (single `padding`, no blur).
- **Expected:** `$A:122-123`; padding `{top, bottom, left, right, linked}` (`$RL/src/components/video-editor/types.ts:557-573`); blur radius 0 = off.
- **Depends on:** P-01
- **Files:** `libs/beautify/src/{options,render}.rs`.
- **Steps:** 1 add `Thickness` padding (exists in the crate) with `linked`; the old single value maps to all four · 2 add `background_blur` (skia blur on the background layer only) · 3 keep defaults so old image settings render the same.
- **Tests:** U-K06-1 old settings → byte-identical output to the pre-change golden (generate the golden before step 1) · U-K06-2 asymmetric padding places the content at the expected offsets · U-K06-3 blur 0 = no change; blur 10 changes only background pixels.
- **Break-it:** apply the blur to the content too → U-K06-3 red.
- **Real run:** image editor Beautify panel still renders the same (screenshot before/after → `$LOG/K-06-run/`).
- **Verify:** V with `-p sx-beautify`; re-run image editor E2E (`cargo xtask e2e --suite cov_e_editor_panels`) and compare with the baseline.
- **Done when:** DW + image editor suites unchanged vs baseline.
- **Size:** M

#### K-07 · `libs/studio-scene`: scene core
- **Task:** `render(project, t, source_frame, out_size) -> RgbaImage` draws background, frame (padding, radius, shadow), crop and aspect ratio through `sx-raster` + `sx-beautify`; later cards add layers.
- **Req:** RL-EX-01, RL-LK-01..04 · G-16 · CC4 · D4
- **Evidence:** `libs/raster` (skia-safe), `libs/beautify/src/render.rs`.
- **Expected:** aspect list `$RL/src/utils/aspectRatioUtils.ts:1-10` (custom 1:20..20:1); window kind default padding 25; even output sizes (`$A:454`).
- **Depends on:** K-03, K-06
- **Files:** `libs/studio-scene/**` (new).
- **Steps:** 1 layout: canvas from aspect + export size; content rect = crop of source inside padding · 2 draw background (beautify) → shadow → rounded content → (layer hooks, empty) · 3 a layer list type so U cards append layers without touching the core · 4 timing check: 1080p source → 960×540 preview frame.
- **Tests:** U-K07-1 golden frames for 4 fixtures (16:9 native, 9:16 with padding, crop 50 %, custom 4:5) with tolerance ≤ 1 per channel · U-K07-2 odd sizes rounded to even · U-K07-3 custom ratio 1:30 rejected → native · U-K07-4 render is pure: same input twice → identical bytes.
- **Break-it:** ignore the crop → U-K07-1 crop golden red.
- **Real run:** n/a — no window; I-03 covers.
- **Verify:** V with `-p sx-studio-scene`. Record render time; if a 960×540 frame takes > 16 ms on M1, write Q (D4 option b) and keep going (reversible).
- **Done when:** DW + timing recorded.
- **Size:** L

#### K-08 · Studio job and editor shell
- **Task:** Job kind `StudioRecording` that records (K-04) and then opens the editor window shell: header, icon rail, inspector area, preview (decoder → scene → egui texture) and transport (play/pause/seek), with S-STU-10/12 test ids.
- **Req:** RL-REC-01, RL-AP-07 (shell), RL-AP-08 · G-01, G-17 · CC6
- **Evidence:** `crates/contracts/src/jobs.rs:96-107` (recorder jobs), `apps/desktop/src/recorder_host.rs`, `apps/desktop/src/video_host.rs`.
- **Expected:** `$A:188-211` layout; editor opens with the new recording; Home when no path (`$A:169`).
- **Depends on:** K-04, K-05, K-07
- **Files:** `crates/contracts/src/jobs.rs`, `features/domain/studio/src/{lib,jobs,commands}.rs`, `features/domain/studio/src/ui/{shell,preview,transport}.rs`, `features/domain/studio/i18n/en.ftl`, `apps/desktop/src/studio_host.rs` (new), `apps/desktop/src/{lib,app}.rs` (registration lines), `features/catalog/src/pending.rs` (remove nothing; add the new kind as handled).
- **Steps:** 1 add `JobKind::StudioRecording` · 2 handler: region pick (existing overlay until U-04) → K-04 capture → persist session (R16) → open editor with the session · 3 shell window with header, rail (5 tools, empty inspectors), preview texture, transport · 4 Space toggles play (until U-36 makes it configurable) · 5 control-channel commands for E2E: `studio.state`, `studio.seek`, `studio.play`.
- **Tests:** E-K08-1 (`studio_recording`) job with fakes → session files written → editor window `s-stu-10` exists with the session path · E-K08-2 seek to 2.0 s → preview texture hash equals scene render of fixture frame 60 · E-K08-3 classic `ScreenRecorder` job still ends in after-capture tasks (baseline suite) · U-K08-4 job kind round trips in settings/hotkey lists.
- **Break-it:** open the editor before the session is persisted → E-K08-1 checks file existence at editor open → red.
- **Real run:** RR-S: start the Studio job (hotkey set in the seed settings), record `TOOLS/pattern` 5 s, stop → editor opens; `screencapture` of the window; session files listed; app log grep → `$LOG/K-08-run/`.
- **Verify:** V with `-p sx-feature-studio`, suites `studio_recording`, `recording_bar`.
- **Done when:** DW.
- **Size:** XL (PARTIAL after steps 2 and 3)

#### K-09 · Export pipeline (frame pipe)
- **Task:** Export = decode (K-05) → scene (K-07, every layer) → rawvideo stdin → FFmpeg encode, with the audio graph from the clips, then hand the file to the file job (after-capture tasks).
- **Req:** RL-EX-01, RL-EX-06, RL-EX-07, RL-EX-08 (basic: clips, speed, mute) · G-18 · CC7
- **Evidence:** `libs/ffmpeg/src/{builder,codecs,gif}.rs`; recordings hand files on through `recording.done` (`apps/desktop/src/recorder_host.rs:1-6`).
- **Expected:** `$A:352-366`; even sizes; `-colorspace bt709 -color_primaries bt709 -color_trc bt709`; `-movflags +faststart`; audio: per clip `atrim` → `atempo` chain for speed → `amix` of kept tracks.
- **Depends on:** K-07, K-08
- **Files:** `libs/ffmpeg/src/export.rs` (new argv), `features/domain/studio/src/export.rs` (new), `features/domain/studio/src/jobs.rs`.
- **Steps:** 1 encode argv reading `-f rawvideo -pix_fmt rgba -s WxH -r fps -i -` plus the audio inputs/filter · 2 frame loop over timeline time: map to source (K-03), decode, render, write · 3 progress events (frames done / total) · 4 cancel kills both processes and removes the partial file · 5 on success, run the file job with the task settings (after-capture tasks, upload).
- **Tests:** U-K09-1 argv golden incl. bt709 + faststart · U-K09-2 audio filter for clips {0–2 s ×1, 5–6 s ×2} matches the expected graph text · IT-K09-3 export of the fixture project → `ffprobe`: even size, 30 fps, duration = timeline duration ± 1 frame, bt709 tags · IT-K09-4 cancel → no file left · E-K09-5 (`studio_export`) export with a fake uploader → the file job runs and the fake receives the file.
- **Break-it:** skip the `atempo` for a 2× clip → IT-K09-3 duration red.
- **Real run:** RR-S: open the K-08 session, export MP4 → file plays (`ffprobe`), after-capture "Open in file manager" shows it; app log → `$LOG/K-09-run/`.
- **Verify:** V with `-p sx-ffmpeg`, `-p sx-feature-studio`, suite `studio_export`.
- **Done when:** DW.
- **Size:** XL (PARTIAL after steps 2 and 4)

### 7.4 U · Units

Unit cards use the §7.0 conventions. "V" = standard verify order with the crates and suites named; "DW" = standard done-when.

#### U-01 · Studio entry points
- **Task:** Studio recording is reachable from the tray menu, the main window capture menu and a bindable hotkey; nothing in the classic menus moves.
- **Req:** RL-REC-01 · G-01
- **Evidence:** `crates/contracts/src/jobs.rs:96-107`; menus in `libs/menu-model`, hotkey list in `libs/hotkeys-model/src/defaults.rs`.
- **Expected:** `$A:224` (separate job, classic unchanged); default hotkey: none (ShareX leaves most jobs unbound; R6: a default binding would be invented).
- **Depends on:** K-08
- **Files:** `libs/menu-model/src/*` (one entry), `libs/hotkeys-model/src/defaults.rs` (selectable, unbound), `features/domain/studio/i18n/en.ftl`.
- **Steps:** 1 menu entry "Studio recording" after the screen recording entries · 2 hotkey list entry, unbound · 3 label strings.
- **Tests:** U-U01-1 menu model contains the entry after `ScreenRecorderGIF…` entries and the classic order is unchanged (golden) · E-U01-2 (`studio_recording`) click the tray entry → Studio job starts (fake) · E-U01-3 bind a hotkey in settings → press → job starts.
- **Break-it:** insert the entry before the classic entries → U-U01-1 red.
- **Real run:** RR-S: tray menu screenshot shows the entry; choosing it shows the picker → `$LOG/U-01-run/`.
- **Verify:** V with `-p sx-menu-model`, `-p sx-hotkeys-model`, suite `studio_recording`.
- **Done when:** DW.
- **Size:** S

#### U-02 · Cursor shape per OS
- **Task:** `CursorSource` reports the current cursor shape as one of the 12 telemetry shapes (macOS, Windows, X11), and K-02 writes it into samples.
- **Req:** RL-REC-03 (cursorType) · G-03
- **Evidence:** `crates/platform/src/capture.rs:103-120` (image + hotspot + position, no shape).
- **Expected:** `$RL/src/shared/cursorVisualTypes.ts:2-15`; unknown → `None` (sample without `cursorType`).
- **Depends on:** K-02
- **Files:** `crates/platform/src/capture.rs` (new default method `CursorSource::shape() -> Option<CursorShape>`, default `None`), `crates/platform/src/native/{mac,windows,linux}/*` (impl), `crates/platform/src/fake/*`, `features/domain/recording/src/telemetry.rs`.
- **Steps:** 1 default method · 2 macOS: compare `NSCursor.currentSystemCursor` with the `NSCursor` class cursors (arrow, IBeam, pointingHand, crosshair, openHand, closedHand, resizeLeftRight, resizeUpDown, operationNotAllowed; others → None) · 3 Windows: `GetCursorInfo().hCursor` vs `LoadCursorW(IDC_ARROW, IDC_IBEAM, IDC_HAND, IDC_CROSS, IDC_SIZEWE, IDC_SIZENS, IDC_NO, IDC_SIZEALL, IDC_SIZENWSE, IDC_SIZENESW)` · 4 X11: XFixes cursor name map (`left_ptr`, `xterm`, `hand2`, …) · 5 K-02 adds `cursorType` when it changes.
- **Tests:** U-U02-1 per-OS mapping tables (pure functions from OS id to shape) · IT-U02-2 fake shape changes arrow→text → one sample with `cursorType: "text"` · edge: unknown handle → no field.
- **Break-it:** map IBeam to `pointer` → U-U02-1 red.
- **Real run:** macOS: hover a text field in `TextEdit` during a Studio recording → telemetry has `"text"` samples in that interval (`jq`) → `$LOG/U-02-run/`. Windows/X11: NOT VERIFIED (§10).
- **Verify:** V with `-p sx-platform`, `-p sx-feature-recording`.
- **Done when:** DW (mac real run).
- **Size:** M

#### U-03 · Mark-zoom hotkey while recording
- **Task:** Register Ctrl/Cmd+Alt+Z only while a Studio recording runs; each accepted press adds a `manual-zoom` sample at the pointer; presses within 500 ms of the last accepted one are ignored.
- **Req:** RL-REC-06 · G-05
- **Evidence:** `crates/platform/src/input.rs:26-37` (`GlobalHotkeys`).
- **Expected:** `$RL/electron/ipc/recording/zoomShortcut.ts:5-31` (accelerator, 500 ms, unregister on stop, marker kept by the limit).
- **Depends on:** K-02, K-08
- **Files:** `features/domain/recording/src/telemetry.rs`, `features/domain/studio/src/jobs.rs`.
- **Steps:** 1 register on recording start, unregister on stop/abort/fail · 2 handler: debounce 500 ms, push `ManualZoom` with the current position · 3 a registration conflict logs a warning and recording continues.
- **Tests:** IT-U03-1 presses at 0, 300, 600 ms → 2 markers (0, 600) · IT-U03-2 after stop the id is unregistered · IT-U03-3 conflict → recording continues, warning logged · E-U03-4 marker shows as a zoom suggestion source (after U-14).
- **Break-it:** debounce from the last press instead of the last accepted → IT-U03-1 gives 1 marker → red.
- **Real run:** RR-S: during recording `TOOLS/inject` Ctrl+Option+Z twice 1 s apart → 2 `manual-zoom` samples → `$LOG/U-03-run/`.
- **Verify:** V with `-p sx-feature-recording`, suite `studio_recording`.
- **Done when:** DW.
- **Size:** S

#### U-04 · Unified capture picker
- **Task:** A Studio pick mode of the region overlay: hover highlights the window under the pointer, click picks it, click on empty desktop picks the display, drag draws an area with 8 handles (minimum 32 px).
- **Req:** RL-REC-08 · G-07
- **Evidence:** `features/domain/capture/src/overlay/` (hub, layout, window detection); owner has uncommitted edits there in the main worktree (merge risk, §8).
- **Expected:** `$RL/src/components/capture-picker/areaGeometry.ts:1-60` (normalize up/left drags, move inside bounds, edge drag past the opposite edge flips, min 32); result kinds screen/window/area.
- **Depends on:** K-08
- **Files:** `features/domain/capture/src/overlay/{hub,options}.rs`, `libs/capture-math/src/*` (area geometry), `features/domain/studio/src/jobs.rs`.
- **Steps:** 1 pure area geometry in `libs/capture-math` (normalize, move, resize-with-flip, min size) · 2 `SelectMode::StudioPick` returning `{kind, rect, window_id}` · 3 Studio job uses it.
- **Tests:** U-U04-1 geometry cases from the spec rules (drag up-left normalizes; move clamps; flip; 10 px → 32) · E-U04-2 (`studio_recording`) hover fake window → highlight rect = window rect; click → kind window · E-U04-3 click desktop → kind screen · E-U04-4 drag → kind area with the dragged rect.
- **Break-it:** drop the minimum → U-U04-1 red.
- **Real run:** RR-S: pick a `TOOLS/pattern` window, then an area; screenshots of the overlay → `$LOG/U-04-run/`.
- **Verify:** V with `-p sx-capture-math`, `-p sx-feature-capture`, suites `studio_recording`, `capture_overlay` (baseline compare).
- **Done when:** DW + `capture_overlay` unchanged vs baseline.
- **Size:** M

#### U-05 · HUD pill
- **Task:** The Studio HUD pill window: idle row (Source, Audio popover, Camera popover, Countdown 0/3/5/10, Home, Hide, Record) and recording row (timer, pause/resume, stop, restart, cancel, "Finishing recording…").
- **Req:** RL-REC-07 · G-06 · D10
- **Evidence:** existing bars: `apps/desktop/src/recorder_host.rs:17-20`; `features/domain/recording/src/ui/`.
- **Expected:** `$A:90-91`, `$A:174-186`; strings `$RL/src/i18n/locales/en/launch.json` (meaning, not copied text: R19); countdown options `$RL/src/components/launch/popovers/CountdownPopover.tsx:9`.
- **Depends on:** U-04
- **Files:** `features/domain/studio/src/ui/hud/*` (new), `features/domain/studio/src/hud_model.rs` (pure state: which row, which popover open, timer text), `features/domain/studio/i18n/en.ftl`, `apps/desktop/src/studio_host.rs`.
- **Steps:** 1 pure HUD model (states idle/countdown/recording/paused/finishing, one popover at a time) · 2 audio popover: mic devices from `MediaDevices`, "Computer audio" toggle (disabled with a hint where the OS cannot) · 3 camera popover: device list + off · 4 countdown popover · 5 recording row wired to the recorder commands · 6 drag the pill; position saved.
- **Tests:** U-U05-1 model transitions (countdown → recording → paused → recording → finishing) · U-U05-2 opening one popover closes another · E-U05-3 `s-stu-01` shows source text after a pick · E-U05-4 pause → timer stops, label "Paused" · E-U05-5 cancel → session files deleted, no editor · E-U05-6 restart → one new session, old segments gone.
- **Break-it:** timer keeps counting while paused → E-U05-4 red.
- **Real run:** RR-S screenshots of each row and popover; record 5 s with pause → `$LOG/U-05-run/`.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_recording`.
- **Done when:** DW.
- **Size:** L

#### U-06 · Hide the HUD from the capture
- **Task:** Setting "Hide HUD from recordings" excludes the HUD, popovers and countdown windows from the capture while recording; the idle HUD stays visible.
- **Req:** RL-REC-09 · G-08
- **Evidence:** `crates/platform/src/windows.rs:67-85` (`WindowController`, no exclusion method).
- **Expected:** `$A:92`; "only while recording".
- **Depends on:** U-05
- **Files:** `crates/platform/src/windows.rs` (default method `set_capture_excluded(id, on)` → `Unsupported`), `crates/platform/src/native/mac/*` (`NSWindow.sharingType = .none`), `crates/platform/src/native/windows/*` (`SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`), Linux: unsupported → hint, `features/domain/studio/src/settings.rs`.
- **Steps:** 1 trait method + impls · 2 apply on recording start, remove on stop · 3 setting + Linux hint.
- **Tests:** IT-U06-1 fake controller records exclude on start and include on stop · E-U06-2 setting off → never excluded · edge: unsupported OS → recording continues, hint shown once.
- **Break-it:** never remove the exclusion → IT-U06-1 red.
- **Real run:** RR-S: setting on, HUD over `TOOLS/pattern`, record; frame grab where the HUD sits is pattern colour (HUD absent); setting off → HUD visible in the frame → `$LOG/U-06-run/`. If macOS FFmpeg capture still shows the HUD, card goes STUCK with the evidence (risk §8.3).
- **Verify:** V with `-p sx-platform`, `-p sx-feature-studio`, suite `studio_recording`.
- **Done when:** DW.
- **Size:** M

#### U-07 · Warm start under the countdown
- **Task:** FFmpeg starts when the countdown starts; the session stores `startOffsetMs` (first frame after the countdown ended); the editor's first clip starts there; the countdown window is excluded from capture.
- **Req:** RL-REC-11 · G-10 · D16
- **Evidence:** `docs/flow/11-screen-recording.md` §3.3.1 (countdown before the first segment).
- **Expected:** `$A:179-180`, `$A:450`.
- **Depends on:** K-04, U-05, U-06
- **Files:** `features/domain/recording/src/recorder.rs` (studio path only), `libs/studio-model` (manifest field `startOffsetMs`, default 0), `features/domain/studio/src/jobs.rs`.
- **Steps:** 1 studio path: spawn FFmpeg at countdown start · 2 telemetry clock starts at countdown end · 3 write `startOffsetMs` · 4 editor builds the first clip with `sourceStartMs = startOffsetMs` · 5 cancel during the countdown deletes everything.
- **Tests:** IT-U07-1 fake runner + 3 s countdown → manifest `startOffsetMs` ≈ 3000 ± 100 and telemetry t=0 at countdown end · IT-U07-2 first clip source start = offset · IT-U07-3 cancel in countdown → no files · classic recorder countdown behaviour unchanged (baseline).
- **Break-it:** start telemetry at FFmpeg start → IT-U07-1 red.
- **Real run:** RR-S: 3 s countdown, then click `TOOLS/pattern` at a logged time; the editor's first frame is after the countdown (frame grab) → `$LOG/U-07-run/`.
- **Verify:** V with `-p sx-feature-recording`, `-p sx-studio-model`, `-p sx-feature-studio`.
- **Done when:** DW.
- **Size:** M

#### U-08 · Missing audio source toast
- **Task:** When system audio or the mic cannot be opened, Studio records without it and shows one toast naming the missing source.
- **Req:** RL-REC-12 · G-11
- **Evidence:** `libs/recording-model/src/extras.rs:1-3` (source left out silently).
- **Expected:** `$A:185-186`.
- **Depends on:** K-04, U-05
- **Files:** `libs/recording-model/src/extras.rs` (return which sources were left out), `features/domain/studio/src/jobs.rs`, `en.ftl`.
- **Steps:** 1 extras result lists left-out sources · 2 Studio shows a toast per left-out source · 3 the manifest/streams reflect what was recorded.
- **Tests:** U-U08-1 extras with a missing mic → left-out list `[mic]`, recording argv without the mic stream · E-U08-2 fake: system audio unavailable → toast text, recording continues.
- **Break-it:** fail the recording on a missing mic → E-U08-2 red.
- **Real run:** RR-S with the mic permission denied (`tccutil reset Microphone` is irreversible for the user's settings → **not done**; use a nonexistent mic device in the seed settings instead) → toast screenshot → `$LOG/U-08-run/`.
- **Verify:** V with `-p sx-recording-model`, suite `studio_recording`.
- **Done when:** DW.
- **Size:** S

#### U-09 · Floating webcam preview while recording
- **Task:** A floating, draggable webcam preview (circle / squircle / rectangle) shows the camera during idle setup and recording; it can be docked to the pill.
- **Req:** RL-REC-10 · G-09
- **Evidence:** camera devices exist (`libs/recording-model/src/devices.rs`); no live camera frames.
- **Expected:** `$A:93`, `$A:181`.
- **Depends on:** K-05, U-05
- **Files:** `libs/ffmpeg/src/camera_preview.rs` (argv: device → rawvideo pipe at 15 fps, small size), `features/domain/studio/src/ui/webcam_preview.rs`, `features/domain/studio/src/jobs.rs`.
- **Steps:** 1 preview argv per OS (avfoundation/dshow/v4l2) · 2 window with a shape mask; drag; dock toggle · 3 the camera is shared with the recording: on macOS/Windows a device opened twice may fail → the preview stops when recording starts unless the OS allows both (decide by test, not guess; failure = NEW row).
- **Tests:** U-U09-1 argv golden per OS · E-U09-2 fake frames → `s-stu-04` visible with the chosen shape · E-U09-3 camera off → window closed.
- **Break-it:** ignore the shape → E-U09-2 red.
- **Real run:** RR-S with the built-in camera: preview visible, recording still writes `webcam.mkv` (`ffprobe`) → `$LOG/U-09-run/`.
- **Verify:** V with `-p sx-ffmpeg`, `-p sx-feature-studio`.
- **Done when:** DW.
- **Size:** L

#### U-10 · Session persistence and recovery
- **Task:** Telemetry flushes every 1 s, the manifest is written at start and completed at stop, and an unfinished session is offered for recovery at the next start.
- **Req:** RL-REC-13 · G-12
- **Evidence:** `features/core/recovery/src/lib.rs:1-6` (recovery folder for image tasks).
- **Expected:** `$A:99`, `$A:453`, R16 (never lose a capture).
- **Depends on:** K-04, K-08
- **Files:** `features/core/recovery/src/{rules,state}.rs` (Studio session entries), `features/domain/studio/src/jobs.rs`, `features/domain/recording/src/telemetry.rs`.
- **Steps:** 1 manifest `state: recording|done` written at start · 2 telemetry `.part` flush (K-02) · 3 at start-up, sessions with `state: recording` are listed by recovery: Open in editor (joins segments first) / Discard (moves to Trash, never deletes) · 4 HUD window loss does not stop FFmpeg (the job owns the process).
- **Tests:** IT-U10-1 killed session (manifest recording, 2 segments, `.part`) → recovery lists it · IT-U10-2 Open → segments joined, telemetry finalized, editor opens · IT-U10-3 Discard → files moved to the Trash folder fake · IT-U10-4 HUD window closed during recording → recording continues.
- **Break-it:** delete instead of Trash on Discard → IT-U10-3 red.
- **Real run:** I-04.
- **Verify:** V with `-p sx-feature-recovery`, `-p sx-feature-studio`.
- **Done when:** DW (real run in I-04).
- **Size:** M

#### U-11 · Accessibility permission for Studio (macOS)
- **Task:** Before a Studio recording on macOS, check Accessibility (needed by the mouse hook); when missing, explain and open System Settings; recording without it records no clicks and says so.
- **Req:** RL-REC-15 · G-13
- **Evidence:** `features/core/permissions/src/rules.rs`.
- **Expected:** `$A:100`; behaviour when missing: clicks missing → auto-zoom has `no-interactions` (spec status `$A:290`).
- **Depends on:** K-08
- **Files:** `features/core/permissions/src/rules.rs`, `features/domain/studio/src/jobs.rs`, `en.ftl`.
- **Steps:** 1 rule "studio needs Accessibility (macOS)" · 2 prompt with Open Settings / Record without clicks / Cancel · 3 manifest flag `clicksCaptured: false`.
- **Tests:** U-U11-1 rule true only on macOS when missing · E-U11-2 fake missing → dialog; "Record without clicks" → recording starts, flag false.
- **Break-it:** block recording when missing → E-U11-2 red.
- **Real run:** RR-RR9 (launchctl, no permission) → dialog screenshot → `$LOG/U-11-run/`.
- **Verify:** V with `-p sx-feature-permissions`, suite `studio_recording`.
- **Done when:** DW.
- **Size:** S

#### U-12 · Clip sequence operations (model)
- **Task:** Split, trim start/end to the playhead, move to an insertion index, resize within the source footage, merge, delete and set speed, keeping the primary track contiguous.
- **Req:** RL-TL-01, RL-TL-02 · G-14
- **Evidence:** none in `$SX` (G-14).
- **Expected:** `$A:107`, `$A:326-331`, `$A:443`; `$RL/docs/timeline-sequence.md:1-25` (separator has no duration; resizing limited by source footage and minimum clip duration; drag picks an insertion index; merge needs continuous footage, same speed and same audio settings).
- **Depends on:** K-03, D18
- **Files:** `libs/studio-model/src/sequence.rs` (new).
- **Steps:** 1 `split(at)` · 2 `trim_start_to(t)`, `trim_end_to(t)` · 3 `move_to_index(id, i)` with repack · 4 `resize(id, edge, delta)` clamped by `sourceMinMs/sourceMaxMs` (`$RL/src/components/video-editor/clipSpanChange.ts:15-27`) and the minimum clip duration of D18 · 5 `merge(ids)` with its conditions · 6 `delete(id)` repacks · 7 `set_speed(id, s)` keeps `sourceStartMs`, changes `endMs`.
- **Tests:** U-U12-1 split a 2× clip at timeline 500 → second clip `sourceStartMs` = first + 1000 · U-U12-2 left-trim a sped-up clip moves `sourceStartMs`, not position · U-U12-3 move clip 3 to index 0 → contiguous, sources kept · U-U12-4 resize stops at source bounds · U-U12-5 merge refused for different speeds · U-U12-6 delete middle → no gap · U-U12-7 set speed 2 on a 1000 ms clip → 500 ms.
- **Break-it:** recompute `sourceStartMs` from the new position on move → U-U12-3 red.
- **Real run:** n/a — model; U-33 drives it in the app.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** M

#### U-13 · Zoom regions (model)
- **Task:** Add (at playhead, default depth 3), move, resize, set depth 1–6 and mode, delete, clear all; zooms never overlap and may span clip separators.
- **Req:** RL-TL-03
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/types.ts:688-699` (scales, default depth 3); "Cannot place zoom here" when no space (`$RL/src/i18n/locales/en/timeline.json` key `zoom.cannotPlace`); `$A:108`.
- **Depends on:** K-03
- **Files:** `libs/studio-model/src/zoom.rs` (new).
- **Steps:** 1 `add_at(t)` uses free space, returns `NoSpace` · 2 move/resize clamped by neighbours · 3 depth/mode setters · 4 `clear_all`.
- **Tests:** U-U13-1 add into free space · U-U13-2 add where full → `NoSpace` · U-U13-3 resize into a neighbour stops at its edge · U-U13-4 depth 7 → rejected, 0 → rejected · U-U13-5 scale(depth 6) = 5.0.
- **Break-it:** allow overlap → U-U13-3 red.
- **Real run:** n/a — model; U-32 drives it.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** S

#### U-14 · Auto-zoom suggestions
- **Task:** `suggest_zooms(telemetry, clips, existing)` per `$A §6.1`, with the 4 status values; fresh recordings apply them automatically when the setting is on.
- **Req:** RL-TL-04
- **Evidence:** none.
- **Expected:** `$A:288-299`; `$RL/src/components/video-editor/timeline/zoomSuggestionUtils.ts:56-60` (2500 ms gap, 500 ms pad), `:240-300` (per-span projection, midpoint expansion, boundary shift); explicit clicks only; `manual-zoom` samples also anchor a zoom (`$A:94`).
- **Depends on:** K-01, U-12, U-13
- **Files:** `libs/studio-model/src/suggest.rs` (new).
- **Steps:** 1 press intervals from down/up samples · 2 clusters (gap 2500) with focus/anchor = strongest click · 3 project each kept source span separately (cut clicks dropped) · 4 expand around the anchor; shift at boundaries; skip overlaps · 5 statuses · 6 "Auto-apply fresh recording zooms" setting (default off: the spec shows a toggle; R6 → default off, note in REPORT) applied once when a new session opens.
- **Tests:** U-U14-1 `clicks.cursor.json` → 3 suggestions (1000+1200 merged; 4000; 8000) with expected start/end · U-U14-2 a click inside a cut → no zoom for it · U-U14-3 no telemetry → `no-telemetry` · U-U14-4 moves only → `no-interactions` · U-U14-5 all space taken → `no-slots` · U-U14-6 duplicated source span → zooms for both copies.
- **Break-it:** merge gap 3000 → U-U14-1 count changes → red.
- **Real run:** in I-02.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** M

#### U-15 · Speed regions (model)
- **Task:** Speed regions with the 7 allowed speeds (default 1.5×), non-overlapping, used by playback, export and audio.
- **Req:** RL-TL-05
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/types.ts:668-686`.
- **Depends on:** K-03, D17
- **Files:** `libs/studio-model/src/speed.rs` (new), `libs/studio-model/src/mapping.rs` (effective speed at t).
- **Steps:** 1 region ops like U-13 · 2 effective speed inside a region = clip speed × region speed (D17).
- **Tests:** U-U15-1 speed 3 rejected · U-U15-2 default 1.5 · U-U15-3 effective speed inside/outside a region.
- **Break-it:** ignore the region in the effective speed → U-U15-3 red.
- **Real run:** n/a — model.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** S

#### U-16 · Annotations (model + render)
- **Task:** Text, image, arrow (8 directions) and blur-mask annotations with time ranges, position/size in canvas percent, z-order and tracks, drawn by the scene through `libs/annotations`.
- **Req:** RL-TL-06
- **Evidence:** `libs/annotations/src/{text,arrow,effects}.rs` exist for images.
- **Expected:** `$RL/src/components/video-editor/types.ts:445-545` (types, defaults: position 50/50, size 30×20, text style, arrow `#2563EB` width 4, blur strength 20); positions may extend past the recording rectangle (`$A:110`).
- **Depends on:** K-03, K-07
- **Files:** `libs/studio-model/src/annotation.rs`, `libs/studio-scene/src/layers/annotations.rs`.
- **Steps:** 1 model ops (add at playhead, move, resize, z-order, track) · 2 scene layer: visible when `start ≤ t < end` (timeline time) · 3 blur mask blurs the content under it.
- **Tests:** U-U16-1 defaults · U-U16-2 golden frames: text, arrow up-right, image, blur · U-U16-3 not drawn at t = end · U-U16-4 position 110 % stays (not clamped) and is drawn partly outside.
- **Break-it:** clamp positions to 100 → U-U16-4 red.
- **Real run:** in U-34 (inspector) and I-02.
- **Verify:** V with `-p sx-studio-model`, `-p sx-studio-scene`.
- **Done when:** DW.
- **Size:** M

#### U-17 · Audio regions (model + mix + waveform)
- **Task:** Imported audio regions with volume, normalize and tracks; mixed in export; a waveform for the timeline.
- **Req:** RL-TL-07, RL-EX-08
- **Evidence:** `libs/ffmpeg/src/mix.rs` (amix builder).
- **Expected:** `$RL/src/components/video-editor/types.ts:593-601`; imported audio keeps its duration when moved (`$RL/docs/timeline-sequence.md:9`).
- **Depends on:** K-03, K-09
- **Files:** `libs/studio-model/src/audio.rs`, `libs/ffmpeg/src/export.rs` (audio inputs, `volume`, `loudnorm` when normalize), `features/domain/studio/src/waveform.rs` (FFmpeg `-f s16le` mono 100 Hz peaks).
- **Steps:** 1 model ops · 2 export graph adds `adelay` + `volume` (+ `loudnorm`) per region · 3 waveform peaks cached per file.
- **Tests:** U-U17-1 graph text for 2 regions · U-U17-2 moving keeps duration · IT-U17-3 export with a region: audio stream duration = timeline and RMS rises in the region window · IT-U17-4 waveform of the 880 Hz fixture is non-zero and 100 peaks/s.
- **Break-it:** omit `adelay` → IT-U17-3 RMS window red.
- **Real run:** in U-34/I-02 (add a music file, export, listen check replaced by RMS measure).
- **Verify:** V with `-p sx-studio-model`, `-p sx-ffmpeg`, `-p sx-feature-studio`.
- **Done when:** DW.
- **Size:** M

#### U-18 · Caption cues (model)
- **Task:** Caption cues (text, start, end, words) can be added, edited, split, merged and deleted; source-time cues are re-projected through the clips.
- **Req:** RL-TL-08
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/types.ts:603-616`; `$RL/docs/timeline-sequence.md:9` (source-based captions are re-projected).
- **Depends on:** K-03, U-12
- **Files:** `libs/studio-model/src/captions.rs`.
- **Steps:** 1 ops · 2 projection of source cues to timeline time (cues in cuts disappear; split cues across a cut).
- **Tests:** U-U18-1 split at word boundary keeps words · U-U18-2 merge two cues · U-U18-3 cue inside a cut not shown · U-U18-4 cue across a 2× clip has half the duration.
- **Break-it:** project with timeline time = source time → U-U18-4 red.
- **Real run:** n/a — model.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** S

#### U-19 · Undo/redo history (model)
- **Task:** Snapshot history of regions, clips, captions and audio settings (plus selection), saved in the project, with the loaded baseline set after gap packing.
- **Req:** RL-TL-10
- **Evidence:** none for video (image editor has its own undo).
- **Expected:** `$RL/src/components/video-editor/editorHistory.ts:11-31` (snapshot fields; past/current/future); `$A:444`.
- **Depends on:** K-03, U-12
- **Files:** `libs/studio-model/src/history.rs`.
- **Steps:** 1 `History {past, current, future}` capped at 3000 entries (`$RL/src/components/video-editor/editorHistory.ts:34`) · 2 save/load in the project (`history` field) · 3 baseline after `pack_gaps`.
- **Tests:** U-U19-1 do/undo/redo · U-U19-2 new edit after undo clears future · U-U19-3 loaded legacy gaps: first undo does not restore gaps · U-U19-4 history round trip in the project file.
- **Break-it:** baseline before packing → U-U19-3 red.
- **Real run:** in U-33/I-05.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** S

#### U-20 · Insert other recordings into the timeline
- **Task:** Drop a recording at a clip boundary: build an immutable combined source (fits the current canvas/frame rate), shift its telemetry and companion audio, add a clip with source bounds; undoable.
- **Req:** RL-TL-11
- **Evidence:** none.
- **Expected:** `$A:115`; `$RL/docs/ui-redundancy-audit.md:49` (combined source in `.recordly-media`, new footage fits the source canvas/fps, telemetry shifted, source bounds stop trimming into the next recording).
- **Depends on:** U-12, U-19, K-09
- **Files:** `libs/ffmpeg/src/combine.rs` (concat with scale/pad/fps), `features/domain/studio/src/insert.rs`, `libs/cursor-telemetry` (shift + letterbox adjust), `libs/studio-model/src/sequence.rs`.
- **Steps:** 1 combine argv into `<project>.media/` · 2 shift telemetry by the insert offset and letterbox scale · 3 clip with `sourceMinMs/MaxMs` · 4 history entry.
- **Tests:** IT-U20-1 insert a 720p clip into a 1080p project → combined source 1080p, duration sum · U-U20-2 telemetry shift and letterbox mapping · U-U20-3 trimming cannot cross the bounds · U-U20-4 undo removes the clip, keeps the combined file.
- **Break-it:** no letterbox adjust → U-U20-2 red.
- **Real run:** RR-S: drag a second session onto the timeline, play across the cut → frame grabs → `$LOG/U-20-run/`.
- **Verify:** V with `-p sx-ffmpeg`, `-p sx-cursor-telemetry`, `-p sx-feature-studio`.
- **Done when:** DW.
- **Size:** L

#### U-21 · Rendered cursor
- **Task:** A scene layer draws the cursor from telemetry: style (D8 set), size, spring smoothing, sway, click bounce, motion blur, "always default pointer", show/hide; the shape follows `cursorType`.
- **Req:** RL-LK-05 · D8
- **Evidence:** no video cursor layer; `libs/raster/src/path.rs` (vector paths).
- **Expected:** `$RL/src/components/video-editor/types.ts:173-178` (3.0, 0.67, 0.6, 2.5, 230 ms, 0.4); `$RL/src/components/video-editor/videoPlayback/cursorSway.ts:3-7` (π/18, 1400, 0.65, ×3, slider ×2); spring config `$RL/src/components/video-editor/videoPlayback/motionSmoothing.ts:6-66,137-221` (smoothing range 0–2, legacy max 0.5, stiffness boost 1.12); `$A:315-324`.
- **Depends on:** K-01, K-07
- **Files:** `libs/studio-motion/src/{spring,cursor}.rs` (new crate), `libs/studio-scene/src/layers/cursor.rs`, `libs/studio-scene/src/cursors/*.rs` (D8 vector set; community themes only with licence files, RL-AP-09).
- **Steps:** 1 spring step (critically damped, dt clamp) and cursor smoothing config from the slider · 2 position at t = spring-filtered telemetry, sampled deterministically from the start of the clip (seek replays from a cached state every 1 s) · 3 sway angle from velocity · 4 click bounce scale over 230 ms · 5 motion blur along velocity · 6 vector cursor set (12 shapes, hotspots) · 7 layer draw with show/hide and "always pointer".
- **Tests:** U-U21-1 spring settles to the target (error < 0.001 after 2 s at 60 Hz) · U-U21-2 seek determinism: render(t) after seeking = render(t) after playing from 0 (identical bytes) · U-U21-3 sway max rotation ≤ π/18 · U-U21-4 bounce peak at the click, back to 1 after 230 ms · U-U21-5 golden frames for arrow/text/pointer at size 3 · U-U21-6 hidden → no cursor pixels.
- **Break-it:** drop the deterministic replay (use wall-clock state) → U-U21-2 red.
- **Real run:** in I-02 (frame grabs of the export near a click).
- **Verify:** V with `-p sx-studio-motion`, `-p sx-studio-scene`.
- **Done when:** DW.
- **Size:** L

#### U-22 · Cursor idle hide
- **Task:** Precompute idle intervals once per telemetry; fade the cursor during long pauses with the spec timings; correct on the first frame after a seek.
- **Req:** RL-LK-06
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/videoPlayback/cursorIdleVisibility.ts:12-37` (on, 2000/500/300 ms, tolerance 2 px at 1920×1080, clamps 500–10 000, 0–2000, 100–1000, 0–10; fade-in 150 ms); presses keep it visible.
- **Depends on:** U-21
- **Files:** `libs/studio-motion/src/idle.rs`, `libs/studio-scene/src/layers/cursor.rs`.
- **Steps:** 1 idle intervals (no move beyond tolerance, no press, ≥ threshold) · 2 opacity(t) from intervals · 3 settings normalizer with the clamps.
- **Tests:** U-U22-1 3 s still → opacity 1 until 2500 ms into the pause, 0 at 2800 ms · U-U22-2 1.5 s pause → always 1 · U-U22-3 seek into 2900 ms → 0 on the first frame · U-U22-4 clamps · U-U22-5 move at the end → fade-in over 150 ms.
- **Break-it:** compute idle from playback history instead of precomputed intervals → U-U22-3 red.
- **Real run:** n/a — covered by I-03 golden frames.
- **Verify:** V with `-p sx-studio-motion`, `-p sx-studio-scene`.
- **Done when:** DW.
- **Size:** S

#### U-23 · Click effects
- **Task:** Ripple, spotlight, echo and burst drawn at clicks with colour, size, opacity and duration.
- **Req:** RL-LK-07
- **Evidence:** live highlighter only (`apps/desktop/src/highlighter_hooks.rs`).
- **Expected:** `$RL/src/components/video-editor/types.ts:72-115` (styles, `#9CA3AF`, 1, 1, 600 ms, colour normalizer: 3- or 6-digit hex, upper case, invalid → default); shapes `$RL/src/components/video-editor/videoPlayback/cursorClickEffects.ts:8-60` (ripple metrics, burst rays).
- **Depends on:** U-21
- **Files:** `libs/studio-scene/src/layers/click_effects.rs`, `libs/studio-model` (normalizer).
- **Steps:** 1 normalizers · 2 four effect drawers over the duration · 3 layer below the cursor.
- **Tests:** U-U23-1 colour normalizer cases (`#abc` → `#AABBCC`, `red` → default) · U-U23-2 golden frames per style at 0 %, 50 %, 100 % progress · U-U23-3 none → no pixels.
- **Break-it:** ignore the duration → 100 % golden red.
- **Real run:** n/a — golden frames; seen in I-02.
- **Verify:** V with `-p sx-studio-scene`, `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** M

#### U-24 · Loop cursor
- **Task:** With "Loop cursor" on, the last part of the cursor path blends back to the first position so a looping export does not jump.
- **Req:** RL-LK-15
- **Evidence:** none.
- **Expected:** `$A:323`; `$RL/src/components/video-editor/videoPlayback/cursorLoopTelemetry.ts` (blend window and curve: U-24 step 0 reads and cites the exact lines; no number is invented).
- **Depends on:** U-21
- **Files:** `libs/studio-motion/src/cursor_loop.rs`.
- **Steps:** 0 cite the blend window from the source · 1 blend function · 2 used by the cursor layer when the setting is on.
- **Tests:** U-U24-1 position at the last frame = position at frame 0 · U-U24-2 off → unchanged path.
- **Break-it:** blend toward the last position → U-U24-1 red.
- **Real run:** n/a — golden frames.
- **Verify:** V with `-p sx-studio-motion`.
- **Done when:** DW.
- **Size:** S

#### U-25 · Zoom camera transitions
- **Task:** Camera transform from zoom regions: in/out/connected timings and easings, eased-spring profiles sampled at 240 Hz and cached (32), read by timestamp; connected zooms glide.
- **Req:** RL-LK-08, RL-TL-03
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/videoPlayback/zoomTransition.ts:1-70` (240 Hz, settle 0.999, cache 32, normalize to final value, visible 0.99 point); `$RL/src/components/video-editor/types.ts:130,198-208` (easings; 1522.575 / 500 / 1015.05 / 1500 / 1000 ms; recordly, recordly, glide); scales `:688-697`.
- **Depends on:** U-13, U-21 (spring), K-07
- **Files:** `libs/studio-motion/src/zoom.rs`, `libs/studio-scene/src/camera.rs`.
- **Steps:** 1 easing functions (5) · 2 profile builder + cache · 3 camera(t) = scale and focus from active/adjacent regions (connected when gap ≤ 1500 ms and setting on) · 4 apply transform to the content layer.
- **Tests:** U-U25-1 profile ends at 1 and is monotonic for each easing · U-U25-2 cache keeps 32 entries · U-U25-3 scale at the middle of a depth-3 region = 1.8 · U-U25-4 two zooms 1000 ms apart, connect on → scale never returns to 1 between them · U-U25-5 same t at 24 fps and 60 fps sampling → same value (timestamp-based).
- **Break-it:** step the spring per rendered frame → U-U25-5 red.
- **Real run:** in I-02/I-03.
- **Verify:** V with `-p sx-studio-motion`, `-p sx-studio-scene`.
- **Done when:** DW.
- **Size:** L

#### U-26 · Follow camera and focus spaces
- **Task:** Auto-mode zooms follow the cursor and recentre within 25 % of the view edge; manual zooms keep their focus; telemetry focus (source) and picked focus (viewport) are converted through the crop.
- **Req:** RL-LK-09
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/videoPlayback/cursorFollowCamera.ts:15-60` (0.25 manual/auto, config defaults); `$RL/src/components/video-editor/videoPlayback/cameraTransform.ts:31-60`; `$RL/src/components/video-editor/types.ts:13-21` (`focusSpace`).
- **Depends on:** U-25
- **Files:** `libs/studio-motion/src/follow.rs`, `libs/studio-scene/src/camera.rs`.
- **Steps:** 1 follow state machine · 2 focus conversion source ↔ viewport through the crop · 3 clamp focus so the view stays inside the content.
- **Tests:** U-U26-1 cursor at 80 % of the view → recentre; at 60 % → no move · U-U26-2 manual mode ignores the cursor · U-U26-3 focus conversion with crop {0.25, 0.25, 0.5, 0.5} · U-U26-4 view never shows outside the content.
- **Break-it:** skip the crop conversion → U-U26-3 red.
- **Real run:** n/a — golden frames in I-03.
- **Verify:** V with `-p sx-studio-motion`, `-p sx-studio-scene`.
- **Done when:** DW.
- **Size:** M

#### U-27 · Zoom motion blur
- **Task:** Directional (pan) and radial (zoom) blur on the content while the camera moves, with the spec tuning.
- **Req:** RL-LK-16
- **Evidence:** `libs/raster/src/filter.rs` (blur filters).
- **Expected:** `$RL/src/components/video-editor/types.ts:180-197` (default 0.35; 41.8 px, 1, 11/s, 9/s, safe zone 6 px, thresholds 0).
- **Depends on:** U-25
- **Files:** `libs/studio-scene/src/layers/motion_blur.rs`.
- **Steps:** 1 camera velocity from the profile · 2 blur amounts with response smoothing · 3 0 = off.
- **Tests:** U-U27-1 static camera → no blur (identical bytes to blur 0) · U-U27-2 fast pan → blur ≤ 41.8 px · U-U27-3 golden frame mid-zoom.
- **Break-it:** blur when static → U-U27-1 red.
- **Real run:** n/a — golden frames.
- **Verify:** V with `-p sx-studio-scene`.
- **Done when:** DW.
- **Size:** M

#### U-28 · Webcam bubble
- **Task:** Draw the webcam track as a bubble: shape, soft-blur edge, 9 positions or custom X/Y, size or W/H, margin, roundness, shadow, mirror, crop, time offset, visible ranges, loop, reacts to zoom.
- **Req:** RL-LK-11
- **Evidence:** live overlay only (`libs/ffmpeg/src/camera.rs`).
- **Expected:** `$RL/src/components/video-editor/types.ts:144-238` (fields and defaults); `$A:333-335`.
- **Depends on:** K-05, K-07, U-25
- **Files:** `libs/studio-model/src/webcam.rs`, `libs/studio-scene/src/layers/webcam.rs`, `features/domain/studio/src/decode.rs` (second source).
- **Steps:** 1 model + normalizer (legacy roundness version) · 2 second decoder for the webcam file with `timeOffsetMs` · 3 layout per preset/custom with margin · 4 masks (circle, squircle, rectangle) + soft-blur edge + shadow · 5 react-to-zoom scale · 6 hidden outside visible ranges.
- **Tests:** U-U28-1 defaults · U-U28-2 golden frames: circle bottom-right, squircle top-left, custom 0.3/0.7, mirror · U-U28-3 time offset 500 ms → webcam frame = source t − 500 · U-U28-4 outside a visible range → no bubble · U-U28-5 react to zoom on/off changes the bubble scale only when on.
- **Break-it:** ignore mirror → golden red.
- **Real run:** RR-S: record with the camera, open the editor, move the bubble preset → screenshots → `$LOG/U-28-run/`.
- **Verify:** V with `-p sx-studio-model`, `-p sx-studio-scene`, `-p sx-feature-studio`.
- **Done when:** DW.
- **Size:** L

#### U-29 · Motion presets
- **Task:** "Focused" and "Cinematic" presets set the zoom durations and cursor spring values; presets are stored as values, and the matching preset is shown as selected.
- **Req:** RL-LK-10
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/cursorMotionPresets.ts:34-80`: base {zoomSmoothness 0.5, zoomIn 200, zoomOut 200, cursorSize 2.5, smoothing 0.67, stiffness ×1.35, damping ×0.79, mass ×1.29, bounce 2.5, 230 ms}; Focused zoomOut = 200/0.7; Cinematic zoomIn = 200/0.7, zoomOut = 200/0.7²; legacy Smooth tuple `:52-62` is recognised as Cinematic.
- **Depends on:** U-21, U-25
- **Files:** `libs/studio-model/src/motion_presets.rs`.
- **Steps:** 1 preset values · 2 `apply(preset)` · 3 `detect(values) -> Option<preset>` incl. the legacy tuple.
- **Tests:** U-U29-1 Focused values · U-U29-2 Cinematic values (285.714…, 408.163…) · U-U29-3 legacy tuple → Cinematic · U-U29-4 edited value → no preset selected.
- **Break-it:** Cinematic zoomOut = 200/0.7 → U-U29-2 red.
- **Real run:** n/a — model; UI in U-34.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** S

#### U-30 · Style presets
- **Task:** Save the whole look (background, frame, cursor, webcam style, captions style, zoom motion) as a named style preset and apply it to another project; source-specific data (webcam visible ranges, regions) is not saved.
- **Req:** RL-LK-12
- **Evidence:** none.
- **Expected:** `$A:131`; `$RL/docs/ui-redundancy-audit.md:58` ("style presets omit them [visible ranges] and preserve the current source's ranges when applied"); naming "Style presets" (`$A:219`).
- **Depends on:** K-03, U-28
- **Files:** `libs/studio-model/src/style_presets.rs`, `features/domain/studio/src/presets.rs` (file in the personal folder `StudioStylePresets.json`).
- **Steps:** 1 preset type = look subset · 2 save/list/delete/apply · 3 apply keeps the target's visible ranges.
- **Tests:** U-U30-1 saved preset has no regions/ranges · U-U30-2 apply keeps target ranges · E-U30-3 save in project A, apply in project B → preview changes.
- **Break-it:** apply overwrites visible ranges → U-U30-2 red.
- **Real run:** in U-34 real run.
- **Verify:** V with `-p sx-studio-model`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** S

#### U-31 · Per-clip source audio
- **Task:** Per clip, mute or set the volume of the system and mic source tracks, or separate the clip from its audio; preview and export follow.
- **Req:** RL-LK-14, RL-EX-08
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/audio/audioTypes.ts:3-17` (track ids mixed/system/mic, settings per track); labels "Source System", "Source Mic" (`settings.json` `audio.*`).
- **Depends on:** K-09, U-12
- **Files:** `libs/studio-model/src/source_audio.rs`, `libs/ffmpeg/src/export.rs`, `features/domain/studio/src/playback_audio.rs`.
- **Steps:** 1 model (`sourceAudioTrackSettingsByClip`, default) · 2 export graph per clip per track · 3 preview audio (FFmpeg audio pipe to the platform audio output, or the existing player audio path if present — check first; no new dependency).
- **Tests:** U-U31-1 graph mutes the mic for clip 2 only · IT-U31-2 export RMS of the mic frequency (880 Hz) is ~0 in clip 2 · U-U31-3 separate → clip audio removed, an audio region created.
- **Break-it:** mute applied to all clips → U-U31-1 red.
- **Real run:** RR-S: mute mic in one clip, export, measure with `ffmpeg -af astats` → `$LOG/U-31-run/`.
- **Verify:** V with `-p sx-studio-model`, `-p sx-ffmpeg`, `-p sx-feature-studio`.
- **Done when:** DW. If no audio output exists in `crates/platform` for preview, record NEW (preview audio) and finish the export part as PARTIAL.
- **Size:** M

#### U-32 · Timeline widget
- **Task:** The timeline (S-STU-11): rows for clips, zooms, annotations (tracks), captions, audio (tracks); playhead; drag and resize with 8 px snapping to block edges and clip cuts; hover ghost to add; Shift+scroll pans, Ctrl+scroll zooms; labels hide on narrow blocks.
- **Req:** RL-TL-09, RL-AP-07
- **Evidence:** none.
- **Expected:** `$A:113`, `$A:203-205`; `$RL/docs/timeline-sequence.md:13-17` (8 px at every zoom level, duration kept on drag, release beyond the distance, zooms may span separators; separator has no duration).
- **Depends on:** K-08, U-12, U-13, U-15, U-16, U-17, U-18
- **Files:** `features/domain/studio/src/timeline_model.rs` (pure: px↔time, snapping, hit tests), `features/domain/studio/src/ui/timeline/*`.
- **Steps:** 1 pure px↔time with zoom/pan · 2 snapping candidates (all block edges + cuts) within 8 px · 3 hit testing and drag/resize producing model ops · 4 drawing rows (R17: one `render_*` per arm) · 5 hover ghost → add op · 6 scroll gestures.
- **Tests:** U-U32-1 snap at 7 px yes, 9 px no, at zoom levels 1×, 4×, 16× · U-U32-2 drag keeps duration · U-U32-3 separator hit → its cut time · E-U32-4 drag a zoom block near a clip cut → snaps (model state) · E-U32-5 Ctrl+scroll changes the time scale; Shift+scroll pans.
- **Break-it:** snap distance in ms instead of px → U-U32-1 at 16× red.
- **Real run:** RR-S: drag/resize blocks, screenshots before/after → `$LOG/U-32-run/`.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** XL (PARTIAL after steps 3 and 5)

#### U-33 · Clip operations in the editor
- **Task:** Split (Ctrl+B), trim start/end to the playhead (Q/W), reorder by drag, merge selected, delete, set speed and Add Speed (S) from the editor, all undoable.
- **Req:** RL-TL-01, RL-TL-05, RL-TL-10
- **Evidence:** none.
- **Expected:** `$RL/src/lib/shortcuts.ts:96-107` (defaults); `$RL/src/i18n/locales/en/timeline.json` (`addSpeed` "S", `trim.addTrim` "T"); merge refusal message key `editing.mergeClipsUnavailable`.
- **Depends on:** U-19, U-32
- **Files:** `features/domain/studio/src/commands.rs`, `features/domain/studio/src/ui/*`.
- **Steps:** 1 commands calling U-12/U-15 ops through history · 2 key bindings (configurable later, U-36) · 3 merge refusal toast.
- **Tests:** E-U33-1 Ctrl+B at 2 s → 2 clips · E-U33-2 Q at 1 s → first clip starts at 1 s source · E-U33-3 undo restores · E-U33-4 merge refused for different speeds → toast · E-U33-5 S adds a speed region at the playhead.
- **Break-it:** split without a history entry → E-U33-3 red.
- **Real run:** RR-S: split, reorder, export; export duration = new timeline (`ffprobe`) → `$LOG/U-33-run/`.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** M

#### U-34 · Inspectors, Add menu, Help menu, crop editor
- **Task:** Scene (background, frame, crop, aspect), Cursor (incl. click effects, idle hide), Webcam, Settings (zoom motion, motion presets, style presets, shortcuts link) inspectors with Basic/Advanced; block inspectors (zoom, clip, annotation, audio, speed); one Add menu; one Help menu; one crop editor with pixel fields.
- **Req:** RL-AP-07, RL-LK-01..04, RL-LK-10, RL-LK-12
- **Evidence:** image editor panels exist (`features/domain/editor`); beautify panel controls.
- **Expected:** `$A:188-220`; control names and ranges from `$RL/src/i18n/locales/en/settings.json` (`effects.*`, `crop.*`, `background.*`) and the defaults in `types.ts`; UX fixes `$A:213-220` (one crop editor, zoom settings together, one Add menu, Help menu, preset names).
- **Depends on:** K-08, U-21..U-30, U-32
- **Files:** `features/domain/studio/src/ui/inspectors/*`, `features/domain/studio/src/ui/{add_menu,help_menu,crop_editor}.rs`, `en.ftl`.
- **Steps:** 1 Scene · 2 Cursor · 3 Webcam · 4 Settings · 5 block inspectors with delete in the footer only · 6 Add menu (zoom, annotation types, audio, caption, speed) · 7 Help menu (shortcuts, docs link) · 8 crop editor (drag edges/corners, Shift square, pixel fields, aspect lock); no crop sliders elsewhere.
- **Tests:** E-U34-1 each inspector `s-stu-13..17` changes its model field and the preview hash · E-U34-2 Advanced hides/shows the tuning controls · E-U34-3 Add menu lists all insertions · E-U34-4 crop pixel field 100 → crop x = 100/width · E-U34-5 no second crop control exists (testid search) · E-U34-6 selecting an annotation shows its inspector; choosing a rail tool clears it.
- **Break-it:** a Scene control writes to the wrong field → E-U34-1 red.
- **Real run:** RR-S: screenshot of each inspector and the crop editor → `$LOG/U-34-run/`.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** XL (PARTIAL after each inspector)

#### U-35 · Selection, delete, copy/paste, Tab
- **Task:** Delete/Backspace/delete shortcut remove any selected block (not inside text fields or IME composition); copy, paste, duplicate; Tab/Shift+Tab cycle annotations; rail tool clears selection.
- **Req:** RL-TL-12, RL-TL-13
- **Evidence:** none.
- **Expected:** `$A:199-202`, `$A:448-449`; `$RL/src/lib/shortcuts.ts:40-64` (fixed shortcuts); `$RL/docs/ui-redundancy-audit.md` "Interaction defects fixed" list.
- **Depends on:** U-32, U-34
- **Files:** `features/domain/studio/src/selection.rs` (pure), `features/domain/studio/src/ui/*`.
- **Steps:** 1 pure selection priority and key guard (text focus, IME) · 2 delete for every block type · 3 clipboard ops (internal) · 4 Tab cycling.
- **Tests:** U-U35-1 guard: text field focused → delete ignored · U-U35-2 IME composing → ignored · E-U35-3 delete each block type (clip, zoom, annotation, caption, audio, speed) · E-U35-4 copy/paste a zoom at the playhead · E-U35-5 Tab cycles 3 annotations.
- **Break-it:** remove the text-field guard → U-U35-1 red.
- **Real run:** RR-S: type in an annotation text box with Backspace → text edits, block stays → `$LOG/U-35-run/`.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** M

#### U-36 · Configurable editor shortcuts
- **Task:** Nine configurable actions with defaults, conflict detection against each other and the fixed list, saved per user; a shortcuts dialog (S-STU-21) and help overlay.
- **Req:** RL-AP-06
- **Evidence:** `libs/hotkeys-model/src/conflicts.rs` (global hotkey conflicts).
- **Expected:** `$RL/src/lib/shortcuts.ts:1-107` (actions, defaults Z, Ctrl+B, Q, W, A, F, Ctrl+D, Ctrl+Shift+D, Space; fixed list; version 1; Ctrl = Cmd on macOS).
- **Depends on:** U-33, U-35
- **Files:** `libs/hotkeys-model/src/editor_shortcuts.rs` (new module), `features/domain/studio/src/ui/shortcuts_dialog.rs`, `features/domain/studio/src/settings.rs`.
- **Steps:** 1 model + conflict check · 2 storage `StudioShortcuts.json` (version 1) · 3 dialog · 4 key dispatch reads the config.
- **Tests:** U-U36-1 defaults · U-U36-2 binding Tab → conflict with fixed "Cycle Annotations Forward" · U-U36-3 binding Z for split → conflict with addZoom · E-U36-4 rebind split to S+Ctrl → works, old key does nothing.
- **Break-it:** skip fixed-list checks → U-U36-2 red.
- **Real run:** RR-S: rebind, restart app, binding kept → `$LOG/U-36-run/`.
- **Verify:** V with `-p sx-hotkeys-model`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** M

#### U-37 · Caption generation (BLOCKED-BY D7)
- **Task:** Generate captions on the device with word timing from the recording's audio (mic preferred), with model download/delete, language choice and progress.
- **Req:** RL-LK-13 · D7
- **Evidence:** none.
- **Expected:** `$RL/src/shared/captionModels.ts:1-27` (models, sizes, languages); `$RL/electron/ipc/captions/generate.ts:1-60` (16 kHz PCM, silence detection, phrase segmentation); `$A:132`.
- **Depends on:** D7, U-18, K-05
- **Files:** per D7 (e.g. `features/domain/captions/**` new feature, `libs/ffmpeg/src/pcm.rs`).
- **Steps:** decided after D7 (owner): download flow like the FFmpeg downloader, run the engine, parse word timings, silence split, phrase segmentation into cues.
- **Tests:** IT-U37-1 fixture speech clip → cues with word timings in order · U-U37-2 parser of engine output · E-U37-3 download prompt, cancel, delete model.
- **Break-it:** drop word timings → IT-U37-1 red.
- **Real run:** RR-S: generate captions for a 10 s spoken recording → cue list screenshot → `$LOG/U-37-run/`.
- **Verify:** V with the D7 crates.
- **Done when:** DW.
- **Size:** L

#### U-38 · Caption styles, inspector and sidecar files
- **Task:** Captions inspector (S-STU-16) and scene layer: 8 styles, fade/rise/pop, font, size, rows, position, width, box radius, colours, background opacity; optional `.srt` + `.vtt` next to the export.
- **Req:** RL-LK-13 (display), RL-EX-05, RL-TL-08 (UI)
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/types.ts:619-665` (styles, settings, defaults: reveal, 30 px, bottom 3, centre 50, width 62, rows 1, none, radius 8, white, opacity 1); layout rules `$RL/src/components/video-editor/captionLayout.ts`.
- **Depends on:** U-18, K-07, K-09
- **Files:** `libs/studio-scene/src/layers/captions.rs`, `libs/studio-model/src/caption_files.rs` (SRT/VTT writers), `features/domain/studio/src/ui/inspectors/captions.rs`.
- **Steps:** 1 layout (wrap to width, max rows) · 2 styles and animations · 3 inspector incl. cue editing (U-18 ops) · 4 SRT/VTT writers + export option.
- **Tests:** U-U38-1 SRT/VTT text for 2 cues (timestamps `00:00:01,000` / `00:00:01.000`) · U-U38-2 wrap at width 62 % with 2 rows · U-U38-3 golden frames for 3 styles · E-U38-4 export with sidecar on → 3 files.
- **Break-it:** VTT with commas → U-U38-1 red.
- **Real run:** RR-S: hand-made cues, export with sidecars → files listed → `$LOG/U-38-run/`.
- **Verify:** V with `-p sx-studio-scene`, `-p sx-studio-model`, suite `studio_export`.
- **Done when:** DW.
- **Size:** M

#### U-39 · Project lifecycle
- **Task:** Opening (new session, project file, video file), Home vs editor routing, save/save as, autosave of named projects every 300 ms (one in flight), atomic writes, save-before-close prompt, relink dialog (S-STU-22) for a missing recording.
- **Req:** RL-AP-01, RL-AP-02, RL-AP-08
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/project/projectAutosave.ts:1-17`; `$RL/electron/editorStartupView.ts:1-17`; `$A:152`.
- **Depends on:** K-03, K-08, U-19
- **Files:** `features/domain/studio/src/project.rs`, `features/domain/studio/src/ui/relink.rs`, `apps/desktop/src/studio_host.rs`.
- **Steps:** 1 open paths and routing · 2 autosave tick (skip when a save is in flight; failures do not stop later ticks) · 3 close prompt (Save / Don't save / Cancel) for unnamed or dirty projects · 4 relink: pick a file, check duration matches ± 1 s, update path.
- **Tests:** U-U39-1 routing table (project/video/session → editor; none → Home) · IT-U39-2 slow save (fake fs delay 1 s) → no second save starts · IT-U39-3 failed save → next tick saves · E-U39-4 close dirty unnamed → prompt · E-U39-5 missing recording → relink dialog; relink → editor opens.
- **Break-it:** allow overlapping saves → IT-U39-2 red.
- **Real run:** I-05.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** M

#### U-40 · Recent projects and thumbnails
- **Task:** Keep the 16 most recent projects with a `<name>.preview.png` thumbnail rendered by the scene at the current playhead (or first frame).
- **Req:** RL-AP-03
- **Evidence:** `features/core/recent` (recent list for other items).
- **Expected:** `$RL/electron/ipc/constants.ts:5-9` (`.preview.png`, max 16).
- **Depends on:** U-39
- **Files:** `features/core/recent/src/*` (studio kind) or `features/domain/studio/src/recent.rs`, thumbnail via `sx-studio-scene`.
- **Steps:** 1 recent list (dedupe, newest first, cap 16) · 2 thumbnail on save (debounced) · 3 menu entries.
- **Tests:** U-U40-1 17th project drops the oldest · U-U40-2 reopening moves it to the top · IT-U40-3 thumbnail file exists after save and matches the scene render.
- **Break-it:** cap 15 → U-U40-1 red.
- **Real run:** RR-S: open 2 projects → recent menu screenshot → `$LOG/U-40-run/`.
- **Verify:** V with the crates touched.
- **Done when:** DW.
- **Size:** S

#### U-41 · Export dialog
- **Task:** Export dialog (S-STU-18): MP4 resolution (FHD/QHD/4K/Original/custom even 2–8192, linked to the canvas ratio), 24/30/60 fps, Fast/Balanced/Quality; GIF fps/loop/size; size estimate; caption sidecar toggle; destination "Save" or "Save and run after-capture tasks".
- **Req:** RL-EX-02, RL-EX-04, RL-EX-06
- **Evidence:** none.
- **Expected:** `$RL/src/components/video-editor/exportDimensions.ts:106-110`; `$RL/src/components/video-editor/exportPreferences.ts:14-100` (preferences, defaults: medium quality, 30 fps, balanced, custom 1920×1080); `$RL/src/lib/exporter/types.ts:234-290`; estimate `$RL/src/lib/exporter/exportSizeEstimate.ts:18-45` (bitrate × duration + AAC audio).
- **Depends on:** K-09
- **Files:** `libs/studio-model/src/export_prefs.rs`, `features/domain/studio/src/ui/export_dialog.rs`, `features/domain/studio/src/export.rs`.
- **Steps:** 1 pure dimension rules (long edge, even rounding, custom validation) · 2 estimate function · 3 dialog + preferences saved · 4 destination wiring (K-09 file job).
- **Tests:** U-U41-1 2560×1600 source with QHD → 1920×1200 · U-U41-2 custom 1919 → invalid message · U-U41-3 estimate for 10 s at a known bitrate · E-U41-4 choose GIF → GIF controls shown, MP4 hidden · E-U41-5 "Save" → no after-capture task; "Save and run tasks" → fake uploader called.
- **Break-it:** round odd sizes down to odd → U-U41-1 variant red.
- **Real run:** RR-S: export 4K and FHD; `ffprobe` sizes → `$LOG/U-41-run/`.
- **Verify:** V with `-p sx-studio-model`, `-p sx-feature-studio`, suite `studio_export`.
- **Done when:** DW.
- **Size:** M

#### U-42 · GIF export and size optimization
- **Task:** GIF export through the same frames (fps 15/20/25/30, loop, max height 720/1080/original) with the existing palette two-pass; "Optimize size" reduces colours and size, keeps the original when it fails or does not shrink.
- **Req:** RL-EX-03
- **Evidence:** `libs/ffmpeg/src/gif.rs` (palettegen/paletteuse).
- **Expected:** `$RL/src/lib/exporter/types.ts:243-290`; `$RL/src/lib/exporter/gifOptimization.ts:1-60` (summary fields, keep original on failure); messages `settings.json` `export.optimize*`.
- **Depends on:** K-09, U-41
- **Files:** `features/domain/studio/src/export.rs`, `libs/ffmpeg/src/gif.rs` (only new options).
- **Steps:** 1 frames → lossless intermediate → existing GIF two-pass · 2 size presets · 3 optimize pass (fewer colours, scale) + compare sizes.
- **Tests:** IT-U42-1 GIF at 15 fps, loop on → `ffprobe` fps and loop flag · IT-U42-2 720 preset on 1080 source → height 720 · IT-U42-3 optimize result ≤ original, else original kept and message "0% smaller".
- **Break-it:** keep the bigger file → IT-U42-3 red.
- **Real run:** in I-06.
- **Verify:** V with `-p sx-ffmpeg`, `-p sx-feature-studio`.
- **Done when:** DW.
- **Size:** M

#### U-43 · Home dashboard
- **Task:** Home (S-STU-19): project grid with thumbnails and hover preview, folders with colours, sort, filters, raw recordings list, "Record new".
- **Req:** RL-AP-04
- **Evidence:** history window exists (`features/domain/history`).
- **Expected:** `$A:150`; `$RL/src/components/video-editor/dashboard/*` (librarySort.ts sort keys, FolderColors.tsx colours, useProjectFolders.ts folder model).
- **Depends on:** U-39, U-40
- **Files:** `features/domain/studio/src/library.rs` (pure: scan, sort, folders), `features/domain/studio/src/ui/home.rs`.
- **Steps:** 1 scan the projects folder · 2 sort/filter keys from the source · 3 folders with colours (stored in `StudioLibrary.json`) · 4 grid + hover preview (thumbnail sequence, no live video) · 5 raw recordings tab.
- **Tests:** U-U43-1 sort keys · U-U43-2 folder assignment persists · E-U43-3 grid shows fixture projects; open one → editor.
- **Break-it:** sort ignores the direction → U-U43-1 red.
- **Real run:** RR-S: Home screenshot with 3 projects in 2 folders → `$LOG/U-43-run/`.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** L

#### U-44 · Clips library
- **Task:** Clips library (S-STU-20): search, select, double-click/+ or drag to insert (U-20), move to Trash with undo; staged files go to the system Trash on the next removal or app exit.
- **Req:** RL-AP-05
- **Evidence:** none.
- **Expected:** `$A:151`, `$A:455`; `$RL/docs/ui-redundancy-audit.md:48,56,65` (160×90 JPEG stills cached by path+mtime+size; full filename with ellipsis; staging + undo + Trash on next removal/exit).
- **Depends on:** U-20, U-43
- **Files:** `features/domain/studio/src/library.rs`, `features/domain/studio/src/ui/clips.rs`.
- **Steps:** 1 list + stills cache · 2 search/select · 3 insert actions · 4 staged removal with undo; Trash through the platform fs trait.
- **Tests:** U-U44-1 still cache key changes with mtime · U-U44-2 remove → staged; undo → restored; next removal → previous goes to Trash (fake) · E-U44-3 search filters by name.
- **Break-it:** delete instead of Trash → U-U44-2 red.
- **Real run:** RR-S: remove + undo; remove twice → first in the macOS Trash (`ls ~/.Trash`, only files the card created) → `$LOG/U-44-run/`.
- **Verify:** V with `-p sx-feature-studio`, suite `studio_editor`.
- **Done when:** DW.
- **Size:** M

#### U-45 · Import `.recordly` projects (BLOCKED-BY D12)
- **Task:** One-way import of a `.recordly` project (version 2) into `.sxstudio`, mapping fields and converting legacy trims to clips.
- **Req:** RL-AP-10 · D12
- **Evidence:** none.
- **Expected:** `$A:265-284`; `$RL/src/components/video-editor/projectPersistenceTypes.ts:22-87`; trims→clips `types.ts:420-450`.
- **Depends on:** D12, K-03
- **Files:** `libs/studio-model/src/import_recordly.rs`.
- **Steps:** 1 parse with defaults · 2 map fields · 3 telemetry path `<video>.cursor.json` reused as is (same v2 format).
- **Tests:** U-U45-1 hand-written `.recordly` fixture (from the spec types, not copied from `$RL` files) → expected `.sxstudio` · U-U45-2 legacy `trimRegions` → clips.
- **Break-it:** skip trims conversion → U-U45-2 red.
- **Real run:** RR-S: import the fixture, editor opens → `$LOG/U-45-run/`.
- **Verify:** V with `-p sx-studio-model`.
- **Done when:** DW.
- **Size:** S

#### U-46 · Native capture backends (BLOCKED-BY D11)
- **Task:** Optional ScreenCaptureKit (macOS 14+) and Windows Graphics Capture backends for Studio: cursor excluded, 60 fps, bitrate `max(8 Mbps, w·h·fps·0.15)`, system audio and mic as separate tracks; FFmpeg stays the fallback.
- **Req:** RL-REC-16 · D11
- **Evidence:** FFmpeg only (X7).
- **Expected:** `$RL/electron/native/ScreenCaptureKitRecorder.swift:416-424,1439-1455` (fps 1–240 default 60, `showsCursor = false`, bitrate rule, AAC 48 kHz 2 ch, 192/160/128 kbps); `$RL/electron/native/wgc-capture/src/wgc_session.cpp:138` (cursor capture off).
- **Depends on:** D11, K-04
- **Files:** per D11 (`crates/platform/src/native/mac/sck.rs`, `crates/platform/src/native/windows/wgc.rs`, a capture backend trait in `crates/platform/src/capture.rs`).
- **Steps:** decided after D11.
- **Tests:** IT-U46-1 backend selection and fallback with fakes · RR on each OS.
- **Break-it:** fallback disabled → IT-U46-1 red.
- **Real run:** macOS SCK recording `ffprobe` + no cursor; Windows NOT VERIFIED until an owner machine.
- **Verify:** V with `-p sx-platform`, `-p sx-feature-recording`.
- **Done when:** DW.
- **Size:** XL

#### U-47 · Wayland portal capture (BLOCKED-BY D11)
- **Task:** Studio recording on Wayland through the screencast portal with cursor metadata (no cursor in the video), PipeWire frames, evdev clicks, and stop/pause/resume/mark-zoom control.
- **Req:** RL-REC-17 · D11
- **Evidence:** FFmpeg x11grab only.
- **Expected:** `$A:345`; `$RL/electron/native/portal-cursor/src/{main.rs:19-24,clicks.rs:317-371}` (stdin commands; `/dev/input/event*`, needs the `input` group, message when unreadable).
- **Depends on:** D11, K-04
- **Files:** per D11 (`crates/platform/src/native/linux/portal.rs`).
- **Steps:** decided after D11; clean-room (R19) even though `$RL` has Rust code.
- **Tests:** IT-U47-1 control command parsing · RR on a Wayland machine.
- **Break-it:** ignore pause → IT-U47-1 red.
- **Real run:** NOT VERIFIED until an owner Linux/Wayland machine.
- **Verify:** V with `-p sx-platform`.
- **Done when:** DW.
- **Size:** XL

### 7.5 I · End-to-end flows

#### I-01 · Telemetry ↔ video sync on the real app
- **Task:** Prove on this Mac that clicks in `cursor.json` line up with the video within ±1 frame, also after pause/resume, and that the video has no OS cursor.
- **Req:** RL-REC-02, RL-REC-03, RL-REC-04
- **Evidence:** unit/IT coverage from K-01, K-02, K-04, U-07 (fakes only).
- **Expected:** `$A:428` (±1 frame including after pause/resume); `$A:96`.
- **Depends on:** U-01, U-05, U-07, K-04
- **Files:** `xtask/src/studio_sync.rs` (new: frame analysis helper: finds the first frame where the `TOOLS/pattern` colour flips, using `ffmpeg -vf signalstats`), `apps/desktop/tests/e2e/E2E-REPORT.md`.
- **Steps:** 1 RR-S; `TOOLS/pattern` full region; Studio record at 30 fps · 2 `TOOLS/mouse click` at 2 s, 4 s; pause 2 s; resume; click at 8 s; stop · 3 analyse: for each click, |video flip time − telemetry click time| · 4 frame grabs at the pointer: all `#00FF00` ± 8.
- **Tests:** RR assertions above; analysis helper unit-tested on a synthetic video with flips at known frames (red first).
- **Break-it:** run once with telemetry not paused (temporary local patch, reverted) → post-pause click off by ~2000 ms → FAIL shown.
- **Real run:** this card is the real run → `$LOG/I-01-run/` (video, json, analysis table, app log grep).
- **Verify:** `cargo test -p xtask studio_sync` → the real run → `cargo xtask ci`.
- **Done when:** every click within ±33 ms (+ the pattern window's own repaint, measured once with a high-speed `screencapture -v` reference and subtracted; if repaint alone is > 1 frame, STUCK with the numbers and ask, R6) and no cursor pixels.
- **Size:** M

#### I-02 · Record → edit → export → after-capture tasks
- **Task:** One full Studio flow: record with clicks, editor opens, auto-zoom suggestions applied, change background and cursor style, split once, export MP4, the after-capture task runs and the upload fake gets the file.
- **Req:** RL-REC-01, RL-TL-04, RL-EX-01, RL-EX-06
- **Evidence:** per-card E2E only.
- **Expected:** `$A:174-186` record flow; `$A:20-22` hand-off.
- **Depends on:** I-01, U-14, U-21, U-33, U-34, U-41
- **Files:** `apps/desktop/tests/e2e/studio_export.rs`, `E2E-REPORT.md`.
- **Steps:** 1 E2E with fakes (fake FFmpeg plays the fixture; fake uploader) · 2 the same on the real app with "Save and run after-capture tasks" set to "Open in file manager".
- **Tests:** E-I02-1 the whole flow in one test, asserting: session files → editor → 3 suggested zooms → export file → after-capture task called with the file path.
- **Break-it:** skip the file job hand-off → E-I02-1 red.
- **Real run:** RR-S end to end; export `ffprobe`; frame grab inside a zoom shows scale ≈ 1.8; Finder window opened (screenshot) → `$LOG/I-02-run/`.
- **Verify:** `cargo xtask e2e --suite studio_export` → real run → `cargo xtask ci`.
- **Done when:** DW.
- **Size:** M

#### I-03 · Preview equals export
- **Task:** For a fixture project using every layer, the preview frame at t and the exported frame at t match within tolerance at 10 times.
- **Req:** RL-EX-01
- **Evidence:** K-07 golden tests cover the scene alone.
- **Expected:** `$A:23-26`, `$A:352-358`.
- **Depends on:** K-09, U-16, U-21..U-28, U-38
- **Files:** `features/domain/studio/tests/preview_export.rs`.
- **Steps:** 1 render preview frames through the editor path (decoder + scene at export size) · 2 export · 3 decode the export at the same times · 4 compare (PSNR ≥ 40 dB, allowing encoder loss).
- **Tests:** IT-I03-1 the comparison at t = 0, 0.5, 1.2, 2.0, 3.3, 4.0, 5.5, 6.0, 8.0, 9.9 s.
- **Break-it:** export path skips the idle-hide layer → PSNR drops at the idle time → red.
- **Real run:** n/a — the pipelines are the real ones; the comparison is automated. The real app export in I-02 covers the window.
- **Verify:** `cargo test -p sx-feature-studio --test preview_export` → `cargo xtask ci`.
- **Done when:** DW.
- **Size:** M

#### I-04 · Crash recovery of a Studio session
- **Task:** Kill the app during a Studio recording; the next start offers the session; Open shows it in the editor with telemetry up to the last flush.
- **Req:** RL-REC-13
- **Evidence:** U-10 IT with fakes.
- **Expected:** `$A:99`, `$A:453`; R16.
- **Depends on:** U-10, U-39
- **Files:** `apps/desktop/tests/e2e/studio_recording.rs`, `E2E-REPORT.md`.
- **Steps:** 1 E2E: control channel kill during recording, restart, recovery offer · 2 real run: `kill -9 $PID` (own process only, R20) 5 s into a recording; restart; Open.
- **Tests:** E-I04-1 recovery list contains the session; Open → editor with duration ≥ 4 s.
- **Break-it:** disable the telemetry flush → editor shows no cursor data → red.
- **Real run:** as step 2 → `$LOG/I-04-run/`.
- **Verify:** `cargo xtask e2e --suite studio_recording` → real run → `cargo xtask ci`.
- **Done when:** DW.
- **Size:** S

#### I-05 · Project round trip
- **Task:** Edit, autosave, quit, reopen: every field, region and the undo history come back; an old/partial project loads with defaults.
- **Req:** RL-AP-01, RL-AP-02, RL-TL-10
- **Evidence:** K-03 unit tests.
- **Expected:** `$A:265-284`, `$A:445`, `$A:152`.
- **Depends on:** U-39, U-19, U-34
- **Files:** `apps/desktop/tests/e2e/studio_editor.rs`, `E2E-REPORT.md`.
- **Steps:** 1 E2E: change one setting per inspector, add one block per type, quit, relaunch, compare `studio.state` · 2 open `project-v1.sxstudio` with half the keys removed → defaults · 3 undo after reopen works.
- **Tests:** E-I05-1, E-I05-2, E-I05-3 as the steps.
- **Break-it:** drop `history` from the saved file → E-I05-3 red.
- **Real run:** RR-S: same with a real session; diff the two state dumps → `$LOG/I-05-run/`.
- **Verify:** `cargo xtask e2e --suite studio_editor` → real run → `cargo xtask ci`.
- **Done when:** DW.
- **Size:** S

#### I-06 · GIF export and upload
- **Task:** Export a looping GIF with size optimization and send it through an existing upload destination (fake in E2E).
- **Req:** RL-EX-03, RL-EX-06
- **Evidence:** U-42 IT.
- **Expected:** `$A:140`.
- **Depends on:** U-42, I-02
- **Files:** `apps/desktop/tests/e2e/studio_export.rs`, `E2E-REPORT.md`.
- **Steps:** 1 E2E with the fake uploader · 2 real run saving to disk (no real upload: R13, outward-facing).
- **Tests:** E-I06-1 GIF fps 15, loop, ≤ original size, uploader called.
- **Break-it:** loop off → assertion red.
- **Real run:** RR-S GIF export → `ffprobe` → `$LOG/I-06-run/`.
- **Verify:** `cargo xtask e2e --suite studio_export` → real run → `cargo xtask ci`.
- **Done when:** DW.
- **Size:** S

### 7.6 C · Close-out

#### C-01 · Re-run the gap check
- **Task:** Re-run Step 2 for every unit and record old → new severity for G-01..G-23 and NEW rows.
- **Req:** §6
- **Evidence:** `$LOG/gaps/`.
- **Expected:** every in-scope row S0, or DEFERRED/BLOCKED by the owner.
- **Depends on:** all I cards
- **Files:** `docs/plan/v8/GAPS.md`.
- **Steps:** 1 batch of 10 units · 2 evidence per variant · 3 severity table.
- **Tests:** n/a — evidence card. · **Break-it:** n/a. · **Real run:** the evidence runs themselves.
- **Verify:** listed per row.
- **Done when:** table complete with evidence links.
- **Size:** M

#### C-02 · Gates, trace, E2E report and NOT VERIFIED list
- **Task:** Run the full gates, count traced ids, update `E2E-REPORT.md`, and write the NOT VERIFIED list with exact owner commands.
- **Req:** CLAUDE.md "Before finishing"; D2
- **Evidence:** —
- **Expected:** `cargo xtask ci` green; trace counts every `F-RL-*` id of §5.1 with ≥ 1 test.
- **Depends on:** C-01
- **Files:** `docs/plan/v8/REPORT.md`, `apps/desktop/tests/e2e/E2E-REPORT.md`.
- **Steps:** 1 `cargo xtask ci` · 2 `cargo xtask trace` for all v8 cards; list ids with 0 tests · 3 every suite of the baseline compared · 4 §10 list completed.
- **Tests:** n/a. · **Break-it:** n/a. · **Real run:** n/a.
- **Verify:** as steps.
- **Done when:** report table per card (tested / assumed / open), suite counts, NOT VERIFIED commands.
- **Size:** S

#### C-03 · Owner sign-off
- **Task:** Present `REPORT.md`, `TASKS.md` and `QUESTIONS.md`; the owner signs off or opens NEW rows.
- **Req:** R14
- **Depends on:** C-02
- **Files:** `docs/plan/v8/REPORT.md`.
- **Steps:** 1 re-read `TASKS.md`; every row has a state · 2 say "complete" only if all are DONE.
- **Tests / Break-it / Real run / Verify:** n/a — sign-off.
- **Done when:** owner's written yes in `REPORT.md`.
- **Size:** S

---

## 8. Order, size, dependencies, risks, open decisions

### 8.1 Order and size

| # | group | cards (in run order) | size sum |
|---|---|---|---|
| 1 | P | P-01, P-02, P-03, P-04 | S S S M |
| 2 | K | K-01, K-02, K-03, K-05, K-06, K-04, K-07, K-08, K-09 | M M L L M L L XL XL |
| 3 | U · recording | U-01, U-02, U-03, U-04, U-05, U-06, U-07, U-08, U-09, U-10, U-11 | S M S M L M M S L M S |
| 4 | U · model | U-12, U-13, U-14, U-15, U-16, U-17, U-18, U-19, U-20 | M S M S M M S S L |
| 5 | U · look | U-21, U-22, U-23, U-24, U-25, U-26, U-27, U-28, U-29, U-30, U-31 | L S M S L M M L S S M |
| 6 | U · editor | U-32, U-33, U-34, U-35, U-36, U-37, U-38, U-39, U-40, U-41, U-42, U-43, U-44, U-45, U-46, U-47 | XL M XL M M L M M S M M L M S XL XL |
| 7 | I | I-01, I-02, I-03, I-04, I-05, I-06 | M M M S S S |
| 8 | C | C-01, C-02, C-03 | M S S |

69 cards. K runs in the order above (K-05 and K-06 before K-04 because they have no recording dependency).
Rough effort for one session working alone: about 75–95 working days, without U-37/U-45/U-46/U-47 (blocked).

### 8.2 Dependency graph

```mermaid
flowchart TD
    P01[P-01] --> P02[P-02] & P03[P-03]
    P02 --> P04[P-04]
    P03 --> K01[K-01 telemetry lib] & K03[K-03 model]
    P02 --> K05[K-05 decoder]
    P01 --> K06[K-06 beautify]
    K01 --> K02[K-02 telemetry service]
    K02 & K03 --> K04[K-04 raw capture]
    K03 & K06 --> K07[K-07 scene core]
    K04 & K05 & K07 --> K08[K-08 job + editor shell]
    K07 & K08 --> K09[K-09 export]
    K08 --> U01[U-01 entries] & U04[U-04 picker] & U11[U-11 permission]
    K02 --> U02[U-02 shape] & U03[U-03 mark zoom]
    U04 --> U05[U-05 HUD] --> U06[U-06 hide HUD] --> U07[U-07 warm start]
    U05 --> U08[U-08 audio toast] & U09[U-09 webcam preview]
    K04 --> U10[U-10 recovery]
    K03 --> U12[U-12 clips] & U13[U-13 zooms] & U15[U-15 speed]
    U12 & U13 --> U14[U-14 suggestions]
    K07 --> U16[U-16 annotations] & U21[U-21 cursor]
    K09 --> U17[U-17 audio] & U31[U-31 source audio]
    U12 --> U18[U-18 cues] & U19[U-19 undo]
    U19 --> U20[U-20 insert]
    U21 --> U22[U-22 idle] & U23[U-23 clicks] & U24[U-24 loop] & U25[U-25 zoom camera]
    U25 --> U26[U-26 follow] & U27[U-27 zoom blur] & U28[U-28 webcam]
    U28 --> U30[U-30 style presets]
    U25 --> U29[U-29 motion presets]
    U12 & U13 & U15 & U16 & U17 & U18 --> U32[U-32 timeline]
    U32 --> U33[U-33 clip ops] & U34[U-34 inspectors]
    U34 --> U35[U-35 selection] --> U36[U-36 shortcuts]
    D7{{D7}} --> U37[U-37 caption gen]
    U18 --> U38[U-38 caption styles]
    U19 --> U39[U-39 lifecycle] --> U40[U-40 recent] --> U43[U-43 home] --> U44[U-44 clips library]
    K09 --> U41[U-41 export dialog] --> U42[U-42 GIF]
    D12{{D12}} --> U45[U-45 import]
    D11{{D11}} --> U46[U-46 native] & U47[U-47 Wayland]
    U01 & U05 & U07 --> I01[I-01 sync]
    I01 & U14 & U33 & U34 & U41 --> I02[I-02 full flow]
    K09 & U38 --> I03[I-03 preview=export]
    U10 & U39 --> I04[I-04 recovery]
    U39 --> I05[I-05 round trip]
    U42 & I02 --> I06[I-06 GIF]
    I02 & I03 & I04 & I05 & I06 --> C01[C-01] --> C02[C-02] --> C03[C-03]
```

### 8.3 Risks

| # | risk | effect | response (no workaround without the owner, R10) |
|---|---|---|---|
| X1 | macOS 15+ may ignore `NSWindow.sharingType = .none` for some capture paths, so the HUD shows in FFmpeg avfoundation recordings | U-06 fails its frame check | U-06 STUCK with the frame grab; question offers: native SCK (D11) or keep the HUD visible |
| X2 | CPU skia scene too slow for 60 fps preview at 1080p on M1 | choppy preview | K-07 records timing; preview renders at panel size; if still > 16 ms, ask D4-b (wgpu) |
| X3 | FFmpeg CLI seeks are slow for scrubbing | laggy scrubbing | K-05 cache + keyframe-first then exact frame; record numbers; ask D5-b if needed |
| X4 | Telemetry vs video offset from FFmpeg start latency | I-01 fails | U-07 measures `startOffsetMs` from the first progress line; I-01 shows the numbers; ask if > 1 frame remains |
| X5 | The owner's uncommitted edits in `features/domain/capture/src/overlay/*` and `apps/desktop/src/e2e_fakes.rs` conflict with U-04/K-08 | merge conflicts later | work in the worktree (D14); before U-04, ask the owner whether those edits are committed; rebase only with the owner's yes |
| X6 | Opening the camera twice (preview + recording) fails on some OS | U-09 partial | decide by test; NEW row if it fails |
| X7 | Large binary fixtures bloat the repo | repo size | committed fixtures ≤ 2 MB total; big ones generated on demand (P-02) |
| X8 | Licence slip (copying `$RL` code or assets) | AGPL obligations / asset claims | R19; C-02 greps the new code for `$RL` identifiers and file headers; assets only with licence files |
| X9 | E2E fake FFmpeg cannot emulate the studio argv | E2E red for the wrong reason | K-04 extends `fixtures/fake-ffmpeg` with BEHAVIOUR.md rows first |
| X10 | Windows/Linux paths compile but are never run | hidden bugs | unit tests for argv and mapping tables; §10 lists the owner commands |

### 8.4 Open decisions (need the owner)

| # | blocks | question |
|---|---|---|
| D7 | U-37 | Caption engine and model download source (third-party binary + 150–490 MB models). |
| D11 | U-46, U-47 | New dependencies for native capture (ScreenCaptureKit, WGC) and the Wayland portal. |
| D12 | U-45 | Import `.recordly` projects at all? |

Every other decision is ASSUMED with its recommended option (§5.2) and listed in ADR 0024 (P-03).

---

## 9. Step 4 · Per card

### 9.1 Loop

1. Pick the first card in §8.1 order whose dependencies are DONE → IN PROGRESS.
2. Check the gap still exists. If it is gone → DONE "no change" with evidence.
3. Write tests from the spec and run them. They must fail → `logs/<card>-red.txt`.
4. Write the hypothesis, then make the smallest change.
5. Verify in order, saving each to `logs/`: unit → integration → real app run (+ app log) → e2e → edge cases → break-it.
6. If shared code changed (`libs/ffmpeg`, `libs/beautify`, `libs/hotkeys-model`, `features/domain/capture`, `features/domain/recording`, `crates/platform`), re-run its users' suites and compare with the baseline.
7. Record: `REPORT.md` (tested / assumed / open), ledger row, one commit (`feat(studio): … ` / `Refs: <card>`).
8. New gaps → NEW rows. Write the checkpoint. Back to 1.

After each card group, re-run Step 2 for the units that group touched and record old → new severity.

### 9.2 When a card fails

**STUCK** when any of these is true: 2 attempts used · same failure twice · failing count did not drop · attempt
undoes an earlier one · needs a forbidden move or workaround · cause is outside the card.

Then:

1. Commit the green part as PARTIAL, or save a patch and restore.
2. Add to `QUESTIONS.md`: card · quoted failure · causes ruled out · best guess · one question · options.
3. Mark dependent cards BLOCKED-BY this card (use §8.2).
4. Continue with the next card that does not depend on it and shares no files.

### 9.3 Stop the session and ask all questions at once when

No card is left · setup is broken (P-01/P-04 fail: build, permissions, displays) · one contradiction hits several
cards · an irreversible action is needed (R13: deleting user data, resetting permissions, real uploads, pushing).

Running out of context → write `HANDOFF.md`: status, card, attempt, last command + output, exact next step.

### 9.4 Gate notes

- `cargo xtask trace --card <id>` must print a non-zero checked count; 0 checked is not a pass (lesson from v7 R8).
- A real-run line is pasted as: `card · criterion · command · verbatim output · PASS | FAIL | NOT VERIFIED`.
- Flakes: a red the card cannot explain is run alone 10×; 10/10 green = flake, logged in `logs/flakes.md`; never retry-wrap or edit a test.

---

## 10. NOT VERIFIED (until an owner machine runs them)

| item | cards | owner command |
|---|---|---|
| Windows studio capture without cursor, telemetry, shapes, HUD exclusion | K-04, U-02, U-06, I-01 | on Windows: `cargo xtask e2e --suite studio_recording` then the I-01 recipe with `TOOLS` equivalents |
| Linux X11 studio capture, telemetry, XFixes shapes | K-04, U-02, I-01 | on X11: same as above |
| Linux Wayland portal | U-47 | after D11 |
| Native SCK / WGC backends | U-46 | after D11 |
| Caption generation | U-37 | after D7 |

---

## 11. Ledger (copied to `TASKS.md` by P-01)

Columns: id | title | req | depends on | files | state | attempts | last failure | reason | evidence | next.
States: NOT STARTED · IN PROGRESS · DONE · PARTIAL · STUCK · BLOCKED-BY x · NEW · DEFERRED/DROPPED (owner only).
Never delete or renumber rows. Every state change has a reason and evidence.

| id | title | req | depends on | files | state | attempts | last failure | reason | evidence | next |
|---|---|---|---|---|---|---|---|---|---|---|
| P-01 | Worktree, branch, baseline | setup | — | docs/plan/v8 | NOT STARTED | 0 | — | — | — | start |
| P-02 | Studio fixtures | setup | P-01 | fixtures/studio, MANIFEST | NOT STARTED | 0 | — | — | — | |
| P-03 | Scope labels, ADR 0024 | D1–D18 | P-01 | docs/adr, docs/flow, xtask/trace | NOT STARTED | 0 | — | — | — | |
| P-04 | Setup proof, tools, gap evidence | setup, §6 | P-01, P-02 | TOOLS, GAPS.md | NOT STARTED | 0 | — | — | — | |
| K-01 | cursor-telemetry lib | RL-REC-03/04 | P-02, P-03 | libs/cursor-telemetry | NOT STARTED | 0 | — | — | — | |
| K-02 | telemetry recorder service | RL-REC-03/04/14 | K-01 | features/domain/recording | NOT STARTED | 0 | — | — | — | |
| K-03 | studio-model: project, session, mapping | RL-AP-01, RL-TL-02 | P-02, P-03 | libs/studio-model | NOT STARTED | 0 | — | — | — | |
| K-04 | raw multi-track capture | RL-REC-02/04/05 | K-02, K-03 | libs/ffmpeg, recording-model, recording, fake-ffmpeg | NOT STARTED | 0 | — | — | — | |
| K-05 | frame decoder | RL-EX-01 | P-02 | libs/ffmpeg, features/domain/studio | NOT STARTED | 0 | — | — | — | |
| K-06 | beautify per-side padding + blur | RL-LK-01/02 | P-01 | libs/beautify | NOT STARTED | 0 | — | — | — | |
| K-07 | scene core | RL-EX-01, RL-LK-01..04 | K-03, K-06 | libs/studio-scene | NOT STARTED | 0 | — | — | — | |
| K-08 | studio job + editor shell | RL-REC-01, RL-AP-07/08 | K-04, K-05, K-07 | contracts, studio, apps/desktop | NOT STARTED | 0 | — | — | — | |
| K-09 | export pipeline | RL-EX-01/06/07/08 | K-07, K-08 | libs/ffmpeg, studio | NOT STARTED | 0 | — | — | — | |
| U-01 | studio entry points | RL-REC-01 | K-08 | menu-model, hotkeys-model | NOT STARTED | 0 | — | — | — | |
| U-02 | cursor shape per OS | RL-REC-03 | K-02 | platform, recording | NOT STARTED | 0 | — | — | — | |
| U-03 | mark-zoom hotkey | RL-REC-06 | K-02, K-08 | recording, studio | NOT STARTED | 0 | — | — | — | |
| U-04 | unified picker | RL-REC-08 | K-08 | capture overlay, capture-math | NOT STARTED | 0 | — | — | — | |
| U-05 | HUD pill | RL-REC-07 | U-04 | studio ui/hud | NOT STARTED | 0 | — | — | — | |
| U-06 | hide HUD from capture | RL-REC-09 | U-05 | platform windows, studio | NOT STARTED | 0 | — | — | — | |
| U-07 | warm start under countdown | RL-REC-11 | K-04, U-05, U-06 | recording, studio-model | NOT STARTED | 0 | — | — | — | |
| U-08 | missing audio toast | RL-REC-12 | K-04, U-05 | recording-model, studio | NOT STARTED | 0 | — | — | — | |
| U-09 | floating webcam preview | RL-REC-10 | K-05, U-05 | ffmpeg, studio | NOT STARTED | 0 | — | — | — | |
| U-10 | session persistence + recovery | RL-REC-13 | K-04, K-08 | recovery, studio, recording | NOT STARTED | 0 | — | — | — | |
| U-11 | Accessibility permission | RL-REC-15 | K-08 | permissions, studio | NOT STARTED | 0 | — | — | — | |
| U-12 | clip sequence ops | RL-TL-01/02 | K-03, D18 | studio-model | NOT STARTED | 0 | — | — | — | |
| U-13 | zoom regions | RL-TL-03 | K-03 | studio-model | NOT STARTED | 0 | — | — | — | |
| U-14 | auto-zoom suggestions | RL-TL-04 | K-01, U-12, U-13 | studio-model | NOT STARTED | 0 | — | — | — | |
| U-15 | speed regions | RL-TL-05 | K-03, D17 | studio-model | NOT STARTED | 0 | — | — | — | |
| U-16 | annotations | RL-TL-06 | K-03, K-07 | studio-model, studio-scene | NOT STARTED | 0 | — | — | — | |
| U-17 | audio regions | RL-TL-07, RL-EX-08 | K-03, K-09 | studio-model, ffmpeg, studio | NOT STARTED | 0 | — | — | — | |
| U-18 | caption cues | RL-TL-08 | K-03, U-12 | studio-model | NOT STARTED | 0 | — | — | — | |
| U-19 | undo/redo history | RL-TL-10 | K-03, U-12 | studio-model | NOT STARTED | 0 | — | — | — | |
| U-20 | insert other recordings | RL-TL-11 | U-12, U-19, K-09 | ffmpeg, telemetry, studio | NOT STARTED | 0 | — | — | — | |
| U-21 | rendered cursor | RL-LK-05 | K-01, K-07 | studio-motion, studio-scene | NOT STARTED | 0 | — | — | — | |
| U-22 | idle hide | RL-LK-06 | U-21 | studio-motion, studio-scene | NOT STARTED | 0 | — | — | — | |
| U-23 | click effects | RL-LK-07 | U-21 | studio-scene, studio-model | NOT STARTED | 0 | — | — | — | |
| U-24 | loop cursor | RL-LK-15 | U-21 | studio-motion | NOT STARTED | 0 | — | — | — | |
| U-25 | zoom camera transitions | RL-LK-08, RL-TL-03 | U-13, U-21, K-07 | studio-motion, studio-scene | NOT STARTED | 0 | — | — | — | |
| U-26 | follow camera + focus spaces | RL-LK-09 | U-25 | studio-motion, studio-scene | NOT STARTED | 0 | — | — | — | |
| U-27 | zoom motion blur | RL-LK-16 | U-25 | studio-scene | NOT STARTED | 0 | — | — | — | |
| U-28 | webcam bubble | RL-LK-11 | K-05, K-07, U-25 | studio-model, studio-scene, studio | NOT STARTED | 0 | — | — | — | |
| U-29 | motion presets | RL-LK-10 | U-21, U-25 | studio-model | NOT STARTED | 0 | — | — | — | |
| U-30 | style presets | RL-LK-12 | K-03, U-28 | studio-model, studio | NOT STARTED | 0 | — | — | — | |
| U-31 | per-clip source audio | RL-LK-14, RL-EX-08 | K-09, U-12 | studio-model, ffmpeg, studio | NOT STARTED | 0 | — | — | — | |
| U-32 | timeline widget | RL-TL-09, RL-AP-07 | K-08, U-12, U-13, U-15..U-18 | studio | NOT STARTED | 0 | — | — | — | |
| U-33 | clip operations UI | RL-TL-01/05/10 | U-19, U-32 | studio | NOT STARTED | 0 | — | — | — | |
| U-34 | inspectors, Add/Help menus, crop editor | RL-AP-07, RL-LK-01..04/10/12 | K-08, U-21..U-30, U-32 | studio ui | NOT STARTED | 0 | — | — | — | |
| U-35 | selection, delete, copy/paste, Tab | RL-TL-12/13 | U-32, U-34 | studio | NOT STARTED | 0 | — | — | — | |
| U-36 | configurable shortcuts | RL-AP-06 | U-33, U-35 | hotkeys-model, studio | NOT STARTED | 0 | — | — | — | |
| U-37 | caption generation | RL-LK-13 | D7, U-18, K-05 | per D7 | BLOCKED-BY D7 | 0 | — | owner decision | — | ask D7 |
| U-38 | caption styles + sidecars | RL-LK-13, RL-EX-05, RL-TL-08 | U-18, K-07, K-09 | studio-scene, studio-model, studio | NOT STARTED | 0 | — | — | — | |
| U-39 | project lifecycle | RL-AP-01/02/08 | K-03, K-08, U-19 | studio, apps/desktop | NOT STARTED | 0 | — | — | — | |
| U-40 | recent projects + thumbnails | RL-AP-03 | U-39 | recent / studio | NOT STARTED | 0 | — | — | — | |
| U-41 | export dialog | RL-EX-02/04/06 | K-09 | studio-model, studio | NOT STARTED | 0 | — | — | — | |
| U-42 | GIF export + optimize | RL-EX-03 | K-09, U-41 | ffmpeg, studio | NOT STARTED | 0 | — | — | — | |
| U-43 | Home dashboard | RL-AP-04 | U-39, U-40 | studio | NOT STARTED | 0 | — | — | — | |
| U-44 | clips library | RL-AP-05 | U-20, U-43 | studio | NOT STARTED | 0 | — | — | — | |
| U-45 | import .recordly | RL-AP-10 | D12, K-03 | studio-model | BLOCKED-BY D12 | 0 | — | owner decision | — | ask D12 |
| U-46 | native capture backends | RL-REC-16 | D11, K-04 | platform, recording | BLOCKED-BY D11 | 0 | — | owner decision | — | ask D11 |
| U-47 | Wayland portal capture | RL-REC-17 | D11, K-04 | platform | BLOCKED-BY D11 | 0 | — | owner decision | — | ask D11 |
| I-01 | telemetry ↔ video sync (real) | RL-REC-02/03/04 | U-01, U-05, U-07, K-04 | xtask, E2E-REPORT | NOT STARTED | 0 | — | — | — | |
| I-02 | record → edit → export → tasks | RL-REC-01, RL-TL-04, RL-EX-01/06 | I-01, U-14, U-33, U-34, U-41 | e2e studio_export | NOT STARTED | 0 | — | — | — | |
| I-03 | preview equals export | RL-EX-01 | K-09, U-16, U-21..U-28, U-38 | studio tests | NOT STARTED | 0 | — | — | — | |
| I-04 | crash recovery | RL-REC-13 | U-10, U-39 | e2e studio_recording | NOT STARTED | 0 | — | — | — | |
| I-05 | project round trip | RL-AP-01/02, RL-TL-10 | U-39, U-19, U-34 | e2e studio_editor | NOT STARTED | 0 | — | — | — | |
| I-06 | GIF export + upload | RL-EX-03/06 | U-42, I-02 | e2e studio_export | NOT STARTED | 0 | — | — | — | |
| C-01 | re-run gap check | §6 | I-01..I-06 | GAPS.md | NOT STARTED | 0 | — | — | — | |
| C-02 | gates, trace, report, NOT VERIFIED | D2 | C-01 | REPORT.md, E2E-REPORT | NOT STARTED | 0 | — | — | — | |
| C-03 | owner sign-off | R14 | C-02 | REPORT.md | NOT STARTED | 0 | — | — | — | |

### 11.1 Checkpoint 0

```text
total 69 = P 4 + F 0 + K 9 + U 47 + I 6 + C 3   (previous 0 + NEW 0 → no mismatch)
NOT STARTED 65 · BLOCKED 4 (U-37 by D7, U-45 by D12, U-46 and U-47 by D11) · DONE 0
open questions: D7, D11, D12 · ASSUMED: D1–D6, D8–D10, D13–D18
next card: P-01
```

---

## 12. Commands

```sh
# Setup (P-01)
git worktree add -b v8/studio $HOME/sharex-v8 b2975fc5
export CARGO_TARGET_DIR=$HOME/sharex-v8-target
cd $HOME/sharex-v8 && git status && git log -1
pgrep -fl sharex-desktop                                   # must list nothing before real runs

# Build
cargo build -p sharex-desktop                              # dev
cargo build --release -p sharex-desktop                    # $BIN = $CARGO_TARGET_DIR/release/sharex-desktop

# Tests
cargo test -p <crate>                                      # unit
cargo test -p <crate> --test '*'                           # integration
cargo xtask e2e --suite studio_recording | studio_editor | studio_export
cargo xtask e2e --suite recording_bar | recording_setup | video_tools | capture_overlay | app_lifecycle   # baseline set
cargo xtask fixtures                                       # fixture manifest
cargo xtask ci                                             # full gate
cargo xtask trace --card <id>                              # must print a non-zero checked count

# Real-run reads
ffprobe -v error -show_streams -show_format <file>
ffmpeg -v error -ss <t> -i <file> -frames:v 1 $LOG/<card>-run/t<t>.png
jq '.samples | map(select(.interactionType=="click")) | length' <video>.cursor.json
grep -E 'ERROR|WARN' $RR/p/Logs/ShareX-Log-*.txt
```
