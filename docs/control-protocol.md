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

## Methods

Viewports are addressed by name (`viewport`, default `main`). Widgets are addressed by their stable accessibility id
(`s-…`, `sx_ui_kit::a11y`).

| Method | Args | Reply |
|---|---|---|
| `auth` | `{token}` | `"authenticated"` |
| `engine.commands` | – | list of `{id, feature, labelKey, shortcut, undoable, destructive, origins}` |
| `engine.execute` | `{id, params}` (origin `Control`) | the command output, or the command error |
| `state.inspect` | `{feature?, since?}` | `{version, slices, documents, active, blobs}`; `{version, slice}` with `feature`; `{unchanged: true, version}` when `since` is current |
| `ui.inspect` | `{viewport?}` | `{viewport, frame, settled, nodes: [{nodeId, id, role, label, value, toggled, bounds, enabled, selected, children}]}` |
| `ui.clickId` / `ui.clickText` | `{id}` / `{text}` | `"queued"`; error `no node with id …` when absent |
| `ui.click` | `{x, y}` | `"queued"` |
| `ui.hoverId` / `ui.hover` | `{id}` / `{x, y}` (moves the pointer, no click) | `"queued"` |
| `ui.blur` | – (the window loses the focus for one pass, then gets it back) | `"queued"` |
| `tray.menu` | – | `{items}`: the tray rows the app built (`id`, `label`, `enabled`, nested `children`) |
| `tray.pick` | `{id}` (chooses that row as a tray click would) | `"queued"` |
| `ui.drag` | `{from: {x, y}, to: {x, y}}` | `"queued"` |
| `ui.key` | `{key, modifiers?: ["ctrl","shift","alt","command","mac_cmd"]}` | `"queued"` |
| `ui.text` | `{text, id?}` (clicks `id` first to focus it) | `"queued"` |
| `ui.wheel` | `{x, y, dx?, dy}` | `"queued"` |
| `ui.resize` | `{width, height}` | `"ok"` |
| `ui.screenshot` | `{path?}` | `{width, height, png}` (base64 PNG; also written to `path`) |
| `app.settle` | `{timeout_ms?}` (default 5000) | `"ok"` when the engine and UI are idle; otherwise error `settle timed out; still busy: jobs, ui` |
| `app.quit` | `{force?}` | `{}`; the app exits 0 |

Answered by the desktop app's e2e extension (R5-19, `apps/desktop/src/e2e.rs`) with recording fakes for the clipboard,
the shell launcher and the sound player:

| Method | Params | Result |
|---|---|---|
| `platform.fake.clipboard.read` | `{}` | `{text, hasImage, imageSize: {width, height}, files}` |
| `platform.fake.shell.log` | `{}` | `[{kind: "url"\|"path"\|"reveal", target}]` |
| `platform.fake.sound.log` | `{}` | `["builtin:<name>"\|"file:<path>"]` |
| `platform.fake.hotkeys.list` | `{}` | `["Control+Shift+K", …]` the registered accelerators, as registered |
| `platform.fake.hotkeys.press` | `{accelerator}` | `{pressed}` presses the registered accelerator (false when none matches) |
| `app.reset` | `{}` | `"reset"`; clears the three recorders |

Other `platform.fake.*` methods are not built yet and reply `error: "unsupported: …"`, never a silent success; they
need the fakes behind the `SHAREX_E2E_*` switches, which the cards that own them add (`apps/desktop/src/e2e_fakes.rs`).
A `app.settle` timeout names the busy windows, e.g. `still busy: ui (main), ui (file-exists)`.

`ui.*` calls queue egui input events and return after the pass that consumed them. Call `app.settle` before reading
the result of a click when the effect is asynchronous.
