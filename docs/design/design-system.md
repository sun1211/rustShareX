# Design system of the original (reference for `@sharex/tokens`)

Recorded from `$ORIG/ShareX.Avalonia/Theming/{ShareXTheme.axaml,ControlStyles.axaml,ToolStyles.axaml,ThemeManager.cs,ApplicationThemeOptions.cs,LucideIcons.cs}`
and `$ORIG/ShareX.ImageEditor/Presentation/Theming/{EditorStyles.axaml,EditorIcons.cs}`. The rebuild starts from these
values (package `@sharex/tokens`, built by plan card **P3-05**; the theme options UI is P7-15) so the first version looks familiar; visual design can be refined later.
Values below are exact unless marked "usage".

## 1. Themes

| Item | Value |
|---|---|
| Variants | `ShareXDark` (inherits Dark), `ShareXLight` (inherits Light) |
| Default theme | Dark (`ApplicationThemeOptions.DefaultTheme = "Dark"`) |
| Follow system theme | `UseSystemTheme` (default off) → system light/dark maps to ShareXLight/ShareXDark |
| Accent | user colour `AccentColorHex`, default **#09AAFF**; `UseSystemAccentColor` (default off) takes the OS accent |
| Theme toggle | main window title bar (S-SHELL-01) and Application settings → Theme (S-SET-01) |

**Accent derivation** (`ThemeManager.ApplyAccentColor`, must be reproduced exactly):
- `Accent.Start` = chosen colour; `Accent.End` = Start with each RGB channel × 0.90 (darken 10 %, rounded).
- `Brush.Accent` = linear gradient Start → End, top-left (0,0) to bottom-right (1,1).
- `Accent.Foreground` = `#4E4E4E` (dark) if its minimum WCAG contrast against Start/End is ≥ 1.75 × that of `#D8DADB`
  (light); otherwise `#D8DADB`. Contrast uses WCAG relative luminance (sRGB linearisation threshold 0.03928).
- The theme files ship a static default accent of #3E83F2 → #3975D5, replaced at startup by the configured accent.

## 2. Colour tokens

| Token | Dark | Light | Use |
|---|---|---|---|
| `color.accent.start` / `.end` | #3E83F2 / #3975D5 (overridden by accent) | same | active buttons, selected items, sliders, checked boxes, menu hover |
| `color.accent.foreground` | #D8DADB (computed) | computed | text on accent |
| `color.text` | #D8DADB | #4E4E4E | primary text |
| `color.text.secondary` | #D8DADB | #4E4E4E | labels, hints (same value; hints use opacity/size) |
| `color.status.success` | #79B58A | #4F8A63 | success text/icons |
| `color.status.error` | #D07C7C | #B85F66 | error text/icons |
| `color.bg.main` | #272727 | #F5F5F7 | window background |
| `color.bg.panel` | #242424 | #FDFDFD | side panels, cards (`tool-panel`) |
| `color.bg.popup` | #2E2E2E | #FDFDFD | popups, toasts, colour popup |
| `color.bg.menu` | #2B2B2B | #F2F2F2 | menus and flyouts |
| `color.bg.toolbar` | #222222 | #FDFDFD | toolbars |
| `color.border` | #1F1F1F | #E5E5E8 | window/panel borders |
| `color.control.bg` | #2E2E2E | #F5F5F7 | buttons, inputs |
| `color.control.bg.hover` | #3A3A3A | #EBEBEF | hover |
| `color.control.bg.disabled` | #383838 | #AEAEB2 | disabled inputs, picker-button hover, spinner buttons |
| `color.control.border` | #1F1F1F | #DBDBDF | input borders |
| `color.separator` | #333333 | #E3E3E3 | separators |
| `color.taskmode.cancel.bg` / `.border` | #DC2626 / #EF4444 | same | editor Cancel (task mode); border colour = hover |
| `color.taskmode.continue.bg` / `.border` | #10B981 / #13DD9A | same | editor Continue (task mode); border colour = hover |
| `color.taskmode.fg` | #FFFFFF | same | text on task-mode buttons |
| `color.overlay.soft` | #30000000 (19 % black) | same | overlay scrim (`overlay-scrim`) |
| `color.overlay.modal` | #80000000 (50 % black) | same | modal scrim (`modal-scrim`) |
| `color.messagebox.error` / `.warning` | #EF4444 / #F59E0B | same | message box icons (S-COM-01) |
| Checkered (large) | 30 px tile, 15 px squares #272727 / #2E2E2E | #FFFFFF / #EBEBEB | transparency backdrop (`Brush.Checkered`) |
| Checkered (small) | 8 px tile, 4 px squares #272727 / #2E2E2E | #FFFFFF / #EBEBEB | colour swatches (`checkered-surface`) |

