# Phase R4 · Core features (headless)

**Goal:** the behaviour of `$TS @sharex/core/services` as kernel features: commands, slices, jobs, reactions and
policies, tested on the test kernel with the fake platform. No window yet. At the end of this phase every job can be
run headless and the CLI skeleton works.

**Gate:** every one of the 81 jobs resolves through `jobs.run` to its owning command on the test kernel (capture jobs
end at the fake capturer); every FS scenario of flows 01–04, 06, 07, 16 and 17 has its unit/feature test (flow 13 is
owned by R7-15);
invariants I16–I18 are proven by property tests over random pipelines; `sharex-cli commands` and `sharex-cli inspect`
run; the robustness harness passes for every command.

**Rule:** a `$TS` service test becomes a feature test: same scenario, same expected outcome, expressed as commands in
and state/effects/fake-platform records out. Each test keeps the `$TS` tags.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R4-01, R4-03, R4-11 · 2 → R4-02, R4-04, R4-09, R4-10, R4-14 · 3 → R4-05, R4-06 · 4 → R4-07, R4-08 ·
5 → R4-12, R4-13.

---

### R4-01 · `features/core/settings`: load, save, backups, `.sxb`, reset, policies
- **Lane:** FEAT · **Size:** L · **Fit:** any
- **Depends on:** R1-09, R2-02, R2-03, R2-04, R2-07 · **Unblocks:** most features · **Parallel-safe with:** R4-03
- **Ports:** P1-23 · **Also uses:** P7-22
- **Port from:** `$TS packages/core/src/services/{settings-service,settings-editor,task-settings-editor,backup-service}.ts`, `features/settings-ui/` (page model), tests `services/settings*`, `services/backup*`, `settings-ui/`; `docs/flow/02-settings-lifecycle.md`
- **Creates / modifies:** `features/core/settings/**` (behaviour)
- **Covers:** F-SET-*, FS-02-* unit side
- **Steps:**
  1. Slices: `AppConfig`, `HotkeysConfig`, `UploadersConfig` (shared read views in contracts).
  2. Start-up load with fallbacks (file → latest backup → defaults), upgrade migrations, `SettingsChanged{section}`.
  3. `settings.set{path,value}` validated by `libs/config`; debounced atomic persist effect + per-save + weekly
     backups; `settings.reset{section}`; cleanup of old backups/logs.
  4. `.sxb` export/import (secrets only with opt-in + password, X3); the system-policy hook for the dispatcher
     (`DisableUpload`, `DisableUpdateCheck`, `DisableLogging`, `PersonalPath`).
  5. Settings page model (sections, search index) for the UI (R5-13/R5-14).
- **Acceptance:** [ ] `$TS` settings/backup service tests ported; FS-02 unit scenarios tagged; a crash between temp write and rename leaves the old file intact (fake FS)
- **Verify:** `cargo test -p sx-feature-settings`
- **Out of scope:** settings windows

### R4-02 · Import an existing install (original ShareX and `$TS`) and secret migration
- **Lane:** FEAT · **Size:** L · **Fit:** any + local-win (DPAPI) + local-mac (Keychain)
- **Depends on:** R4-01 · **Unblocks:** R5-13 (import report UI) · **Parallel-safe with:** R4-04
- **Ports:** P1-32, P5-22
- **Port from:** `$TS packages/core/src/services/{import-service,history-migration}.ts`, `apps/desktop/src/main/{install-import,electron-secure-store}.ts`, `adapters/dpapi-decryptor.ts`, tests `services/import*`; `docs/flow/02` §history migration
- **Creates / modifies:** `features/core/settings/src/import/**`, `crates/platform/src/native/*/oscrypt.rs` (RD11), `fixtures/ts-install/`, `docs/adr/0010-*.md`
- **Covers:** F-SET-* (import rows), FS-02-* unit side
- **Steps:**
  1. Original install: read the three Contract files, history (DB/JSON/XML), `ImageEffects/`, backups; DPAPI fields
     on Windows; secrets → `SecureStore`; report of skipped keys and secrets to re-enter.
  2. `$TS` install (RD11): same Contract files (unchanged format) + `Secrets.json` decrypted with the Electron
     `safeStorage` key (macOS Keychain item, Windows DPAPI-wrapped key in `Local State`, Linux libsecret/basic) →
     `SecureStore`; `$TS`-only files (recent tasks, window bounds) mapped.
  3. First-run offer: detect both kinds of installs at the default locations.
