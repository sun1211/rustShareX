# v4 · 03 · Functional review: what the Rust app shows but does not do

Reviewed on `rust_migrate` @ `ce201558` (code read at `9bd6704c`; the three commits since change tests only), macOS,
2026-12-14. Reference: `$TS` = branch `main` @ `6f1119d1` (`packages/ui-dom/src`, `packages/core/src`,
`apps/desktop/src/main`) and the original flows in `docs/flow/`. Question: which functions, actions, clicks and settings
of the Electron app are missing in Rust, which controls are visible but do nothing, and which functions exist but are
broken.

This file adds to [01](01-remaining-work.md) and [02](02-e2e-and-layout-check-review.md); it does not repeat their
items (G-1 recording flags, G-2 launch intents, the layout, the E2E coverage).

## 0. Bottom line

1. **Many settings are saved but never used.** The settings window writes them, and nothing in production reads them back.
   The largest gap is the **Image** page: format, JPEG and PNG options, auto-JPEG, thumbnail, and what to do when the file
   exists. Every capture is saved with built-in defaults (§2 A-1). The E2E tests miss it because they set these values
   through the test-only command `tasks.configure_pipeline`, not through the settings file (§7).
2. **A workflow's own task settings reach only the capture step.** Its own image format, folder, destinations,
   after-upload tasks and effects are ignored; the default task settings are used (A-2). `$TS` passes the whole
   effective task settings to every image task.
3. **Eight tool option sets are lost or ignored.**
   - Lost at restart, because they are kept only in memory: OCR, indexer, video thumbnailer, background remover, Analyze
     image.
   - Ignored, because the tool runs on built-in defaults: the mouse highlighter and the screen color picker.
   - Cut off partway: the FFmpeg options window opens on defaults, and its Reset wipes the saved FFmpeg path (A-4, B-1).
4. **Eight visible buttons do nothing**, among them Application settings ▸ Edit quick task menu…, Install dev build and
   Print settings… (all three have a working command already), FFmpeg options ▸ Refresh and Browse…, and the recorder
   setup bar's Refresh (§3). No window lists any recording device or OCR language (B-7).
5. **User messages are thrown away.** Silent OCR failures, the "Strip metadata" result and the color picker's
   "Copied to clipboard" reach a callback that discards them (B-3).
6. **Missing interactions:** dragging a task or history item out to another app, dropping a file on the editor or the
   video player, toast placement, the drop-window settings, and history window size and position (§4).

Nothing in this file was run. Each finding is a code read with the file and line, plus the `$TS` line that does it.
The commands that would show each one failing are in §9 (NOT VERIFIED). **§8 is the step-by-step plan**: 21 cards in
eight phases (FR-00 … FR-70); each names the files, the red tests to write first and a break-it check.

## 1. Method

- Listed every backend call of every `$TS` window (`services.<feature>.<method>` in `packages/ui-dom/src`, 79 files),
  then found the Rust window and checked that its action reaches a production handler.
- Listed every action and event enum of the Rust UI (66 enums) and every `=> {}` arm: an action that maps to nothing is a
  dummy control.
- Listed every public function of the Rust UI, host and hub files that only tests call (23). A setter nobody calls in
  production means the window never receives that data.
- Took every settings path on the Task settings pages (`workflows/src/task/defs.rs`) and the Application pages
  (`settings/src/ui/pages.rs`). Searched each one in non-test code, both as its document name (`"ImageJPEGQuality"`) and as
  its field name (`image_jpeg_quality`). 28 paths have no reader; each was then checked by hand and against `$TS`.
- Checked the host traits whose default body refuses or does nothing (`Err(Unavailable)`, empty body): which ones the
  desktop overrides.
- Confirmed every command name the UI sends is registered (all are), and every menu, task menu and toast action has a
  handler (§6).

Severity: **S1** wrong result or settings lost · **S2** a visible function silently does nothing · **S3** smaller gap or
detail.

## 2. Settings that are saved but not applied

