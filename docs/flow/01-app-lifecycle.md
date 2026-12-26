# 01 · App lifecycle

Sources: `$ORIG/ShareX/Program.cs`, `Infrastructure/{ApplicationLifecycle,ApplicationCommandLine,PersonalPathManager,SingleInstanceCommandRouter,ApplicationSettingsRuntime,StartupOptions,AppPaths}.cs`,
`SystemOptions.cs`, `Forms/MainForm.cs`, `CleanupManager.cs`.

Rebuild implementation (verified): `apps/desktop/src/main/{index,startup,single-instance,create-services,main-window,session-end,runtime-settings-host,update-host,updater}.ts`,
`packages/core/src/services/{app-service,update-service}.ts`, `packages/core/src/features/settings/{personal-folder,policies,runtime-apply,cleanup}.ts`.

## Sequence diagram

Startup (desktop main process, `apps/desktop/src/main/index.ts` `start()`):

```mermaid
sequenceDiagram
    autonumber
    participant OS as Operating system
    participant Main as Desktop main index.ts
    participant SI as single-instance.ts
    participant Router as CommandRouter
    participant CS as createServices
    participant Settings as SettingsService
    participant Hot as HotkeyService
    participant Upd as UpdateService
    OS->>Main: launch with args
    Main->>Main: readLaunchArguments to StartupOptions
    Main->>SI: acquireSingleInstance
    alt lock owned by another instance and no -multi
        SI-->>OS: args forwarded, this process quits
    end
    Main->>CS: createServices
    CS->>CS: readPolicies then resolvePersonalFolder
    CS->>Settings: loadApplicationConfig, then loadBackground
    Main->>Main: cleanup in background
    Main->>Main: create lifecycle, imaging, tray
    Main->>Settings: waitHotkeys
    Main->>Hot: update registers hotkeys
    Main->>Main: watchFolders.update
    opt permissions onboarding needed
        Main->>Main: open onboarding window and wait
    end
    Main->>Main: shouldShowMainWindow
    alt not silent or no tray
        Main->>Main: openMainWindow
    end
    opt ShowStartScreen
        Main->>Main: open start screen
    end
    Main->>Router: markReady
    Main->>Upd: configure
    Main->>Main: executeCommands of own args
```

Second launch, exit and update:

```mermaid
sequenceDiagram
    autonumber
    participant Second as Second instance
    participant Router as CommandRouter
    participant Main as executeLaunch
    participant Jobs as JobService
    participant LC as AppLifecycle
    participant Rec as RecordingService
    participant Set as SettingsService
    Second->>Router: receive args via second-instance
    alt not ready or paused
        Router->>Router: queue, drop after 5 s
    else ready
        Router->>Main: execute args
    end
    Main->>Main: planSecondLaunch
    opt no args or main window visible
        Main->>Main: showMainWindow
    end
    Main->>Jobs: executeCommands
    Note over LC: Exit from tray, ExitShareX job or window-all-closed
    LC->>Rec: isActive
    alt recording active
        LC->>LC: confirm abort, abort on Yes, do not exit
    else idle
        LC->>LC: stopAllTasks and closeWindows
        LC->>Set: saveAll awaited
        LC->>LC: quit then before-quit disposes watch folders and history
    end
```

Update check (`UpdateService`):

```mermaid
sequenceDiagram
    autonumber
    participant Svc as UpdateService
    participant Port as UpdatePort electron-updater
    participant Host as UpdateHost window
    participant User
    Svc->>Svc: configure, enabled = not policy and AutoCheckUpdate
    loop at once then every hour
        Svc->>Svc: skip when declined this session or window open
        Svc->>Port: check channel
    end
    alt update available
        Svc->>Host: ask
        Host->>User: update question
        alt No
            Svc->>Svc: sessionEnabled false
        else Yes and portable build
            Svc->>Svc: open release page
        else Yes on installer build
            Svc->>Port: download with progress and signature check
            alt verification failed
                Svc->>Host: message and nothing runs
            else verified
                Svc->>Port: install quit and install silently
            end
        end
    end
```

