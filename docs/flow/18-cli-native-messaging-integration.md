# 18 · Command line, native messaging, OS integration

Sources: `$ORIG/ShareX/{ShareXCLIManager,NativeMessageInput,IntegrationHelpers,StartupManager}.cs`,
`Infrastructure/{ApplicationCommandLine,FileTypeRegistration,SingleInstanceCommandRouter}.cs`,
`$ORIG/ShareX.HelpersLib/CLI/*`, `$ORIG/ShareX.HelpersLib/NativeMessagingHost.cs`, `$ORIG/ShareX.NativeMessagingHost/Program.cs`,
`$ORIG/ShareX.Steam/*`.

## Sequence diagram

Rebuild main flow, verified in `packages/core/src/features/{cli,native-messaging,integration}/*`,
`packages/core/src/services/{app-service,native-messaging-service,integration-service}.ts` and
`apps/desktop/src/main/{startup,single-instance,intents,intent-handlers,os-integration,login-item,index}.ts`,
`apps/desktop/src/native-messaging-host/index.ts`.

```mermaid
sequenceDiagram
    participant U as Second launch (shell, extension)
    participant SI as acquireSingleInstance (Electron lock)
    participant R as CommandRouter
    participant M as desktop main (executeLaunch)
    participant X as executeCommands
    participant B as buildIntents
    participant J as JobService / WorkflowService
    participant IH as createIntentHandler
    U->>SI: requestSingleInstanceLock(args in original order)
    alt another instance owns the lock (no -multi)
        SI-->>R: second-instance, readLaunchArguments, receive(launch)
        U->>U: exits
    end
    alt not ready (startup) or paused (settings reload)
        R->>R: queue, dropped with a log line after 5 s
    end
    R->>M: execute(launch), one at a time in arrival order
    M->>M: planSecondLaunch: no args = refresh tray and activate, args = activate only if visible
    M->>X: executeCommands(commands)
    X->>B: buildIntents: parseCommandLine, -task, per token intent or skip
    loop each intent in order, a failure is logged and the rest run
        alt job
            X->>J: execute(job, filePath) with default task settings
        else workflow
            X->>J: findByDescription (exact), then execute with its settings
        else upload-file / upload-url / import-* / native-messaging-input
            X->>IH: extra(intent)
        end
    end
```

```mermaid
sequenceDiagram
    participant BR as Browser extension
    participant H as native-messaging-host (runHost)
    participant APP as running app (-NativeMessagingInput)
    participant NM as handleNativeMessagingInput
    participant UT as UploadTasks
    participant IT as image task pipeline
    BR->>H: framed JSON on stdin (4-byte LE length)
    H->>BR: echo the frame
    H->>H: write temp .json file
    H->>APP: launch -NativeMessagingInput file (single-instance forwarding)
    APP->>NM: intent native-messaging-input
    NM->>NM: read, then always delete the temp file, parseNativeMessage
    NM->>NM: playSound, planNativeMessage
    alt UploadImage with data URL
        NM->>IT: runImageTask(decoded image)
    else UploadImage, ProcessImagesDuringExtensionUpload
        NM->>IT: download bytes, runImageTask
    else UploadImage / UploadVideo / UploadAudio / unknown with URL
        NM->>UT: downloadFile(url)
    else UploadText / unknown with text
        NM->>UT: uploadText(text)
    else ShortenURL
        NM->>UT: shortenUrl(url)
    end
```

```mermaid
sequenceDiagram
    participant S as Integration settings page
    participant IS as IntegrationService
    participant A as per-OS adapter (registry, files, login item)
    participant M as desktop main startup
    S->>IS: list()
    IS->>A: check() per integration (startup policy overrides state)
    IS-->>S: state: enabled / disabled / disabled-by-user / by-policy / unsupported
    S->>IS: set(id, on)
    alt locked by policy or unsupported on this OS
        IS-->>S: not ok with message
    else toggleable
        IS->>A: create() or remove()
        IS-->>S: new status
    end
    M->>IS: registerMissingFileTypes() after the app is ready
    alt portable
        IS->>IS: nothing is registered
    else
        IS->>A: create() for missing .sxcu / .sxie handlers
    end
```

## 1. Command line

Parsing (`CLIManager.cs:63-84`): tokens starting with `-` are commands (case-insensitive, `CLICommand.cs:42`); the
next non-dash token is **always** taken as that command's parameter, even for flags that take none. So
`ShareX -silent C:\a.png` makes `C:\a.png` the parameter of `-silent` and nothing is uploaded; bare values must come
before the flags or after a command that takes a parameter. Other tokens are bare values (paths/URLs).

**Startup-only flags** (read in `Program`/`PersonalPathManager`): `-silent`/`-s`, `-multi`/`-m`, `-portable`/`-p`,
`-sandbox`, `-NoHotkeys`, `-AutoClose`. (`-uninstall` exists only in the Steam build, §6.)

**Runtime execution** (`UseCommandLineArgs`, on first start after the UI is ready, and for every forwarded second
instance):