| Id | Sev | What the user sees | Evidence | `$TS` | What to do |
|---|---|---|---|---|---|
| A-1 | S1 | **Task settings ▸ Image has no effect.** Every capture uses PNG and the built-in quality. The same holds for the PNG bit depth and compression, auto-JPEG over a size, the thumbnail (width, height, name, check size), the file-exists action, "Use after capture tasks during file upload" and "Save text task as file" | The settings hook copies only the folder and the completion members: `apps/desktop/src/runtime_settings.rs:418` "the rest of the pipeline settings stay as composed". Nothing writes `image_format`, `jpeg_quality`, `png_*`, `auto_use_jpeg*`, `thumbnail_*`, `file_exist_action`, `use_after_capture_tasks_during_file_upload` or `text_task_save_as_file` (`features/domain/tasks/src/pipeline/settings.rs:15-83`). `"FileExistAction"`, `"ImageFormat"` and `"ImageThumbnail…"` appear in no production reader. The text plan reads `s.text_task_save_as_file` (`pipeline/register.rs:136`), which is always `false` | `ImagePipelineService` reads `payload.settings.imageSettings` per task | Map every `ImageSettings` and `AdvancedSettings` member of the pipeline in `screenshots` (or a `follow_document` twin), with a test that edits the **settings document**, not `tasks.configure_pipeline` |
| A-1b | S1 | **The built-in pipeline defaults differ from the schema defaults**, so a fresh install also behaves unlike `$TS`: text uploads are not saved as a file (schema `TextTaskSaveAsFile` true), "Use after capture tasks during file upload" is off (schema true), a taken file name is silently renamed (schema `FileExistAction` "Ask"), the thumbnail suffix is `_thumbnail` (schema `-thumbnail`) | `PipelineSettings::default` (`tasks/src/pipeline/settings.rs:85-125`) vs `libs/config/src/generated.rs:280,288,782,783` | `$TS` reads the schema-filled settings | Fixed by A-1: once the document is mapped, the schema defaults apply. The Ask window already exists (`AwaitKind::FileExists`, `pipeline/image_steps.rs:466-490`) |
| A-2 | S1 | **A workflow's own task settings are ignored after capture.** A hotkey workflow with "Override image settings", its own screenshots folder, destinations, after-upload tasks or effect presets behaves like the defaults | `ImageCaptured` carries only `after_capture`, `window_title` and `process_name` (`crates/contracts/src/events/capture.rs:8-19`). The pipeline has one global `PipelineSettings`; `follow_document` reads `DefaultTaskSettings` only (`pipeline/upload/document.rs:124-135`). The capture step itself is workflow-aware (`capture/src/commands/mod.rs:65`) | `capture-service.ts:426` `deps.run({ …, taskSettings: adjustedSettings(taskSettings, …) })`: the effective settings travel with the task | Carry the workflow index (or the effective task settings) on `ImageCaptured` / `tasks.start_*` and resolve the pipeline, upload and effects settings per task. This includes v4/01 G-1 (recordings) |
| A-3 | S2 | **Task settings ▸ Mouse highlighter has no effect.** The highlighter always draws with the built-in mode, colours, radius and fade. "Automatically activate when ShareX starts" never runs. "Automatically start mouse highlighter" during a recording does nothing | `PlatformMouse::options` returns `HighlighterOptions::default()` (`features/domain/tools-screen/src/real.rs:133-135`). `activate_on_startup` (`highlighter.rs:198`) has no caller. `ScreenRecordMouseHighlighter` is only read into the setup bar (`recording/src/settings.rs:176`, `ui/setup.rs:313`); no recorder code starts the highlighter | `index.ts:709-736` reads `toolsSettings.mouseHighlighterOptions`, refreshes on change, activates on start; `recording-service.ts:242` `highlighter.beginRecording()` | Read `ToolsSettings.MouseHighlighterOptions` from the settings view; call `activate_on_startup` after start-up; hold the highlighter on while a recording runs with the flag |
| A-4 | S2 | **Task settings ▸ Screen color picker** (Format, Ctrl format, info text, magnifier) has no effect | `PlatformPickerEnv::options` returns `ScreenPickerOptions::default()` (`tools-screen/src/real.rs:83-85`) | `index.ts:995` `options: screenPickerOptions` from the settings | Read `ToolsSettings.ScreenColorPickerOptions` |
| A-5 | S2 | **Image effects after capture:** "Show image effects window after capture" never opens the preset chooser; "Use random image effect" is ignored; a workflow's own presets are ignored | `EffectPresets::apply` always takes `SelectedImageEffectPreset` of `DefaultTaskSettings` (`apps/desktop/src/effects_host.rs:86-118`). The chooser view `show_effects_choice` exists but nothing calls it (`features/domain/tasks/src/ui/render.rs:772`); no step awaits it | `image-pipeline-service.ts:262-275` (dialog, random pick, edited list) | Add the await step and window, the random pick, and per-task presets (with A-2) |
| A-6 | S2 | **Toast placement** (Task settings ▸ Notifications ▸ Toast window placement) has no effect: the toast opens where macOS puts a new window | `toast_position` (`features/core/notifications/src/ui/logic.rs:74`) is called by tests only; `ToastWindow` has no `configure` and nothing sends `OuterPosition` for the toast (`notifications/src/ui/window.rs`) | `adapters/toast-notifier.ts:7,74` places it with `toastPosition(placement, workArea, size)` | Position the toast viewport from `ToastWindowPlacement` and the work area |
| A-7 | S2 | **Drag-and-drop upload window settings** (size, offset, alignment, opacity, hover opacity) have no effect: a 256×256 window at the OS position, opacity fixed at 128/255 (`$TS` idle default 100) | `DropWindow::default` hard-codes `idle: 128, hovering: 255` (`features/domain/tasks/src/ui/upload_shell.rs:357-370`); size fixed in `crates/shell/src/kinds.rs:99`; `drop_size/offset/alignment` have no reader | `main/drop-window.ts:1-8`, `core/features/pipeline/drop-window.ts`, `ui-dom/upload/drop-window.tsx:25` | Read the five `Drop*` members; place and size the viewport |
| A-8 | S2 | **"Silent run"** (Application settings ▸ General) is ignored: only the `-silent` flag hides the main window at start | Only `options.silent` is used (`apps/desktop/src/lib.rs:385, 551, 631`); `SilentRun` has no reader | `main/startup.ts:46` `shouldShowMainWindowAtStart({ silentRunSetting })` | Add the setting to the start decision (port the `$TS` cases of `shouldShowMainWindowAtStart`) |
| A-9 | S3 | **"Auto expand capture menu"** (tray) is ignored | `apply_settings` never sets `ctx.auto_expand_capture` (`libs/menu-model/src/settings.rs:185-215`); default `false` (`model.rs:470`) | `MenuContext.autoExpandCapture` filled from the setting | Set it from `TrayAutoExpandCaptureMenu` |
| A-10 | S3 | **"Text file extension"** is ignored (always `.txt`); **"Auto close after upload window"** is ignored | `p.file_name("txt", None)` (`tasks/src/pipeline/file_steps.rs:124`); no reader of `AutoCloseAfterUploadForm` | `upload-tasks-service.ts:130`; `upload-windows-service.ts:25` | Read both |
| A-11 | S3 | **Editor options "Zoom to fit on open" and "Show notifications"** are ignored | `editor_settings` reads five flags, not these two (`apps/desktop/src/editor_host.rs:252-258`) | `editor-canvas.tsx:215`, `editor-session-window.tsx:102` | Add both to `EditorSettings` |
| A-12 | S3 | **History and Image history do not reopen at their saved size and place** (`HistoryWindowState` / `ImageHistoryWindowState`, "Remember window state") | No reader in `features/domain/history`; fixed sizes in `kinds.rs:95-96` | `history-host.ts:111-141` restores and saves size, place and maximised | Restore and save the window state |

## 3. Controls that are visible but do nothing (dummies)

| Id | Sev | Control | Evidence | `$TS` | What to do |
|---|---|---|---|---|---|
| D-1 | S2 | Application settings ▸ General ▸ **Edit quick task menu…** (enabled) | `command_of` maps only five names and returns `None` for `edit-quick-task-menu` (`features/core/settings/src/ui/events.rs:102-111`); `absorb` ignores `Action::Run` (`ui/window.rs:169`). The command exists: `quick_tasks.open_editor` (`actions-toolbar/src/feature.rs:110`) | `application-settings.tsx:64` | Map it to `quick_tasks.open_editor` |
| D-2 | S2 | Application settings ▸ Print ▸ **Print settings…** (enabled) | same; the command `print.edit_settings` exists | `application-settings.tsx:66` | Map it to `print.edit_settings` |
| D-3 | S2 | Application settings ▸ General ▸ **Install dev build** (enabled) | same. The command exists: `update.check` takes `channel` "Overrides the setting ("Install dev build…" asks `Dev`)" (`features/domain/update/src/commands.rs:205-230`) | `settings-window-host.ts:58-62` `checkUpdates("Dev")` (Original `TaskHelpers.DownloadDevBuild`) | Map it to `update.check` `{ channel: "Dev", manual: true }` |
| D-4 | S2 | FFmpeg options ▸ **Refresh** (device list) | `OptionsEvent::Refresh \| OptionsEvent::Browse => {}` "answered by the host that owns them" (`features/domain/recording/src/ui/window.rs:397`); no host answers | `ffmpeg-options-window.tsx`: `mediaDevices.refresh` | Wire to the device catalog (with B-1) |
| D-5 | S2 | FFmpeg options ▸ **Browse…** (FFmpeg path) | same line; `OptionsState::picked_path` is called by tests only (`ffmpeg_options.rs:156`) | `videoTools.pick` | Open the file dialog, pass the path to `picked_path` |
| D-6 | S3 | Inspect window on macOS: **Always on top** switch and **Opacity** slider are enabled, but macOS always refuses | Controls drawn `enabled: true` (`tools-screen/src/ui/inspect_render.rs:106-133`); `set_top_most` and `set_opacity` return `Unsupported` (`crates/platform/src/native/macos/cursor.rs:58,76`) | `window-tools-windows.tsx:204-220` disables the switch and shows "not possible on macOS" / "not supported on this platform" | Disable both on macOS with the `$TS` notes |
| D-7 | S3 | Scrolling capture ▸ options ▸ **Auto upload** | `run_image_task` is empty (`apps/desktop/src/scrolling_host.rs:127-129`); `ScrollingService` calls it when `auto_upload` is on (`libs/stitching/src/service.rs:326-328`). The window's Upload button works through a separate path | Original `ScrollingCaptureForm` auto upload | Make `run_image_task` do what the window's Upload does |
| D-8 | S2 | Recorder setup bar (S-REC-02) ▸ devices ▸ **Refresh** | The click only sets `state.refresh_requested = true` (`recording/src/ui/setup.rs:500`); nothing reads the flag (no other non-test reader of `refresh_requested`) | `recorder-setup.tsx:73` `mediaDevices.refresh` | With B-7 |