## 1. Startup sequence (`Program.Main` → `Run` → `StartApplicationAsync`)

> **Rebuild order (deviation):** the Electron main (`apps/desktop/src/main/index.ts`) acquires the single-instance lock **first**
> (module load, step 7 below), then `createServices` runs steps 4-5 and the settings load (step 8.5), and only then the UI steps of §1.9.
> Reason: `app.requestSingleInstanceLock` must run before `app.whenReady`, and a forwarded instance must not touch any file.

1. `ApplicationDiagnostics.Initialize()` (log facade), start a startup stopwatch.
   *Rebuild:* the log is created in `createServices` (`create-services.ts` §2: monthly `Logs/ShareX-Log-yyyy-MM.txt`, none under `DisableLogging` or sandbox); no stopwatch.
2. Parse the command line (`ApplicationCommandLine.Initialize`): sets `StartupOptions.AutoClose` if `-AutoClose`.
   *Rebuild:* `readLaunchArguments` / `readStartupOptions` (`startup.ts`); Chromium `--switches` are dropped and `--e2e` enables test hooks.
3. **Steam build only** (`#if STEAM`, `Program.cs:52-57`): `-uninstall` present → run `IntegrationHelpers.Uninstall()`
   and exit immediately. It is passed only by the Steam launcher (`ShareX.Steam/Launcher.cs`); the normal build has no
   `-uninstall` flag, and its Inno Setup uninstaller deletes the registry entries itself (`uninsdeletekey`, flow 18 §6).
   The Steam build is out of scope (D11).
4. Read **system policies** (`SystemOptions.UpdateSystemOptions`, §3).
5. Resolve the **personal folder** (`PersonalPathManager.Initialize`, §2).
6. `StartupOptions.IsAdmin` = running elevated. `StartupOptions.MultiInstance` = `-multi` / `-m`.
7. **Single instance** (`SingleInstanceManager` with a mutex + named pipe): if another instance exists and
   `-multi` is not set, forward `args` to it through the pipe and exit. Otherwise continue as the first instance and
   subscribe `ArgumentsReceived` → `SingleInstanceCommandRouter` (§4).
   *Rebuild:* `acquireSingleInstance` (`single-instance.ts`) uses Electron's lock and the `second-instance` event; the arguments travel in
   `additionalData` to keep their order. macOS Finder "Open With" files go through the same router (`listenOpenFile`).
8. `Run(args)`:
   1. `StartupOptions.SilentRun` = `-silent`/`-s` **or** launched by the OS startup task (Store build).
   2. `StartupOptions.IgnoreHotkeyWarning` = `-NoHotkeys` (suppresses the failed-hotkeys message box only).
   3. Create application folders inside the personal folder: `Backup/`, `ImageEffects/`, screenshots parent folder.
      *Rebuild:* only the personal folder itself is created at start (`createServices`: `fs.mkdir(personalFolder)`); the other folders are not created eagerly.
   4. `FileTypeRegistration.RegisterMissingExtensions()` (Windows file associations, flow 18 §5).
      *Rebuild:* runs later, after the command router is ready (`integration.registerMissingFileTypes()`, not for portable builds).
   5. Start the UI framework; then `SettingManager.LoadInitialSettings()` (flow 02 §1: ApplicationConfig synchronously,
      UploadersConfig and HotkeysConfig on a background thread with wait handles).
   6. Create the update manager; apply the configured language (`LanguageHelper.ChangeLanguage`).
      *Rebuild:* `createUpdateService` is created with the host wiring and started by `updateService.configure()` after the router is ready (step 9 below).
   7. `CleanupManager.CleanupAsync()` (flow 02 §7).
      *Rebuild:* `cleanup(...)` (`features/settings/cleanup.ts`) is started right after `createServices` in the background (`void`), never blocks or fails the start; skipped in sandbox mode.
