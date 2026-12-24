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

