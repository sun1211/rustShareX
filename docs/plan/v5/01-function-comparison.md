# v5 · 01 · Functions: old (Electron / ShareX) against new (Rust)

Reviewed on `rust_migrate` @ `72a10861`, macOS arm64, 2026-12-14. Documents only: no code, test or other document was changed.

**What this file does.** It takes every function of the old app and says whether the Rust app has it, how that was found, and what is missing. **Old** = the inventory `docs/review/sharex-functionality-inventory.md` (468 function ids `F-…`, the same as the `$TS` pin `6f1119d1`, the Electron app being ported) plus the 81 jobs. **New** = this repository. The E2E comparison is in [02](02-e2e-comparison.md).

## 0. Answer

Of **468** functions:

| Status | Count | Meaning |
|---|---|---|
| DONE | 327 | Code found; a unit test and an E2E test carry the id (`trace --side e2e` has no gap for it) and no E2E row of it is red. "Passes" is the Rust report's own entry; I did not re-run it. |
| DONE (unit only) | 86 | Code found and unit-tested; **no E2E test names it**, so it is not proven in the real app. |
| DONE (E2E only) | 2 | An E2E test passes; no unit test carries the id. |
| DONE (no test names it) | 1 | Code found by reading; no test carries the id. |
| DONE (dead service) | 3 | Built and tested against a mock; the real service no longer exists. |
| PARTIAL | 33 | Part works; the missing part is in the last column. |
| FAILING | 3 | An E2E test of it is red. |
| NOT DONE | 2 | Not built, or built but never reached. |
| NOT DONE (macOS) | 2 | Not built on macOS; Windows/Linux code exists but was not run. |
| PLATFORM | 3 | Windows-only function; not built or run here. |
| NOT VERIFIED | 2 | I could not confirm it from code or tests. |
| OUT OF SCOPE | 4 | Excluded by owner decision D11. |
| **Total** | **468** | |

**42 functions are not DONE** (PARTIAL, FAILING, NOT DONE or NOT VERIFIED), and 7 more are platform-only or out of scope. The ones that matter most are in §1. **87 functions are DONE in code but have no passing E2E test** (§2.0), so "done" there rests on unit tests.

**How the status was decided.** For every id I looked up (a) the tests that carry its `Covers: [F-…]` tag in the Rust tree (`scan` of 2,001 `.rs` files), (b) the Rust E2E report rows that name it, and (c) `cargo xtask trace --side e2e` (`788 ids checked, 267 with gaps`). Then I read the code for every id that I list as PARTIAL, FAILING or NOT DONE (file:line given). **A tag means a test names the id, not that the test is strong**; I did not read all 468 implementations. Where the table says DONE, trust it as far as the named tests go.

## 1. Functions that are not done (what is missing)

Most severe first. S1 = a main function fails; S2 = a visible control does nothing or a screen is wrong; S3 = smaller or platform-limited.

