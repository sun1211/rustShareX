# 03 · Hotkeys and workflows

Sources: `$ORIG/ShareX/{HotkeyManager,HotkeySettings,HotkeysConfig,TaskSettings}.cs`, `Forms/MainForm.cs`,
`$ORIG/ShareX.HelpersLib/Input/{HotkeyInfo,InputKey,WindowsHotkeyHost}.cs`, `Presentation/HotkeySettings/*`,
`Presentation/MainWindow/MainMenuBuilder.cs` (`BuildWorkflowsMenu`).

Rebuild implementation (verified): `packages/core/src/services/{hotkey-service,workflow-service,job-service,hotkey-notices}.ts`, `packages/core/src/features/workflows/{workflows,resolve}.ts`,
`packages/core/src/features/hotkeys/{defaults,binding,accelerator,conflicts}.ts`, `apps/desktop/src/main/{create-services,index,menu-model,menu-actions}.ts`,
`apps/desktop/src/main/adapters/electron-global-hotkeys.ts`, `packages/ui-dom/src/settings/workflows/hotkey-settings.tsx`.

## Sequence diagram

Registration at start and on every workflow change:

```mermaid
sequenceDiagram
    autonumber
    participant Main as Desktop main
    participant SS as SettingsService
    participant HS as HotkeyService
    participant GH as GlobalHotkeys Electron globalShortcut
    participant Notice as registrationFailed handler
    Main->>SS: waitHotkeys
    Main->>HS: update showFailed = not NoHotkeys
    HS->>GH: unregisterAll
    loop each workflow
        alt DisableHotkeys is on and job is not DisableHotkeys
            HS->>HS: status not-configured
        else binding has no usable key
            HS->>HS: status not-configured
        else
            HS->>GH: register binding
            GH-->>HS: ok or failed reason
        end
    end
    HS-->>Main: statusChanged
    opt failures and showFailed
        HS-->>Notice: registrationFailed with snippingToolHint
        Notice->>Notice: one warning box listing failed hotkeys only
    end
    Note over SS,HS: workflow edit emits changed, runtime applier calls HotkeyService.update again
```

Hotkey press, toggle and menu run:

```mermaid
sequenceDiagram
    autonumber
    participant OS as OS key press
    participant GH as GlobalHotkeys
    participant HS as HotkeyService
    participant WI as WindowInspector
    participant JS as JobService
    participant Res as resolveEffectiveTaskSettings
    participant H as Job handler
    OS->>GH: shortcut pressed
    GH->>HS: trigger index
    alt workflow removed or recording a new hotkey
        HS->>HS: ignore
    end
    opt DisableHotkeysOnFullscreen
        HS->>WI: isFullscreenActive
        WI-->>HS: true then ignore
    end
    alt pressed again within HotkeyRepeatLimit
        HS->>HS: ignore
    else accepted
        HS->>JS: execute job with workflow taskSettings and workflowIndex
        JS->>Res: workflow settings and defaults
        Res-->>JS: effective settings
        JS->>H: JobRequest
    end
    Note over HS: DisableHotkeys job calls toggleDisabled, flips setting, saveSoon, re-registers, toggled event gives sound and toast
    Note over JS: the workflows menu calls jobs.execute with workflows.effectiveSettings
```

## 1. Model

- A **workflow** = `HotkeySettings { HotkeyInfo, TaskSettings }`. `TaskSettings.Job` is the job (`HotkeyType`);
  `TaskSettings.Description` is the name (`ToString()`), used by the CLI `-workflow`/`-task` lookups.
- `HotkeyInfo { Hotkey: InputKey (key | Control | Shift | Alt flags), Win: bool, ID: ushort, Status }`;
  `Status ∈ Registered | Failed | NotConfigured`; valid when a non-modifier key is set.
- `HotkeysConfig.Hotkeys` = list of workflows; the **default task settings** live in `ApplicationConfig.DefaultTaskSettings`.

*Rebuild:* `HotkeyStatus` is `registered | not-configured | failed(reason in-use | invalid | unsupported)` (`hotkey-service.ts`); a workflow is addressed by its **list index** (no `ID`); the binding is parsed by `bindingOf(hotkeyInfo)` and valid per `isValidBinding`.

## 2. Effective task settings ("safe task settings")

`TaskSettings.GetSafeTaskSettings(workflowSettings)` runs before every job (`TaskHelpers.ExecuteJob`):

1. If the workflow uses defaults everywhere (`IsUsingDefaultSettings`: all `UseDefault*` true, no FTP/custom-uploader
   override, no screenshots-folder override, watch folders off) → **copy of the default task settings** with the
   workflow's `Description` and `Job`.
