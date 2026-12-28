# Flow specifications (original ShareX behaviour)

These documents describe **what the original ShareX 21 does**, step by step, read from its source at
`docs/reseach/shareX_old/` (cited as `$ORIG`, HEAD `f9607b8f8f`). They are the acceptance reference for the
rebuild, the role Git Extensions' `L3-flows` played for GitExt. Plan cards cite them as `docs/flow/<file>.md`.

- **Scope:** behaviour and data, not visual design (design is refined later; see `docs/design/`).
- **Fidelity:** each step names the original type/member. Conditions use the original setting names.
- **Deviation:** marks a place where the rebuild deliberately behaves differently (with the reason). Everything not
  marked is to be reproduced as written.
- **Sequence diagrams:** each flow file has a `## Sequence diagram` section (Mermaid `sequenceDiagram`) showing the
  rebuild's implemented main flow. A step marked `Status: not implemented yet` is planned but not in code yet.
- **Test scenarios** at the end of each file are a table with stable IDs (`FS-<flow>-<nn>`, 205 in total). Each
  scenario must have a unit/service test **and** a desktop E2E test tagged with its ID; the table names the card that
  writes each (coverage contract: [`../testing/README.md`](../testing/README.md) §7).
- Companion inventory of every function and setting: [`../review/sharex-functionality-inventory.md`](../review/sharex-functionality-inventory.md)
  and [`../review/sharex-settings-reference.md`](../review/sharex-settings-reference.md).

## Index

| # | File | Covers |
|---|---|---|
| 01 | [`01-app-lifecycle.md`](01-app-lifecycle.md) | Startup, single instance, personal folder, system policies, start screen, shutdown, restart, OS session end |
| 02 | [`02-settings-lifecycle.md`](02-settings-lifecycle.md) | Load with fallbacks, upgrades, save (atomic + backups), export/import `.sxb`, reset, cleanup, history migration |
| 03 | [`03-hotkeys-and-workflows.md`](03-hotkeys-and-workflows.md) | Workflows, effective task settings, hotkey registration/status/toggle, fullscreen suppression |
| 04 | [`04-job-dispatch.md`](04-job-dispatch.md) | All 81 jobs → handler, with/without file path |
| 05 | [`05-capture.md`](05-capture.md) | Capture base flow, every capture kind, region-capture overlay interactions, metadata |
| 06 | [`06-image-task-pipeline.md`](06-image-task-pipeline.md) | Quick task menu, after-capture window, worker task, after-capture tasks, encoding, naming, folders, file jobs |
| 07 | [`07-task-queue-and-completion.md`](07-task-queue-and-completion.md) | Queue, concurrency, stop, completion (history, recent, sounds, toasts), progress UI, auto close |
| 08 | [`08-upload.md`](08-upload.md) | Every upload entry point, task kinds, upload step, filters, retry, after-upload tasks |
| 09 | [`09-custom-uploader.md`](09-custom-uploader.md) | `.sxcu` import, request building, syntax parser, functions, response parsing, migrations |
| 10 | [`10-destinations-and-oauth.md`](10-destinations-and-oauth.md) | Destination resolution, config validation, OAuth flows, debug test uploads |
| 11 | [`11-screen-recording.md`](11-screen-recording.md) | Recorder start/stop/pause/abort/restart, FFmpeg vs native, GIF two-pass, after recording |
| 12 | [`12-scrolling-and-auto-capture.md`](12-scrolling-and-auto-capture.md) | Scrolling capture loop and stitching, auto capture timer |
| 13 | [`13-watch-folders.md`](13-watch-folders.md) | Watch folder registration, file-ready detection, move and upload |
| 14 | [`14-editor-and-image-flows.md`](14-editor-and-image-flows.md) | Annotate in task, standalone editor, beautifier, image effects + presets + `.sxie`, pin to screen, image viewer |
| 15 | [`15-tools-flows.md`](15-tools-flows.md) | OCR, QR, color pickers, hash, metadata, indexer, combiner, analyze image, background remover, video tools, window tools, remote storage, system tools |
| 16 | [`16-notifications-and-task-actions.md`](16-notifications-and-task-actions.md) | Toasts and click actions, task context actions, after-upload window, recent items |
| 17 | [`17-history.md`](17-history.md) | History storage, history/image-history windows and actions |
| 18 | [`18-cli-native-messaging-integration.md`](18-cli-native-messaging-integration.md) | Command line, second instance, native messaging, shell integration, file associations, startup, Steam, uninstall |
| 19 | [`19-main-window-and-tray.md`](19-main-window-and-tray.md) | Main window, menus (main + tray), tray clicks, actions toolbar, drag-and-drop window |

