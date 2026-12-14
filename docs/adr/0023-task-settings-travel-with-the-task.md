# 0023 · A run's effective task settings travel with its task

- **Status:** Proposed
- **Date:** 2026-12-14
- **Card:** FR-21 (`docs/plan/v4/03-functional-review.md`, audit A-2 and `v4/01` G-1)
- **Deciders:** owner (+ agent)

## Context

A hotkey workflow can own sections of the task settings (image format, upload name pattern, destinations, after-upload
tasks, advanced members). `jobs.run` already resolves them: `resolve_effective_task_settings(workflow, defaults)` gives the
workflow's own sections and the application defaults for the rest, and the capture command receives that object as
`RunParams.settings`. After the capture the information is gone: `ImageCaptured` carries only the after-capture mask, the
window title and the process, and the tasks pipeline holds one global `PipelineSettings` that follows `DefaultTaskSettings`.
So a workflow with its own image format saves like the defaults. `$TS` hands the effective settings to the task
(`capture-service.ts:426`, `deps.run({ …, taskSettings })`) and the original builds a `WorkerTask` with its `TaskSettings`.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. The events carry the effective settings as JSON (`task_settings: Option<Value>`); the pipeline keeps one overlaid `PipelineSettings` per task | Same pattern as `after_capture` / `put_flags`; no new feature dependency; the document readers already exist | The JSON is copied once per task |
| B. The events carry the workflow index; the pipeline resolves it from the document | Small event | Needs the workflows feature in tasks (a layering break) and a second resolution of what `jobs.run` already resolved |
| C. Read the settings from the capture state when a step runs | No event change | Races with the next capture; the state belongs to another feature |

## Decision

A. `ImageCaptured` and `FileCaptured` gain `task_settings: Option<serde_json::Value>`: the run's effective settings, `None`
for a run that brought none (a menu item, a control call), which follows the document. `capture.done` fills it from the run.
The tasks feature stores the settings per task (`Pipeline::put_task_settings`) next to the after-capture mask. The stored
object is read with the readers that follow the document (`follow_document`), applied once on top of the global settings
(`overlay_task_settings`), and every step that reads a task-dependent member asks `Pipeline::settings_for(task)`; a task
without its own settings gets the global ones. The effective object is already resolved, so the overlay does not look at the
`UseDefault…` flags again.

## Consequences

- A workflow's image format, quality, thumbnail, file-exists action, name patterns and text-file members apply to its task.
- The image effects members (`ImageEffectPresets`, `SelectedImageEffectPreset`, `UseRandomImageEffect`,
  `ShowImageEffectsWindowAfterCapture`) are task members too: the effects step picks the preset from the task's own list, asks
  the effects window first when the switch is on (`AwaitKind::EffectsChoice`; its Cancel keeps the opening selection, as
  `$TS` `chooseImageEffects` does) and hands the picked preset to the host, which no longer keeps a copy of the list.
- The upload step applies the same rule to a copy of its settings (`overlay_upload_settings`): the members a workflow owns are
  the destinations (image, image file, text, text file, file, URL shortener, URL sharing), `AfterUploadJob`, `OverrideFTP`
  / `FTPIndex`, `OverrideCustomUploader` / `CustomUploaderIndex`, the `UploadSettings` group (file name pattern, URL regex
  replace, replace-problematic-characters, uploader filters) and the upload members of `AdvancedSettings`. A member the
  task's settings lack keeps the step's value, and the application-wide members (`DisableUpload`, `MaxUploadFailRetry`,
  the large-file and multi-upload warnings, the clipboard formats) are never read from a task. A choice made for this run
  (the after-capture window, the quick task menu, the destination window) still wins over the workflow.
- The after-capture window and the quick task menu start from the workflow's after-upload flags, not the defaults'.
- A workflow's own screenshots folder (`OverrideScreenshotsFolder` + `ScreenshotsFolder`) is the whole folder of its task, its
  text parsed as a file-path pattern (`$ORIG` `TaskHelpers.GetScreenshotsFolder`, `$TS` `getScreenshotsFolder`); the same two
  members of the default task settings follow the document. The original then expands `%Variables%` and anchors a relative
  path; that step is **not built** (the global custom folder is not expanded either, and `sx-config` is no dependency of the
  tasks feature).
- Not covered: the destination radios of the after-capture window show the defaults' current destination; text tasks
  (clipboard text, OCR) are not announced by an event, so they still run with the global settings.
- A global setting changed after a task started does not change that task (the original also keeps the task's own copy).
- Tests: a table test of the overlay; an event test per producer; E2E with a two-workflow document (JPEG against PNG).
