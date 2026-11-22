# 02 · Settings lifecycle

Sources: `$ORIG/ShareX/SettingManager.cs`, `$ORIG/ShareX.HelpersLib/Settings/{SettingsBase,DPAPIEncrypted*,JsonEncryptAttribute,SafeStringEnumConverter,WritablePropertiesOnlyResolver,KnownTypesSerializationBinder}.cs`,
`$ORIG/ShareX/CleanupManager.cs`, `$ORIG/ShareX.HelpersLib/Helpers/FileHelpers.cs` (`BackupFileWeekly`).

Rebuild implementation (verified): `packages/core/src/services/{settings-service,backup-service}.ts`, `packages/core/src/features/settings/{backup-policy,migrations,archive,cleanup,secrets}.ts`,
`apps/desktop/src/main/{create-services,history,index}.ts`.

## Sequence diagram

Load at startup and save (`SettingsService`):

```mermaid
sequenceDiagram
    autonumber
    participant Main as Desktop main
    participant SS as SettingsService
    participant FS as FileSystem
    participant Sec as SecureStore
    participant Mig as migrations.ts
    Main->>SS: loadApplicationConfig awaited
    loop candidates file, file.temp, Backup/file, newest weekly
        SS->>FS: exists and readText
        alt empty or not parseable
            SS->>SS: emit loadFallback and try next
        end
    end
    Note over SS: nothing usable gives defaults
    SS->>Sec: readSecrets scope app
    SS->>Mig: migrateApplicationConfig
    SS-->>Main: loaded event with isFirstTimeRun and isUpgrade
    Main->>SS: loadBackground uploaders and hotkeys
    Main->>SS: waitHotkeys before hotkeys register
    Note over Main,SS: later an edit calls updateX then saveSoon debounce 500 ms
    SS->>Sec: writeSecrets split from the JSON
    SS->>FS: write file.temp then JSON.parse verify
    SS->>FS: copy old file to Backup then rename temp over file
    SS->>FS: copy to weekly backup if this week has none
    alt write failed
        SS-->>Main: saveFailed with antivirus hint, toast 5 s
    end
```

Exit, queue idle, backup import and reset:

```mermaid
sequenceDiagram
    autonumber
    participant LC as AppLifecycle
    participant TC as task-completion
    participant SS as SettingsService
    participant BS as BackupService
    participant R as CommandRouter
    participant FS as FileSystem
    LC->>SS: saveAll on exit awaited
    TC->>SS: onQueueIdle
    opt SaveSettingsAfterTaskCompleted
        SS->>SS: saveAll
    end
    BS->>R: pause
    alt import
        BS->>FS: read archive, copy current files to Backup before-import
        BS->>FS: write the three configs, secrets back to SecureStore
        opt restoreHistory
            BS->>FS: replace History.db
        end
        BS-->>BS: restartRequired true
    else reset
        BS->>SS: reset deletes files and loads defaults
    end
    BS->>R: resume
```

## 1. Files and load order

| File | Default folder | Override | Loaded |
|---|---|---|---|
| `ApplicationConfig.json` | personal folder | — | synchronously at startup |
| `UploadersConfig.json` | personal folder | `CustomUploadersConfigPath` (folder, variables expanded) | background thread; consumers call `WaitUploadersConfig()` |
| `UploadersConfig-<machine>.json` | same | when `UseMachineSpecificUploadersConfig` | same (§3) |
| `HotkeysConfig.json` | personal folder | `CustomHotkeysConfigPath` | background thread; `WaitHotkeysConfig()` |
| `History.db` | personal folder | — | connected after ApplicationConfig load |

In sandbox mode every path is `null`: loads return defaults and saves are no-ops.

*Verified:* `pathFor` / `folderFor` / `loadFile` / `doSave` (`settings-service.ts`); sandbox gives `personalFolder === undefined`.
`History.db` is opened by `openDesktopHistory` (`apps/desktop/src/main/history.ts`, none in sandbox) rather than in the settings load.
**Status: not implemented yet (variable expansion):** `createSettingsService` is created with `expand: (path) => path` in `create-services.ts`, so `CustomUploadersConfigPath` / `CustomHotkeysConfigPath` are only normalized, not expanded (`%MyDocuments%` etc.; only `PersonalPath.cfg` expands variables).

