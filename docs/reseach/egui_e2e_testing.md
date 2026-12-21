# E2E Testing in ShareX (Rust)

Everything marked **(design)** comes from `architect.md`. Everything marked **(sketch)** is an illustration of how it could be coded, to be confirmed by cards R5-07 and R0 and by `testing.md`.

| Item | Value |
|---|---|
| Scope | How end-to-end (E2E) tests are built, run and checked |
| Based on | `architect.md` §7.13, §9.14, §15, §17, §18, A.9, A.10 |
| Status | Design, no code yet. Protocol details come in `docs/control-protocol.md` (card R5-07) |

## 1. What E2E means here

An E2E test starts the real `sharex` binary, with a real window and real egui rendering, and drives it from outside like a user. Only the OS is replaced by fakes: hotkeys, screen, clipboard, tray, network target and so on.

| Test level | Window? | Real OS? | Checks |
|---|---|---|---|
| Behaviour test (`TestKernel`) | No | Fake | Commands, state, events |
| Platform contract test | No | Real and fake | Same suite against both, so fakes stay honest |
| **E2E** | **Yes** | **Fake** | **Whole chain: input → UI → command → job → files, clipboard, server** |

E2E tests are few and slow. They prove the parts are wired together. Logic details are tested at the lower levels.

## 2. Architecture

```
┌────────────────────────────┐   TCP 127.0.0.1:<port>    ┌──────────────────────────────────────────┐
│ TEST RUNNER (cargo test)   │   one JSON line / request │ sharex  (built with --features e2e)      │
│ apps/desktop/tests/e2e     │ ─────────────────────────►│                                          │
│  uses crates/e2e-client    │ ◄──────────────────────── │  control server thread (crates/control)  │
│                            │   one JSON line / reply   │        │ bridge.rs                       │
│  also starts:              │                           │        ▼                                 │
│  • mock upload server ◄────┼──── HTTP from the app ────│  UI thread: frame loop + dispatcher      │
│  • temp personal folder    │                           │        │                                 │
└────────────────────────────┘                           │        ▼                                 │
                                                         │  FAKE platform (hotkeys, screen,         │
                                                         │  clipboard, tray, clock, FFmpeg…)        │
                                                         └──────────────────────────────────────────┘
```

**Key point:** the control thread never touches the store or the UI. It sends requests over `bridge.rs` to the UI thread. The UI thread handles them in the logic phase of a frame, so tests follow the same single-writer rule as everything else (I1, §10).

### 2.1 Project layout: where the E2E code lives

Paths below come from the design (`architect.md` A.1, A.4, A.9, A.10, A.13, §9.14). Where the design does not name a location, it is marked `(to confirm)`.

```
sharex/
├── Cargo.toml                          workspace
├── xtask/                              `cargo xtask e2e | trace`  (design A.1)
├── .github/workflows/
│   └── e2e.yml                         CI: Windows + macOS + Linux
├── docs/
│   ├── e2e-testing.md                  <- this file
│   ├── control-protocol.md             wire protocol (card R5-07, not written yet)
│   └── design/                         screen ids s-xxx-NN, source of stable widget ids (A.13)
├── crates/
│   ├── control/                        APP SIDE of the control channel
│   │   └── src/bridge.rs               control thread -> UI thread requests
│   ├── e2e-client/                     TEST SIDE: App::launch, click_id, wait_until, overlay...
│   │   └── src/failure.rs              evidence collection on failure
│   └── test-support/
│       └── servers/                    mock_upload_server, ftp_server, sftp_server
│           (fakes: fixture_capturer, scripted_windows, recorder, fake_clock,
│            fake_process, memory_secure_store -> location to confirm)
├── fixtures/
│   └── display-layouts/                e.g. two-4k.json (display layout for FixtureCapturer)
└── apps/
    └── desktop/                        the `sharex` binary (build with --features e2e)
        └── tests/
            └── e2e/
                ├── E2E-REPORT.md       generated report (content = proposal)
                ├── visual/<os>/...     golden images per OS (e.g. visual/windows/settings-default)
                ├── lifecycle/*.rs
                ├── hotkeys/*.rs
                ├── capture/*.rs        <- Example B (hotkey -> region -> upload) belongs here
                ├── pipeline/*.rs
                ├── shell/*.rs
                ├── settings/*.rs       <- Example A and D belong here
                ├── editor/*.rs
                ├── upload/*.rs         <- Example C (failed upload) fits here
                ├── history/*.rs
                ├── recording/*.rs
                ├── scrolling/*.rs
                ├── video_tools/*.rs
                ├── tools/*.rs
                └── integration/*.rs
```