- **Acceptance:** [ ] `$TS` import tests ported; `fixtures/ts-install` imports with every placeholder secret recovered (native test per OS) or listed for re-entry
- **Verify:** `cargo test -p sx-feature-settings -- import` · native: `--features native-tests -- --ignored oscrypt`
- **Out of scope:** UI

### R4-03 · Core features: notifications, recent, logs, appearance, permissions
- **Lane:** FEAT · **Size:** L · **Fit:** any
- **Depends on:** R1-09 · **Unblocks:** R4-08, R5-12, R5-15 · **Parallel-safe with:** R4-01
- **Ports:** P1-28 · **Also uses:** P1-27, P3-17, P3-22, P3-23, P7-15
- **Port from:** `$TS packages/core/src/services/{notification-service,recent-tasks-service,permission-service,hotkey-notices}.ts`, `apps/desktop/src/main/{notifications,e2e-logs}.ts` (logic), tests; `docs/flow/16-notifications-and-task-actions.md`
- **Creates / modifies:** `features/core/{notifications,recent,logs,appearance,permissions}/**` (behaviour)
- **Covers:** F-TASK-* (toasts), F-UI-* (recent), F-THEME-*, FS-16-* unit side
- **Steps:**
  1. Notifications: toast queue, placement, duration, auto-hide (scheduler), fullscreen suppression, the 12
     `ToastClickAction`s → commands (contribution point), sounds as effects.
  2. Recent tasks list (bounded, persisted as `$TS` did), recent items for menus.
  3. Logs: ring buffer of redacted lines for the debug log window; log file sink settings.
  4. Appearance: theme (system/light/dark, accent), language with live switch (X11).
  5. Permissions: checklist model (screen recording, accessibility, input monitoring, mic/camera, FFmpeg, hotkeys).
- **Acceptance:** [ ] `$TS` service tests ported; FS-16 unit scenarios tagged
- **Verify:** `cargo test -p sx-feature-notifications -p sx-feature-recent -p sx-feature-logs -p sx-feature-appearance -p sx-feature-permissions`
- **Out of scope:** toast window (R5-12)

### R4-04 · `workflows` and `hotkeys` features
- **Lane:** FEAT · **Size:** M · **Fit:** any
- **Depends on:** R4-01, R2-15 · **Unblocks:** R4-05, R5-14, R5-17 · **Parallel-safe with:** R4-02
- **Ports:** P1-24
- **Port from:** `$TS packages/core/src/services/{workflow-service,hotkey-service}.ts`, tests; `docs/flow/03-hotkeys-and-workflows.md`
- **Creates / modifies:** `features/domain/{workflows,hotkeys}/**` (behaviour)
- **Covers:** F-HK-*, FS-03-* unit side
- **Steps:** 1. Workflow CRUD, duplicate, reorder, effective task settings per workflow; 2. register/unregister through `GlobalHotkeys` (effect), status per binding (in use / invalid), disable-all toggle, disable while a full-screen app is active, per-OS defaults on first run; presses arrive with origin `Hotkey`.
- **Acceptance:** [ ] `$TS` tests ported; FS-03 tagged
- **Verify:** `cargo test -p sx-feature-workflows -p sx-feature-hotkeys`
- **Out of scope:** settings UI

### R4-05 · `jobs` feature: the job table and dispatch of the 81 jobs
- **Lane:** FEAT · **Size:** M · **Fit:** any
- **Depends on:** R4-04, R2-13 · **Unblocks:** R4-06, R5-17 · **Parallel-safe with:** R4-06 (interfaces agreed)
- **Ports:** P1-26
- **Port from:** `$TS packages/core/src/services/job-service.ts`, `features/jobs/`, tests `services/job*`; `docs/flow/04-job-dispatch.md`
- **Creates / modifies:** `features/domain/jobs/**`
- **Covers:** F-HK-* (job rows), FS-04-* unit side
- **Steps:**
  1. Job-table contribution point (contracts `JobHandler`); `jobs.run{job, workflow?, file?}` resolves effective
     settings and enqueues the handler command; capability check (hidden/disabled reasons); missing handler at
     start-up fails (I12) once the catalog is complete (R9 gate), until then lists them as `NotYetPorted`.
  2. Launch intents (`libs/cli-args`) → commands with origin `Launch`.
