# 17 · History

Sources: `$ORIG/ShareX.HistoryLib/**`, `$ORIG/ShareX/TaskManager.cs` (append), `$ORIG/ShareX/TaskHelpers.cs`
(`OpenHistory`, `OpenImageHistory`), `$ORIG/ShareX/SettingManager.cs` (history connect/migrate/export).

## Sequence diagram

Rebuild main flow, verified in `packages/core/src/services/{task-completion,history-service,history-actions-service,history-migration}.ts`,
`packages/node/src/sqlite-history-store.ts`, `apps/desktop/src/main/{history,history-host}.ts`, `packages/ui-dom/src/history/*`.

```mermaid
sequenceDiagram
    participant TS as TaskService
    participant TC as registerTaskCompletion
    participant HS as HistoryService
    participant ST as SqliteHistoryStore (History.db)
    participant EB as HistoryEvents (changed)
    participant W as History window (ui-dom)
    participant HA as HistoryActionsService
    TS->>TC: onCompleted(info)
    TC->>TC: decideCompletion(): hasResult, HistorySaveTasks, HistoryCheckURL
    alt saveHistory
        TC->>HS: record(info, completion, now)
        HS->>HS: itemFor(): WindowTitle/ProcessName tags, Type Image/Text/File
        HS->>ST: add(item)
        HS-->>EB: emit changed (withChangeEvents)
    else no result, history disabled, or no URL with HistoryCheckURL
        TC->>TC: no row written
    end
    EB-->>W: changed
    W->>HS: query(filter) (filterHistory: favorites short-circuit, max count last)
    HS->>ST: query
    ST-->>W: rows
    W->>HA: menu(ids) / perform(action, ids)
    alt toggle-favorite
        HA->>HS: toggleFavorite(record) per row
    else tag, edit, rename, delete
        W->>W: prompt or confirm, then HistoryService call
        W->>HS: setTag / update / renameFile / delete / deleteWithFiles
    else open, copy, upload, edit, pin
        HA->>HA: rows served as completed tasks to TaskActionsService
    end
```

```mermaid
sequenceDiagram
    participant D as desktop main (openDesktopHistory)
    participant ST as SqliteHistoryStore
    participant M as migrateLegacyHistory
    participant W as History window
    participant HS as HistoryService
    participant H as HistoryHost
    D->>D: no personal folder (sandbox) -> undefined, no history
    D->>ST: openSqliteHistoryStore(History.db)
    D-)M: start in background (databaseExisted flag)
    alt database was new
        M->>ST: importLegacy(History.json, else History.xml)
    end
    M->>M: move old file to Backup folder
    W->>HS: importFolder(folder, onlyImages, skipDuplicates)
    HS->>HS: walk tree, planFolderImport (skip known paths)
    HS->>ST: add(item) per new file
    W->>H: startDrag(window, paths) (existing files only)
    W->>H: picture(path, w, h) (cached PNG for the grid)
```

## 1. Storage

- SQLite `History.db`, table `History(Id INTEGER PK AUTOINCREMENT, FileName, FilePath, DateTime TEXT, Type, Host, URL,
  ThumbnailURL, DeletionURL, ShortenedURL, Tags TEXT(JSON))`. Favorites and custom tags are stored in `Tags`
  (`Favorite`, `Tag`, `WindowTitle`, `ProcessName`).
- Append happens in the task-completion hook after each completed task (flow 07 §3): only when the task has a result, `HistorySaveTasks` is on and, with `HistoryCheckURL`, a URL exists (`decideCompletion`, `packages/core/src/features/pipeline/completion.ts`); the item type is `Image`/`Text`/`File` and `WindowTitle`/`ProcessName` are stored as tags. The desktop open windows refresh on a `changed` event. Sandbox mode (no personal folder) disables history (`apps/desktop/src/main/history.ts`).
- Legacy `History.json` migrated once (flow 02 §8); `History.xml` (older) readable by the XML manager; a mock manager
  exists for tests. Rebuild: `migrateLegacyHistory` imports `History.json`, else `History.xml`, only when `History.db` did not exist, and moves the old file into the `Backup` folder; an unreadable file stays in place. The unit tests use an in-memory `HistoryStore` fake instead of a mock manager.

## 2. History window (`OpenHistory`)

- List with columns (date, file name, type, host, URL…), search text (file name / URL, optionally in tags), filters:
  date range, type, host, favorites, max item count; advanced filter panel; reset filters; remember search text and
  window state (`HistorySettings`); splitter position.