## 2. Load with fallbacks (`SettingsBase<T>.Load`)

1. Candidates in order: `<file>`, `<file>.temp`, `Backup/<file>`, the **newest weekly backup** `Backup/<name>-*`.
2. For each candidate: must exist and be non-empty; deserialize with Newtonsoft (`StringEnumConverter`, local time,
   `ObjectCreationHandling.Replace`, DPAPI-aware resolver); "Error converting value" errors are ignored per property
   (bad values fall back to defaults); a `null` result counts as failure → next candidate.
   *Verified:* `loadCandidates` (`backup-policy.ts`) and `loadFile`; a rejected candidate emits `loadFallback` and logs a warning without file content.
3. Nothing loads → `new T()` (defaults). *Rebuild:* HotkeysConfig defaults are the per-OS default workflows (`createDefaultHotkeysConfig(platform)`, flow 03).
4. Set `FilePath`, `BackupFolder`, `IsFirstTimeRun` (no `ApplicationVersion`), `IsUpgrade` (stored version < current).
   `ApplicationVersion` (`SettingsBase.cs:50`) is written in all three files and drives every migration in §4. The
   rebuild writes the ShareX version it is parity-tested with (21.x) and keeps its own version in `RebuildVersion`
   (decision D17), so the original never re-runs a migration on a file the rebuild wrote.
5. Secrets: fields marked `[JsonEncrypt]` are DPAPI-protected strings **only in UploadersConfig**
   (`SettingManager.cs:183` sets `SupportDPAPIEncryption = true` for UploadersConfig alone; 48 `[JsonEncrypt]` fields
   in its type tree, see the settings reference "Secret" column). The `[JsonEncrypt]` fields elsewhere,
   `AIOptions.OpenAIAPIKey`/`GeminiAPIKey`/`OpenRouterAPIKey` (inside every TaskSettings, so in
   `ApplicationConfig.json` and in every workflow of `HotkeysConfig.json`), and the unmarked `ProxyInfo.Password`
   are written **in plain text**. Other secret-like values are never encrypted: `OAuth2Info.Client_Secret`,
   `OAuthInfo.ConsumerSecret`, `ImageShackOptions.Auth_token`, `ZeroWidthShortenerToken`, and tokens inside
   `.sxcu` headers/arguments. **Deviation X4:** every value in the reference's "Secret (rebuild)" column moves to the
   OS secret store; plaintext originals are imported directly, DPAPI ones are decrypted on Windows (P5-22) or
   re-entered elsewhere.
   *Verified:* `splitSecrets` / `joinSecrets` and `readSecrets` / `writeSecrets` use `SecureStore` for all three kinds (scopes `app`, `uploaders`, `workflow.<index>`),
   plus custom uploader credentials (`extractSecrets`); a file that still holds plain custom-uploader credentials is re-saved once on load.

## 3. Machine-specific uploaders config (`GetUploadersConfigFileName`)

When `UseMachineSpecificUploadersConfig`: file name `UploadersConfig-<sanitized lower-case machine name>.json`; if it
does not exist but `UploadersConfig.json` does, copy it first (no overwrite).

## 4. Post-load tasks (backward compatibility)

*Rebuild:* the steps are pure functions in `features/settings/migrations.ts`, run inside `loadApplicationConfig` / `loadHotkeys` (`migrateApplicationConfig`, `migrateHotkeysConfig`, `clampHotkeyRepeatLimit`).
**Differences:** `ThemeOptions` has no migration step (the model default `createApplicationThemeOptions()` fills it); the custom uploader `CheckBackwardCompatibility()` runs when a `.sxcu`
is imported (`features/custom-uploader/import.ts`), **not** on load of `UploadersConfig.json`; history migration is `migrateLegacyHistory` in `openDesktopHistory`, not in the settings load.

- ApplicationConfig: if policy `DisableUpload` → remove `UploadImageToHost` from default after-capture tasks; upgrade
  steps by version (`14.1.2` FFmpeg CLI path override on 32-bit; `15.0.1` reset scrolling capture options + fix
  FFmpeg sources; `16.0.2` `CheckPreReleaseUpdates` → `UpdateChannel = PreRelease`); default theme options; configure
  theme; migrate history (§8); connect history.
