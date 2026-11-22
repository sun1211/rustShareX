# 13 · Watch folders

Sources: `$ORIG/ShareX/{WatchFolder,WatchFolderManager,WatchFolderSettings}.cs`,
`Infrastructure/ApplicationSettingsRuntime.cs`, task settings "Watch folders" page.

## Sequence diagram

Verified against `packages/core/src/services/watch-folder-service.ts`, `features/watch-folders/watch.ts`, `apps/desktop/src/main/{index,pipeline}.ts`.

```mermaid
sequenceDiagram
    participant Main as desktop main (index.ts)
    participant WFS as WatchFolderService
    participant FW as FileWatcher
    participant Rdy as watch.ts (filter, duplicates, waitUntilReady)
    participant UT as UploadTasks
    participant FS as FileSystem
    Main->>WFS: update() on startup, workflows changed, application settings changed
    WFS->>WFS: stop old watchers, generation++
    loop default settings and each workflow
        opt watchFolderEnabled and folder exists
            WFS->>FW: watch(expanded folderPath, recursive)
        end
    end
    FW-->>WFS: events
    WFS->>Rdy: matchesWatchFilter and isDuplicate (1 s window)
    WFS->>Rdy: waitUntilReady (1 s, then 250 ms, 4 stable reads, 5 s timeout)
    alt not ready or generation changed
        WFS-->>WFS: give up, no upload
    else ready
        opt moveFilesToScreenshotsFolder
            WFS->>UT: screenshotsFolderFor and targetPath
            WFS->>FS: mkdir, rename (copy and rm across volumes)
        end
        WFS->>UT: uploadFile(path, effective settings)
    end
```

## 1. Configuration

Per task settings (default and each workflow): `WatchFolderEnabled` + `WatchFolderList` of
`{ FolderPath (variables expanded), Filter (e.g. *.png, empty = all), IncludeSubdirectories, MoveFilesToScreenshotsFolder }`.

## 2. Registration (`WatchFolderManager.UpdateWatchFolders`, on startup and every settings reload)

1. Dispose existing watchers.
2. For each watch folder of the **default task settings** and of **every workflow**: create a `WatchFolder` bound to
   that task settings object; enable it when that settings object has `WatchFolderEnabled`.
3. Add/remove/enable/disable from the settings page updates the list and watcher state immediately.
   Rebuild: `WatchFolderService.update()` is called on startup, on workflow `changed` and on application settings `changed`
   (`apps/desktop/src/main/index.ts`); a folder that is empty or does not exist is not watched; `update()` is generation-guarded so a newer call
   cancels pending readiness checks.

## 3. Detecting a new file (`WatchFolder.fileWatcher_Created`)

1. Only **Created** events (renames/changes ignored), filtered by `Filter` and subdirectory option.
2. Duplicate suppression: the same path within 1 s is ignored (timer restarts on duplicates).
3. Wait for the file to be ready: first after 1 s, then every 250 ms up to 5 s: the file must be unlocked and its
   size non-zero and unchanged 4 times in a row.
4. Trigger on the original synchronization context. Deviation: no UI thread in Node; the async handler in `watch-folder-service.ts` runs directly.
   A file that never settles within the timeout is dropped (no upload); a failed move/upload is logged and does not affect later files.

## 4. Handling (`AddWatchFolder` trigger)

1. `settings = GetSafeTaskSettings(owner)` (flow 03 §2). Rebuild: `resolveEffectiveTaskSettings(owner, defaultTaskSettings)` (`features/workflows/resolve.ts`).
2. `MoveFilesToScreenshotsFolder` → move into the screenshots folder (file-exists rule; folder created). Rebuild: `UploadTasks.screenshotsFolderFor` + `targetPath`; if the file-exists rule says skip, the file stays and nothing uploads;
   rename, with copy + remove when it fails (cross-volume).
3. `UploadManager.UploadFile(path, settings)` (flow 08 §1).

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-13-01 | Created file uploaded with the owning workflow's settings; filter and subdirectories respected. | P5-19 | P5-23 |
| FS-13-02 | Large file being written: upload only after it is stable; locked file waits; 5 s timeout behaviour. | P5-19 | P5-23 |
| FS-13-03 | Duplicate events within 1 s produce one upload. | P5-19 | P5-23 |
| FS-13-04 | Move to screenshots folder with name collision. | P5-19 | P5-23 |
| FS-13-05 | Enabling/disabling and editing take effect without restart. | P5-19 | P5-23 |
| FS-13-06 | Timing with a fake clock: only Created events; duplicate within 1 s ignored; first readiness check at 1 s, then every 250 ms up to 5 s, upload after 4 stable reads. | P5-19 | P5-23 |
| FS-13-07 | Watch folder editor overlay (S-SET-02b) add/edit/remove (E2E). | P5-19 | P5-23 |
