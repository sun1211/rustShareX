# 14 · Editor and image flows

Sources: `$ORIG/ShareX/TaskHelpers.cs` (`OpenImageEditor`, `AnnotateImageFromFile`, `AnnotateImageAsync`,
`AnnotateImage(Modern)`, `OpenImageBeautifier`, `BeautifyImage`, `OpenImageEffects*`, `ImportImageEffect`,
`PinToScreen*`, `OpenImageViewer`), `$ORIG/ShareX.ImageEditor/{Integration,Core,Presentation}/**`,
`$ORIG/ShareX.ImageEffectsLib/**`, `$ORIG/ShareX.Tools/Tools/PinToScreen/*`, `$ORIG/ShareX.HelpersLib/Presentation/ImageViewer/*`.

## Sequence diagram

Verified against `packages/core/src/services/image-task-service.ts` (`annotate` / `beautify` steps),
`apps/desktop/src/main/{editor-sessions,editor-host,index,intent-handlers}.ts`, `packages/core/src/features/editor/session.ts`,
`packages/ui-dom/src/editor/session/editor-session-window.tsx`.

Task-mode editor (after-capture annotate / beautify):

```mermaid
sequenceDiagram
    participant Pipe as ImageTaskService (annotate / beautify step)
    participant TI as TaskInteraction (desktop adapter)
    participant ES as EditorSessions
    participant Win as Editor window (EditorSessionWindow)
    participant EH as EditorHost
    Pipe->>TI: annotate(png, fromTask, openBackgroundPanel for beautify)
    TI->>ES: open(taskMode true)
    ES->>Win: open window for the session
    opt Copy, Save, Save as, Print, Pin, Upload
        Win->>EH: copyImage, saveImage, printImage, pinImage, uploadImage
        Note over Win: taskActionOutcome - AutoCloseEditorOnTask closes the editor and skips the notification
    end
    alt Continue
        Win->>ES: finish(sessionId, edited image)
        ES-->>Pipe: new image replaces the task image
    else Close or Cancel (exit confirmation when dirty)
        Win->>ES: finish(sessionId, undefined)
        ES-->>Pipe: undefined, step returns stop (task ends)
    end
```

Standalone editor and beautifier job:

```mermaid
sequenceDiagram
    participant Job as JobService (ImageEditor, ImageBeautifier)
    participant Main as openStandaloneEditor (index.ts)
    participant EH as EditorHost
    participant ES as EditorSessions
    participant Win as Editor window
    Job->>Main: filePath, openBackgroundPanel
    opt no file given
        Main->>EH: openFile (open dialog)
        Note over Main: the beautifier ends when the dialog is cancelled
    end
    Main->>ES: open(taskMode false)
    Win->>EH: saveImage(path or default path, saveAs)
    Note over EH: no path = screenshots folder + name pattern; the extension picks the encoder
    Win->>EH: uploadImage (upload-only task) or runImageTask (effects window)
```

## 1. Editor modes

| Mode | Entry | `taskMode` | Result |
|---|---|---|---|
| Task annotate | after-capture `AnnotateImage` | true ("Continue" workflow, no start screen) | returned image continues the pipeline; cancel stops the task |
| Task beautify | after-capture `BeautifyImage` | true + background panel open | same |
| Standalone empty | `ImageEditor` job without file, tray/menu Image editor | false (editor start screen: new/open/recent/paste) | on close with a result → `RunImageTask` (full pipeline) |
| Standalone from file | `ImageEditor` job with file, history "Edit image", toast "Annotate", task "Edit image" | false | same |
| Beautifier tool | `ImageBeautifier` job (file or open dialog) | false + background panel open | result → `RunImageTask` |

Standalone editors run on their own STA thread; the result image (if any) is passed to `RunImageTask` on completion.

Deviation: in the rebuild a standalone editor (`openStandaloneEditor`, `apps/desktop/src/main/index.ts`) is not awaited and its close does not
feed an image into `RunImageTask`: `EditorSessions.open` only matters in task mode, and the standalone editor saves/uploads itself through
`EditorHost` (its Upload action runs an upload-only task, `uploadOnlyTaskSettings`). Task-mode annotate/beautify
(`image-task-service.ts`) match the table; close/cancel returns `undefined` and stops the task.

## 2. Editor callbacks (host services)