- HotkeysConfig: the same `DisableUpload` strip and the `15.0.1` scrolling/FFmpeg reset run **per workflow**.
- UploadersConfig: each custom uploader → `CheckBackwardCompatibility()` (flow 09 §7); a failing uploader (version
  empty or ≤ 12.3.1) stays **unchanged** in the list.
- `ApplicationConfig.ThemeOptions ??= new` (default theme options for files written before themes existed).
- `HotkeyRepeatLimit` setter clamps to ≥ 200 ms, so a stored smaller value loads as 200.
- HotkeysConfig: policy `DisableUpload` → strip upload from every workflow; `15.0.1` per-workflow resets.

## 5. Save (`SettingsBase.Save` / `SaveAsync`)

1. `ApplicationVersion` = current version.
2. Write to `<file>.temp` with write-through; serializer: indented, enums as strings, UTC dates, DPAPI resolver
   (UploadersConfig) or writable-properties-only resolver.
   *Rebuild:* secrets are split into `SecureStore` first (X4), then `encode*Config`; no write-through flag.
3. Quick-verify the temp file is valid JSON; otherwise fail.
4. If the target exists: `File.Replace(temp, target, Backup/<file>)` (the previous version becomes the per-save
   backup); else move temp → target.
   *Rebuild:* same result in two steps: copy the existing file to `Backup/<file>`, then rename temp over the target.
5. Weekly backup: copy to `Backup/<name>-<yyyy>-W<ww>.json` if this week's copy does not exist.
6. Failure → event → toast "Failed to save settings" (5 s) with a hint about antivirus / Controlled Folder Access when
   the error is access-denied or file-not-found.
7. HotkeysConfig is **cleaned** before saving (`TaskSettings.Cleanup`: sections that use defaults are nulled) so the
   file only stores overrides.

When saves happen: settings windows on close/apply (async), `SaveSettingsAfterTaskCompleted` when the queue becomes
idle, recorder bar commits, mouse highlighter changes, and synchronously on exit (flow 01 §6).

*Rebuild:* saves of one kind are serialized (a second request waits for the first); `saveSoon` debounces 500 ms; `saveAll` first awaits the background loads so defaults never overwrite newer edits;
queue idle → `task-completion.ts` → `settings.onQueueIdle()` (saves only when `SaveSettingsAfterTaskCompleted`); exit → `lifecycle.saveAll` awaited. A failed save emits `saveFailed`; `index.ts` shows the 5 s "Failed to save settings" toast with the antivirus / Controlled Folder Access hint for access-denied or not-found errors.

## 6. Export / import backup (`.sxb`)

- **Export** (`SettingManager.Export(path, settings, history)`): zip containing `ApplicationConfig.json`,
  `UploadersConfig.json`, `HotkeysConfig.json` (serialized **without** DPAPI → secrets in plain text) and optionally
  `History.db` (history DB closed during the copy, reconnected after). Errors → message box.
  **Deviation X3:** secrets only with explicit opt-in and password encryption.
  *Verified:* `BackupService.export` saves all settings first, reads the three configs as on disk, optionally `History.db`, and adds `Secrets.enc` only with a password; at least one of settings/history must be chosen; no export in sandbox mode.
- **Import** (`Import(path)`): close history; extract into the personal folder **only entries with extension
  `json` or `xml`** (so a `History.db` inside the archive is *not* restored), overwrite, size cap 1 GB; reconnect
  history. The caller then reloads all settings (`ApplicationSettingsRuntime.ReloadAsync`).
  **Deviation:** `BackupService.import` (while the launch router is paused) copies each existing config to `Backup/<name>-before-import-<time>.json`, writes the archive's three configs, puts secrets back into `SecureStore`
  (password required when the archive holds `Secrets.enc`), restores `History.db` only when the user asks (`restoreHistory`), and returns `restartRequired: true`: **no live reload** of the running app; the new files apply at the next start. No 1 GB size cap was found in `archive.ts`.

## 7. Reset and cleanup

