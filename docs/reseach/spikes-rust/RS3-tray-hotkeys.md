# RS3 · tray, global hotkeys, menus, single instance with eframe (card R0-12)

- **Card:** R0-12 · **Date:** 2026-11-27 · **Machine:** Apple-silicon arm64, macOS 27.2.1, Rust 1.100.0, eframe 0.37,
  tray-icon 0.27, muda, global-hotkey, interprocess; real logged-in console.
- **Code:** `spikes/rs3-shell-os/` (own workspace): `rs3_app`, `rs3_inject` (CGEvent keys/clicks), `bundle/Info.plist`.
- **Run:** `cd spikes/rs3-shell-os && cargo build --release`, bundle as `Rs3.app`, then drive with `rs3_inject`,
  `osascript` (System Events) and `open -a Rs3.app <file>`. Events are logged to `$RS3_DIR/rs3-events.log`.

## Results (macOS)

| Area | Result | Verdict |
|---|---|---|
| Hotkey registration | per-binding result returned; duplicate in one manager: `AlreadyRegistered`; a second process on the same keys: "already registered" for every binding (cross-process conflict detected); Cmd+Space and bare F12 register fine (system shortcuts not reported as conflicts) | PASS |
| Hotkey firing | Pressed and Released events arrive with real keystrokes (osascript `key code`, CGEvent) | PASS |
| Tray | left click toggles window; right click opens menu with submenus; with `menu_on_left_click(false)` Click Down/Up events arrive; rect valid only after creation (bogus `(0,1440,h=0)` at creation, 38x30 at (1901,0) later) | PASS |
| App menu (muda `init_for_nsapp`) | File > Show window delivered a `menu` event | PASS |
| Dock icon toggle (Accessory to Regular at run time) | works via objc2-app-kit | PASS |
| Dock menu | not in winit 0.30: patched `applicationDockMenu:` onto `WinitApplicationDelegate` with `class_addMethod`; both items shown and verified | PASS (hack) |
| Open document (warm) | `application:openURLs:` patched the same way; delivered | PASS (hack) |
| Open document (cold launch) | **lost**: the patch is applied inside the eframe creator, after launch | FAIL |
| URL scheme `rs3spike://` | not delivered through `openURLs`; needs an `NSAppleEventManager` kAEGetURL handler | FAIL |
| Single instance | local socket `$RS3_DIR/rs3.sock`; argv forwarded as JSON and acked, second process exits 0; stale socket after `kill -9` recovered | PASS |

## Decision

- Use `tray-icon` + `muda` + `global-hotkey` + `interprocess` (all four worked); tray and menus must be created on the
  main thread after the event loop starts; hotkey registration result is surfaced per binding (maps to the
  `HotkeyConflict` UI).
- Dock menu / open-document need the objc patch above; **cold-launch open-document and URL schemes need an early
  `NSApplication` hook (event_loop_builder) plus AppleEvent handlers: open item for R5 shell cards, not solved here.**
- winit 0.30.13 has no open-document or dock-menu hook (grep-confirmed).

## NOT VERIFIED

| Item | Command / reason |
|---|---|
| Windows tray (double click, balloon), RegisterHotKey conflicts | `cargo run --release --bin rs3_app` on Windows |
| Linux GTK/AppIndicator tray, X11 hotkeys, Wayland GlobalShortcuts portal | `cargo run --release --bin rs3_app` in a GNOME/KDE session |
| macOS tray double/middle click | not exercised (no DoubleClick event is expected on macOS) |
| Cold-launch document fix | `open -a Rs3.app /path/file.txt` after quitting the app; expected to log the file |