- **Acceptance:** [ ] `$TS` tests ported; FS-04 tagged; every `JobKind` has a handler or is in the `NotYetPorted` list with its card
- **Verify:** `cargo test -p sx-feature-jobs`
- **Out of scope:** handlers' behaviour

### R4-06 · `tasks` A: queue, states, interaction, stop, retry
- **Lane:** FEAT · **Size:** L · **Fit:** any
- **Depends on:** R2-14, R4-01 · **Unblocks:** R4-07, R4-08, R7-05 · **Parallel-safe with:** R4-05
- **Ports:** P1-25
- **Port from:** `$TS packages/core/src/services/task-service/`, `services/{upload-tasks-service,task-actions-service}.ts`, tests `services/task*`; `docs/flow/07-task-queue-and-completion.md`
- **Creates / modifies:** `features/domain/tasks/src/{state,queue,interaction,actions}.rs`
- **Covers:** F-TASK-*, FS-07-* unit side
- **Steps:**
  1. `TaskList` shared slice (rows: id, kind, status, progress, file name, URL, thumbnail blob) and private pipeline
     state per task.
  2. Queue with `UploadLimit` (0 = unlimited); state machine of architect §9.5 including `AwaitingUser{kind}`;
     `tasks.answer{task, decision}` validated against the awaited kind.
  3. Stop (cancels every job of the task), retry, remove, task context actions (`libs/pipeline-plan`).
  4. Reactions: `ImageCaptured` → `tasks.startImage`, `FileCaptured` → `tasks.startFile`, text/URL entries.
- **Acceptance:** [ ] `$TS` task-service tests ported; FS-07 tagged; random stop/answer orders never leave a task in a non-terminal state without a job or a pending question (proptest)
- **Verify:** `cargo test -p sx-feature-tasks -- queue interaction`
- **Out of scope:** step bodies

### R4-07 · `tasks` B: image steps, encode, save, persist-before-risk, recovery folder
- **Lane:** FEAT · **Size:** L · **Fit:** any
- **Depends on:** R4-06, R3-03, R3-13, R3-14, R2-05 · **Unblocks:** R5-19 · **Parallel-safe with:** R4-08
- **Ports:** P2-26, P3-15
- **Port from:** `$TS packages/core/src/services/{image-pipeline-service,image-task-service,image-effects-service}.ts`, `apps/desktop/src/main/pipeline.ts` (wiring logic only), tests; `docs/flow/06-image-task-pipeline.md`
- **Creates / modifies:** `features/domain/tasks/src/steps/image/**`
- **Covers:** F-PIPE-*, FS-06-* unit side
- **Steps:**
  1. Steps in the original order as CPU/I/O jobs: beautify → effects (presets, random effect) → annotate
     (`AwaitingUser{Editor}` + `editor.openForTask` by id) → copy image → pin (by id) → print (by id) → encode → save
     (subfolder pattern, `FileExistAction`, save-with-dialog → `AwaitingUser{SavePath}`) → thumbnail.
  2. Persist-before-risk (X2): recovery folder write when nothing was saved and a risky step follows; the task
     records `Persisted(path)`; a policy check refuses requesting a risky step job otherwise (I16).
  3. Metadata (`TaskMetadata`) and name pattern context (window title, process).
- **Acceptance:** [ ] `$TS` image-pipeline tests ported; FS-06 tagged; property test for I16 over random flag sets
- **Verify:** `cargo test -p sx-feature-tasks -- image`
- **Out of scope:** upload (R7-05)

