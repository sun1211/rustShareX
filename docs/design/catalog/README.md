# UI catalog (generated)

One Markdown outline per UI file of the original (`$ORIG`, upstream HEAD `f9607b8f8f`), so every string, control,
binding, icon and numeric range is searchable without opening the Avalonia sources. The screen documents in
[`../screens/`](../README.md) are written from these outlines.

## What is in a file

- **`<Name>.md` for each `.axaml` file** (121 files: windows, user controls, styles, theme, app): window attributes (size,
  min size, topmost, taskbar, transparency) and an indented control tree. Line format:
  `- Tag #Name · Attribute=value · …`, where `{X}` is a data binding, `icon:name` a Lucide glyph, and `{x:Static …Strings.Key}`
  is replaced by the English string from the neutral `.resx`.
- **`## User-visible strings in code`** appended to each file: every line of the code-behind or view model that carries a
  user-visible string, as `(method) \`source line\``, strings resolved to English.
- **Code-built UI** (no `.axaml`): `TaskSettingsPageBuilder`, `DestinationSettingsPageBuilder`, `DestinationSettingsAccounts`,
  `MainMenuBuilder`, `MainWindowIntegration`, `QuickTaskMenu`, `NotificationWindow`, `PrintPreviewWindow`,
  `MouseHighlighterWindow`, `MouseHighlighterSettingsControl`, `RulerOverlayControl`, `NetworkMonitorChart`,
  `NetworkMonitorContracts`, `EditorView.ImageInsert`, `*ViewModel*` files.

## Known gaps

- The generator does not walk `Resources` sections. The only menu defined there, the image editor canvas context menu
  (`EditorView.axaml` → `EditorContextMenu`), was added by hand at the end of [`EditorView.md`](EditorView.md). A check of
  every `.axaml` (MenuItem count in source vs catalog) found no other gap.
- Style files (`ControlStyles`, `ToolStyles`, `EditorStyles`, `ShareXTheme`) have empty outlines; their content is
  summarised in [`../design-system.md`](../design-system.md).
- Strings built at run time from enums use the enum's localized description; those lists are written out in the screen
  documents where they matter (picker options, combos).

## Coverage check

Run from `docs/` to list any original `.axaml` that no design document mentions (expected output: nothing):

```sh
for f in $(find reseach/shareX_old -name '*.axaml' | sed 's|.*/||;s|\.axaml$||' | sort -u); do
  grep -qw "$f" design/screens/*.md design/components.md design/design-system.md || echo "UNREF $f"
done
```

## Regenerating

Scripts used (kept outside the repo; re-create from this description if needed):
1. Load neutral resources: every `Localization/Strings.resx` and `Properties/Resources.resx` under `$ORIG`.
2. For each `.axaml`: parse XML, drop layout-only noise, print the tree with resolved strings.
3. For each code file listed above and every `*.axaml.cs`: print lines containing string literals or `Strings.Key`
   references, resolved.

Run with the original pinned at `f9607b8f8f`; regenerate only when the pin moves (card P0-01).

## Screen index generator

The screen index table in [`../README.md`](../README.md) is generated from the `## S-…` and `#### S-…` headings of
`screens/*.md`: ID, title, anchor, build cards (kept from the previous table unless overridden), E2E owner (by area,
testing README §8), platforms (architect §4.5) and the screenshot path. Re-create the script from this description if it
is not in the repo; `docs/plan/01-master-parity/tools/gen_trace.py --check` fails when a heading has no row. Script:
`python3 docs/design/tools/gen_screen_index.py`; label check: `python3 docs/design/tools/check_labels.py` (expected output: only
layout noise such as `WidthAndHeight`).
