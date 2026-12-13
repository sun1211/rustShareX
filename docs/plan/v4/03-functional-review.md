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
4. **Seven visible buttons do nothing**, among them Application settings ▸ Edit quick task menu…, Install dev build and
   Print settings…, and FFmpeg options ▸ Refresh and Browse… (§3).
5. **User messages are thrown away.** Silent OCR failures, the "Strip metadata" result and the color picker's
   "Copied to clipboard" reach a callback that discards them (B-3).
6. **Missing interactions:** dragging a task or history item out to another app, dropping a file on the editor or the
   video player, toast placement, the drop-window settings, and history window size and position (§4).

Nothing in this file was run. Each finding is a code read with the file and line, plus the `$TS` line that does it.
The commands that would show each one failing are in §8 (NOT VERIFIED).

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
| D-3 | S2 | Application settings ▸ General ▸ **Install dev build** (enabled) | same; there is **no** dev-build command in Rust | `application-settings.tsx:68`, `settingsWindow.installDevBuild` (Original `TaskHelpers.DownloadDevBuild`) | New card, or disable it with the pending note until then |
| D-4 | S2 | FFmpeg options ▸ **Refresh** (device list) | `OptionsEvent::Refresh \| OptionsEvent::Browse => {}` "answered by the host that owns them" (`features/domain/recording/src/ui/window.rs:397`); no host answers | `ffmpeg-options-window.tsx`: `mediaDevices.refresh` | Wire to the device catalog (with B-1) |
| D-5 | S2 | FFmpeg options ▸ **Browse…** (FFmpeg path) | same line; `OptionsState::picked_path` is called by tests only (`ffmpeg_options.rs:156`) | `videoTools.pick` | Open the file dialog, pass the path to `picked_path` |
| D-6 | S3 | Inspect window on macOS: **Always on top** switch and **Opacity** slider are enabled, but macOS always refuses | Controls drawn `enabled: true` (`tools-screen/src/ui/inspect_render.rs:106-133`); `set_top_most` and `set_opacity` return `Unsupported` (`crates/platform/src/native/macos/cursor.rs:58,76`) | `window-tools-windows.tsx:204-220` disables the switch and shows "not possible on macOS" / "not supported on this platform" | Disable both on macOS with the `$TS` notes |
| D-7 | S3 | Scrolling capture ▸ options ▸ **Auto upload** | `run_image_task` is empty (`apps/desktop/src/scrolling_host.rs:127-129`); `ScrollingService` calls it when `auto_upload` is on (`libs/stitching/src/service.rs:326-328`). The window's Upload button works through a separate path | Original `ScrollingCaptureForm` auto upload | Make `run_image_task` do what the window's Upload does |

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

## 8. Suggested order

1. **A-1 + B-1** (S1; settings lost or ignored on every capture): one card each, red test first through the settings
   document.
2. **A-2** with v4/01 G-1: per-task effective settings for captures and recordings (one design, two cards).
3. **B-2** (five memory-only stores): one card, one restart test per tool.
4. **D-1, D-2** (one-line mappings), **B-3** (three sinks), **D-4/D-5** with B-1.
5. **A-3, A-4, A-5, A-6, A-7, A-8, B-4**, then the S3 rows.
6. **M-1** drag out (needs a platform trait and an ADR), **M-2**, **D-3** (dev build).
7. The §7 gate.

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
| D-1…D-5 | Click each button → nothing opens |
| M-1 | Drag a task thumbnail onto Finder → nothing is dropped |

Automated alternative: per row, a red E2E case in the suite named in the "What to do" column, run with
`cargo xtask e2e --suite <suite>` on an unlocked screen.

Not reviewed here (covered by 01 and 02 or out of scope): pixel layout, drawing quality, Windows and Linux backends,
the region-capture overlay's annotation tools in detail, every uploader's protocol.
