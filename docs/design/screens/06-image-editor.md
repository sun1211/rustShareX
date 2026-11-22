# 06 · Image editor

The editor is one reusable view (`EditorView`) hosted in a window (`EditorWindow`), in the region-capture overlay
(annotation during capture) and in task settings (toolbar customisation). Behaviour, modes, callbacks and the full
keyboard map: [`../../flow/14-editor-and-image-flows.md`](../../flow/14-editor-and-image-flows.md). Entry format as in
[`01-app-shell.md`](01-app-shell.md). Picker controls are reusable components, described in
[`../components.md`](../components.md#editor-pickers).

Source root: `$ORIG/ShareX.ImageEditor/Presentation/` (Views, Controls, ViewModels, Controllers, Theming).

---

## S-ED-01 · Editor window and editor view

- **Original:** `Views/EditorWindow.axaml(.cs)`, `Views/EditorView.axaml(.cs)` + partials (`EditorView.ToolbarHandlers.cs`, `EditorView.EffectsHost.cs`, `EditorView.ImageInsert.cs`), `Controls/EditorBuiltInToolbars.axaml`, `Controls/AnnotationToolbar.axaml`, `ViewModels/MainViewModel*.cs` · catalog [`EditorWindow`](../catalog/EditorWindow.md), [`EditorView`](../catalog/EditorView.md), [`EditorBuiltInToolbars`](../catalog/EditorBuiltInToolbars.md), [`AnnotationToolbar`](../catalog/AnnotationToolbar.md), [`MainViewModel`](../catalog/MainViewModel.md), [`MainViewModel.ToolOptions`](../catalog/MainViewModel.ToolOptions.md), [`MainViewModel.Notifications`](../catalog/MainViewModel.Notifications.md), [`MainViewModel.BackgroundState`](../catalog/MainViewModel.BackgroundState.md)
- **Opens from:** after-capture "Open in image editor" / "Beautify image" (task mode), `ImageEditor` and `ImageBeautifier` jobs, history/toast/task "Edit image", tray/menu.
- **Window:** title "ShareX - Image Editor" (+ file name / dimensions), centred, starts **maximized**; remembers state when "Remember window state" is on.

**Layout**

```
┌ ShareX - Image Editor — shot.png ───────────────────────────────────────────────────────────────────────┐
│ ┌ Main toolbar (top, centred floating capsule) ──────────────────────────────────────────────────────────┐ │
│ │ [📄▾ File] │ [↖ Select] │ [▭][◯][╱][➚][✎][T][💬][①][🖼][😀][⌖][▮ Highlight][⌫ Smart eraser][◌ Blur]   │ │
│ │ [▦ Pixelate][🔍 Magnify][◐ Spotlight] │ [⛶ Crop][✂ Cut out] │ [▣ Background][✨ Image effects]         │ │
│ │ [↶][↷][🗑][🗑all]                                                                                     │ │
│ └────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│ ┌ Tool options bar (contextual; shows only options of the active tool / selection) ──────────────────────┐ │
│ │ [tool icon] [■▾ border] [■▾ fill] [A▾ text] [●▾ width] [┄▾ style] [◜▾ radius] [Font▾] [≡▾] [➚▾]      │ │
│ │ [cursor▾] [30▾] [B] [I] [①▾ step type] [1…▾ start] [strength ───●──] [◯ ellipse] [tail] [shadow]      │ │
│ └────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│ ┌ Background panel (left sidebar, │                                                  │ Effects browser  ┐ │
│ │ when open)                     │          canvas (checkered outside image)          │ (right sidebar,  │ │
│ │ Margin  ──●── 0..200           │          annotations, crop overlay, spotlight      │  when open)      │ │
│ │ Padding ──●── 0..200           │                                                  │                  │ │
│ │ Smart padding [toggle]         │                                                  │                  │ │
│ │ Rounded corner ─●─ 0..50       │                                                  │                  │ │
│ │ Shadow radius ─●─ 0..100       │                                                  │                  │ │
│ │ Ratio [Auto][1:1][4:3]…        │                                                  │                  │ │
│ │ Background [Gradient ▾] …      │                                                  │                  │ │
│ └────────────────────────────────┘                                                  └──────────────────┘ │
│                     ┌ Bottom bar (centred capsule) ─────────────────────────────────────────────┐          │
│                     │ [🔍 100% ▾] │ [✕ Cancel] [✓ Continue] (task mode) │ [⧉][💾][💾+][📌][🖨][⬆]  │          │
│                     └───────────────────────────────────────────────────────────────────────────┘          │
│                                   (in-editor notification toast, bottom-centre)                            │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

**Main toolbar** (`AnnotationToolbar`, items from `ToolbarItemDefinition`, user-customisable — S-ED-08):

| Item | Icon / hotkey | Notes |
|---|---|---|
| File | file menu ▾ | flyout: New… (Ctrl+N), Open… (Ctrl+O), Open recent ▸ (history icon; only when recent files exist), ─, Save (Ctrl+S), Save as… (Ctrl+Shift+S), ─, Exit (Escape) |
| Select | V | begins a group |
| Rectangle R · Ellipse E · Line L · Arrow A · Freehand F · Text T · Speech Balloon O · Step N · Image I · Emoji J · Cursor K · Highlight H · Smart Eraser W · Blur B · Pixelate P · Magnify M · Spotlight S | per-tool icon, tooltip "Name (key)" | Image opens the file picker ("Select image") then S-ED-05; Emoji opens S-ED-06 |
| Crop C · Cut Out U | | Crop begins a group; Enter confirms crop |
| Background | panel toggle | opens/closes the background (beautifier) sidebar |
| Image Effects | panel toggle | opens the effects browser; tooltip "{0} Favorite image effects (Right click)" — right-click shows a menu of favourite effects |
| Undo · Redo · Delete · Delete all | tooltips "Undo (Ctrl+Z)", "Redo (Ctrl+Y)", "Delete (Delete)", "Delete all (Shift+Delete)" | enabled by history / selection / annotations |

**Tool options bar** (contextual, `ShowX` flags per tool): active-tool icon; Border color, Fill color, Text color (colour
dropdowns, text variant shows "A"); Thickness (width picker 2–20, default 4); Border style (Solid, Dash, Dot, DashDot,
DashDotDot); Corner radius (0, 2, 4, 6, 8, 10, 15, 20, 25, 30; default 4); Font family (installed fonts, default Segoe UI);
Horizontal alignment (Left, Center, Right); Arrow style (Classic, Modern, Double, Basic, Line); Cursor type (system cursor
images: AppStarting, Arrow, Cross, Default, Hand, Help, IBeam, No, …; 28 values); Font size (10, 13, 16, 20, 24, 30, 48, 72, 96, 144,
216, 288; default **48** for Text and Speech balloon, **30** for Step); Toggle bold; Toggle italic; Step type (Numeric, UppercaseLetter, LowercaseLetter, UppercaseRoman,
LowercaseRoman); Starting number (1–10 + "…" custom); Effect strength slider (**blur / pixelate / magnify / spotlight**; `ShowStrength`); Blur amount (spotlight only); Toggle
ellipse shape (**magnify and spotlight only**; `ShowEffectEllipse`, `MainViewModel.ToolOptions.cs:933-956`); Toggle tail
(speech balloon/step); Shadow toggle (tooltip "Toggle shadow" / "Shadow options (Right click)") — **right-click opens the
shadow popup**: "Shadow", "Shadow color" (dropdown), Blur 0–200, Opacity 0–1, Offset X −200–200, Offset Y −200–200.

**Persisted option per control** (`ImageEditorOptions`; each change is saved, the rebuild tests each key — P4-02):

| Control / state | Keys |
|---|---|
| Last tool | `LastUsedAnnotationTool` (Rectangle) |
| Generic shapes | `BorderColorHex` (#F23C3C), `FillColorHex` (transparent), `Thickness` (4), `CornerRadius` (4), `BorderStyle` (Solid), `ArrowStyle` (Classic), `CursorType` (Default) |
| Shadow | `Shadow` (false), `ShadowColorHex`, `ShadowBlurRadius`, `ShadowOpacity`, `ShadowOffsetX`, `ShadowOffsetY` (defaults from `Annotation`: #80000000, 4, 3, 3) |
| Text | `TextBorderColorHex`, `TextTextColorHex`, `TextThickness` (8), `TextFontSize` (48), `TextFontFamily` ("Segoe UI"), `TextHorizontalAlignment` (Center), `TextBold` (true), `TextItalic` |
| Speech balloon | `SpeechBalloonBorderColorHex`, `SpeechBalloonFillColorHex`, `SpeechBalloonTextColorHex`, `SpeechBalloonThickness` (4), `SpeechBalloonFontSize` (48), `SpeechBalloonFontFamily`, `SpeechBalloonTextHorizontalAlignment`, `SpeechBalloonTextBold`, `SpeechBalloonTextItalic`, `SpeechBalloonTail` (true) |
| Step | `StepBorderColorHex`, `StepFillColorHex`, `StepTextColorHex`, `StepThickness` (4), `StepFontSize` (30), `StepTextBold`, `StepType` (Numeric), `StepTail` (true) |
| Highlight | `HighlightFillColorHex` (yellow) |
| Effect tools | `BlurStrength` (30), `PixelateStrength` (20), `MagnifierStrength` (2), `MagnifierEllipse`, `SpotlightStrength` (30), `SpotlightBlur` (0), `SpotlightEllipse` |
| Background panel | `BackgroundMargin` (80), `BackgroundPadding` (40), `BackgroundSmartPadding` (true), `BackgroundRoundedCorner` (20), `BackgroundShadowRadius` (30), `BackgroundType` ("Transparent"), `BackgroundGradientColor1Hex`, `BackgroundGradientColor2Hex`, `BackgroundColorHex`, `BackgroundImagePath` |
| Recent / favourites | `RecentImageFiles` (max `MaxRecentImageFiles` 10), `RecentEffects` (10), `FavoriteEffects` (`DefaultFavoriteEffects`) |
| Window | `RememberWindowState`, `IsWindowMaximized`, `WindowWidth` (1280), `WindowHeight` (720) |
| Settings page (S-SET-02 Image editor) | `ShowExitConfirmation`, `ZoomToFitOnOpen`, `QuickCrop`, `AutoCloseEditorOnTask`, `AutoCopyImageToClipboard`, `ShowInsertImageDialog`, `ShowNotifications`, `ToolbarItems` |

The `Color` mirror properties are `[JsonIgnore]`; only the `*Hex` keys are stored.

**Background panel** (left sidebar, `SidebarScrollViewer`): header "Background"; Margin 0–200; Padding 0–200; "Smart padding"
toggle (enabled when the image has a uniform border); Rounded Corner 0–50; Shadow Radius 0–100; Ratio buttons Auto, 1:1, 4:3,
3:2, 16:9, 5:3, 9:16, 3:4, 2:3; Background type combo (Gradient, Color, Transparent, Image, Wallpaper (when available)):
Gradient → preview bar with two colour stops (tooltips "Edit gradient color 1" / "Edit gradient color 2", each opens a
`ColorPickerPanel` popup) + grid of gradient preset swatches (tooltip = name); Color → swatch (tooltip "Edit background
color") opening a colour popup; Wallpaper → the current desktop wallpaper read through `IDesktopWallpaperService`
(Windows/macOS/Linux; the option is absent when unsupported — the editor never sets the wallpaper); Image → [Browse background image…] ("Select background image") +
"Background image" path text.

**Canvas host:** scroll viewer with zoom transform; preview frame (shadow, checkered transparency) containing the Skia canvas
(`SKCanvasControl`), spotlight overlay, annotation canvas (selection handles, text editing); overlay canvas for crop
rectangle; interaction-capture layer during modal drags.

**Canvas context menu** (right-click on canvas or an annotation): Undo Ctrl+Z, Redo Ctrl+Y, ─, Delete Delete, Delete all
Shift+Delete, Flatten Ctrl+Shift+F, ─, Cut Ctrl+X, Copy Ctrl+Shift+C, Paste Ctrl+V, Duplicate Ctrl+D, ─, Bring to front Home,
Bring forward PageUp, Send backward PageDown, Send to back End, ─, Hide toolbars / Show toolbars Ctrl+H.

**Bottom bar** (`EditorBuiltInToolbars`): Zoom dropdown (tooltip "Zoom (Ctrl + Wheel)"; 25%, 50%, 75%, 100%, 125%, 150%, 200%,
300%, 400%, "Zoom to Fit"); task-mode group: Cancel "Cancel (Esc)" (task-mode cancel colour) and Continue — tooltip
"Continue (Enter)" or "Run after capture tasks (Enter)" (continue colour); action group (hidden in task mode): Copy image to
clipboard (Ctrl+C), Save image (Ctrl+S), Save image as… (Ctrl+Shift+S), Pin image to screen (Ctrl+P), Print image…
(Ctrl+Shift+P), Upload image (Ctrl+U).

**In-editor notifications** (bottom toast with icon, auto-hide, only when "Show notifications" is on): "Image opened."
+ "File path: {0}", "New image created." + "Size: {0}x{1}", "Image cropped.", "Image cut out.", "Image inserted.",
"Image auto-cropped.", "Image resized.", "Canvas resized.", "Image rotated 90 degrees clockwise." / "…counterclockwise." /
"Image rotated 180 degrees." / "Image rotated by {0} degrees.", "Image flipped horizontally." / "…vertically.", "Image effect
applied.", "Image saved to file.", "Image copied to clipboard.", "Image printed.", "Image pinned to screen.", "Image is
uploading."

**Modal host:** in-view modal layer (scrim + centred card) used by S-ED-02…S-ED-08 — never separate OS windows.

- **States:** no image (start screen), task mode vs standalone, toolbars hidden (Ctrl+H), sidebar left/right open, crop
  active, text editing, dirty (exit confirmation), effect preview active.
- **Easter egg:** `ShaderEasterEggOverlay` (hidden shader overlay; keep as optional, D11 family).
- **Rebuild notes:** editor model, history, tools and renderers are core (`EditorCore`, P2-17/P2-18); the view is a thin
  React host over CanvasKit (desktop/web) and react-native-skia (mobile). Keep tool hotkeys and per-tool option visibility
  as data (tool → option list). macOS shortcuts map Ctrl → ⌘.
- **Links:** F-ED-01..04, F-ED-25..30, F-BEA-01 · P4-01..P4-06, P4-11, P4-12 · flow 14.

---

## S-ED-02 · Start screen (editor)

- **Original:** `Views/Dialogs/StartScreenDialogView.axaml`, `ViewModels/StartScreenDialogViewModel.cs` · catalog [`StartScreenDialogView`](../catalog/StartScreenDialogView.md)
- **Shown when:** standalone editor opened without an image.
- **Content:** title "Start Screen", close ✕; error line (circle_x + status, e.g. "Failed to load image from clipboard.",
  "…Clipboard does not contain an image.", "The URL does not point to a valid image.", "Failed to download image: {0}",
  "The file no longer exists. {0}", "Failed to load image file. {0}", "Please enter a valid HTTP or HTTPS URL.");
  large action buttons: Create new image… (image_plus) → S-ED-03, Open image file… (folder_open; "Open image"), Load image
  from clipboard (clipboard_paste), Load image from URL… (link) → inline URL box (placeholder
  `https://example.com/image.png`) + progress + [Load] [Cancel], Exit (log_out). Right column "Recent files" (history icon):
  list of paths (tooltip full path) or "No recent image files yet."
- **Links:** F-ED-* · P4-06.

## S-ED-03 · New image

- **Original:** `NewImageDialogView.axaml` · catalog [`NewImageDialogView`](../catalog/NewImageDialogView.md)
- **Content:** "New Image"; Width 1–10000 "pixels"; Height 1–10000 "pixels"; Background: ( ) Transparent / ( ) Solid color +
  colour dropdown (enabled for solid); [OK] [Cancel].
- **Links:** F-ED-02 · P4-06.

## S-ED-04 · Exit confirmation

- **Original:** `ConfirmationDialogView.axaml`, `ConfirmationDialogViewModel.cs` · catalog [`ConfirmationDialogView`](../catalog/ConfirmationDialogView.md)
- **Content:** title "Exit Confirmation", ⚠️, "There are unsaved changes. Would you like to save the changes before closing the
  image editor?", [Yes] (default) [No] [Cancel]. Generic: title and message are parameters.
- **Links:** F-ED-04 · P4-06.

## S-ED-05 · Insert image

- **Original:** `InsertImageDialogView.axaml`, `InsertImageDialogViewModel.cs` · catalog [`InsertImageDialogView`](../catalog/InsertImageDialogView.md)
- **Shown when:** pasting/dropping/inserting an image into a non-empty canvas with "Show insert image dialog" on.
- **Content:** "Insert image", "Choose how to place the incoming image on the current canvas.", "Incoming image: {0} x {1}px",
  close ✕; three option cards: Insert image in the center (locate_fixed; "Keeps the current canvas size."), Insert image
  below (arrow_down_to_line; "Expands the canvas downward before adding the image."), Insert image on right side
  (arrow_right_to_line; "Expands the canvas to the right before adding the image.").
- **Links:** F-ED-26 · P4-06, P4-11.

## S-ED-06 · Emoji picker

- **Original:** `EmojiPickerDialogView.axaml`, `EmojiPickerDialogViewModel.cs` · catalog [`EmojiPickerDialogView`](../catalog/EmojiPickerDialogView.md)
- **Content:** search box (placeholder "Loading emojis..." then "Search emojis... ({0})"), group combo; summary "Browse emojis" /
  "{group} • {n} emojis" / "Search results • {n} matches"; wrap grid of emoji buttons (tooltip = name); empty "No emojis match
  this search." + "Try a different keyword."; loading state (progress + "Loading emojis..." + "The picker is ready. Emoji
  previews are loading in the background."); [Cancel].
- **Rebuild notes:** emoji assets (Twemoji-style images) imported by P4-11; licence recorded.

## S-ED-07 · Effect browser panel and effect parameter dialog

- **Original:** `Controls/EffectBrowserPanel.axaml(.cs)`, `Controls/SchemaDrivenEffectDialog.axaml(.cs)`, `Controls/EffectSlider.axaml`, `Views/EditorView.EffectsHost.cs` · catalog [`EffectBrowserPanel`](../catalog/EffectBrowserPanel.md), [`SchemaDrivenEffectDialog`](../catalog/SchemaDrivenEffectDialog.md)
- **Effect browser (right sidebar):** search "Search image effects... ({0})"; categories with header text: **Recent** (hint
  "Right-click an effect item to remove it from Recent."), **Favorites** (hint "Right-click an effect item to add or remove it
  from Favorites."), **Adjustments**, **Manipulations** (incl. image operations: auto crop, rotate 90° CW/CCW/180°/custom,
  flip H/V, resize image, resize canvas…), **Drawings**, **Filters**; each item = icon + name, tooltip = description; click
  applies immediately (no-parameter effects) or opens the parameter dialog.
- **Parameter dialog (`SchemaDrivenEffectDialog`):** header icon + effect title; parameter rows generated from the effect
  schema — slider with value label, labelled toggle switch, combo, colour dropdown, numeric box, text box, file path with
  [Browse…]; live preview on the canvas while editing; [Cancel] (restore) [Apply].
- **Links:** P4-05, P2-06 · flow 14 §3.

## S-ED-08 · Customize toolbar

- **Original:** `ToolbarCustomizationDialogView.axaml`, `ToolbarCustomizationDialogViewModel.cs`, `ToolbarCustomizationItemViewModel.cs` · catalog [`ToolbarCustomizationDialogView`](../catalog/ToolbarCustomizationDialogView.md), [`ToolbarCustomizationItemViewModel`](../catalog/ToolbarCustomizationItemViewModel.md)
- **Opens from:** task settings → Image editor → "Customize toolbar…" (S-SET-02d), editor toolbar.
- **Content:** title "Customize Toolbar", [Reset toolbar to default]; one row per toolbar item: icon, name, hotkey box
  (read-only; tooltip "Click and press a shortcut. Backspace or Delete clears it."; disabled for File/Background/Image
  Effects), Move up, Move down, "Begin group" toggle (arrow_right_from_line), "Show / Hide" toggle switch (File cannot be
  hidden); validation line ("Invalid hotkey for {0}. Use formats like R, Ctrl+R, or Ctrl+Shift+R.", "{0} and {1} use the same
  hotkey ({2})."); [OK] (disabled while invalid) [Cancel].
- **Links:** P4-02.

---

## Reusable editor controls (summary — details in components.md)

| Control | Where |
|---|---|
| `ColorPickerDropdown` (swatch button, optional "A" label, chevron → popup with `ColorPickerPanel`) | tool options, background, shadow, new image, effect dialog, app settings accent |
| `ColorPickerPanel` (Avalonia `ColorView` spectrum/palette/components tabs + [Pick color from screen]) | inside colour popups |
| Picker dropdowns: Width, BorderStyle, CornerRadius, FontFamily, FontSize, TextHorizontalAlignment, ArrowStyle, CursorType, StepType, Number, Zoom | tool options, bottom bar |
| `StrengthSlider` (value label + slider) | effect strength, spotlight blur |
| `LabeledToggleSwitch` (whole row toggles) | smart padding, effect booleans |
| `EffectSlider` (labelled slider for effect params) | effect dialog |
| `SKCanvasControl`, `SpotlightOverlayControl` | canvas host |