9. `StartApplicationAsync` (on the UI thread):
   1. Initialize the image editor integration.
   2. If `ShowStartScreen` → show the start screen and wait until it closes.
      **Deviation:** the start screen (S-SHELL-05) opens *after* the main window decision and does not block the start (no wait); E2E runs skip it unless a test asks.
   3. Create the hidden **hotkey host** window (`MainForm`, owns the tray icon service and the Win32 hotkey host).
      **Deviation:** no hidden host window; global hotkeys go through the `GlobalHotkeys` port (`createElectronGlobalHotkeys`, Electron `globalShortcut`) and the tray is `createAppTray`.
   4. `ApplicationSettingsRuntime.InitializeAsync` → `ReloadCoreAsync` (§5): recent tasks, taskbar progress flag,
      apply runtime settings, **register hotkeys** (waits for HotkeysConfig), start **watch folders**, refresh menus.
      *Rebuild:* `installRuntimeSettings` subscribes to changes; at boot the tray is refreshed, `settings.waitHotkeys()` is awaited, then `hotkeys.update(!noHotkeys)` and `pipeline.watchFolders.update()` run (watch folders re-run on workflow and application changes). There is no single boot "apply all" call: each subsystem reads its settings directly.
   4a. **Rebuild addition (S-NEW-01):** when the OS permissions checklist is needed (`permissionService.shouldShowOnboarding()`), the onboarding window opens and the start waits for it to close (not in E2E).
   5. Decide whether to show the main window: shown unless (`-silent` or setting `SilentRun`) **and** `ShowTray`
      (with no tray icon the window is always shown, so the app is never invisible).
      *Verified:* `shouldShowMainWindow` (`services/app-service.ts`); `ShowTray` is additionally false when the OS has no tray host.
   6. Initialize the main window integration with the tray icon service; mark the command router ready.
      *Rebuild:* `attachMainWindow` (`main-window.ts`) when the window is created; `router.markReady()` runs after the window and start screen steps.
   7. Mouse highlighter `ActivateOnStartup` (if `MouseHighlighterOptions.AutoActivate`).
      *Rebuild:* `mouseHighlighter.activateOnStartup()` and `actionsToolbar.openAtStartup()` run while the services are wired, i.e. **before** the main window is shown (step 8).
   8. Show/activate the main window if decided.
   9. Execute the **initial command-line actions** (`ExecuteInitialAsync`, flow 18 §1).
      *Rebuild:* `executeCommands(launch.commands, …)` after `router.markReady()`, `updateService.configure()` and `registerMissingFileTypes()`.
   10. If `ActionsToolbarRunAtStartup` → open the actions toolbar. *(See step 7: opened earlier in the rebuild.)*

## 2. Personal folder resolution (`PersonalPathManager.Initialize`)

Order (first match wins):

| # | Condition | Personal folder | `Portable` |
|---|---|---|---|
| 1 | `-sandbox` | none: nothing is read or written (all config paths are `null`, history disabled) | — |
| 2 | `-portable` / `-p` | `<exe dir>/ShareX` | true |
| 3 | A file named `Portable` next to the executable | `<exe dir>/ShareX` | true |
| 4 | System policy `PersonalPath` (§3) | that path | false |
| 5 | `PersonalPath.cfg` (next to the exe, else in the default personal folder) contains a path | that path (relative paths resolved against the exe dir) | false |
| 6 | default | `Documents/ShareX` | false |

- Migration: an older `PersonalPath.cfg` under `%LocalAppData%/ShareX/` is moved to the default personal folder.
- Folder variables are expanded (`FileHelpers.ExpandFolderVariables`, e.g. `%MyDocuments%`, special folders).
- If the folder cannot be created, a message shows the path and the detection method, and the default is used.
- Settings UI can change `PersonalPath.cfg` (`WriteConfig`; a no-op when unchanged; access-denied message).

## 3. System policies (`SystemOptions`)

