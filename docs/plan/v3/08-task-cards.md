# 08 · Task cards: how to do each open task, how to test it, what to expect

Back to [README](README.md) · status and gap list: [06 §8](06-parity-map-and-next-steps.md#8-review-2026-12-13).
Written 2026-12-13 on `rust_migrate` @ `343dfe8b`. One card per open task. Nothing in this file has been implemented.

**What can go wrong:** most gaps are missing connections between parts that pass their own tests. A test of one part
alone stays green while the feature is dead in the app. So every card below has at least one test that goes through the
real desktop wiring.

## 0. Rules for every card

**Order of truth:** spec (`docs/flow`, `docs/design/screens`) > tests > code. The quoted spec line decides. If the spec is
silent or two sources disagree, the card says **Ask** and waits for the owner (§1).

**Steps every card follows** (not repeated in the cards):

1. Read the quoted spec section in full. Fix the interface in the card before writing code.
2. Write the listed tests from the spec. Run them: they must **fail on an assertion**, not on a compile error (a compile error
   counts only for a brand-new public API, convention §17.2). Keep the output.
3. Make the smallest change that passes. Reuse what the card names. No new dependency, layer or option.
4. Run them again, then break the fix on purpose once (undo the one wiring line) and see them fail. Restore it.
5. Run the gates below and paste the real output in the report.

**Gates and their expected output**

| Command | Expected |
|---|---|
| `cargo test -p <crate> --test <file>` | `test result: ok. … 0 failed` |
| `cargo test --workspace --no-fail-fast` | exit 0; not fewer than the 4,529 passed of 2026-12-13; 0 failed; 8 ignored |
| `cargo xtask ci` | every gate green |
| `cargo xtask e2e --suite <name>` (cards with E2E) | 0 failed; update `apps/desktop/tests/e2e/E2E-REPORT.md` |

**Words used:** *hook* = a function the pipeline calls and the desktop app fills in. *UI thread* = the thread that draws; if it
waits, the app freezes. *Red test* = a test that fails because the feature is missing. `$TS` = the Electron app at
`6f1119d1`. Interfaces marked **new** do not exist yet; everything else was found in the code.

**Commits:** `fix: R-12 …` + `Refs: R-12`, no AI trailer.

## 1. Questions for the owner (answer before the card starts)

| # | Question | Why it must be asked | Recommendation | Blocks |
|---|---|---|---|---|
| Q1 | May the ML runtime use the `ort` crate (ONNX Runtime) and system audio a ScreenCaptureKit binding? | new dependencies need an ADR (convention §17); today they are only a work-in-progress commit (`d4821160`, not built) on the D5 branch | Yes: the spec asks for ONNX models and for ScreenCaptureKit | D5, R-01, R-02 |
| Q2 | May the backup cipher use `aes-gcm` and `scrypt`? | same rule. `Cargo.lock` already holds `aes-gcm` 0.11.1 and `scrypt` 0.12.0 through other crates | Yes: the same format as `$TS` | R-17 |
| Q3 | How should the video player play sound? | spec wants volume and mute; the workspace has no audio output for video, only a short-sound player | Decide on its own, after the pictures (R-14a) | R-14b |
| Q4 | Main window: what happens when the saved position is on a display that is gone? | flow 01 §7 is silent; `$TS` restores it without a check | Use the default position, as the actions toolbar does | R-07 (that case only) |
| Q5 | Active-window recording with `CaptureClientArea` on: macOS has no client-area query in `WindowInspector` | flow 11 §2 asks for the client rectangle; `$TS` ignores the flag | macOS: full window, as `$TS`; Windows: with the Windows backend | R-08 (that case only) |
| Q6 | May the macOS menu bar and Dock menu get a new platform trait? | new platform traits need an ADR | Yes: no existing trait fits | R-19 |

## 2. Order

| Wave | Cards | Why now |
|---|---|---|
| 1 | M-1, R-21, R-13, R-12 | menu entries, hotkeys and tasks that silently do nothing |
| 2 | R-03, R-20, R-08, R-10, R-18, R-04 | small wiring in `apps/desktop/src` |
| 3 | R-06, R-07, R-16, R-05, R-17 | settings that are lost or ignored |
| 4 | R-09, R-15, R-14, R-19 | larger pieces (R-11 closed, not a gap) |
| 5 | D5, R-02, R-01 | need Q1 |
| 6 | T-1, F2, F3 | layout, before the Stage D tests (owner decision 2026-12-11) |
| 7 | T-2 to T-8, E2, E7 | test porting and clean-up |
| 8 | W-1, L-1, REL | need a Windows machine and a Linux choice |

---

## 3. Wave 1: things that silently do nothing

### M-1 · Merge BUG-16 (combiner window and task menu share saved options)

- **Status: merged on 2026-12-13 as `6bbf25a6`** (commits `2f24e1c3` red test, `dc8cc6b6` fix, `b6c95d3f` test follows the spec).
  Checked on a copy of the merged tree in its own worktree: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `orig-check`, `layers`, `boundaries`, `contracts`, `duplicates`, `comments`, `ui-rule`, `i18n`, `deny`, and `cargo test --workspace --no-fail-fast`
  (559 binaries, 4535 passed, 0 failed, 8 ignored). Breaking the read side (the window ignores the saved layout) made 2 of the 4
  `combiner_shared_options` tests fail; breaking the save side (the window never sends `settings.set`) made 1 of them and
  `combiner_layout_is_saved_and_reloaded` fail.
- **Open:** the real-app E2E port of `$TS` `image-tools.test.ts:293-308` (layout saved in `ApplicationConfig.json`, a new window starts from it)
  is written in `apps/desktop/tests/e2e/tools_image_batch_windows.rs` but not committed or run yet: **NOT VERIFIED**, command
  `cargo xtask e2e --suite tools_image_batch_windows`.
- **Steps:** 1. In the branch's worktree, with its own `CARGO_TARGET_DIR`, run the gates. 2. Review that `b6c95d3f` changed the existing
  test because of the spec, not to make it pass. 3. Merge with `--no-ff`. 4. Run the gates again on `rust_migrate`.
- **Test:** `cargo test -p sharex-desktop --test combiner_shared_options`.
- **Expected:** options changed in the combiner window are used by the task menu's Combine, and the other way round. All tests pass.

### R-21 · `OpenMainWindow`, `ToggleTrayMenu` and `ExitShareX` do nothing as a hotkey or job

- **Status: fixed on 2026-12-13 as `6d095053`.** Tests: `wiring_shell_jobs`, `app_shell_jobs` (4), `sx-platform` tray tests; E2E `w3_mac_jobs` (`open_main_window`, `exit_sharex`) and `recording_bar` (exit while recording, No and Yes) pass on macOS. `ToggleTrayMenu` tried by hand on macOS: pops the real menu from a second launch. **Open edge:** the job in the app's own start-up command line shows no menu.

- **Spec:** flow 04: "`OpenMainWindow` | activate main window", "`ToggleTrayMenu` | open the tray menu at the cursor", "`ExitShareX` | force close
  (recording check)". Flow 01 §6: "If a screen recording is active: ask … Yes aborts the recording, and the app does **not** exit in that call."
- **Evidence:** `apps/desktop/tests/e2e/w3_mac_jobs.rs` lists `"ExitShareX"` with "the shell event of this job has no subscriber: the app keeps
  running". Only three features subscribe to `ShellJob` (`actions-toolbar`, `history`, `tasks`), and none handles these three jobs.
- **Interface:** reuse the `ShellJob` event, `App.show.request()`, `QuitIntent::request()` and the tray. **New:** a "show menu now" call on the `Tray`
  trait (`crates/platform/src/tray.rs` has only `set_visible`, `set_tooltip`, `set_menu`, `set_sink`).
- **Steps:**
  1. Carry the three jobs from the `ShellJob` event to the app's frame code (a small queue the frame drains, like the tray picks).
  2. `OpenMainWindow` → `self.show.request()`, the call the tray's double click already uses (`app.rs:1308`).
  3. `ExitShareX` → one `request_exit` function, also used by the tray's Exit. Recording active → the question; else `quit_intent().request()`.
  4. `ToggleTrayMenu` → the new tray call; do it last, it is the only platform change.
- **Tests:**

  | Test | Do | Expected |
  |---|---|---|
  | e2e `w3_mac_jobs` `open main window` | hide the window, fire the job | the main window is visible |
  | e2e `exit sharex quits the app` | fire the job, nothing recording | the process ends with code 0 |
  | e2e: exit while recording, answer No | fire the job during a recording | app and recording still run |
  | e2e: exit while recording, answer Yes | same | recording aborted, app **still running** |
  | app test with a fake tray: `ToggleTrayMenu` | fire the job | the fake tray got exactly one "show menu" |

  Move the three rows from `NOT_PORTED` to the ported table: the reason is gone, the expectation is not weakened.
- **Also missing:** the recording question itself. `git grep -iE 'while recording|is_recording_active'` over `apps/desktop/src`, `features/core`,
  `features/domain/jobs/src` and `crates/shell/src` finds nothing, and the tray's Exit calls `quit_intent().request()` directly. Step 3 fixes both paths.

### R-13 · Tools ▸ Animated GIF maker, Tools ▸ Video player and tray ▸ Actions toolbar do nothing

- **Status: fixed on 2026-12-13 as `ce21bbf5`.** Tests: `menu_entries` (3, walks every menu entry); E2E `shell_tray_menu` (GIF maker and Video player, Actions toolbar) and `w3_mac_jobs::toggle_actions_toolbar` pass on macOS.

- **Spec:** flow 19 §4 (actions toolbar), S-TOOL-17 and S-TOOL-18. `$TS` `index.ts`: `if (tool === "AnimatedGifMaker") videoToolsHost.openWindow("gif-maker", undefined)`.
- **Evidence:** `features/domain/main-window/src/ui/events.rs:297` `MenuAction::OpenTool { .. } => None,` and `| MenuAction::ToggleActionsToolbar` in the arm that
  returns `None`. `None` means no intent, so the click is dropped.
- **Interface:** none new. `Intent::OpenViewport(ViewportKind::GifMaker | VideoPlayer)` and the command `actions_toolbar.toggle` exist.
- **Steps:**
  1. In `menu_intent`, match `ExtraTool::AnimatedGifMaker` and `ExtraTool::VideoPlayer` by name, so a new tool is a compile error, not a dead entry.
  2. `ToggleActionsToolbar` → `run_request("actions_toolbar.toggle", {})`.
  3. `Restart { as_admin }` is only in the Windows menu: do it in W-1. `OpenLink` has no menu entry in `builders.rs`: leave it.
- **Tests:**

  | Test | Expected |
  |---|---|
  | `menu_intents` for the two tools | exactly one `OpenViewport` with the right kind |
  | `menu_intents` for `ToggleActionsToolbar` | exactly one run of `actions_toolbar.toggle` |
  | every entry of the macOS main and tray menus | at least one intent, or a setting write, or the listed window-owned entries (`ShowMainWindow`, `Exit`). This stops the next dead entry |
  | e2e: click each entry | the window opens; a second click on Actions toolbar closes it |

### R-12 · After-capture Analyze image, Scan QR code and Recognize text are skipped

- **Status: fixed on 2026-12-13 as `91b50c6e`.** Tests: `wiring_after_capture_tools` (6). Not covered by an E2E case.

- **Spec:** flow 06 §4: "`DoOCR` flag → OCR the image (flow 15 §1) — **after** saving, so the `.txt` lands next to the file." "`AnalyzeImage` (§7.4) opens Analyze
  image with the PNG image, not the saved file; `ScanQRCode` (§7.5) uses the saved file when it exists."
- **Evidence:** the desktop's `impl PipelineHooks for PinHooks` (`apps/desktop/src/image_host.rs:122`) has only `effects`, `pin`, `run_actions` and `print`. The trait says
  "Every method defaults to "unavailable", so a missing feature skips its step". So the three steps are skipped with no message.
- **Interface:**
  - `fn ocr(&self, image: &RgbaImage, file_path: Option<&str>)`: **changed**, today it has no path and the `.txt` could not be written.
  - `fn analyze(&self, image: &RgbaImage, file_path: Option<&str>)`: **changed**, today it gets only a path; the spec wants the PNG picture.
  - `fn scan_qr(&self, path: &str)`: unchanged.
- **Steps:**
  1. Change the two signatures and their callers (`image_steps.rs` `ocr`, `file_steps.rs` `analyze_image`). Update the fakes that implement the trait: signature only, no expectation.
  2. In `compose.rs`, create the OCR, data-tools and image-tools hosts **before** `register_pipeline`, and give clones to `PinHooks` (a `with_tools(…)` builder next to `with_actions`).
  3. `ocr` → encode PNG → `OcrHost::start(png, file_path)`. It already does silent mode and the window.
  4. `analyze` → encode PNG → `ImageToolsHub::open_analyze(Some(png), name, path)`.
  5. `scan_qr` → `DataToolsHub::open(Tool::Qr, Some("scan:file:<path>"))`. The QR window already understands this argument.
- **Tests** (`apps/desktop/tests/wiring_after_capture_tools.rs`, **new**, real composition over the fake platform):

  | Do | Expected |
  |---|---|
  | capture with `SaveImageToFile, DoOCR`, silent on | the recognized text is on the clipboard and `shot.txt` is beside `shot.png` |
  | same, silent off | an OCR window session is open with that picture |
  | silent, engine finds no text | clipboard empty, **no** `.txt` |
  | `AnalyzeImage` | the Analyze session holds PNG bytes equal in pixels to the capture |
  | `SaveImageToFile, ScanQRCode` on a picture of a QR code | the QR window opens and shows the encoded text |
  | `ScanQRCode`, saved file deleted before the step | no window; the task still ends `Completed` |

- **Red proof:** on today's code the window and text assertions fail because the steps report "skipped".

---

## 4. Wave 2: small wiring

### R-03 · Region jobs of OCR, QR and Analyze image select nothing

- **Spec:** flow 04: "`OCR` | … | region selection → OCR", "`QRCodeScanRegion` | — | QR window in region-scan mode", "`AnalyzeImage` | … | analyze window that captures a region itself".
- **Evidence:** `compose.rs:333`, `:342` and `image_tools_host.rs:110` pass `NoRegion`, documented as "A source that never selects anything."
- **Danger:** `OverlayHub::select` ends with `rx.recv()`: it **waits** for the user. The overlay is drawn by the UI thread. Called from `ocr.start`, from the OCR window's Select region button or
  from the QR window, which run on the UI thread, it would freeze the app. Replacing `NoRegion` alone is therefore wrong.
- **Interface:** **new** `DesktopRegion` in `apps/desktop/src`, implementing the existing `RegionPng`; same capture and select calls as `DesktopScreens::pick_region` (`recorder_host.rs`), then crop and encode PNG.
- **Steps:**
  1. Move the region pick of `ocr.start`, the OCR window (`ocr/ui/model.rs:381`) and the QR window (`scan_region`) to a worker thread, answering through the state the window already polls. Analyze image already
     does this (`analyze_model.rs:305`): copy that pattern.
  2. Write `DesktopRegion` and pass it in the three places.
- **Tests:**

  | Do | Expected |
  |---|---|
  | start the OCR region job, do not answer for 2 s | frames keep being drawn (the probe answers); this is the freeze test |
  | answer 200×100 at (10, 10) | the OCR session picture is 200×100 with the pixels of that area |
  | cancel | no window, no toast with an error; a second start works |
  | region on the second display with another scale | the picture has the physical pixel size |
  | e2e `w3_mac_jobs` `OCR`; `QRCodeScanRegion` over a drawn QR code | window open; decoded text shown |

### R-20 · Messages of silent OCR, the data tools and the screen colour picker are dropped

- **Spec:** flow 15 §3: "sound; toast "Copied to clipboard: …"". Flow 04 `StripMetadata`: "a message tells the result".
- **Evidence:** `compose.rs:335` `Box::new(|_message| {}),` (also `:344`, `:354`): the text is thrown away. `w3_mac_jobs.rs`: "the result message has no toast yet".
- **Interface:** reuse the command `notifications.show_tip { text, settings }`.
- **Steps:** 1. One `Notices` sink (**new**, small) that queues texts from any thread. 2. Pass it to the three places. 3. A frame hook sends each text as `notifications.show_tip` with the default task's general settings, as `$TS` does.
- **Tests:** strip metadata of a real JPEG → one toast with the result text and the file has no EXIF · unreadable file → one toast with the error · silent OCR that fails → one toast · colour picked → "Copied to clipboard: …" and the same text on the clipboard · two messages in one frame → both shown.

### R-08 · Recording the active window records nothing

- **Spec:** flow 11 §2: "Active window → window rectangle".
- **Evidence:** `recorder_host.rs`: "The window inspector is not wired here yet", then `None`. No rectangle means the recorder answers not started (`w3_mac_jobs.rs`).
- **Interface:** none new. `WindowInspector::active_window()` returns `WindowInfo { bounds, … }`.
- **Steps:** keep `platform.windows` in `DesktopScreens` and return the active window's `bounds`. Minimised, no window or an error → `None`.
- **Tests:** fake active window 400×300 → the FFmpeg arguments record 400×300 at its position · odd size 401×301 → even size (flow 11 §2 step 7) · no active window → not started, no file · the window is partly off screen → cut to the screen · e2e for `ScreenRecorderActiveWindow` and `…GIFActiveWindow`.
- **Ask:** Q5 for `CaptureClientArea`.

### R-10 · Trimmer and converter jobs forget the file

- **Spec:** flow 04: "`VideoConverter` | window with input", "`VideoTrimmer` | window with input", "`AnimatedGifTrimmer` | window with input".
- **Evidence:** `video_trimmer.open_window`, `gif_tools.open_window` and `video_tools.open_converter` all have `type Params = NoParams;`. The jobs feature does send `"file": p.file`, so it is ignored. The converter was missing from the first gap list.
- **Interface:** the three commands take `file: Option<String>` (optional, so existing callers stay valid).
- **Steps:** count the window opening as today; with a non-empty file also run the existing load (`video_trimmer.open`, `gif_tools.open`, the converter's input).
- **Tests:** job with a file → the window shows that file and its length · job without → empty window · missing file → window open with the existing "unreadable" state · a file while a cut is running → the running video stays. Run for all three.

### R-18 · An upload to a destination that is not set up does not open its settings

- **Spec:** flow 08 §6: "result with error "<service> configuration is invalid or missing. Please check destination settings" **and** open the destination settings window at that service."
- **Evidence:** `upload/mod.rs:152` `fn open_settings(&self, _id: &str) {}`; `DesktopUploads` does not define it, so the call in `step.rs` does nothing.
- **Interface:** implement the existing `UploadPort::open_settings` in `apps/desktop/src/upload_host.rs`. **New:** a way to tell the destination window which page to show.
- **Steps:** 1. `open_settings` runs on a worker: put the id in a queue. 2. The frame code opens `ViewportKind::DestinationSettings` and selects that page. 3. A window already open changes page.
- **Tests:** upload to Imgur user account without login → task failed with the exact text **and** window open on Imgur · configured destination → no window · two failures in a row → one window on the last service · unknown id → window on its first page.

### R-04 · The after-capture window has no destinations

- **Spec:** flow 06 §1: "toggle after-capture tasks …, after-upload tasks, and destination choice for this run".
- **Evidence:** `interactive_steps.rs` `"destinations": [],`. The tab draws this list, so it is always empty.
- **Interface:** reuse `UploadPort::choices("image", …)`, which fills the before-upload window.
- **Steps:** 1. Fill `destinations` and `currentDestination` from the port and the current image destination. 2. Read the chosen id in `Reply` and keep it in `RunChanges` (this run only). 3. The upload step uses it.
- **Tests:** the list equals the before-upload window's list · choose another destination and Continue → the mock host of **that** destination gets the upload · the next capture uses the saved default again · no choice → default · upload feature absent → empty list, no crash.

---

## 5. Wave 3: settings that are lost or ignored

### R-06 · The personal folder setting has no effect

- **Spec:** flow 01 §2, "first match wins": sandbox → `-portable` → `Portable` file → policy → `PersonalPath.cfg` → `Documents/ShareX`; "If the folder cannot be created, a message shows the path and the detection method, and the default is used."
- **Evidence:** `apps/desktop/src/config.rs` `personal_folder` knows only sandbox, the environment variable, `-portable` and the default. The full rules exist and are tested in `libs/config/src/paths/personal_folder.rs` (`resolve_personal_folder`), without a caller in the app.
- **Interface:** reuse `resolve_personal_folder(env, request) -> FolderResolution`.
- **Steps:**
  1. Implement `PersonalFolderFs` over `std::fs` in `config.rs` (this runs before the platform exists).
  2. Keep sandbox and `SHAREX_PERSONAL_FOLDER` (test override) first, then call the resolver. Read the policies with the existing policy reader.
  3. **Fix the write side too:** `compose.rs` writes `personal.join("PersonalPath.cfg")`, inside the *current* folder. The resolver reads beside the exe or in the *default* folder. Write where it reads.
  4. `fell_back_to_default` → a notice with the path and the detection method.
- **Tests:** one app test per row of the table · relative path in the file → resolved against the exe folder · folder that cannot be created → default used and the notice shown · **round trip:** change the folder in the settings, restart → the new folder is used · after that change it back → works (this fails if step 3 is skipped).

### R-07 · "Remember main window position / size" do nothing

- **Spec:** flow 01 §7: "Position/size are remembered when `RememberMainFormPosition/Size`." Flow 19: "defaults 900 × 720, minimum width 760".
- **Evidence:** `restored_main_bounds` and `bounds_to_remember` (`libs/menu-model/src/window.rs:123`, `:155`) are called only by tests, and `lib.rs:297` always uses `.with_inner_size([900.0, 720.0])`.
- **Interface:** reuse those two functions; write with `settings.set` on `MainFormPosition` / `MainFormSize`.
- **Steps:** 1. Before creating the window, read the two settings and build its size and position. 2. After a move or resize has settled, send what `bounds_to_remember` returns. Not while minimised or maximised.
- **Tests:** size on, resize to 1000×800, restart → 1000×800 · both off → 900×720 and nothing written · only position on → size stays the default · saved width 300 → 760 · broken values in the JSON → defaults · dragging writes once at the end, not per frame.
- **Ask:** Q4 for a display that is gone. Other windows' bounds (`export_bounds`) are not part of this card: no spec line asks for them except history's own setting.

### R-16 · Tool options are lost when the app closes

- **Spec:** flow 15 §1 (`OCROptions`), §3 (`RecentColors`, `RecentColorsSelected`), §6 (`AIOptions`), §9, §10. `$TS` `index.ts` writes each into the application settings.
- **Evidence:** comments in the code: "The saved options, kept in memory", "The remover options kept for the session", "The AI options kept for the session", "The options live for the session".
- **Interface:** implement the existing store traits over the settings document, with the pattern of `apps/desktop/src/window_tool_settings.rs` (a copy + a frame hook + `settings.set`).

  | Store | Settings path |
  |---|---|
  | `OcrOptionsStore` | `DefaultTaskSettings.CaptureSettings.OCROptions` |
  | `AiOptionsStore` | `DefaultTaskSettings.ToolsSettings.AIOptions` |
  | `RemoverStore` | `DefaultTaskSettings.ToolsSettings.BackgroundRemoverOptions` |
  | `ColorSettings` | `RecentColors`; `DefaultTaskSettings.ToolsSettings.ColorPickerOptions.RecentColorsSelected` |
  | thumbnail options | `DefaultTaskSettings.ToolsSettings.VideoThumbnailOptions` |

- **Steps:** one store at a time, each with its own test. API keys of Analyze image stay in `SecureStore`, never in the JSON (CLAUDE.md rule 3).
- **Tests** (each store): change an option, close the window, start a new app on the same folder → the option is there · a setting edited in the settings window is seen by the tool · missing object in the JSON → defaults · after setting an API key, the JSON files do not contain it.

### R-05 · `-AutoClose` does nothing

- **Spec:** flow 01 §6: "`-AutoClose` and the task queue becomes idle | `Exit()`".
- **Evidence:** `options.auto_close` is set in `libs/cli-args/src/intents.rs:33` and read nowhere in the app.
- **Interface:** the existing `QueueIdle` event and `QuitIntent`.
- **Steps:** 1. Bring `QueueIdle` to the app with the same queue R-21 adds. 2. With `auto_close`, request exit. Do not compare the queue between frames: a short task could start and end inside one frame and be missed.
- **Tests:** start with `-AutoClose` and a file to upload → the mock host got the file, then the process ends with code 0 · two files → ends after the second · without the flag → keeps running · flag but no task → keeps running (idle was never *reached*) · failed upload → still ends.

### R-17 · Backup export and import with a password are refused

- **Spec:** flow 02 §6, deviation X3: "secrets only with explicit opt-in and password encryption."
- **Evidence:** `compose.rs:227` `cipher: None,`; `archive.rs` then answers `settings.export_no_cipher`.
- **Interface:** implement the existing `SecretsCipher`. Format from `$TS` `packages/node/src/node-secrets-cipher.ts`: "`salt (16) | iv (12) | tag (16) | ciphertext`", AES-256-GCM, key from scrypt N = 2^15, r = 8, p = 1, 32 bytes.
- **Steps:** 1. Q2 and the ADR. 2. Write the cipher; note that the Rust crate puts the tag **after** the ciphertext, `$TS` before it. 3. Set `cipher: Some(…)`. The password fields exist in the UI.
- **Tests:** the three `secrets-cipher.test.ts` cases (round trip and no plain text in the blob; two runs differ; wrong password, changed byte and cut blob refused) · **a blob made by `$TS` opens in Rust** (fixture generated once by running `$TS`) · export with a password, import on an empty folder → the destination token is in `SecureStore` · import with a wrong password → "wrong password" and **nothing** changed on disk · the `.sxb` does not contain the token in plain text.

---

## 6. Wave 4: larger pieces

### R-09 · A finished recording never shows the after-capture window

- **Spec:** flow 11 §6: "the window opens only when the `ShowAfterCaptureWindow` flag is set …; Cancel leaves the file where it is and starts no task …; a new name renames the file unless that name already exists; the window's edited after-capture/after-upload flags apply to this task only".
- **Evidence:** `hub.rs:223` always answers `Some(file_name.to_owned())` with the comment "The after-capture window belongs to the tasks feature". The existing interface returns only a name, so edited flags cannot travel back.
- **Interface (proposed):** let the tasks feature ask, because it owns the window: `tasks.start_file` gets `review: bool` (default `false`).
- **Steps:** 1. `recording.done`: flag set → send `tasks.start_file { path, review: true }` instead of the `FileCaptured` event; flag off → as today. 2. With `review`, plan the existing `after-capture-window` step first. 3. Answer: Cancel → stop, file untouched; Continue → rename if the name is free, then run the file jobs with the chosen flags.
- **Tests:** flag off → no window, file job runs · Continue with upload turned off → no upload, the next recording uploads again · new name → file renamed · name taken → old name kept, the other file unchanged · Cancel → file still there, no task result, no history row · GIF recording → same.

### R-15 · History and Image history show an icon instead of the picture

- **Spec:** S-HIST-01: "image preview of the selection, "No image preview", or "Select an item to preview"". Flow 17: "Thumbnail grid (header position, size)".
- **Evidence:** `render.rs:693`: "The frame carries the picture icon until the decoded thumbnail arrives with the image library". Only `Icon::Image` is painted.
- **Interface:** reuse `Pictures` (`features/domain/main-window/src/ui/pictures.rs`): background decoding, at most 4 at once, 256 cached. A feature may not use another feature (`cargo xtask boundaries`), so move it to `crates/ui-kit` unchanged. Check `cargo xtask layers` accepts its decoder there.
- **Steps:** 1. Move the module, main window still green. 2. History asks for the texture of the visible tiles and of the selected row. 3. Icon while loading and for failures.
- **Tests:** a red PNG in the history → the pixel in the middle of the preview is red (not only "an image node exists") · missing file → placeholder and missing badge · text row → "No image preview" · broken PNG → icon, no crash · 1,000 rows → only visible tiles are read · image file replaced while selecting another row → the last selection wins.

### R-14 · Video tools without pictures, player without sound

**R-14a · pictures**

- **Spec:** S-TOOL-15 "timeline previews ("Preparing timeline previews…")", S-TOOL-18 "animated preview or "Add at least two images to preview the animation."", S-TOOL-19 "frame preview and "Frame {n} of {total}"".
- **Evidence:** module headers: "The preview and the timeline need decoded frames", "The current frame's picture is not drawn", "The animated preview picture is not drawn".
- **Interface:** reuse `FrameSource::frame(path, seconds)` and the texture code of `player.rs`. The GIF maker's frames already exist in memory (`env.preview`) after `gif_tools.preview`; they only need a reader.
- **Steps:** one window at a time: 1. GIF maker (frames exist). 2. GIF trimmer. 3. Video trimmer picture. 4. Video trimmer timeline. Decode on a worker, one at a time, newest request wins.
- **Tests** (a 3 s video: 1 s red, 1 s green, 1 s blue; made by FFmpeg in the test): seek to 1.5 s → the preview centre is green · GIF maker with red and blue, 100 ms → the picture changes to blue after 100 ms · one image → the spec text, no picture · file that is no video → error text, no crash · a slow decode finished after a newer one → not shown.

**R-14b · sound:** **Ask** Q3. No steps before the answer. Spec to meet: S-TOOL-17 "Mute/Unmute, volume slider "Playback volume"".

### R-19 · The macOS menu bar and Dock menu are never installed

- **Spec:** S-NEW-05: "ShareX (About ShareX, Check for Updates…, Settings… ⌘,, Services ▸, Hide ShareX ⌘H, … Quit ShareX ⌘Q) · File … · Edit (standard) · Capture · Tools · Window (standard) · Help". Dock: "Capture region, Capture screen, Start/Stop recording, Upload from clipboard, Open history, recent items."
- **Evidence:** `build_application_menu` and `build_dock_menu` are called only from `features/domain/tray/tests/`.
- **Interface:** **new** platform trait for the two menus (Q6), native + fake. Reuse the row → `muda` conversion of `tray.rs`, and `menu_intents_with` for clicks.
- **Steps:** 1. Compare the model with the spec: the model's app menu has About, Settings and Quit; add Check for Updates, the shortcuts and Report an issue. 2. Trait, fake, `muda` implementation with the standard macOS entries. 3. Install at start; rebuild when the tray menu is rebuilt. 4. Exit goes through R-21's `request_exit`.
- **Tests:** model: labels, order and shortcuts equal the spec line, language changed → labels changed · Dock: recent items only when the setting is on and there is one · fake: click "Upload file…" → the `FileUpload` job runs · with no window open ⌘Q still quits.
- **Manual, NOT VERIFIED until run:** `cargo run -p sharex-desktop`, look at the menu bar, right-click the Dock icon, take one screenshot of each.

### R-11 · The next translation import removes the task menu translations

- **Status: closed on 2026-12-13, not a gap (the card's own rule: "No `taskMenu-*` line lost → close the card").** Checked by running the
  built importer in a scratch copy of every `i18n` folder (`GIT_DIR` set to this repository, so it read the original from `6f1119d1`):
  112 files differ, 0 lines are removed in any of them, 0 `taskMenu-*` lines are added or removed. Why: the 53 `taskMenu-*` messages
  have the same English text as original strings ("Clear thumbnail view", "Open", "Copy", "File", "File path", "Folder", …), and
  the import maps by English text. A language that lacks an id (for example `de` has no `taskMenu-url`) lacks it because the
  translation equals English, which the importer leaves out on purpose. The 112 differing files are 3 catalogs with 1 new line per language
  (`main-window` `menu-enableHotkeys`, `remote-storage` `rs-title`, `tasks` `resp-title`) and `update`, which has no language files yet
  (28 would be created). `i18n-import --check` is not part of `cargo xtask ci`.
- **No importer change was made:** the id table below would have no entry, so it would be dead code. Add it only when an id has a different English
  text than its original and a translation worth importing.
- **Original card (kept for the record):**

- **Evidence:** `xtask/src/i18n_import.rs` maps a message only through the same **English text** in the original (`by_english.get(&match_key(text))`). The `taskMenu-*` lines in `ar.ftl` and the other languages were added by A4; an import rewrites the whole file from what it can map.
- **First prove it:** run the import on a clean tree and look at `git diff --stat`. No `taskMenu-*` line lost → close the card.
- **Interface (proposed):** a small table in the importer from our id to the original's resource key, used before the English match.
- **Steps:** 1. Find the original keys in the `.resx` files. 2. Add the table only for ids the English match misses.
- **Tests:** unit: an id in the table gets its translation although the English texts differ · table key missing in one language → no line, English is used · run the import twice → `git diff` empty · after the import no `taskMenu-*` line is lost in any language.

---

## 7. Wave 5: native macOS services (need Q1)

### D5 and R-02 · System audio and ML runtime

- **Spec:** flow 11 §4: "macOS ScreenCaptureKit audio on 13+ … where it does not (macOS 12), the toggle is disabled with a hint." `ml.rs`: "a missing file is `NotFound`, a checksum mismatch `Invalid`."
- **Evidence:** `native/platform.rs`: "hooks, integration, media, system_audio and ml keep their `Unsupported` answers." The branch `worktree-agent-aa768dccea40a31f5` has hooks and media plus red tests for the other two, and `Cargo.toml` / `Cargo.lock` saved as the work-in-progress commit `d4821160` (not built, not tested).
- **Steps:** 1. ADR for the two dependencies. 2. Commit the manifest edits with the ADR. 3. Build ML until `native_macos_ml` passes. 4. Build system audio until `native_macos_system_audio` passes. 5. Register both in `NativePlatform`. 6. Update the capability table. 7. Merge.
- **Tests:** `cargo test -p sx-platform --features native-tests --test native_macos_ml` and `… native_macos_system_audio`. Both are red today by design. Cases: tiny mask model gives the same numbers as `$TS`, missing file, wrong checksum; audio starts, stops, stops twice, starts again, refused without permission.
- **App check:** record 5 s while a 440 Hz tone plays → the MP4 has an audio stream (`ffprobe`) that is not silent.
- **Needs a person:** the Screen Recording permission for the terminal. Without it: NOT VERIFIED.

### R-01 · Background remover always fails

- **Spec:** flow 15 §9: "input resized to 1024 × 1024, normalized with ImageNet mean/std, model output mask min-max normalized to 0–1, resized back and used as the alpha channel." "Auto tries GPU then CPU".
- **Evidence:** `real.rs:83` `Err("This build cannot run ONNX models yet.".to_owned())`.
- **Interface:** implement the existing `RemoveProcess::process(image, model_path, device)` over `platform.ml`. The before/after maths is in `libs/tools-image/src/background_removal.rs`.
- **Steps:** decode → prepare → `MlRuntime::load` → `run` → mask to alpha → PNG. `Auto`: GPU, on error CPU; return the device really used. Keep the loaded model while the same file is selected.
- **Tests:** tiny model with a known mask → alpha equal to the mask · output size = input size for 300×200 · `Auto` with a failing GPU → CPU used and named · model deleted → clear message, window usable · broken image → message · then one real model by hand (NOT VERIFIED until the owner provides it: the spec says models are user-supplied).

---

## 8. Wave 6: layout (Stage F)

### T-1 · Tests that are switched off although the reason is gone

Nine `#[ignore]`d E2E tests exist. An empty body is not a test: write the case from the spec before enabling it.

| Test | Today's reason | Do |
|---|---|---|
| `pipeline_flows` output file replaces the capture | "PerformActions is not wired" (it is now: `with_actions`) | remove `#[ignore]`, run |
| `image_viewer_cases` thumbnail click opens the viewer | empty body | write from FS-14-13, run |
| `cov_d_image_effects` upload | empty body, "pipeline not wired" | write: the mock host receives the effected `.png`; run |
| `editor_start_and_dialogs` upload (`:533`) | "only logs until the upload feature" | run |
| `editor_start_and_dialogs` print (`:553`) | "Print options window is not built" | run: the window exists now |
| `editor_tool_matrix` toolbar entry point | empty body, row has no handler | write from the spec, run |
| `pin_to_screen_cases` region pin | empty body, "needs the region overlay" | write; first find the crash below |
| `capture_overlay` cursor position | fake cursor missing | leave: needs a fake cursor |
| `capture_kinds` real screen | needs the OS permission | leave: run by hand with `--ignored` |

- **`PinToScreenFromScreen` crash** ("the user callback was never called"): first reproduce it, `cargo xtask e2e --suite w3_mac_jobs` with that job 50 times. Fix only with the panic text and stack in hand. Expected after the fix: 50 of 50 pass.
- **Expected:** 2 ignored E2E tests left. A newly enabled test that fails is a real bug: file it, do not ignore it again.

### F2 · Open and photograph the 79 missing layout states

- **Evidence:** `07-layout-audit.md`: 143 states, 64 captured.
- **Steps:** 1. Fresh baseline: `cargo xtask e2e --suite layout_parity` then `cargo xtask parity` (the last one is older than the F1 and F3 merges). 2. Take the states without an opener in the order of the audit file, add one row each to `layout_parity.rs`, reaching the same state as the `$TS` visual test. 3. A state the app cannot reach is a functional bug: new card.
- **Test:** each opener in both themes.
- **Expected:** 143 states × 2 themes = 286 pictures in `target/parity/rust`; the report shows 0 "not captured".

### F3 · Make the screens match

- **Spec:** owner decision 2026-12-11: window size and region placement against the Electron pictures and `docs/design/v2/sharex-design.html`, plus the owner's signature on the side-by-side sheet. Not the 0.2 % pixel rule.
- **Start with** the branch `worktree-agent-a5b9668615e5c4b91`: red tests exist for S-PIPE-01, S-PIPE-02, S-PIPE-03, S-UPL-04 and S-TOOL-28.
- **Steps per screen:** 1. Open both pictures side by side. 2. Write the differences as numbers (size, left, top, gap). 3. Red test from the **Electron** numbers, never from the Rust picture. 4. Change the layout with `ui-kit` parts and tokens. 5. Re-capture, re-measure.
- **Tests:** `cargo test -p sx-feature-tasks --test f3_window_layout`, `cargo test -p sx-feature-tools-screen --test f3_network_layout`, then `cargo xtask parity`. Also check the longest language and the minimum window size: nothing cut off, tall lists scroll.
- **Expected:** the screen's row says `ok` in both themes. Today 0 of 64 pass. Done only when the owner signs.

---

## 9. Wave 7: port the remaining E2E tests and clean up

**How to port one file (T-2 to T-8).** 68 `$TS` files (about 328 cases) have no Rust suite of the same name; part of them is already covered under another name.

1. List the file's cases. For each one write in `E2E-REPORT.md`: *covered by* (name the Rust test that fails when this breaks) or *to port*. Do not write a second test for the same behaviour.
2. Port the rest with the same ids (`/// Covers: […]`, `/// Ported: $TS <file>:<line>`). The expected value comes from the spec; where `$TS` differs from the spec, stop and ask.
3. Break the feature once per file and see the suite fail.

**Expected for each card:** every case has a row with *pass* or *covered by*; `cargo xtask e2e --suite <name>` 0 failed; `cargo xtask trace --side e2e` shows fewer gaps than the 284 of 2026-12-13.

| Card | Files (cases) | Do after | Needs |
|---|---|---|---|
| **T-2** Recording (D1), 46 | `recording` 7 · `recording-options` 17 · `recorder-setup` 2 · `ffmpeg-missing` 6 · `cov-c-ffmpeg-options` 11 · `cov-b-recorder` 1 · `w3-tools-b-ffmpeg-download` 2 | R-08, R-09 | FFmpeg; screen permission for real captures |
| **T-3** Scrolling and auto capture (D3), 11 | `capture-scrolling` 6 · `cov-b-scrolling` 1 · `auto-capture-timing` 3 · `cov-b-auto-capture` 1 | — | — |
| **T-4** Video tools (D3), 45 | `tools-video` 8 · `cov-b-video-converter` 3 · `-player` 2 · `-thumbnailer` 3 · `-trimmer` 4 · `cov-b-gif-maker` 2 · `cov-b-gif-trimmer` 5 · `w3-tools-a-video` 8 · `w3-tools-b-video` 10 | R-10, R-14a | FFmpeg |
| **T-5** Tools (D4), 107 | `cov-a-*` 33 (analyze 3, color-picker 6, data-tools 9, image-tools 5, system-tools 10) · `image-tools` 9 · `ocr` 1 · `system-tools` 9 · `tool-windows` 7 · `tools-background-remover` 3 · `tools-data` 9 · `tools-scenarios` 3 · `w3-tools-a-*` 19 (analyze-indexer 5, image-tools 9, ocr-color-metadata 5) · `w3-tools-b-actions` 4, `-ruler` 2, `-window-tools` 5 · `w3-mac-frozen-tools` 2 · `cov-b-remote-storage` 1 | R-03, R-12, R-16, R-20; R-01 for the remover | — |
| **T-6** Capture and watch folders, 38 | `capture-flags` 5 · `capture-effect-presets` 3 · `capture-warmup` 2 · `capture-windows` 7 · `overlay-lazy-annotation` 3 · `region-capture-annotate` 3 · `w3-int-capture` 2 · `w3-tools-b-capture` 2 · `watch-folders` 5, `-settings` 2, `-timing` 4 | — | a fake that can capture a window |
| **T-7** Updates and integration (E4, E5), 30 | `update-flow` 8 · `update-real-updater` 1 · `cov-d-update` 3 · `integration-cli` 6 · `w3-int-integration` 7 · `w3-mac-integration` 2 · `cov-c-import-integrations` 3 | R-06 | an installed app for Finder and file types |
| **T-8** Rest and visual, 51 | `cov-d-history` 3 · `history-no-os-thumbnails` 1 · `cov-d-print` 3 · `cov-d-response` 1 · `editor-window-fit` 1 · `host-impls` 1 · `visual-destinations` 9 · `visual-history` 2 · `visual-tools` 27 · `visual-w3-tools-b` 3 | R-15, F3 | the owner's signature for new baselines |

For T-8: compare with the **Electron** pictures. A picture of the Rust app compared with itself proves nothing about parity; the 4 tests that do this today (`s_cap_01`, `s_ed_07`, `s_pin_01`, `s_view_01`) move to the parity tool.

### E2 · One form kit instead of copies

- **Evidence:** `git grep "struct Look"` finds **11** copies in the features (doc 06 says 10).
- **Interface:** `crates/shell/src/form.rs` with the parts the copies share. Nothing that only one window uses.
- **Steps:** 1. Compare the copies; a difference is either wanted by the design (keep as an option) or a layout bug (tell the owner). 2. Move the common part. 3. Switch one feature per commit and delete its copy.
- **Tests:** no new ones: the features' existing UI tests are the proof. Re-capture the touched screens with the parity tool.
- **Expected:** `git grep "struct Look"` finds 1; the same number of tests pass; no parity row changes. Do after F3 of the touched windows.

### E7 · Hover hints on every control

- **Spec:** `docs/design` components §1 Tooltip; `$TS` `hover-hint.tsx`: "Wait before a hint shows" `SHOW_DELAY_MS = 450`, `GAP = 8`, `EDGE = 4`; "Splits "Circle (H)" into its name and shortcut".
- **Evidence:** the Rust app uses only egui's `on_hover_text`.
- **Interface:** one layer in `crates/ui-kit` that reads the accessible name the controls already publish. No per-screen wiring.
- **Tests:** no hint at 440 ms, hint at 460 ms · "Circle (H)" → name + key · "Open (3 items)" → all name · a button whose text equals its name → no hint · control at the right edge → the hint stays 4 px inside · pointer leaves → hint gone · port the deferred R5-05 cases.

---

## 10. Wave 8: other systems and release

These cannot be specified further today; what is missing is named.

| Card | First steps | Test | Expected | Waiting for |
|---|---|---|---|---|
| **W-1** Windows | 1. Build on the machine. 2. One backend at a time behind its existing trait: capture, hotkeys, tray, windows, clipboard, then the rest. 3. "Restart as administrator" (R-13), client area (Q5), `PersonalPath` policy from the registry (R-06) | the contract suites, then every E2E suite; compare by hand with ShareX 21 | the suites green on macOS are green on Windows | OI-D2: a Windows machine with ShareX 21 |
| **L-1** Linux | the same order for the chosen desktop; tray fallback of S-NEW-05 | same | same | OI-D3: distribution and desktop |
| **REL** Release | [05, phases 6 and 7](05-remaining-work.md): signing, installers, update feed | install on a clean machine, update from the previous version, uninstall | settings and history survive the update | the two above, signing accounts |
| **LIVE** Destinations | one real upload per service with an account | the link opens and shows the file; then delete it | PASS per service, or NOT VERIFIED | OI-C2: test accounts |

## 11. What was checked for this file, and what was not

- **Checked today, by reading:** every spec line and code line quoted above. Test baseline: `cargo test --workspace` 4,529 passed, 0 failed, 8 ignored.
- **Assumed:** the interfaces marked **new** or *proposed*; their names may change while coding, the behaviour may not. The E2E case counts come from counting `it(`/`test(` calls, so table-driven cases count once.
- **Not verified:** none of the gaps was reproduced in the running app. The red test of each card is that proof; a red test that passes on today's code means the card is wrong: stop and correct the card.