Which suite each example lands in is my suggestion (sketch); the design only lists the suite names.

### 2.2 Full-flow example: purpose and location

| Example | Suggested file | Purpose |
|---|---|---|
| A | `apps/desktop/tests/e2e/settings/` | Smallest full chain: click -> intent -> command -> slice -> file on disk |
| **B** | `apps/desktop/tests/e2e/capture/` | **Critical path.** Hotkey -> overlay -> region -> upload -> clipboard -> history |
| C | `apps/desktop/tests/e2e/upload/` | Failure path: a failed upload must never lose the capture (I16/I17) |
| D | `apps/desktop/tests/e2e/settings/` | Visual check against a per-OS golden image |

Example B (section 7) is the reference "full flow" test. It uses all moving parts: fake hotkey, fixture screen, overlay viewport, mock server, fake clipboard, history, sound log.

## 3. The `e2e` build variant (design §18)

| | Release | E2E |
|---|---|---|
| Control channel | ✗ | ✓ |
| Fake platform | ✗ | ✓, selected by `SHAREX_E2E_*` env vars |
| Test determinism | ✗ | ✓ |

Release builds contain none of this (invariant I14). The control channel starts only if both variables are set:

| Env var | Purpose |
|---|---|
| `SHAREX_CONTROL_PORT` | TCP port to listen on |
| `SHAREX_CONTROL_TOKEN` | Per-run secret. The first message must be `auth` with this token |
| `SHAREX_E2E_*` | Which fakes to use and their data, e.g. the display layout |

**Determinism** (so results are the same on every run):
- Animations off.
- Fixed DPI scale.
- Bundled fonts.
- Fake clock: timers fire only when the test moves the clock.

## 4. Control channel methods (design §7.13)

| Group | Methods | Use |
|---|---|---|
| Auth | `auth` | Unlocks the connection |
| Commands | `engine.commands`, `engine.execute` | Run a command directly (origin `Control`) |
| State | `state.inspect` | Read slices (filter by feature, `since` version). Blobs appear as metadata only |
| UI read | `ui.inspect` | Widget tree of every open viewport (role, label, id, bounds, enabled, value), frame number, **settled** flag |
| UI input | `ui.clickId`, `ui.clickText`, `ui.click`, `ui.drag`, `ui.key`, `ui.text`, `ui.wheel` | Fake mouse and keyboard |
| UI image | `ui.screenshot`, `ui.resize` | Picture of a window |
| Fake OS | `platform.fake.*` | Press a global hotkey, click the tray, drop a file in a watched folder, set the clock, read fake clipboard, launcher and sound logs |
| App | `app.quit` | Quit. Refused with running tasks or unsaved editors unless forced |

Wire format: one JSON object per line, one reply per request. The exact envelope is illustrative until R5-07:

```
→ {"id":1,"method":"auth","params":{"token":"a1b2c3"}}
← {"id":1,"result":"authenticated"}

→ {"id":2,"method":"ui.clickId","params":{"viewport":"main","id":"s-set-01.save"}}
← {"id":2,"result":"queued"}

→ {"id":3,"method":"state.inspect","params":{"feature":"settings","since":41}}
← {"id":3,"result":"unchanged"}
```

## 5. How a UI action reaches egui (sketch)

egui has no widget objects to click. The test finds the widget in the AccessKit tree, then injects an input event.

```
test: click_id("s-set-01.save")
  1. control thread → bridge → UI thread: "click widget id s-set-01.save in viewport X"
  2. UI thread looks it up in the last AccessKit tree → gets its bounds (e.g. x=300,y=500,w=80,h=28)
  3. shell pushes synthetic pointer events (move, press, release at the bounds centre) into that
     viewport's egui RawInput
  4. next frame: egui processes them → `ui.button(...).clicked()` is true → intent
  5. next frame logic phase: intent → dispatcher → command → commit
  6. reply "queued" immediately; the test then waits for "settled"
```

