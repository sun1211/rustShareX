# 08 · History and image history

Behaviour: [`../../flow/17-history.md`](../../flow/17-history.md). Entry format as in [`01-app-shell.md`](01-app-shell.md).
Both windows share the **history item menu**, the **in-window modal overlay** (stats, import, settings, edit item,
prompt) and search with autocomplete. Source root: `$ORIG/ShareX.HistoryLib/`.

---

## S-HIST-01 · History

- **Original:** `HistoryWindow.axaml(.cs)` · catalog [`HistoryWindow`](../catalog/HistoryWindow.md)
- **Opens from:** main nav "History…", tray, `OpenHistory` job.
- **Window:** title "ShareX - History ({0:N0} items)", 1300 × 700, min 850 × 560, centred; remembers size/position when the history setting is on.

```
┌ ShareX - History (1,234 items) ─────────────────────────────────────────────────────────────────────────┐
│ [🔍 Search file names and tags        ]  [⚲ Advanced] [★ Favorites] [▥ Stats] [📁 Import] [⚙ Settings]   │
├─────────────────────────────────────────────────────────────────┬─┬───────────────────────────────────────┤
│    Date                 File name             URL               │ │ Advanced filters              [↺]     │
│ 🖼 2026-10-01 10:31     shot_001.png          https://…         │ │ [File name    ] [URL         ]        │
│ 📄 2026-10-01 10:12     notes.txt             https://…         │ │ ☐ Type [All types ▾]                  │
│ 🔗 …                                                            │ │ ☐ Host [All hosts ▾]                  │
│ (loading: ⟳ Loading…  ·  empty: 🕘 No history items /           │ │ ☐ Date range [from] [to]              │
│  No items match the current filters)                            │ │ ───────────────────────────           │
│                                                                 │ │ preview image / 📄 No image preview / │
│                                                                 │ │ 🖱 Select an item to preview           │
└─────────────────────────────────────────────────────────────────┴─┴───────────────────────────────────────┘
```

| Control | Description |
|---|---|
| Search | auto-complete box "Search file names and tags" (suggestions from names/tags); filters live |
| Toolbar | Advanced (toggles the advanced filter panel, active state), Favorites (toggle: only favourites), Stats, Import, Settings |
| List | multi-select virtualised list; columns icon (by data type), Date, File name, URL; double-click / Enter opens URL |
| Advanced filters (right panel, grid splitter) | "Advanced filters" + Reset filters; text filters "File name", "URL"; ☐ Type + combo "All types"; ☐ Host + combo "All hosts"; ☐ Date range + from/to date pickers |
| Preview (right panel) | image preview of the selection, "No image preview", or "Select an item to preview" |

**History item menu** (right-click; entries hidden when not applicable):
- **Open ▸** URL (Enter), Shortened URL, Thumbnail URL, Deletion URL, ─, File (Ctrl+Enter), Folder (Shift+Enter)
- **Copy ▸** URL (Ctrl+C), Shortened URL, Thumbnail URL, Deletion URL, ─, File (Shift+C), Image (Alt+C), Text, ─, HTML link, HTML image, HTML linked image, ─, Forum (BBCode) link, Forum (BBCode) image, Forum (BBCode) linked image, ─, Markdown link / image / linked image, ─, File path (Ctrl+Shift+C), File name, File name with extension, Folder
- ─, Favorite / Unfavorite, Edit tag…, Edit item…, Rename file…, Delete from history… (Delete), Delete file and history item… (Shift+Delete)
- ─, Show image preview, Upload file (Ctrl+U), Edit image… (Ctrl+E), Trim video… (videos only), Trim animated GIF… (GIFs only), Pin to screen (Ctrl+P), Analyze image…

**Modal overlays** (scrim + card):
- *History statistics* — read-only text ("Calculating statistics..." first: counts by type/host/extension, sizes), [Close].
- *Import folder* — "Folder path" + Browse… ("Select folder to import"); ☐ Only import image files; ☑ Skip duplicate files;
  status ("The selected folder does not exist.", "Importing files...", "Successfully imported {0:N0} files."); [Import]
  (enabled with a path) [Cancel].
- *History settings* — toggles "Remember search text", "Remember window size and position"; [Done].
- *Edit history item* — File name, File path, Date (read-only), Type, Host, URL, Thumbnail URL, Deletion URL, Shortened URL,
  Tags (multi-line, "One key=value pair per line"); [Save] [Cancel].
- *Prompt* — title, message, optional text box, confirm button: "Edit tag" ("Enter a tag for this history item.", Save),
  "Rename file" ("Enter a new file name.", Rename), "Delete history items?" / "Delete files?" ("Do you really want to delete
  {this item | this file | these {n} items | these {n} files}? This action cannot be undone.", Delete), [Cancel].

- **Rebuild notes:** history store and filters are core (P1-27, P5-18); the item menu is shared with the main window task
  menu where actions overlap (one action table). Trim/analyze entries depend on tools availability per platform.
- **Links:** F-HIST-01..12 · P5-18 · flow 17.

## S-HIST-02 · Image history

- **Original:** `ImageHistoryWindow.axaml(.cs)` · catalog [`ImageHistoryWindow`](../catalog/ImageHistoryWindow.md)
- **Opens from:** main nav "Image history…", tray, `OpenImageHistory` job.
- **Window:** title "ShareX - Image History ({0:N0} items)", 1100 × 720, min 720 × 500.

| Control | Description |
|---|---|
| Toolbar | search (same), Favorites, Stats, Import, Settings (no advanced filter) |
| Thumbnail grid | virtualised rows of thumbnails; tile = optional header (file name, top/bottom/none), thumbnail (video: play badge; missing: placeholder icon; "Loading..."), ★ badge when favourite; single select; batches load near the end |
| Empty / loading | images icon + "No image history items" / "No items match the current filter"; spinner "Loading..." |
| Item menu | "Open image" (Enter; opens image viewer) + the same menu as S-HIST-01 (Copy group order differs; "Forum link/image/linked image" labels; "Toggle favorite"); no "Show image preview" |
| Open missing/other file | prompt "Open file?" — "Would you like to open this file? {0}", Open |

**Image history settings overlay:** Thumbnail width 32–800 (step 10); Thumbnail height 32–800; Thumbnail header (None / Top /
Bottom); Items per batch 0–100000 (step 50); toggles: Load the next batch near the end, Hide missing files, Show image and
video files only, Remember search text, Remember window size and position; [Done]. Stats, import (☑ Only import image files
by default), edit item and prompt overlays as S-HIST-01.

- **Links:** F-HIST-* · P5-18 · flow 17.
