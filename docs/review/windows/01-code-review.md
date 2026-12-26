# Windows code review

Date: 2026-12-26. Base commit: `e05ab748`. Scope: Windows only (macOS and Linux were not reviewed).

**How to read "Checked":** `source` = the quoted code was opened again and matches the claim; it was not reproduced at run time.
`review` = reported by a read-only review agent and not re-checked. What was fixed and tested is in [`05-summary.md`](05-summary.md).

## Can lose data or break a main feature

| # | What goes wrong on Windows | Evidence | Checked |
|---|---|---|---|
| W01 | A capture is not saved when the screenshot folder is on FAT32, exFAT or a share without hard links | `crates/platform/src/native/shell/files.rs:166` `let linked = fs::hard_link(&temp, path);` | source |
| W02 | Starting the app from Explorer opens a console window; closing it ends ShareX | `apps/desktop/src/main.rs` has no `windows_subsystem` attribute | source |
| W03 | Child programs (FFmpeg guard, PowerShell, `reg`, `taskkill`) would each open a console once W02 is fixed | `CREATE_NO_WINDOW` is set only at `shell/process.rs:227` | source |
| W04 | "Send to ShareX" from the browser does nothing: the host starts `ShareX.exe`, the build makes `sharex-desktop.exe` | `apps/native-host/src/lib.rs:20` | source |
| W05 | See-through overlays (record border, mouse highlighter) may be opaque black on DirectX 12 | `features/domain/recording/src/ui/window.rs:265` `.with_transparent(true)` | review, needs eyes on screen |
| W06 | A minimized main window is not brought back by the tray or a second start | `apps/desktop/src/app.rs:1756` sends only `Visible` and `Focus` | source |
| W07 | Win-key hotkeys are recorded without the Win key | `features/domain/workflows/src/ui/hotkey_render.rs:525` `meta: modifiers.mac_cmd,` | source |
| W08 | Print Screen may not be recordable (Windows sends only the key release) | same file, about line 512 | review |

## Wrong behaviour

| # | What goes wrong | Evidence | Checked |
|---|---|---|---|
| W09 | `%Desktop%`, `%MyPictures%` in folder settings stay as typed: Windows has no `HOME` | `apps/desktop/src/lib.rs:253` `env("HOME")` | source |
| W10 | Left click on the tray icon opens the menu and also runs the click action | `desktop/tray.rs` builder; `tray-icon` 0.27 default `menu_on_left_click: true`; click handled at `tray.rs:213` | source |
| W11 | One non-ASCII character in a policy value drops the whole registry hive | `shell/policy.rs:44` `String::from_utf8(output.stdout).ok()` | source |
| W12 | "Show in Explorer" reports failure (Explorer exits 1); paths with spaces may open the wrong folder | `shell/os.rs:121`, `shell/launcher.rs:20` | source |
| W13 | Two users or sessions share one single-instance pipe | `shell/single_instance.rs:182` `format!("sx-{}", self.id)` | source |
| W14 | `kill_tree` returns an error for a process that already ended | `shell/process.rs:328` | source |
| W15 | Long secrets may not fit in Credential Manager (2560 bytes) | `desktop/secure_store.rs:56` | review |
| W16 | Saving settings can fail while antivirus holds the target open | `shell/files.rs:155` | review |
| W17 | Toasts and small windows are misplaced with monitors of different scaling | `features/core/notifications/src/state.rs:158` | review, this machine has one monitor |
| W18 | A maximized window with an auto-hide taskbar may count as fullscreen (hotkeys suppressed) | `windows/inspector.rs:501` | review |

## Speed, resources, looks

| # | What | Evidence | Checked |
|---|---|---|---|
| W19 | Every sound starts PowerShell: late sound, extra memory | `shell/os.rs:137` `program: "powershell.exe"` | source |
| W20 | Wake-up while the window is hidden is delayed up to 100 ms | `vendor/ui-host-native/src/native/run.rs:405` | source, latency not measured |
| W21 | Vulkan, DX12 and GL drivers are probably all loaded | `vendor/ui-host-native/src/native/painter.rs:66` is Linux only | review |
| W22 | macOS Dock margin makes the Windows taskbar icon small; "Trash" instead of "Recycle Bin" | `apps/desktop/src/app.rs:807` | review |

## Not available on Windows (features, not bugs)

Run at login, shell context menu, Send To, file associations, browser-extension registration (`native/platform.rs:145`,
`apps/desktop/src/compose.rs:152` `if os != Os::Macos`), transparent window capture (`native/windows/capture.rs:164`),
process feed (`native/shell/process.rs:118` is Unix only). Adding these is new work and was not done.

## Test and measurement tooling

| # | What goes wrong on Windows | Evidence | Checked |
|---|---|---|---|
| T01 | `cargo fmt --all -- --check`, and so `cargo xtask ci`, fails: `The filename or extension is too long. (os error 206)` | run output, 2026-12-26 | reproduced |
| T02 | `cargo xtask resource` looks for the binary without `.exe` | `xtask/src/resource/mod.rs:233`, `all.rs:58` | source |
| T03 | `cargo xtask resource` has only a macOS sampler (`footprint`, `ps`, `top`) | `xtask/src/resource/sample.rs` `MacSampler` | source |
| T04 | E2E suites look for the fake FFmpeg without `.exe` | 7 files, e.g. `recording_bar.rs:29` | source |
| T05 | `tools_system_windows` imports `std::os::unix` without `cfg` | `tools_system_windows.rs:313` | source |
| T06 | E2E memory cases call `footprint`, `ps`, `lsof` | `crates/e2e-client/src/harness.rs:77`, `ui_lifecycle.rs:355` | review |
| T07 | `resource --check` passes when nothing was measured | `xtask/src/resource/report.rs` `skip ... not measured` | review |
| T08 | A test run while your own ShareX is open can hand arguments to it (shared pipe, see W13) | `apps/desktop/src/compose.rs:134` | source |
| T09 | Budget limits and baselines are macOS numbers | `xtask/budgets/imaging.toml` header | review |
| T10 | Commit `6f1119d1` is not in this clone, so `orig-check` and `trace` cannot pass | `git cat-file -t 6f1119d1` → `Not a valid object name` | reproduced |
