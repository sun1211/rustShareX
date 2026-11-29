# 01 · Screens, windows and layout

Back to [README](README.md). Measured on `rust_migrate` @ `7f71eb2b`, 2026-11-29.

## 1. Result

| State | Screens | Meaning |
|---|---|---|
| built + real E2E | 77 | a Rust window or component draws it and at least one E2E test that runs drives it |
| built, no real E2E | 25 | it draws (window registered or kittest), but no E2E test runs it in the app |
| **missing** | **10** | no window, or the window exists in the feature but the app never shows it |
| unclear | 1 | S-COM-10, see note 7 |
| out of scope | 2 | S-NEW-07 web shell, S-NEW-08 mobile |

**Layout parity is not proven for any screen.** `$TS` has 286 macOS visual baselines covering 111 screens
(`apps/desktop/e2e/visual/mac/*.png` on `main`). Rust has 21 baselines on 19 screens, and they were produced by the Rust
app itself, so they only catch future changes, not differences from `$TS` (`docs/plan/completion/NOT-VERIFIED.md`,
"Visual parity with `$TS`"). Differences already seen by eye: editor floating toolbar, options bar, status bar and
canvas (S-ED-01); main window hotkeys page, nav icons and spacing (S-SHELL-01); hotkey chips show D1..D5 where `$TS`
shows D0.

## 2. The 69 `$TS` window kinds

65 of the 69 kinds in `$TS` `WINDOW_KINDS` have a Rust window that `apps/desktop` registers. The other 4:

| `$TS` kind | Rust | State |
|---|---|---|
| `tools` | `ViewportKind::Tools` (no content) | drawn as a flyout inside the main window (`features/domain/main-window/src/ui/tools.rs`): **fine** |
| `dialog` | `ViewportKind::Dialog` | drawn by the shell itself (`crates/shell/src/prompts_view.rs`): **fine** |
| `inspect-picker` | `ViewportKind::InspectPicker` (no content) | replaced by the shared region picker (`apps/desktop/src/window_tool_host.rs:5`): **a deviation, needs a D-entry** |
| `update-message` | `ViewportKind::UpdateMessage` (no content) | **missing**: `features/domain/update` has no `ui` module (S-COM-08) |

Rust also has 14 kinds `$TS` draws inside other windows (task and hotkey settings, upload windows, pipeline dialogs,
backup and import): `task-settings`, `hotkey-settings`, `clipboard-upload`, `url-upload`, `text-upload`,
`after-capture`, `before-upload`, `file-exists`, `upload-confirm`, `image-effects-choice`, `quick-task-menu`,
`backup-dialog`, `import-wizard`, `import-report`.

## 3. Default window sizes

Every Rust window opens at the one size in `crates/shell/src/kinds.rs`; per-screen sizes and remembered bounds are not
built (`handoffs/R5-06.md`). For the 20 kinds whose `$TS` size could be read from `windows.open({… width, height})`
in `apps/desktop/src`, **17 differ**. Check each against the screen spec before changing it (the parser may have read a
minimum size).

| Window | `$TS` | Rust | |
|---|---|---|---|
| `onboarding` | 640x560 | 720x560 | **different** |
| `about` | 920x540 | 520x420 | **different** |
| `debug-log` | 850x600 | 800x500 | **different** |
| `start-screen` | 1000x720 | 720x520 | **different** |
| `after-upload` | 940x580 | 560x420 | **different** |
| `response` | 820x600 | 640x480 | **different** |
| `remote-storage` | 1000x650 | 900x600 | **different** |
| `actions-toolbar-editor` | 620x570 | 640x480 | **different** |
| `quick-task-editor` | 760x640 | 640x480 | **different** |
| `print-options` | 470x420 | 470x360 | **different** |
| `print-preview` | 850x900 | 850x900 | same |
| `scrolling-capture` | 900x650 | 520x620 | **different** |
| `ffmpeg-options` | 940x720 | 940x720 | same |
| `recorder-border` | 200x120 | 800x600 | **different** |
| `recorder-bar` | 480x56 | 420x64 | **different** |
| `auto-capture` | 460x530 | 520x420 | **different** |
| `downloader` | 560x310 | 560x310 | same |
| `pin-startup` | 560x360 | 480x320 | **different** |
| `pin-options` | 760x560 | 480x960 | **different** |
| `image-effects` | 1180x760 | 1000x700 | **different** |


## 4. Every screen

Columns: **Unit/kittest** = a test tagged with the S-id; **E2E** = `real` (runs), `stub only` (`#[ignore]` +
`panic!`), `—` (none); **baselines** = PNG files for the screen (`$TS`: `apps/desktop/e2e/visual/mac` on `main`;
Rust: `apps/desktop/tests/e2e/visual`).