Read from `HKLM\SOFTWARE\ShareX` then `HKCU\SOFTWARE\ShareX`:

| Value | Effect |
|---|---|
| `DisableUpdateCheck` (bool) | Auto update forced off |
| `DisableUpload` (bool) | Upload removed from default and workflow after-capture tasks at load; every upload refused with "your system admin disabled the upload feature"; upload menus disabled |
| `DisableLogging` (bool) | No log file (`LogsFilePath` = null) |
| `PersonalPath` (string) | Personal folder override (§2 step 4) |

**Deviation X5:** read the same four keys from a per-OS policy source.

## 4. Second instance → running instance (`SingleInstanceCommandRouter`, `ApplicationCommandLine.ExecuteReceivedAsync`)

1. Arguments arrive on the pipe; dispatch waits until the app is **ready** (`MarkReady`), at most 5 s; while settings
   reload, routing is **paused** (`Pause/Resume`) and resumes afterwards.
2. On the UI thread:
   - No arguments (user launched the app again): if `ShowTray`, hide and re-show the tray icon (brings it back if the
     taskbar lost it); activate the main window.
   - With arguments: if the main window is visible, activate it; parse and execute the commands (flow 18 §1).

*Rebuild:* `createCommandRouter` (`services/app-service.ts`, ≤ 5 s ready timeout, drop with a warning, serialized execution) and `executeLaunch`
(`index.ts`) using `planSecondLaunch`. `BackupService` import and reset call `router.pause()/resume()` (`launches: router` in `index.ts`).
**Status: not implemented yet:** the tray refresh of `planSecondLaunch.refreshTray` is computed but `executeLaunch` ignores it (comment "tray refresh arrives with P3-06").

## 5. Applying runtime settings (`ApplicationSettingsRuntime.ApplyCore`)

Pushed into helper globals after load and after every settings-window save: proxy, URL-encode-ignore-emoji, clipboard
copy fill background, alternative clipboard copy/get, rotate by EXIF orientation, browser path, recent colors, dev
mode, special folder `ShareXImageEffects`; recent-task max count; hotkey repeat limit (`HotkeyRepeatLimit`); tray
icon; update manager (`AllowAutoUpdate = !DisableUpdateCheck && AutoCheckUpdate`, `UpdateChannel`); window title;
tray visibility (`ShowTray`); menus refreshed. `ReloadAsync` additionally re-registers hotkeys and watch folders.

*Rebuild:* `createRuntimeSettingsApplier` (`features/settings/runtime-apply.ts`) diffs the ApplicationConfig keys per subsystem and runs only the
changed appliers in the fixed order recent-tasks → hotkeys → tray → updates → menus (`runtime-settings-host.ts`); a HotkeysConfig change runs hotkeys + menus.
Proxy, clipboard, EXIF, browser path, URL encoding, recent colors, dev mode and taskbar progress are read live by their users, so they have no applier.
`AllowAutoUpdate` is evaluated in `updateService.configure()`. The window title is not an applier: `attachMainWindow` sets it from task progress.

## 6. Shutdown

