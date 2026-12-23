# Control protocol

The e2e build of `sharex-desktop` (`--features e2e`) listens on loopback so a test can drive the running app. A normal
build contains none of this (invariant I14: `cargo xtask ci` checks that `sharex-desktop` links no `sx-control` without
the feature). Code: `crates/control`; app wiring: `apps/desktop/src/e2e.rs`.

## Start-up gate

The app listens only when **both** variables are set:

| Variable | Meaning |
|---|---|
| `SHAREX_CONTROL_PORT` | TCP port on `127.0.0.1` (1..=65535) |
| `SHAREX_CONTROL_TOKEN` | shared secret (not empty) |

```
SHAREX_CONTROL_PORT=47631 SHAREX_CONTROL_TOKEN=t cargo run -p sharex-desktop --features e2e
```

## Transport

- One JSON object per line, one reply per request: `{"id": 1, "method": "…", "params": {…}}` is answered with
  `{"id": 1, "result": …}` or `{"id": 1, "error": "text"}`.
- The first request must be `auth {token}` (reply `"authenticated"`). Anything else, or a wrong token, gets
  `error: "unauthorized"` and the connection closes.
- A line over 1 MiB gets `error: "line too long"`; the connection stays usable once authenticated.
- A line that is not JSON gets `error: "bad json: …"`; the connection stays usable once authenticated.
- A connection silent for 10 minutes gets `error: "idle timeout"` and closes.
- An unknown method gets `error: "unknown method <name>"`; the connection stays usable.
- While the UI stack is Down (`ui.state` says `down`), every `ui.*` method except `ui.state` gets `error: "ui_down"`: there is no window to act on. With `SHAREX_E2E_UI=always` the stack never goes Down, so every suite keeps its windows.

## Methods

Viewports are addressed by name (`viewport`, default `main`). Widgets are addressed by their stable accessibility id
(`s-…`, `sx_ui_kit::a11y`).

| Method | Args | Reply |
|---|---|---|
| `auth` | `{token}` | `"authenticated"` |
| `engine.commands` | – | list of `{id, feature, labelKey, shortcut, undoable, destructive, origins}` |
| `engine.execute` | `{id, params}` (origin `Control`) | the command output, or the command error |
| `state.inspect` | `{feature?, since?}` | `{version, slices, documents, active, blobs}`; `{version, slice}` with `feature`; `{unchanged: true, version}` when `since` is current |
| `ui.state` | – | `{state}`: `down`, `warming`, `up` or `linger`, the state of the UI stack (K7-09; v6 B5). It answers in every state; an app with no lifecycle answers `up` |
| `ui.inspect` | `{viewport?}` | `{viewport, frame, settled, focus, nodes: [{nodeId, id, role, label, value, toggled, bounds, enabled, selected, children}]}`; `focus` is the author id of the node that holds the keyboard focus, `null` when none or it has no id |
| `ui.clickId` / `ui.clickText` | `{id}` / `{text}` | `"queued"`; error `no node with id …` when absent |
| `ui.click` | `{x, y}` | `"queued"` |
| `ui.hoverId` / `ui.hover` | `{id}` / `{x, y}` (moves the pointer, no click) | `"queued"` |
| `ui.blur` | – (the window loses the focus for one pass, then gets it back; every other pass the e2e build reports the window as focused, whatever the OS says, so popups do not close for a focus the machine gave to another app) | `"queued"` |
| `tray.menu` | – | `{items}`: the tray rows the app shows now (`id`, `label`, `enabled`, nested `children`); a checked entry has `✓ ` in front of its label; the rows follow settings edits |
| `tray.pick` | `{id}` (chooses that row as a tray click would) | `"queued"` |
| `tray.state` | – | `{shown, tooltip, white, progress}`: the icon as the app last applied it (`ShowTray`, hover text, `UseWhiteShareXIcon`, the progress ring 0..=100 or `null`) |
| `tray.click` | `{button: "click" \| "middle-click" \| "double-click"}` | `{delivered}`: the click goes through the tray's own sink like the OS callback; `delivered` is false (and nothing happens) while the icon is hidden |
| `window.state` | – | `{visible, topmost, title}`: what the app last commanded the native main window (`ViewportCommand::Visible`, `WindowLevel`, `Title`); a window nobody commanded is visible, not on top, `title: null` |
| `window.close` | – | `"queued"`: the main window gets the close request of its title bar on its next pass (the app hides it to the tray when it can) |
| `ui.drag` | `{from: {x, y}, to: {x, y}}` | `"queued"` |
| `ui.key` | `{key, modifiers?: ["ctrl","shift","alt","command","mac_cmd"]}` | `"queued"` |
| `ui.text` | `{text, id?}` (clicks `id` first to focus it) | `"queued"` |
| `ui.wheel` | `{x, y, dx?, dy}` | `"queued"` |
| `ui.resize` | `{width, height}` | `"ok"` |
| `ui.screenshot` | `{path?}` | `{width, height, scale, png}` (base64 PNG; also written to `path`); `scale` is the viewport's pixels per point, so `width / scale` is the width in points |
| `app.settle` | `{timeout_ms?}` (default 5000) | `"ok"` when the engine and UI are idle; otherwise error `settle timed out; still busy: jobs, ui` |
| `app.quit` | `{force?}` | `{}`; the app exits 0 |
| `app.counters` | `{}` | `{counters: {<name>: u64}}`: the counters the app registered at start (`history_opened`, `window_contents_built`, `window_contents_dropped`, `gpu_surface_created`, `toast_requested`, `parked_windows`, `live_ui_objects`) with their values; static names, no user content; the cards that own an event assert the values |