Checked and **not** dummies: Task settings ▸ "Destinations…" (disabled and marked pending P5-15, as in `$TS`
`task-pages.ts:102`; see §5); the print pager arrows (disabled on purpose, one page).

## 4. Broken or incomplete functions

| Id | Sev | Problem | Evidence | `$TS` | What to do |
|---|---|---|---|---|---|
| B-1 | S1 | **FFmpeg options window (S-REC-03) shows defaults, not the saved options, and Reset wipes the saved FFmpeg path and sources.** The device status stays "Looking…" forever, the source lists stay empty, and the codec list is never narrowed to this FFmpeg's encoders | The window is built with `OptionsState::new(Default::default(), …)` (`recording/src/ui/window.rs:363`) and never loads `CaptureSettings.FFmpegOptions`. `set_catalog` and `set_encoders` (`ffmpeg_options.rs:120,131`) have no production caller. `reset` keeps `cli_path` and the sources **from the in-memory defaults** and writes the whole object (`ffmpeg_options.rs:197-210` → `settings.set DefaultTaskSettings.CaptureSettings.FFmpegOptions`, `window.rs:234-239`) | `ffmpeg-options-window.tsx`: `mediaDevices.catalog`, `encoders`, `refresh` | Load the stored options on open, feed catalog and encoders from the recorder's device lister. Test: a saved custom path survives Reset |
| B-2 | S1 | **Tool options are lost at restart** (kept in memory only): OCR window options (language, scale, single line, auto copy, service links), indexer options, video thumbnailer options, background remover options, Analyze image options (provider, model, prompt, auto region and auto analyze; the API keys do persist in the secure store) | `MemoryOptions(Mutex::new(OcrOptions::default()))` (`tools-data/src/ocr/real.rs:369`); `IndexerSettings::default()` in memory (`tools-data/src/indexer/service.rs:59,72-74`); `VideoThumbnailOptions` "live for the session" (`apps/desktop/src/video_host.rs:386,490-493`); `MemoryRemoverStore` and `MemoryAiOptions` (`tools-image/src/real.rs:253,332`). The indexer also never reads `ToolsSettings.IndexerSettings`, so the `IndexFolder` job and folder-path clipboard uploads use defaults | `index.ts:836-839` (OCR → `CaptureSettings.OCROptions`), `indexer-service.ts:37,58-59`, `service-map.ts:799-800`, `index.ts:761-765` (`aiOptions`), `index.ts:803-806` (`backgroundRemoverOptions`) | One settings-backed store per tool reading and writing its `DefaultTaskSettings` member; a restart test for each |
| B-3 | S2 | **User messages are thrown away.** The lost messages: a silent OCR failure; "not a picture" for an OCR file job; "Metadata removed." / "There was no metadata to remove." (Strip metadata job); an indexer failure; the screen color picker's "Copied to clipboard: …". The user sees nothing | Three sinks are `\|_\| {}`: `apps/desktop/src/compose.rs:303-304` ("no toast yet (R9-01 handoff)"), `:312-313` ("R9-04 handoff"), `:385`. Callers: `ocr/host.rs:49,63`, `data_tools/host.rs:97,109`, `screen_picker.rs:312` | `index.ts:997` `notify: notifications.showTip(text, …)` | Route the three sinks to the toast / tip |
| B-4 | S2 | **Auto capture and scrolling capture ignore the screenshot folder and naming.** Shots are written to a fixed `~/Documents/ShareX/Screenshots` as `AutoCapture-<ms>.png` / `ScrollingCapture-<s>.png`. That ignores a custom personal folder, the screenshots folder setting, the sub-folder pattern and the name pattern. Auto capture shots start a **file** task (`tasks.start_file`), so the image after-capture tasks (annotate, effects, pin, …) do not run on them | `apps/desktop/src/lib.rs:489-505`; `auto_capture_host.rs:71-80`; `scrolling_host.rs:244-253` (`std::fs`, outside the platform traits: convention §0) | `auto-capture-service.ts:24` uses `capture.capture(...)`: the normal image pipeline | Send auto capture shots through `tasks.start_image` with the job's settings; scrolling results the same; use the pipeline's folder and name |
| B-5 | S3 | **Debug log ▸ Open log file** opens the Logs folder, not the file | `apps/desktop/src/app_host.rs:154-157` | `index.ts:1212` `openLogFile` opens `services.logFile` | Open today's log file |
| B-7 | S1 | **No device and no OCR-language list anywhere.** The recorder setup bar's microphone, system-audio and camera lists, the FFmpeg options sources, and Task settings ▸ Screen recorder (microphone, system audio, camera) and ▸ OCR (language) combos are always empty ("No devices"), so a device can't be chosen | Setup bar built with `catalog: None` (`recording/src/ui/window.rs:269,283`); FFmpeg options never gets `set_catalog` (B-1); task settings window built with `Box::new(\|_\| Vec::new())` as its list source (`apps/desktop/src/app.rs:498`). `ListedMediaDevices` / `ProcessListingSource` (`recording/src/devices.rs:79,168`) exist but have no production user | `task-settings.tsx:36-46` (`mediaDevices.catalog`, `ocr.languages`), `recorder-setup.tsx:51` | One device catalog owned by the recording feature, fed to the three windows; OCR languages from `OcrIo::languages` (`tools-data/src/ocr/io.rs:17`) |
| B-6 | S3 | **Two settings-reading frame hooks serialise the whole application document on every frame.** This costs CPU on every repaint (animations, recording bar, toasts) | `effects_host.rs:122-135` and `editor_host.rs:238-259` both call `serde_json::to_value(&docs.application)` per frame. Cost not measured | `$TS` reads on the `changed` event | Re-read only when the settings revision changes |

## 5. Functions missing compared with `$TS`

| Id | Sev | Missing | Evidence | `$TS` / flow | What to do |
|---|---|---|---|---|---|
| M-1 | S2 | **Drag out** a task thumbnail (main window) or history items (list and grid) to another app as a file drop | No drag-out code: the only `StartDrag` in Rust moves the pin and toolbar windows (`pin/src/ui/window.rs:202`, `actions-toolbar/src/ui/window.rs:197`) | `main-window.tsx:165` `tasks.startDrag`; `use-history-actions.tsx:167` `history.startDrag`; flow 17 FS-17-09, flow 19 §2 | Needs a platform drag-source trait (NSDraggingSource on macOS); new card |
| M-2 | S3 | **Drop a file on the image editor** (opens or inserts it) and **on the video player** (plays it) | No `dropped_files` handling in `features/domain/editor` or `tools-video/src/ui/player.rs` (the other `$TS` drop targets exist: main window, drop window, actions toolbar, hash, metadata, effects, image tools, remote storage) | `editor-session-window.tsx:379-384`, `video-player-window.tsx` `onDrop` | Read `raw.dropped_files` in both windows |
| M-3 | S3 | Image effects **chooser after capture** (see A-5) | — | `ImageEffectsChoiceWindow` (`dialog-window.tsx:57`) | With A-5 |