2. Else → copy of the workflow settings, then `SetDefaultSettings()` replaces each section whose `UseDefault*` flag is
   true with the default's section: after-capture tasks, after-upload tasks, destinations (7 fields), General, Image,
   Capture, Upload, Actions (external programs), Tools, Advanced.
3. The result keeps `TaskSettingsReference` = the original workflow settings (so tools write back to the right
   object, e.g. `ToolsSettingsReference`, `ImageSettingsReference`, `CaptureSettingsReference`).

*Verified:* steps 1-2 are `resolveEffectiveTaskSettings` / `isUsingDefaultSettings` / `applyDefaultSections` (`features/workflows/resolve.ts`), pure and non-mutating; `JobService.execute` calls it for every job
(`options.taskSettings ?? defaultTaskSettings`; `-<Job>` commands pass none, so they use the defaults).
**Deviation / Status: not implemented yet (step 3):** there is no `TaskSettingsReference` object; the `JobRequest` carries `workflowIndex` instead, and `WorkflowService.setTaskSettings(index, …)` is the write-back path.
No job handler reads `workflowIndex` yet (only `job-service.ts` forwards it).

## 3. Registration (`HotkeyManager`)

1. After HotkeysConfig loads: `UpdateHotkeys(list, showFailedHotkeys = !-NoHotkeys)` → unregister all, register all.
   *Verified:* `index.ts` awaits `settings.waitHotkeys()` then `hotkeys.update(!launch.options.noHotkeys)`; `registerAll` unregisters all first. `-NoHotkeys` is also passed as `ignoreHotkeyWarning`.
2. `RegisterHotkey(w)`: skipped when hotkeys are **disabled** (`DisableHotkeys`), except the workflow whose job is
   `DisableHotkeys` (so the toggle hotkey still works). Valid hotkey → host registers → `Registered` or `Failed`;
   invalid → `NotConfigured`. *Verified:* `registerAll`; a disabled state gives `not-configured` to every other workflow.
3. Failed list → message box "Unable to register hotkey(s)" listing `[hotkey] description` (unless `-NoHotkeys`).
4. **Trigger:** host reports `(id, key, modifiers)` → ignored if `IgnoreHotkeys` (set while recording a new hotkey in
   the settings window) or (`DisableHotkeysOnFullscreen` and the active window is fullscreen) → find the workflow by
   id → `TaskHelpers.ExecuteJob(workflow.TaskSettings)`.
   *Verified:* `trigger(index)` in this order: workflow removed or `ignore` → skip; `DisableHotkeysOnFullscreen` and `windows.isFullscreenActive()` (absent capability = never suppress) → skip; repeat limit (step 5) → skip;
   then `hotkeyPressed` and `onTrigger` → `jobs.execute(job, { taskSettings, workflowIndex })` (`create-services.ts`). The workflow is found by list index, not by id.
5. **Repeat limit:** holding a hotkey triggers at most once per `HotkeyRepeatLimit` ms (default 500).
   *Verified:* per-workflow timestamp via the injected `Clock`; the setting is clamped to ≥ 200 on load (flow 02 §4) and defaults to 500 (`generated/settings.ts`).
6. **Toggle** (`DisableHotkeys` job / tray item): flips `DisableHotkeys`; disabling unregisters all except the
   `DisableHotkeys` workflow (temporary unregister); enabling registers all; refresh menus; action sound; toast
   "Hotkeys disabled/enabled".
   *Verified:* the `DisableHotkeys` job handler (`index.ts`) calls `toggleDisabled(generalSettings)`: flips `disableHotkeys`, `saveSoon("application")`, `registerAll(false)`, emits `toggled`; `announceHotkeysToggled`
   plays the `ActionCompleted` sound and shows the tip only when the task's `showToastNotificationAfterTaskCompleted` is on. The settings change also reaches the runtime applier, which re-registers once more and refreshes the tray/menus (flow 01 §5).
7. **Reset** (settings window): unregister all, replace with defaults, register; re-apply disabled state.
   *Verified:* `WorkflowService.resetToDefaults()` → `createDefaultWorkflows(platform)` → `changed` → hotkeys re-register (a disabled state is honoured by `registerAll`).

## 4. Hotkey settings window

Add (new workflow with job `None`), remove, duplicate, move up/down, change job (picker by category), edit task
settings (opens the task settings window for that workflow), record a hotkey (capture mode sets `IgnoreHotkeys`;
Esc/Backspace clears), status indicator per row, "Enable hotkeys" when disabled, reset to defaults (confirm).
Changes re-register immediately and save `HotkeysConfig.json` (async).