Steps 4 and 5 are exactly what a real mouse click does, so the test covers the real UI path.

**Stable ids matter.** Ids follow `<s-id>.<control>[.<index>]`, e.g. `s-set-01.save` or `s-shell-01.task-row.3` (A.13). They come from `docs/design`, so tests do not break when a label is translated or a layout changes.

## 6. "Settled": the replacement for `sleep`

Never write `sleep(2s)` in a test. After an action, wait until the app is settled:

```
settled = no queued intents
        + no running jobs
        + no timers due
        + no pending repaint
```

`ui.inspect` returns a `settled` flag. The client polls it. For waiting on a result, use `wait_until(condition)`, which polls `state.inspect` or `ui.inspect` with a timeout.

Timers use the fake clock. For a capture delay of 3 s the test does not wait 3 s. It calls `platform.fake.clock.advance(3000)` and the scheduler fires the timer (see Example C).

## 7. Writing a test (client API, A.9)

`crates/e2e-client` offers (design names): `App::launch`, `wait_until`, `click_id`, `press_hotkey`, `overlay`, `screenshot`, `assert_visual`. Test files live in `apps/desktop/tests/e2e/<suite>/*.rs`. Suites: lifecycle, hotkeys, capture, pipeline, shell, settings, editor, upload, history, recording, scrolling, video_tools, tools, integration.

Every test carries a `Covers:` tag linking it to the requirement ids (`[F-…]` function, `[FS-…]` flow scenario, `[S-…]` screen).

### Example A: simplest, change a setting and save (sketch)

```rust
/// Covers: [S-SET-01] [F-SETTINGS-SAVE]
#[test]
fn settings_save_persists_to_disk() {
    let app = App::launch();                          // temp personal folder + fakes + control port + token

    app.click_id("s-main-01.open-settings");          // open window
    app.wait_visible("s-set-01");                     // settings viewport exists in ui.inspect
    app.click_id("s-set-01.tab.capture");
    app.click_id("s-set-01.capture.show-cursor");     // toggle a checkbox
    app.click_id("s-set-01.save");
    app.wait_settled();

    // CHECK 1: state (domain)
    assert_eq!(app.state("settings").at("AppConfig.ShowCursor"), json!(false));
    // CHECK 2: system (the real file on disk)
    let cfg = app.read_json("ApplicationConfig.json");
    assert_eq!(cfg["CaptureSettings"]["ShowCursor"], false);
    assert!(app.file_exists("Backup/"));              // per-save backup rule (§9.10)
}
```

What it proves: click → intent → `settings.set` → slice → `PersistSettings` effect → atomic file write.

### Example B: the critical path, hotkey → region → clipboard + upload (design §9.4/§9.5)

```rust
/// Covers: [FS-CAP-RECT-01] [F-UPLOAD-IMG] [S-CAP-01]
#[test]
fn region_capture_uploads_and_copies_url() {
    let upload = MockUploadServer::start().reply_json(200, json!({"url": "http://x/y.png"}));
    let app = App::launch_with(|c| {
        c.displays("fixtures/display-layouts/two-4k.json"); // FixtureCapturer: PNG + layout
        c.workflow("RectangleRegion", upload_to(&upload));   // test config for the destination
    });

    app.press_hotkey("RectangleRegion");               // platform.fake.hotkey → inbox → command (origin Hotkey)

    let ov = app.overlay(0);                           // pre-created viewport of display 0
    ov.wait_visible();                                 // T8: must appear quickly
    ov.drag((100, 100), (500, 400));                   // select the rectangle
    ov.release();
    app.wait_settled();

    // CHECK UI: a completed task row is shown
    assert!(app.ui().has_text("y.png"));
    // CHECK SYSTEM
    assert_eq!(upload.requests().len(), 1);            // mock server really received 1 upload
    let png = upload.requests()[0].file_bytes();
    assert_eq!(image_size(&png), (400, 300));          // 500-100, 400-100
    assert_eq!(app.fake_clipboard().text(), "http://x/y.png");  // after-upload "copy URL"
    assert_eq!(app.history().count(), 1);              // history row
    assert!(app.sound_log().contains("capture"));      // fake sound player
}
```

