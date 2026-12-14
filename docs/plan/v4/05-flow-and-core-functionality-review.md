# v4 · 05 · Flows and core functionality against the current code

Reviewed on `rust_migrate` @ `fb16511a`, macOS arm64, 2026-12-14.

**Question.** Does the Rust app do everything the flow specifications ask (`docs/flow/01…19`), and everything the
core-functionality checklist lists (`docs/review/sharex-functionality-inventory.md`, 788 ids with the flow scenarios)?
Does its layout match the Electron app?

**References.** `$TS` is branch `main` @ `6f1119d1`. The original ShareX source is read from that commit (`$ORIG`).
Earlier v4 reviews: [01](01-remaining-work.md), [02](02-e2e-and-layout-check-review.md),
[03 functional](03-functional-review.md), [03 design kit](03-design-kit-parity-audit.md),
[04](04-design-kit-implementation-report.md). This file checks their open items again in today's code and adds what they
missed (§1, rows marked **new**).

## 0. Answer

**No. Most functions are built, but some are not, and the layout does not match yet.**

1. **Functions: most flows are implemented, with 6 user-visible gaps.**
   - Every one of the 81 jobs has a handler; the "not yet ported" list is empty (`features/catalog/src/pending.rs`).
   - All 22 after-capture steps and all 6 after-upload steps run.
   - All 78 destinations are registered.
   - All 12 toast click actions are handled.
   - The 6 gaps are in §1. Two of them are **new**:
     - The **browser extension does nothing**.
     - The task menu's **Run action** submenu is missing.
2. **Layout: not at parity.** `cargo xtask parity` was run today. It measured 143 Electron screen states:

   | Result | States |
   |---|---|
   | Layout matches in both themes | **4** (`s-set-01-print`, `s-set-01-proxy`, `s-tool-28`, `s-upl-04`) |
   | Same window size, layout differs | 54 |
   | Window size differs | 12 |
   | No Rust picture (no opener written yet) | 77 |

   The design-kit work (04) finished the fonts, buttons and the one dialog model. The tabs, menus, fields, navigation rail
   and window dialogs are not done (04 §8).
3. **Tests: thin for some flows.**
   - Unit tests: every id is tagged (`trace --enforce`: 0 gaps).
   - E2E tests: 267 of 788 ids have no tagged E2E test. Five flows have no E2E test for most or all of their scenarios:
     11 recording, 12 scrolling and auto capture, 13 watch folders, 15 tools, 18 command line and integration (§2).
   - So "implemented" below is often proven only by unit or integration tests, not by the real app.
   - The full test review is in **§6**. In short: no test layer covers every flow, and no test checks a screen's layout
     against Electron. None of the gaps in §1 is caught by a test except G-2 (its two red E2E cases).

## 1. What can go wrong, and what to do (most severe first)

Severity: **S1** a main function fails or data is lost. **S2** a visible function does nothing. **S3** a smaller gap.