## 6. Missing compared with the original only (`$TS` also lacks them; label, do not silently drop)

| Id | Item | `$TS` | Rust |
|---|---|---|---|
| O-1 | Task settings ▸ **Destinations…** per task (original `TaskSettingsForm` destination menus) | disabled, `pending: "P5-15"` (`task-pages.ts:102,119`) | the same, disabled (`workflows/src/task/pages.rs:32`) |
| O-2 | Main window task menu: **Upload, Download, Resize image, Delete remote, Shorten URL, Share URL, Google Lens, Bing visual search, Show QR code, OCR** | listed disabled (`PENDING_ACTIONS`) | the same 10, disabled (`main-window/src/task_menu.rs:19-30`). Rust already has the QR tool, OCR, the shortener and the upload: enabling these is cheap |
| O-3 | "Disable notifications on fullscreen" | completion passes `fullscreenActive: () => false` (`pipeline.ts:196`) | the same `"fullscreenActive": false` (`tasks/src/pipeline/complete.rs:273`). The hotkeys do check fullscreen in both |
| O-4 | "Show recent tasks in main window on startup", editor "Remember window state" | setting only, no reader | the same |

## 7. Why the tests did not catch §2 and §4

- **Test-only route.** The capture-format E2E tests (`pipeline_capture_flags.rs:262-266`, `editor_window.rs:79-83`) set
  `imageFormat` with `configure_pipeline`. That sends the test-only command `tasks.configure_pipeline`
  (`crates/e2e-client/src/pipeline.rs:124-133`), which writes straight into the pipeline. The production path (the
  settings document → `runtime_settings::screenshots`) is never tested. Same pattern as G-1 in v4/01.
- **No restart tests** for the tool windows' options, so memory-only stores pass.
- **No check that a settings page has a reader.** The scan in §1 found 28 unread paths in a few minutes.

Rules to adopt (each a red check first):

1. A settings E2E test changes the value with `settings.set` on the document, as the settings window does, then checks
   the effect. `tasks.configure_pipeline` stays for unit-level setup only.
2. Every tool with options gets one "set, restart the app, read back" case.
3. Add an `xtask` check that fails when a path shown on a settings page has no non-test reader (the §1 scan as a gate,
   with an allow-list for the deliberate O-items).

## 8. Implementation plan

Every finding in §2–§5 is covered by one card below (FR-xx). The §6 items need an owner decision (§8.9).

### 8.0 How each card is run

1. **TEST** writes the card's red tests from the spec (the flow doc and the `$TS` test of the same behaviour, ported
   with their ids as `/// Covers:`). It runs them on the current tree and shows them failing, with the real output.
2. **IMPL** makes them pass without editing any test or expected value. Write the step comments in the same edit
   (§7.1); the renderer gets no `if`/`match` (§8 rule 5).
3. **VERIFY** runs the card's break-it step and sees the named test turn red, then restores the code. Then it runs the
   suite, `cargo xtask ci` and `cargo xtask trace --card FR-xx`, updates `apps/desktop/tests/e2e/E2E-REPORT.md`, and
   reports the §9 hand trial as PASS / FAIL / NOT VERIFIED.
4. Use one TEST, one IMPL and one VERIFY agent per phase, reused across the phase's cards (owner rule).
   FR-20…FR-23 all edit `features/domain/tasks/src/pipeline`, so they run one after another.
5. **Settings tests change the value the way the settings window does**, with `settings.set` on the application
   document (FR-00). `tasks.configure_pipeline` is for unit setup only (§7). A tool-options test restarts the app.
6. An existing test that turns red because a schema default now applies (A-1b) is checked against the spec and
   reported. It is not edited to pass.
7. One commit per card: `fix(<feature>): …` or `feat(<feature>): …`, with a `Refs: FR-xx` line and no AI trailer.

### 8.1 Overview

| Phase | Cards | Fixes | Size | Needs |
|---|---|---|---|---|
| P0 Groundwork | FR-00, FR-01 | B-6, test plumbing | S | — |
| P1 Dummy buttons | FR-10, FR-11 | D-1, D-2, D-3, D-6 | S | FR-00 |
| P2 The pipeline follows the settings | FR-20 → FR-21 → FR-22, FR-23 | A-1, A-1b, A-10 (extension), A-2, A-5, M-3, B-4, D-7, v4/01 G-1 | L | FR-00 |
| P3 Recording devices and FFmpeg | FR-30 → FR-31 | B-7, D-8, D-4, D-5, B-1 | M | FR-00 |
| P4 Tool options | FR-40, FR-41, FR-42 | B-2, A-3, A-4 | M | FR-00 (restart), FR-01 |
| P5 Messages and windows | FR-50 … FR-54 | B-3, A-6, A-7, A-12, A-8, A-9, A-10 (auto close), A-11, B-5 | M | FR-01 |
| P6 New interactions | FR-60, FR-61 | M-2, M-1 | M / L (ADR) | owner OK for FR-61 |
| P7 Gate | FR-70 | §7 rule 3 | S | after P2 |

Lanes after P0 and P1: **A** = P2 (one IMPL agent, serial), **B** = P3, **C** = P4 then P5. They touch different
files; `compose.rs` and `lib.rs` are shared, so merge one card at a time. P6 and P7 come last.

### 8.2 P0 · Groundwork

**FR-00 · Test plumbing** (S)

1. New `crates/e2e-client/src/settings.rs` with `set(client, path, value)`. It sends `settings.set` with
   `{ "section": "application", "path": …, "value": … }`, the exact params the windows send
   (`features/domain/recording/src/ui/window.rs:234-239`). Move the hand-written copies onto it (`parity.rs:60,70`,
   `main_window.rs:141`, `destinations.rs:35`, `service_hosts.rs:70` in `crates/e2e-client/src`).
2. `restart(session)`: quit the app and start it again on the same personal folder. Lift the second-launch code that
   `apps/desktop/tests/e2e/app_lifecycle.rs` and `history_window.rs` already use into `e2e-client`.
3. `docs/testing.md`: add rule §8.0 point 5.

Done when the moved tests pass unchanged.

**FR-01 · Settings revision; no per-frame serialising** (S, fixes B-6)

1. `features/core/settings/src/state.rs:73` `SettingsDocs`: add `revision: u64`, raised on every load and every applied
   write of the application document.
2. The hooks that serialise the whole document each frame remember the last revision they read and return early when it
   has not changed: `apps/desktop/src/effects_host.rs:42,133`, `editor_host.rs:245,272`, `app_host.rs:131`.
   Every new settings-reading hook in this plan (FR-41, FR-52, FR-53) uses the same check.

- Red tests (unit): two good `settings.set` raise the revision by 2; a rejected write leaves it alone. The effects hook
  called twice at one revision calls `load` once.
- Break-it: drop the raise → the effects-preset E2E (change the preset in settings, then capture; add it if
  `cov_d_image_effects.rs` has none) goes red.

### 8.3 P1 · Dummy buttons

**FR-10 · Application settings buttons** (S, fixes D-1, D-2, D-3)

