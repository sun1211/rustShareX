# Reusable components

Every reusable control, layout pattern and popup of the original, with where it is used and what the rebuild component
must do. Tokens and style classes: [`design-system.md`](design-system.md). Screens: [`README.md`](README.md).
Target packages: `@sharex/ui-dom` (desktop + web React components), `@sharex/react` (hooks), mobile equivalents in
`apps/mobile` (P9). Component names in **bold** are the proposed rebuild names.

Inventory of the original's reusable classes (all accounted for below): 31 `UserControl`s, 16 custom `Control`s
(`AdvancedColorPickerControl`, `AnimatedGifTrimmerTimeline`, `ImageComparisonSlider`, `MagnifierPixelGrid`,
`MonitorTestPatternControl`, `NetworkMonitorChart`, `OutlinedTextControl`, `RecordingRegionBorder`, `RegionSelectionOverlay`,
`RulerOverlayControl`, `SKCanvasControl` (+ `SpotlightOverlayControl`), `ShaderEasterEggOverlay`, `SpeechBalloonControl`,
`SpotlightControl`, `StepControl`, `VideoTrimmerTimeline`), `EffectSlider` (Slider), `EmojiPreviewImage` (Image), and the
code-built builders (`TaskSettingsPageBuilder`, `DestinationSettingsPageBuilder`, `DestinationSettingsAccounts`,
`MainMenuBuilder`, `MouseHighlighterSettingsControl`, `ImageEffectOptionsPanel`).

---

## 1. Primitives (styled base controls)

| Rebuild | Original | Notes |
|---|---|---|
| **Button** (`variant`: default, toolbar, picker, transparent, ratio, effect-item, task-cancel, task-continue; `active`) | Avalonia `Button` + classes | height 40, radius 4; see design-system §6 |
| **IconButton** | Button with Lucide glyph + tooltip | toolbar 40 × 40, glyph 18; tooltip shows shortcut "(Ctrl+S)" |
| **TextField**, **TextArea**, **PasswordField** (● mask, "stored securely"), **NumberField** (min/max/step, spinner), **Select** (combo), **AutoComplete** | TextBox, NumericUpDown, ComboBox, AutoCompleteBox | min height 40; disabled styling |
| **Checkbox**, **Radio**, **Switch** | CheckBox, RadioButton, ToggleSwitch | label SemiBold 13; checked = accent |
| **Slider** + value label | Slider (+ `EffectSlider`, `StrengthSlider`) | accent track; `StrengthSlider` = value text + slider (editor strength, spotlight blur) |
| **LabeledSwitchRow** | `LabeledToggleSwitch` (`side-panel-toggle-row`) | whole row toggles; used in editor background panel and effect dialog |
| **Menu**, **ContextMenu**, **MenuFlyout**, **CompactMenu** | ContextMenu / MenuFlyout / `compact-menu-item` | icons, shortcuts (`InputGesture`), checkable (`bold-when-checked`), radio groups (destinations), submenus |
| **Tooltip** | ToolTip.Tip | always include the keyboard shortcut when one exists |
| **ProgressBar** (determinate / indeterminate) | ProgressBar | status bars, downloads, encoding |
| **Separator** | Separator | separator colour |
| **Capsule** | `capsule` | accent pill (zoom %, badges) |
| **Icon** | Lucide glyph `TextBlock.icon` | `lucide` package; names 1:1 |

## 2. Layout patterns

### Settings shell

Used by Application settings, Task settings, Destination settings (S-SET-01, S-SET-02, S-DEST-01).
- **SettingsNavigation** (`SettingsNavigation.axaml`): search box "Search settings" + tree (icon + title, parents with
  children; selecting a parent selects its first child). Search (`SettingsSearch`) indexes each page's title, every
  card's displayed text and combo items; the tree keeps only pages whose text contains every search term (case-insensitive) and each page shows only matching
  cards (page title also counts; cards inside hidden availability containers are ignored).
- **SettingsPage**: title with icon + vertical stack of **SettingsCard**s (heading + rows). Row kinds from the builders:
  `Row(label, control)`, `Check`, `Button`, `ButtonRow`, `Number(min,max,step)`, `EnumCombo` (localized names), `ObjectCombo`,
  `Text`, `SoundPath` (check + path + browse), `Hint` (muted text), `PixelInfoText` / name-pattern boxes with a right-click
  **VariableMenu**.
- **OverrideCard / EnabledCard**: for workflow task settings — "Override … settings" check; the rest of the page is disabled
  until checked.
- **ReflectionPage**: pages generated from a schema (task Advanced, destination simple members) — in the rebuild generated
  from the zod/JSON schema of the settings, with the same grouping (category → card) and the same secret masking rule.
