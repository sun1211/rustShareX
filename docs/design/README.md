# Design: UI inventory of the original (card P0-12)

Every screen, popup, overlay and reusable control of ShareX 21, described so the rebuild misses nothing. Visual design
is refined later; the original's look is recorded only as reference. Behaviour lives in [`../flow/`](../flow/README.md).

| Path | Contents | Status |
|---|---|---|
| [`catalog/`](catalog/README.md) | Generated control outline per `.axaml` file and per code-built UI (180 files; every string resolved to English, bindings, icons, ranges) | done (generator skips `Resources`; the editor context menu was added by hand) |
| [`screens/01-app-shell.md`](screens/01-app-shell.md) | Main window, navigation, tools grid, tray, start screen, about, debug log, toast, actions toolbar, drop window, quick task menu (S-SHELL-01..13) | done |
| [`screens/02-capture-and-recording.md`](screens/02-capture-and-recording.md) | Region overlay, screen color picker, scrolling/auto capture, recorder bar, FFmpeg options (S-CAP-*, S-REC-*) | done |
| [`screens/03-settings.md`](screens/03-settings.md) | Application, task and hotkey settings + overlays (S-SET-*) | done |
| [`screens/04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md) | After capture, before/after upload, file exists, warnings, clipboard/URL/text/shorten (S-PIPE-*, S-UPL-*) | done |
| [`screens/05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md) | Destination settings, OAuth, email, YouTube, response, select, remote storage browser, custom uploaders (S-DEST-*, S-CU-*) | done |
| [`screens/06-image-editor.md`](screens/06-image-editor.md) | Editor window/view, toolbars, pickers, start screen, dialogs, effect browser, toolbar customisation (S-ED-*) | done |
| [`screens/07-image-effects.md`](screens/07-image-effects.md) | Image effects window, packager, confirmation (S-FX-*) | done |
| [`screens/08-history.md`](screens/08-history.md) | History, image history and their overlays (S-HIST-*) | done |
| [`screens/09-image-tools.md`](screens/09-image-tools.md) | Image tools, OCR, QR, metadata, analyze image, pin to screen, image viewer (S-TOOL-01..13, S-PIN-*, S-VIEW-01) | done |
| [`screens/10-video-and-data-tools.md`](screens/10-video-and-data-tools.md) | Video converter/trimmer/thumbnailer/player, GIF maker/trimmer, hash checker, directory indexer (S-TOOL-14..21) | done |
| [`screens/11-system-tools.md`](screens/11-system-tools.md) | Borderless, inspect, ruler, mouse highlighter, clipboard viewer, monitor test, network monitor (S-TOOL-22..28) | done |
| [`screens/12-common-dialogs.md`](screens/12-common-dialogs.md) | Message box, input/output box, error, select, colour picker, print + preview, update, downloader (S-COM-*) | done |
| [`design-system.md`](design-system.md) | Themes, accent derivation, colour/typography/icon/shape/motion tokens, control states, style class index | done |
| [`components.md`](components.md) | Every reusable control and layout pattern of the original → proposed rebuild component | done |

Screen IDs are stable (`S-<AREA>-NN`); cite them in plan cards and PRs together with inventory F-IDs.

## Counts

| Kind | Count |
|---|---|
| Screen entries (S-…) | 13 documents, 115 screen IDs: 105 of the original (97 screens + 8 overlays, each with its own heading/anchor) and 10 rebuild-only `S-NEW-*` |
| Original `.axaml` files catalogued | 121 (85 windows, 30 user controls, 4 style files, 1 theme dictionary, App) + code-built UI |
| Reusable components | see [`components.md`](components.md) (31 user controls, 16 custom controls, builders) |
| Design tokens | see [`design-system.md`](design-system.md) |

## Conventions

- Screen IDs: `S-SHELL`, `S-CAP`, `S-REC`, `S-SET`, `S-PIPE`, `S-UPL`, `S-DEST`, `S-CU`, `S-ED`, `S-FX`, `S-HIST`, `S-TOOL`,
  `S-PIN`, `S-VIEW`, `S-COM`, `S-NEW` (rebuild-only); suffix letters (`S-SET-02a`) mark overlays inside a screen.