### R4-08 · `tasks` C: file and text jobs, completion, clipboard formats, delete rule
- **Lane:** FEAT · **Size:** M · **Fit:** any
- **Depends on:** R4-06, R4-03, R2-06 · **Unblocks:** R5-19, R7-05 · **Parallel-safe with:** R4-07
- **Ports:** — · **Also uses:** P1-28, P3-15
- **Port from:** `$TS packages/core/src/services/{task-completion,clipboard-service,destination-actions}.ts`, tests; `docs/flow/06` §file jobs, `07` §completion, `16`
- **Creates / modifies:** `features/domain/tasks/src/steps/{file,text,complete}.rs`
- **Covers:** F-TASK-*, F-PIPE-*, FS-07-*, FS-16-* unit side
- **Steps:**
  1. File jobs: actions (via `actions.run` by id), copy file/path/folder, show in folder, QR scan (by id), analyze image
     (by id); text jobs.
  2. Completion: history row effect, recent task, toast, sounds, delete-file rule (X1, I17), early-URL removal on
     failure, `ClipboardContentFormat`, auto-clear clipboard.
  3. `TaskCompleted` / `TaskFailed` events.
- **Acceptance:** [ ] `$TS` tests ported; FS-07/16 tagged; I17 property test
- **Verify:** `cargo test -p sx-feature-tasks -- file text complete`
- **Out of scope:** —

### R4-09 · `history` feature
- **Lane:** FEAT · **Size:** M · **Fit:** any
- **Depends on:** R1-09, R2-09 · **Unblocks:** R7-14, R7-17 · **Parallel-safe with:** R4-10
- **Ports:** P1-27
- **Port from:** `$TS packages/core/src/services/{history-service,history-actions-service,history-migration}.ts`, `apps/desktop/src/main/{history,history-host,history-worker,history-store-worker}.ts` (logic), tests; `docs/flow/17-history.md`
- **Creates / modifies:** `features/domain/history/**` (behaviour), `docs/adr/0011-*.md`
- **Covers:** F-HIST-*, FS-17-* unit side
- **Steps:** 1. `HistoryItemAdded` from task completion; paged queries as keyed I/O jobs (latest wins); favourite, tags, delete (with deletion URL request), image history paging, legacy import, thumbnails by key.
- **Acceptance:** [ ] `$TS` tests ported; FS-17 tagged
- **Verify:** `cargo test -p sx-feature-history`
- **Out of scope:** windows (R7-14)

### R4-10 · `recovery` core feature: recovery folder and crash recovery
- **Lane:** FEAT · **Size:** S · **Fit:** any
- **Depends on:** R1-09 · **Unblocks:** R5-16 · **Parallel-safe with:** R4-09
- **Ports:** — · **Also uses:** P3-15
- **Port from:** `$TS apps/desktop/src/main/crash-recovery.ts`, E2E `overlay-crash-recovery`
- **Creates / modifies:** `features/core/recovery/**`
- **Covers:** FS-06-* (recovery rows) unit side
- **Steps:** 1. List recovery files at start-up; offer restore (→ `tasks.startFile`) or discard; cleanup after successful completion; never delete a file that is the only copy.
- **Acceptance:** [ ] Scenarios of `$TS overlay-crash-recovery` covered as feature tests
- **Verify:** `cargo test -p sx-feature-recovery`
- **Out of scope:** —

### R4-11 · `actions` feature: external programs
- **Lane:** FEAT · **Size:** S · **Fit:** any
- **Depends on:** R1-09, R2-06 · **Unblocks:** R4-08, R5-14 · **Parallel-safe with:** R4-01, R4-03
- **Ports:** P3-24
- **Port from:** `$TS packages/core/src/services/actions-service.ts`, `apps/desktop/src/main/{default-actions,program-confirm}.ts`, tests
- **Creates / modifies:** `features/domain/actions/**` (behaviour)
- **Covers:** F-T-32, FS-06-* (actions rows) unit side
- **Steps:** 1. Token expansion into whole argv elements, run through `ProcessRunner` (no shell), output-extension handling, delete input, hidden window option, confirmation before running a new program (`$TS` program-confirm), default actions per OS.
- **Acceptance:** [ ] `$TS` tests ported; argv snapshots; option-looking paths rejected
- **Verify:** `cargo test -p sx-feature-actions`
- **Out of scope:** action editor UI