- **RestartBanner** + **StatusBar** (progress + message).
- Deep links by page id (`settings://<window>/<page>`).

### Overlay editor (in-window modal)

Scrim (`modal-scrim`) + centred card: header icon tile + title + subtitle + optional close ✕, body, footer [Save] [Cancel],
inline error text focusing the field. Used for clipboard format, action, watch folder, notification buttons, toolbar
customisation, test URL syntax, history stats/import/settings/edit/prompt, metadata strip confirm, hotkey reset confirm,
OCR services editor. Rebuild: **OverlayDialog** (focus trap, Esc = Cancel, Enter = Save in single-line fields).

### Pipeline dialog

After capture, before upload, after upload, file exists, warnings, upload entry windows (S-PIPE-*, S-UPL-*): header icon tile
+ title + subtitle; body; footer secondary-left/primary-right; topmost on desktop. Returns a typed result to core.
Rebuild: **PipelineDialog** (desktop: own window; web: modal; mobile: sheet).

### Preview surface

Checkered backdrop (`Brush.Checkered`), image fit, size badge `W × H` (capsule), empty state (icon + text), context menu
"Copy preview image". Used in pipeline dialogs, effects window, QR, analyze image, history preview. Rebuild:
**PreviewSurface**.

### Batch tool

Image resizer / converter / watermark / thumbnailer / combiner / GIF maker (S-TOOL-01..06, S-TOOL-18): **FileList** (Add…,
Remove, Move up/down where order matters, count, drop zone "Drop images here or use the Add button"), **ComparePreview**
(`ImageComparisonSlider`), **OutputCard** (format, quality/background, name template, folder + Browse, message), primary
action. Rebuild: **BatchToolLayout** with slots.

### Media trimmer

Video trimmer / GIF trimmer (S-TOOL-15, S-TOOL-19): player/preview, transport (previous frame, play/pause, next frame,
position / duration), **Timeline** (`VideoTrimmerTimeline` / `AnimatedGifTrimmerTimeline`: filmstrip thumbnails,
independent start/end handles, playhead; numeric fields are the accessible alternative), Start/End fields with "Set
here", duration, reset, trim mode Lossless / Re-encode, primary Save / Cancel, open folder.

### Tool panel and docked toolbar

`tool-panel` cards (panel bg, radius 4, padding 12) with `section-heading` / `row-label` / `path-text`; `docked-top-toolbar`.
Used by most tool windows. Rebuild: **Card**, **SectionHeading**, **FieldRow**, **PathText** (mono, ellipsis middle, tooltip
full path).

### Floating capsule toolbar

Editor main/bottom bars, recorder bar, pinned-image hover bar, monitor test panel: `floating-panel` with shadow, fade/scale
in, auto-hide. Rebuild: **FloatingToolbar**.

### Empty / loading / error states

Icon + message (+ secondary line), spinner + "Loading...", error line with triangle_alert in error colour. Rebuild:
**EmptyState**, **LoadingState**, **InlineError**.

## 3. Editor components

### Editor pickers

All are a **PickerDropdown** (button showing the current value + chevron → popup list of options; `picker-button` items,
tooltip = name):

| Picker | Options (default) | Preview in button |
|---|---|---|
| `ColorPickerDropdown` | colour + alpha; popup = `ColorPickerPanel` | swatch on checkered; optional "A" for text colour |
| `WidthPickerDropdown` | 2, 4, 6, 8, 10, 12, 14, 16, 18, 20 (4) | dot of that size |
| `BorderStylePickerDropdown` | Solid, Dash, Dot, DashDot, DashDotDot (Solid) | dashed line |
| `CornerRadiusPickerDropdown` | 0, 2, 4, 6, 8, 10, 15, 20, 25, 30 (4) | corner path |
| `ArrowStylePickerDropdown` | Classic, Modern, Double, Basic, Line (Classic) | arrow path |
| `FontFamilyPickerDropdown` | installed fonts (Segoe UI) | name |
| `FontSizePickerDropdown` | 10, 13, 16, 20, 24, 30, 48, 72, 96, 144, 216, 288 (48 for text and speech balloon, 30 for step) | number |
| `TextHorizontalAlignmentPickerDropdown` | Left, Center, Right (Center) | icon + name |
| `CursorTypePickerDropdown` | system cursors (Default) | cursor image |
| `StepTypePickerDropdown` | Numeric, UppercaseLetter, LowercaseLetter, UppercaseRoman, LowercaseRoman (Numeric) | name |
| `NumberPickerDropdown` | 1–10 + "…" (1) | number |
| `ZoomPickerDropdown` | 25 %, 50 %, 75 %, 100 %, 125 %, 150 %, 200 %, 300 %, 400 %, Zoom to Fit | zoom icon + % |