The test never calls internal functions. It performs OS-level actions (hotkey, mouse) and then inspects the outside world.

### Example C: failure path, upload fails but the capture must survive (invariant I16/I17)

```rust
/// Covers: [FS-ERR-UPLOAD-01] [X1] [X2]
#[test]
fn failed_upload_keeps_the_capture() {
    let upload = MockUploadServer::start().reply_status(500);   // always fails
    let app = App::launch_with(|c| { c.workflow("PrintScreen", upload_to(&upload).delete_file_after_upload(true)); });

    app.press_hotkey("PrintScreen");
    app.wait_until(|s| s.task(0).state == "Failed");            // retries use the fake clock:
    app.advance_clock_ms(5_000);                                // MaxUploadFailRetry waits don't take real time
    app.wait_settled();

    assert!(app.recovery_files().len() >= 1 || app.screenshot_files().len() >= 1); // never lost
    assert_eq!(app.screenshot_files_deleted(), 0);              // delete-file rule did NOT run
    assert!(app.ui().has_text("Upload failed"));                // error toast
    assert!(!app.log_text().contains("Bearer "));               // I15/I18: no secrets in logs
}
```

### Example D: visual check

```rust
/// Covers: [S-SET-01]
#[test]
fn settings_window_looks_right() {
    let app = App::launch();
    app.click_id("s-main-01.open-settings");
    app.wait_settled();
    app.screenshot("s-set-01").assert_visual("visual/windows/settings-default"); // golden image per OS
}
```

## 8. What is checked, in three layers

| Layer | Tool | Example assertion | Catches |
|---|---|---|---|
| **UI** | `ui.inspect` (AccessKit) | Button `s-set-01.save` exists and is enabled; text "Upload failed" visible | Missing or disabled widget, wrong label, wrong window |
| **State** | `state.inspect` | `tasks[0].state == "Completed"` | Wrong command logic |
| **System (the real result)** | Files, fake clipboard, mock server, history, logs | File exists; server got 1 request; clipboard holds URL | Anything the user would actually notice |

Rule of thumb: **always assert at least one system result.** A green UI with no file written is a failed capture.

**Fakes and servers used** (design A.4, A.9):

| Need | Provided by |
|---|---|
| Screen content | `fixture_capturer`: a PNG plus a display layout JSON (`fixtures/display-layouts/`) |
| Window list | `scripted_windows` |
| Clipboard, launcher, sounds, tray, hotkeys | `recorder` (records every call, so tests read it back) |
| Time | `fake_clock` |
| FFmpeg | `fake_process` (scripted output) |
| Upload / FTP / SFTP target | `mock_upload_server`, `ftp_server`, `sftp_server` in `crates/test-support/servers` |
| Secrets | `memory_secure_store` |

## 9. Running

All runs go through `cargo xtask e2e` (design A.1). Because the xtask arguments are not defined yet, the following is a **sketch**:

```
cargo xtask e2e                    # build `sharex --features e2e`, run all suites
cargo xtask e2e --suite capture    # one suite
cargo xtask e2e --update-visual    # regenerate golden images (needs human review)
```

What the runner does for each test (design §9.14):

1. Create a temp personal folder.
2. Pick a free TCP port and a random token.
3. Start the e2e binary with `SHAREX_CONTROL_PORT`, `SHAREX_CONTROL_TOKEN` and the `SHAREX_E2E_*` fakes.
4. Connect, `auth`, wait until settled, then run the steps.
5. `app.quit` (forced if needed), delete the temp folder.

Each test has its own app, folder and port. Tests are independent and can run in parallel.

CI: `.github/workflows/e2e.yml` runs the suites on Windows, macOS and Linux. Visual goldens are per OS (`visual/<os>/`), because font and GPU rendering differ.

## 10. When a test fails