### R4-12 · Headless composition and `sharex-cli` skeleton
- **Lane:** APP · **Size:** M · **Fit:** any
- **Depends on:** R4-05, R4-08 · **Unblocks:** R9-10 · **Parallel-safe with:** R4-13
- **Ports:** — · **Also uses:** P10-01
- **Port from:** `$TS apps/cli/src/{main,cli,context,services}.ts`
- **Creates / modifies:** `features/catalog/**`, `apps/cli/**` (`commands`, `inspect`, `config path`), `apps/cli/tests/`
- **Covers:** —
- **Steps:** 1. Catalog `all()` in install order; 2. CLI composition (native platform without UI traits; traits whose
  native card has not landed use the R1-10/R1-11 `Unsupported` stubs; fakes in tests); `commands` prints the catalog, `inspect` prints state; exit codes and `--json`; `AwaitingUser` answered from flags or fail fast.
- **Acceptance:** [ ] `assert_cmd` tests for the three commands
- **Verify:** `cargo test -p sharex-cli`
- **Out of scope:** the other `$TS` CLI commands (R9-10)

### R4-13 · Composition and robustness tests; flow scenario sweep (unit side)
- **Lane:** QA · **Size:** M · **Fit:** any
- **Depends on:** R4-01..R4-11 · **Unblocks:** R4 gate · **Parallel-safe with:** R4-12
- **Ports:** —
- **Port from:** `$TS packages/core/test/services/*` cross-service scenarios, `docs/flow/*` test-scenario tables; the composition tests `$TS apps/desktop/test/event-routing.test.ts`, `$TS apps/desktop/test/intents.test.ts`, `$TS apps/desktop/test/intent-handlers.test.ts`, `$TS apps/desktop/test/shell-jobs.test.ts`, `$TS apps/desktop/test/tool-jobs.test.ts`, `$TS apps/desktop/test/pipeline-steps.test.ts`, `$TS apps/desktop/test/default-actions.test.ts`, `$TS apps/desktop/test/desktop-capabilities.test.ts`, `$TS apps/desktop/test/ipc-symbols.test.ts`, `$TS packages/core/test/stores/stores-wiring.test.ts`, `$TS packages/core/test/services/hotkey-workflow-services.test.ts` (each case is a `/// Ports: R4-13 <file>#<n>` tag on a Rust test, or a `dropped`/`deferred` row in `handoffs/R4-13.md`; `cargo xtask port-count --card R4-13` reconciles them)
- **Creates / modifies:** `features/catalog/tests/{chains,robustness,invariants,desktop_ports}.rs`
- **Covers:** FS-01..04, 06, 07, 16, 17 unit side (the ones not covered by a single feature)
- **Steps:** 1. Event-chain tests (FileCaptured → tasks → history → notifications → recent); 2. robustness harness on every command of the catalog; 3. property tests for I16–I18; 4. `xtask trace` unit gaps for the R4 ids closed.
- **Acceptance:** [ ] `cargo xtask trace` shows no unit gap for ids owned by R4 cards
- **Verify:** `cargo test -p sx-feature-catalog`
- **Out of scope:** E2E

### R4-14 · `update` feature: update check logic
- **Lane:** FEAT · **Size:** S · **Fit:** any
- **Depends on:** R4-01 · **Unblocks:** R9-11 · **Parallel-safe with:** wave 2
- **Ports:** — · **Also uses:** P7-19
- **Port from:** `$TS packages/core/src/services/update-service.ts`, `apps/desktop/src/main/{updater,update-host,fake-update-port}.ts` (logic), tests; X15
- **Creates / modifies:** `features/domain/update/**` (behaviour)
- **Covers:** F-UPD-* unit side
- **Steps:** 1. GitHub Releases feed parse, version compare, channel (stable/pre-release), first check at +60 s then hourly (X15) via scheduler, "check now" on settings change, policy `DisableUpdateCheck`, download staging request to `Updater`.
- **Acceptance:** [ ] `$TS` tests ported
- **Verify:** `cargo test -p sx-feature-update`
- **Out of scope:** installer swap (R9-11)