### Colour

- **ColorPickerPanel** (`ColorPickerPanel.axaml`): spectrum/palette/components tabs (Avalonia `ColorView`, default tab 1) +
  "Pick color from screen".
- **ColorPickerDropdown**: swatch button + popup with the panel (`color-picker-popup`).
- **AdvancedColorPicker** (`AdvancedColorPickerControl`): 2D field + 1D slider for modes Hue/Saturation/Brightness/Red/Green/
  Blue (S-COM-06).
- **GradientEditor** (`GradientOptionsPanel` + `gradient-options-flyout`): direction + colour stops (add/remove) — effects and
  editor background.

### Canvas and annotation visuals

| Original | Role in the rebuild |
|---|---|
| `SKCanvasControl` | **CanvasHost**: CanvasKit surface (web/desktop) / react-native-skia (mobile) receiving a `Raster` |
| `SpotlightOverlayControl`, `SpotlightControl` | spotlight dimming outside a shape |
| `SpeechBalloonControl`, `StepControl`, `OutlinedTextControl` | annotation renderers (text with stroke + fill, numbered steps, balloons) — become core renderers (P2-17), not UI controls |
| `EmojiPreviewImage` | lazy emoji tile in the emoji picker |
| `ShaderEasterEggOverlay` | easter egg — **out of scope** (plan D11), not rebuilt |

### Editor panels and dialogs

`AnnotationToolbar`, `EditorBuiltInToolbars`, `EffectBrowserPanel`, `SchemaDrivenEffectDialog` (**SchemaForm** — the same
generator also powers `ImageEffectOptionsPanel` in the effects window), `StartScreenDialogView`, `NewImageDialogView`,
`InsertImageDialogView`, `EmojiPickerDialogView`, `ConfirmationDialogView`, `ToolbarCustomizationDialogView` — see
[`screens/06-image-editor.md`](screens/06-image-editor.md).

## 4. Capture and screen overlays

| Original | Role |
|---|---|
| `RegionSelectionOverlay` | region chrome (selection, handles, info text, crosshair) over the frozen screenshot; only redraws on hover/selection change |
| `MagnifierPixelGrid` | magnifier near the cursor (pixel count, square/circle, centre pixel) |
| `RecordingRegionBorder` | dashed/red border around the recording region (click-through) |
| `RulerOverlayControl` | ruler measurements (S-TOOL-24) |
| Inspect picker overlay | highlight window/control under cursor + instruction pill |
| Mouse highlighter overlay | click circles / ripples / crosshairs |

Rebuild: one **OverlayWindow** per display (pre-created, architect.md) rendering these as layers.

## 5. Data display

| Original | Rebuild |
|---|---|
| `ImageComparisonSlider` (before/after with draggable divider; pointer capture, throttled redraw) | **CompareSlider** |
| `NetworkMonitorChart` (latency line, max label "{n} ms") | **LineChart** |
| `MonitorTestPatternControl` (grayscale, RGB, gradient, pattern, motion) | **TestPattern** |
| Thumbnail grid tile (main window, image history) | **ThumbnailTile** (title top/bottom/none, progress, error, favourite badge, play badge) |
| History list row | **HistoryRow** |
| Key/value info rows (metadata, inspect window, response) | **KeyValueList** (selectable values, URL links, copy all) |
| `CustomUploaderKeyValueEditor` | **KeyValueEditor** (rows Name/Value + remove, add, duplicate-name validation) |
| Destination list editors (FTP accounts etc.) | **ListDetailEditor** (list + detail form + Add/Duplicate/Remove) |

## 6. Dialogs

| Original | Rebuild |
|---|---|
| `MessageBox` (S-COM-01) | **MessageDialog** (icon kind, button sets, default button) |
| `InputBoxWindow` (S-COM-02) | **PromptDialog** |
| `OutputBoxWindow` (S-COM-03) | **TextOutputDialog** |
| `ErrorWindow` (S-COM-04) | **ErrorDialog** (handled vs unhandled modes) |
| `ParserSelectWindow` (S-COM-05 / S-DEST-06) | **ChoiceDialog** |
| `ImageEffectsConfirmationWindow`, `ConfirmationDialogView` | merged into **MessageDialog** |
| File/folder pickers ("Choose …", "Select …", "Save … as") | `FileDialogs` interface in core; titles kept |

## 7. Shell components