1. `taskSettings` = the workflow whose description equals `-task <name>` (safe settings), else null (defaults).
   The parameter is a **workflow description**, not a file. The match is **exact and case-sensitive**
   (`command.Parameter == hotkeySetting.TaskSettings.ToString()`, `ShareXCLIManager.cs:88`); the same rule applies
   to `-workflow` (`:182`). `taskSettings` applies only to bare values (uploads), never to `-<Job>` commands.
2. For each token in order:
   - `-CustomUploader <file.sxcu>` → import custom uploader (flow 09 §2). Rebuild: the parameter must end in `.sxcu`
     (else skipped); the custom uploader service asks add / make active (`apps/desktop/src/main/intent-handlers.ts`).
   - `-ImageEffect <file.sxie>` → import image effect (flow 14 §4). Rebuild: the parameter must end in `.sxie`; the user
     confirms, the preset is appended, then an offer to enable `AddImageEffects` follows when it is off.
   - `-<JobName> [file]` (any `HotkeyType` name, e.g. `-RectangleRegion`, `-ImageEditor "a.png"`, `-OCR "a.png"`) →
     parameter must be an existing file (else ignored with a log line) → `ExecuteJob(job, filePath)` with **default**
     task settings. Rebuild: a job without a parameter simply runs; the job name is matched case-insensitively against
     the catalog (`buildIntents`, `packages/core/src/features/cli/intents.ts`).
   - `-workflow <name>` → run the workflow whose description equals the name (job must not be None). Rebuild: an
     unknown description is logged and nothing runs; a `None` job is a no-op in `JobService.execute`
     (`apps/desktop/src/main/intents.ts`, `packages/core/src/services/job-service.ts`).
   - `-NativeMessagingInput <file.json>` → §2 (the parameter must end in `.json`).
   - Other commands → ignored.
   - Bare value: valid URL → download + upload with `taskSettings`; else → upload file/folder with `taskSettings`.
     Rebuild: a URL is any `scheme://` text; an unknown `-task` name falls back to the defaults.

Rebuild: startup flags are read by `readLaunchArguments` (`apps/desktop/src/main/startup.ts`), which drops Chromium
`--switches`. A second instance forwards its arguments through Electron's single-instance lock; `createCommandRouter`
(`packages/core/src/services/app-service.ts`) queues launches until the app is ready or a settings reload ends and drops
them after 5 s (FS-18-09); a launch without arguments re-shows the tray icon and activates the window, one with
arguments activates the window only if it is visible (`planSecondLaunch`). macOS "open file" events also go to the router.
Execution is `executeCommands`, one intent at a time; a failing intent is logged and the rest still run.

Deviation: the rebuild also ships a separate `sharex` command line (`apps/cli`, see `docs/cli/README.md`) with its own
commands (`upload`, `shorten`, `hash`, ...). It does not read the `-flag` syntax above; that syntax belongs to the desktop app.

## 2. Native messaging (browser extension)

1. Browser starts `ShareX_NativeMessagingHost.exe` with the extension origin; the host reads one length-prefixed JSON
   message from stdin, echoes it back, writes it to a temp `.json` file, and launches `ShareX.exe -NativeMessagingInput
   "<temp file>"` (single-instance forwarding delivers it to the running app).
2. App (`HandleNativeMessagingInput`): read and **delete** the temp file; action-completed sound; by `Action`:

| Action | Behaviour |
|---|---|
| `UploadImage` | URL is a data URL → decode image → image task; else if `ProcessImagesDuringExtensionUpload` → download the image → image task; else download + upload the file |
| `UploadVideo`, `UploadAudio` | download + upload the URL |
| `UploadText` | upload the text |
| `ShortenURL` | shorten the URL |
| default (unknown) | URL → download + upload; else text → upload text |

   Rebuild: `handleNativeMessagingInput` (`packages/core/src/services/native-messaging-service.ts`) returns `unreadable` for a
   missing or malformed file and `ignored` for a message without the field its action needs; a download that fails in the
   image path ends the message; unknown actions behave like `None` (URL first, else text). The host refuses empty frames
   and frames above 64 MiB (`features/native-messaging/host.ts`).

3. Registration (settings toggles): Chrome host key `HKCU\SOFTWARE\Google\Chrome\NativeMessagingHosts\com.getsharex.sharex`
   → `host-manifest-chrome.json`; Firefox `HKCU\SOFTWARE\Mozilla\NativeMessagingHosts\ShareX` →
   `host-manifest-firefox.json` (manifests shipped next to the executable).
   Deviation: the rebuild writes the manifests itself (Windows: `<data folder>/NativeMessaging/host-manifest-*.json` plus the
   registry keys; macOS: `~/Library/Application Support/{Google/Chrome,Mozilla}/NativeMessagingHosts/`; Linux:
   `~/.config/google-chrome/NativeMessagingHosts/` and `~/.mozilla/native-messaging-hosts/`), with only the owner's
   extension ids allowed. Reason: cross-platform (`apps/desktop/src/main/os-integration.ts`).

## 3. Explorer shell integration (settings toggles, Windows)