1. `features/core/settings/src/ui/events.rs:102-111` `command_of`: add three arms.
   - `"edit-quick-task-menu"` → `("quick_tasks.open_editor", json!({}))` (`actions-toolbar/src/feature.rs:110`)
   - `"print-settings"` → `("print.edit_settings", json!({}))` (`print/src/feature.rs:27`)
   - `"install-dev-build"` → `("update.check", json!({ "channel": "Dev", "manual": true }))`
     (`update/src/commands.rs:201-236`)
2. Check that each command's param struct accepts `{}`: some reject null, as the `NoParams` note in
   `recording/src/ui/window.rs` says.

- Red tests (E2E `settings_application.rs`): click each button by its accessible name. The quick task menu editor
  opens; the print settings window opens; the update check asks the `Dev` feed (fake updater feed, like the
  `update.check` tests).
- Break-it: remove one arm → its test goes red.

**FR-11 · Inspect window on macOS** (S, fixes D-6)

1. The tools-screen host passes `top_most_supported` and `opacity_supported` into the inspect draw state. They come
   from the platform's answer (an `Unsupported` result, `crates/platform/src/native/macos/cursor.rs:58,76`), not from
   a `cfg!` in the renderer.
2. `features/domain/tools-screen/src/ui/inspect_render.rs:106-133`: draw the two controls disabled with the `$TS` hint
   texts (`window-tools-windows.tsx:204-220`); add the strings to the feature's `en.ftl`.

- Red tests: E2E `tools_screen_windows.rs` on macOS: the switch and the slider are disabled and the hint is in the
  accessibility tree. Unit: with support on, both are enabled.

### 8.4 P2 · The pipeline follows the settings

**FR-20 · Image and advanced task settings reach the pipeline** (M, fixes A-1, A-1b, the extension part of A-10)

1. `features/domain/tasks/src/pipeline/settings.rs` `PipelineSettings`: add `text_file_extension: String` (default
   `"txt"`). `pipeline/file_steps.rs:124` uses it in place of the literal `"txt"`.
2. New `follow_task_file_settings(pipe, previous, config)` next to `follow_name_patterns`
   (`pipeline/upload/document.rs:239`), with the same rule: a member is set at the first reading and whenever the
   document member changes. That keeps a unit test's `tasks.configure_pipeline` in force until the document edits the
   member. Take the member names and enum spellings from `libs/config/src/generated.rs`; don't type them by hand.
   - `DefaultTaskSettings.ImageSettings`: `ImageFormat`, `ImagePNGBitDepth`, `ImagePNGCompressionLevel`,
     `ImageJPEGQuality`, `ImageAutoUseJPEG`, `ImageAutoUseJPEGSize`, `ImageAutoJPEGQuality`, the thumbnail width and
     height, `ThumbnailName`, `ThumbnailCheckSize`, `FileExistAction`.
   - `PNGStripColorSpaceInformation` (`generated.rs:157`): find its object first.
   - `DefaultTaskSettings.AdvancedSettings`: `UseAfterCaptureTasksDuringFileUpload`, `TextTaskSaveAsFile`,
     `TextFileExtension` (`generated.rs:782-789`).
3. Call it from `follow_document` (`upload/document.rs:285`), so the existing runtime-settings hook carries it. An
   edit under `DefaultTaskSettings` already wakes the screenshots subsystem (`apps/desktop/src/runtime_settings.rs:122-129`).
4. Fix the comment at `runtime_settings.rs:418`; it is no longer true.

Red tests (E2E `pipeline_capture_flags.rs`, values set through FR-00):

- `the_image_format_set_in_task_settings_encodes_the_capture`: JPEG, GIF and BMP, each checked by extension and magic
  bytes. This is the existing format test with the settings route.
- `file_exists_overwrite_keeps_one_file`: a fixed name pattern and two captures.
- `a_fresh_install_asks_when_the_name_is_taken`: covers A-1b. Nothing is edited; the schema default `Ask` opens the
  file-exists window (`AwaitKind::FileExists`).
- `the_thumbnail_width_set_in_task_settings_writes_a_thumbnail`: expects `<name>-thumbnail.<ext>`.
- `a_text_task_is_saved_with_the_text_file_extension`: `TextFileExtension` `md` gives a `.md` file.
- Unit: a table test of `follow_task_file_settings` over every member, covering the first reading, an unchanged member
  keeping a configured value, and a changed member winning.

Break-it: remove the call in `follow_document` → the five E2E tests go red.

**FR-21 · A workflow's own task settings apply to its task** (L, fixes A-2 and v4/01 G-1; write a short ADR first)

The capture command already holds the run's effective task settings (`RunParams.settings`,
`features/domain/capture/src/commands/mod.rs:25-28`, built by `effective`). They have to travel with the task.

1. `crates/contracts/src/events/capture.rs:8-19`: add `task_settings: Option<serde_json::Value>` to `ImageCaptured`
   and `FileCaptured`. It holds the run's own effective settings; `None` means the defaults.
2. `capture.done` (`capture/src/commands/mod.rs:292`) fills it from the pending run.
3. `features/domain/tasks/src/lib.rs:145-170`: call `pipe.put_task_settings(e.task, …)` next to `put_flags`.
4. Add one pure function, `overlay_task_settings(&PipelineSettings, &Value) -> PipelineSettings`, in
   `pipeline/settings.rs`. A section whose `UseDefault…Settings` is true keeps the defaults; a false one takes the
   task's members. Reuse the FR-20 readers on the task's JSON.
5. Add `Pipeline::settings_for(task)`. Each step that reads task-dependent members calls it in place of
   `p.settings()`: grep `p.settings()` in `pipeline/*.rs` and decide per call. The upload step applies the same overlay
   to destinations and after-upload tasks (`upload/document.rs` `read`).
6. G-1: the recorder hands its run's settings to `tasks.start_file` the same way.

Red tests:

- E2E `settings_workflows.rs` / `capture_hotkey.rs`: `a_workflow_with_its_own_image_format_saves_in_that_format`.
  Workflow 2 has `UseDefaultImageSettings` false and JPEG, the defaults are PNG. Workflow 2 gives `.jpg`, the default
  workflow `.png`.
- E2E: `a_workflow_with_its_own_after_upload_tasks_runs_them`.
- E2E: `a_recording_without_the_after_capture_window_follows_its_workflow_flags` (G-1).
- Unit: a table test of `overlay_task_settings`.

Break-it: drop `put_task_settings` → the workflow tests go red.

**FR-22 · Image effects after capture** (M, fixes A-5, M-3; needs FR-21)

1. `apps/desktop/src/effects_host.rs:80-138`: `EffectPresets::apply` takes the task's settings (FR-21). It reads the
   selected preset, "Use random image effect" and "Show image effects window after capture" from the task's image
   settings (names in `generated.rs`).
2. The random pick goes through an injectable random source, so a test can fix it (`$TS`
   `image-pipeline-service.ts:262-275`).
3. The chooser: a new await step `AwaitKind::EffectsChoice`, built like `ask_after_capture`
   (`pipeline/interactive_steps.rs:270`). The window uses the existing `show_effects_choice`
   (`tasks/src/ui/render.rs:772`). Copy what Cancel does from `$TS`.

- Red tests (E2E `cov_d_image_effects.rs`): `the_effects_chooser_opens_after_capture_and_applies_the_picked_preset`,
  `use_random_image_effect_applies_one_of_the_presets` (fixed seed). Port the `$TS` image-pipeline cases for both
  flags.