| Original | Rebuild |
|---|---|
| Custom title bar (icon, title with progress, theme toggle, topmost toggle, window buttons) | **TitleBar** (per-OS: traffic lights on macOS) |
| `MainMenuBuilder` navigation + compact submenus | **NavRail** built from the job catalog (data) |
| Tools grid flyout (categories, edit mode with visibility switches) | **ToolGrid** |
| Tray menu (`TrayIconService`) | built in main process from the same menu model |
| Toast (`NotificationWindow`) | **Toast** (own window per OS, placement, buttons, hover pause) |
| In-window notification (`app-toast`) | **InlineToast** |
| Quick task menu | **QuickTaskMenu** |
| Actions toolbar | **ActionsToolbar** window |

## 8. Rules for the rebuild

1. One component per pattern above; screens compose them (no per-screen copies).
2. Every menu, list of options and toolbar is data (job catalog, tool catalog, effect schema, setting schema) so web, desktop
   and mobile render the same items.
3. Components follow the JSX rule (no inline conditions; `render*` helpers). Every state and variant has a `ui-dom` component
   test; visual baselines come from the screens that use them (P3-21 harness, per-S-ID baselines). No Storybook in v1.
4. Every component has an owning card (§9); the card's tests cover every state listed here.

## 9. Owning cards

| Component(s) | Builds it | Tests (unit / E2E) |
|---|---|---|
| Primitives of §1 (Button, IconButton, fields, Checkbox/Radio/Switch, Slider, LabeledSwitchRow, menus, Tooltip, ProgressBar, Separator, Capsule, Icon), `SettingsNavigation` | P3-05 | `ui-dom` tests in P3-05; E2E through every screen |
| Design tokens (`@sharex/tokens`) | P3-05 (theme options UI: P7-15) | token snapshot + accent derivation test (P3-05) |
| SchemaForm / settings kit, SettingsSearch | P3-19 | P3-19, E2E P3-32 |
| Dialogs of §6 (MessageDialog, PromptDialog, TextOutputDialog, ErrorDialog, ChoiceDialog) | P3-05 (ChoiceDialog/Prompt wiring for `.sxcu`: P5-16) | P3-05, E2E P3-27, P5-21 |
| TitleBar, NavRail, ToolGrid, ThumbnailTile, InlineToast | P3-07 | E2E P3-31 |
| Toast, QuickTaskMenu | P3-17, P3-18 | E2E P3-30 |
| ActionsToolbar | P7-12 | E2E P3-31 |
| RegionSelectionOverlay, MagnifierPixelGrid, OverlayWindow | P3-11, P3-12 | E2E P3-29 |
| RecordingRegionBorder | P6-04 | E2E P6-14 |
| RulerOverlayControl | P7-05 | E2E P7-24 |
| Inspect picker overlay | P7-10 | E2E P7-24 (manual where CI cannot) |
| Mouse highlighter overlay, `MouseHighlighterSettingsControl`, `MouseHighlighterWindow` | P7-06 | unit P7-06, E2E P7-24 |
| Editor pickers (Arrow, Border, CornerRadius, CursorType, FontFamily, FontSize, Number, StepType, TextHAlign, Width, Zoom, ColorPickerDropdown, ColorPickerPanel), StrengthSlider, LabeledToggleSwitch | P4-02 (emoji/image/cursor pickers: P4-11) | `ui-dom` tests, E2E P4-12 |
| CanvasHost (`SKCanvasControl`), spotlight overlay | P4-01 | E2E P4-12 |
| SchemaDrivenEffectDialog, EffectBrowserPanel | P4-05 | E2E P4-12 |
| ImageEffectOptionsPanel, GradientEditor (`GradientOptionsPanel`) | P4-07 | E2E P4-12 |
| Editor annotation renderers (`SpeechBalloonControl`, `StepControl`, `OutlinedTextControl`, …) | P2-17 (core renderers) | goldens P2-17 |
| AdvancedColorPicker (`AdvancedColorPickerControl`) | P7-04 | E2E P7-24 |
| CompareSlider (`ImageComparisonSlider`) | P7-09 | E2E P7-24 |
| LineChart (`NetworkMonitorChart`), TestPattern (`MonitorTestPatternControl`) | P7-11 | E2E P7-24 |
| Media trimmer timelines (`VideoTrimmerTimeline`, `AnimatedGifTrimmerTimeline`) | P6-11, P6-13 | E2E P6-15 |
| HistoryRow, KeyValueList | P5-18 (KeyValueList also P7-08) | E2E P5-23, P7-24 |
| KeyValueEditor (`CustomUploaderKeyValueEditor`), ListDetailEditor | P5-16, P5-15 | E2E P5-21 |
| Print preview (`PrintPreviewWindow`) | P7-13 | E2E P7-24 |