- Strings are quoted exactly as the original shows them (English neutral resources) so translations can be matched.
- "Rebuild notes" record intended differences (deviations X1–X13 in [`../flow/README.md`](../flow/README.md)); everything else
  is parity (plan D18). A screen section's controls, menus, shortcuts and states are the **E2E control checklist** of
  that S-ID (testing README §7).

## Screen index (generated from the screen documents)

`data-testid` rule: every rebuilt screen's root uses the lowercase screen ID as prefix (`s-set-02`, `s-set-02a-…`), so
E2E selectors trace back to this inventory (P3-05 step 3, P3-21).

Columns: **Build cards** build the screen; **E2E card** owns its control-checklist E2E test and light/dark baselines
(testing README §8); **Platforms** says where the screen exists and how it adapts (authoritative scope: architect §4.5);
**Screenshot** is the original's reference (P0-12b), compared in P7-26. Regenerate the table with the script described in
`catalog/README.md` after adding a screen heading.

| ID | Screen | Document | Build cards | E2E card | Platforms | Screenshot |
|---|---|---|---|---|---|---|
| S-SHELL-01 | Main window | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-01--main-window) | P3-07, P3-06 | P3-31 | desktop; web: main route (S-NEW-07); mobile: Home (S-NEW-08) | `screenshots/s-shell-01-{dark,light}.png` (P0-12b) |
| S-SHELL-02 | Main navigation menu and submenus | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-02--main-navigation-menu-and-submenus) | P3-07, P3-06 | P3-31 | desktop; web: main route (S-NEW-07); mobile: Home (S-NEW-08) | `screenshots/s-shell-02-{dark,light}.png` (P0-12b) |
| S-SHELL-03 | Tools grid flyout | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-03--tools-grid-flyout) | P3-07 | P3-31 | desktop; web: main route (S-NEW-07); mobile: Home (S-NEW-08) | `screenshots/s-shell-03-{dark,light}.png` (P0-12b) |
| S-SHELL-04 | Tray icon and tray menu | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-04--tray-icon-and-tray-menu) | P3-06 | P3-31 | desktop | `screenshots/s-shell-04-{dark,light}.png` (P0-12b) |
| S-SHELL-05 | Start screen (welcome) | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-05--start-screen-welcome) | P3-23 | P3-27 | desktop; web: route | `screenshots/s-shell-05-{dark,light}.png` (P0-12b) |
| S-SHELL-06 | About | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-06--about) | P3-23 | P3-27 | desktop; web: route | `screenshots/s-shell-06-{dark,light}.png` (P0-12b) |
| S-SHELL-07 | Debug log | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-07--debug-log) | P3-23 | P3-27 | desktop; web: route | `screenshots/s-shell-07-{dark,light}.png` (P0-12b) |
| S-SHELL-08 | Toast notification | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-08--toast-notification) | P3-17 | P3-30 | desktop; web/mobile: in-app toast | `screenshots/s-shell-08-{dark,light}.png` (P0-12b) |
| S-SHELL-09 | Actions toolbar | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-09--actions-toolbar) | P7-12 | P3-31 | desktop | `screenshots/s-shell-09-{dark,light}.png` (P0-12b) |
| S-SHELL-10 | Actions toolbar editor | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-10--actions-toolbar-editor) | P7-12 | P3-31 | desktop | `screenshots/s-shell-10-{dark,light}.png` (P0-12b) |
| S-SHELL-11 | Drag-and-drop upload window | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-11--drag-and-drop-upload-window) | P5-17 | P3-31 | desktop | `screenshots/s-shell-11-{dark,light}.png` (P0-12b) |
| S-SHELL-12 | Quick task menu (popup) | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-12--quick-task-menu-popup) | P3-18 | P3-30 | desktop; web: route | `screenshots/s-shell-12-{dark,light}.png` (P0-12b) |
| S-SHELL-13 | Quick task menu editor | [`01-app-shell.md`](screens/01-app-shell.md#s-shell-13--quick-task-menu-editor) | P7-12 | P3-31 | desktop | `screenshots/s-shell-13-{dark,light}.png` (P0-12b) |
| S-CAP-01 | Region capture overlay | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-cap-01--region-capture-overlay) | P3-11, P3-12, P3-13 | P3-29 | desktop (X11/Win/macOS); Wayland/web: in-frame | `screenshots/s-cap-01-{dark,light}.png` (P0-12b) |
| S-CAP-02 | Screen color picker overlay | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-cap-02--screen-color-picker-overlay) | P7-04 | P3-29 | desktop | `screenshots/s-cap-02-{dark,light}.png` (P0-12b) |
| S-CAP-03 | Scrolling capture window | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-cap-03--scrolling-capture-window) | P6-08 | P6-15 | desktop | `screenshots/s-cap-03-{dark,light}.png` (P0-12b) |
| S-CAP-04 | Scrolling capture region border | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-cap-04--scrolling-capture-region-border) | P6-08 | P6-15 | desktop | `screenshots/s-cap-04-{dark,light}.png` (P0-12b) |
| S-CAP-05 | Auto capture window | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-cap-05--auto-capture-window) | P6-09 | P6-15 | desktop | `screenshots/s-cap-05-{dark,light}.png` (P0-12b) |
| S-REC-01 | Screen recording window (recorder bar during recording) | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-rec-01--screen-recording-window-recorder-bar-during-recording) | P6-04 | P6-14 | desktop; web/mobile: own recorder UI | `screenshots/s-rec-01-{dark,light}.png` (P0-12b) |
| S-REC-02 | Recorder setup bar (built-in recorder) | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-rec-02--recorder-setup-bar-built-in-recorder) | P6-04, P6-06 | P6-14 | desktop; web/mobile: own recorder UI | `screenshots/s-rec-02-{dark,light}.png` (P0-12b) |
| S-REC-03 | Screen recording options (FFmpeg) | [`02-capture-and-recording.md`](screens/02-capture-and-recording.md#s-rec-03--screen-recording-options-ffmpeg) | P6-05, P6-01 | P6-14 | desktop; web/mobile: own recorder UI | `screenshots/s-rec-03-{dark,light}.png` (P0-12b) |
| S-SET-01 | Application settings | [`03-settings.md`](screens/03-settings.md#s-set-01--application-settings) | P3-19, P1-22, P7-15, P7-16, P7-19, P7-22 | P3-32 | desktop; web/mobile: subset pages | `screenshots/s-set-01-{dark,light}.png` (P0-12b) |
| S-SET-01a | Clipboard format editor overlay | [`03-settings.md`](screens/03-settings.md#s-set-01a--clipboard-format-editor-overlay) | P3-19 | P3-32 | desktop; web/mobile: subset pages | `screenshots/s-set-01a-{dark,light}.png` (P0-12b) |
| S-SET-02 | Task settings (default task and per-workflow) | [`03-settings.md`](screens/03-settings.md#s-set-02--task-settings-default-task-and-per-workflow) | P3-20, P1-16, P3-24, P5-19, P7-06 | P3-32 | desktop; web/mobile: subset pages | `screenshots/s-set-02-{dark,light}.png` (P0-12b) |
| S-SET-02a | Action editor | [`03-settings.md`](screens/03-settings.md#s-set-02a--action-editor) | P3-24, P3-20 | P3-32 | desktop; web/mobile: subset pages | `screenshots/s-set-02a-{dark,light}.png` (P0-12b) |
| S-SET-02b | Watch folder editor | [`03-settings.md`](screens/03-settings.md#s-set-02b--watch-folder-editor) | P5-19, P3-20 | P3-32 | desktop; web/mobile: subset pages | `screenshots/s-set-02b-{dark,light}.png` (P0-12b) |
| S-SET-02c | Notification buttons editor | [`03-settings.md`](screens/03-settings.md#s-set-02c--notification-buttons-editor) | P3-17, P3-20 | P3-30 | desktop; web/mobile: subset pages | `screenshots/s-set-02c-{dark,light}.png` (P0-12b) |
| S-SET-02d | Image editor toolbar editor | [`03-settings.md`](screens/03-settings.md#s-set-02d--image-editor-toolbar-editor) | P4-02, P3-20 | P3-32 | desktop; web/mobile: subset pages | `screenshots/s-set-02d-{dark,light}.png` (P0-12b) |
| S-SET-03 | Hotkey settings | [`03-settings.md`](screens/03-settings.md#s-set-03--hotkey-settings) | P3-20, P1-17, P1-18, P1-24, P3-08 | P3-28 | desktop; web/mobile: subset pages | `screenshots/s-set-03-{dark,light}.png` (P0-12b) |
| S-PIPE-01 | After capture | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-pipe-01--after-capture) | P3-18 | P3-30 | desktop; web: modal; mobile: sheet | `screenshots/s-pipe-01-{dark,light}.png` (P0-12b) |
| S-PIPE-02 | Before upload | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-pipe-02--before-upload) | P5-17 (P3-18 provides the interaction hook) | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-pipe-02-{dark,light}.png` (P0-12b) |
| S-PIPE-03 | After upload (upload complete) | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-pipe-03--after-upload-upload-complete) | P5-17 | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-pipe-03-{dark,light}.png` (P0-12b) |
| S-PIPE-04 | File exists ("How should the file be saved?") | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-pipe-04--file-exists-how-should-the-file-be-saved) | P3-18 | P3-30 | desktop; web: modal; mobile: sheet | `screenshots/s-pipe-04-{dark,light}.png` (P0-12b) |
| S-PIPE-05 | Large file upload warning | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-pipe-05--large-file-upload-warning) | P5-17 | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-pipe-05-{dark,light}.png` (P0-12b) |
| S-PIPE-06 | Multi-file upload confirmation | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-pipe-06--multi-file-upload-confirmation) | P5-17 | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-pipe-06-{dark,light}.png` (P0-12b) |
| S-UPL-01 | Clipboard upload (clipboard content viewer) | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-upl-01--clipboard-upload-clipboard-content-viewer) | P5-17 | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-upl-01-{dark,light}.png` (P0-12b) |
| S-UPL-02 | URL upload | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-upl-02--url-upload) | P5-17 | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-upl-02-{dark,light}.png` (P0-12b) |
| S-UPL-03 | Shorten URL | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-upl-03--shorten-url) | P5-17, P5-13 | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-upl-03-{dark,light}.png` (P0-12b) |
| S-UPL-04 | Text upload | [`04-upload-and-pipeline-dialogs.md`](screens/04-upload-and-pipeline-dialogs.md#s-upl-04--text-upload) | P5-17 | P5-21 | desktop; web: modal; mobile: sheet | `screenshots/s-upl-04-{dark,light}.png` (P0-12b) |
| S-DEST-01 | Destination settings | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-dest-01--destination-settings) | P5-01, P5-15, P5-04 | P5-21 | desktop; web: CORS-safe pages; mobile: subset | `screenshots/s-dest-01-{dark,light}.png` (P0-12b) |
| S-DEST-02 | OAuth authorization (loopback listener) | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-dest-02--oauth-authorization-loopback-listener) | P5-04 | P5-21 | desktop; web/mobile per OAuth table | `screenshots/s-dest-02-{dark,light}.png` (P0-12b) |
| S-DEST-03 | Send email | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-dest-03--send-email) | P5-12 | P5-21 | desktop | `screenshots/s-dest-03-{dark,light}.png` (P0-12b) |
| S-DEST-04 | YouTube video options | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-dest-04--youtube-video-options) | P5-12 | P5-21 | desktop | `screenshots/s-dest-04-{dark,light}.png` (P0-12b) |
| S-DEST-05 | Upload response | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-dest-05--upload-response) | P5-17 | P5-21 | desktop; web: CORS-safe pages; mobile: subset | `screenshots/s-dest-05-{dark,light}.png` (P0-12b) |
| S-DEST-06 | Select (custom uploader `{select:…}` prompt) | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-dest-06--select-custom-uploader-select-prompt) | P5-16, P5-05 | P5-21 | desktop; web: CORS-safe pages; mobile: subset | `screenshots/s-dest-06-{dark,light}.png` (P0-12b) |
| S-DEST-07 | Remote storage browser | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-dest-07--remote-storage-browser) | P5-20 | P5-21 | desktop | `screenshots/s-dest-07-{dark,light}.png` (P0-12b) |
| S-CU-01 | Custom uploader settings | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-cu-01--custom-uploader-settings) | P5-05, P5-16 | P5-21 | desktop, web, mobile | `screenshots/s-cu-01-{dark,light}.png` (P0-12b) |
| S-CU-01a | Test URL syntax overlay | [`05-destinations-and-custom-uploaders.md`](screens/05-destinations-and-custom-uploaders.md#s-cu-01a--test-url-syntax-overlay) | P5-16 | P5-21 | desktop, web, mobile | `screenshots/s-cu-01a-{dark,light}.png` (P0-12b) |
| S-ED-01 | Editor window and editor view | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-01--editor-window-and-editor-view) | P4-01, P4-02, P4-03, P4-04, P4-05, P4-06, P4-08, P2-17, P2-18, P4-11 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-01-{dark,light}.png` (P0-12b) |
| S-ED-02 | Start screen (editor) | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-02--start-screen-editor) | P4-06 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-02-{dark,light}.png` (P0-12b) |
| S-ED-03 | New image | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-03--new-image) | P4-06 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-03-{dark,light}.png` (P0-12b) |
| S-ED-04 | Exit confirmation | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-04--exit-confirmation) | P4-06 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-04-{dark,light}.png` (P0-12b) |
| S-ED-05 | Insert image | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-05--insert-image) | P4-06, P4-11 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-05-{dark,light}.png` (P0-12b) |
| S-ED-06 | Emoji picker | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-06--emoji-picker) | P4-11 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-06-{dark,light}.png` (P0-12b) |
| S-ED-07 | Effect browser panel and effect parameter dialog | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-07--effect-browser-panel-and-effect-parameter-dialog) | P4-05, P2-06 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-07-{dark,light}.png` (P0-12b) |
| S-ED-08 | Customize toolbar | [`06-image-editor.md`](screens/06-image-editor.md#s-ed-08--customize-toolbar) | P4-02 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-ed-08-{dark,light}.png` (P0-12b) |
| S-FX-01 | Image effects | [`07-image-effects.md`](screens/07-image-effects.md#s-fx-01--image-effects) | P2-06, P4-07 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-fx-01-{dark,light}.png` (P0-12b) |
| S-FX-02 | Package image effect | [`07-image-effects.md`](screens/07-image-effects.md#s-fx-02--package-image-effect) | P4-07, P2-06 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-fx-02-{dark,light}.png` (P0-12b) |
| S-FX-03 | Confirmation (image effects) | [`07-image-effects.md`](screens/07-image-effects.md#s-fx-03--confirmation-image-effects) | P4-07 | P4-12 | desktop, web, mobile (touch) | `screenshots/s-fx-03-{dark,light}.png` (P0-12b) |
| S-HIST-01 | History | [`08-history.md`](screens/08-history.md#s-hist-01--history) | P1-27, P5-18 | P5-23 | desktop, web, mobile | `screenshots/s-hist-01-{dark,light}.png` (P0-12b) |
| S-HIST-02 | Image history | [`08-history.md`](screens/08-history.md#s-hist-02--image-history) | P5-18 | P5-23 | desktop, web, mobile | `screenshots/s-hist-02-{dark,light}.png` (P0-12b) |
| S-TOOL-01 | Image combiner | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-01--image-combiner) | P7-09, P2-23 | P7-24 | desktop, web, mobile | `screenshots/s-tool-01-{dark,light}.png` (P0-12b) |
| S-TOOL-02 | Image splitter | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-02--image-splitter) | P7-09 | P7-24 | desktop, web, mobile | `screenshots/s-tool-02-{dark,light}.png` (P0-12b) |
| S-TOOL-03 | Image resizer | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-03--image-resizer) | P7-09 | P7-24 | desktop, web, mobile | `screenshots/s-tool-03-{dark,light}.png` (P0-12b) |
| S-TOOL-04 | Image converter | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-04--image-converter) | P7-09 | P7-24 | desktop, web, mobile | `screenshots/s-tool-04-{dark,light}.png` (P0-12b) |
| S-TOOL-05 | Image watermark | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-05--image-watermark) | P7-09, P2-16 | P7-24 | desktop, web, mobile | `screenshots/s-tool-05-{dark,light}.png` (P0-12b) |
| S-TOOL-06 | Image thumbnailer | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-06--image-thumbnailer) | P7-09 | P7-24 | desktop, web, mobile | `screenshots/s-tool-06-{dark,light}.png` (P0-12b) |
| S-TOOL-07 | Image comparer | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-07--image-comparer) | P7-09, P2-24 | P7-24 | desktop, web, mobile | `screenshots/s-tool-07-{dark,light}.png` (P0-12b) |
| S-TOOL-08 | Icon converter | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-08--icon-converter) | P7-09 | P7-24 | desktop, web, mobile | `screenshots/s-tool-08-{dark,light}.png` (P0-12b) |
| S-TOOL-09 | Background remover | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-09--background-remover) | P7-02 | P7-24 | desktop, web; mobile per P9-00 | `screenshots/s-tool-09-{dark,light}.png` (P0-12b) |
| S-TOOL-10 | OCR | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-10--ocr) | P7-01 | P7-24 | desktop, web; mobile per P9-00 | `screenshots/s-tool-10-{dark,light}.png` (P0-12b) |
| S-TOOL-11 | QR code | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-11--qr-code) | P7-07, P2-21 | P7-24 | desktop, web, mobile | `screenshots/s-tool-11-{dark,light}.png` (P0-12b) |
| S-TOOL-12 | Metadata | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-12--metadata) | P7-08, P2-22 | P7-24 | desktop, web, mobile | `screenshots/s-tool-12-{dark,light}.png` (P0-12b) |
| S-TOOL-13 | Analyze image | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-13--analyze-image) | P7-03 | P7-24 | desktop, web; mobile per P9-00 | `screenshots/s-tool-13-{dark,light}.png` (P0-12b) |
| S-TOOL-13a | Analyze image options | [`09-image-tools.md`](screens/09-image-tools.md#s-tool-13a--analyze-image-options) | P7-03 | P7-24 | desktop, web; mobile per P9-00 | `screenshots/s-tool-13a-{dark,light}.png` (P0-12b) |
| S-PIN-01 | Pin to screen — startup | [`09-image-tools.md`](screens/09-image-tools.md#s-pin-01--pin-to-screen--startup) | P4-09 | P4-12 | desktop | `screenshots/s-pin-01-{dark,light}.png` (P0-12b) |
| S-PIN-02 | Pinned image window | [`09-image-tools.md`](screens/09-image-tools.md#s-pin-02--pinned-image-window) | P4-09 | P4-12 | desktop | `screenshots/s-pin-02-{dark,light}.png` (P0-12b) |
| S-PIN-03 | Pin to screen options | [`09-image-tools.md`](screens/09-image-tools.md#s-pin-03--pin-to-screen-options) | P4-09 | P4-12 | desktop | `screenshots/s-pin-03-{dark,light}.png` (P0-12b) |
| S-VIEW-01 | Image viewer | [`09-image-tools.md`](screens/09-image-tools.md#s-view-01--image-viewer) | P4-10 | P4-12 | desktop, web | `screenshots/s-view-01-{dark,light}.png` (P0-12b) |
| S-TOOL-14 | Video converter | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-14--video-converter) | P6-10 | P6-15 | desktop; web: wasm subset; mobile per P9-00 | `screenshots/s-tool-14-{dark,light}.png` (P0-12b) |
| S-TOOL-15 | Video trimmer | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-15--video-trimmer) | P6-11 | P6-15 | desktop; web: wasm subset; mobile per P9-00 | `screenshots/s-tool-15-{dark,light}.png` (P0-12b) |
| S-TOOL-16 | Video thumbnailer | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-16--video-thumbnailer) | P6-12 | P6-15 | desktop; web: wasm subset; mobile per P9-00 | `screenshots/s-tool-16-{dark,light}.png` (P0-12b) |
| S-TOOL-17 | Video player | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-17--video-player) | P6-11 | P6-15 | desktop; web: wasm subset; mobile per P9-00 | `screenshots/s-tool-17-{dark,light}.png` (P0-12b) |
| S-TOOL-18 | Animated GIF maker | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-18--animated-gif-maker) | P6-13 | P6-15 | desktop; web: wasm subset; mobile per P9-00 | `screenshots/s-tool-18-{dark,light}.png` (P0-12b) |
| S-TOOL-19 | Animated GIF trimmer | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-19--animated-gif-trimmer) | P6-13 | P6-15 | desktop; web: wasm subset; mobile per P9-00 | `screenshots/s-tool-19-{dark,light}.png` (P0-12b) |
| S-TOOL-20 | Hash checker | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-20--hash-checker) | P7-08, P2-25 | P7-24 | desktop, web, mobile | `screenshots/s-tool-20-{dark,light}.png` (P0-12b) |
| S-TOOL-21 | Directory indexer | [`10-video-and-data-tools.md`](screens/10-video-and-data-tools.md#s-tool-21--directory-indexer) | P7-08, P2-25 | P7-24 | desktop, web; mobile per P9-00 | `screenshots/s-tool-21-{dark,light}.png` (P0-12b) |
| S-TOOL-22 | Borderless window | [`11-system-tools.md`](screens/11-system-tools.md#s-tool-22--borderless-window) | P7-10 | P7-24 | desktop | `screenshots/s-tool-22-{dark,light}.png` (P0-12b) |
| S-TOOL-23 | Inspect window (+ picker overlay) | [`11-system-tools.md`](screens/11-system-tools.md#s-tool-23--inspect-window--picker-overlay) | P7-10, P0-18 | P7-24 | desktop | `screenshots/s-tool-23-{dark,light}.png` (P0-12b) |
| S-TOOL-24 | Ruler | [`11-system-tools.md`](screens/11-system-tools.md#s-tool-24--ruler) | P7-05, P2-20 | P7-24 | desktop | `screenshots/s-tool-24-{dark,light}.png` (P0-12b) |
| S-TOOL-25 | Mouse highlighter | [`11-system-tools.md`](screens/11-system-tools.md#s-tool-25--mouse-highlighter) | P7-06 | P7-24 | desktop | `screenshots/s-tool-25-{dark,light}.png` (P0-12b) |
| S-TOOL-26 | Clipboard viewer | [`11-system-tools.md`](screens/11-system-tools.md#s-tool-26--clipboard-viewer) | P7-11 | P7-24 | desktop; web: reduced | `screenshots/s-tool-26-{dark,light}.png` (P0-12b) |
| S-TOOL-27 | Monitor test | [`11-system-tools.md`](screens/11-system-tools.md#s-tool-27--monitor-test) | P7-11 | P7-24 | desktop; web: reduced | `screenshots/s-tool-27-{dark,light}.png` (P0-12b) |
| S-TOOL-28 | Network monitor | [`11-system-tools.md`](screens/11-system-tools.md#s-tool-28--network-monitor) | P7-11 | P7-24 | desktop | `screenshots/s-tool-28-{dark,light}.png` (P0-12b) |
| S-COM-01 | Message box | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-01--message-box) | P3-05 | P3-27 | desktop, web, mobile | `screenshots/s-com-01-{dark,light}.png` (P0-12b) |
| S-COM-02 | Input box | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-02--input-box) | P3-05, P5-16 | P3-27 | desktop, web, mobile | `screenshots/s-com-02-{dark,light}.png` (P0-12b) |
| S-COM-03 | Output box | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-03--output-box) | P3-05, P5-16 | P3-27 | desktop, web, mobile | `screenshots/s-com-03-{dark,light}.png` (P0-12b) |
| S-COM-04 | Error window | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-04--error-window) | P3-05 | P3-27 | desktop, web, mobile | `screenshots/s-com-04-{dark,light}.png` (P0-12b) |
| S-COM-05 | Select box | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-05--select-box) | P3-05, P5-16 | P3-27 | desktop, web, mobile | `screenshots/s-com-05-{dark,light}.png` (P0-12b) |
| S-COM-06 | Color picker | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-06--color-picker) | P7-04, P2-29 | P7-24 | desktop, web, mobile | `screenshots/s-com-06-{dark,light}.png` (P0-12b) |
| S-COM-07 | Print options | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-07--print-options) | P7-13 | P7-24 | desktop; web: `window.print` | `screenshots/s-com-07-{dark,light}.png` (P0-12b) |
| S-COM-07a | Print preview | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-07a--print-preview) | P7-13 | P7-24 | desktop; web: `window.print` | `screenshots/s-com-07a-{dark,light}.png` (P0-12b) |
| S-COM-08 | Update available | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-08--update-available) | P7-19 | P7-25 | desktop | `screenshots/s-com-08-{dark,light}.png` (P0-12b) |
| S-COM-09 | File downloader | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-09--file-downloader) | P6-01, P7-19 | P7-25 | desktop | `screenshots/s-com-09-{dark,light}.png` (P0-12b) |
| S-COM-10 | Notification (toast) window | [`12-common-dialogs.md`](screens/12-common-dialogs.md#s-com-10--notification-toast-window) | P3-17 | P3-30 | desktop | `screenshots/s-com-10-{dark,light}.png` (P0-12b) |
| S-NEW-01 | Permissions onboarding (first run) | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-01--permissions-onboarding-first-run) | P3-22 | P3-27 | macOS, Wayland | — |
| S-NEW-02 | Checklist page (application settings) | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-02--checklist-page-application-settings) | P3-22 | P3-27 | desktop | — |
| S-NEW-03 | Import from an existing ShareX | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-03--import-from-an-existing-sharex) | P1-32, P3-19, P7-22 | P3-27 | desktop; web/mobile `.sxb` only | — |
| S-NEW-04 | Import report | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-04--import-report) | P5-22, P1-32 | P5-21 | all | — |
| S-NEW-05 | macOS application menu, Dock menu; Linux tray fallback | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-05--macos-application-menu-dock-menu-linux-tray-fallback) | P7-16, P3-06 | P7-25 | macOS, Linux | — |
| S-NEW-06 | FFmpeg missing prompt | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-06--ffmpeg-missing-prompt) | P6-01 | P7-25 | desktop | — |
| S-NEW-07 | Web shell | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-07--web-shell) | P8-01, P8-03, P8-09 | P8-09 | web | — |
| S-NEW-08 | Mobile Home and navigation | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-08--mobile-home-and-navigation) | P9-01, P9-04, P9-09 | P9-10 | mobile | — |
| S-NEW-09 | OCR language packs | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-09--ocr-language-packs) | P7-01 | P7-24 | desktop, web | — |
| S-NEW-10 | Server trust prompt (FTPS / SFTP) | [`13-rebuild-only.md`](screens/13-rebuild-only.md#s-new-10--server-trust-prompt-ftps--sftp) | P5-11 | P5-21 | desktop, CLI | — |