| Trigger | Behaviour |
|---|---|
| Tray/menu **Exit**, `ExitShareX` job (`ApplicationLifecycle.ForceClose`) | If a screen recording is active: ask "cannot be closed while recording — abort?"; Yes aborts the recording, and the app does **not** exit in that call. Otherwise `Exit()`. *Verified:* `AppLifecycle.requestExit` (`services/app-service.ts`); on Windows/Linux `window-all-closed` also calls it. **Deviation:** while a task is queued, runs or waits for the user (and nothing records), the app first asks "Tasks are still running or changes are unsaved…" (architect §9.12); only Yes exits. `-AutoClose` and session end do not ask |
| `Exit()` | Close the hotkey host (once) → `OnHotkeyHostClosed`: stop mouse highlighter, close main window, **stop all tasks**, shut down UI. *Rebuild:* `exit()` runs once: `tasks.stopAll()`, `closeWindows` (imaging process, native helper, tray, every window), then `closeSequence`, then `app.quit()`. The mouse highlighter is not stopped explicitly |
| After the UI loop ends: `CloseSequence` (once) | Dispose watch folders, close history DB, **save all settings synchronously**. *Rebuild:* `closeSequence` runs once, each part isolated; its watch-folder and history parts are no-ops in the lifecycle (`index.ts`), they are disposed in the `before-quit` handler once `lifecycle.closed`, i.e. **after** `settings.saveAll()` (awaited) instead of before |
| `-AutoClose` and the task queue becomes idle | `Exit()` (flow 07 §3). *Verified:* `tasks.events` `queueIdle` → `shouldAutoClose` → `lifecycle.exit()` |
| Windows session end (`WM_QUERYENDSESSION` with `ENDSESSION_CLOSEAPP`) | Register for restart with `-silent` (Restart Manager); on `WM_ENDSESSION` run `CloseSequence`. **Deviation:** `watchSessionEnd` (`session-end.ts`) holds the OS signal (`preventDefault`) and runs `lifecycle.exit()` (power monitor `shutdown`, window `session-end`); **Status: not implemented yet:** the `-silent` restart registration |
| Restart (`Restart(asAdmin)`), e.g. tray "Restart as administrator" | Exit, then relaunch the executable (as admin with `-silent` when requested). *Rebuild:* `app.relaunch({ args: restartArguments(argv) })` (adds a single `-silent`) then `requestExit()`; **Status: not implemented yet:** "as administrator" (comment in `index.ts`: Windows-only extra with the native helper) |

## 7. Main window close

Closing the main window hides it to the tray (when `ShowTray`); the first time, a tray balloon explains this
(`FirstTimeMinimizeToTray`). Position/size are remembered when `RememberMainFormPosition/Size`.

*Verified:* `attachMainWindow` + `planMainWindowClose` (`main-window.ts`). **Deviation (S-NEW-05):** without a tray host (Linux without StatusNotifier) the close button minimizes instead
of hiding and shows a no-tray hint; on macOS the Dock icon is hidden while the window sits in the tray.

## 8. Update check (`GitHubUpdateManager`, `UpdateMessageWindow`, `DownloaderWindow`)

Sources: `$ORIG/ShareX.HelpersLib/UpdateChecker/{GitHubUpdateManager,GitHubUpdateChecker,UpdateChecker,AppVeyorUpdateChecker}.cs`,
`Presentation/UpdateChecker/{UpdateMessageWindow,DownloaderWindow}.axaml.cs`, `Helpers/AuthenticodeSignatureVerifier.cs`,
`ShareX/TaskHelpers.cs:2596-2626`, `ShareX.Setup/InnoSetup/ShareX-setup.iss`.

1. **Enabled when** `AllowAutoUpdate = !DisableUpdateCheck (policy, §3) && AutoCheckUpdate` (§5). Changing either
   reconfigures the timer (`ConfigureAutoUpdate`); disabling disposes it.
   *Verified:* `UpdateService.configure()` (`services/update-service.ts`); an unchanged state keeps the running timer.
   **Deviation (X12):** `createElectronUpdater` checks only when `SHAREX_UPDATE_REPOSITORY` (owner/name) is set; unset or the upstream `ShareX/ShareX` yields a "No update feed is configured" failure, so a build never updates from the original project's releases.
2. **Timer:** first check immediately (`TimeSpan.Zero`), then every **1 hour** while enabled.
3. **Each tick** checks only when `AutoUpdateEnabled` (session flag, initially true) **and** no update message window
   is open. The checker asks GitHub releases of `ShareX/ShareX`; `UpdateChannel` Release / PreRelease (pre-releases
   included) / Dev. (*Rebuild:* the feed repository above; Dev = electron-updater channel `dev`, PreRelease/Dev set `allowPrerelease`.) Status: `UpdateAvailable` when latest > current and a download URL exists, else `UpToDate` or
   `UpdateCheckFailed`.