| S-id | Screen | Rust window id | Window | Unit/kittest | E2E | `$TS` baselines | Rust baselines | Status |
|---|---|---|---|---|---|---|---|---|
| S-SHELL-01 | Main window | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-SHELL-02 | Main navigation menu and submenus | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-SHELL-03 | Tools grid flyout | `tools` | kind only | yes | real | 2 | 1 | built + E2E |
| S-SHELL-04 | Tray icon and tray menu | — | inside another window | yes | real | 0 | 0 | built + E2E |
| S-SHELL-05 | Start screen (welcome) | `start-screen` | registered | yes | real | 2 | 0 | built + E2E |
| S-SHELL-06 | About | `about` | registered | yes | real | 2 | 0 | built + E2E |
| S-SHELL-07 | Debug log | `debug-log` | registered | yes | real | 2 | 0 | built + E2E |
| S-SHELL-08 | Toast notification | `toast` | registered | — | real | 2 | 0 | built + E2E |
| S-SHELL-09 | Actions toolbar | `actions-toolbar` | registered | yes | real | 2 | 0 | built + E2E |
| S-SHELL-10 | Actions toolbar editor | `actions-toolbar-editor` | registered | — | real | 2 | 0 | built + E2E |
| S-SHELL-11 | Drag-and-drop upload window | `drop` | registered | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-SHELL-12 | Quick task menu (popup) | `quick-task-menu` | registered | yes | real | 2 | 0 | built + E2E |
| S-SHELL-13 | Quick task menu editor | `quick-task-editor` | registered | — | real | 2 | 0 | built + E2E |
| S-CAP-01 | Region capture overlay | — | inside another window | yes | — | 2 | 2 | built, not proven by E2E |
| S-CAP-02 | Screen color picker overlay | `screen-color-picker` | registered | yes | real | 2 | 0 | built + E2E |
| S-CAP-03 | Scrolling capture window | `scrolling-capture` | registered | — | real | 2 | 0 | built + E2E |
| S-CAP-04 | Scrolling capture region border | `scroll-border` | registered | — | — | 2 | 0 | built, not proven by E2E |
| S-CAP-05 | Auto capture window | `auto-capture` | registered | — | real | 2 | 0 | built + E2E |
| S-REC-01 | Screen recording window (recorder bar during recording) | `recorder-bar` | registered | — | real | 2 | 0 | built + E2E |
| S-REC-02 | Recorder setup bar (built-in recorder) | `recorder-setup` | registered | yes | — | 2 | 0 | built, not proven by E2E |
| S-REC-03 | Screen recording options (FFmpeg) | `ffmpeg-options` | registered | yes | real | 2 | 0 | built + E2E |
| S-SET-01 | Application settings | `settings` | registered | yes | real | 26 | 0 | built + E2E |
| S-SET-01a | Clipboard format editor overlay | — | inside another window | — | real | 2 | 0 | built + E2E ¹ |
| S-SET-02 | Task settings (default task and per-workflow) | `task-settings` | registered | yes | real | 42 | 0 | built + E2E |
| S-SET-02a | Action editor | — | inside another window | yes | real | 2 | 0 | built + E2E |
| S-SET-02b | Watch folder editor | — | inside another window | yes | real | 2 | 0 | built + E2E |
| S-SET-02c | Notification buttons editor | — | inside another window | yes | real | 2 | 0 | built + E2E |
| S-SET-02d | Image editor toolbar editor | — | inside another window | — | — | 2 | 0 | **MISSING** ² |
| S-SET-03 | Hotkey settings | `hotkey-settings` | registered | yes | real | 2 | 0 | built + E2E |
| S-PIPE-01 | After capture | `after-capture` | registered | yes | real | 2 | 0 | built + E2E |
| S-PIPE-02 | Before upload | `before-upload` | kind only | yes | stub only | 2 | 0 | built, not proven by E2E ⁸ |
| S-PIPE-03 | After upload (upload complete) | `after-upload` | registered | yes | real | 2 | 0 | built + E2E |
| S-PIPE-04 | File exists ("How should the file be saved?") | `file-exists` | registered | yes | real | 2 | 0 | built + E2E |
| S-PIPE-05 | Large file upload warning | `upload-confirm` | registered | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-PIPE-06 | Multi-file upload confirmation | — | inside another window | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-UPL-01 | Clipboard upload (clipboard content viewer) | `clipboard-upload` | registered | yes | real | 2 | 0 | built + E2E |
| S-UPL-02 | URL upload | `url-upload` | registered | yes | — | 2 | 0 | built, not proven by E2E |
| S-UPL-03 | Shorten URL | — | inside another window | yes | real | 2 | 0 | built + E2E |
| S-UPL-04 | Text upload | `text-upload` | registered | yes | — | 2 | 0 | built, not proven by E2E |
| S-DEST-01 | Destination settings | — | inside another window | yes | stub only | 2 | 0 | **MISSING** ³ |
| S-DEST-02 | OAuth authorization (loopback listener) | — | inside another window | — | — | 2 | 0 | **MISSING** ⁴ |
| S-DEST-03 | Send email | — | inside another window | — | stub only | 2 | 0 | **MISSING** ⁵ |
| S-DEST-04 | YouTube video options | — | inside another window | — | stub only | 2 | 0 | **MISSING** ⁵ |
| S-DEST-05 | Upload response | `response` | registered | yes | real | 2 | 0 | built + E2E |
| S-DEST-06 | Select (custom uploader `{select:…}` prompt) | — | inside another window | yes | — | 2 | 0 | **MISSING** ⁵ |
| S-DEST-07 | Remote storage browser | `remote-storage` | registered | yes | — | 2 | 0 | built, not proven by E2E |
| S-CU-01 | Custom uploader settings | — | inside another window | yes | — | 2 | 0 | **MISSING** ³ |
| S-CU-01a | Test URL syntax overlay | — | inside another window | — | — | 2 | 0 | **MISSING** ³ |
| S-ED-01 | Editor window and editor view | `editor` | registered | yes | real | 2 | 1 | built + E2E |
| S-ED-02 | Start screen (editor) | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-ED-03 | New image | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-ED-04 | Exit confirmation | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-ED-05 | Insert image | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-ED-06 | Emoji picker | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-ED-07 | Effect browser panel and effect parameter dialog | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-ED-08 | Customize toolbar | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-FX-01 | Image effects | `image-effects` | registered | yes | real | 2 | 1 | built + E2E |
| S-FX-02 | Package image effect | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-FX-03 | Confirmation (image effects) | — | inside another window | yes | real | 2 | 1 | built + E2E |
| S-HIST-01 | History | `history` | registered | yes | — | 2 | 0 | built, not proven by E2E |
| S-HIST-02 | Image history | `image-history` | registered | yes | — | 2 | 0 | built, not proven by E2E |
| S-TOOL-01 | Image combiner | `image-combiner` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-02 | Image splitter | `image-splitter` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-03 | Image resizer | `image-resizer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-04 | Image converter | `image-converter` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-05 | Image watermark | `image-watermark` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-06 | Image thumbnailer | `image-thumbnailer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-07 | Image comparer | `image-comparer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-08 | Icon converter | `icon-converter` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-09 | Background remover | `background-remover` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-10 | OCR | `ocr` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-11 | QR code | `qr-code` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-12 | Metadata | `metadata-tool` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-13 | Analyze image | `analyze-image` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-13a | Analyze image options | `analyze-options` | registered | yes | real | 0 | 0 | built + E2E |
| S-TOOL-14 | Video converter | `video-converter` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-15 | Video trimmer | `video-trimmer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-16 | Video thumbnailer | `video-thumbnailer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-17 | Video player | `video-player` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-18 | Animated GIF maker | `gif-maker` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-19 | Animated GIF trimmer | `gif-trimmer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-20 | Hash checker | `hash-checker` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-21 | Directory indexer | `directory-indexer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-22 | Borderless window | `borderless-window` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-23 | Inspect window (+ picker overlay) | `inspect-window` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-24 | Ruler | `ruler` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-25 | Mouse highlighter | `mouse-highlighter` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-26 | Clipboard viewer | `clipboard-viewer` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-27 | Monitor test | `monitor-test` | registered | yes | real | 2 | 0 | built + E2E |
| S-TOOL-28 | Network monitor | `network-monitor` | registered | yes | real | 2 | 0 | built + E2E |
| S-PIN-01 | Pin to screen — startup | `pin-startup` | registered | yes | real | 2 | 1 | built + E2E |
| S-PIN-02 | Pinned image window | `pin` | registered | yes | real | 2 | 1 | built + E2E |
| S-PIN-03 | Pin to screen options | `pin-options` | registered | yes | real | 2 | 1 | built + E2E |
| S-VIEW-01 | Image viewer | `viewer` | registered | yes | real | 2 | 1 | built + E2E |
| S-COM-01 | Message box | `dialog` | kind only | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-COM-02 | Input box | — | inside another window | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-COM-03 | Output box | — | inside another window | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-COM-04 | Error window | — | inside another window | yes | — | 2 | 0 | built, not proven by E2E |
| S-COM-05 | Select box | — | inside another window | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-COM-06 | Color picker | `color-picker` | registered | yes | real | 2 | 0 | built + E2E |
| S-COM-07 | Print options | `print-options` | registered | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-COM-07a | Print preview | `print-preview` | registered | yes | — | 0 | 0 | built, not proven by E2E |
| S-COM-08 | Update available | `update-message` | kind only | — | — | 2 | 0 | **MISSING** ⁶ |
| S-COM-09 | File downloader | `downloader` | registered | yes | — | 2 | 0 | built, not proven by E2E |
| S-COM-10 | Notification (toast) window | — | inside another window | — | real | 2 | 0 | unclear ⁷ |
| S-NEW-01 | Permissions onboarding (first run) | `onboarding` | registered | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-NEW-02 | Checklist page (application settings) | `backup-dialog` | registered | yes | real | 2 | 0 | built + E2E |
| S-NEW-03 | Import from an existing ShareX | `import-wizard` | registered | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-NEW-04 | Import report | `import-report` | registered | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-NEW-05 | macOS application menu, Dock menu; Linux tray fallback | — | inside another window | yes | stub only | 0 | 0 | built, not proven by E2E |
| S-NEW-06 | FFmpeg missing prompt | — | inside another window | yes | stub only | 2 | 0 | built, not proven by E2E |
| S-NEW-07 | Web shell | — | inside another window | — | — | 0 | 0 | out of scope |
| S-NEW-08 | Mobile Home and navigation | — | inside another window | — | — | 0 | 0 | out of scope |
| S-NEW-09 | OCR language packs | `ocr-packs` | registered | yes | real | 2 | 0 | built + E2E |
| S-NEW-10 | Server trust prompt (FTPS / SFTP) | — | inside another window | yes | stub only | 2 | 0 | **MISSING** ⁵ |

Notes (each checked in today's code):

1. S-SET-01a: the clipboard format editor is drawn inside application settings
   (`features/core/settings/src/ui/render_editors.rs:256`) and has a real E2E test, but no unit/kittest tagged with its id.
2. S-SET-02d: task settings draws "This editor is not available yet" for every editor it does not know
   (`features/domain/workflows/src/ui/task_editors.rs:64`, `:122`), and for every Color and Size control
   (`task_render.rs:167`). The image editor toolbar editor is one of them.
3. S-DEST-01, S-CU-01, S-CU-01a: only the page models exist (`features/domain/upload/src/pages.rs`, `custom.rs:860`).
   There is no destination settings window and no custom uploader settings window; the E2E cases are ignored with
   "the destination settings window with its service cards is not built: B-29".
4. S-DEST-02: no OAuth authorization screen in any `ui` module or in `apps/desktop`. The OAuth flows exist in
   `features/domain/upload/src/providers.rs`, so a user cannot connect Imgur, Dropbox, Google Drive and the others.
5. S-DEST-03, S-DEST-04, S-DEST-06, S-NEW-10: the upload feature asks for these through its `DialogHost` trait
   (`features/domain/upload/src/prompts.rs:20`), and **nothing implements that trait**. The real engine answers
   "unavailable" for email, YouTube options and the trust prompt (`features/domain/upload/src/engine.rs:5-6`), and the
   custom uploader `{select:…}`/`{input:…}` prompts cannot show.
6. S-COM-08: no Update available window (see §2).
7. S-COM-10: `$TS` lists a separate notification window; Rust has one `Toast` kind whose a11y root is `s-shell-08`.
   Decide whether S-COM-10 is the same window, then tag or build it.
8. S-PIPE-02: the before-upload window kind is drawn by the pipeline window, but no E2E runs it; 6 `$TS` cases wait on
   "the pipeline does not ask the before-upload question".

## 5. Placeholder controls users can see

| Where | What shows | Code |
|---|---|---|
| Application settings | Color and Folder controls are plain text boxes: no colour picker, no Browse button | `features/core/settings/src/ui/render.rs:144` |
| Application settings | Job controls and unknown custom editors: "This editor is not available yet." | `render.rs:152`, `:172`; string `set-editor-pending` |
| Task settings | Color and Size controls, and every editor not in the list (toolbar customisation, destinations, image effects config, OCR help): "not available yet" | `features/domain/workflows/src/ui/task_render.rs:167`, `task_editors.rs:64` |
| Editor | the colour eyedropper is not built | `handoffs` cov_e_editor_panels row |

## 6. What "same layout" still needs, per screen

1. A screenshot of the Rust screen in the state of each `$TS` baseline (286 PNGs: dark and light).
2. A pixel diff against `git show 6f1119d1:apps/desktop/e2e/visual/mac/<s-id>.<theme>.png`, with the bar the plan
   sets (≤ 0.2 % different pixels at channel threshold 8, open issue OI-B3 for who signs it off).
3. The same default and minimum size as `$TS` (§3), and remembered bounds.
4. The fix in `crates/ui-kit` or the screen's `render_*` functions, then the Rust baseline regenerated from the
   matching screen.