| Editor action | Host behaviour |
|---|---|
| Copy | copy image to clipboard (UI thread) |
| Save | if the editor has no path: screenshots folder + name pattern (`ImageFormat` extension); save; return path. Rebuild: `createEditorHost.saveImage` (`editor-host.ts`); the chosen extension (png/jpg/gif/bmp, else PNG) picks the encoder |
| Save as | save-file dialog starting with that default path |
| Print | print (flow 06 §4 #6 rules) |
| Pin to screen | pin a copy (§5) |
| Upload | `UploadManager.UploadImage(image, settings)` → after-capture = upload only → pipeline. Rebuild: `EditorHost.uploadImage` (image task with `uploadOnlyTaskSettings`); the effects window's Upload uses `EditorHost.runImageTask` (default task settings) |
| Continue (task mode) | return the image to the task |
| Close | if `ShowExitConfirmation` and dirty → confirm; cancel result in task mode |

Options (`ImageEditorOptions`): last tool, window state/size, exit confirmation, zoom to fit on open, quick crop,
**auto-close editor after a task action** (`AutoCloseEditorOnTask`: after copy/save/upload etc. the editor closes),
auto-copy to clipboard, insert-image dialog, notifications, per-tool defaults (thickness, corner radius, shadow
color/blur/opacity/offset, border style, arrow style, cursor type, text font/size/alignment/bold/italic, speech
balloon font/tail, step font/type/tail, blur/pixelate/magnifier/spotlight strengths, ellipse shapes), background
(beautifier) settings (margin, padding, smart padding, rounded corner, shadow radius, type, image path), recent image
files count, toolbar customization.

## 3. Editor functions

- **Tools** (`EditorTool`): select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step/number,
  emoji, image (insert), cursor, crop, cut out, smart eraser, blur, pixelate, highlight, magnify, spotlight.
- **Annotation commands:** copy/cut/paste annotation, duplicate, delete, bring forward/to front, send backward/to back,
  clear annotations, reset number counter, set color, set stroke width.
- **Image commands:** new image, open, open recent, paste (image from clipboard), crop (quick crop), cut out
  (vertical/horizontal), auto crop (tolerance), resize image (sampling), resize canvas (sides + color), rotate 90° CW/
  CCW, 180°, custom angle (auto-resize, preview, commit/cancel), flip horizontal/vertical, flatten, quick effects
  (black & white, sepia, invert, polaroid, emboss, edge detect, mean removal, smooth).
- **Background panel (the beautifier)** (`MainViewModel.BackgroundState.cs:38-44`, `ImageEditorOptions`): type
  **Gradient / Color / Transparent / Image / Wallpaper**; gradient presets (`ApplyGradientPreset`), solid colour,
  background image path, **Wallpaper** = the current desktop wallpaper read through `IDesktopWallpaperService`
  (Windows, macOS and Linux implementations; hidden when not supported — the editor never *sets* the wallpaper);
  margin (80), padding (40), smart padding, rounded corner (20), shadow radius (30), **output ratio**
  (`SetOutputRatio`). There is no separate beautifier window: `BeautifyImage` and `ImageBeautifier` open this editor
  with the panel open (§1).
- **Effects panel:** browse all effects by category, parameters, live preview (cancel restores), apply.
- **View:** zoom in/out, zoom to fit, reset zoom, toggle toolbars/settings/effects panels, toolbar customization.
- **History:** undo/redo (mementos incl. canvas for destructive ops); at most **50** mementos, of which at most **5**
  hold full canvas bitmaps; the oldest are dropped (`Core/History/EditorHistory.cs:45,50`).
- **Selection:** a single selected annotation (`EditorCore.SelectedAnnotation`); no multi-select (non-goal).
- **Keyboard** (`EditorView.OnKeyDown`): Delete removes the selection; **Ctrl**: Z undo, Y redo, X cut annotation,
  C copy image (copy annotation with Ctrl+Shift+C), V paste, D duplicate, S save, N new, O open, P pin to screen,
  U upload, H toggle toolbars; **Ctrl+Shift**: Z redo, F flatten, P print, S save as; **no modifier**: arrows move the
  selected shape 1 px (Shift: 10 px), Home bring to front, End send to back, PageUp bring forward, PageDown send
  backward, Enter confirm crop or **Continue** in task mode; toolbar tool hotkeys (configurable per tool, with or
  without Shift/Ctrl) select tools; Esc cancels/closes.

## 4. Image effects

- **Presets** live in task settings Image section: `ImageEffectPresets` (list), `SelectedImageEffectPreset`,
  `ShowImageEffectsWindowAfterCapture`, `ImageEffectOnlyRegionCapture`, `UseRandomImageEffect`.
- **Catalog:** the window's "Add effect" menu offers the **51 legacy `ImageEffectsLib` effects**
  (`ImageEffectCatalog.All`, `ImageEffectsWindow.axaml.cs:83`), not the 232 editor effects (those are in the editor's
  effect browser only). Presets store legacy effects polymorphically (`$type`). The rebuild ports the 51 legacy
  effects 1:1 with every parameter (D15), so presets render and round-trip unchanged.
- **Tool window** (`ImageEffects` job): source image (file / clipboard / opened file), presets list, effects per
  preset with parameters, live preview, save (dialog), upload (`RunImageTask` with a copy), link to the effects docs;
  selected preset index written back.
- **Preset window** (`OpenImageEffectsSingleton`, e.g. after importing a package): edit presets without a source image.
- **After-capture dialog mode** (`ShowImageEffectsWindowAfterCapture`): choose a preset for this capture; selection saved.
- **Import `.sxie`** (`ImportImageEffect`: file open, CLI `-ImageEffect <file>`): extract the package into
  `ImageEffects/` (config JSON + assets), open the preset window with the imported config; if `AddImageEffects` is not
  enabled in the default after-capture tasks → ask "enable image effects?" → add the flag. Rebuild: `apps/desktop/src/main/intent-handlers.ts`
  (`importPackage`, append and select the preset, confirm, add the flag); `open-file.ts` maps a double-clicked `.sxie` to `-ImageEffect`.
- **Packager** window: build a `.sxie` from a preset and its asset folder.
- **`.sxie` rules** (`ImageEffectPackager.cs:33,88`, `ImageEffectPathHelpers.cs:80-129`,
  `ImageEffectsWindow.axaml.cs:131,182-201`): a zip with a fixed `Config.json` entry plus **image assets only**;
  extraction capped at 100 000 000 bytes in total; extracted into the `ShareXImageEffects` special folder
  (`<personal>/ImageEffects/`); every entry path must stay inside that folder (no `..`, absolute, UNC, device paths,
  no reparse points); the packager requires the assets folder to be **inside** the image effects folder.

## 5. Pin to screen

- **Startup window** (`PinToScreen` job without file): pick source — capture region (overlay; pin at the region's
  screen location), clipboard image, image file; options link.
- `PinToScreenFromScreen`: region overlay → pin at the region location. `…FromClipboard`: message if no image.
  `…FromFile`: open-image dialog (or the given file). `PinToScreenCloseAll`: close all pins + sound.
- **Pinned window:** frameless topmost (`TopMost`), initial scale (20–500 %, step `ScaleStep`), initial opacity
  (10–100 %, step `OpacityStep`), high-quality scaling, placement + offset relative to the cursor/screen
  (`Placement`, `PlacementOffset`), keep center when scaling, background color, shadow, border (size, color).
  Interactions: drag to move; **double-click** minimizes to a small thumbnail (and back); **wheel** = zoom,
  **Ctrl+wheel** = opacity; **middle click** resets scale/opacity; **right click** closes; arrows move 1 px (Shift
  10 px); **Ctrl+C** copies the image; +/- keys zoom; toolbar on hover with the same actions.
- Action-completed sound after pinning.

## 6. Image viewer

`ImageViewer` job / thumbnail click action / history "Show image(s)": shows one image or a list with a selected index
(next/previous), zoom/fit; empty viewer allows opening a file (`ImageViewerWindow.axaml.cs:45-47,143-199`):
- **Ctrl+wheel** zooms 0.1×–10× by a factor of 1.2, anchored at the pointer; **plain wheel** and **←/→** go to the
  previous/next image (wrap-around optional, `ImageViewerViewModel.cs:94-98`);
- **Esc / Enter / Space** close; the window **closes when it loses focus**; click behaviour as in S-VIEW-01.
- No animated-GIF playback and no "open in editor" in the original.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-14-01 | Task annotate: Continue returns edits; Close cancels the task; auto-close after task action. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-02 | Standalone editor result goes through `RunImageTask`; Save uses pattern + screenshots folder when no path. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-03 | Beautify after-capture opens the background panel; result replaces image. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-04 | Effects: random preset, selected preset, dialog mode saves selection; `.sxie` import enables effects on Yes. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-05 | Pin: every interaction above; pin-from-screen position equals region location; close-all. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-06 | Every editor tool creates its annotation with the original defaults; every annotation command and image command (E2E, one per command). | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-07 | Every editor keyboard shortcut of §3 (with ⌘ for Ctrl on macOS); tool hotkeys, customization, duplicate rejected. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-08 | Undo/redo limits: 51st memento drops the oldest; 6th canvas snapshot drops the oldest bitmap. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-09 | Background panel: each type (Gradient/Color/Transparent/Image/Wallpaper), margin, padding, smart padding, radius, shadow, output ratio; Wallpaper hidden when unsupported. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-10 | Effects window: the 51 legacy effects in the Add menu; each preset operation; package `.sxie`; malicious `.sxie` (`../`, absolute path, oversize, non-image) rejected. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-11 | A legacy preset fixture with every legacy effect round-trips byte-equivalent and renders equal to its golden. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-12 | Effect browser: search, categories, recent (10), favourites persisted. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-13 | Image viewer: Ctrl+wheel zoom anchor, wheel/arrow navigation, Esc/Enter/Space close, close on focus loss. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
| FS-14-14 | Editor start screen: new, open, recent, paste. | P2-06, P2-17, P2-18, P4-09 | P4-12 |