| Id | Old function | Status | Sev | What is missing (with evidence) |
|---|---|---|---|---|
| F-APP-17 | `-AutoClose` exits when queue idle | FAILING | S1 | Two E2E rows are red (`app-lifecycle`): `a file named on the command line is uploaded when the app starts` and `a file named with auto close … is uploaded then the app ends`. Cause: the `upload-file` launch intent is deferred (`features/domain/jobs/src/commands.rs:508`). |
| F-CU-12 | OAuth 2 loopback with state + PKCE, success page (Google Drive, YouTube, GCS) | PARTIAL | S1 | The OAuth flow is built, but the app ships no client id (`libs/http-codec/src/registrations.rs:19-31`: every row is `ClientRegistration::empty()`), so nothing connects until the user enters their own key. Same in `$TS` (parity). |
| F-DST-001 | Image `image:Imgur` (Imgur) | PARTIAL | S1 | The OAuth flow is built, but the app ships no client id (`libs/http-codec/src/registrations.rs:19-31`: every row is `ClientRegistration::empty()`), so nothing connects until the user enters their own key. Same in `$TS` (parity). Imgur is the default image destination, so a fresh install cannot upload its first capture. |
| F-FX-05 | `.sxie` import (extract assets, open preset window, offer enabling effects) with the path, size and… | PARTIAL | S1 | Opening a `.sxie` from the command line or by double-click is deferred (`import-image-effect`, `jobs/src/commands.rs:505`). The in-app import has tagged unit tests (not re-read). |
| F-HK-13 | Use workflow settings for CLI uploads `-task <workflow description>` (exact, case-sensitive; bare p… | PARTIAL | S1 | `-task <workflow>` is read, but with a bare file the `upload-file` launch intent is deferred (`jobs/src/commands.rs:508`), so the file is not uploaded. E2E rows `task uploads a bare file with the settings of the named workflow` and `task before the bare file applies to it` are not run. |
| F-INT-02 | Runtime commands (-CustomUploader, -ImageEffect, -<Job> [file], -workflow, -task, -NativeMessagingI… | PARTIAL | S1 | `-CustomUploader` works (`app.rs` `run_command_line`). `-ImageEffect`, a bare path or URL, `-<Job> <file>` and `-NativeMessagingInput` are put on the `deferred` list and never run (`jobs/src/commands.rs:505-508`; `app.rs:1107` says `the other launch intents stay deferred`). |
| F-INT-03 | Native messaging host + 5 actions + default (data URL images) | NOT DONE | S1 | The native host saves the message and starts the app with `-NativeMessagingInput <file>`, but the app files it as deferred and never runs it (`jobs/src/commands.rs:506`). `handle_native_messaging_input` and `plan_native_message` are called only by tests. No E2E test exists. |
| F-APP-03 | Forwarded args wait for readiness (5 s timeout) and pause during settings reload | PARTIAL | S3 | Arguments of a second launch are queued and run on the first frame (`apps/desktop/src/lib.rs:615-619`). The 5 s limit and the pause during a settings reload were not found. No test names it. |
| F-APP-04 | Re-launch with no args re-shows tray icon and activates main window | PARTIAL | S3 | A launch with no arguments shows the window (`app.rs:96`, `should_activate_for_second_launch`), but the code comment says `the tray refresh stays out`: the tray icon is not re-shown. No test names it. |
| F-APP-06 | `PersonalPath.cfg` migration from LocalAppData; edit from settings | FAILING | S2 | E2E `personal folder chosen in the folder dialog is stored and the dialog says to restart` is red; cause unknown (product or test). The dialog answer hook exists (`platform.fake.dialogs.answer`, kind `folder`). |
| F-APP-15 | Exit: stop tasks, close windows, save settings synchronously, close history | NOT VERIFIED | S3 | `Quit ShareX` ends the app with code 0 (E2E pass). The save-on-exit code was not located by grep, and the E2E row `exit saves the settings synchronously even though the async …` is not run. |
| F-APP-18 | OS session end: register restart `-silent`, run close sequence | NOT DONE | S3 | No code found (grep for session end / restart manager). The E2E row `the end of the os session runs the close sequence` is not run. The original uses the Windows Restart Manager; macOS and Linux were to be best-effort. |
| F-AUTO-01 | Auto capture window (region, repeat, minimize, wait uploads) | PARTIAL | S2 | Options are not saved across a restart (`features/domain/auto-capture/src/state.rs:30`: `the settings feature persists them later`). |
| F-CU-03 | Import sources: file open/association, CLI `-CustomUploader`, drag-drop, clipboard, URL | PARTIAL | S3 | Import by `-CustomUploader` works; the `.sxcu` file association is not registered on macOS (F-INT-09). Drag-drop, clipboard and URL sources were not re-checked. |
| F-CU-13 | Token refresh before upload | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-14 | OAuth 1.0a with verifier paste (Flickr, Photobucket) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-15 | Google OAuth (Drive, YouTube, GCS) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-19 | OAuth 2 paste-code via the callback page (OneDrive with PKCE, Box, Dropbox, Gist, bit.ly; refresh o… | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-20 | OAuth 2 PIN grant (Imgur), refresh and retry on invalid token | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-003 | Image `image:Flickr` (FlickrUploader) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-004 | Image `image:Photobucket` (Photobucket) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-013 | Text `text:Gist` (GitHubGist) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-021 | File `file:Dropbox` (Dropbox) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-023 | File `file:OneDrive` (OneDrive) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-024 | File `file:GoogleDrive` (GoogleDrive) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-026 | File `file:Box` (Box) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-029 | File `file:GoogleCloudStorage` (GoogleCloudStorage) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-048 | File `file:YouTube` (YouTube) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-052 | Shortener `shortener:BITLY` (BitlyURLShortener) | PARTIAL | S3 | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-HIST-11 | Image history grid, auto load more, missing-file filter, images only | FAILING | S3 | Red E2E rows: `history-image: thumbnail size and header position change the tiles and are stored`; `history-image: tiles have a header on top a play badge a star and a placeholder for a missing file`. |
| F-INT-05 | Explorer "Upload with ShareX" (files, folders) | NOT DONE (macOS) | S3 | No Finder entry on macOS: the macOS branch registers only the login item and the two browser manifests (`features/domain/integration/src/os.rs:131-165`). Windows and Linux code exists and was not run. `$TS` also lacks it (`docs/flow/18-cli-native-messaging-integration.md:203`: `macOS has no handler adapter yet`). |
| F-INT-06 | "Edit with ShareX" for images | NOT DONE (macOS) | S3 | No Finder entry on macOS: the macOS branch registers only the login item and the two browser manifests (`features/domain/integration/src/os.rs:131-165`). Windows and Linux code exists and was not run. `$TS` also lacks it (`docs/flow/18-cli-native-messaging-integration.md:203`: `macOS has no handler adapter yet`). |
| F-INT-09 | `.sxcu` / `.sxie` associations (+ re-register missing at startup, except portable) | PARTIAL | S3 | `.sxcu` and `.sxie` file types are not registered on macOS (`os.rs:131-165` has no handler adapter; flow 18 line 203 says the same of `$TS`); Windows and Linux code exists and was not run. |
| F-PIPE-28 | Screenshots folder: override, custom + secondary path, subfolder patterns (window variant) | PARTIAL | S2 | A screenshots folder written as `%MyDocuments%/Shots` or as a relative path is used literally (`features/domain/tasks/src/pipeline/image_steps.rs:160-163`: `which is not done here`). |
| F-REC-14 | Sources (screen grab, devices), user args | PARTIAL | S3 | A custom FFmpeg path is ignored when the microphone and camera lists are built (v4/05 FR-30; not re-read in v5). |
| F-SCR-06 | Result preview, Upload / Copy, auto upload, options, help | PARTIAL | S2 | Options are not saved across a restart (same as F-AUTO-01). Scrolling capture runs on macOS only (`features/catalog/src/capabilities.rs:104`). |
| F-T-17 | Background remover: user-supplied models folder, refresh, guide, device Auto/GPU/CPU, remove, save/… | NOT VERIFIED | S3 | Unit tests pass with a fake ML model; no committed test runs the real ONNX runtime (v4/05 G-5). |
| F-TASK-27 | Task other actions (preview, errors, stop, re-upload, download, edit, trim video/GIF, beautify, eff… | PARTIAL | S2 | The `Run action ▸` submenu never shows (`main-window/src/ui/window.rs:304`: `action_names: Vec::new()`; `tasks/src/commands.rs:1706` has no `run-action` branch). 10 entries are shown disabled: upload, download, resize-image, delete-remote, shorten-url, share-url, lens-search, bing-search, show-qr, ocr (`features/domain/main-window/src/task_menu.rs:18-29`; the comment there says they are `$TS` `PENDING_ACTIONS`, so `$TS` has the same list). |
| F-TASK-29 | Drag thumbnails out to other apps; drag onto another to combine | PARTIAL | S2 | Dragging a thumbnail out to another app: no code starts an OS file drag (grep for drag sources finds only the window-move `StartDrag` of the pin and actions-toolbar windows). E2E row `dragging a tile starts an os file drag of its file` is not run. Dropping one tile on another to combine now has a handler; its E2E row is `NOT RE-RUN`. |
| F-THEME-01 | Theme options (system/light/dark, accent, system accent) | PARTIAL | S2 | System accent and custom accent colour are saved and shown but nothing reads them (`xtask/settings-readers.allow`: `themeOptions.useSystemAccentColor # GAP`, `themeOptions.accentColorHex # GAP`). |
| F-UI-08 | Task list view and thumbnail view | PARTIAL | S2 | Thumbnail view only. The original's list view of the main window is missing (`$TS` lacks it too: `docs/flow/19-main-window-and-tray.md:119` says `Status: not implemented yet for the list view`). |
| F-UP-26 | Buffer size (`BufferSizePower`), progress | PARTIAL | S3 | `BufferSizePower` is not a Rust setting (`settings-readers.allow`: `bufferSizePower # PARITY`); the original has it. Progress is shown. |

Also not done, but not a function id: **layout.** Of 143 Electron screen states only 4 match the Rust screen in both themes (`cargo xtask parity` on 2026-12-14 09:56, from v4/05 §3; not re-run). The spec is `docs/design/`; this is S2 for every screen.

Not gaps: the inventory §22 rows Q1-Q15 are open proposals, not functions. Windows-only items are under PLATFORM.

## 2. All 468 functions

Columns: **Status** (§0); **New (where · tests)** = the Rust modules whose unit tests carry the id, the number of tagged unit tests, and the E2E rows of the Rust report that name it (pass / red / not run); **Missing** = empty when DONE.

### 2.0 DONE (unit only): code found, no E2E test

87 ids: F-APP-08, F-APP-10, F-APP-13, F-APP-16, F-APP-22, F-SET-02, F-SET-03, F-SET-04, F-SET-09, F-SET-10, F-SET-11, F-SET-17, F-SET-18, F-SET-19, F-HK-02, F-HK-03, F-HK-04, F-HK-05, F-HK-06, F-HK-12, F-HK-14, F-CAP-04, F-CAP-05, F-CAP-07, F-CAP-08, F-CAP-09, F-CAP-10, F-CAP-11, F-CAP-12, F-CAP-14, F-CAP-15, F-CAP-16, F-CAP-19, F-CAP-20, F-RGN-02, F-RGN-22, F-PIPE-11, F-PIPE-13, F-PIPE-15, F-PIPE-20, F-PIPE-21, F-PIPE-22, F-PIPE-31, F-UP-19, F-UP-23, F-UP-38, F-REC-05, F-REC-06, F-REC-07, F-REC-11, F-REC-12, F-REC-13, F-REC-15, F-REC-16, F-REC-17, F-REC-18, F-REC-19, F-REC-20, F-REC-23, F-REC-24, F-REC-25, F-SCR-02, F-SCR-03, F-SCR-04, F-SCR-05, F-AUTO-03, F-WF-01, F-WF-02, F-WF-03, F-WF-05, F-T-03, F-T-07, F-T-22, F-T-23, F-T-32, F-INT-04, F-INT-08, F-INT-10, F-INT-13, F-UI-11, F-L10N-01, F-UPD-01, F-UPD-02, F-UPD-03, F-UPD-06, F-UPD-07, F-UPD-08.


### 2.1. App lifecycle, system policies, logging (22)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-APP-01 | Startup sequence (diagnostics, CLI parse, policies, personal folder, single instance, folders, settings, language, clea… | DONE | `crates/shell`, `features/domain/capture`, `crates/ui-kit` · unit 93; E2E 4 pass / 4 not run | E2E row not run: `reset empties the clipboard and the logs` — needs the clipboard and the shell, toast and sound logs (fakes of B-7 and later) (+3 more) |
| F-APP-02 | Single instance with argument forwarding over a pipe; `-multi` bypass | DONE (E2E only) | — · no unit test; E2E 6 pass / 1 not run | No unit test carries the id. E2E row not run: `silent starts hidden with tray and hotkeys a second launch forwards an` — needs the tray and window state fakes, the default hotkeys (B-18) and the region overlay |
| F-APP-03 | Forwarded args wait for readiness (5 s timeout) and pause during settings reload | PARTIAL | — · no unit test; E2E 0 pass / 1 not run | Arguments of a second launch are queued and run on the first frame (`apps/desktop/src/lib.rs:615-619`). The 5 s limit and the pause during a settings reload were not found. No test names it. |
| F-APP-04 | Re-launch with no args re-shows tray icon and activates main window | PARTIAL | — · no unit test; E2E 0 pass / 1 not run | A launch with no arguments shows the window (`app.rs:96`, `should_activate_for_second_launch`), but the code comment says `the tray refresh stays out`: the tray icon is not re-shown. No test names it. |
| F-APP-05 | Personal folder: sandbox / portable flag / `Portable` file / policy / `PersonalPath.cfg` / Documents | DONE | `libs/config` · unit 14; E2E 12 pass |  |
| F-APP-06 | `PersonalPath.cfg` migration from LocalAppData; edit from settings | FAILING | `libs/config` · unit 3; E2E 0 pass / 1 red / 2 not run | E2E `personal folder chosen in the folder dialog is stored and the dialog says to restart` is red; cause unknown (product or test). The dialog answer hook exists (`platform.fake.dialogs.answer`, kind `folder`). |
| F-APP-07 | Sandbox mode (nothing persisted, no history) | DONE | `features/core/settings`, `libs/config` · unit 2; E2E 1 pass |  |
| F-APP-08 | System policies: DisableUpdateCheck, DisableUpload, DisableLogging, PersonalPath | DONE (unit only) | `libs/config` · unit 4; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `disable upload disable update check and disable logging policies` — needs the policy source (SHAREX_E2E_POLICIES) and the settings screens |
| F-APP-09 | Start screen (first run, "don't show again") | DONE | `crates/shell` · unit 3; E2E 3 pass / 1 not run | E2E row not run: `the run at startup switch reads and changes the startup integration` — the switch is disabled: the e2e build does not swap in the fake OS integration (`SHAREX_E2E_FAKE_INTEGRATION` |
| F-APP-10 | Hidden hotkey host + tray created before main window | DONE (unit only) | `apps/desktop` · unit 2; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `silent starts hidden with tray and hotkeys a second launch forwards an` — needs the tray and window state fakes, the default hotkeys (B-18) and the region overlay |
| F-APP-11 | Show main window unless silent + tray (never invisible without tray) | DONE | `apps/desktop` · unit 1; E2E 1 pass |  |
| F-APP-12 | Mouse highlighter auto-activate at startup | DONE | `features/domain/tools-screen` · unit 9; E2E 9 pass / 1 not run | E2E row not run: `autoactivate starts the highlighting with sharex one overlay per displ` — needs the mouse highlighter overlay: B-44 |
| F-APP-13 | Actions toolbar at startup | DONE (unit only) | `features/domain/actions-toolbar` · unit 6; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `opens the strip when actionstoolbarrunatstartup is on and stays closed` — toolbar not built (R9-07) |
| F-APP-14 | Apply runtime settings (proxy, clipboard options, EXIF rotate, browser path, dev mode, tray, updates) | DONE | `apps/desktop`, `libs/config`, `features/core/recent` · unit 13; E2E 4 pass / 1 not run | E2E row not run: `disable hotkeys unregisters the workflow hotkeys and re enabling regis` — the app does not re-register hotkeys after a DisableHotkeys edit (the saved flag changes, the registered set d |
| F-APP-15 | Exit: stop tasks, close windows, save settings synchronously, close history | NOT VERIFIED | — · no unit test; E2E 1 pass / 1 not run | `Quit ShareX` ends the app with code 0 (E2E pass). The save-on-exit code was not located by grep, and the E2E row `exit saves the settings synchronously even though the async …` is not run. |
| F-APP-16 | Exit while recording → ask to abort, do not exit | DONE (unit only) | `features/domain/recording` · unit 1; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-APP-17 | `-AutoClose` exits when queue idle | FAILING | `features/domain/tasks` · unit 1; E2E 5 pass / 2 red | Two E2E rows are red (`app-lifecycle`): `a file named on the command line is uploaded when the app starts` and `a file named with auto close … is uploaded then the app ends`. Cause: the `upload-file` launch intent is deferred (`features/domain/jobs/src/commands.rs:508`). |
| F-APP-18 | OS session end: register restart `-silent`, run close sequence | NOT DONE | — · no unit test; E2E 0 pass / 1 not run | No code found (grep for session end / restart manager). The E2E row `the end of the os session runs the close sequence` is not run. The original uses the Windows Restart Manager; macOS and Linux were to be best-effort. |
| F-APP-19 | Restart / restart as administrator (tray) | DONE | `features/core/settings`, `crates/shell`, `libs/menu-model` · unit 4; E2E 3 pass | `Restart` works; `restart as administrator` is Windows-only and was not built here. |
| F-APP-20 | Main window close hides to tray, first-time balloon | DONE | `crates/ui-kit`, `libs/menu-model` · unit 2; E2E 4 pass |  |
| F-APP-21 | Monthly log file `Logs/ShareX-Log-yyyy-MM.txt`; debug log window (copy, upload with warning) | DONE | `features/core/logs`, `features/core/notifications`, `apps/desktop` · unit 12; E2E 1 pass / 2 not run | E2E row not run: `the log goes to logs sharex log yyyy mm txt one file per month` — covered by the log_file suite for the file name; the month rollover needs the clock fake (+1 more) |
| F-APP-22 | Settings save failure toast with antivirus/Controlled Folder Access hint | DONE (unit only) | `features/core/settings` · unit 1; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `an unwritable settings folder shows the failed to save settings toast ` — needs the toast tree of a settings save failure (hint `antivirus-or-folder-access`): B-30 |

### 2.2. Settings and data files (20)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-SET-01 | `ApplicationConfig.json` (every key) | DONE | `libs/config`, `apps/desktop`, `features/catalog/tests` · unit 22; E2E 1 pass |  |
| F-SET-02 | `HotkeysConfig.json` workflows | DONE (unit only) | `libs/config`, `features/core/settings` · unit 5; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `fs 02 10 f set 04 f set 02 the custom hotkeys folder is loaded and sav` — needs the hotkey settings document written by the app: B-17 |
| F-SET-03 | `UploadersConfig.json` (+ machine-specific `UploadersConfig-<machine>.json` copy-on-first-use) | DONE (unit only) | `libs/config`, `apps/cli`, `features/core/settings` · unit 14; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `fs 02 05 f set 03 usemachinespecificuploadersconfig uploadersconfig ma` — needs the machine name of the e2e platform: B-29 |
| F-SET-04 | Custom folders for uploaders/hotkeys config (`CustomUploadersConfigPath`, `CustomHotkeysConfigPath`) | DONE (unit only) | `features/core/settings` · unit 1; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `fs 02 10 f set 04 f set 02 the custom hotkeys folder is loaded and sav` — needs the hotkey settings document written by the app: B-17 |
| F-SET-05 | Background loading of uploaders/hotkeys config with wait handles | DONE | `xtask/src`, `features/core/settings` · unit 2; E2E 0 pass |  |
| F-SET-06 | Load fallback chain: file → `.temp` → per-save backup → newest weekly backup → defaults | DONE | `features/core/settings`, `libs/config` · unit 7; E2E 1 pass |  |
| F-SET-07 | Tolerant deserialization (bad enum value → default per property) | DONE | `libs/config`, `libs/sharex-json`, `features/core/settings` · unit 12; E2E 0 pass |  |
| F-SET-08 | First-run / upgrade detection by `ApplicationVersion` | DONE | `features/core/settings`, `libs/config` · unit 5; E2E 1 pass |  |
| F-SET-09 | Upgrade migrations (14.1.2, 15.0.1, 16.0.2) and policy-based stripping of upload | DONE (unit only) | `libs/config`, `features/core/settings` · unit 6; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `disable upload disable update check and disable logging policies` — needs the policy source (SHAREX_E2E_POLICIES) and the settings screens |
| F-SET-10 | Atomic save via temp + JSON verify + replace with per-save backup | DONE (unit only) | `features/core/settings` · unit 2; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `fs 02 03 f set 10 f set 11 saves go through a temp file and keep a per` — needs the backup naming of the settings store checked end to end: B-16 follow-up |
| F-SET-11 | Weekly backups `Backup/<name>-yyyy-Www.json` | DONE (unit only) | `libs/config`, `features/core/settings` · unit 4; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `fs 02 03 f set 10 f set 11 saves go through a temp file and keep a per` — needs the backup naming of the settings store checked end to end: B-16 follow-up |
| F-SET-12 | HotkeysConfig cleanup (store only overridden sections) | DONE | `libs/config`, `features/core/settings` · unit 4; E2E 0 pass |  |
| F-SET-13 | Save triggers: settings windows, after task when idle, recorder bar, highlighter, exit | DONE | `features/core/settings`, `crates/shell`, `libs/settings-model` · unit 8; E2E 1 pass / 1 not run | E2E row not run: `an unrelated change costs no encryption and no write of the secrets fi` — needs the secure store counters as a control hook (`platform.fake.secrets.counts`): B-19 follow-up |
| F-SET-14 | Export `.sxb` (configs, optional History.db) | DONE | `features/core/settings`, `apps/desktop`, `features/domain/tasks` · unit 19; E2E 12 pass / 1 red / 2 not run | The red row that carries this id is the personal-folder dialog (see F-APP-06), not the export. Export rows with a password pass; `an encrypted export with history imports back…` is not run (needs a native file dialog answer hook). |
| F-SET-15 | Import `.sxb` (json/xml entries only, 1 GB cap) + reload | DONE | `features/core/settings`, `libs/config`, `libs/zip-safe` · unit 24; E2E 2 pass / 3 not run | E2E row not run: `an encrypted export with history imports back the form asks for the pa` — needs a native file dialog answer hook and a password-encrypted export (R5-13 gap): B-19 follow-up (+2 more) |
| F-SET-16 | Reset settings (delete files, reload defaults) | DONE | `features/core/settings` · unit 5; E2E 1 pass |  |
| F-SET-17 | Startup cleanup: temp folder, backups and logs keep-count | DONE (unit only) | `libs/config`, `features/core/settings` · unit 4; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `fs 02 07 f set 17 the temp folder is deleted and only the newest n bac` — needs the start-up cleanup run on the seeded folder: B-16 follow-up |
| F-SET-18 | `History.json` → `History.db` migration | DONE (unit only) | `features/domain/history` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-SET-19 | DPAPI-encrypted secret fields | DONE (unit only) | `libs/config`, `features/core/settings`, `libs/sharex-json` · unit 16; E2E 0 pass / 2 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `an unrelated change costs no encryption and no write of the secrets fi` — needs the secure store counters as a control hook (`platform.fake.secrets.counts`): B-19 follow-up (+1 more) DPAPI decrypt is Windows-only. |
| F-SET-20 | Import an existing ShareX installation (rebuild feature) | DONE | `features/core/settings` · unit 22; E2E 0 pass / 3 not run | E2E row not run: `lists the steps explains a folder without settings and an unreadable o` — needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up (+2 more) |

### 2.3. Workflows and hotkeys (14)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-HK-01 | Workflow = job + hotkey + task settings + description | DONE | `libs/config`, `libs/pipeline-plan` · unit 8; E2E 2 pass |  |
| F-HK-02 | Effective ("safe") task settings per section `UseDefault*` | DONE (unit only) | `libs/config`, `features/domain/workflows` · unit 8; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `a workflow with overridden after capture tasks uses them when its hotk` — needs the workflow editing flow and a capture through the hotkey: B-15 (pipeline and tasks E2E) |
| F-HK-03 | Register all hotkeys; status Registered / Failed / NotConfigured | DONE (unit only) | `features/domain/hotkeys`, `libs/hotkeys-model` · unit 3; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `pressing a registered accelerator runs its workflow` — needs the default hotkeys wired to workflows (B-18) and the press_accelerator helper |
| F-HK-04 | Failed hotkeys message (suppressed by `-NoHotkeys`) | DONE (unit only) | `features/domain/hotkeys` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-HK-05 | Disable/enable all hotkeys (keeps the DisableHotkeys workflow) + toast | DONE (unit only) | `apps/desktop`, `features/domain/hotkeys` · unit 16; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-HK-06 | Ignore hotkeys while active window is fullscreen | DONE (unit only) | `features/domain/hotkeys` · unit 1; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-HK-07 | Hotkey repeat limit (`HotkeyRepeatLimit` ms, ≥ 200) | DONE | `features/domain/hotkeys`, `libs/config` · unit 2; E2E 1 pass |  |
| F-HK-08 | Ignore hotkeys while recording a new hotkey | DONE | `libs/hotkeys-model`, `features/domain/hotkeys` · unit 8; E2E 0 pass |  |
| F-HK-09 | Hotkey settings window: add, remove, duplicate, move, change job, edit task settings, record, clear, reset | DONE | `features/domain/workflows`, `features/catalog/tests`, `features/domain/hotkeys` · unit 17; E2E 0 pass |  |
| F-HK-10 | Default workflows (PrtSc family) | DONE | `libs/hotkeys-model`, `libs/config`, `features/domain/hotkeys` · unit 20; E2E 0 pass |  |
| F-HK-11 | Workflows menu (main + tray), only-show-edited option, "add workflows" entry | DONE | `libs/config`, `features/domain/workflows` · unit 3; E2E 0 pass |  |
| F-HK-12 | Run workflow from CLI `-workflow` | DONE (unit only) | `features/domain/workflows`, `libs/config` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-HK-13 | Use workflow settings for CLI uploads `-task <workflow description>` (exact, case-sensitive; bare paths/URLs only) | PARTIAL | `apps/cli`, `features/domain/workflows`, `libs/config` · unit 6; E2E 0 pass | `-task <workflow>` is read, but with a bare file the `upload-file` launch intent is deferred (`jobs/src/commands.rs:508`), so the file is not uploaded. E2E rows `task uploads a bare file with the settings of the named workflow` and `task before the bare file applies to it` are not run. |
| F-HK-14 | Workflows can own watch folders | DONE (unit only) | `features/domain/watch-folders`, `features/domain/workflows` · unit 3; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |

### 2.5. Capture (20)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-CAP-01 | Screenshot delay (0–5 s presets, decimal setting) | DONE | `features/domain/capture`, `features/catalog/tests`, `features/domain/main-window` · unit 18; E2E 2 pass / 3 not run | E2E row not run: `a real fullscreen capture saves a file or reports the missing permissi` — Real macOS capture, no fake: a file is saved (Screen Recording granted) or the permission toast shows. Ignored (+2 more) |
| F-CAP-02 | Close active toast before capture (`ToastWindowAutoHide`) | DONE | `features/domain/capture` · unit 1; E2E 2 pass / 6 not run | E2E row not run: `a screenshot without screen recording says what is missing clicking th` — needs the toast tree and click action of a failed capture: B-30 (+5 more) |
| F-CAP-03 | Hide desktop icons during capture | PLATFORM | `features/domain/capture` · unit 3; E2E 1 pass | Windows-only in the original. Code is tagged, but it was not built or run on Windows here; nothing on macOS. |
| F-CAP-04 | Hide main window during capture from main window menus | DONE (unit only) | `features/domain/capture` · unit 3; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-05 | Capture sound | DONE (unit only) | `features/domain/capture` · unit 5; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-06 | Fullscreen (virtual screen) | DONE | `features/domain/capture`, `crates/platform`, `libs/stitching` · unit 20; E2E 0 pass |  |
| F-CAP-07 | Monitor by index (menu) | DONE (unit only) | `features/domain/capture` · unit 6; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-08 | Active monitor | DONE (unit only) | `features/domain/capture` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-09 | Window from list (restore/activate) | DONE (unit only) | `crates/platform`, `features/domain/capture` · unit 3; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-10 | Active window | DONE (unit only) | `features/domain/capture` · unit 8; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-11 | Custom window by title | DONE (unit only) | `features/domain/capture` · unit 1; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-12 | Custom region rectangle | DONE (unit only) | `features/domain/capture` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-13 | Last region (in memory; overlay when none) | DONE | `features/domain/capture` · unit 2; E2E 0 pass |  |
| F-CAP-14 | Show cursor in capture | DONE (unit only) | `crates/platform`, `features/domain/capture`, `features/catalog/tests` · unit 19; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-15 | Client-area window capture | DONE (unit only) | `crates/platform` · unit 1; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-16 | Transparent window capture (white/black alpha reconstruction) + shadow | DONE (unit only) | `libs/capture-math` · unit 9; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). Windows algorithm; macOS uses native window alpha. |
| F-CAP-17 | Auto-hide taskbar when it intersects the window | PLATFORM | `crates/platform`, `features/domain/capture` · unit 2; E2E 0 pass | Windows-only in the original. Code is tagged, but it was not built or run on Windows here; nothing on macOS. |
| F-CAP-18 | HDR → SDR color correction | OUT OF SCOPE | — · no unit test; E2E 0 pass | Decision D11 (`xtask/src/trace/mod.rs` `PRE_EXEMPT`); no Rust code is expected. |
| F-CAP-19 | Metadata: window title, process name (name patterns, tags) | DONE (unit only) | `crates/platform` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-CAP-20 | `ImageEffectOnlyRegionCapture`, skip annotate after overlay annotation | DONE (unit only) | `libs/pipeline-plan` · unit 1; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |

### 2.6. Region capture overlay (22)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-RGN-01 | Frozen screenshot across all monitors (or active monitor mode) | DONE | `features/domain/capture`, `features/core/recovery` · unit 27; E2E 0 pass / 3 not run | E2E row not run: `an overlay that showed a frame is made again after the idle delay and ` — needs the region overlay: B-12 (blocked on OI-B1) (+2 more) |
| F-RGN-02 | Cursor layer when ShowCursor | DONE (unit only) | `crates/platform`, `features/domain/capture` · unit 5; E2E 0 pass / 2 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `a drag on the overlay saves exactly the selected rectangle and the rec` — needs the region overlay (B-24) and the display fake (+1 more) |
| F-RGN-03 | Window and control detection with hover highlight | DONE | `features/domain/capture` · unit 1; E2E 0 pass |  |
| F-RGN-04 | Drag to create; Shift = square; Ctrl = move while creating | DONE | `features/domain/capture` · unit 5; E2E 1 pass |  |
| F-RGN-05 | Quick capture vs adjust mode with resize nodes, move | DONE | `features/domain/capture` · unit 4; E2E 0 pass |  |
| F-RGN-06 | Double-click inside to confirm; Enter confirms | DONE | `features/domain/capture` · unit 2; E2E 0 pass |  |
| F-RGN-07 | Space = fullscreen; `~` = monitor under cursor | DONE | `features/domain/capture`, `xtask/src` · unit 3; E2E 0 pass |  |
| F-RGN-08 | Arrow keys move the mouse cursor (Shift ×10) | DONE | `features/domain/capture` · unit 2; E2E 0 pass |  |
| F-RGN-09 | Delete clears selection; Esc order (annotation → selection → cancel) | DONE | `features/domain/capture`, `libs/capture-math` · unit 4; E2E 0 pass |  |
| F-RGN-10 | Tab returns to region tool; Ctrl+H toggles toolbar | DONE | `features/domain/capture`, `apps/desktop` · unit 5; E2E 0 pass |  |
| F-RGN-11 | Right-click action (default remove shape or cancel) | DONE | `features/domain/capture` · unit 3; E2E 0 pass |  |
| F-RGN-12 | Middle-click action (default swap tool type) | DONE | `features/domain/capture` · unit 1; E2E 0 pass |  |
| F-RGN-13 | X1/X2 actions (default fullscreen / active monitor) | DONE | `features/domain/capture` · unit 1; E2E 0 pass |  |
| F-RGN-14 | Action CaptureLastRegion | DONE | `features/domain/capture` · unit 1; E2E 0 pass |  |
| F-RGN-15 | Magnifier square/circle, size, pixel count, wheel adjusts | DONE | `libs/capture-math` · unit 5; E2E 0 pass |  |
| F-RGN-16 | Center / screen crosshair | DONE | `features/domain/capture` · unit 3; E2E 0 pass |  |
| F-RGN-17 | Info text (custom format with color tokens) | DONE | `libs/capture-math`, `features/domain/capture` · unit 7; E2E 0 pass |  |
| F-RGN-18 | Background dim strength | DONE | `features/domain/capture` · unit 1; E2E 0 pass |  |
| F-RGN-19 | Annotation toolbar in the overlay (editor tools) | DONE | `features/domain/capture`, `libs/capture-math` · unit 12; E2E 0 pass |  |
| F-RGN-20 | Selection info label (size/position) | DONE | `features/domain/capture` · unit 1; E2E 0 pass |  |
| F-RGN-21 | Result includes window info of the selection | DONE | `features/domain/capture`, `features/domain/tasks` · unit 3; E2E 0 pass |  |
| F-RGN-22 | Overlay reused for OCR / QR / analyze / pin / recorder / scrolling selection | DONE (unit only) | `features/domain/capture` · unit 3; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |

### 2.7. After-capture pipeline (image tasks) (32)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-PIPE-01 | Quick task menu (presets, continue, edit menu, cancel) | DONE | `features/domain/tasks`, `features/domain/actions-toolbar`, `libs/menu-model` · unit 27; E2E 3 pass / 1 not run | E2E row not run: `the list shows the quick tasks the dialog offers the upload tasks and ` — editor not built (R9-07) |
| F-PIPE-02 | After-capture window (preview, file name, tasks, destination, Continue / Copy / Cancel) | DONE | `features/domain/tasks`, `apps/desktop`, `libs/pipeline-plan` · unit 35; E2E 10 pass / 1 not run | E2E row not run: `opens from the pipeline titled topmost and resizable with the minimum ` — the window opens from the pipeline now (plan B1); this case reads the native window title, minimum size, alway |
| F-PIPE-03 | Image task creation (file name from pattern) | DONE | `features/domain/tasks` · unit 3; E2E 1 pass |  |
| F-PIPE-04 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/print`, `features/domain/actions`, `libs/pipeline-plan` · unit 26; E2E 0 pass |  |
| F-PIPE-05 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/actions`, `features/domain/tasks`, `features/domain/print` · unit 11; E2E 7 pass / 1 not run | E2E row not run: `opens from the pipeline titled topmost and resizable with the minimum ` — the window opens from the pipeline now (plan B1); this case reads the native window title, minimum size, alway |
| F-PIPE-06 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `features/domain/print`, `libs/pipeline-plan` · unit 5; E2E 0 pass / 2 not run | E2E row not run: `after work and the idle delay the imaging process is a new one and the` — the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 (+1 more) |
| F-PIPE-07 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `features/domain/print`, `libs/pipeline-plan` · unit 3; E2E 5 pass |  |
| F-PIPE-08 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `features/domain/print`, `libs/pipeline-plan` · unit 5; E2E 0 pass |  |
| F-PIPE-09 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `libs/pipeline-plan` · unit 2; E2E 1 pass |  |
| F-PIPE-10 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `apps/desktop`, `features/domain/tasks`, `libs/pipeline-plan` · unit 6; E2E 0 pass / 1 not run | E2E row not run: `opens a pin window with the captured picture` — the pin window is built by B-27 (pin to screen) |
| F-PIPE-11 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE (unit only) | `features/domain/tasks`, `libs/pipeline-plan` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-PIPE-12 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `libs/pipeline-plan` · unit 4; E2E 1 pass |  |
| F-PIPE-13 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE (unit only) | `features/domain/tasks`, `libs/pipeline-plan` · unit 2; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `writes the picture to the path chosen in the save dialog cancelling wr` — the dialogs fake cannot be answered over the control channel yet: B-14 follow-up (platform.fake.dialogs) |
| F-PIPE-14 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `libs/pipeline-plan`, `apps/desktop` · unit 3; E2E 2 pass |  |
| F-PIPE-15 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE (unit only) | `features/domain/tasks`, `apps/desktop`, `libs/pipeline-plan` · unit 14; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `runs an active external program on the saved file` — the tasks file job does not call `actions::run::run_all` yet, so PerformActions runs nothing (not B-17: the li |
| F-PIPE-16 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-PIPE-17 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `libs/pipeline-plan` · unit 3; E2E 2 pass |  |
| F-PIPE-18 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `libs/pipeline-plan` · unit 4; E2E 1 pass |  |
| F-PIPE-19 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `features/domain/tasks`, `libs/pipeline-plan` · unit 4; E2E 1 pass |  |
| F-PIPE-20 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE (unit only) | `features/domain/tasks`, `libs/pipeline-plan` · unit 4; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `saves the capture and opens the analyze image window` — the Analyze image window is built by B-30 (tool windows) |
| F-PIPE-21 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE (unit only) | `features/domain/tasks`, `libs/pipeline-plan` · unit 2; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `opens the qr code window scanning the saved picture` — the QR code window is built by B-30 (tool windows) |
| F-PIPE-22 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE (unit only) | `libs/pipeline-plan` · unit 1; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `opens the ocr window for the capture` — the OCR window is built by B-30 (tool windows) |
| F-PIPE-23 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `libs/pipeline-plan` · unit 1; E2E 5 pass |  |
| F-PIPE-24 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `libs/pipeline-plan` · unit 1; E2E 1 pass |  |
| F-PIPE-25 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, Annota… | DONE | `libs/pipeline-plan` · unit 1; E2E 1 pass |  |
| F-PIPE-26 | Encoding: PNG (bit depth, filter, compression, strip color space), JPEG (quality, subsampling, white fill), GIF (qualit… | DONE | `libs/codecs` · unit 56; E2E 3 pass |  |
| F-PIPE-27 | Auto-JPEG over size limit, auto quality search | DONE | `libs/codecs` · unit 3; E2E 2 pass |  |
| F-PIPE-28 | Screenshots folder: override, custom + secondary path, subfolder patterns (window variant) | PARTIAL | `features/domain/tasks`, `libs/name-pattern`, `apps/desktop` · unit 5; E2E 3 pass | A screenshots folder written as `%MyDocuments%/Shots` or as a relative path is used literally (`features/domain/tasks/src/pipeline/image_steps.rs:160-163`: `which is not done here`). |
| F-PIPE-29 | File exists actions (Ask window, overwrite, unique, cancel) | DONE | `features/domain/tasks` · unit 4; E2E 2 pass / 1 not run | E2E row not run: `overwrite keeps one file unique name makes a second a new name uses it` — ported and run in pipeline_dialogs.rs (the file-exists dialog); not repeated here |
| F-PIPE-30 | Thumbnails (size, check size, suffix, JPEG 90) | DONE | `libs/beautify` · unit 6; E2E 1 pass |  |
| F-PIPE-31 | Name pattern with persisted auto-increment, max lengths, time zone, window pattern | DONE (unit only) | `features/domain/tasks`, `apps/desktop`, `libs/config` · unit 18; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `h reads the chosen zone when use custom time zone is on and the local ` — the pipeline name pattern has no UseCustomTimeZone setting yet (the settings page only stores it) |
| F-PIPE-32 | Persist-before-risk (new) and DeleteFile-after-success (deviation) | DONE | `libs/pipeline-plan` · unit 6; E2E 1 pass |  |

### 2.8. Upload and after-upload (39)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-UP-01 | Upload file(s) with dialog and remembered folder | DONE | `libs/http-codec` · unit 39; E2E 1 pass |  |
| F-UP-02 | Upload folder (all files recursively) | DONE | `features/domain/tasks` · unit 2; E2E 1 pass |  |
| F-UP-03 | >10 files confirmation (`ShowMultiUploadWarning`) | DONE | `libs/uploaders`, `crates/test-support` · unit 20; E2E 3 pass |  |
| F-UP-04 | Data type by extension lists | DONE | `libs/pipeline-plan`, `features/domain/tasks` · unit 3; E2E 1 pass |  |
| F-UP-05 | File name pattern for uploads (`FileUploadUseNamePattern`) | DONE | `apps/desktop`, `features/domain/tasks` · unit 7; E2E 1 pass |  |
| F-UP-06 | Process images during file upload (full pipeline) | DONE | `apps/desktop`, `features/domain/tasks` · unit 8; E2E 2 pass |  |
| F-UP-07 | Clipboard upload (image / text / files) with retry dialog | DONE | `features/domain/tasks`, `libs/menu-model` · unit 4; E2E 6 pass / 2 not run | E2E row not run: `a file list shows every path in the files preview` — needs the clipboard upload window (S-UPL-01): B-30 (+1 more) |
| F-UP-08 | Process images during clipboard upload switch | DONE | `features/domain/tasks` · unit 1; E2E 1 pass |  |
| F-UP-09 | Clipboard URL → upload contents / shorten / share | DONE | `features/domain/tasks` · unit 1; E2E 1 pass |  |
| F-UP-10 | Clipboard folder path → index and upload | DONE | `features/domain/tools-data` · unit 3; E2E 1 pass |  |
| F-UP-11 | Clipboard content viewer window (+ don't show again) | DONE | `features/domain/tasks`, `libs/menu-model` · unit 4; E2E 4 pass |  |
| F-UP-12 | Custom text wrapper (`TextCustom`, HTML-encode input) | DONE | `libs/uploaders` · unit 5; E2E 1 pass |  |
| F-UP-13 | Text upload dialog | DONE | `features/domain/tasks` · unit 10; E2E 4 pass |  |
| F-UP-14 | Save text task as file | DONE | `libs/uploaders`, `features/domain/tasks` · unit 7; E2E 1 pass |  |
| F-UP-15 | URL upload dialog (clipboard prefill) → download + upload | DONE | `features/domain/tasks` · unit 7; E2E 2 pass |  |
| F-UP-16 | Download task: server file name, file-exists rule | DONE | `features/domain/tasks` · unit 3; E2E 2 pass |  |
| F-UP-17 | Shorten URL dialog / task | DONE | `apps/cli`, `features/domain/tasks` · unit 11; E2E 3 pass |  |
| F-UP-18 | Share URL task (silent completion) | DONE | `apps/cli`, `libs/uploaders` · unit 7; E2E 1 pass |  |
| F-UP-19 | Drag-and-drop on main window (files, image, text) | DONE (unit only) | `features/domain/tasks` · unit 4; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `dropped text uploads as text and a dropped picture goes through the im` — the main window reads dropped file paths only (features/domain/main-window/src/ui/grid.rs:602-611) and `ui.dro |
| F-UP-20 | Large file warning (MB/MiB, don't show again) | DONE | `features/domain/tasks` · unit 1; E2E 3 pass |  |
| F-UP-21 | Before-upload window (valid destinations for the data type) | DONE | `features/domain/tasks` · unit 1; E2E 4 pass |  |
| F-UP-22 | Uploader filters by extension | DONE | `libs/uploaders` · unit 6; E2E 1 pass |  |
| F-UP-23 | Destination by data type incl. "File uploader" redirect | DONE (unit only) | `features/domain/tasks` · unit 1; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-UP-24 | Invalid config → error + open destination settings at that service | DONE (E2E only) | — · no unit test; E2E 5 pass | No unit test carries the id. |
| F-UP-25 | FTP / custom uploader index overrides | DONE | `features/domain/tasks` · unit 4; E2E 1 pass |  |
| F-UP-26 | Buffer size (`BufferSizePower`), progress | PARTIAL | `crates/platform` · unit 2; E2E 1 pass | `BufferSizePower` is not a Rust setting (`settings-readers.allow`: `bufferSizePower # PARITY`); the original has it. Progress is shown. |
| F-UP-27 | Early URL copy (S3, Azure, GCS, FTP, SFTP) and clear on failure | DONE | `libs/pipeline-plan` · unit 1; E2E 1 pass |  |
| F-UP-28 | Remove bidi characters; replace problematic characters | DONE | `features/domain/tasks` · unit 1; E2E 1 pass |  |
| F-UP-29 | Retry `MaxUploadFailRetry` with 1 s pause | DONE | `features/domain/tasks` · unit 1; E2E 1 pass |  |
| F-UP-30 | Auto-clear clipboard before upload jobs | DONE | `crates/platform`, `libs/pipeline-plan` · unit 4; E2E 1 pass |  |
| F-UP-31 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | DONE | `libs/pipeline-plan` · unit 1; E2E 5 pass / 1 not run | E2E row not run: `shows the uploaded picture in the preview pane` — needs the after-upload window (S-PIPE-03): B-30 |
| F-UP-32 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | DONE | `features/domain/tasks` · unit 1; E2E 1 pass |  |
| F-UP-33 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | DONE | `features/domain/tasks` · unit 1; E2E 1 pass |  |
| F-UP-34 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | DONE | `features/domain/tasks` · unit 1; E2E 2 pass |  |
| F-UP-35 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | DONE | `features/domain/tasks` · unit 3; E2E 1 pass |  |
| F-UP-36 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | DONE | `features/domain/tasks` · unit 2; E2E 1 pass |  |
| F-UP-37 | URL regex replace; force HTTPS; auto-shorten by length | DONE | `features/domain/tasks` · unit 2; E2E 3 pass |  |
| F-UP-38 | Clipboard / open-URL / toast content formats with upload-info tokens | DONE (unit only) | `libs/tokens`, `features/domain/tasks` · unit 25; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-UP-39 | Upload disabled (setting or policy) messages | DONE | `features/domain/tasks` · unit 1; E2E 1 pass |  |

### 2.9. Destinations (78) (78)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-DST-001 | Image `image:Imgur` (Imgur) | PARTIAL | `libs/uploaders` · unit 13; E2E 3 pass | The OAuth flow is built, but the app ships no client id (`libs/http-codec/src/registrations.rs:19-31`: every row is `ClientRegistration::empty()`), so nothing connects until the user enters their own key. Same in `$TS` (parity). Imgur is the default image destination, so a fresh install cannot upload its first capture. |
| F-DST-002 | Image `image:ImageShack` (ImageShackUploader) | DONE | `libs/uploaders` · unit 2; E2E 4 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-003 | Image `image:Flickr` (FlickrUploader) | PARTIAL | `libs/uploaders` · unit 4; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-004 | Image `image:Photobucket` (Photobucket) | PARTIAL | `libs/uploaders` · unit 3; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-005 | Image `image:Chevereto` (CheveretoUploader) | DONE | `libs/uploaders` · unit 7; E2E 1 pass |  |
| F-DST-006 | Image `image:Vgyme` (VgymeUploader) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-007 | Image `image:CustomImageUploader` (CustomImageUploader) | DONE | `features/domain/upload` · unit 1; E2E 1 pass |  |
| F-DST-008 | Image `image:FileUploader` ((redirect to the file destination)) | DONE | `features/domain/tasks` · unit 3; E2E 1 pass |  |
| F-DST-009 | Text `text:Pastebin` (Pastebin) | DONE | `libs/uploaders` · unit 4; E2E 5 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-010 | Text `text:Paste2` (Paste2) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-011 | Text `text:Slexy` (Slexy) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-012 | Text `text:Paste_ee` (Paste_ee) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-013 | Text `text:Gist` (GitHubGist) | PARTIAL | `libs/uploaders` · unit 3; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-014 | Text `text:Upaste` (Upaste) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-015 | Text `text:Hastebin` (Hastebin) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe (token now required on hastebin.com)`, to be confirmed in the P5-01 audit. |
| F-DST-016 | Text `text:OneTimeSecret` (OneTimeSecret) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-017 | Text `text:Pastie` (Pastie) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-018 | Text `text:PrivateBin` (PrivateBin) | DONE | `libs/uploaders` · unit 4; E2E 1 pass |  |
| F-DST-019 | Text `text:CustomTextUploader` (CustomTextUploader) | DONE | `features/domain/upload` · unit 1; E2E 1 pass |  |
| F-DST-020 | Text `text:FileUploader` ((redirect to the file destination)) | DONE | `features/domain/tasks` · unit 1; E2E 1 pass / 2 not run | E2E row not run: `the email message field starts with the default body is editable and s` — needs the email upload window (S-DEST-03): B-30 (+1 more) |
| F-DST-021 | File `file:Dropbox` (Dropbox) | PARTIAL | `libs/uploaders` · unit 7; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-022 | File `file:FTP` (FTP / SFTP) | DONE | `libs/uploaders`, `crates/platform`, `features/domain/tasks` · unit 20; E2E 3 pass / 1 not run | E2E row not run: `a first connection asks to compare the fingerprint a changed identity ` — needs the server trust window (S-NEW-10): B-30 |
| F-DST-023 | File `file:OneDrive` (OneDrive) | PARTIAL | `libs/uploaders` · unit 4; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-024 | File `file:GoogleDrive` (GoogleDrive) | PARTIAL | `libs/uploaders` · unit 4; E2E 3 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-025 | File `file:Puush` (Puush) | DONE | `libs/uploaders` · unit 2; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-026 | File `file:Box` (Box) | PARTIAL | `libs/uploaders` · unit 4; E2E 6 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-027 | File `file:Mega` (Mega) | DONE | `libs/uploaders`, `features/domain/upload`, `libs/http-codec` · unit 26; E2E 3 pass | Proven against a mock host only; the inventory marks it `live (verify); 2FA`, to be confirmed in the P5-01 audit. |
| F-DST-028 | File `file:AmazonS3` (AmazonS3) | DONE | `libs/uploaders` · unit 12; E2E 3 pass |  |
| F-DST-029 | File `file:GoogleCloudStorage` (GoogleCloudStorage) | PARTIAL | `libs/uploaders` · unit 2; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-030 | File `file:AzureStorage` (AzureStorage) | DONE | `libs/uploaders` · unit 3; E2E 1 pass |  |
| F-DST-031 | File `file:BackblazeB2` (BackblazeB2) | DONE | `libs/uploaders` · unit 6; E2E 1 pass |  |
| F-DST-032 | File `file:OwnCloud` (OwnCloud) | DONE | `libs/uploaders` · unit 4; E2E 1 pass |  |
| F-DST-033 | File `file:Immich` (Immich) | DONE | `libs/uploaders` · unit 3; E2E 1 pass |  |
| F-DST-034 | File `file:MediaFire` (MediaFire) | DONE | `libs/uploaders` · unit 3; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-035 | File `file:Pushbullet` (Pushbullet) | DONE | `libs/uploaders` · unit 3; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-036 | File `file:SendSpace` (SendSpace) | DONE | `libs/uploaders` · unit 4; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-037 | File `file:Localhostr` (Hostr) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-038 | File `file:Lambda` (Lambda) | DONE | `libs/uploaders` · unit 2; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-039 | File `file:ImgFish` (ImgFish) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-040 | File `file:Pomf` (PomfUploader) | DONE | `libs/uploaders` · unit 2; E2E 1 pass |  |
| F-DST-041 | File `file:Uguu` (Uguu) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-042 | File `file:Seafile` (Seafile) | DONE | `libs/uploaders` · unit 3; E2E 1 pass |  |
| F-DST-043 | File `file:Streamable` (Streamable) | DONE | `libs/uploaders` · unit 3; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-044 | File `file:Sul` (SulUploader) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-045 | File `file:Lithiio` (LobFile) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-046 | File `file:Transfersh` (Transfersh) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `probe`, to be confirmed in the P5-01 audit. |
| F-DST-047 | File `file:Plik` (Plik) | DONE | `libs/uploaders` · unit 3; E2E 1 pass |  |
| F-DST-048 | File `file:YouTube` (YouTube) | PARTIAL | `libs/uploaders`, `apps/cli` · unit 4; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-049 | File `file:SharedFolder` (SharedFolderUploader) | DONE | `libs/uploaders` · unit 4; E2E 1 pass |  |
| F-DST-050 | File `file:Email` (Email) | DONE | `crates/platform`, `libs/uploaders` · unit 8; E2E 1 pass |  |
| F-DST-051 | File `file:CustomFileUploader` (CustomFileUploader) | DONE | `features/domain/upload` · unit 1; E2E 1 pass |  |
| F-DST-052 | Shortener `shortener:BITLY` (BitlyURLShortener) | PARTIAL | `libs/uploaders` · unit 3; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-DST-053 | Shortener `shortener:ISGD` (IsgdURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-054 | Shortener `shortener:VGD` (VgdURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-055 | Shortener `shortener:TINYURL` (TinyURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-056 | Shortener `shortener:TURL` (TurlURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-057 | Shortener `shortener:YOURLS` (YourlsURLShortener) | DONE | `libs/uploaders`, `apps/cli` · unit 3; E2E 1 pass |  |
| F-DST-058 | Shortener `shortener:QRnet` (QRnetURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-059 | Shortener `shortener:VURL` (VURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-060 | Shortener `shortener:TwoGP` (TwoGPURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `D9 candidate`, to be confirmed in the P5-01 audit. |
| F-DST-061 | Shortener `shortener:Polr` (PolrURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass |  |
| F-DST-062 | Shortener `shortener:FirebaseDynamicLinks` (FirebaseDynamicLinksURLShortener) | DONE (dead service) | `libs/uploaders` · unit 1; E2E 1 pass | Registered and tested against a mock. The real service is shut down or dead (inventory: D9), so it cannot work for a user. |
| F-DST-063 | Shortener `shortener:Kutt` (KuttURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass |  |
| F-DST-064 | Shortener `shortener:ZeroWidthShortener` (ZeroWidthURLShortener) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-065 | Shortener `shortener:CustomURLShortener` (CustomURLShortener) | DONE | `features/domain/upload`, `apps/cli` · unit 2; E2E 1 pass |  |
| F-DST-066 | Sharing `sharing:Email` (EmailSharingService) | DONE | `libs/uploaders`, `apps/cli` · unit 4; E2E 1 pass |  |
| F-DST-067 | Sharing `sharing:Facebook` (FacebookSharingService) | DONE | `libs/uploaders`, `apps/cli` · unit 2; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-068 | Sharing `sharing:Reddit` (RedditSharingService) | DONE | `libs/uploaders`, `apps/cli` · unit 2; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-069 | Sharing `sharing:Pinterest` (PinterestSharingService) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-070 | Sharing `sharing:Tumblr` (TumblrSharingService) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-071 | Sharing `sharing:LinkedIn` (LinkedInSharingService) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-072 | Sharing `sharing:StumbleUpon` (StumbleUponSharingService) | DONE (dead service) | `libs/uploaders` · unit 1; E2E 1 pass | Registered and tested against a mock. The real service is shut down or dead (inventory: D9), so it cannot work for a user. |
| F-DST-073 | Sharing `sharing:Delicious` (DeliciousSharingService) | DONE (dead service) | `libs/uploaders` · unit 1; E2E 1 pass | Registered and tested against a mock. The real service is shut down or dead (inventory: D9), so it cannot work for a user. |
| F-DST-074 | Sharing `sharing:VK` (VkSharingService) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-075 | Sharing `sharing:Pushbullet` (PushbulletSharingService) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-076 | Sharing `sharing:GoogleImageSearch` (GoogleLensSharingService) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-077 | Sharing `sharing:BingVisualSearch` (BingVisualSearchSharingService) | DONE | `libs/uploaders` · unit 1; E2E 1 pass | Proven against a mock host only; the inventory marks it `live (verify)`, to be confirmed in the P5-01 audit. |
| F-DST-078 | Sharing `sharing:CustomURLSharingService` (CustomURLSharingService) | DONE | `features/domain/upload` · unit 1; E2E 1 pass |  |

### 2.10. Custom uploaders and OAuth (20)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-CU-01 | `.sxcu` model, all fields, conditional serialization | DONE | `libs/sxcu` · unit 5; E2E 2 pass |  |
| F-CU-02 | Import with add/activate confirmations, default destination switch | DONE | `features/domain/upload` · unit 6; E2E 4 pass |  |
| F-CU-03 | Import sources: file open/association, CLI `-CustomUploader`, drag-drop, clipboard, URL | PARTIAL | `features/domain/upload` · unit 6; E2E 4 pass | Import by `-CustomUploader` works; the `.sxcu` file association is not registered on macOS (F-INT-09). Drag-drop, clipboard and URL sources were not re-checked. |
| F-CU-04 | Body types multipart / form / JSON / XML / binary / none | DONE | `libs/sxcu`, `features/domain/upload` · unit 10; E2E 3 pass |  |
| F-CU-05 | Syntax parser (nesting, escapes, params) | DONE | `libs/sxcu` · unit 12; E2E 0 pass |  |
| F-CU-06 | Functions: response, responseurl, header, json, xml, regex, filename, input, random, select, inputbox/prompt, outputbox… | DONE | `features/domain/upload`, `libs/sxcu`, `crates/shell` · unit 12; E2E 8 pass |  |
| F-CU-07 | Name-parser tokens in templates (no file read for params/headers/args) | DONE | `features/domain/upload`, `libs/sxcu` · unit 2; E2E 3 pass |  |
| F-CU-08 | Response mapping URL / thumbnail / deletion / error message; `{output:` optional URL | DONE | `features/domain/upload`, `libs/sxcu` · unit 5; E2E 2 pass |  |
| F-CU-09 | Invalid JSON / parse error messages | DONE | `libs/sxcu`, `features/domain/upload` · unit 8; E2E 5 pass |  |
| F-CU-10 | Backward compatibility (≤12.3.1 rejected, ≤13.7.1 syntax migration) | DONE | `libs/sxcu` · unit 6; E2E 1 pass |  |
| F-CU-11 | Custom uploader settings window (list ops, editor, test per type, export) | DONE | `features/domain/upload` · unit 9; E2E 2 pass |  |
| F-CU-12 | OAuth 2 loopback with state + PKCE, success page (Google Drive, YouTube, GCS) | PARTIAL | `features/domain/upload`, `crates/platform`, `features/catalog/tests` · unit 26; E2E 1 pass | The OAuth flow is built, but the app ships no client id (`libs/http-codec/src/registrations.rs:19-31`: every row is `ClientRegistration::empty()`), so nothing connects until the user enters their own key. Same in `$TS` (parity). |
| F-CU-13 | Token refresh before upload | PARTIAL | `features/domain/upload` · unit 7; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-14 | OAuth 1.0a with verifier paste (Flickr, Photobucket) | PARTIAL | `features/domain/upload` · unit 10; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-15 | Google OAuth (Drive, YouTube, GCS) | PARTIAL | `features/domain/upload` · unit 2; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-16 | Destination settings window (pages, accounts, tests) | DONE | `features/domain/upload` · unit 2; E2E 2 pass |  |
| F-CU-17 | Config validation hides invalid destinations | DONE | `libs/uploaders`, `features/domain/upload` · unit 4; E2E 2 pass |  |
| F-CU-18 | Debug test uploads (image, text, file, shortener, sharing) | DONE | `apps/cli`, `features/domain/upload` · unit 6; E2E 1 pass |  |
| F-CU-19 | OAuth 2 paste-code via the callback page (OneDrive with PKCE, Box, Dropbox, Gist, bit.ly; refresh or not per provider) | PARTIAL | `features/domain/upload`, `libs/http-codec` · unit 4; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |
| F-CU-20 | OAuth 2 PIN grant (Imgur), refresh and retry on invalid token | PARTIAL | `features/domain/upload` · unit 1; E2E 1 pass | No client id shipped: same cause as F-CU-12 (`registrations.rs:19-31`, `$TS` parity). |

### 2.11. Task queue, notifications, task actions (30)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-TASK-01 | Task states and status texts | DONE | `features/domain/tasks` · unit 24; E2E 1 pass |  |
| F-TASK-02 | Concurrency `UploadLimit` (counts all working tasks) | DONE | `features/domain/tasks` · unit 5; E2E 1 pass |  |
| F-TASK-03 | Stop task / stop all / remove | DONE | `features/domain/tasks`, `apps/desktop` · unit 19; E2E 1 pass |  |
| F-TASK-04 | History append on completion (`HistorySaveTasks`, `HistoryCheckURL`) | DONE | `features/domain/history`, `features/domain/tasks` · unit 10; E2E 3 pass |  |
| F-TASK-05 | Recent tasks (cap, persistence, main window rows, tray submenu) | DONE | `features/domain/tasks` · unit 5; E2E 2 pass | Setting `recentTasksShowInMainWindow` has no reader (parity with `$TS`). |
| F-TASK-06 | Error toast with first error; error sound | DONE | `features/domain/tasks` · unit 6; E2E 1 pass |  |
| F-TASK-07 | Completion toast with `BalloonTipContentFormat`, fullscreen suppression | DONE | `features/domain/tasks`, `features/core/notifications` · unit 5; E2E 2 pass |  |
| F-TASK-08 | Save settings after task when idle | DONE | `features/core/settings` · unit 1; E2E 1 pass |  |
| F-TASK-09 | Progress in window title, tray ring, taskbar | DONE | `libs/menu-model` · unit 2; E2E 1 pass |  |
| F-TASK-10 | Four sounds with custom files | DONE | `features/core/notifications` · unit 4; E2E 4 pass / 1 not run | E2E row not run: `after a toast and the idle delay the toast page is a new process and t` — the Rust toast is one egui window, not a web page to recreate; the soak check is B-52 |
| F-TASK-11 | Info toasts for tools/toggles | DONE | `features/core/notifications` · unit 2; E2E 1 pass |  |
| F-TASK-12 | Toast: placement, size, duration, fade, hover pause, single active, buttons | DONE | `features/core/notifications` · unit 3; E2E 5 pass / 3 not run | E2E row not run: `a left click runs the configured action close notification closes the ` — the toast click actions are not wired to the shell yet and the toast log fake does not exist: B-30 (windows fo (+2 more) Toast size is fixed by the UI policy; `ToastWindowSize` and `ToastWindowButtonSize` have no reader (parity). |
| F-TASK-13 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-TASK-14 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-TASK-15 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-TASK-16 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-TASK-17 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-TASK-18 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 4; E2E 1 pass |  |
| F-TASK-19 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-TASK-20 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 3; E2E 1 pass |  |
| F-TASK-21 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications`, `libs/pipeline-plan` · unit 4; E2E 1 pass |  |
| F-TASK-22 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications` · unit 1; E2E 1 pass |  |
| F-TASK-23 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/core/notifications` · unit 1; E2E 1 pass |  |
| F-TASK-24 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, U… | DONE | `features/domain/tasks`, `apps/desktop`, `features/core/notifications` · unit 10; E2E 2 pass |  |
| F-TASK-25 | Task open actions (URL variants, file, thumbnail, folder, default open) | DONE | `apps/desktop`, `features/domain/main-window`, `libs/pipeline-plan` · unit 25; E2E 3 pass |  |
| F-TASK-26 | Task copy actions (URLs, file, image, dimensions, text, thumbnail, HTML/forum/Markdown, path/name/folder, custom format… | DONE | `features/domain/tasks` · unit 2; E2E 4 pass |  |
| F-TASK-27 | Task other actions (preview, errors, stop, re-upload, download, edit, trim video/GIF, beautify, effects, pin, delete fi… | PARTIAL | `features/domain/tasks`, `apps/desktop`, `features/domain/main-window` · unit 11; E2E 4 pass | The `Run action ▸` submenu never shows (`main-window/src/ui/window.rs:304`: `action_names: Vec::new()`; `tasks/src/commands.rs:1706` has no `run-action` branch). 10 entries are shown disabled: upload, download, resize-image, delete-remote, shorten-url, share-url, lens-search, bing-search, show-qr, ocr (`features/domain/main-win… |
| F-TASK-28 | Thumbnail view (size, title, click actions, multi-select) | DONE | `features/domain/main-window`, `libs/beautify` · unit 16; E2E 0 pass / 4 not run | E2E row not run: `five hundred tasks only the tiles near the screen ask for their pictur` — the task grid has no thumbnail loading yet and no way to seed 500 tasks: B-34 (history/grid follow-up) (+3 more) |
| F-TASK-29 | Drag thumbnails out to other apps; drag onto another to combine | PARTIAL | `apps/desktop`, `features/domain/main-window` · unit 12; E2E 0 pass | Dragging a thumbnail out to another app: no code starts an OS file drag (grep for drag sources finds only the window-move `StartDrag` of the pin and actions-toolbar windows). E2E row `dragging a tile starts an os file drag of its file` is not run. Dropping one tile on another to combine now has a handler; its E2E row is `NOT RE… |
| F-TASK-30 | After-upload window (formats, copy, open) | DONE | `features/domain/tasks` · unit 8; E2E 5 pass |  |

### 2.12. History (12)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-HIST-01 | SQLite store, original schema, async append | DONE | `features/domain/history`, `apps/cli`, `features/catalog/tests` · unit 30; E2E 7 pass |  |
| F-HIST-02 | Tags (window title, process name, favorite, custom tag) | DONE | `features/domain/history` · unit 10; E2E 3 pass |  |
| F-HIST-03 | History window list, columns, preview | DONE | `features/domain/history`, `libs/history-format` · unit 2; E2E 4 pass |  |
| F-HIST-04 | Search (incl. tags), filters (date, type, host, favorites, max count), advanced, reset | DONE | `features/domain/history` · unit 5; E2E 9 pass |  |
| F-HIST-05 | Item actions (open/copy variants, upload, edit, trim, pin, analyze, view) | DONE | `features/domain/history` · unit 4; E2E 15 pass |  |
| F-HIST-06 | Rename file, edit item, edit tag, toggle favorite | DONE | `features/domain/history` · unit 12; E2E 6 pass |  |
| F-HIST-07 | Delete items and/or files with confirmation | DONE | `features/domain/history`, `libs/history-format` · unit 8; E2E 2 pass |  |
| F-HIST-08 | Statistics (types, years, extensions, hosts) | DONE | `features/domain/history` · unit 5; E2E 2 pass |  |
| F-HIST-09 | Import folder into history | DONE | `features/domain/history` · unit 8; E2E 2 pass |  |
| F-HIST-10 | Remember search / window state | DONE | `apps/desktop`, `features/domain/history` · unit 15; E2E 7 pass |  |
| F-HIST-11 | Image history grid, auto load more, missing-file filter, images only | FAILING | `libs/history-format`, `features/domain/history` · unit 6; E2E 5 pass / 2 red | Red E2E rows: `history-image: thumbnail size and header position change the tiles and are stored`; `history-image: tiles have a header on top a play badge a star and a placeholder for a missing file`. |
| F-HIST-12 | Legacy JSON/XML readers | DONE | `libs/history-format`, `features/domain/history` · unit 38; E2E 0 pass |  |

### 2.13. Screen recording (25)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-REC-01 | Start methods region / active window / custom region / last region | DONE | `features/domain/recording`, `apps/desktop`, `libs/recording-model` · unit 12; E2E 3 pass |  |
| F-REC-02 | Video vs GIF output, FPS vs GIF FPS | DONE | `features/domain/recording`, `apps/desktop`, `libs/recording-model` · unit 17; E2E 1 pass |  |
| F-REC-03 | Even-size rule; screen intersection | DONE | `features/domain/recording`, `features/core/settings`, `libs/recording-model` · unit 9; E2E 3 pass / 5 not run | E2E row not run: `o1 c01 has the four tabs each opens its own panel` — needs the screen recording options window (S-REC-03): B-36 (+4 more) |
| F-REC-04 | Toggle start/stop by repeating the job | DONE | `features/domain/recording`, `libs/recording-model`, `features/domain/tasks` · unit 15; E2E 0 pass |  |
| F-REC-05 | Recording window: border, timer, buttons, labels, tray menu | DONE (unit only) | `features/domain/recording` · unit 4; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-06 | Start delay countdown | DONE (unit only) | `features/domain/recording`, `libs/recording-model` · unit 9; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-07 | Fixed duration | DONE (unit only) | `features/domain/recording`, `libs/recording-model` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-08 | Pause/resume (segments + concat) | DONE | `features/domain/recording`, `libs/recording-model` · unit 6; E2E 0 pass |  |
| F-REC-09 | Restart recording | DONE | `features/domain/recording` · unit 4; E2E 0 pass |  |
| F-REC-10 | Abort with confirmation, output deleted | DONE | `features/domain/recording` · unit 5; E2E 0 pass |  |
| F-REC-11 | Two-pass encoding (lossless intermediate), forced for animated codecs | DONE (unit only) | `libs/ffmpeg`, `features/domain/recording`, `libs/recording-model` · unit 11; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-12 | GIF palettegen/paletteuse (stats mode, dither, bayer scale) | DONE (unit only) | `libs/ffmpeg` · unit 4; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-13 | FFmpeg options (14 video codecs, 4 audio codecs, presets/tunes/bitrates/CRF/qscale) | DONE (unit only) | `features/domain/recording`, `libs/recording-model`, `libs/ffmpeg` · unit 16; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-14 | Sources (screen grab, devices), user args | PARTIAL | `features/domain/recording`, `crates/platform`, `libs/ffmpeg` · unit 28; E2E 0 pass | A custom FFmpeg path is ignored when the microphone and camera lists are built (v4/05 FR-30; not re-read in v5). |
| F-REC-15 | Custom FFmpeg command template with tokens | DONE (unit only) | `libs/ffmpeg`, `features/domain/recording` · unit 6; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-16 | Cursor in recording | DONE (unit only) | `libs/recording-model` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-17 | Mouse highlighter during recording | DONE (no test names it) | — · no unit test; E2E 0 pass | Code found: `apps/desktop/src/highlighter_hooks.rs` holds the highlighter while a recording asks for it. No test carries the id. |
| F-REC-18 | System audio (default ON) + mic with gains | DONE (unit only) | `crates/platform`, `libs/recording-model`, `libs/ffmpeg` · unit 25; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-19 | Camera overlay (device, resolution, FPS, position, shape, width %, margin) | DONE (unit only) | `libs/ffmpeg`, `libs/recording-model` · unit 10; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-20 | Video bitrate, hardware encoder requirement | DONE (unit only) | `features/domain/recording`, `libs/ffmpeg`, `libs/recording-model` · unit 4; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-21 | Setup bar before recording (native path in the original; every backend in the rebuild, X7) | DONE | `libs/recording-model`, `features/domain/recording` · unit 13; E2E 3 pass |  |
| F-REC-22 | After recording: after-capture window → file task | DONE | `apps/desktop`, `features/domain/tasks`, `features/domain/recording` · unit 16; E2E 2 pass |  |
| F-REC-23 | FFmpeg check (missing, 32-bit, both sources None) | DONE (unit only) | `features/domain/recording`, `libs/ffmpeg` · unit 32; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-24 | FFmpeg download/update — **rebuild-only** (X10): the original only reports a missing FFmpeg | DONE (unit only) | `features/domain/recording` · unit 21; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-REC-25 | Audio-only recording (video source None + audio → m4a/opus/ogg/mp3) | DONE (unit only) | `libs/ffmpeg`, `features/domain/recording`, `libs/recording-model` · unit 6; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |

### 2.14. Scrolling capture, auto capture, watch folders (14)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-SCR-01 | Select window/region for scrolling | DONE | `libs/stitching`, `features/domain/scrolling` · unit 7; E2E 3 pass | Scrolling capture runs on macOS only (`capabilities.rs:104`). |
| F-SCR-02 | Start delay, auto scroll to top | DONE (unit only) | `features/domain/scrolling`, `libs/stitching` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). Scrolling capture runs on macOS only. |
| F-SCR-03 | Scroll methods wheel / down arrow / page down / scroll message, amount, delay | DONE (unit only) | `libs/stitching`, `crates/platform`, `features/domain/scrolling` · unit 6; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). Scrolling capture runs on macOS only. |
| F-SCR-04 | End on identical frames; stitching with ignore-bottom-edge | DONE (unit only) | `libs/stitching`, `features/domain/scrolling` · unit 15; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). Scrolling capture runs on macOS only. |
| F-SCR-05 | Region border during capture | DONE (unit only) | `libs/stitching` · unit 1; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). Scrolling capture runs on macOS only. |
| F-SCR-06 | Result preview, Upload / Copy, auto upload, options, help | PARTIAL | `features/domain/scrolling`, `libs/stitching` · unit 7; E2E 0 pass | Options are not saved across a restart (same as F-AUTO-01). Scrolling capture runs on macOS only (`features/catalog/src/capabilities.rs:104`). |
| F-AUTO-01 | Auto capture window (region, repeat, minimize, wait uploads) | PARTIAL | `features/domain/auto-capture` · unit 13; E2E 0 pass | Options are not saved across a restart (`features/domain/auto-capture/src/state.rs:30`: `the settings feature persists them later`). |
| F-AUTO-02 | Start/stop jobs without window | DONE | `features/domain/auto-capture`, `apps/desktop` · unit 10; E2E 4 pass |  |
| F-AUTO-03 | Annotate removed from auto captures | DONE (unit only) | `features/domain/auto-capture` · unit 8; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-WF-01 | Watch folders per default/workflow settings | DONE (unit only) | `features/domain/watch-folders`, `crates/platform`, `features/domain/workflows` · unit 14; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-WF-02 | Created-event only, filter, subdirectories | DONE (unit only) | `crates/platform`, `features/domain/watch-folders` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-WF-03 | Duplicate suppression 1 s; file-ready detection | DONE (unit only) | `features/domain/watch-folders` · unit 5; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-WF-04 | Move to screenshots folder | DONE | `features/domain/workflows` · unit 6; E2E 1 pass |  |
| F-WF-05 | Live update on settings change | DONE (unit only) | `features/domain/watch-folders` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |

### 2.15. Image editor (30)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-ED-01 | Modes: task annotate, task beautify, standalone (empty/file), beautifier tool | DONE | `features/domain/editor`, `features/catalog/tests`, `apps/desktop` · unit 18; E2E 5 pass |  |
| F-ED-02 | Editor start screen (new, open, recent, paste) | DONE | `features/domain/editor`, `libs/editor-core`, `apps/desktop` · unit 40; E2E 1 pass |  |
| F-ED-03 | Host callbacks copy/save/save as/print/pin/upload/continue | DONE | `features/domain/editor` · unit 6; E2E 0 pass / 1 not run | E2E row not run: `opens sized to a 1280 x 720 capture without decoding it on the main th` — the editor window is not built yet: B-22 |
| F-ED-04 | Exit confirmation when dirty; auto-close after task action; auto-copy | DONE | `libs/editor-core` · unit 1; E2E 1 pass |  |
| F-ED-05 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `features/domain/editor`, `libs/editor-core`, `libs/annotations` · unit 26; E2E 1 pass |  |
| F-ED-06 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `features/domain/editor` · unit 8; E2E 0 pass |  |
| F-ED-07 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `features/domain/editor` · unit 4; E2E 0 pass |  |
| F-ED-08 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `features/domain/editor`, `libs/editor-core` · unit 11; E2E 0 pass |  |
| F-ED-09 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `libs/editor-core`, `features/domain/editor` · unit 11; E2E 0 pass |  |
| F-ED-10 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `features/domain/editor` · unit 3; E2E 0 pass |  |
| F-ED-11 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations` · unit 2; E2E 0 pass |  |
| F-ED-12 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `features/domain/editor` · unit 29; E2E 0 pass |  |
| F-ED-13 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations` · unit 7; E2E 0 pass |  |
| F-ED-14 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations` · unit 6; E2E 0 pass |  |
| F-ED-15 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `libs/editor-core` · unit 3; E2E 2 pass |  |
| F-ED-16 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations` · unit 2; E2E 0 pass |  |
| F-ED-17 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `features/domain/editor` · unit 2; E2E 0 pass |  |
| F-ED-18 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `features/domain/editor`, `libs/annotations` · unit 2; E2E 1 pass |  |
| F-ED-19 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations`, `features/domain/editor`, `libs/editor-core` · unit 5; E2E 0 pass |  |
| F-ED-20 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations` · unit 1; E2E 0 pass |  |
| F-ED-21 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations` · unit 1; E2E 0 pass |  |
| F-ED-22 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `libs/annotations` · unit 1; E2E 0 pass |  |
| F-ED-23 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `features/domain/editor`, `libs/annotations` · unit 2; E2E 0 pass |  |
| F-ED-24 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut o… | DONE | `features/domain/editor`, `libs/editor-core`, `libs/annotations` · unit 4; E2E 0 pass |  |
| F-ED-25 | Annotation commands (copy/cut/paste, duplicate, delete, z-order, clear, number counter) | DONE | `features/domain/editor`, `libs/editor-core` · unit 10; E2E 0 pass |  |
| F-ED-26 | Image commands (new, open, recent, paste, crop, cut out, auto crop, resize image/canvas, rotate 90/180/custom, flip, fl… | DONE | `features/domain/editor`, `libs/editor-core` · unit 29; E2E 0 pass |  |
| F-ED-27 | Quick effects and full effects panel with live preview | DONE | `features/domain/editor`, `libs/editor-core` · unit 29; E2E 0 pass |  |
| F-ED-28 | Zoom/pan/fit, toolbars/settings/effects panels, toolbar customization | DONE | `features/domain/editor`, `libs/editor-core`, `crates/ui-kit` · unit 28; E2E 0 pass |  |
| F-ED-29 | Undo/redo history (50 mementos, 5 canvas snapshots) | DONE | `libs/editor-core` · unit 28; E2E 0 pass |  |
| F-ED-30 | Keyboard shortcuts (verified list) and per-tool hotkeys | DONE | `apps/desktop`, `features/domain/editor`, `libs/hotkeys-model` · unit 16; E2E 0 pass |  |

### 2.16. Image effects, beautifier, pin to screen, image viewer (13)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-FX-01 | Editor effect catalog: 232 (adjustments 32, manipulations 34, drawings 13, filters 153) | DONE | `libs/effects`, `apps/cli` · unit 183; E2E 0 pass |  |
| F-FX-02 | Legacy `ImageEffectsLib` effects (51) ported 1:1 with every parameter; presets round-trip in the `$type` form (property… | DONE | `libs/effects`, `apps/cli` · unit 95; E2E 0 pass |  |
| F-FX-03 | Presets (list, selected, random), dialog after capture | DONE | `features/domain/effects`, `libs/effects`, `features/domain/tasks` · unit 21; E2E 6 pass |  |
| F-FX-04 | Effects tool window (source from file/clipboard, preview, save, upload) | DONE | `features/domain/effects` · unit 1; E2E 1 pass |  |
| F-FX-05 | `.sxie` import (extract assets, open preset window, offer enabling effects) with the path, size and content guards of f… | PARTIAL | `libs/effects`, `apps/cli` · unit 17; E2E 1 pass | Opening a `.sxie` from the command line or by double-click is deferred (`import-image-effect`, `jobs/src/commands.rs:505`). The in-app import has tagged unit tests (not re-read). |
| F-FX-06 | `.sxie` packager | DONE | `libs/effects`, `libs/zip-safe` · unit 5; E2E 0 pass |  |
| F-BEA-01 | Beautifier = the editor's Background panel (type Gradient/Color/Transparent/Image/Wallpaper, gradient presets, margin, … | DONE | `libs/beautify`, `features/domain/editor` · unit 34; E2E 1 pass |  |
| F-PIN-01 | Pin startup window (screen region / clipboard / file) | DONE | `features/domain/pin`, `features/catalog/tests` · unit 6; E2E 0 pass |  |
| F-PIN-02 | Pin jobs (from screen at region location, clipboard, file, close all) | DONE | `features/domain/pin`, `apps/desktop` · unit 10; E2E 1 pass |  |
| F-PIN-03 | Pinned window: topmost, scale, opacity, HQ scaling, placement/offset, keep center, background, shadow, border | DONE | `libs/capture-math`, `features/domain/pin` · unit 11; E2E 1 pass |  |
| F-PIN-04 | Interactions: drag, double-click minimize, wheel zoom, Ctrl+wheel opacity, middle reset, right close, arrows, Ctrl+C, +… | DONE | `libs/capture-math` · unit 6; E2E 0 pass |  |
| F-PIN-05 | Pin options window | DONE | `features/domain/pin` · unit 3; E2E 0 pass |  |
| F-VIEW-01 | Image viewer (single, list with index, open; Ctrl+wheel zoom at the pointer, wheel/arrow navigation, Esc/Enter/Space cl… | DONE | `features/domain/viewer`, `apps/desktop` · unit 17; E2E 5 pass / 1 not run | E2E row not run: `holds the picture the wheel over the stage steps to the next picture o` — the image viewer window is not built yet: B-28 |

### 2.17. Tools (32) (32)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-T-01 | OCR: region/file/task sources, silent mode, `.txt` sidecar, languages, scale, single line, auto copy, service links edi… | DONE | `features/domain/tools-data`, `libs/tools-data`, `apps/cli` · unit 40; E2E 7 pass |  |
| F-T-02 | QR code: encode (preview, copy, save PNG/SVG, upload), decode (file, screen, region, multiple) | DONE | `libs/tools-data`, `features/domain/tools-data`, `apps/cli` · unit 38; E2E 0 pass |  |
| F-T-03 | Color picker: models, alpha, recent colors, eyedropper | DONE (unit only) | `libs/color`, `features/domain/tools-screen` · unit 47; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-T-04 | Screen color picker: magnifier, info text, Format/FormatCtrl copy, toast | DONE | `features/domain/tools-screen`, `apps/desktop` · unit 15; E2E 1 pass |  |
| F-T-05 | Hash checker: 6 algorithms, compare files/hash, progress, stop | DONE | `libs/tools-data`, `features/domain/tools-data`, `apps/cli` · unit 26; E2E 0 pass |  |
| F-T-06 | Metadata: read many containers, copy all, open URLs, strip with confirm; strip job in place | DONE | `libs/metadata`, `features/domain/tools-data`, `apps/desktop` · unit 84; E2E 0 pass |  |
| F-T-07 | Analyze image: 4 providers, models, custom URL, reasoning/verbosity, prompt presets, region/file, copy, auto start/copy… | DONE (unit only) | `libs/tools-data`, `features/domain/tools-image` · unit 18; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-T-08 | Directory indexer: window (4 outputs, options, CSS, save, upload) and silent job | DONE | `libs/tools-data`, `features/domain/tools-data`, `apps/cli` · unit 41; E2E 1 pass |  |
| F-T-09 | Image combiner: list ops, orientation, alignment, space, wrap, autofill, preview → image task | DONE | `libs/tools-image`, `features/domain/tools-image`, `apps/desktop` · unit 32; E2E 0 pass |  |
| F-T-10 | Image splitter: rows, columns, output folder | DONE | `libs/tools-image`, `apps/desktop`, `features/domain/tools-image` · unit 20; E2E 3 pass |  |
| F-T-11 | Image resizer: Fill/Fit/Stretch, size, background, quality, PNG/JPEG, folder, name | DONE | `features/domain/tools-image`, `libs/tools-image`, `apps/cli` · unit 16; E2E 1 pass |  |
| F-T-12 | Image converter: PNG/JPEG/WebP/GIF/BMP with quality/compression/filter/subsampling/GIF quality, size preview | DONE | `libs/tools-image`, `features/domain/tools-image`, `apps/desktop` · unit 14; E2E 1 pass |  |
| F-T-13 | Image watermark: text/image, size, color, scale, position, margin, opacity, rotation, preview | DONE | `features/domain/tools-image`, `libs/beautify`, `apps/cli` · unit 21; E2E 1 pass |  |
| F-T-14 | Image thumbnailer: size, quality, folder, name | DONE | `libs/tools-image`, `features/domain/tools-image`, `apps/cli` · unit 8; E2E 0 pass |  |
| F-T-15 | Image comparer: Slider or DiffView mode, similarity | DONE | `libs/tools-image`, `features/domain/tools-image`, `apps/cli` · unit 12; E2E 0 pass |  |
| F-T-16 | Icon converter: ICO sizes 16–256, 8/32-bit, details, preview | DONE | `features/domain/tools-image`, `libs/tools-image`, `apps/cli` · unit 11; E2E 2 pass |  |
| F-T-17 | Background remover: user-supplied models folder, refresh, guide, device Auto/GPU/CPU, remove, save/save as | NOT VERIFIED | `libs/tools-image`, `features/domain/tools-image`, `crates/platform` · unit 16; E2E 2 pass | Unit tests pass with a fake ML model; no committed test runs the real ONNX runtime (v4/05 G-5). |
| F-T-18 | Video converter: 15 codecs, quality/bitrate, custom args, progress, stop, auto open folder, error line | DONE | `features/domain/tools-video` · unit 19; E2E 2 pass |  |
| F-T-19 | Video trimmer: timeline, start/end, step, play, export lossless/re-encode, reset | DONE | `features/domain/tools-video` · unit 21; E2E 2 pass |  |
| F-T-20 | Video thumbnailer: count, random, sheet options, output location, upload thumbnails | DONE | `features/domain/tools-video`, `apps/desktop` · unit 16; E2E 1 pass |  |
| F-T-21 | Video player: open (Ctrl+O, drop), play/pause, seek ±5 s, volume, mute, step, fullscreen (F11/Alt+Enter) | DONE | `features/domain/tools-video` · unit 10; E2E 1 pass |  |
| F-T-22 | Animated GIF maker: images, one global delay, loop/repeat, preview, create | DONE (unit only) | `features/domain/tools-video` · unit 8; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-T-23 | Animated GIF trimmer: frames, start/end, step, play, export Lossless or Re-encode | DONE (unit only) | `features/domain/tools-video` · unit 17; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-T-24 | Borderless window: pick window, remember title, exclude taskbar, auto close; active-window toggles | DONE | `features/domain/tools-screen`, `apps/desktop` · unit 19; E2E 1 pass |  |
| F-T-25 | Inspect window: list, pick window/control, details, copy, always on top, opacity | DONE | `features/domain/tools-screen`, `crates/platform`, `apps/desktop` · unit 10; E2E 3 pass |  |
| F-T-26 | Ruler: colour-run line measure, snapped rectangle, tolerance wheel, axis keys, remove/clear, copy | DONE | `libs/tools-data`, `features/domain/tools-screen` · unit 23; E2E 0 pass |  |
| F-T-27 | Mouse highlighter: hooks, modes, clicks, ripples, fade, auto activate | DONE | `features/domain/tools-screen`, `apps/desktop`, `libs/tools-data` · unit 34; E2E 2 pass |  |
| F-T-28 | Clipboard viewer: formats, preview, refresh, clear | DONE | `features/domain/tools-screen` · unit 8; E2E 1 pass |  |
| F-T-29 | Monitor test: RGB, grayscale, gradient, pattern, motion/tearing | DONE | `libs/tools-data` · unit 7; E2E 1 pass |  |
| F-T-30 | Network monitor: target, interval, latency stats, chart, event log, log file | DONE | `features/domain/tools-screen`, `libs/tools-data` · unit 19; E2E 1 pass |  |
| F-T-31 | Remote storage browser: providers, browse, sort, view, URLs, download, upload, folder, rename, delete | DONE | `features/domain/remote-storage`, `apps/desktop` · unit 33; E2E 4 pass |  |
| F-T-32 | Actions (external programs): filter, args tokens, output extension, hidden window, delete input, defaults | DONE (unit only) | `features/domain/actions`, `apps/cli` · unit 6; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |

### 2.18. Integration (13)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-INT-01 | Startup-only flags (silent/s, multi/m, portable/p, sandbox, NoHotkeys, AutoClose; `-uninstall` is Steam-only, D11) | DONE | `libs/cli-args`, `apps/desktop` · unit 3; E2E 1 pass / 3 not run | E2E row not run: `a login launch comes up in the tray with the hotkeys and no main windo` — the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51 (+2 more) |
| F-INT-02 | Runtime commands (-CustomUploader, -ImageEffect, -<Job> [file], -workflow, -task, -NativeMessagingInput, bare paths/URL… | PARTIAL | `libs/cli-args` · unit 11; E2E 0 pass | `-CustomUploader` works (`app.rs` `run_command_line`). `-ImageEffect`, a bare path or URL, `-<Job> <file>` and `-NativeMessagingInput` are put on the `deferred` list and never run (`jobs/src/commands.rs:505-508`; `app.rs:1107` says `the other launch intents stay deferred`). |
| F-INT-03 | Native messaging host + 5 actions + default (data URL images) | NOT DONE | `libs/native-message`, `apps/native-host`, `features/domain/integration` · unit 17; E2E 0 pass | The native host saves the message and starts the app with `-NativeMessagingInput <file>`, but the app files it as deferred and never runs it (`jobs/src/commands.rs:506`). `handle_native_messaging_input` and `plan_native_message` are called only by tests. No E2E test exists. |
| F-INT-04 | Chrome / Firefox host registration | DONE (unit only) | `libs/native-message`, `apps/native-host`, `features/domain/integration` · unit 7; E2E 0 pass | Manifests are registered, but the extension does nothing until F-INT-03 is wired. No E2E test. |
| F-INT-05 | Explorer "Upload with ShareX" (files, folders) | NOT DONE (macOS) | `features/core/settings`, `features/domain/integration`, `apps/desktop` · unit 3; E2E 0 pass | No Finder entry on macOS: the macOS branch registers only the login item and the two browser manifests (`features/domain/integration/src/os.rs:131-165`). Windows and Linux code exists and was not run. `$TS` also lacks it (`docs/flow/18-cli-native-messaging-integration.md:203`: `macOS has no handler adapter yet`). |
| F-INT-06 | "Edit with ShareX" for images | NOT DONE (macOS) | `features/domain/integration`, `features/catalog/tests` · unit 12; E2E 0 pass | No Finder entry on macOS: the macOS branch registers only the login item and the two browser manifests (`features/domain/integration/src/os.rs:131-165`). Windows and Linux code exists and was not run. `$TS` also lacks it (`docs/flow/18-cli-native-messaging-integration.md:203`: `macOS has no handler adapter yet`). |
| F-INT-07 | Send To shortcut | PLATFORM | `features/domain/integration` · unit 7; E2E 0 pass | Windows-only in the original. Code is tagged, but it was not built or run on Windows here; nothing on macOS. |
| F-INT-08 | Run at startup (states incl. policy and user-disabled) | DONE (unit only) | `features/domain/integration`, `apps/desktop` · unit 17; E2E 0 pass / 3 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `a login launch comes up in the tray with the hotkeys and no main windo` — the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51 (+2 more) |
| F-INT-09 | `.sxcu` / `.sxie` associations (+ re-register missing at startup, except portable) | PARTIAL | `features/domain/integration`, `apps/desktop` · unit 11; E2E 3 pass | `.sxcu` and `.sxie` file types are not registered on macOS (`os.rs:131-165` has no handler adapter; flow 18 line 203 says the same of `$TS`); Windows and Linux code exists and was not run. |
| F-INT-10 | Uninstall cleanup (installer-driven; X13) | DONE (unit only) | `features/domain/integration` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-INT-13 | Installer tasks: desktop shortcut, context menu, Send To, startup, browser support, "Disable Print Screen key for Snipp… | DONE (unit only) | `features/domain/integration` · unit 4; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). The installer is for Windows; not built or run here. |
| F-INT-11 | Steam launcher / show in app | OUT OF SCOPE | — · no unit test; E2E 0 pass | Decision D11 (`xtask/src/trace/mod.rs` `PRE_EXEMPT`); no Rust code is expected. |
| F-INT-12 | Microsoft Store build (startup task API) | OUT OF SCOPE | — · no unit test; E2E 0 pass | Decision D11 (`xtask/src/trace/mod.rs` `PRE_EXEMPT`); no Rust code is expected. |

### 2.19. Main window, tray, toolbars (21)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-UI-01 | Main navigation menu (all entries) | DONE | `libs/menu-model` · unit 1; E2E 5 pass / 1 not run | E2E row not run: `a running upload s tile has a progress bar that goes away when the tas` — needs capture fake (R5-10) and upload (R7-13) |
| F-UI-02 | Capture submenu incl. window list with icons, monitor list, show cursor toggle, delay presets | DONE | `libs/menu-model`, `features/domain/capture`, `features/domain/main-window` · unit 14; E2E 2 pass / 1 not run | E2E row not run: `settings changes rebuild the menus from the last read and coming back ` — needs a counter of the window listings the platform helper was asked for: B-53 (performance and soak) |
| F-UI-03 | Upload submenu | DONE | `crates/ui-kit`, `libs/menu-model` · unit 9; E2E 0 pass |  |
| F-UI-04 | Tools submenu by category; hidden tools (`HiddenTools`) | DONE | `libs/menu-model` · unit 4; E2E 0 pass |  |
| F-UI-05 | After capture / after upload checkable menus (preset submenu) | DONE | `libs/menu-model` · unit 2; E2E 0 pass |  |
| F-UI-06 | Destinations radio menus | DONE | `libs/menu-model` · unit 4; E2E 1 pass |  |
| F-UI-07 | Debug menu, donate, social links, about | DONE | `libs/menu-model` · unit 1; E2E 0 pass |  |
| F-UI-08 | Task list view and thumbnail view | PARTIAL | `features/domain/main-window`, `libs/menu-model` · unit 20; E2E 4 pass / 4 not run | Thumbnail view only. The original's list view of the main window is missing (`$TS` lacks it too: `docs/flow/19-main-window-and-tray.md:119` says `Status: not implemented yet for the list view`). |
| F-UI-09 | Hotkey hint when empty | DONE | `features/domain/main-window` · unit 2; E2E 1 pass |  |
| F-UI-10 | Theme toggle, always on top, window chrome | DONE | `features/domain/main-window` · unit 2; E2E 0 pass |  |
| F-UI-11 | Remember position/size | DONE (unit only) | `libs/menu-model` · unit 2; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-UI-12 | Tray icon (white variant, progress), visibility | DONE | `libs/menu-model` · unit 4; E2E 1 pass |  |
| F-UI-13 | Tray left/double/middle click actions with timing | DONE | `libs/menu-model` · unit 3; E2E 2 pass / 4 not run | E2E row not run: `o1 c01 opens with every option allow enlarge and center depend on auto` — needs the print options window (S-COM-07): B-48 (+3 more) |
| F-UI-14 | Tray menu (all entries, auto-expand capture) | DONE | `libs/menu-model` · unit 7; E2E 1 pass |  |
| F-UI-15 | Actions toolbar (jobs, move, lock, topmost, position, editor, run at startup) | DONE | `features/domain/actions-toolbar`, `libs/menu-model` · unit 6; E2E 0 pass / 4 not run | E2E row not run: `lists one row per job of the toolbar in a list` — editor not built (R9-07) (+3 more) |
| F-UI-16 | Drag-and-drop window (size, offset, alignment, opacities) | DONE | `features/domain/tasks`, `libs/pipeline-plan`, `apps/desktop` · unit 8; E2E 1 pass / 1 not run | E2E row not run: `is placed by dropsize dropoffset and dropalignment uses dropopacity an` — Placement and Esc: covered by shell-toast `the drop window opens where its settings name and esc closes it`. O |
| F-UI-17 | About window (versions, licenses, links) | DONE | `crates/shell` · unit 1; E2E 0 pass |  |
| F-UI-18 | Application settings window (all pages + search) | DONE | `features/core/settings` · unit 26; E2E 17 pass / 10 not run | E2E row not run: `a search without a match shows the empty message and clearing it bring` — the navigation search filters page titles only and has no empty message: B-16 follow-up (R5-13 application set (+9 more) |
| F-UI-19 | Task settings window (all pages, UseDefault toggles) | DONE | `features/domain/workflows`, `crates/ui-kit`, `features/domain/actions` · unit 43; E2E 24 pass / 11 not run | E2E row not run: `a workflow s task page lists every after upload flag the override swit` — the workflow Task page opens from a hotkey row's Edit task, which needs the workflow editing flow: B-15 (pipel (+10 more) |
| F-UI-20 | Generic dialogs: message box, input box, output box, select box, error window with log link, print preview | DONE | `crates/shell`, `features/core/appearance`, `crates/ui-kit` · unit 39; E2E 4 pass / 6 not run | E2E row not run: `shows the message and details with open log file continue and quit con` — needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up (+5 more) |
| F-UI-21 | ShareX Clicker and shader easter eggs | OUT OF SCOPE | `features/core/permissions` · unit 2; E2E 0 pass | Decision D11 (`xtask/src/trace/mod.rs` `PRE_EXEMPT`); no Rust code is expected. |

### 2.20. Localization, theme, updates (11)

| Id | Old function | Status | New (where · tests) | Missing |
|---|---|---|---|---|
| F-L10N-01 | 29 languages + automatic; live switch (deviation X11: the original needs a restart) | DONE (unit only) | `xtask/src`, `features/core/appearance` · unit 7; E2E 0 pass / 1 not run | No E2E test names it (`trace --side e2e` lists it as a gap). E2E row not run: `choosing a language switches every open window at once right to left l` — the language switch of open windows and the right-to-left mirroring need the translations and themes E2E: B-51 |
| F-L10N-02 | Translation validation scripts (English allow-list) | DONE | `libs/l10n` · unit 4; E2E 0 pass |  |
| F-THEME-01 | Theme options (system/light/dark, accent, system accent) | PARTIAL | `features/core/appearance` · unit 3; E2E 0 pass / 1 not run | System accent and custom accent colour are saved and shown but nothing reads them (`xtask/settings-readers.allow`: `themeOptions.useSystemAccentColor # GAP`, `themeOptions.accentColorHex # GAP`). |
| F-UPD-01 | Update check with channels Release / PreRelease / Dev (flow 01 §8) | DONE (unit only) | `features/domain/update`, `apps/desktop` · unit 30; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). The update window is never opened by an E2E test. |
| F-UPD-02 | Auto update allowed unless policy | DONE (unit only) | `features/domain/update`, `apps/desktop` · unit 7; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-UPD-03 | Update message window + downloader | DONE (unit only) | `features/domain/update`, `crates/platform`, `apps/desktop` · unit 19; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). The update window is never opened by an E2E test. |
| F-UPD-04 | Download dev build / AppVeyor build (debug) | DONE | `features/domain/update` · unit 2; E2E 1 pass |  |
| F-UPD-05 | FFmpeg update checker (dead code in the original; rebuild-only, X10) | DONE | `features/domain/recording` · unit 2; E2E 0 pass |  |
| F-UPD-06 | Portable mode updates (open the release page) | DONE (unit only) | `features/domain/update` · unit 3; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-UPD-07 | Hourly auto-check from start; "No" stops checks for the session; no check while the update window is open (flow 01 §8) | DONE (unit only) | `features/domain/update`, `apps/desktop` · unit 11; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |
| F-UPD-08 | Downloaded installer signature verified before running; silent install (`/UPDATE /SILENT`) (flow 01 §8) | DONE (unit only) | `features/domain/update`, `crates/platform`, `apps/desktop` · unit 15; E2E 0 pass | No E2E test names it (`trace --side e2e` lists it as a gap). |

## 3. The 81 jobs

Old: `docs/flow/04-job-dispatch.md`, the 81 jobs of `JobKind` (`crates/contracts/src/jobs.rs`). New: every job has a handler (`features/catalog/src/pending.rs`: `pub const PENDING: &[(&str, &[JobKind])] = &[];`). E2E: `w3-mac-jobs` fires each job once.

Result: 70 DONE, 4 PARTIAL (macOS), 3 NOT VERIFIED, 3 PARTIAL, 1 PARTIAL (macOS only).

| Job | Status | Note |
|---|---|---|
| FileUpload | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| FolderUpload | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ClipboardUpload | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ClipboardUploadWithContentViewer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| UploadText | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| UploadURL | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| DragDropUpload | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ShortenURL | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| StopUploads | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| PrintScreen | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ActiveWindow | NOT VERIFIED | The fake capture cannot capture a window, so the E2E row is not run; no test captures a real window (`capture_windows` is not ported). |
| CustomWindow | NOT VERIFIED | Same as ActiveWindow. |
| ActiveMonitor | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| RectangleRegion | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| CustomRegion | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| LastRegion | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ScrollingCapture | PARTIAL (macOS only) | Runs on macOS only (`capabilities.rs:104`). |
| AutoCapture | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| StartAutoCapture | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| StopAutoCapture | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ScreenRecorder | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ScreenRecorderActiveWindow | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ScreenRecorderCustomRegion | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| StartScreenRecorder | PARTIAL | Without a last region the recorder answers `not started`; `$TS` falls back to the custom region (E2E row not run). |
| ScreenRecorderGIF | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ScreenRecorderGIFActiveWindow | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ScreenRecorderGIFCustomRegion | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| StartScreenRecorderGIF | PARTIAL | Same as StartScreenRecorder. |
| StopScreenRecording | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| PauseScreenRecording | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| AbortScreenRecording | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ColorPicker | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ScreenColorPicker | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| Ruler | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| MouseHighlighter | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| PinToScreen | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| PinToScreenFromScreen | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| PinToScreenFromClipboard | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| PinToScreenFromFile | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| PinToScreenCloseAll | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageEditor | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageBeautifier | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageEffects | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageViewer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| BackgroundRemover | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageComparer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| IconConverter | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageCombiner | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageSplitter | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageResizer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageConverter | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageWatermark | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ImageThumbnailer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| VideoConverter | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| VideoTrimmer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| VideoThumbnailer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| AnalyzeImage | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| OCR | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| QRCode | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| QRCodeDecodeFromScreen | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| QRCodeScanRegion | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| HashCheck | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| Metadata | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| StripMetadata | PARTIAL | The result message has no toast yet (the data tools' silent-mode sink is empty; E2E row not run). |
| IndexFolder | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ClipboardViewer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| BorderlessWindow | PARTIAL (macOS) | `WindowBorderless` is `Partial` on macOS. |
| ActiveWindowBorderless | PARTIAL (macOS) | macOS offers no public API to restyle another app's window (`capabilities.rs:124-128`); E2E row not run. |
| ActiveWindowTopMost | PARTIAL (macOS) | Same: `WindowTopmost` is `Partial` on macOS; E2E row not run. |
| InspectWindow | PARTIAL (macOS) | `WindowInspect` is `Partial` on macOS. |
| NetworkMonitor | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| MonitorTest | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| DisableHotkeys | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| OpenMainWindow | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| OpenScreenshotsFolder | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| OpenHistory | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| OpenImageHistory | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ToggleActionsToolbar | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| ToggleTrayMenu | NOT VERIFIED | The job pops the real macOS menu and blocks until a person closes it, so no E2E can run it. |
| ExitShareX | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |
| AnimatedGifTrimmer | DONE | E2E fires the job once and checks that a window opens or a task starts, not the tool's result. |

## 4. Is the inventory out of date? Can it be the checklist?

| Check | Result | Verbatim evidence | Why it supports the conclusion |
|---|---|---|---|
| Same as the origin? | Yes, identical to the `$TS` pin | `diff <(git show 6f1119d1:docs/review/sharex-functionality-inventory.md) docs/review/sharex-functionality-inventory.md` printed nothing; `diff exit=0` | No row was added, removed or changed since the pin, so it cannot be "behind" `$TS`. |
| Does the Electron checkout differ from the pin? | Only its E2E report | `git status --short`: ` M apps/desktop/e2e/E2E-REPORT.md`; `git diff --stat`: `1 file changed, 299 insertions(+), 1 deletion(-)`; lines: 7979 committed, 8277 in the working copy | The origin's **source** equals the pin. Only the report grew: it now lists 37 cases the origin itself has not written ([02](02-e2e-comparison.md) §5). |
| Has a status per row? | No | Header: "Tick status lives in `STATUS.md` (cards) and in the parity audit (P7-23)" | A reader cannot tell from this file what is done. This review is that status. |
| Owner cards usable for Rust? | No | Column "Card" holds `P3-07`, `P5-17`; Rust cards are `R5-08`, `R9-07`. The map is in `xtask/src/trace/ports.rs`; `trace` prints `F-APP-03 (R5-08)` | A person following the inventory lands on `$TS` cards that do not exist in this repo. |
| Lists the rebuild-only functions? | No | `F-NEW-02` is tagged in `checklist_page.rs` and `shell_app_windows.rs` but has no row in the inventory: `grep -rl F-NEW docs apps features crates xtask` printed only `apps/desktop/tests/e2e/{E2E-REPORT.md,shell_app_windows.rs,checklist_page.rs}`. `S-NEW-01..10` exist only in the design index (`docs/design/README.md`, `screens/13-rebuild-only.md`) | Onboarding, Checklist page, macOS menus, FFmpeg-missing prompt, OCR packs, server-trust prompt and the recorder's voice button are real functions with no inventory row. |
| Are the counts right? | One is off | §0 summary: "Localization, theme, updates 12". Rows: F-L10N 2 + F-THEME 1 + F-UPD 8 = 11. All other 18 summary counts equal the row counts; the rows add up to 468 | A stale number in the spec means a reader may look for a function that has no row. |
| Open decisions? | Recorded as proposals only | §22 "Original behaviours to decide on", rows Q1-Q15, column "Proposed handling"; Q3 says "(owner to confirm)", Q4 "optionally persist (owner)" | The file records no decision for Q3 (restore `History.db` on `.sxb` import) or Q4 (persist the last region). |

**What to do (documents only, owner's decision):** add a `Rust owner` and a `Status` column (the generator is
`xtask trace`); add rows for the rebuild-only functions; close Q1-Q15 or mark them open. I did **not** edit the
inventory: it is the spec, and changing it needs the owner's approval.

**Answer:** the inventory is not behind the old app, so it is the right list of *old* functions, and §2 above uses it as such. It is not a working checklist of the *Rust* build until it gets a status column; this file is that status as of `72a10861`.

## 5. By area, and what is not a gap

| Inventory section | F ids | DONE (E2E passes) | DONE (unit only) | PARTIAL | FAILING | NOT DONE / NOT VERIFIED | Platform / out of scope |
|---|---|---|---|---|---|---|---|
| 1. App lifecycle, system policies, logging | 22 | 11 | 5 | 2 | 2 | 2 | 0 |
| 2. Settings and data files | 20 | 11 | 9 | 0 | 0 | 0 | 0 |
| 3. Workflows and hotkeys | 14 | 6 | 7 | 1 | 0 | 0 | 0 |
| 5. Capture | 20 | 4 | 13 | 0 | 0 | 0 | 3 |
| 6. Region capture overlay | 22 | 20 | 2 | 0 | 0 | 0 | 0 |
| 7. After-capture pipeline (image tasks) | 32 | 24 | 7 | 1 | 0 | 0 | 0 |
| 8. Upload and after-upload | 39 | 35 | 3 | 1 | 0 | 0 | 0 |
| 9. Destinations (78) | 78 | 67 | 0 | 11 | 0 | 0 | 0 |
| 10. Custom uploaders and OAuth | 20 | 13 | 0 | 7 | 0 | 0 | 0 |
| 11. Task queue, notifications, task actions | 30 | 28 | 0 | 2 | 0 | 0 | 0 |
| 12. History | 12 | 11 | 0 | 0 | 1 | 0 | 0 |
| 13. Screen recording | 25 | 9 | 15 | 1 | 0 | 0 | 0 |
| 14. Scrolling capture, auto capture, watch folders | 14 | 3 | 9 | 2 | 0 | 0 | 0 |
| 15. Image editor | 30 | 30 | 0 | 0 | 0 | 0 | 0 |
| 16. Image effects, beautifier, pin to screen, image viewer | 13 | 12 | 0 | 1 | 0 | 0 | 0 |
| 17. Tools (32) | 32 | 26 | 5 | 0 | 0 | 1 | 0 |
| 18. Integration | 13 | 1 | 4 | 2 | 0 | 3 | 3 |
| 19. Main window, tray, toolbars | 21 | 18 | 1 | 1 | 0 | 0 | 1 |
| 20. Localization, theme, updates | 11 | 3 | 7 | 1 | 0 | 0 | 0 |

### 5.1 Not gaps (so nobody re-opens them)

- **Out of scope by decision (D11):** F-CAP-18 (HDR colour), F-INT-11 (Steam), F-INT-12 (Microsoft Store), F-UI-21 (Clicker
  and shader easter eggs). `xtask/src/trace/mod.rs` lists the same four as `PRE_EXEMPT`.
- **Platform capability, not a bug:** F-CAP-03 (hide desktop icons), F-CAP-17 (auto-hide taskbar), F-APP-19 "restart as
  administrator", `CaptureShadowOffset`, `CaptureAutoHideTaskbar` are Windows-only (`settings-readers.allow`, kind PLATFORM).
- **Parity with `$TS`:** `bufferSizePower`, `recentTasksShowInMainWindow`, `ToastWindowSize`, `ToastWindowButtonSize`
  (`settings-readers.allow`, kind PARITY).

### 5.2 Closed since v4/01 and v4/03

- G-1 (a recording keeps its run's task settings), "disable hotkeys on fullscreen", URL download for URL upload: v4/05 §1
  lists their code; I did not re-read them.
- The `PENDING` list is empty (re-read today): `features/catalog/src/pending.rs`: `pub const PENDING: &[(&str, &[JobKind])] = &[];`

## 6. What to do, in order

1. **One card for the launch intents** (F-INT-02, F-INT-03, F-APP-17, F-HK-13, F-FX-05): `import-image-effect`, `upload-url`, `upload-file`, `native-messaging-input`. Write the red E2E cases first: start the app with `-NativeMessagingInput <fixture>`, with a file argument, with `-AutoClose <file>`, and with `-task <workflow> <file>`. Each must start from the command line, not from `tasks.configure_pipeline`.
2. **Owner decision on the 11 OAuth client ids** (F-CU-12..20, F-DST-001 and ten more): register them, or change the default image destination to one that needs no key. Say it in the UI either way.
3. **Small cards, each test-first:** F-TASK-27 (Run action submenu), F-PIPE-28 (expand `%Variables%`), F-AUTO-01 and F-SCR-06 (persist options), F-THEME-01 (read the accent colour).
4. **Owner decisions:** F-TASK-29 (drag-out needs an ADR), F-INT-05/06/09 (macOS Finder verbs and file types: build or label as a platform limit), F-UI-08 (list view: `$TS` lacks it).
5. **Layout:** write the missing screen openers, fix the wrong window sizes, then gate `parity` in CI (v4/05 §3).
6. **E2E for the 87 unit-only functions** (§2.0), starting with Recording and Capture: [02](02-e2e-comparison.md) §6 lists the ids.
7. **Inventory:** add the status and Rust-owner columns and the rebuild-only rows (§4).

## 7. How this was checked, and what was not

**Run today** (read-only; no build, because the data volume has 892 MiB free):

| Command | Output (verbatim) |
|---|---|
| `./target/debug/xtask trace --side e2e --verbose` | `trace (report, e2e): 788 ids checked, 267 with gaps` |
| `./target/debug/xtask trace --verbose` | `trace (report, unit): 788 ids checked, 36 with gaps` |
| `./target/debug/xtask settings-readers` | `xtask settings-readers: ok (261 paths, 1304 files, 9 allowed)` |
| `./target/debug/xtask orig-check` | `xtask orig-check: ok (6f1119d1:docs/reseach/shareX_old = f40d43e760a10967eddce19db2e0e79b0cc0bd23)` |
| a script over the 2,001 `.rs` files for `Covers: [ID]` lines | 802 ids tagged; 461 of the 468 inventory F ids have a tag; the 7 without are F-APP-03, F-APP-04, F-APP-18, F-REC-17 and the D11 ids F-CAP-18, F-INT-11, F-INT-12 |

The `xtask` binary was built at 18:58 and the tree is 3 commits newer; `trace` only reads documents and test sources and its numbers equal v4/05, so I used it instead of rebuilding.

**Code read** (file:line given in §1): `features/domain/jobs/src/commands.rs`, `apps/desktop/src/app.rs` and `lib.rs`, `features/domain/tasks/src/commands.rs`, `features/domain/main-window/src/ui/window.rs` and `task_menu.rs`, `libs/http-codec/src/registrations.rs`, `features/domain/tasks/src/pipeline/image_steps.rs`, `features/domain/auto-capture/src/state.rs`, `features/catalog/src/pending.rs` and `capabilities.rs`, `features/domain/integration/src/os.rs`, `crates/shell/src/kinds.rs`, `xtask/settings-readers.allow`.

**Not checked:**

| Item | Why | How to check |
|---|---|---|
| Any function in the running app | Documents only; no build or test was run | `cargo xtask e2e` on a display at least 1,300 px wide; the NOT VERIFIED table of `docs/plan/v4/05-flow-and-core-functionality-review.md` §5 |
| That a tagged test is strong | A tag names the id; it does not prove the test fails when the function breaks | read the test; `docs/plan/v4/05` §6.3 |
| The "DONE" rows that have no code citation | I did not read all 468 implementations; DONE rests on tags and the Rust E2E report | open the crate named in the `New` column |
| Windows and Linux | Not built here | CI runners; `cargo check --target x86_64-pc-windows-msvc` |
| The destinations the inventory marks `verify` (30), `probe` (10) or `D9 candidate` (11) against the live services | Needs network and accounts; the inventory says the P5-01 audit (D9) confirms them | `docs/review/sharex-functionality-inventory.md:235` |
| Layout | `cargo xtask parity` not re-run | `cargo xtask e2e --suite layout_parity && cargo xtask parity` |
| FR-30 (F-REC-14), G-3 (F-APP-06), G-5 (F-T-17) | Carried from v4/05, not re-read | `docs/plan/v4/05` §1 |