`crates/e2e-client/src/failure.rs` gathers evidence automatically (design layout; the exact content is a proposal):
- Screenshot of every open viewport.
- The last `ui.inspect` tree.
- `state.inspect` dump (redacted).
- The app log (redacted, no content or secrets).
- The mock server's received requests.

Common causes and where to look:

| Symptom | Likely cause |
|---|---|
| `click_id` times out | Wrong id, widget not enabled, or window not open. Check the tree |
| Test passes locally, fails in CI | Sleep or timing used instead of `wait_settled` |
| Visual diff only on one OS | Needs its own golden in `visual/<os>/` |
| Hotkey does nothing | Hotkeys disabled by policy, or the workflow is not configured |

## 11. Traceability and the report

- Every test has `Covers:` tags.
- `cargo xtask trace` fails if a requirement (F, FS or S id) has no test, or a test has an unknown id (design §17; the exact coverage contract is in `testing.md`).
- Results are written to `apps/desktop/tests/e2e/E2E-REPORT.md`. Suggested content (proposal): per suite pass/fail, covered ids, run time, OS.

## 12. Rules for writing E2E tests

| Do | Don't |
|---|---|
| Use stable ids (`s-set-01.save`) | Use pixel coordinates or translated text |
| `wait_settled` / `wait_until` | `sleep` |
| Assert one system result | Assert only the UI |
| Use the fake clock for delays | Wait for real seconds |
| One scenario per test, own app instance | Share an app between tests |
| Test the full chain, a few key flows (hotkey→capture→upload, recording, editor "done", quit with running task) | Re-test logic already covered by `TestKernel` |

## 13. Limits and open points

- Fakes replace the OS, so real OS behaviour (real hotkeys, permissions, real capture) is **not** covered here. It is covered by platform contract tests and manual or spike checks (RS1).
- Per-OS differences in overlay timing and DPI need per-OS runs.
- Open (cards R5-07 and R0): exact protocol envelope, how synthetic input is injected into each viewport, golden-image tolerance, and the content of `E2E-REPORT.md`.

## 1. App as server, test as client

- The test runner is the client. The real `sharex` binary, built with `--features e2e`, is the server, with a control thread listening on `127.0.0.1:<port>`.
- The client sends one JSON line per request and gets one JSON line back.
- This is like a CLI in the sense of request and reply. The difference is that **the app keeps running with its window open** between requests.

## 2. Three ways to verify

A reply is often just `"queued"`, which means "accepted", not "finished". To verify you do three things:

1. Send the command, for example `ui.clickId`.
2. Wait until the app is **settled**, using `ui.inspect` to read the flag. Don't use `sleep`.
3. Verify with `ui.inspect` (what the UI shows), `state.inspect` (the app's state) and **the outside world** (files on disk, the fake clipboard, what the mock server received).

The third check is the one that matters most. A reply of "ok" alone proves nothing.

## 3. Click: real UI automation, but in-process

Yes, the click goes through the real UI. The window is real, egui really renders, and the click goes down the same path as a user's click. Section 5 of the file shows the chain:

```
ui.clickId("s-set-01.save")
  → find widget in AccessKit tree → get its bounds
  → inject synthetic pointer events (move, press, release) into egui RawInput
  → egui: button.clicked() == true → intent → command → state → file written
```

- **It is not an OS-level click.** It does not move your real mouse cursor and does not use OS automation like AutoHotkey or Selenium. The app feeds the events to itself from inside, so it is deterministic and does not depend on window focus.
- **You can see it happen** if the window is visible. The button reacts and the window changes.

## 4. Two ways to send a command

| Method | Goes through UI? | Use |
|---|---|---|
| `ui.click*`, `ui.drag`, `ui.key`, `ui.text` | **Yes** | Tests the real user path (UI bug, wiring bug) |
| `engine.execute` | **No**, calls the command directly with origin `Control` | Fast setup, or testing the command alone |

For true E2E, prefer the `ui.*` methods for the main action. Use `engine.execute` only to prepare things.

## 5. What is still a sketch

How the synthetic events are injected into each viewport, and the exact wire envelope, are not decided. They are open points for cards R5-07 and R0. §5 of the file marks that part as a sketch.