- Preview panel for images.
- Actions per item: open URL / short URL / thumbnail URL / deletion URL / file / folder; copy URL / short URL /
  thumbnail URL / deletion URL / file / image / text / file path / file name (with/without extension) / folder / HTML /
  forum / Markdown formats; upload file again; edit image; trim video; trim animated GIF; pin to screen; analyze
  image; show image(s) in the viewer; rename file (prompt); edit item; edit tag; toggle favorite; delete history items
  and/or files (confirm with counts).
- **Statistics:** total count, counts and % by type, yearly usage, file extensions, hosts.
- **Import folder:** pick a folder (all files recursively, optionally only images), skip paths already in history,
  add items ordered by last-write time (type from extension) — lets users index an existing screenshots folder.
- Double-click → default open. **Drag out:** selected items can be dragged from the list (and from the image
  history grid, §3) to other apps as files (`HistoryWindow.axaml.cs:508-540`).
- **Keyboard** (list focus, `HistoryWindow.axaml.cs:1048-1076`):

| Keys | Action |
|---|---|
| Enter | default open (`TryOpen`) |
| Ctrl+Enter | open file |
| Shift+Enter | open folder |
| Ctrl+C | copy URL |
| Shift+C | copy file |
| Alt+C | copy image |
| Ctrl+Shift+C | copy file path |
| Delete | delete history item(s) |
| Shift+Delete | delete file(s) and history item(s) |
| Ctrl+U | upload file |
| Ctrl+E | edit image |
| Ctrl+P | pin to screen |
| F5 (window) | refresh |
| Esc (window) | close the open modal, else close the window |

Status: not implemented yet for the window part of Esc. Modals close on Esc (`packages/ui-dom/src/primitives/dialog.tsx`), but the history windows have no handler that closes the window (`packages/ui-dom/src/history/use-history-actions.tsx` handles every other row of this table through `historyShortcutAction`). Image history also moves the single selection with Left/Right.

- **Filter semantics** (`HistoryFilter.cs:55-97`):
  - *Favorites* short-circuits: when on, only favorites are returned and every other filter is ignored.
  - *Type*: case-insensitive equality; *Host*: case-insensitive "contains".
  - *File name*: `*` and `?` wildcards, case-insensitive; with `SearchInTags` it also matches any tag value.
  - *URL*: case-insensitive "contains"; *Date*: inclusive day range.
  - *Max item count* (> 0) is applied last.

## 3. Image history window (`OpenImageHistory`)

Thumbnail grid (header position, size), max item count with **auto load more** on scroll (a grid that does not fill its viewport loads the next batch at once; `ui-dom/src/history/image-history-window.tsx`), filter missing files,
images only, search, favorites, same action set as §2 (open file asks to confirm for large selections), statistics,
import folder, settings (`ImageHistorySettings`).

## 4. Services injected by the app (`HistoryWindowServices`)

Upload file, edit image, trim video, trim animated GIF, pin to screen, analyze image, show image, show images (list +
index) — so the history library has no direct dependency on the app. Rebuild: `HistoryActionsService` (`packages/core/src/services/history-actions-service.ts`) serves history rows as completed tasks to `TaskActionsService`; actions whose host hook is missing are listed disabled (`PENDING_ACTIONS`, "not-available-yet"). Tag, edit, rename and delete prompt in the window, not in core. Drag-out and thumbnails go through `HistoryHost` (`startDrag` only drags files that exist).

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-17-01 | Append with tags; `HistoryCheckURL` gating; sandbox → no DB. | P1-27, P5-18 | P5-23 |
| FS-17-02 | Filters (each), search in tags, max count, favorites toggle persisted. | P1-27, P5-18 | P5-23 |
| FS-17-03 | Delete items vs files; rename file updates the item. | P1-27, P5-18 | P5-23 |
| FS-17-04 | Statistics output on a fixture DB. | P1-27, P5-18 | P5-23 |
| FS-17-05 | Import folder (images only, skip existing, ordering). | P1-27, P5-18 | P5-23 |
| FS-17-06 | Image history auto-load and missing-file filter. | P1-27, P5-18 | P5-23 |
| FS-17-07 | Every keyboard shortcut of the table in §2 (E2E). | P1-27, P5-18 | P5-23 |
| FS-17-08 | Favorites filter overrides all other filters; wildcard `*`/`?` file-name search; search in tag values. | P1-27, P5-18 | P5-23 |
| FS-17-09 | Drag items out of the list and the grid produces a file drop. | P1-27, P5-18 | P5-23 |
| FS-17-10 | Every context-menu action of S-HIST-01 on a fixture DB (E2E). | P1-27, P5-18 | P5-23 |