## Coverage checks

- Every `HotkeyType` (81) appears in [`04-job-dispatch.md`](04-job-dispatch.md) with the flow that handles it.
- Every `AfterCaptureTasks` flag (22) appears in [`06-image-task-pipeline.md`](06-image-task-pipeline.md) §4 with
  its condition and order; every `AfterUploadTasks` flag (6) in [`08-upload.md`](08-upload.md) §7.
- Every `ToastClickAction` (12) appears in [`16-notifications-and-task-actions.md`](16-notifications-and-task-actions.md).

## Deviations (summary)

| # | Original | Rebuild | Reason | Where |
|---|---|---|---|---|
| X1 | `DeleteFile` deletes the file in `finally`, even when the upload failed | Delete only after every requested upload succeeded | Never lose a capture (convention §11.4) | 06 §6 |
| X2 | Nothing saved + upload/action fails → image lost | Persist to a recovery folder before risky steps | Never lose a capture | 06 §5 |
| X3 | `.sxb` export writes secrets in plain text (`SaveToMemoryStream(false)`) | Secrets only with explicit opt-in, password-encrypted | Privacy | 02 §5 |
| X4 | Secrets in `UploadersConfig.json` (DPAPI only on Windows) | Secrets in the OS secret store | Privacy (ADR 0010) | 02 §2 |
| X5 | System policies read from the Windows registry `HKLM/HKCU\SOFTWARE\ShareX` | Same keys from a per-OS policy source (registry on Windows, managed preferences on macOS, `/etc/sharex/policy.json` on Linux) | Cross-platform | 01 §3 |
| X6 | Default hotkeys use PrtSc | Per-OS defaults (macOS avoids Cmd+Shift+3/4/5) | No PrtSc on macOS | 03 §5 |
| X7 | Native recorder (Windows.Graphics.Capture + Media Foundation + WASAPI) is the default (`ScreenRecordUseNative = true`) | FFmpeg is the primary recorder on all desktops; MediaRecorder fallback. Native-only losses and substitutes: window capture by handle → window rectangle (or `gdigrab title=` / ScreenCaptureKit window); required hardware H.264 at one bitrate → hardware encoder picked per OS; gapless pause → segment + concat; WASAPI system audio → per-OS system-audio helper (P6-06a); setup bar kept for every backend. Full table: 11 §7 | Cross-platform (ADR 0009) | 11 |
| X8 | OCR uses `Windows.Media.Ocr` only | Pluggable `OcrEngine` (Tesseract everywhere + native where available); Tesseract language packs downloaded on demand with a manifest (URL, SHA-256, size, licence) | Cross-platform | 15 §1 |
| X9 | FTPS accepts any server certificate (`FTP.cs:148-154`); SFTP does no host-key check | Trust on first use: FTPS certificate and SSH host key pinned per account; a changed key/certificate asks the user | Security | 10 §3 |
| X10 | A missing FFmpeg is only reported (`TaskHelpers.cs:2160-2181`); the downloader/update-checker classes exist but are never called | FFmpeg downloaded on demand (with checksum) or a custom path (D14) | Cross-platform setup | 11 §2 |
| X11 | Changing the language requires a restart (`RestartRequired`) | Language switches live | Shared i18n runtime (ADR 0015) | — |
| X12 | OAuth uses upstream client ids and the `getsharex.com/callback/` page | Rebuild's own app registrations and redirect handling per platform; imported tokens need re-authorization | Tokens are bound to the issuing client id | 10 §4 |
| X13 | `-uninstall` (Steam build) and the Inno uninstaller clean integrations | Installer-driven cleanup per OS; no `-uninstall` flag | Steam build out of scope (D11) | 18 §6 |
| X14 | `Helpers.GetValidFileName` only replaces invalid characters and trims | For the Windows target also strips trailing dots and spaces and renames reserved device names (`CON`, `NUL`, `COM1`…), so the name is valid there | Windows silently mangles such names, which breaks later lookups | 01 §3 |
| X15 | The first update check runs at once at start-up (`GitHubUpdateManager.ConfigureAutoUpdate`: `new Timer(…, TimeSpan.Zero, 1 h)`) | The first check runs 60 s after start-up (`UPDATE_FIRST_DELAY_MS`), then every hour from it; the E2E manual clock drives it. Only the start-up call waits: switching "Automatically check for updates" on in Settings (or a reset/import) checks at once, as the original does (`configure({ atStartup: true })`, review IR-03) | At boot the network is often not up yet: the immediate check failed and the next one was an hour away. The user cannot see the difference (perf plan 02 DP-1 b, review PS-12) | 01 §1 |
| X16 | Missing file types are registered again during start-up | The same registration runs 10 s after start-up (`FILE_TYPES_DELAY_MS`), off the start-up path | On Windows it spawns `reg.exe` for each type; nothing depends on it before the first window (review PS-12) | 18 §4 |
| X17 | The factory file name patterns are random: `NameFormatPattern` = `%ra{10}`, `NameFormatPatternActiveWindow` = `%pn_%ra{10}` | The factory patterns are the date and time down to the millisecond as one number, `%y%mo%d%h%mi%s%ms` (`20261218143005123.png`), for window captures too; two captures never share a name. A file that still holds the original's factory value is upgraded on load; a pattern the user wrote is never changed. The name uses the OS time zone (macOS), not UTC | Owner request: screenshots are named by date and time. The oracle corpus keeps pinning the original's defaults (`default_value`); the change is `sx_config::deviations`, applied after load | 06 §12 |
| X18 | The editor zooms around the middle of the canvas for a percent of the zoom list, opens a picture at 100% unless `ZoomToFitOnOpen` is on, and a picture that was zoomed or panned by hand stays where it is when the window is resized (`$TS` `editor-canvas.tsx`: `zoomBy`, `autoLayout`) | A percent of the zoom list puts the picture in the middle of the canvas at that zoom. A picture always opens as *Zoom to Fit* shows it, and every new canvas size (maximize, restore, any edge drag) fits it again, also after a zoom or pan by hand. The *Zoom to fit on open* switch is gone from the settings; the key stays in the file | Owner request 2026-12-28: the whole picture must be in view on open and after every resize. Wheel, keys and *Zoom to Fit* keep the `$TS` behaviour until the next resize | 14 |
| X19 | One recorder that writes a finished file; no raw tracks and no video editor | A second job, Studio recording, keeps screen, sound and webcam as separate tracks with pointer telemetry and opens them in a timeline editor. The classic recorder is unchanged | Owner request (plan v8, ADR 0025); ids `F-RL-*` | — |
| X20 | Esc leaves at once: the region overlay clears its selection first and then cancels, on key-up (`RegionCaptureWindow`); the editor asks only for unsaved changes; the ruler, the colour picker, the monitor test, the recording setup bar and the pre-task and upload windows just close | Esc opens a question, "Exit and cancel?": Yes (or Enter) cancels, No (or Esc again) goes on where the user was, selection included. An Esc while a mouse button drags only ends that drag. Unsaved editor changes keep their own question. Cancel buttons and right clicks act at once, as before | Owner review 2026-12-28 #6 | 05 §4, 11, 14 |
| X21 | The About window lists the team and ten links beside the product information (`AboutWindow`) | About shows general information only: name, version, commit, platform, update status and copyright, in a 480 × 360 window. The Help menu keeps its web pages | Owner review 2026-12-28 #9 | — |
| X22 | Choosing a destination only stores it; that it is not set up shows at the first upload | A destination that is not set up is told in a toast when it is chosen, from the main window and the tray (`upload.dest.check`); so is a service that needs an application key this build does not have (Imgur, Pastebin, SendSpace, every sign-in of ADR 0015) | Owner review 2026-12-28 #11, #13 | 10 §2 |
| X23 | The toast has one line of text and cuts a longer message (rebuild, owner rule of 2026-12-03) | The message wraps and is always shown whole: the toast keeps its 400 points of width, grows to at most 300 points of height and scrolls beyond that | Owner review 2026-12-28 #12, replaces the rule of 2026-12-03 | 16 |
| X24 | A capture that fails for another reason than a permission, a job the system does not support, an action without a file, a missing program of an action, a launch that fails, and an upload, stop or pause with nothing to act on are silent | Each one is told in a toast with the reason; a message that the shell draws inside the main window also comes as a toast on the desktop when that window is not in front. Waiting for a server or a file is shown (spinner, skeleton shapes, "Checking for updates…") | Owner review 2026-12-28 #14 |