**FR-23 · Auto capture and scrolling capture go through the capture pipeline** (M, fixes B-4, D-7)

1. `apps/desktop/src/auto_capture_host.rs:43-85`: stop encoding a PNG, writing it with `std::fs` and posting
   `tasks.start_file`. Post `capture.fullscreen` or `capture.custom_region` instead, with `settings` = the job's task
   settings plus its `AfterCaptureJob` and `CaptureSettings.CaptureCustomRegion`, as `$TS`
   `auto-capture-service.ts:90-91` does. Check that `capture.custom_region` reads the region from `settings`; if not,
   adding that is part of this card.
2. Remove the fixed `documents()/ShareX/Screenshots` folders (`apps/desktop/src/lib.rs:483-505`).
3. Scrolling (`apps/desktop/src/scrolling_host.rs`): the result is handed to the image pipeline as one image task, the
   way the capture feature does it (blob → `ImageCaptured`). This covers `run_image_task` (`:127-129`, D-7) and the
   save at `:244-253`. `copy_image` (`:131`) goes through the clipboard trait.

- Red tests: E2E `auto_capture.rs` `auto_capture_shots_follow_the_screenshots_folder_and_name_pattern` (custom personal
  folder, sub-folder pattern, name pattern) and `auto_capture_runs_the_after_capture_tasks` (Copy → clipboard has the
  image).
- Red test: E2E `scrolling.rs` `auto_upload_uploads_the_result` (the fake uploader records one upload).

### 8.5 P3 · Recording devices and FFmpeg

**FR-30 · One device catalog for every window** (M, fixes B-7, D-8, the Refresh part of D-4)

1. Composition (`apps/desktop/src/compose.rs`): build `ListedMediaDevices` over `ProcessListingSource`
   (`features/domain/recording/src/devices.rs:79,168`). The FFmpeg path comes from `FFmpegOptions` (CLI path), or the
   bundled one.
2. Recording feature: add a `recording.devices { fresh: bool }` command, run as a job because listing spawns FFmpeg.
   It puts the catalog into `RecordingState`. Add `recording.encoders` over `encoders()` (`recording/src/commands.rs:234`).
3. Setup bar: `SetupState::new(…, rec.catalog.clone(), …)` at `recording/src/ui/window.rs:269,283`.
   `refresh_requested` (`setup.rs:500`) sends `recording.devices { fresh: true }`.
4. FFmpeg options: `set_catalog` and `set_encoders` (`ffmpeg_options.rs:120,131`) from the state; Refresh → the same
   command.
5. Task settings (`apps/desktop/src/app.rs:498`): the list source answers `microphones`, `system-audio` and `cameras`
   from `RecordingState`, and `ocr-languages` from a view slice the OCR host fills from `OcrIo::languages`
   (`tools-data/src/ocr/io.rs:17`). No platform call per frame.

- Red tests (integration, fake `DeviceListingSource` with two microphones): the setup bar lists them; Refresh asks the
  source again; the task settings microphone combo shows "Default microphone" plus the two; the OCR combo lists the
  installed languages. Port the `$TS` `recorder-setup` and `task-settings` list-source cases.
- E2E `recording_setup.rs`: the lists are not empty on a Mac with a microphone (hand trial if the E2E Mac has none).

**FR-31 · FFmpeg options window loads and keeps the saved options** (M, fixes B-1, D-5; needs FR-30)

1. When the window opens (the frame where `seen_opens` changes), read
   `DefaultTaskSettings.CaptureSettings.FFmpegOptions` from `SettingsDocs` into `OptionsState::new(stored, os)`.
2. `reset()` (`ffmpeg_options.rs:197-210`): keep the CLI path and the sources of the **loaded** options. Check the
   exact kept members against the `$TS` reset in `ffmpeg-options-window.tsx`.
3. Browse…: a host command opens `Dialogs::open_files` (`crates/platform/src/dialogs.rs:24`) off the UI thread; the
   answer goes to `picked_path` (`ffmpeg_options.rs:156`).

- Red tests (E2E `recording_setup.rs`, or wherever S-REC-03 is covered): `the_ffmpeg_options_window_shows_the_saved_cli_path`,
  `reset_keeps_the_saved_cli_path_and_sources` (read `ApplicationConfig.json` after Reset), and
  `browse_sets_the_picked_path` (fake dialog). Port the `$TS` ffmpeg-options cases.

### 8.6 P4 · Tool options

**FR-40 · Tool options survive a restart** (M, fixes B-2)

1. A generic `DocBackedOptions<T: Serialize + DeserializeOwned>` at one document path, following
   `apps/desktop/src/window_tool_settings.rs`: a cached copy, a frame hook that loads it (FR-01 revision), and every
   edit sent back as `settings.set`. It replaces the five memory stores:

| Tool | Memory store today | Saved at (`$TS`; check the path in `generated.rs`) |
|---|---|---|
| OCR | `MemoryOptions`, `tools-data/src/ocr/real.rs:369` | `CaptureSettings.OCROptions` (`index.ts:836-839`) |
| Indexer | `IndexerSettings::default()`, `tools-data/src/indexer/service.rs:59` | `ToolsSettings.IndexerSettings` (`indexer-service.ts:37,58`); also read by the `IndexFolder` job and folder clipboard uploads |
| Video thumbnailer | `apps/desktop/src/video_host.rs:386,490-493` | `service-map.ts:799` |
| Background remover | `MemoryRemoverStore`, `tools-image/src/real.rs:253` | `index.ts:803-806` |
| Analyze image | `MemoryAiOptions`, `tools-image/src/real.rs:332`; the keys stay in `SecureStore` | `index.ts:761-765` |

- Red tests: one E2E per tool with FR-00 `restart`: set a non-default option in the window, restart, reopen, see it.
  For the indexer, also `the_index_folder_job_uses_the_saved_indexer_options`. For Analyze image, the test also checks
  that no API key is in `ApplicationConfig.json` (core rule 3).

**FR-41 · Screen tools read their options** (S, fixes A-4 and the options part of A-3)

1. `features/domain/tools-screen/src/real.rs:83-85` (`PlatformPickerEnv::options`) and `:133-135`
   (`PlatformMouse::options`) read `ToolsSettings.ScreenColorPickerOptions` and `ToolsSettings.MouseHighlighterOptions`
   from a cached copy, loaded the FR-40 way.