Answered by the desktop app's e2e extension (R5-19, `apps/desktop/src/e2e.rs`) with recording fakes for the clipboard,
the shell launcher and the sound player:

| Method | Params | Result |
|---|---|---|
| `platform.fake.clipboard.read` | `{}` | `{text, hasImage, imageSize: {width, height}, files}` |
| `platform.fake.shell.log` | `{}` | `[{kind: "url"\|"path"\|"reveal", target}]` |
| `platform.fake.sound.log` | `{}` | `["builtin:<name>"\|"file:<path>"]` |
| `platform.fake.hotkeys.list` | `{}` | `["Control+Shift+K", …]` the registered accelerators, as registered |
| `platform.fake.hotkeys.press` | `{accelerator}` | `{pressed}` presses the registered accelerator (false when none matches) |
| `platform.fake.clock.advance` | `{ms}` | `{advancedMs}` moves the manual clock of `SHAREX_E2E_FAKE_CLOCK=1` (it replaces the shell's clock, so timers such as the update check 60 s after the start fire when it passes them); without the switch it replies `unsupported: …` |
| `app.windowshot` | `{viewport, path?}` | `{width, height, scale, outer, png}`: the picture of a secondary window (the main window uses `ui.screenshot`); `scale` is the window's pixels per point; `outer` is `[x, y, width, height]`, the whole window (title bar included) on the screen in points |
| `app.reset` | `{}` | `"reset"`; clears the three recorders |
| `app.openWindow` | `{kind}` | `"opened"`: shows a window at rest without running its job, as the old test hook `openWindow` did. Only `scrolling-capture` (its job starts a capture at once); any other kind replies `unsupported: …` |
| `app.panic` | `{message?}` | `"queued"`: panics on a new thread named `e2e-panic` (the app keeps running). The panic hook (owner decision D9) logs the redacted text and opens the error window (S-COM-04: Continue / Quit / Open log file); a test uses it to reach that window the way a bug would |
| `prompts.select` | `{title, message?, options: [{id, label}]}` | `{id}`: opens the select dialog (S-COM-05) as a product prompt would; test hook, nothing in the product asks it yet |
| `prompts.error` | `{message, details?, unhandled?, can_send_bug_report?, has_log_file?}` | `{id}`: opens the error window (S-COM-04); test hook |
| `prompts.result` | `{id}` of one of the two above | `{done, answer}`: `answer` is `{selected: <option id or null>}` for a select and `{action: "Continue"\|"Quit"\|"Ok"\|"OpenLog"\|"SendBugReport"}` for an error window, null until answered |

Environment switches read by the e2e build (`apps/desktop/src/e2e_fakes.rs`), besides those above: `SHAREX_E2E_FAKE_UPDATE` (the scripted
update feed as JSON `{check?, latestVersion?, isPreRelease?}`), `SHAREX_E2E_FAKE_CLOCK=1` (see `platform.fake.clock.advance`) and
`SHAREX_E2E_FAKE_SCROLL=1` (the scrolling capture scrolls a scripted 240 px page with a 6 px sticky footer, 15 px per scroll unit, in place of
the real window; the region is still picked on the overlay, as in `$TS` `fake-scroll.ts`).

Other `platform.fake.*` methods are not built yet and reply `error: "unsupported: …"`, never a silent success; they
need the fakes behind the `SHAREX_E2E_*` switches, which the cards that own them add (`apps/desktop/src/e2e_fakes.rs`).
A `app.settle` timeout names the busy windows, e.g. `still busy: ui (main), ui (file-exists)`.

`ui.*` calls queue egui input events and return after the pass that consumed them. Call `app.settle` before reading
the result of a click when the effect is asynchronous.