4. **Update message window** (S-COM-08) when an update is available. Answering **No** sets `AutoUpdateEnabled = false`
   for the rest of the session (no more nagging until restart). The first check of the session is flagged
   (`firstUpdateCheck`) for the window text.
5. **Yes on an installer build:** the downloader window (S-COM-09) downloads the setup file with progress, then
   **verifies its Authenticode signature** (`VerifyInstallerSignature = true`, `AuthenticodeSignatureVerifier.IsTrusted`).
   An untrusted file is rejected with an error and never run. A trusted installer starts after 1 s in the background
   with `/UPDATE` plus `/SILENT` (default `InstallType.Silent`) or `/VERYSILENT`, and ShareX exits.
   **Deviation:** electron-updater (`updater.ts`) verifies the published SHA-512 and the publisher/code signature during `downloadUpdate`; a failure shows "could not be verified and was discarded".
   Install is `quitAndInstall(true, true)` immediately, with no 1 s delay and no `/UPDATE` switch.
6. **Installer `/UPDATE` switch:** the Inno setup skips the task page (every task has `Check: not IsUpdating`), so
   shortcuts, context menu, startup and browser-host choices are kept; `/NORUN` suppresses the post-install launch.
7. **Portable build:** "Yes" opens the release download URL in the browser instead of downloading (`IsPortable`).
8. **Manual check:** About window (S-SHELL-06) and tray/menu "Check for updates" run the same checker and show the
   message window, or "ShareX is up to date".
9. **Debug menu** (`TaskHelpers.DownloadDevBuild`, `DownloadAppVeyorBuild`): checks `ShareX/DevBuilds` releases or the
   AppVeyor `develop` branch with `IsDev = true` and shows the same message window.
10. **FFmpeg:** the original has `FFmpegUpdateChecker`/`FFmpegDownloader` classes but nothing calls them; a missing
    FFmpeg is only reported (flow 11 §2). The rebuild's download is new (X10).

**Rebuild mapping (P7-19):** electron-updater; the same 1 h timer, decline-for-session and policy rules; signature
verification of the downloaded artifact before install (Windows publisher via `publisherName`, macOS code signature,
Linux AppImage signature where available); quit-and-install silently; portable/AppImage-without-updater and store
builds open the release page.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-01-01 | Personal folder resolution for each row of §2 (incl. relative `PersonalPath.cfg`, unreachable folder fallback). | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-02 | Sandbox: no files created; history disabled; tasks still work in memory. | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-03 | Policies: `DisableUpload` strips upload tasks and blocks upload entry points; `DisableUpdateCheck` disables updates. | P7-19 | P7-25 |
| FS-01-04 | Second launch with no args brings the window to front; with `-RectangleRegion` runs the job in the first instance; args received during startup are executed once ready (and dropped after 5 s timeout). | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-05 | Exit while recording asks to abort and does not exit. | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-06 | `-silent` with `ShowTray=false` still shows the main window. | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-07 | Settings saved on exit (sync) even when async saves are pending. | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-08 | OS session end runs the close sequence (settings saved) and registers a `-silent` relaunch where the OS allows. | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-09 | Restart and Restart as administrator (Windows) relaunch with `-silent`. | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-10 | Runtime settings (proxy, clipboard options, EXIF rotate, browser path, tray, updates) applied at boot and after a settings save. | P7-19 | P7-25 |
| FS-01-11 | Start screen shown on first run; "don't show again" persists `ShowStartScreen=false`. | P1-22, P1-23, P3-03 | P3-27 |
| FS-01-12 | Update check: first check at start, then hourly (fake clock); answering No stops further checks for the session; `DisableUpdateCheck` policy or `AutoCheckUpdate=false` → no check. | P7-19 | P7-25 |
| FS-01-13 | Update download: tampered or unsigned artifact rejected and never run; signed artifact installs silently; portable build opens the release page. | P7-19 | P7-25 |