- Red tests (E2E `tools_screen_windows.rs`): `the_color_picker_copies_in_the_saved_format`;
  `the_highlighter_uses_the_saved_radius_and_colour` (read the running highlighter's state, not pixels).

**FR-42 · Mouse highlighter at start-up and during recordings** (S, fixes the rest of A-3)

1. After start-up, call `activate_on_startup` (`tools-screen/.../highlighter.rs:198`) when the option is set.
2. When `ScreenRecordMouseHighlighter` is on, starting a recording turns the highlighter on and stopping restores the
   earlier state (`$TS` `recording-service.ts:242`). Do it through a command, not a direct call into another feature.

- Red tests (E2E): `the_highlighter_starts_with_the_app_when_activate_on_startup_is_set` (restart) and
  `a_recording_with_the_highlighter_flag_turns_it_on_and_off`. Without the Input Monitoring grant they skip with a
  message (as in v4/01 CI-3).

### 8.7 P5 · Messages and windows

**FR-50 · Tool messages reach the user** (S, fixes B-3)

1. `apps/desktop/src/compose.rs:303-304, 312-313, 385`: replace the three `|_| {}` sinks with one shared tip queue. A
   frame hook drains it into `notifications.show_tip` (`TipParams { text, settings, … }`,
   `features/core/notifications/src/commands.rs:211-243`), with the notification settings of the default task settings.
2. Remove the "no toast yet (R9-01 / R9-04 handoff)" comments.

- Red tests (E2E `shell_toast.rs`): `a_silent_ocr_failure_shows_a_tip`, `the_strip_metadata_job_reports_its_result`,
  `the_screen_color_picker_reports_the_copied_value`. Each checks the toast's accessible text.

**FR-51 · Toast placement** (S, fixes A-6)

1. `ToastWindow` (`features/core/notifications/src/ui/window.rs`): when a new toast shows, compute
   `toast_position(toast.placement, work_area, size)` (`ui/logic.rs:74`; the placement is already in the state,
   `state.rs:40`) and send `ViewportCommand::OuterPosition`, as `pin/src/ui/window.rs:167` does.
2. The work area comes from `Displays::list` (`work_area`, `crates/platform/src/displays.rs:19`) through the view,
   converted with `scale_factor`. Use the same display `$TS` uses (`toast-notifier.ts:74`).

- Red tests (E2E `shell_toast.rs`): for each of the nine placements, the toast's outer position equals
  `toast_position(…)` (window bounds from the control protocol).

**FR-52 · Drop window settings** (S, fixes A-7)

1. Port `$TS` `core/features/pipeline/drop-window.ts` as one pure function: size, offset and alignment → the window's
   bounds. Port its unit cases too.
2. `DropWindow` (`features/domain/tasks/src/ui/upload_shell.rs:357-370`) reads `DropSize`, `DropOffset`,
   `DropAlignment`, `DropOpacity` and `DropHoverOpacity` (FR-01 hook), and sends `InnerSize` and `OuterPosition`.
   `kinds.rs:99` stays the fallback.

- Red test (E2E `shell_toolbar_drop.rs` or `uploads.rs`): size 400, top-left alignment → the window has those bounds.
- Text dropped on the drop window stays a labelled gap: winit only delivers file drops. It goes to §6 unless the owner
  wants FR-61's platform trait to cover drops too.

**FR-53 · History windows remember their size and place** (S, fixes A-12)

1. Generalise `apps/desktop/src/main_bounds.rs` (`saved_bounds`, `start_bounds`, `BoundsWatcher`, `bounds_writes`)
   over a document key, and use it for `HistoryWindowState` and `ImageHistoryWindowState`. `$TS` restores the saved
   size, and the saved place only while it is on a display (`history-host.ts:105-141`).

- Red tests (E2E `history_windows.rs`): move and resize, close, reopen → the same bounds; restart → the same bounds; a
  saved place off every display → the default place.

**FR-54 · Small settings batch** (S each; one red test and one commit per item)

- **A-8 Silent run.** One pure function `show_main_window_at_start(flag, setting, …)`, ported with the `$TS`
  `shouldShowMainWindowAtStart` cases (`startup.ts:46`). `apps/desktop/src/lib.rs:385` uses it. Read `SilentRun` at
  start the way `saved_bounds_of_file` reads the bounds (`main_bounds.rs:52`). E2E `app_lifecycle.rs`: setting on and
  no `-silent` → the main window is hidden.
- **A-9 Tray auto expand.** `libs/menu-model/src/settings.rs:185-215` sets `ctx.auto_expand_capture` from
  `TrayAutoExpandCaptureMenu`. Unit test: the menu model with the flag lists the capture items inline (port the `$TS`
  case).
- **A-10 Auto close after upload.** The after-upload window (S-PIPE-03) closes itself as
  `AutoCloseAfterUploadForm` says (`$TS` `upload-windows-service.ts:25`; copy its exact rule). E2E
  `upload_after_flags.rs`.
- **A-11 Editor options.** Add `ZoomToFitOnOpen` and `ShowNotifications` to `EditorSettings`
  (`apps/desktop/src/editor_host.rs:252-258`). The editor zooms to fit on open, and its notices follow the flag
  (`editor-canvas.tsx:215`, `editor-session-window.tsx:102`). E2E `editor_window.rs`.
- **B-5 Open log file.** `apps/desktop/src/app_host.rs:154-157` opens `Logs/ShareX-Log-yyyy-MM.txt`, sharing the name
  function with `logging.rs:77`; it opens the folder only when no log file exists yet. Unit test with a fake launcher.

### 8.8 P6 · New interactions

**FR-60 · Drop a file on the image editor and the video player** (S, fixes M-2)

1. `EditorWindow::show` (`features/domain/editor/src/ui/window.rs:288`) reads `raw.dropped_files`. A dropped picture
   opens like Open when no picture is open, and is inserted as an image object when one is (`$TS`
   `editor-session-window.tsx:379-384` `dropPictures`).
2. `VideoPlayerWindow::show` (`tools-video/src/ui/player.rs:461`): a dropped video opens like Open file.

- Red tests: E2E `editor_window.rs` and `video_tools.rs` through the control protocol's `ui.dropFiles`
  (`crates/control/src/bridge.rs:865`), the way the existing drop tests do it.

**FR-61 · Drag a task or history item out to another app** (L, fixes M-1; needs the owner's OK on the ADR)

1. ADR 0023 for a file drag-source platform trait. Proposed shape: `crates/platform/src/drag.rs`
   `trait DragSource { fn start_file_drag(&self, paths: &[PathBuf], icon: Option<RgbaImage>) -> PlatformResult<()> }`.
   macOS uses an `NSDraggingSession` on the egui window's view; other systems return `Unsupported` for now.
2. Main window task thumbnails and the history list and grid start the drag with `tasks.start_drag` and
   `history.start_drag` (`$TS` `main-window.tsx:165`, `use-history-actions.tsx:167`) once the press moves past the
   drag threshold. Dragging to combine inside the main window must keep working.

- Red tests: a macOS platform contract test (a drag session starts for an existing file) and an E2E with a fake
  platform (the command reaches `start_file_drag` with the task's file). The real drop on Finder stays a hand trial
  (§9).

### 8.9 P7 · Gate, and what is not planned

**FR-70 · Settings-reader gate** (S, §7 rule 3)

`cargo xtask settings-readers` takes every settings path shown on a Task settings or Application settings page
(`workflows/src/task/defs.rs`, `settings/src/ui/pages.rs`). Each path needs a non-test reader: the document name or the
snake_case field, in a non-test file other than `defs.rs`, `pages.rs` and `generated.rs`. An allow-list file holds the
§6 items with a reason each. Add the check to `cargo xtask ci`. Red first: run it before P2; it must list the A-items.
Land it after P2 so the allow-list stays short.

**Owner decisions, not planned:**

- O-1 per-task destinations: stays with card P5-15.
- O-2 the ten disabled task-menu actions: the original has them and `$TS` does not, so enabling them is an addition
  (core rule 4). The commands already exist; one card if the owner says yes.
- O-3 the fullscreen check for notifications, and O-4: parity with `$TS`; label them.
- Text dropped on the drop window (FR-52 note).

### 8.10 Implementation status

Built directly on branch `rust_migrate` (nothing committed). Every card was test-first: the red run, the change, the green
run, then a break-it check (one mutation of the change that must turn a test red, then restored). Results are in the
handoff report; this table says what each card now does and what is still open.

| Card | State | What changed | Left open |
|---|---|---|---|
| FR-00 | skipped | not built; the new tests drive the settings through `settings.set` instead | — |
| FR-01 | done | settings revision: the runtime hook no longer serialises the document every frame | — |
| FR-10 | done | the Application settings buttons (Edit quick task menu…, Install dev build, Print settings…) do their work | — |
| FR-11 | done | the Inspect window works on macOS | — |
| FR-20 | done | Image and Advanced task settings reach the pipeline from the document | folder variables are not expanded |
| FR-21 | done | a workflow's task settings travel with its task (ADR 0023, status Proposed) | — |
| FR-22 | done | image effects run after capture, per task | — |
| FR-23 | done | auto capture and scrolling capture go through the pipeline | their own options are not saved |
| FR-30 | done | one device catalog for every window; Refresh works | the saved custom FFmpeg path is ignored by the listing |
| FR-31 | done | the FFmpeg options window loads and keeps the saved options; Reset keeps the path | Xvid/AMD/Intel/WebP panels untested |
| FR-40 | done | OCR, indexer, thumbnailer, Analyze and background remover options live in `ApplicationConfig.json` and survive a restart | API keys stay in `SecureStore` only |
| FR-41 | done | the screen colour picker and the mouse highlighter read their saved options | — |
| FR-42 | done | the highlighter starts with the app when `AutoActivate` is saved, and a recording with `ScreenRecordMouseHighlighter` holds it on until it ends | — |
| FR-50…54 | done | tool messages, toast placement, drop window settings, history window size and place, the small batch | text tasks and the after-capture window's destination radios use global settings |
| FR-60 | done | a file dropped on the image editor opens or inserts it; on the video player it plays | — |
| FR-61 | **not built** | needs the owner's OK on the ADR and a hand trial in Finder (§8.8) | all of it |
| FR-70 | done | `cargo xtask settings-readers` (part of `cargo xtask ci`) fails when a settings path shown on a page has no reader | 9 paths are allow-listed with a reason (below) |

FR-70 also found four Image-page controls that nothing read (PNG filter, JPEG subsampling, GIF quality, BMP bit depth);
they now reach the encoder (`wiring_image_settings.rs`). The gate's allow-list (`xtask/settings-readers.allow`) holds:

- **GAP** (`$TS` reads it, Rust does not yet): `ProcessImagesDuringExtensionUpload`, `themeOptions.useSystemAccentColor`,
  `themeOptions.accentColorHex`.
- **PARITY** (setting only in `$TS` too): `ToastWindowSize`, `ToastWindowButtonSize`, `bufferSizePower`,
  `recentTasksShowInMainWindow` (O-4).
- **PLATFORM** (shown on Windows only): `CaptureShadowOffset`, `CaptureAutoHideTaskbar`.

The gate matches by document name or snake_case field in non-test code, so a name that appears only in a list of keys
(for example the restart map in `runtime_settings.rs`) counts as a reader. It finds a missing reader; it does not prove
the reader is right.

#### Results of the last run (macOS arm64, 2026-12-14)

| Check | Command | Result |
|---|---|---|
| Format, lints, checkers, trace, fixtures | `cargo xtask ci` (first stages) | fmt, clippy `-D warnings`, orig-check, layers, boundaries, contracts, duplicates, comments (2001 files), ui-rule (270), settings-readers (261 paths, 9 allowed), i18n, deny: ok; `trace (enforce, unit): 788 ids checked, 0 with gaps` |
| Unit, feature and wiring tests | `cargo test --workspace --no-fail-fast` | suites=613 passed=4921 failed=0 ignored=8 |
| App-level tests with the control channel | `cargo test -p sharex-desktop --features e2e --lib --test control --test startup` | 31 + 3 + 5 passed (one earlier run of `control` failed once, then 3 reruns passed) |
| E2E | `cargo xtask e2e` (inside `cargo xtask ci`) | 18 failed; 17 are known (14 fail on an untouched `HEAD`, 3 are `visual_shell` baselines awaiting review) and 1 is a flake |

The 18 failures: `app_lifecycle` 3 (two command-line uploads time out; the personal-folder case), `history_image` 2 (tile
248 for 250; a timeout), `visual_capture` 1 (0.24 %), `visual_editor` 8 (pixel differences on this machine's 1080 px wide
display), `visual_shell` 3 (4.40 / 4.40 / 2.75 %, their baselines wait for the owner's review) and `app_windows` 1. The
`app_windows` case `about_opens_from_the_navigation_with_the_versions_and_links` ("no tree yet") fails the same way on a
clean `b70695dd` checkout right after its first build and then passes 4 of 4 reruns there, so it is a start-up race of
the test client, not a result of this work. `cargo xtask ci` stops at the E2E stage while those cases are red; its last
stage (`cargo test --workspace`) was therefore run on its own, with the numbers above.

Still NOT VERIFIED: layout and visual suites (need a display of at least 1300 px; baselines unreviewed), the 17 known
E2E failures, FR-61 (not built), the Windows and Linux builds, and a hand trial of anything that needs a person (Finder
drag, a real microphone or camera, a real FFmpeg).

## 9. NOT VERIFIED (code read only; nothing was run)

To see each one fail on the real app (`cargo run -p sharex-desktop`, macOS, Screen Recording granted):

| Finding | Steps |
|---|---|
| A-1 | Task settings ▸ Image ▸ Format = JPEG ▸ close; capture a region with Save → the file is `.png` |
| A-2 | Hotkey settings: a workflow with its own Image format JPEG; run it → `.png` |
| A-3 | Task settings ▸ Mouse highlighter ▸ colour red, radius 80; Tools ▸ Mouse highlighter → default colour and size |
| A-6 | Toast placement = Top left; capture → the toast is not at the top left |
| A-7 | Drop size 400; Upload ▸ Drag and drop upload → 256 px window |
| A-8 | Settings ▸ Silent run on; quit and start without `-silent` → the main window shows |
| B-1 | Set a custom FFmpeg path in settings; open FFmpeg options → the path box is empty; press Reset → the saved path is gone from `ApplicationConfig.json` |
| B-2 | OCR window ▸ language German; quit, start, open OCR → English |
| B-3 | OCR ▸ Silent on; OCR on a blank region → no message |
| B-7, D-8 | Start a recording with the setup bar on; open the microphone list → "No devices"; press Refresh → no change. Task settings ▸ Screen recorder ▸ Microphone → only "Default microphone" |
| D-1…D-5 | Click each button → nothing opens |
| M-1 | Drag a task thumbnail onto Finder → nothing is dropped |

Automated alternative: per row, a red E2E case in the suite named in the "What to do" column, run with
`cargo xtask e2e --suite <suite>` on an unlocked screen.

Not reviewed here (covered by 01 and 02 or out of scope): pixel layout, drawing quality, Windows and Linux backends,
the region-capture overlay's annotation tools in detail, every uploader's protocol.