| Id | Sev | What the user sees | Evidence (today's code) | What to do |
|---|---|---|---|---|
| **N-1 (new)** | S1 | **The browser extension does nothing.** "Upload with ShareX" in Chrome or Firefox starts the app, and then nothing happens. | 1. The native host saves the message and starts the app with `-NativeMessagingInput <file>` (`apps/native-host/src/lib.rs:5, 61`). 2. `jobs.launch` puts this intent on a `deferred` list (`features/domain/jobs/src/commands.rs:506`). 3. The desktop reads only `custom_uploaders` from the result (`apps/desktop/src/app.rs:1110`). 4. The handlers `handle_native_messaging_input` and `plan_native_message` (`libs/native-message/src/input.rs:138`, `lib.rs:180`) are called only by tests. | Do this in the G-2 card. Write the red E2E case first: run the app with `-NativeMessagingInput` and a fixture message, and expect an upload task. Then call `handle_native_messaging_input` from `run_command_line`. The allow-listed setting `ProcessImagesDuringExtensionUpload` gets its reader in the same card. |
| G-2 (01) | S1 | **A file or URL given on the command line is not uploaded.** This covers "Open with ShareX" and dropping a file on the app icon. Double-clicking an `.sxie` file does not import the effect. `-AutoClose` with a file never quits, because no task ever starts. | `commands.rs:505-508`: `import-image-effect`, `upload-url` and `upload-file` are deferred. `app.rs:1095` says "the other launch intents stay deferred". Two `app_lifecycle` E2E cases are red for this (03 §8.10). | One card "launch intents at start", fixing all four deferred intents (N-1 included). The two red E2E cases must turn green. |
| **N-2 (new)** | S2 | **The main-window task menu has no "Run action" submenu.** `$TS` lists every configured external program there and runs the chosen one on the task's file. | 1. The menu builder supports the submenu (`features/domain/main-window/src/task_menu.rs:340-352`). 2. The window always passes `action_names: Vec::new()` (`main-window/src/ui/window.rs:304`), so the submenu never appears. 3. Even when it appears, `tasks.action` has no `run-action:` branch: it falls to `_ => not-available-yet` (`features/domain/tasks/src/commands.rs:1706`). `$TS`: `task-actions-service.ts:203-209`. | First a red test: an `ExternalPrograms` entry gives a `run-action:0` entry, and clicking it runs the program (fake launcher). Then feed the program names from the settings document, and add the branch that calls the actions feature. |
| **N-3 (new)** | S1 | **Upload to the default image host fails out of the box.** The default image destination is Imgur. 11 OAuth destinations cannot connect without a key the user enters: Imgur, Gist, Dropbox, OneDrive, Box, bit.ly, Google Drive, YouTube, Google Cloud Storage, Flickr, Photobucket. | `CLIENT_REGISTRATIONS` holds only empty ids (`libs/http-codec/src/registrations.rs:19-31`, "This build ships no ids yet"). The default `ImageDestination` is `"Imgur"` (`libs/config/src/generated.rs:195`). An anonymous Imgur upload sends the empty client id (`libs/uploaders/src/destinations/image/imgur.rs:56`). `$TS` is the same (flow 10 §4, card P5-04b), so this is parity, but it is still the first thing a new user meets. | Owner decision: either register the app with each provider (P5-04b), or change the default image destination to one that needs no key. Either way, say this clearly in the UI. **NOT VERIFIED** by a real upload (needs the network). |
| FR-20 (03) | S2 | **A screenshots folder written with `%MyDocuments%` or as a relative path is used literally.** The variable is not replaced and a relative path is not anchored to a base folder. This applies to the global custom folder and to a workflow's own folder. | `features/domain/tasks/src/pipeline/image_steps.rs:160-163` says so in its comment. Watch folders (`watch-folders/src/commands.rs:38-51`) and actions already call `expand_folder_variables`. | Call `sx_config::paths::expand_folder_variables` in `save_folder_of`, and anchor a relative path as the original does (flow 06 §8). Red test first. |
| FR-23 (03) | S2 | **Auto-capture and scrolling-capture options are lost at restart.** | `features/domain/auto-capture/src/state.rs:30`: "the settings feature persists them later". There is no writer to the settings document. | Save them in the settings document, as FR-40 does for the tool options. The restart test must read the saved value back. |
| FR-30 (03) | S3 | **A custom FFmpeg path is ignored when devices are listed.** The microphone and camera lists come from the bundled or downloaded FFmpeg. | 03 §8.10 lists it as left open (not re-checked line by line). | Pass the saved path to the device catalog. |
| FR-61 / M-1 (03) | S2 | **A task thumbnail or a history item cannot be dragged out to Finder or another app.** | Not built (03 §8.10: "needs the owner's OK on the ADR and a hand trial"). | Owner OK on the ADR first, then a platform drag-source trait. |
| O-2 (03) | S3 | **10 task-menu entries are shown but disabled:** Upload, Download, Resize image, Delete remote, Shorten URL, Share URL, Google Lens, Bing visual search, Show QR code, OCR. | `task_menu.rs:19-30` `UNAVAILABLE_ACTIONS`. `$TS` has the same list (`PENDING_ACTIONS`), so this is parity. | Optional. Rust already has upload, QR, OCR and the shortener, so most entries need wiring only. |
| GAP (FR-70) | S3 | **The theme does not use the system accent colour or a custom accent colour.** | `xtask/settings-readers.allow`: `themeOptions.useSystemAccentColor` and `accentColorHex` are marked GAP. | Read the OS accent colour through `crates/platform`, then apply it in `ui-kit` theme. |
| Platform | S3 | **macOS has no Finder "Upload with ShareX" / "Edit with ShareX" entries and no `.sxcu` / `.sxie` file types.** **Scrolling capture runs on macOS only.** | Integration on macOS has only the login item and the two browser manifests (`features/domain/integration/src/os.rs:131-165`). Scrolling: `features/catalog/src/capabilities.rs` `full_if(mac)`. `$TS` also lacks the macOS integrations (flow 18 §3, §5). | Label as a platform limit in the UI, or add a card. Windows and Linux are not built or verified at all (01 §8). |
| G-3 (01) | ? | Personal folder chosen in the folder dialog: the E2E test times out. | Still red in the last run (03 §8.10). The cause is unknown: product or test. | Diagnose first. |
| G-5 (01) | ? | The background remover is proven only with a fake ML model. | No committed test runs the real ONNX Runtime. | Commit the real-runtime test (skip it with a message when the runtime is missing). |

**Closed since 01/03 (checked in code today):**

- **G-1:** a recording now carries its run's task settings to the file task (`features/domain/recording/src/commands.rs:880-885`, ADR 0023).
- **"Disable hotkeys on fullscreen":** the hotkeys feature checks it (`features/domain/hotkeys/src/commands.rs:318-337`).
- **URL download for URL upload:** the desktop implements it (`apps/desktop/src/upload_host.rs:266`).

## 2. Flow by flow

**Status** describes the code, judged by the flow's main steps.

- **Done**: every main step has working code.
- **Done, gaps**: the main path works and the listed parts do not.
- **Partial**: a main path does not work.

**E2E gaps** = flow scenarios (`FS-nn-xx`) with no tagged E2E test / all scenarios of the flow, from
`cargo xtask trace --side e2e`. A tag means only that a test names the id; it does not prove the test checks it well
(02 §2).

| # | Flow | Status | What is missing or weak | E2E gaps |
|---|---|---|---|---|
| 01 | App lifecycle | Done, gaps | Launch intents (G-2). Personal-folder E2E red (G-3). The Windows-only parts (run as administrator, session-end restart) are not built. | 4/13 (03 08 12 13) |
| 02 | Settings lifecycle | Done, gaps | `%Variables%` in the screenshots folder (FR-20). | 6/14 (03 04 05 07 10 12) |
| 03 | Hotkeys and workflows | Done | A workflow's own task settings travel with its task (FR-21; ADR 0023 is still *Proposed*). | 6/10 (01 02 04 06 07 10) |
| 04 | Job dispatch (81 jobs) | Done | Refused by platform on macOS: none. Window tools are *Partial* because macOS cannot restyle other apps' windows. | 0/3 |
| 05 | Capture | Done | Window capture and cursor need the macOS helper. | 5/14 (05 07 08 09 11) |
| 06 | Image task pipeline | Done, gaps | FR-20. All 22 after-capture steps have handlers (`tasks/src/pipeline/register.rs`). | 2/11 (05 08) |
| 07 | Task queue and completion | Done | "Disable notifications on fullscreen" is always off (O-3, same as `$TS`). | 1/10 (06) |
| 08 | Upload | Done, gaps | OAuth keys (N-3). `BufferSizePower` is not a setting (same as `$TS`). | 0/12 |
| 09 | Custom uploader | Done | — | 1/13 (09) |
| 10 | Destinations and OAuth | Done, gaps | 78 of 78 registered: 54 live, 21 not probed, 3 dead (Firebase Dynamic Links, StumbleUpon, Delicious). No OAuth client ids are shipped (N-3). | 1/12 (10) |
| 11 | Screen recording | Done, weakly tested | FFmpeg path in device listing (FR-30). | **10/12**; also 19 of 25 `F-REC` ids |
| 12 | Scrolling and auto capture | Done, gaps | Options not saved (FR-23). Scrolling capture on macOS only. | **5/5** |
| 13 | Watch folders | Done, untested end to end | — | **7/7** |
| 14 | Editor and image flows | Done | Drop on the editor and the video player now works (FR-60). Its visual suite needs a display at least 1200 px wide. | 1/14 (04) |
| 15 | Tools | Done, weakly tested | Background remover is proven only with a fake model (G-5). | 6/14 (05–10) |
| 16 | Notifications and task actions | Done, gaps | Run action (N-2). 10 disabled entries (O-2). | 0/7 |
| 17 | History | Done, gaps | Drag-out (FR-61). Two `history_image` E2E cases are red. | 1/10 (09) |
| 18 | CLI, native messaging, integration | **Partial** | Browser extension (N-1). Launch intents (G-2). No Finder services and no file types on macOS. | **11/12** (all but 05) |
| 19 | Main window and tray | Done, gaps | Drag-out (FR-61). The original's list view of the main window is missing: `$TS` lacks it too (flow 19 §1), and Rust does not label it. | 3/12 (04 05 08) |

**Core-functionality checklist (inventory), E2E gaps by area.** Count of ids with no tagged E2E test:

- `F-REC` 19
- `F-CAP` 14
- `F-SET` 9
- `F-APP` 8, `F-HK` 8, `F-INT` 8
- `F-PIPE` 7
- `F-UPD` 6
- `F-SCR` 5, `F-T` 5
- `F-WF` 4
- `F-UP` 3
- 1–2 each in the other areas

Screen ids (`S-…`) add 93 more; `S-TOOL` alone has 28.

## 3. Layout

| Check | Result | Source |
|---|---|---|
| Screen states with an Electron picture | 143 (286 pictures, dark and light) | `apps/desktop/tests/e2e/layout_parity/states.json` |
| Rust states the capture suite can open | 66 | same file, `capture: true` |
| Layout matches in both themes | **4** | `cargo xtask parity` today; `target/parity/report.json` |
| Same size, layout differs | 54. Every settings page is in this group; the main window, history and most tool windows too. | same |
| Window size differs | 12: `s-cap-03`, `s-cap-05`, `s-com-06`, `s-cu-01`, `s-dest-01`, `s-pin-01`, `s-shell-09`, `s-tool-02`, `s-tool-07`, `s-tool-12`, `s-tool-24`, `s-tool-25` | same |
| Not captured | 77: all editor states except `s-ed-01`, every recording and effects window, most common dialogs (`s-com-*`), the start screen (`s-new-*`) | same |
| Design kit | Done: fonts, buttons, toggles, sliders, the dialog model. Not done: tabs, menu, list rows, navigation rail, fields, focus halos, transitions, the window dialogs | 04 §1, §8 |

**What can go wrong with these numbers.**

- **The Rust pictures are older than the last commits.** They were captured on 2026-12-14 at 09:56, before `50d66b30`
  (20:34). So the "differs" counts may be slightly stale. Run `cargo xtask e2e --suite layout_parity`, then
  `cargo xtask parity`, on a display at least 1300 px wide.
- **The measure misses a lot.** It ignores icons, colours, text and controls smaller than 24 px (02 L-2, L-4).
- **It never fails a build.** `cargo xtask ci` does not run `parity` (02 L-1).

So the 4 matches are an upper bound. The owner has signed off none of them.

**What to do.**

1. Write the 77 missing openers.
2. Then fix screen by screen, starting with the 12 wrong window sizes (cheap: `crates/shell/src/kinds.rs`).
3. Finish design-kit phases S, FD and SF (03 design-kit audit §8), because they change every screen at once.
4. Gate `parity` in CI (02 P4).

## 4. Order of work

1. **Launch intents card (G-2 + N-1).** It unblocks the browser extension, "Open with" and `-AutoClose`, and turns two
   red E2E cases green.
2. **N-3 decision** (OAuth ids or another default destination). Without it, a fresh install cannot upload to its default
   host.
3. **N-2, FR-20, FR-23.** Small cards, each test-first.
4. **E2E for flows 11, 12, 13, 18.** These flows run in the real app but are mostly unproven there.
5. **Layout:** §3 "What to do".
6. FR-61 drag-out, after the owner's OK. Then the accent colour, then FR-30.

## 5. How this was checked

**Run today (macOS arm64):**

| Command | Output |
|---|---|
| `cargo xtask trace --verbose` | `trace (report, unit): 788 ids checked, 36 with gaps`. The 36 are ids with only a combined-card tag; `--enforce`, which `ci` runs, reports 0 (03 §8.10). |
| `cargo xtask trace --side e2e --verbose` | `trace (report, e2e): 788 ids checked, 267 with gaps`. Per-flow counts are in §2. |
| `cargo xtask parity` | `286 pictures measured: 154 not captured, 24 size differs, 2 size ok layout close, 98 size ok layout differs, 8 size ok layout ok`. These are counted per picture; §3 counts per state. |

**Code read (file:line in §1):**

- Job handlers: `PENDING` and the capability table.
- Pipeline step registry.
- `tasks.action` branches against the task-menu ids.
- `jobs.launch` intents and how the desktop consumes them.
- The native host, and who calls `libs/native-message`.
- OAuth registrations and the default destination.
- Destination registry (78 ids against the inventory: none missing).
- macOS integration adapters.
- Screenshots folder code.
- The settings-readers allow-list.
- Fullscreen hotkey suppression.

**Taken from the owner's run of today (03 §8.10), not re-run:**

- `cargo test --workspace`: 613 suites, 4921 passed, 0 failed, 8 ignored.
- `cargo xtask e2e`: 18 failed (17 known, 1 flake).

**NOT VERIFIED.** Nothing below was run in the real app.

| Item | How to see it |
|---|---|
| N-1 | Install the Chrome extension and the native host. Right-click an image ▸ Upload with ShareX. Expected now: no task. Automated: an E2E case that starts the app with `-NativeMessagingInput <fixture.json>`. |
| G-2 | `cargo xtask e2e --suite app_lifecycle` (the two command-line cases are red). |
| N-2 | Add an action in Task settings ▸ Actions. Right-click a task in the main window: no "Run action" entry. |
| N-3 | Fresh settings, capture with Upload on. Expected: Imgur refuses the request (no client id). Needs the network. |
| FR-20 | Settings ▸ Paths ▸ custom screenshots folder `%MyDocuments%/Shots`. Capture with Save: a folder literally named `%MyDocuments%` appears. |
| FR-23 | Change the auto-capture interval, then quit and start the app: the interval is back to 60 s. |
| Layout | `caffeinate -d cargo xtask e2e --suite layout_parity && cargo xtask parity`, on a display at least 1300 px wide, then review `target/parity/sheet.html`. |
| Windows, Linux | Not built here. |

## 6. Integration and E2E tests: do they cover every flow, function and screen?

Reviewed on the same commit (`fb16511a`). This section asks four questions:

1. Does every flow have a test that runs it?
2. Does every function have a test that would **fail if the function broke**?
3. Is every screen's layout checked against Electron?
4. Are every component, button and dialog checked?

### 6.0 Answer

**No to all four.** The tests are numerous and mostly honest: they drive the real app and check files, the clipboard
and HTTP requests. But they leave large holes.

- **Flows.** 70 of the 205 flow scenarios have no E2E test. Three flows are almost untested in the real app:
  - 12 scrolling and auto capture;
  - 13 watch folders: no test drops a file into a watched folder;
  - 18 command line and browser extension.
- **Functions.** `$TS` has 1,199 E2E cases. **323 of them, in 68 files, have no Rust suite at all.** 170 more are listed
  as not ported, and 56 rows did not run in the last run. Many tests also configure the app through a test-only command
  instead of the settings or the UI (§6.3 T-1). That is why the gaps in §1 pass every test.
- **Layout.** **No test fails when a screen looks different from Electron.**
  - The layout capture only takes pictures, and its measurement is not part of CI.
  - The 20 visual baselines are Rust pictures compared with Rust pictures.
- **Components, buttons, dialogs.**
  - About 10 shared controls are measured against the design CSS.
  - The settings pages are swept control by control.
  - The other windows are tested on their main path only: a test checks that a control exists and clicks the few
    controls the scenario needs.
  - 8 of 86 window kinds are never opened by any E2E test.

### 6.1 What the test layers are, and what each can prove

| Layer | Where | Size | Proves | Cannot prove |
|---|---|---|---|---|
| Unit and feature tests | `features/*/*/tests`, `libs/*/tests`, `crates/*/tests`, plus in-file `#[cfg(test)]` | 3,903 `#[test]` in the `tests` folders | Logic: plans, parsers, encoders, menus, commands with fakes | That the app wires them together |
| In-process UI tests (egui `Harness`) | 75 files in 27 features and `ui-kit` | about 700 tests (most: `tasks` 69, `tools-screen` 57, `editor` 51, `settings` 45) | A window draws its controls; a click gives the right action | The real app, the OS, the window frame, how it looks |
| Desktop integration (`wiring_*` and others) | `apps/desktop/tests/*.rs` | 244 tests in 45 files; 116 in the 18 `wiring_*` files | The real composition: what a setting in the document does to a feature (for example `wiring_image_settings.rs`: the image format saved in the document decides the file written) | The UI, the OS |
| E2E | `apps/desktop/tests/e2e/*.rs` | 140 files, 764 `#[test]`, 8 `#[ignore]`d; **30 files have 0 tests** | The real app over the control channel: clicks by accessibility id, keys, tray, fake hotkeys. Checks files, clipboard, mock HTTP, `History.db` | The real OS. Screen, clipboard, dialogs, hotkeys and FFmpeg are fakes. |
| Visual | `visual_*` suites, `apps/desktop/tests/e2e/visual/mac` | 20 screens with baselines | That a screen did not change since its baseline | That it matches Electron: the baselines are Rust pictures |
| Layout capture and measurement | `layout_parity.rs` plus `cargo xtask parity` | 66 of 143 states captured | A report of size, edges and text rows against the Electron pictures | Nothing fails: "a capture tool: no layout assertion"; not in `cargo xtask ci` (02 L-1) |
| Component checks | `crates/ui-kit/tests/kit_parity.rs` (19), `dialog_parity.rs` (9) | 28 tests | Size, padding, fill and focus of about 10 shared controls, against the design CSS values written out by hand | Controls not in the list (§6.4) |

### 6.2 Flows: how much each one is exercised in the real app

**E2E gaps** = scenarios with no tagged E2E test, out of all scenarios of the flow (`cargo xtask trace --side e2e`).
**`$TS` cases with no Rust suite** are counted from `E2E-REPORT.md`: one row per `$TS` file nobody ported, with that
file's `it(` / `test(` count.

| # | Flow | E2E gaps | `$TS` cases with no Rust suite | What is not exercised in the real app |
|---|---|---|---|---|
| 01 | App lifecycle | 4/13 | update-flow 8, cov-d-update 3, update-real-updater 1 | The update window (`UpdateMessage`) is never opened. Launch intents: 2 red tests. Login launch: 3 cases not ported. |
| 02 | Settings | 6/14 | — | Import wizard (3 cases) and import report: the e2e build cannot answer the folder dialog. 6 settings-lifecycle cases are not ported. |
| 03 | Hotkeys and workflows | 6/10 | — | Fullscreen suppression and registration failures (`w3_int_hotkeys`: 0 tests). 4 hotkey-settings rows did not run. |
| 04 | Job dispatch | 0/3 | — | Each of the 81 jobs is fired once (`w3_mac_jobs`: 81 pass, 8 not ported). The test checks that a window opens or a task starts, not the tool's result. |
| 05 | Capture | 5/14 | capture-windows 7, capture-flags 5, capture-warmup 1, region-capture-annotate 3, overlay-lazy-annotation 3 | Window and active-window capture; last region. Only full screen and monitor are tested in `capture_kinds`. The overlay has 32 tests. |
| 06 | Image pipeline | 2/11 | capture-effect-presets 3 | 4 of 28 flags have no E2E test (§6.3 T-4) |
| 07 | Queue and completion | 1/10 | — | Good: `task_completion` 11, `task_toast_actions` 20 |
| 08 | Upload | 0/12 | — | Good: mock HTTP for every entry point |
| 09 | Custom uploader | 1/13 | — | Good: `custom_uploader` 17 |
| 10 | Destinations and OAuth | 1/12 | visual-destinations 9 | The OAuth listener window is never opened. 8 destination suites run against a mock. |
| 11 | Recording | **10/12** | recording-options 17, cov-c-ffmpeg-options 11, recording 7, recorder-setup 2, ffmpeg-missing 3 | FFmpeg arguments for each option (codecs, GIF two-pass, audio sources); the recorder border. The bar and setup bar are tested (19). |
| 12 | Scrolling and auto capture | **5/5** | capture-scrolling 6, auto-capture-timing 3 | Stitching quality; the scroll border; auto-capture timing. 3 + 4 tests, mostly the hand-off to the pipeline. |
| 13 | Watch folders | **7/7** | watch-folders 5, watch-folders-timing 4, watch-folders-settings 2 | **Everything.** Only the settings rows are swept; no test drops a file into a watched folder. |
| 14 | Editor and image flows | 1/14 | editor-window-fit 1 | 8 editor visual tests fail on this display (it is narrower than 1200 px). The tool matrix has 11. |
| 15 | Tools | 6/14 | about 105: tools-data 9, image-tools 9, system-tools 9, tools-video 8, tool-windows 7, cov-a-* 34, w3-tools-* 45 | The background remover and Analyze only open; their main action never runs. Print options and Print preview are never driven (the one print case is `#[ignore]`d). |
| 16 | Notifications and task actions | 0/7 | — | Good, but the task menu test passes the program list itself (§6.3 T-1). |
| 17 | History | 1/10 | cov-d-history 3, visual-history 2 | Drag-out; 2 `history_image` cases fail |
| 18 | CLI, native messaging, integration | **11/12** | integration-cli 6, w3-int-integration 7, cov-c-import-integrations 3, w3-mac-integration 2 | Native messaging (no test at all), CLI verbs, login item, file types |
| 19 | Main window and tray | 3/12 | — | The actions toolbar and drop window (`shell_toolbar_drop`: 4 rows not run); start screen and onboarding |

### 6.3 Functions: would a test fail if the function broke?

| Id | Finding | Evidence | Effect | What to do |
|---|---|---|---|---|
| T-1 | **Tests set up state through test-only commands instead of the production path.** | 28 E2E files (103 call sites) replace the pipeline settings with `tasks.configure_pipeline` (`crates/e2e-client/src/pipeline.rs:124-133`). Captures start with `capture.fullscreen` and the flags in its params (`pipeline.rs:137-140`), not through a hotkey, the tray or a workflow. The task-menu unit test passes `action_names` itself (`features/domain/main-window/tests/task_menu.rs:158-160`); production passes `Vec::new()` (`ui/window.rs:304`). | The pipeline itself is well proven, but that settings, workflows and windows feed it is not. This is how N-2 and the earlier A-1/A-2 (03) passed every test. The 116 `wiring_*` tests close this for the image, upload, tool and recording settings only. | For each flow, at least one E2E case should start from the settings document or the UI, and have no test-only setup. Reserve `tasks.configure_pipeline` for fixtures that set the folder and name. |
| T-2 | **The open gaps of §1 are invisible to the tests.** | N-1: no native-messaging E2E or integration test. N-3: the mock HTTP tests supply their own keys. FR-20: `%MyDocuments%` is tested only for `PersonalPath.cfg` (`app_lifecycle`), not for the screenshots folder. FR-23: no restart test for auto-capture or scrolling options. Only G-2 has red tests. | A green CI run does not mean these flows work | Write each red case first, as §1 says |
| T-3 | **Some assertions are weaker than the test name.** | `the_resizer_resizes_the_listed_picture` checks only that the output starts with the PNG signature, never its new size (`tools_image_batch_windows.rs`). `the_watermark_switches_cards` never writes a picture. The background remover and Analyze tests only open the window (`tools_image_windows.rs`). `cov_e_navigation` asserts "more than ten" tools, not Electron's list. More in `E2E-REPORT.md` "Weak tests to review". | A tool that writes the wrong size, or no watermark, passes | Assert the result: picture size, the watermark pixels, the list equal to Electron's |
| T-4 | **4 of the 28 after-capture and after-upload flags have no E2E test.** | Grep of the flag names in `apps/desktop/tests/e2e`: `SendImageToPrinter`, `SaveImageToFileWithDialog`, `ScanQRCode` and `DoOCR` have 0 hits. They have unit tests (`features/domain/tasks/tests/image.rs:129` and others). | A broken hook between the pipeline and the printer, QR or OCR feature would not be seen | One E2E case per flag, with the printer, dialog and OCR fakes |
| T-5 | **The jobs are dispatched, not proven.** | `w3_mac_jobs` fires every job. For a tool, the test passes when its window opens. | A tool window that opens but does nothing passes | Per tool, the 105 unported `$TS` tool cases (§6.2, flow 15) |
| T-6 | **Empty suites and stale ignore reasons.** | 30 E2E files have 0 tests (list below). Some of their reasons are no longer true: `overlay_crash_recovery` says the region overlay "is not built", yet `capture_overlay` has 32 tests. `cov_c_toolbar` says the actions toolbar "no card has built yet", yet `shell_quick_windows` drives it. `#[ignore]` reasons that are now false: `pipeline_flows.rs:374` says PerformActions "is not wired" (it is: `apps/desktop/src/image_host.rs:179`); `editor_start_and_dialogs.rs:649` says the Print options window "is not built" (it is: `kinds.rs:135`). | Tests that could run today do not, and the report says "not ported" for working features | Recheck every empty file and every `#[ignore]` reason. Port or un-ignore what now has its window or hook. |
| T-7 | **The last full run is not green.** | `E2E-REPORT.md`: 1,237 rows, of which 924 pass, 19 fail, 238 have no Rust test and 56 did not run | — | 03 §8.10 lists the 18 failures and their causes |

The 30 E2E files with no test:

- **Stubs:** `checklist_page`, `common_dialogs`, `cov_c_onboarding`, `cov_c_toolbar`, `cov_d_dialogs`,
  `cov_d_empty_states`, `idle_release`, `import_wizard`, `login_launch`, `onboarding`, `overlay_crash_recovery`,
  `permission_toast`, `settings_appearance`, `settings_fanout`, `settings_secrets`, `shell_toolbar_drop`,
  `startup_features`, `task_grid_pictures`, `task_tiles`, `visual_common`, `visual_pipeline`, `visual_settings`,
  `w3_int_hotkeys`, `w3_int_launch`, `w3_int_settings`, `w3_mac_permissions`, `window_host_release`.
- **Shared helpers, not suites:** `history_support`, `settings_sweep`, `task_support`.

### 6.4 Layout, components, buttons and dialogs

| What | Checked? | Evidence | Gap |
|---|---|---|---|
| **Each window opens** | 78 of 86 window kinds are opened by at least one E2E test | Window kinds in `crates/shell/src/kinds.rs`, searched by kind id and root id in the E2E files | Never opened: Onboarding, OAuth listener, Update message, Print preview, Scroll border, Recorder border, Inspect picker, Import report |
| **Screen layout against Electron** | **No** | `layout_parity.rs` asserts only that each screen opened. `cargo xtask parity` writes a report and fails nothing. Today: 4 of 143 states match (§3). | A layout change, or a wrong layout, never turns CI red. Make `parity` a CI gate with an allow-list (02 P4), and write the 77 missing openers. |
| **Screen against its own past** | 20 screens: `s-cap-01`, `s-ed-01`…`08`, `s-fx-01`…`03`, `s-pin-01`…`03`, `s-shell-01`…`03`, `s-view-01` | Rust baselines in `apps/desktop/tests/e2e/visual/mac`; 3 `visual_shell` baselines await the owner's review; `visual_editor` (8) needs a display at least 1200 px wide | Settings, tools, pipeline, upload, history and the common dialogs have no baseline (`visual_settings`, `visual_pipeline`, `visual_common` are empty) |
| **Shared components** | Partly | `kit_parity` measures, against the design CSS: checkbox, card, text field, number field, select and button height, navigation rows, progress bar, slider, option cards and segmented control. `dialog_parity` checks the dialog card: geometry, border and shadow, Escape, scrim, focus, Tab. | Not measured: tabs, menu, list and table rows, radio, toggle switch, tooltip, toast, popup list, icon and toolbar buttons, colour swatches, scrollbars. These are also the design-kit phases not done (04 §8). |
| **Controls of each screen** | **Settings pages: yes.** Others: only what the scenario needs. | `settings_application_sweep` and `settings_task_sweep` open every page, compare every control with the page model, then change, save and restore each editable one (16 + 17 passing rows). Other windows: 43 E2E files check the controls they need with `test_ids_in` ("contains X"). The UI tests click controls one at a time. | No test compares a screen's full control list or order with Electron's. Weak spots: Print options and Print preview (no E2E), the background remover's actions, Analyze's Analyze/Copy/Reload, the monitor test's colour and pattern controls. A pointer, not a measure: 436 action variants in 55 UI action enums, of which only 143 are named by a unit or UI test. E2E clicks by id, so this undercounts. |
| **Buttons do what they say** | Mostly, on main paths | The 03 dummy-button sweep found 8 dead buttons; FR-10 fixed and tested them | The task menu's Run action (N-2) and the 10 disabled task-menu entries have no test that runs them |
| **Dialogs** | **Behaviour: yes. Look: shared card only.** | The in-window confirmation and popup cards: all 16 dialog ids are opened by an E2E or a UI test; the metadata and OCR-editor dialogs only by UI tests, and the RF-24 approval dialog through its button id `s-approve-allow`. Window-level dialogs: `pipeline_dialogs` 26, `interaction_dialogs` 3; `cov_d_dialogs` (10 cases) is empty. | Per-dialog width, heading and button order are not asserted (04 §7: "19 table-driven E2E cases not written"). No visual baseline for any common dialog. |

### 6.5 What to do, in order

1. **Make the gaps visible.** Write the red cases for §1 first: N-1 native messaging, the G-2 launch intents, N-2 Run
   action, FR-20, FR-23. Each case must start from the settings document or the UI (T-1).
2. **Recheck the empty and ignored tests (T-6).** This is cheap. At least the PerformActions and Print cases can run today.
3. **Port the missing `$TS` files**, largest risk first:
   - watch folders (11 cases);
   - recording options and FFmpeg options (28);
   - capture windows and flags (12);
   - integration and CLI (16);
   - tools (about 105);
   - update (12).
4. **Strengthen the weak assertions (T-3)**, and add E2E cases for the 4 flags of T-4.
5. **Layout gate.** Run `parity` in CI with an allow-list. Add openers for the 77 states and baselines for the screens
   that have none. Measure the components missing from `kit_parity` as each design-kit phase lands.

### 6.6 How this section was checked

**Counted today** (read-only scripts, kept in the session scratchpad and not committed):

| What | How |
|---|---|
| `#[test]` counts per file | `grep -c '#\[test\]'` |
| Window kinds against the E2E files | Each kind's id and root id from `crates/shell/src/kinds.rs`, searched in the E2E files |
| Dialog call sites and their ids | `git grep` of `confirm_dialog(`, `popup_dialog(` and `overlay_card(` |
| `E2E-REPORT.md` rows | Each table row classified by its macOS column and its "Ignored:" or "not ported" text |
| Case count of each unported `$TS` file | `git show 6f1119d1:<file>`, counting `it(` / `test(` lines |
| The 28 flag names | Searched in the E2E files and in the integration tests |
| Assertions of the suites quoted in T-3 | Read by hand |

**Tried and dropped.** An automatic sort of every E2E test into "drives the UI" and "calls a command" was tried. Shared
helpers made every test look like both, so it is not reported.

**Not run.** No test suite was run for this section. Pass and fail counts are the ones `E2E-REPORT.md` and 03 §8.10
record.