| Integration | Registry / file | Command |
|---|---|---|
| "Upload with ShareX" on files | `HKCU\Software\Classes\*\shell\ShareX` | `ShareX.exe "%1"` |
| "Upload with ShareX" on folders | `HKCU\Software\Classes\Directory\shell\ShareX` | `ShareX.exe "%1"` |
| "Edit with ShareX" on images | `HKCU\Software\Classes\SystemFileAssociations\image\shell\ShareXImageEditor` | `ShareX.exe -ImageEditor "%1"` |
| Send To menu | shortcut `ShareX` in the user's SendTo folder | `ShareX.exe <files>` |

Each has check / create / remove; settings show the current state.

Rebuild: the four Windows entries are implemented as in the table (`reg.exe` without a shell, `windowsKeys`; the SendTo
shortcut only when Electron can write shortcuts). Status: not implemented yet on macOS and Linux — `INTEGRATIONS`
(`packages/core/src/features/integration/model.ts`) lists the shell upload/edit and Send To entries for Windows only, so
those platforms show them as unsupported (owner card P7-16; FS-18-05 asks for a per-OS equivalent).

## 4. Startup with the OS (`StartupManager`)

States: Disabled, DisabledByUser, Enabled, DisabledByPolicy, EnabledByPolicy. Desktop build: a shortcut / Run entry
with `-silent`, honouring "StartupApproved" (disabled in Task Manager → DisabledByUser). Store build: the Windows
StartupTask API (launch kind detected as silent run).
Rebuild: `createLoginItemAdapter` over Electron's login item (Windows Run entry with `-silent` and StartupApproved; macOS 13+
SMAppService, "requires approval" = DisabledByUser; Linux `~/.config/autostart/sharex.desktop`); a machine policy gives
`EnabledByPolicy` / `DisabledByPolicy` (`apps/desktop/src/main/login-item.ts`, `integration-service.ts`). There is no Store
build `StartupTask` path.

## 5. File associations (`FileTypeRegistration`, `IntegrationHelpers`)

`.sxcu` (`ShareX.sxcu`, icon, open command → import custom uploader) and `.sxie` (`ShareX.sxie` → import image
effect) registered per user; missing registrations re-created at startup (`RegisterMissingExtensions`), **except in
portable mode** (`FileTypeRegistration.cs:33-36`); settings toggles to add/remove. Rebuild: Windows registry classes and
Linux `.desktop` + MIME files; macOS has no handler adapter yet (Status: not implemented yet, no card identified)
(`IntegrationService.registerMissingFileTypes`, after the app is ready).

## 6. Uninstall cleanup

- **Normal (Inno Setup) build:** the uninstaller removes the registry entries itself: keys created with
  `uninsdeletekey` (`.sxcu`/`.sxie` classes, the image-editor verb, Chrome/Firefox native messaging hosts) and the
  `PrintScreenKeyForSnippingEnabled` value (`uninsdeletevalue`) (`ShareX-setup.iss:105-112`). There is no app flag.
- **Steam build only** (`#if STEAM`): the Steam launcher runs `ShareX.exe -uninstall`, which calls
  `IntegrationHelpers.Uninstall()` (`IntegrationHelpers.cs:409-419`): shell context menus (upload, edit),
  `.sxcu`/`.sxie` associations, Chrome/Firefox hosts, Send To shortcut, startup entry. Out of scope (D11).
- **Rebuild (P7-20):** cleanup is installer-driven per OS (NSIS `un.` section on Windows, a `postrm` script for
  deb, removal of the `.desktop`/MIME entries for AppImage integrations; macOS has nothing to remove outside the app
  bundle except the login item and Services, removed by the app's "disable" toggles). No `-uninstall` flag.

## 7. Steam

`ShareX.Steam` launcher (net48) starts ShareX from Steam; "Show in app" option (a `Steam` file next to the exe)
controls whether Steam shows ShareX as running. Out of scope by decision D11.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-18-01 | Token parsing: commands, parameters, bare values, mixed order; `-task` applies to bare uploads only. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-02 | `-<Job>` with missing file ignored; `-ImageEditor file` opens editor; `-workflow` by description. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-03 | `-CustomUploader`/`-ImageEffect` import paths. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-04 | Native messaging each action incl. data-URL image and the download fallback; temp file deleted. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-05 | Shell integration create/check/remove round-trip per OS equivalent (rebuild). | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-06 | Uninstall removes every integration (installer-driven, per OS). | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-07 | `-task` and `-workflow` match the description exactly (case-sensitive); a different case does not match. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-08 | A flag followed by a bare path swallows the path (`-silent C:\a.png` uploads nothing). | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-09 | Arguments forwarded during a settings reload run once ready (≤ 5 s) or are logged and dropped. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-10 | File associations are not re-registered at startup in portable mode. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-11 | Run at startup: each state (Disabled, DisabledByUser, Enabled, DisabledByPolicy, EnabledByPolicy) shown and toggled. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
| FS-18-12 | Native messaging host registration toggles for Chrome and Firefox. | P1-21, P7-16, P7-17, P7-18 | P7-25 |