## 3. Typography

| Token | Value |
|---|---|
| `font.family.default` | Segoe UI, fallback Inter (bundled) |
| `font.family.mono` | Cascadia Mono, Consolas, Courier New, monospace |
| `font.family.icon` | Lucide (bundled `lucide.ttf`) |
| `font.size.default` | 13 |
| `font.weight.default` | **SemiBold** for all `TextBlock` and check box / toggle labels; Normal for icons, inputs, menu items |
| Sizes in use (usage) | 10, 11 (tool-grid edit), 12, 13 (body), 14, 15 (`section-heading`), 16 (tool-grid category), 17, 18 (toolbar icons, category header), 19, 20 (editor sidebar title) |

Rebuild: Segoe UI exists only on Windows → use the OS UI font (`system-ui`: Segoe UI / SF Pro / Cantarell-Ubuntu) with
Inter bundled as fallback; keep 13 px base.

## 4. Icons

- **Lucide** icon font, 2013 named glyphs (`LucideIcons.cs`, generated from `lucide-codepoints.json` by
  `Generate-LucideIcons.ps1`). The rebuild uses the `lucide` package (SVG/React) with the same names (snake_case →
  kebab-case), so every `icon:` in the catalog maps 1:1.
- **Editor icon aliases** (`EditorIcons.cs`, 61 names): ToolSelect mouse_pointer_2, ToolRectangle square, ToolEllipse circle,
  ToolLine minus, ToolArrow arrow_right, ToolFreehand pencil, ToolHighlight highlighter, ToolText type, ToolSpeechBalloon
  message_square, ToolStep hash, ToolCursor mouse_pointer, ToolBlur droplet, ToolPixelate grid_2x2, ToolMagnify search,
  ToolSpotlight lightbulb, ToolSmartEraser eraser, ToolCrop crop, ToolCutOut scissors, ToolImage image, ToolEmoji smile;
  ActionUndo undo_2, ActionRedo redo_2, ActionDelete trash_2, ActionClearAll brush_cleaning, ActionCopy clipboard,
  ActionPaste clipboard_paste, ActionDuplicate copy_plus, ActionBringToFront bring_to_front, ActionBringForward move_up,
  ActionSendBackward move_down, ActionSendToBack send_to_back, ActionSave save, ActionSaveAs save_all, ActionPrint printer,
  ActionDownload download, ActionPinToScreen pin, ActionUpload cloud_upload, ActionCancel x, ActionContinue play, ActionReset
  refresh_cw, ActionRotateLeft rotate_ccw_square, ActionRotateRight rotate_cw_square, ActionToggleToolbars chevrons_up_down,
  Achievement trophy, FormatBold bold, FormatItalic italic, MenuTheme moon_star, ToggleSpeechBalloonTail
  message_square_check, PanelBackground wallpaper, PanelEffects sparkles, LayerFlatten layers_2, ChevronDown chevron_down,
  Zoom zoom_in, ScreenColorPicker pipette, FileMenu file, FileNew file_plus, FileOpen folder_open, FileSave save, FileSaveAs
  save_all, FileExit log_out.
- **Cursors:** `Crosshair.cur`, `openhand.cur`, `closedhand.cur` (region capture / pan); system cursor images for the
  editor Cursor tool.
- App icon, tray icon (normal / white / progress ring), job icons per `HotkeyType` (from the job catalog, P1-03).

## 5. Shape, spacing, elevation, motion

| Token | Value |
|---|---|
| `radius.sm` | 4 — buttons, inputs, combo items, menu items, capsule, tool panel (most used) |
| `radius.md` | 5 — tool-grid buttons; 6 — context menus, gradient flyout |
| `radius.lg` | 8 — toasts, colour popup, tool-grid flyout, cards (usage) |
| Control height | 40 (Button, TextBox, ComboBox, NumericUpDown, AutoCompleteBox min height); toolbar button 40 × 40; ratio button 32; tool-grid button 34; compact menu item 28; tool-grid edit button 22 |
| Control padding | Button 10,6 · TextBox/ComboBox 8,6 · NumericUpDown 8,0 · ComboBoxItem 10,8 · MenuItem 12,8 · compact menu item 7,2 · effect item 10,8 · toast 14,10 · tool panel 12 · capsule 6,3 |
| Spacing scale (usage) | 2, 4, 6, 8 (most common), 10, 12, 16; page padding 16–18; dialog margin 28,24,28,32 |
| Elevation | popup-border `0 4 16 #40000000`; popup-surface `0 14 28 -14 #66000000`; toast `0 14 28 -16 #70000000`; floating panel `0 22 40 -22 #66000000` |
| Disabled | content opacity 0.35 |
| Motion | opacity / box-shadow / transform transitions 160–220 ms (popup and floating panels fade + scale in; editor sidebar width 0 → 282 in 220 ms; toolbars fade when hidden; overlay scrim fades) |
| Editor sidebar width | 282 |