- **Reset** (`ResetSettings`): delete each config file and reload with fallback disabled (defaults).
  *Rebuild:* `SettingsService.reset` deletes the three files and their `.temp` copies (backups are kept), sets defaults in memory (HotkeysConfig gets the per-OS default workflows) and emits `changed` for `application` only;
  `BackupService.reset` runs it with the launch router paused and returns `restartRequired: true`. Nothing is saved until the next save.
- **Cleanup at startup** (`CleanupManager.Cleanup`, background):
  1. Delete the app temp folder `%TEMP%/ShareX`.
  2. If `AutoCleanupBackupFiles`: in `Backup/` keep the newest `CleanupKeepFileCount` files per pattern
     `ApplicationConfig-*.json`, `HotkeysConfig-*.json`, `UploadersConfig-*.json`, `History-*.json`.
  3. If `AutoCleanupLogFiles`: same for `Logs/ShareX-Log-*.txt`.
  *Verified:* `cleanup` (`features/settings/cleanup.ts`), started in the background from `index.ts`; errors are swallowed; a negative keep count keeps none; the temp folder is `<OS temp>/ShareX`.

## 8. History file migration

If `History.json` exists: when `History.db` does not exist, create it and import the JSON; then move `History.json`
into `Backup/`. Errors shown.
*Rebuild:* `migrateLegacyHistory` (also `History.xml`) runs in the background from `openDesktopHistory` and moves the old files into `Backup/`; errors are not shown (`.catch(() => undefined)`).

## 9. Logs

`Logs/ShareX-Log-<yyyy-MM>.txt` (monthly), unless policy `DisableLogging`. Debug log window shows the in-memory log
and can upload it as text (with a warning that it may contain private information).
*Verified:* `createServices` writes `Logs/ShareX-Log-yyyy-MM.txt` through a file sink plus a 2000-line `LogBuffer` for the debug window; no file under `DisableLogging` or sandbox.

## 10. Import on another OS (rebuild only, P1-32)

A Windows configuration opened on macOS or Linux keeps every value (lossless, D10), but path, device and font values
may not exist there. The settings reference marks each such key `kind: path | device | font`:
- the raw value is kept and written back unchanged;
- at runtime the platform default is used (screenshots folder, FFmpeg path, capture/audio devices, fonts) and the
  key is listed as "inert on this machine" in the import report;
- the user changing the setting replaces the raw value.

Unknown enum names (written by a newer ShareX or a destination the rebuild drops under D9) load as the default but the
raw string is re-written on save unless the user changes the field (P1-07).

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-02-01 | Fallback chain: corrupt main file → `.temp` → per-save backup → newest weekly → defaults. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-02 | Bad enum value in JSON falls back to default for that property only. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-03 | Save writes temp, verifies, replaces with backup; weekly backup created once per ISO week. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-04 | HotkeysConfig cleanup: a workflow using defaults stores no section objects. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-05 | Machine-specific file created by copying the shared file. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-06 | `.sxb` export/import round-trip; history in archive is not restored by import (original behaviour) — rebuild decides explicitly (plan P1-23) whether to keep this. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-07 | Cleanup keeps N newest backups per pattern and deletes the temp folder. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-08 | Migrations, one fixture each: policy `DisableUpload` (application and every workflow), 14.1.2, 15.0.1 (application and every workflow), 16.0.2 `CheckPreReleaseUpdates` → `UpdateChannel.PreRelease`, missing `ThemeOptions`. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-09 | A file written by the rebuild (with `ApplicationVersion` 21.x and `RebuildVersion`) triggers no migration when loaded again. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-10 | Custom config folders (`CustomUploadersConfigPath`, `CustomHotkeysConfigPath`) are used for load and save. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-11 | `HotkeyRepeatLimit` stored as 50 loads as 200. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-12 | Plaintext `AIOptions` keys and `ProxyInfo.Password` move to the secret store on import and are absent from the written JSON. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
| FS-02-13 | A Windows configuration imported on macOS/Linux keeps path/device/font values on re-export and uses platform defaults at runtime. | P1-32 | P3-27 |
| FS-02-14 | Unknown enum string survives a load → save cycle. | P1-07, P1-15, P1-17, P1-23, P1-32 | P3-27 |