*Verified:* `hotkey-settings.tsx` drives `WorkflowService` (`add`, `remove`, `duplicate`, `move`, `setJob`, `setBinding`, `clearBinding`, `resetToDefaults` behind a confirm dialog) and `HotkeyService.setIgnore` while recording;
every `WorkflowService` change calls `saveSoon("hotkeys")` (debounced 500 ms) and emits `changed`. A disabled banner offers "Enable hotkeys" (`hotkeys.toggleDisabled`). Rebuild addition: a per-row `conflict` flag (`features/hotkeys/conflicts.ts`).

## 5. Default workflows

| Job | Windows hotkey |
|---|---|
| `RectangleRegion` | Ctrl + PrtSc |
| `PrintScreen` | PrtSc |
| `ActiveWindow` | Alt + PrtSc |
| `ScreenRecorder` | Shift + PrtSc |
| `ScreenRecorderGIF` | Ctrl + Shift + PrtSc |

**Deviation X6:** per-OS default table (macOS without PrtSc and without Cmd+Shift+3/4/5). macOS defaults
(`packages/core/src/features/hotkeys/defaults.ts`): `RectangleRegion` Ctrl+Option+1, `PrintScreen` Ctrl+Option+2,
`ActiveWindow` Ctrl+Option+3, `ScreenRecorder` Ctrl+Option+4, `ScreenRecorderGIF` Ctrl+Option+5. On macOS the
failed-registration warning adds why: a system or other app's shortcut holds the combination, and media keys need the
Accessibility permission (MAC-17).

*Verified:* the table and the macOS defaults match `getDefaultHotkeys(platform)` (`features/hotkeys/defaults.ts`; Windows and Linux use the PrtSc family, macOS uses `D1`-`D5` with Ctrl+Option); first run uses them through `createDefaultHotkeysConfig`.
The Windows installer option for PrtSc (P7-20) is not part of the app code and was not checked here.

**Windows 11 and PrtSc:** Windows 11 gives PrtSc to the Snipping Tool by default
(`HKCU\Control Panel\Keyboard\PrintScreenKeyForSnippingEnabled` = 1), so the `PrintScreen` workflow fails to
register. The original installer offers the task "Disable Print Screen key for Snipping Tool", which sets the value to
0 and removes it on uninstall (`ShareX-setup.iss:54,112`). The rebuild's installer offers the same option (P7-20), and
the failed-hotkey message names this cause when PrtSc is the failed key (P3-08).

## 6. Workflows menu (main window + tray)

Lists every workflow with `Job != None`; when `WorkflowsOnlyShowEdited`, workflows that use all defaults are hidden.
Each entry shows the description and hotkey and runs `ExecuteJob(workflow.TaskSettings)`. Empty list → "Add
workflows from hotkey settings…" opens the hotkey settings window.

*Verified:* `WorkflowService.menuWorkflows()` (job ≠ None, `workflowsOnlyShowEdited` filter via `isEditedWorkflow`) feeds `buildMenuContext` (`menu-model.ts`: label, hotkey text, "edited" mark);
a click runs `jobs.execute(job, { taskSettings: workflows.effectiveSettings(workflow), workflowIndex })` (`menu-actions.ts`). The empty-list entry text was not found in `menu-model.ts`
(it is built by `buildMainMenu`/`buildTrayMenu` in core and not verified here).

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-03-01 | Safe settings: each `UseDefault*` flag on/off picks the right section; `TaskSettingsReference` writes back. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-02 | Disabled hotkeys keep the `DisableHotkeys` workflow registered. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-03 | Fullscreen suppression; repeat limit (two presses within the limit → one trigger). | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-04 | Failed registration message lists only failed ones; `-NoHotkeys` suppresses it. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-05 | Recording a hotkey in settings does not trigger existing workflows. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-06 | Workflows menu hides default-only workflows when `WorkflowsOnlyShowEdited`. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-07 | Toggling hotkeys off/on shows the toast and plays the action sound. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-08 | Hotkey settings window: add, remove, duplicate, move, change job, edit task settings, record, clear, reset (confirm); each change re-registers and saves. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-09 | Default workflows registered on first run match the per-OS table (macOS never claims Cmd+Shift+3/4/5). | P1-16, P1-17, P1-18, P1-24 | P3-28 |
| FS-03-10 | PrtSc owned by Snipping Tool (Windows 11) → failed status and the message names the cause. | P1-16, P1-17, P1-18, P1-24 | P3-28 |