## 6. Control states (all themes)

- **Button:** control bg, 1 px border, hover → hover bg; `.active` → accent gradient + accent foreground (no hover change);
  disabled → opacity 0.35.
- **picker-button:** transparent; hover/pressed → disabled-bg; `.active` → accent.
- **transparent-button:** never shows a background.
- **TextBox / ComboBox / NumericUpDown / AutoCompleteBox:** control bg, hover bg on pointer-over, normal bg on focus; disabled
  → disabled bg + secondary text; NumericUpDown spinner 18 px wide on disabled bg.
- **ComboBoxItem:** hover → hover bg; selected → accent + accent foreground.
- **CheckBox:** box control bg, hover bg, checked → accent; label SemiBold 13.
- **ToggleSwitch:** on-track = accent.
- **Slider:** track and thumb accent.
- **ContextMenu / MenuFlyout:** menu bg, 1 px border, radius 6, item hover → accent; `compact-menu-item` hover → hover bg
  (with `accent-menu-icon` icons in accent); `bold-when-checked` bolds checked items.

## 7. Style class index (selector → meaning)

| Class | Meaning |
|---|---|
| `active` | selected/pressed state for buttons (nav item, toolbar tool, segmented option) |
| `toolbar-button` | 40 × 40 icon button, icon 18 |
| `picker-button` | flat button inside dropdown pickers |
| `transparent-button` | chrome-less button |
| `ratio-button` | editor ratio chips |
| `task-mode-button` + `danger` / `success` | editor Cancel / Continue |
| `effect-item` | effect browser tile |
| `effect-search` | 40-high search box in effect browser |
| `category-header`, `category-tip`, `category-tip-icon` | effect browser group header + hint bubble |
| `popup-border`, `popup-surface` (`zoom-upward`), `color-picker-popup`, `color-preview-frame`, `checkered-surface` | popup containers and colour swatches |
| `app-toast` | in-window notification (editor, background remover) |
| `floating-panel` | floating toolbars (editor capsules, recorder bar) |
| `capsule` | accent pill (labels, zoom %) |
| `side-panel-toggle-row`, `side-panel-toggle-proxy` | whole-row toggle with switch (`LabeledToggleSwitch`) |
| `compact-menu-item`, `compact-menu-separator`, `accent-menu-icon`, `bold-when-checked` | main navigation submenus |
| `tool-grid-flyout`, `tool-grid-category-header`, `tool-grid-category-separator`, `tool-grid-button`, `tool-grid-edit-button`, `tool-grid-visibility-button`, `tool-grid-visibility-switch`, `tool-grid-submenu-host` | Tools grid flyout (S-SHELL-03) |
| `gradient-options-flyout` | gradient editor flyout |
| `tool-panel` | card container in tool windows (panel bg, radius 4, padding 12) |
| `docked-top-toolbar` | toolbar docked under the title bar (bottom corners rounded) |
| `section-heading` (15), `row-label`, `path-text` | tool window typography |
| `dropdown-chevron` | chevron glyph in pickers |
| `editor-sidebar` (`left` / `right`, `open`) | editor side panels (282 wide when open) |
| `editor-toolbar-host` (`top` / `bottom`, `hidden`) | editor capsules fade when hidden (Ctrl+H) |
| `overlay-scrim` / `modal-scrim` | soft / modal backdrops |

## 8. Rebuild mapping

- Tokens become CSS custom properties in `@sharex/tokens` (`--sx-color-bg-main`, …) with `[data-theme="dark|light"]` sets
  and a computed accent set; React Native gets the same values as a JS object.
- Style classes become component variants in `@sharex/ui-dom` (e.g. `<Button variant="toolbar" active>`), not global CSS
  selectors; the class index above is the checklist.
- Windows-only resources (Segoe UI, `.cur` files) get per-OS equivalents.
