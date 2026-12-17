# UI parity fix: running report (convention §17.2)

One section per finished card, newest last. Every claim cites a log in `logs/` (real command output). Verdicts: PASS /
FAIL / NOT VERIFIED. Status of every plan item: `STATUS.md`.

Machine of all runs: Mac, macOS 27.3, display scale 1.0 (every sidecar says `scale: 1.0`), screen unlocked, no other windows
on top during the e2e runs. Date 2026-12-15/16.

---

## P-1 · Reference folder `docs/old_screenshot` and the scale from the capture

**Criteria (plan P-1, "Expected result")**: (1) `cargo xtask parity` on a clean `target/` reads
`docs/old_screenshot/<id>.<theme>.png`, no manual copying; (2) the scale is the value written by the capture, never inferred
from the picture size; (3) `docs/old_screenshot/README.md` says where the pictures come from, that digits are masked, that the
folder is the truth, and which 132 files differ from the pinned set.

| Test id | Kind | What it proves | Red run | Green run |
|---|---|---|---|---|
| UI-P-1-01 | xtask unit | a 100x50 picture in `docs/old_screenshot/` is reported as 100x50 (no `target/parity/electron`, no git) | `logs/P-1-red.txt`: `the reference folder is read: "no Electron baseline s-test-01.dark.png in 6f1119d1"` | `logs/P-1-green-xtask.txt`: ok |
| UI-P-1-02 | xtask unit | sidecar `scale: 1` + a Rust picture twice the old size = size mismatch (100x50 vs 200x100), not halved | `logs/P-1-red.txt`: same panic | `logs/P-1-green-xtask.txt`: ok |
| UI-P-1-03 | **e2e on the real app** | `ui.screenshot` and `app.windowshot` replies carry `scale`; main window resized to 777x555 points gives a picture whose size / scale = 777x555 | `logs/P-1-red-e2e.txt`: `ui.screenshot says its scale` (no `scale` in the reply) | `logs/P-1-green-e2e.txt`: ok |
| UI-P-1-04 | unit | `scaled_png` returns the stated scale; a reply without or with zero scale is an error | none: written together with the function (the red proof for the behaviour is UI-P-1-03) | `logs/P-1-gates.txt` (10 passed in `sx-e2e-client`) |

Changes to existing tests (listed because the rules forbid silent edits): in `xtask/src/parity.rs` the test
`r4_measure_one_compares_the_rust_picture_with_the_electron_picture` now writes its old picture to `docs/old_screenshot/` of the
temp workspace instead of `target/parity/electron/` (the folder is no longer the input); its assertions are unchanged. In
`crates/e2e-client/src/parity.rs` the test `scale_is_two_only_when_the_picture_is_twice_the_content` and the assertion
`extent_of(..)` were removed together with the functions `detect_scale` and `extent_of`: the plan step says "delete the
size-based guess". My first version of UI-P-1-03 compared the picture width with the widest element (892 pt for a 900 pt window);
that ground truth was wrong (the window has a margin), so I changed it to a size the test chooses (`ui.resize` 777x555). The
product code was not changed to make that pass.

**Edge cases run**: missing scale (UI-P-1-04), zero scale (UI-P-1-04), no `png` (UI-P-1-04), 2x-sized picture with scale 1
(UI-P-1-02), a reference folder with no picture for the id (`electron_picture` returns `no old picture <path>`; covered by the
code path, not by a separate test).

**Plan "Verify" steps**
- `cargo test -p xtask`: 103 passed, 0 failed (`logs/P-1-gates.txt`).
- Delete `target/parity/electron` and the report, then `cargo xtask parity --ids s-cap-02,...`: `s-cap-02 dark electron [300, 200]`
  (`logs/P-1-verify-parity.txt`). PASS.
- Full real run on the unchanged-by-P-1 UI: `cargo xtask e2e --suite layout_parity` = 68 passed, 0 failed, 9 min 23 s
  (`logs/P-1-layout-parity-run.txt`); every sidecar has `scale: 1.0` (written by the app). `cargo xtask parity`: 286 pictures
  measured (`logs/P-1-parity-full.txt`): 5 size ok + layout ok, 5 size ok + layout close, 180 size ok + layout differs,
  50 size differs, 36 element not cropped, 10 not captured.
- "the four scale-guess states are no longer 'size differs' for that reason": `s-tool-07` (1180x760) and `s-tool-12`
  (900x650) are now `size_ok: true`. `s-cap-03` (900x650 vs old 900x618) and `s-tool-02` (680x640 vs old 680x520) still
  differ, for real size reasons that are P-4 items (group B and group A), not for the scale guess.

**Gates**: `cargo fmt --all -- --check` ok; `cargo xtask comments` ok; `cargo clippy -p xtask -p sx-e2e-client -p sx-control
--all-targets -D warnings` ok (after replacing a 4-tuple by a struct, `type_complexity`); `cargo clippy -p sharex-desktop
--all-targets --features e2e -D warnings` ok.

**Verdict: PASS.**

**NOT VERIFIED**
- A 2x (Retina) display: this Mac reports scale 1.0, so UI-P-1-03 cannot distinguish a true pixels-per-point from a constant 1.0
  here. Command on a Retina Mac: `cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- ui_p_1_03`.
- `cargo xtask trace --card UI-P-1` prints `trace (card, unit): 0 ids checked, 0 with gaps`: trace only knows `$TS` ids owned by
  a Ports line, and the plan's `UI-*` cards are in no Ports line, so the command checks nothing for any UI card.
- `cargo xtask ci` was not run for this card (it runs the whole workspace and every e2e suite); it is run once at the end of the
  session (see the last section).

---

## P-2 · Reliable window pictures and element crops (D7: window server picture of the app's own window)

**Criteria (plan P-2, "Expected result")**: `app.windowshot` of any window returns that window's pixels at its size (never
wallpaper, never another app); a card-only state returns the card; asking for a window that is not on screen returns an error.
Decision D7 (approved): the window-server picture of one window, e2e path only, behind a `crates/platform` trait.

**What changed**
- `crates/platform`: new `ScreenCapturer::capture_own_window(&OwnWindowRequest)` (default `Unsupported`, so other OSes keep the
  screen crop); macOS implementation with `CGWindowListCreateImage` for the window number found through the window server
  (`pick_own_window`); the cursor decorator `WithCursor` forwards it.
- `apps/desktop/src/e2e.rs` `window_shot`: takes the window's own pixels, crops the content rectangle out of them, **returns an
  error when the picture is not the window's size** (±2 px) instead of a picture; the old screen crop runs only when the OS says
  `Unsupported`. The reply now also carries `outer` (the window's rectangle on screen, points).
- `crates/ui-kit` `show_modal` + `a11y::set_bounds`: the dialog node now carries the card's rectangle. **Plan claim corrected:**
  P-2 step 4 says "every overlay root already publishes bounds in `ui.inspect`"; the real app says otherwise
  (`s-ed-03` bounds `[None, None, None, None]`, kit test red `the card spans NaN to NaN`).
- `docs/control-protocol.md`: `app.windowshot` documented (it was not).

| Test id | Kind | What it proves | Red | Green |
|---|---|---|---|---|
| UI-P-2-01 | e2e, real app | each of `ruler`, `scrolling-capture`, `remote-storage`, `viewer`, `print-options`, `quick-task-editor` is resized to 800x520 points and its picture is exactly that size x scale, < 20 % wallpaper blue | `logs/P-2-red.txt`: failed at `print-options: no window picture: wrong data size, expected 1609600 got 1612000` (the old crop cannot return a window at the display edge); the other five passed on the old path on a clean desktop | `logs/P-2-green.txt` ok |
| UI-P-2-02 | e2e, real app + a second process | a magenta window of another process placed over the About window (level above anything the app can set) is not in the About picture (< 1 % magenta) and the size is unchanged | `logs/P-2-red.txt`: **`100 % of the picture is the covering window`** | ok |
| UI-P-2-03 | e2e, real app | the New image dialog of the editor, cropped with `Shot::element("editor", "s-ed-03")`, is as large as its `ui.inspect` bounds | terminal output of the run: `` `s-ed-03` has no bounds in `editor` `` (same cause as UI-P-2-05; not saved to a log) | ok |
| UI-P-2-04 | e2e, real app | `app.windowshot` of a window that does not exist is an error | passed on the old path too: it is a guard that must stay true, not proof of the change | ok |
| UI-P-2-05 | kit (kittest) | the dialog node has the card rectangle (x 180..620 for a 440 card in an 800 window) | `logs/P-2-red-kit.txt`: `the card spans NaN to NaN` | `logs/P-2-green-kit.txt` ok (154 + 10 + 19 + 2 + 2 kit tests green) |
| UI-P-2-06 | platform unit | the own window is the one of this process at the asked rectangle; titled one wins; ±2 pt | none: written together with `pick_own_window` (pure matcher) | ok (`logs/P-2-gates.txt`) |

Test-setup mistakes I made and fixed (not product changes): UI-P-2-01 first compared the picture with a "root element" bounds;
`scrolling-capture` has no root node and the ruler's root is a whole display, so I switched to a size the test sets with
`ui.resize`. UI-P-2-03 first used `click_id` without the editor viewport and clicked before the button existed.

**Plan "Verify"**: `cargo xtask e2e --suite layout_parity`: **72 passed, 0 failed** (68 + 4 new; `logs/P-2-layout-parity-run.txt`).
I looked at a real picture of the About window taken by the new call: 920x540, no title bar, no wallpaper
(`scratchpad/p2-about.png`, viewed). Its two bottom corners are transparent pixels (the window's rounded corners, 178 px with
alpha 0); the old crop had the desktop there.

**Comparison with the P-1 table** (`logs/P-2-parity-full.txt`): 3 size-ok + layout-ok (was 5), 6 close (was 5), 169 layout differs
(was 180), 62 size differs (was 50). Explained, not hidden:
- **The display changed during the session.** `system_profiler SPDisplaysDataType` now lists one display, 1080 x 1920 (the review
  machine had 2560 x 1440 + the portrait one). Windows wider than 1080 are clamped to 1080 by the OS, so 8 ids changed size
  (`s-cu-01` 1120, `s-dest-01` 1100, `s-hist-01` 1300, `s-hist-02` 1100, `s-tool-03` 1180, `s-tool-04` 1180, `s-tool-05` 1220,
  `s-tool-07` 1180 became 1080 wide) and the ruler window is the whole 1080x1920 display. The new call reports this
  (`own_window_content` would have refused a picture of another size than the window says; the windows really are 1080 wide).
  This is the memory note "1080-wide portrait display fails wide-window E2E". **The size column of these ids cannot be judged
  on this machine until a 2560 x 1440 display is back.**
- `s-set-01-print` (light) and `s-tool-28` (light) went from `layout ok` to `layout differs`. I diffed the two pictures of
  `s-set-01-print` (`scratchpad/p2-diff-print-light.png`): the layout is identical; the 3,614 differing pixels are glyph edges
  (different font smoothing between the screen crop and the window server's own render). The tool is sensitive at its threshold;
  it is not a layout change. I did not change the tool or the thresholds.

**Gates**: fmt ok, `cargo xtask comments` ok, clippy `-D warnings` on `sx-platform sx-ui-kit sx-e2e-client sx-control xtask` and
`sharex-desktop --features e2e` ok, all tests of those crates green (`logs/P-2-gates.txt`).

**Verdict: PARTIAL.** The mechanism (the first three criteria and D7) is PASS. The plan's "Done when" also asks that the 18 element
states and the 5 "not captured" states have a picture and a tool verdict; that needs their openers (P-3) and hooks (P-5), so it is
tracked there, not claimed here.

**NOT VERIFIED**
- Windows and Linux (the default `Unsupported` keeps the old crop; not run).
- A window covered by an *app other than a magenta test window*, and a window partly off the display, were not run; the covered
  case is proven for the helper window only. Command: `cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- ui_p_2_02`.
- `s-pin-02` (pin off the display): not retried; F-15.
- A 2x display (scale stays 1.0 here) and the 2560 x 1440 layout (see above).
- `CGWindowListCreateImage` is deprecated by Apple (ADR 0008 already accepts that for the display grab); it works on this
  macOS 27.3. Not tried on another macOS version.

---

## P-3 · Same state as the old picture (openers and test data)

**Criteria (plan P-3)**: for each row of the plan's table the Rust opener must reach the state the old picture shows, so that
`cargo xtask parity` compares the same screen. Each opener is in `apps/desktop/tests/e2e/layout_parity.rs` (`states!` table), its
inventory row in `layout_parity/states.json`. The payloads were taken from `driver/` and ported to Rust (no Python kept).

| Plan row | Result | Evidence |
|---|---|---|
| `s-set-02` Task page of a workflow | **DONE** | `open_workflow_task_page` (Hotkey settings > reset > row 0 > Edit); UI-P-3-01 red `no t-task row: this is the Default window` (`logs/P-3-red-01.txt`) then green. Picture: Task page, nav row "Task" selected, like the old one. |
| `s-set-02-general` / `-upload` / `-tools` | opener **DONE**; the Rust *page* is different | the opener now opens the workflow window and clicks `t-general` / `t-upload` / `t-tools`. The picture still shows the first child page (Notifications, File naming, Image editor): the Rust workflow window has no separate General / Upload / Tools page with its "Override … settings" card. That is **F-7**, not an opener problem (`states.json` notes it). |
| `s-set-01-theme` follow-system ticked | **BLOCKED** | Two attempts. (1) Tick `ThemeOptions.UseSystemTheme` after the capture's theme switch: the box is ticked (`toggled == "True"`) but dark and light pictures are identical, mean brightness 243 each (`logs/P-3-red-01-theme.txt`): with the setting on the OS appearance decides (this Mac is light), and `capture` needs the setting off to force a theme. (2) Needs a hook that sets the app theme while the setting is ticked (a new control command that no plan card names) or changing this Mac's appearance; I did neither. Code of attempt 1 reverted. **Needs an owner decision.** |
| `s-shell-09` strip `[RectangleRegion, PrintScreen]` | **DONE** | `open_actions_strip` sets `ActionsToolbarList`; UI-P-3-02: the strip has exactly `s-at-job-RectangleRegion`, `s-at-job-PrintScreen`. Red by construction: the default list has six entries (`libs/config/src/generated.rs:176`). |
| `s-shell-08`, `s-com-10` toast text | **DONE** | `open_toast`: `notifications.show_tip` with the old text, 60 s, no fade. UI-P-3-02 checks the `toast` window and root `s-shell-08`; the text is not in the accessibility tree, so I checked it on the picture. |
| `s-fx-01` Visual preset, Canvas, no menu | **DONE** | `open_effects_window`; UI-P-3-03 red against the old state (`reset_presets` + `open_tool`): preset name `""` vs `"Visual"` (`logs/P-3-red-03.txt`), green after. Not the same: the Rust window has no built-in cube sample (flat 720x480). |
| `s-ed-07a` Alpha dialog | **DONE** | `open_editor_alpha_dialog`, picture = the dialog (element crop; works because of the P-2 kit fix). UI-P-3-03 asserts the dialog bounds are a 300..500 px wide box. |
| `s-new-03` wizard step 2 | **DONE** | `open_import_wizard`; UI-P-3-03: `s-import-item-settings` present, `s-import-browse` absent. |
| `s-new-04` import report | **DONE** (opener) | `open_import_report`; UI-P-3-03: window `import-report` has "Import report" and "Copy report". The Rust report lacks the "Inert on this machine" and "Accounts to reconnect" sections: **F-6**. |
| `s-tool-21` directory indexer | **DONE** | `open_directory_indexer` (`tools.indexer.open`). First try used `engine.execute` as the *method* of `trigger_job` (`unknown command engine.execute`); fixed to the command id. |
| `s-dest-02` OAuth listener | **DONE** | `open_oauth_listener` (the e2e app stubs the browser); UI-P-3-04 red: without the registration `Timed out waiting for the oauth-listener window` (`logs/P-3-red-04.txt`), green with it. |
| `s-dest-05` response window | **DONE** | `open_response_window` (mock host, `FileUpload`, `tasks.show_response`); UI-P-3-05 red: without Show response `no tree yet for response` (`logs/P-3-red-05.txt`), green. My first red attempt did not take effect (the patch text did not match) and passed, so I redid it; the destination settings I had copied from the driver were **not needed** and I removed them. The URL shows the run's port; the old one masks digits. |
| `s-dest-07` remote storage listing | **DONE** | `open_remote_listing`: a real `sshd` (kept in `SFTP_HOSTS`, stopped by `run_state`; `pgrep sshd` empty after), folder `up` with `old/` and empty `b.png`. UI-P-3-04 asserts the entries and the status line "1 file(s), 1 folder(s) • 0 B". |
| `s-ed-02` start screen | **NOT STARTED** | needs the start-screen overlay (F-11). |
| `s-com-05` select dialog | **NOT STARTED** | needs F-1 and the P-5 hook `prompts.select`. |
| `s-new-06` ffmpeg-missing | **NOT STARTED** | needs the `noffmpeg` launch (P-5). |
| `s-rec-03` ffmpeg options, no devices | **NOT STARTED** | needs fake devices emptied (a P-5 hook): the Mock launch lists five devices from `FakeMediaDevices`. |
| element states `s-set-02a-d`, `s-set-01a`, `s-fx-02/03` | **NOT STARTED** | openers not written; the crop mechanism (P-2) is ready. |
| digits (`SHAREX_E2E_FAKE_CLOCK`) | **NOT STARTED** | P-5 hook. |

Tests: `ui_p_3_01..05` in `layout_parity.rs`. All five green together: `logs/P-3-green-all.txt` (`5 passed; 0 failed`).

**Verdict: PARTIAL.** 12 of the 18 table rows have an opener that reaches the old state; 1 BLOCKED (decision needed); 5 not started
(`s-ed-02`, `s-com-05`, `s-new-06`, `s-rec-03`, the element states) because they depend on F-1, F-11 or the P-5 hooks; the digits hook is a separate P-5 item. **NOT VERIFIED**: the pictures were compared by eye (old | Rust composites
in the scratchpad) for each new state; the measured verdicts come with the full `cargo xtask parity` run at the end.

---

## P-4 · Window sizes (groups A, B, C)

**Criteria (plan P-4)**: group A: `kinds.rs` opens each window at the `$TS` default, asserted by the size-table test with the `$TS`
value (not the Rust value); group B: Rust keeps the `$TS` default and the harness resizes before the shot (D1); group C: D1 says the
same.

**Evidence that the `$TS` numbers are the ones I used** (read from the pinned source `git show 6f1119d1:…`): print options 470×420
(`index.ts:951`), onboarding 640×560 (`index.ts:204`), pin startup 560×360 (`pin-windows.ts:73`), image splitter 680×520, color
picker 790×600, mouse highlighter 620×820, borderless window 580×520, OCR language packs 620×560 (all `video-tools-windows.ts`),
file-exists 580×540 (`dialogs.ts:99`).

**Group A** (`crates/shell/src/kinds.rs`): nine kinds changed. Test `ui_p_4_01_the_windows_open_at_the_ts_default_size`
(`crates/shell/tests/window_sizes.rs`): red first `print-options: default size left: Some((470.0, 360.0)) right: Some((470.0, 420.0))`
(`logs/P-4-red-01.txt`), green after the change; all of `sx-shell` green (`logs/P-4-green-shell.txt`: 121 tests in 7 files, 61 of them in `window_sizes.rs`). No other test or
e2e case depended on the old sizes (grep).
- **Two rows of group A are NOT done here, on purpose**: the select dialog (`s-com-05`, `parser-select` 300×238 -> 480×360) and the
  FFmpeg-missing prompt (`s-new-06`, `downloader` 560×310 -> a new kind `ffmpeg-missing` 520×320) need a new window kind and its
  view, so they belong to F-1 and S-11, not to a size edit.
- The OCR language packs window (`s-new-09`) was listed under group C "not settled"; the `$TS` default is 620×560 = the old picture, so
  it is settled and I changed it with group A.
- Mouse highlighter is now 620×820 as in `$TS`; the window has no form yet (F-10), so it has empty space until F-10.

**Groups B and C** (`layout_parity.rs` `at_size`, called by the states): scrolling capture 900×618, auto capture 460×498,
destination settings 1000×700, custom uploaders 1000×700, import wizard 560×464, import report 560×648. Evidence: the Rust
picture size equals the old one for all ten states, both themes: `cargo xtask parity --ids …` printed `20 size ok, layout
differs` (`logs/P-4-parity-ids.txt`).
- **Not done (stay with their S-step)**: toast 400×68 and OAuth listener 500×196 are design changes (K-1/K-6, not a resize);
  recording bar and setup bar and the actions strip: their old pictures are content-sized transparent windows, no resize would be
  honest; quick-task menu: content-sized; quick-task editor (`s-shell-13`) has no opener yet.
- **Wide windows on this machine**: the display now is one 1080×1920 screen, so windows wider than 1080 (history 1300, tool
  windows 1180/1220, …) are clamped by macOS and cannot match the old width here. **NOT VERIFIED** until a 2560×1440 display is
  back. Command: `cargo xtask e2e --suite layout_parity && cargo xtask parity`.

**Verdict: PARTIAL.** Group A: 9 of 11 rows DONE (2 moved to F-1 / S-11 with the reason above). Group B/C: 6 resizes DONE, 5 listed with a reason.

---

## P-5 · Hooks to reach states (first part: the prompt hooks)

**Criteria (plan P-5, row "prompts")**: a control-channel call opens the select dialog and the error window and returns what the
user answered, so the e2e suite can open `s-com-05` and `s-com-04` (they have no other opener).

**What was added** (`apps/desktop/src/e2e.rs`, `app.rs`, `lib.rs`, rows in `docs/control-protocol.md`; e2e feature only):
- `prompts.select {title, message?, options:[{id,label}]}` opens the select dialog; `prompts.error {message, details?, unhandled?,
  can_send_bug_report?, has_log_file?}` opens the error window; `prompts.result {id}` returns `{done, answer}`
  (`{"selected": id|null}` for a select, `{"action": "Continue"|…}` for an error).
- The hook is a `PromptHook` shared with the app and a `PromptPump` the frame loop runs: the same path the real shell uses
  (`Shell::prompt`), so the window that opens is the real window.

**Test** `ui_p_5_01_the_prompt_hooks_open_the_select_and_error_dialogs_and_return_the_answer` (spec: the plan's P-5 row):
select opens root `s-com-05` in viewport `dialog`; clicking `s-com-05-opt-1` gives `{"selected":"b"}`; Escape gives
`{"selected":null}`; the error window opens root `s-com-04` and `s-com-04-continue` gives `{"action":"Continue"}`.
- Red first (`logs/P-5-red-01.txt`): `prompts.select: "unknown method prompts.select"`.
- Green (`logs/P-5-green-01.txt`): `test … ok`, `test result: ok. 1 passed; 0 failed`.
- `cargo xtask comments` ok, `cargo clippy -p sharex-desktop --all-targets --features e2e -- -D warnings` clean and without the e2e
  feature clean.

**Not done (still P-5)**: `SHAREX_E2E_FAKE_UPDATE/CLOCK/SCROLL` consumption (with F-3), editor `bb-print` (F-4), scroll-border opener,
pin-onto-display hook (F-15), `noffmpeg` launch (S-11), fake-devices-empty hook (`s-rec-03`).

**Verdict: PARTIAL.** The prompt hooks are DONE and tested; 6 other rows of the P-5 table are NOT STARTED.

---

## K-1 · Window dialog frame

**Criteria (plan K-1, tests a-e)**: (a) head = 18+44+6 px with a 44×44 tile; (b) footer is a 1 px line, buttons 34 px high, the right
edge 20 px from the window edge, pinned to the bottom; (c) a body taller than the window scrolls and the footer stays visible;
(d) Escape cancels only when `dismissable`; (e) a freshly opened dialog has no focus ring pixels at rest.

**What was added**: `crates/ui-kit/src/widgets/dialog_window.rs` (`DialogWindowSpec`, `dialog_window`): `window_frame` (focus, Tab trap,
Escape) + the overlay card's head, body and footer, filling the window. The three parts of `overlay_card.rs` are now `pub(super)`
(`render_head`, `render_body` with a `fill` flag, `render_foot` with a `rounded` flag; the card draws exactly as before).
`footer_buttons` (in `confirm.rs`, exported) is the footer's right-to-left button row: the list is in screen order, the primary
answer last, the named button takes the focus on open; `confirm_dialog` uses it too. Buttons and icon buttons now draw the focus ring
only after a key press (`look::get_button_interaction`, `:focus-visible`); fields, toggles, sliders and option cards are unchanged.

**Tests** (`crates/ui-kit/tests/dialog_window.rs`, kittest, 480×360 window; tag `UI-K-1-01..05`):
- `UI-K-1-01` title left edge = 78 px, centred on the tile; first body line 20 px from the left, at 80 px from the top. `UI-K-1-02` buttons
  `height-46 .. height-12`, right edge `width-20`, 8 px apart. `UI-K-1-03` 60 lines in a 300 px window: the footer buttons stay inside the window.
  `UI-K-1-04` Escape cancels when dismissable, not otherwise. `UI-K-1-05` the default button has the focus (AccessKit `is_focused`) and
  no 2 px accent ring is painted; after a Tab press one ring is painted.
- Red first: no widget (`logs/K-1-red.txt`: `unresolved imports … DialogWindowSpec … dialog_window`); for `UI-K-1-05`
  (`logs/K-1-red-ring.txt`): `a focus ring is painted at rest / left: 1 / right: 0`.
- Green: `logs/K-1-green-ring.txt` (5 passed, 0 failed); all of `sx-ui-kit` green (154 + 10 + 5 + 19 + 2 + 2 tests).
- Break-it check (`logs/K-1-mutation.txt`): side padding 20 -> 24 and footer padding 12 -> 16 in `overlay_card.rs` made `UI-K-1-01`
  and `UI-K-1-02` FAIL (2 passed, 2 failed); file restored afterwards.
- `cargo xtask comments` ok, `cargo clippy -p sx-ui-kit --all-targets -- -D warnings` clean.

**NOT VERIFIED**: the pictures of the real windows (S-01 uses the widget); the ring check reads the painted shapes, not pixels
(kittest here has no renderer). Tab-order and the ring in the running app: checked when S-01 puts the widget in the windows.

**Verdict: DONE for the widget** (tests a-e and the button-order helper); the screens that use it belong to F-1/F-2 and S-01.

**Addendum (needed by F-1 and S-01, same card)**: `dialog_window` has a footer-less form (`footer: false`, `UI-K-1-06`), an optional head
(`head: Option<DialogHead>`: wrapped text, optional subtitle, optional tile; the head grows with its text and its text column is centred on the
tile) and publishes the window rectangle on its root node. Tests `UI-K-1-07` (no head: the body starts 12 px from the top), `-08` (no tile:
text at the 20 px padding), `-09` (a four-line text wraps inside the padding and pushes the body down) are in `crates/ui-kit/tests/dialog_window.rs`
(9 tests, all pass; `logs/K-1-run-head.txt`). The title-centring bug the first version had (`title [[86 26] - [178.3 50]]`, 10 px too high) was found
by `UI-K-1-01` and fixed by measuring the column first (`get_column_offset`).

---

## K-2 · Buttons

**Criteria (plan K-2)**: prove the existing variants match the CSS and add only what is missing: a full-width button (the select
dialog needs three).

**Evidence per criterion**
- Full width (`.btn.block`): `button_min_width` already stretches a button but drew its label at the left. Test `UI-K-2-01`
  (`crates/ui-kit/tests/kit_parity.rs`): a 460 px button is 34 px high and its label's middle is the button's middle. Red first:
  `label middle 40.859375 button middle 238` (`logs/K-2-red-01.txt`). Fix: the label is centred (`mod.rs`); a button that hugs its
  text is unchanged (its label already is in the middle). The only other caller that stretches buttons is the parser select
  (`s-dest-06`), where the old picture also has centred labels. All of `sx-ui-kit` green afterwards.
- Danger tints: `UI-K-2-02` (`widgets/tests.rs`): text = error colour, fill alpha 36 (14 %), border alpha 115 (45 %), hover fill alpha 61
  (24 %). It **passes without a change** (it is a control: the variant already matched the CSS), as the plan says "fix only the variants
  whose test fails".
- Size 34, small 28, icon gap and key cap after the label, padding: already covered by existing tests that pass
  (`buttons.rs` `the_parts_follow_each_other_with_the_button_gap`, `the_small_button_has_its_own_metrics`, `widgets/tests.rs`
  `small_button_width_counts_the_border` and `get_metrics`). I did not write duplicate cases `UI-K-2-03..06`.

**Verdict: DONE.** NOT VERIFIED: the variants in the running app, screen by screen (S-01..S-12 take variants and icons from the tables).

---

## F-1 · Select dialog (`s-com-05`)

**Criteria (plan F-1, spec = `$TS packages/ui-dom/src/dialogs/select-box.tsx`, window 480×360 `dialogs.ts:95`)**: a windowed dialog with the
`list` tile and the request's title in a head; an optional muted message; one full-width button per option; the first has the focus;
Esc answers "dismissed"; no message node without a message; the picture equals `docs/old_screenshot/s-com-05.*.png`.

**What changed**: `crates/shell/src/prompts_view.rs` (`render_select_window` = `dialog_window` with `Icon::List`, `footer: false`;
`render_select_body` = muted message + full-width buttons, 6 px apart; `render_choice` now takes `(focus, primary)` separately so the
first option has the focus without being drawn as the accent button); `crates/shell/src/prompts.rs` (`PromptKind::default_size`: the
select kind opens 480×360, other kinds unchanged); `crates/ui-kit/src/widgets/dialog_window.rs` (`footer: bool`, the root node
publishes the window's rectangle) with `UI-K-1-06`; test opener `open_select_dialog` + the `s-com-05` row of `states.json`.

**Tests, red first, then green**
- `UI-F-1-05` (`crates/shell/tests/window_sizes.rs`, spec 480×360): red `left: Some((480.0, 220.0)) right: Some((480.0, 360.0))`
  (`logs/F-1-red-05.txt`); green: all of `sx-shell` (122 tests in 7 files) pass (`logs/F-1-green-shell.txt`).
- `UI-F-1-01` + `UI-F-1-04` (e2e `ui_f_1_01_…`, real app, `prompts.select` hook): window 480×360, title "Choose a preset" and the message node in the
  tree, three buttons each 440 px wide (= body) starting 20 px from the left and stacked, focus on `s-com-05-opt-0`, no message node
  without a message. Red first: `the root's bounds` (the window root published none) (`logs/F-1-red-01.txt`); green:
  `logs/F-1-green-01.txt` (2 passed with UI-P-5-01, which also covers `UI-F-1-02` option click answers `{"selected":"b"}` and `UI-F-1-03`
  Esc answers `{"selected":null}`).
- Break-it (`logs/F-1-mutation.txt`): options drawn with width 0 -> `button 0 is 65.75 wide` FAIL; restored.
- `UI-K-1-06` (kit): a dialog without a footer paints no 59 px band and no buttons; break-it (footer always drawn) FAILS with
  `a footer band is painted left: 1` (`logs/K-1-mutation-nofooter.txt`).

**Picture** (`cargo xtask parity --ids s-com-05`, `logs/F-1-parity.txt`): `2 size ok, layout close` (both themes). Sheets:
`evidence/s-com-05.dark.jpg`, `evidence/s-com-05.light.jpg` (old left, Rust right). Rows are within 1 px (`rows_worst_offset -1`, before the 18 px
body line it was -3). The tool still lists two rows (the "Beta" and "Gamma" labels) that it finds in Rust and not in the old picture; the
labels sit at the same place and size by eye, so I read it as a glyph-contrast difference (type weight, K-6), not a layout difference.
The Rust window picture also has rounded bottom corners (the OS window), the old one is square.

**Verdict: PARTIAL.** Behaviour DONE (tests green). The plan's "done when" says `ok` in both themes; the tool says `close`, so by the plan's
own rule this is not `ok` yet. NOT VERIFIED: `cargo xtask trace --card UI-F-1` (UI cards are in no Ports line).

---

## F-2 · Raise the error window (`s-com-04`, owner decision D9)

**Criteria (plan F-2; spec = `$TS apps/desktop/src/main/error-reporter.ts` + `e2e/common-dialogs.test.ts` F-UI-20)**: an unhandled error opens the
error window with the redacted message and details; unhandled = Continue + Quit (no OK), *Open log file* only when the log exists;
*Open log file* hands the monthly log to the OS and keeps the window; *Continue* closes it and the app lives; *Quit* quits; a report that
arrives while the window is open is only logged. D9 (approved): the trigger is a **panic hook**.

**What changed**: `apps/desktop/src/error_reporter.rs` (new): `install_panic_hook` (redacts, logs `Unhandled exception: …`, queues; the previous hook
still runs), `ErrorReporter::pump` (UI thread: shows the window, reads the answer; `get_error_step`: Open log -> show the log and ask again,
Quit -> log "ShareX closing. Reason: Unhandled exception." and quit, Continue / closed -> go on); `Logger::current_file`; wiring in `lib.rs` /
`app.rs`; e2e-only `app.panic` (`docs/control-protocol.md`) which raises a real panic on a new thread.

**Tests**: the `$TS` case F-UI-20 ported to `apps/desktop/tests/e2e/common_dialogs.rs` (2 tests, tags `F-UI-20`, `UI-F-2-01..04`) + 2 unit tests in
`error_reporter.rs`. Red first: `app.panic: "unknown method app.panic"` (`logs/F-2-red-01.txt`). Green: `logs/F-2-run-1.txt` (2 passed), unit
`logs/F-2-unit.txt` (2 passed), official command `cargo xtask e2e --suite common_dialogs` -> `1 suite(s), 2 result(s)` (`logs/F-2-green-e2e.txt`),
`E2E-REPORT.md` rows replaced (the two "Ignored" rows are now real cases).
- Break-it (`logs/F-2-mutation.txt`), each restored afterwards: no redaction -> `the message shows the secret: boom e2e token=secret-value-123`;
  Quit mapped to Continue -> `the app is still running after Quit`; Open log mapped to Continue -> `Timed out waiting for the log file opened`.
- `cargo xtask comments` ok; clippy `-D warnings` clean with and without `--features e2e` (the deliberate `panic!` in `app.panic` carries
  `#[allow(clippy::panic, reason = …)]`).

**Limits (not hidden)**
- A panic **on the UI thread** is logged by the hook but still ends the process: nothing can draw the window after the thread that draws frames
  unwound. Panics on worker threads (engine, uploads, jobs) show the window. NOT VERIFIED: a UI-thread panic (no test can show a window there).
- *Send bug report* is not offered (`can_send_bug_report: false`), as in `$TS` `createErrorReporter`.
- The details hold the message, `file:line:column` and the thread name, not a backtrace (a backtrace holds the build machine's paths).
- The window's **look** (red tile, heading, subtitle, red Quit, icons) is S-01 step 1: the view is still the plain frame. There is no old picture of
  `s-com-04` to compare (nothing could open it), so `s-com-04` stays NOT VERIFIED for layout until S-01.

**Verdict: DONE for the trigger and the behaviour (UI-F-2-01..04 PASS); the look is NOT DONE (S-01).**


## S-01 · Dialogs and prompts (first part: message, input and output boxes; the rest is NOT STARTED)

**Criteria (plan S-01, spec = `$TS packages/ui-dom/src/dialogs/{message-box,input-box,output-box}.tsx`, `dialog.tsx`, `kit-css.ts`
`.dlg-head/.dlg-body/.dlg-foot/.mono-box`, `shell-styles.ts` `.sx-output-text`, `dialogs.ts` `DIALOG_SIZES`)**:
- `s-com-01`: tile by icon + the whole message as wrapped head text, empty body, footer *Yes* (primary) *No* *Cancel*, 480 x 220.
- `s-com-02`: no head, muted label over a full-width field, footer *Cancel* then *OK* (primary), Enter answers OK, 520 x 220.
- `s-com-03`: no head, read-only mono box with a 16 px margin filling the body, footer *Copy all* (copy icon) + *Close*, 900 x 650.

**What changed**
- `crates/shell/src/prompts_view.rs`: `render_message_window`, `render_input_window`, `render_output_window` on `dialog_window` (K-1); one
  `render_footer` (left to right, last answer = primary, 8 px apart, right-aligned; buttons are `button_ex`); the old `render_message_box`,
  `render_input_box`, `render_output_box` and the icon tile are gone. Control ids are unchanged (`s-com-01-message/-icon/-<result>`,
  `s-com-02-text/-ok/-cancel`, `s-com-03-text/-copy/-close`).
- `crates/shell/src/prompts.rs`: `PromptKind::default_size` has the old table (message 480 x 220, input 520 x 220, output 900 x 650, select
  480 x 360, error 760 x 560).
- `crates/ui-kit/src/widgets/fields.rs`: new `mono_box` (`.mono-box`: inset fill, 1 px border, 6 px corners, padding 10 x 12, 12/18 mono, secondary
  colour, selectable, scrolls) and `get_edit_width` (a text area's frame was **2 px wider than its `spec.width`**: the 8 px margin and the
  border are 18 px, not 16; this made the output window grow 2 px every frame, see below).
- `crates/ui-kit/src/widgets/{dialog_window,overlay_card}.rs`: a window's body shrinks to its 12 + 16 px padding (`WINDOW_BODY_MIN`,
  egui's 64 px `min_scrolled_height` lowered to 0). Before, a message of four lines pushed the footer **out of the window** (found by a real e2e
  run, below).
- `apps/desktop/tests/e2e/layout_parity.rs`: states `s-com-01`, `s-com-02`, `s-com-03` (through `upload.dialog.ask`, the content of the old pictures).

**Tests (each red first, then green)**
| id | file | red | green |
|---|---|---|---|
| UI-S-01-00 sizes of the four common dialogs | `crates/shell/tests/window_sizes.rs` | `input box: default size left: Some((480.0, 220.0)) right: Some((520.0, 220.0))` (`logs/S-01-red-00.txt`) | 63 passed (`logs/S-01-green-00.txt`) |
| UI-S-01-01 tile at (20, 18) 44 x 44, footer buttons in old order, 8 px apart, last ends 20 px from the right, 12 px above the bottom, 34 high | `crates/shell/tests/prompt_anatomy.rs` | `s-com-01: the tile is at (NaN, NaN)` (the old window had no tile node, `logs/S-01-red-01.txt`) | 2 passed (`logs/S-01-run-3.txt`) |
| UI-S-01-02 output text 36 / 36 / 28 px from the edges, 32 px above the footer line (CSS: body padding + 16 px margin) | same | `the frame is 20 px from the left edge, not 36` (`logs/S-01-red-03.txt`) | 2 passed |
| UI-S-01-03 mono box look | `crates/ui-kit/tests/kit_parity.rs` | compile error, no `mono_box` (`logs/S-01-red-04.txt`) | passed (`logs/S-01-green-04.txt`) |
| UI-K-3-00 text area frame = `spec.width` | same | `the area frame is 302 wide` (`logs/S-01-red-02.txt`) | kit suite 155 + 10 + 10 + 22 + 2 + 2 (`logs/S-01-green-05.txt`) |
| UI-K-1-10 four-line head, empty body, 480 x 220: footer inside the window | `crates/ui-kit/tests/dialog_window.rs` | `the button [[403.1 221.0] - [452.0 255.0]] ends below the window [[8.0 8.0] - [472.0 212.0]]` (`logs/S-01-red-05.txt`) | 10 passed |
- Break-it: footer gap 8 -> 6 makes UI-S-01-01 fail with `s-com-01: the gap is 6` (`logs/S-01-mutation-01.txt`), restored.
- One of my own expectations was wrong and was corrected from the CSS, not from the code: the output text frame's gap above the footer line is
  **32** (`.dlg-body` bottom padding 16 + margin 16), I had read 33 from the picture's last border row.
- `sx-shell` suite: 6 + 16 + 18 + 2 + 14 + 3 + 3 + 63 passed (`logs/S-01-run-2.txt`, `-run-3.txt`); clippy `-p sx-ui-kit -p sx-shell --all-targets -D warnings`
  and `cargo xtask comments` clean.

**Real-app runs (not only kittest)**
- `cargo test --profile e2e … --test layout_parity -- s_com_01 s_com_02 s_com_03 s_com_05` -> 4 passed (`logs/S-01-e2e-run-3.txt`); pictures in
  `evidence/s-com-0{1,2,3,5}.{dark,light}.jpg`.
- The real run found a bug the kittest runs did not: `integration_cli::image_effect_asks_before_it_adds_the_preset…` failed with
  `Timed out waiting for the preset in the saved settings`; the tree dump showed the dialog root 259 px high in a 220 px window, so the *Yes* button of
  the four-line second question was outside the window. Fixed by `WINDOW_BODY_MIN` (UI-K-1-10); the same test passes now (9 of 9,
  `logs/S-01-e2e-suites-3.txt`).
- Other suites that use these prompts, run with `cargo xtask e2e`: `common_dialogs` + `common_windows` 5 results, all pass; `task_toast_actions` 20
  pass; `integration_cli` 9 pass; `custom_uploader` 16 pass, 1 fail (`opens_from_the_main_navigation_at_1120_by_760…`: the window is 1080 wide for 1120, the
  known display failure in `E2E-REPORT.md`); `app_lifecycle` 44 pass, 1 fail (`main_window_opens_at_the_saved_size_and_position`, known).

**Measured against the old pictures** (`cargo xtask parity --ids s-com-01,s-com-02,s-com-03,s-com-05`, `logs/S-01-parity-3.txt`):
| screen | before (03-measurements) | now dark / light |
|---|---|---|
| `s-com-01` | size ok, layout differs (boundary y=161 off by 69) | size ok, layout differs: boundary recall 82 % (< 90 %) |
| `s-com-02` | size ok, layout differs (off by 51) | size ok, **layout ok** / **layout ok** |
| `s-com-03` | size ok, layout differs (2 vs 0 full-height boundaries) | size ok, layout **close** / **close** |
| `s-com-05` | not captured | size ok, layout close / close (unchanged after the head extension) |

**Open (not hidden)**
- `s-com-01` stays `differs` for a reason in the **font**, not the layout: the old message line is 342 px wide and Rust's 369 px; the capital "D"
  is 13 rows high in both (same size), so it is advance width / optical size of the 18 px semibold face. The ends of the line are the missing boundaries.
  Owner: K-6 (type). Not changed.
- `s-com-03`: the old mono text is narrower (167 vs 183 composite px for the same 30 characters: about 6.6 px per character against Rust's 7.2), a different
  monospace face; the tool's remaining note is a text row. K-6.
- A message so long that head + padding + footer exceed the window still pushes the footer out (the old CSS has the same flex arithmetic; NOT VERIFIED in the old app).
- `s-dest-03/04`, `s-new-10`, `s-pipe-04/05/06`, `s-upl-01/02/03`, `s-new-06`: NOT STARTED.
- `ui_s_com_0x` rows of `E2E-REPORT.md` for the three new layout_parity states are written by the full `cargo xtask e2e --suite layout_parity` run, which is
  still pending (13 minutes).


### S-01 · `s-com-04` error window (look; the trigger is F-2)

**Criteria (`error-window.tsx`)**: head = tile (`triangle-alert`, red for an unhandled exception, amber for a handled error) + heading + hint
(`dialog.error.hint`, English text only in `$TS`); body = a bold message line with a 16 px red `triangle-alert` (8 px gap), then the details in a
`.mono-box` that fills the rest (min 200 px); footer in the original order: *Send bug report* (bug) · *Open log file* (file-text) · *Continue* ·
*Quit* (red solid) / *OK* (primary, handled error).

**What changed**: `render_error_window` / `render_error_body` on `dialog_window` + `mono_box`; `FooterAnswer.variant` (red solid for Quit);
`SUBTITLE_LINE` (18 px) in the head; `dialog-error-hint` in `crates/shell/i18n/en.ftl`; state `s-com-04` in `layout_parity.rs` (through `prompts.error`).
Control ids unchanged (`s-com-04-heading/-message/-details/-<action slug>`), plus `s-com-04-icon`.

**Tests**
| id | red | green |
|---|---|---|
| UI-S-01-01 (error window added to the anatomy cases) | `No nodes found matching the query` (no tile) (`logs/S-01-red-06.txt`) | 3 passed (`logs/S-01-run-5.txt`) |
| UI-S-01-04 head, message row, details box positions | `the heading starts NaN px from the left`, then `the message is 88 px from the top` (a row is as high as a control, 34 px; fixed to one 18 px line) | 3 passed |
| UI-K-1-11 head with subtitle: title box 18..42, subtitle 44..62 | `title [[86.0 27.0] - [240.9 51.0]]` (`logs/S-01-red-07.txt`) | kit 155 + 10 + 11 + 22 + 2 + 2 (`logs/S-01-green-07.txt`) |
- Existing tests of the window keep passing unchanged: `sx-shell` `dialogs.rs` 18, and the real-app F-UI-20 cases (`cargo xtask e2e --suite common_dialogs`: 2 passed,
  `logs/S-01-e2e-suites-5.txt`).

**Measured** (`cargo xtask parity --ids s-com-04`, `logs/S-01-parity-4.txt`; no Rust picture before): dark `size ok, layout differs` (boundary recall
**89.9 %**, 90 % needed; precision 98.9 %), light `size ok, layout ok`. The old title is 6 px narrower than Rust's (same font effect as `s-com-01`, K-6).
Picture: `evidence/s-com-04.{dark,light}.jpg`.

### S-01 · `s-dest-06` parser select

**Criteria (`parser-select.tsx`, `dialogs.ts` `parserSelectSize`, old picture 300 x 238)**: head = list tile + "Select"; body = the options as buttons in
columns of ten, each as wide as its column, the grid's `auto` rows sharing the free height of the body (so 3 options in 238 px are 49.3 px apart,
not 40); nothing is the accent button; the first option has the focus; Esc answers none; ids `s-dest-06-<n>` unchanged, plus `s-dest-06-icon`.

**What changed**: `render_parser_select_window` / `render_parser_select_body` on `dialog_window` (old `render_parser_select` removed); state `s-dest-06`
in `layout_parity.rs`. The first option used to be drawn as the accent button; the old app does not.

**Tests**: UI-S-01-05 (`prompt_anatomy.rs`): red `the options are 40 px apart (top to top)` (`logs/S-01-red-09.txt`; before that, red for the missing tile
`No nodes found matching the query`, `logs/S-01-red-08.txt`) -> green 4 passed (`logs/S-01-run-7.txt`). Existing `sx-shell` `dialogs.rs` 18 pass. The embedded test
window has a title bar of its own, so its content is shorter than the window size; the test derives the expected pitch from the measured height with the CSS
formula (238 px case = real run below).
- Real app: `custom_uploader::select_asks_through_the_parser_select_window…` passes (`logs/S-01-e2e-suites-6.txt`). That test collected the ids in the tree's order,
  which is hash order and not a contract, and it now also sees `s-dest-06-icon`; it collects the options by their index now, **the expected value
  `["alpha", "beta", "gamma"]` is unchanged** (the clicked `s-dest-06-1` still uploads to `/upload/beta`).
- Measured (`cargo xtask parity --ids s-dest-06`, `logs/S-01-parity-5.txt`): dark `size ok, layout ok` (precision 1.0, recall 1.0), light `size ok, layout ok`
  (before: differs, boundary off by 4). Picture: `evidence/s-dest-06.{dark,light}.jpg`.

### K-3 (part 2) · Field with the label above, text area padding and line, resize grip

**Criteria (plan K-3, `option-windows.tsx`, `.field` / `.textarea` CSS, old pictures `s-dest-03/04`)**: `.field` is a column with gap 6: label 13 px / 500 on the
18 px body line, the control, then a 12 px / 16 px tertiary hint; `.textarea` has padding 8 / 10 and the 18 px body line, so 6 rows are 126 px high; a
`<textarea>` shows the browser's resize grip in its corner and resizes by dragging it. Not done in this part: the number field unit suffix
(`NumberFieldSpec.suffix`, needed by S-04/S-10, NOT STARTED); resizing in width (the grip only moves the bottom edge).

**What changed**: `field(ui, theme, label, hint, add_control)` in `surfaces.rs`; `AREA_MARGIN` 8/4 -> 10/8 and the text of an area on an 18 px line
(`layout_area_text`, `AREA_LINE`) in `fields.rs`; `render_area_grip` (two strokes at the corner in the secondary text colour, a 12 px square that takes the
drag, vertical resize kept in egui memory, never below the rows). Every `text_area` has the grip, as every old `<textarea>` does.

**Tests (`crates/ui-kit/tests/kit_parity.rs`)**
| id | red | green |
|---|---|---|
| UI-K-3-01 label 6 px above the control, 13 px label on 18 px line, hint 12 px / 16 px, 6 px under | `unresolved import sx_ui_kit::widgets::field` (`logs/K-3-red-01.txt`) | 1 passed (`logs/K-3-green-01.txt`) |
| UI-K-3-02 area 126 px high, text 11 px from the left and 9 px from the top, lines 18 px apart | `a_text_area_has_the_padding_and_the_line_of_the_old_textarea ... FAILED` (`logs/K-3-red-02.txt`) | 1 passed (`logs/K-3-green-02.txt`) |
| UI-K-3-03 two grip strokes (long 6 x 6 px, short 2 x 2 px) at the frame's corner | `the strokes in the corner: []` (`logs/K-3-red-03.txt`) | 2 passed (`logs/K-3-green-03.txt`) |
| UI-K-3-04 dragging the grip 40 px down makes the frame 40 px taller; dragging far up stops at 126 px; the width stays | `dragged 40 px down: 126 high` (`logs/K-3-red-03.txt`) | same run |
- Break-it check: `FIELD_GAP` 6 -> 8 gives `the control is 8 px under the label` (`logs/K-3-mutation-01.txt`); restored (the constant is `SPACE_6` again).
- Not tested (stated): UI-K-3 "suffix inside frame" and "mono font size 12" of the plan (the mono 12 px is covered by UI-S-01-03 for the mono box; the suffix is not
  built). The first grip colour was black at 60 %; the old dark picture showed it is light on dark, so it uses the secondary text colour (pixels compared
  in `logs/parity-7.txt` vs `logs/parity-8.txt`: dark `s-dest-03` went from "differs" to ok).

### K-3 (part 3) · Number field unit, mono field

**Criteria (`sharex-design.html:316`, `fields.tsx` `NumberField.suffix`)**: the unit of a number field ("px", "ms") is 12 px text in the tertiary colour inside the frame, after the value and 8 px before the 22 px spin column,
on the frame's middle line; the plain number field is unchanged. `.input.mono` is 12 px monospace text in the plain 34 px field.

**What changed (`crates/ui-kit/src/widgets/fields.rs`)**: `NumberFieldSpec.suffix: Option<&str>` (as the plan says), `get_unit_galley` / `render_unit` (8 px before and after the unit; the edit gives up that room);
`text_field_mono` (see `s-pipe-04`). The 31 existing `NumberFieldSpec { .. }` literals in 22 files got `suffix: None` by a script (mechanical; no other change in those files).

| id | red | green |
|---|---|---|
| UI-K-3-05 mono field (12 px monospace, 300 x 34 frame) | not run before the implementation (see §S-01 `s-pipe-04`) | `logs/K-3-green-04.txt` |
| UI-K-3-06 unit: 12 px, tertiary colour, inside the frame, 8 px before the spin column, centred, the number left of it | `struct NumberFieldSpec has no field named suffix` (`logs/K-3-red-05.txt`) | `sx-ui-kit` kit_parity 30 passed (`logs/K-3-green-05.txt`) |
- Break-it check: `UNIT_GAP` 8 -> 4 fails with `the unit ends 4 px before the spin column` (`logs/K-3-mutation-03.txt`); restored.
- Unit: `sx-ui-kit` 210 passed, `sx-feature-settings --features ui` 107 passed, 0 failed (`logs/K-3-run-06.txt`); clippy `-D warnings` for the 15 feature crates that hold the literals (with their `ui` features) and the kit is clean. The unit is
  **not used by any screen yet** (S-04 / S-10 will); the effect on a real window is NOT VERIFIED until then.
- **Incident:** a `cargo build --workspace --all-targets --all-features` filled the data volume (no space left); it also failed to link for a reason that has nothing to do with this change. I deleted only `target/debug/incremental`
  (Cargo's reproducible cache, 18 GB). No source or log was lost. Further builds use per-crate commands.

### K-4 · Cards, banner, drop zone, key/value grid, status bar, capsule

**Criteria (`sharex-design.html` L352, L389, L395, L399, L441, L504)**: card heading 20 px line, 18 px accent icon, 15 px / 600 title, 2 px margin then the 12 px card gap; banner 10/12 px padding, 6 px corners, tone at 40 % border and 12 % fill,
18 px glyph 10 px before the text; drop zone 24 px padding, 1.5 px dashed border in the hover border colour, 28 px glyph, text 6 px under it, centred; kv grid 180 px label column, 14 px gap, 6 px rows;
status bar 32 px high, 14 px sides, 1 px top line, toolbar colour, optional 14 px glyph; capsule 22 px high, 9 px sides, optional 12 px glyph 6 px before the text.

**What changed**: new `crates/ui-kit/src/widgets/surfaces_cards.rs` holds `banner`, `drop_zone`, `kv_grid`, `capsule` / `capsule_icon` and `status_bar` / `status_bar_icon` (`capsule` and `status_bar` moved there from `surfaces.rs` with the same names and signatures;
the capsule now paints the accent gradient). `card_action.rs`: icon `ICON_LG`, title 15 px, heading row 20 px high, 2 px under it (was 8 px).

| id | red | green |
|---|---|---|
| UI-K-4-01 card heading | `unresolved imports` (`logs/K-4-red-01.txt`); then `icon is 16 px`, `body row y 79` | 38 passed (`logs/K-4-green-03.txt`) |
| UI-K-4-02 banner | same red run | same |
| UI-K-4-03 drop zone | same red run | same |
| UI-K-4-04 kv grid | same red run | same |
| UI-K-4-05, 06 status bar, with icon | same red run | same |
| UI-K-4-07, 08 capsule, with icon | same red run | same |
- Break-it check: `HEADING_MARGIN` 2 -> 4, `KV_GAP_Y` 6 -> 8, `STATUS_HEIGHT` 32 -> 30 give `body row y 61`, `row pitch 24`, `the bar is 30 high` (3 failed, `logs/K-4-mutation-01.txt`); restored.
- Test fix stated: the first drop-zone test measured the text centre as `pos.x + width / 2`; a centred egui label keeps its position at the centre of the galley, so it now uses `galley.rect.center().x`. The criterion (text centred under the icon) is unchanged.
- Dependent crates, tests (`logs/K-4-run-01.txt`): kit 218, upload 81, effects 12, tools-data 73, editor 169, main-window 58, remote-storage 30 passed, 0 failed; clippy `-D warnings` clean; `cargo xtask comments` ok.
- NOT VERIFIED: the effect on real windows. The heading and capsule changes reach `s-dest-*` / `s-fx-*` / `s-tool-*` screens through the existing callers, but no `cargo xtask parity` run was made after K-4; `banner`, `drop_zone`, `kv_grid`, `status_bar_icon`, `capsule_icon` are
  used by no screen yet (S-04..S-11).

### K-5 · Lists, trees, menus, Tools flyout

**Criteria (`sharex-design.html` L403-405, L411-413, L418-420)**: `.list` inset colour, 1 px border, 6 px corners, 4 px padding, rows 1 px apart; `.li` 34 px high, label 10 px from the edge, 5 px corners; `.li.on` accent tint + 3 px accent bar (left 0, 7 px from top and bottom, 2 px corners),
label keeps the text colour, hover = control hover fill; `.tree .ti.child` 22 px in with a 1 px border-colour line 12 px left of the row, selected = accent text + tint; `.menu .mi` 30 px high, hover = accent gradient with the accent ink and glyph;
`.tool-btn` 34 px with a 2 px gap = 36 px pitch.

**What changed**: `look.rs` `RowLook` gets `gradient`, `icon`, `bar`; new `RowKind` (Popup, List, Tree, Menu) and `get_css_row_look` (the select popup keeps `get_row_look`); `collections.rs` `RowSpec.kind`, the inset frame
`render_list_frame`, `render_row_bar`, `render_tree_guide`, row padding / gap / radius per kind, menu rows 30 px with 1 px between; `features/domain/main-window/src/ui/tools.rs` rows 34 px with a 2 px gap.

| id | red | green |
|---|---|---|
| UI-K-5-01 list frame | `the list frame` not found (`logs/K-5-red-01.txt`: 5 red: `the row is 28 high`, `selected row fill #00000000`, `no guide line`, no frame) | 5 passed (`logs/K-5-green-01.txt`) |
| UI-K-5-02 row 34 px, 10 px padding | `the row is 28 high` | same |
| UI-K-5-03 selected tint + 3 px bar, hover fill | `selected row fill` transparent | same |
| UI-K-5-04 tree child guide line | `no guide line 12 px left of the child row` | same |
| UI-K-5-05 menu row 30 px, gradient on hover | `the row is 28 high` | same |
| UI-K-5-06 Tools flyout pitch 36 | `row pitch left: 39.0 right: 36.0` (`logs/K-5-red-02.txt`) | `logs/K-5-green-02.txt` |
- Break-it check: list row 34 -> 32, menu row 30 -> 28, bar offset 7 -> 5, guide x 12 -> 10 give 4 red (`logs/K-5-mutation-01.txt`); restored.
- Crates that draw these rows (`logs/K-5-run-01.txt`): kit 223, shell 133, main-window 59, settings 107, actions-toolbar 19, editor 169, effects 12, history 83, remote-storage 30, tasks 262, tools-screen 113, tray 15, upload 81, workflows 64 passed, 0 failed.
  Clippy `-D warnings` (kit, main-window), fmt and `cargo xtask comments` clean.
- Changed behaviour stated: a selected list row no longer reads in the accent (old `.li.on` keeps the text colour; the tint and bar mark it); a hovered list row uses the control hover fill, not the accent tint. No existing test asserted the old look.
- Not done: tab strip and `.navrail .ni` 31 px (the plan names them in the task but gives no test id); the flyout's 44 px of the first Rust build was an estimate in the plan, the measured pitch before the change was 39 px (`logs/K-5-red-02.txt`).
- NOT VERIFIED: real windows after K-5 (no `cargo xtask parity` run since).

### K-6 · Type weights, visible scroll bars, toast card

**Criteria**: label roles use the CSS weights (checkbox 400, button 500, field label 500, list row 400, tree page 500, card title 600); the settings page and navigation show their scroll bar while the content overflows, without the pointer on them;
the toast is a card (`.toast`, old picture `s-shell-08` 400 x 68): elevated fill, 1 px strong border, 12 px corners, a 32 px tile at (15, 13), title 13 px / 600, one grey 13 px line 10 px right of the tile.

| id | red | green |
|---|---|---|
| UI-K-6-01 weights of six roles | **no red**: passes at once (the kit already used the CSS weights, so the plan's "fix the roles that fail" step had nothing to fix) | `logs/K-6-red-01.txt`; break-it: checkbox label 400 -> 500 gives `Check label is not at weight 400` (`logs/K-6-mutation-01.txt`) |
| UI-K-6-02 settings page bar | `no scroll bar handle at the right edge` (`logs/K-6-red-02.txt`) | kit_parity 46 passed (`logs/K-6-green-02.txt`) |
| UI-K-6-03 settings navigation scrolls, bar shown | same red run | same |
| UI-K-6-04 toast card | `the card frame` not found (`logs/K-6-red-04.txt`) | notifications 38 passed (`logs/K-6-green-04.txt`); break-it: tile 32 -> 36 and top padding 12 -> 10 give `the info tile` (`logs/K-6-mutation-04.txt`) |
| UI-K-6-05 bars in the Tools flyout, effects rows, OCR languages, pin options | not written | **NOT VERIFIED**: `visible_scroll_bars(ui)` is called before each scroll area, but the kittest rigs of those windows do not expose the painted shapes; check with the real run (`s-shell-03`, `s-fx-*`, OCR languages, pin options) |

- **What changed**: kit `visible_scroll_bars(ui)` (egui `ScrollStyle::thin()`: the floating default draws nothing until hovered); `settings_page` calls it; `settings_navigation` puts the page tree in a scroll area under the search box (it had none);
  notifications `render.rs`: `render_card` / `render_body` / `render_picture` / `render_lines` (the hover buttons sit inside the card under a 1 px line, as `.toast .actions`).
- **Plan value corrected by measurement**: the plan says a 36 px tile; the old picture measures 32 x 32 (x 15..47, y 13..45; `docs/old_screenshot/s-shell-08.dark.png`), the kit `icon_tile` size 32. The test uses 32. Title line 20 px, message line 18 px, 4 px apart (rows measured 17-27 and 41-52).
- **Not done (S-03)**: the toast window kind is still 320 x 96 (`crates/shell/src/kinds.rs`); the old card is 400 x 68. With the hover buttons inside the card a 68 px window cannot show them, so the size change and the owner's overflow rule (red notice in the main window)
  are decided in S-03 together. A picture toast shows the picture at 32 px in the tile place (the old picture of a capture toast was not compared).
- Crates re-run (`logs/K-6-run-01.txt`): kit 226, shell 133, notifications 38, main-window 59, effects 12, tools-data 73, pin 22, settings 107, workflows 64, upload 81, tasks 262, history 83, editor 169, tools-screen 113, remote-storage 30, recording 135 passed, 0 failed.
  fmt, `cargo xtask comments` and clippy `-D warnings` for the touched crates clean.
- NOT VERIFIED: real windows after K-6; the effect of `ScrollStyle::thin()` on the width of settings pages (a 6 px bar column) until `cargo xtask parity` is re-run.

### S-01 · `s-dest-03` Send email and `s-dest-04` YouTube video options

**Criteria (`option-windows.tsx`, old pictures 620 x 480 and 600 x 460)**: head = tile (mail / play, accent) + "Send email" / "YouTube video options";
body = labelled fields 24 px apart (label tops at 80, 152, 224 px; one-line fields 34 px; message area 126 px, description 108 px; Visibility select
170 px wide); footer = *Cancel*, then the primary button: *Send* (send icon, disabled until the address is not empty) / *OK*; Esc answers cancel. The
Visibility select shows the first option when it opens with a value it does not know (plan S-01 step 5 / UI-S-01-03) and *OK* returns what it shows.

**What changed**: `render_email_window` / `render_email_body` and `render_youtube_window` / `render_youtube_body` on `dialog_window` with `field`; `render_visibility`
(select 170 px, unknown value becomes the first option); `FooterAnswer.enabled`; old `render_padded` forms, `render_caption`, `FORM_WIDTH` users for these two removed;
states `s-dest-03` / `s-dest-04` in `layout_parity.rs` (through `upload.dialog.ask`). Server trust (`s-new-10`) still uses the old frame (NOT STARTED).

**Tests (`crates/shell/tests/prompt_anatomy.rs`)**
| id | red | green |
|---|---|---|
| UI-S-01-01 (email and YouTube added to the anatomy rows: tile, footer order, gap 8, right edge 20) | `No nodes found matching the query` (`logs/S-01-red-10.txt`) | 7 passed (`logs/S-01-run-11.txt`) |
| UI-S-01-06 email: labels 80/152/224, fields 104/176 px, area 126 high and as wide as the body | `the label "To email" is NaN px from the top, not 80` (`logs/S-01-red-10.txt`), then after the first fix `the area is 566 wide` was my wrong expectation (the embedded test window is 14 px narrower than 620), asserted relative to the window now | green (`logs/S-01-run-10.txt`) |
| UI-S-01-07 YouTube: labels 80/152/298, description 108 high, select 170 wide, shows "Unlisted" / the first option | `the label "Title" is NaN px from the top, not 80` (`logs/S-01-red-10.txt`) | green |
| UI-S-01-03 *OK* returns the visibility the select shows (`""` and `"unlisted"` become `Public`, `Private` stays) | `left: Some("")  right: Some("Public")` (`logs/S-01-red-11.txt`) | 7 passed (`logs/S-01-run-11.txt`) |

**Real app**: `layout_parity` `s_dest_03`, `s_dest_04` pass (`logs/S-01-e2e-run-7.txt`); the existing F-UI flows `an_email_upload_asks_for_the_address_cancel_sends_nothing_send_hands_the_message_to_the_smtp_server`
and `with_show_dialog_on_an_upload_asks_for_title_description_and_visibility_ok_sends_them_cancel_sends_nothing` pass unchanged (same file).
Unit suites of the nine crates that draw a text area: 1068 passed, 0 failed (`logs/K-3-run-13.txt`).

**Measured** (`cargo xtask parity --ids s-dest-03,s-dest-04`, `logs/parity-8.txt`): before the grip and the colour fix 3 close + 1 ok. Now `s-dest-04` dark and light
`size ok, layout ok`; `s-dest-03` dark `size ok, layout ok`; `s-dest-03` light `size ok, layout close`: precision 97.9 %, recall 92.9 %, one text row "Message" is not
matched (`Electron row y=229-235 (x 21-76) has no Rust row near it`); the glyph rows of the two pictures are at the same place (compared pixel by pixel), the old
letters have one more anti-aliased row (font rendering, K-6). Pictures: `evidence/s-dest-03.{dark,light}.jpg`, `evidence/s-dest-04.{dark,light}.jpg`.
Left open: in the old picture the *Send* button looks dim only because the address is empty; Rust matches that (same state).

### S-01 · `s-new-10` server identity

**Criteria (`server-trust-prompt.tsx`, old picture 620 x 440, ink rows measured from `docs/old_screenshot/s-new-10.light.png`)**: head = amber shield-alert tile + title
("The server's identity changed" / "Verify the server"); body = the risk text on 18 px lines from 80 px down, then the facts as a grid: label column 180 px (the plan
said 160; `.kv { grid-template-columns: 180px 1fr; gap: 6px 14px }` and the picture agree on 180: values start at x = 214), values mono 12 px, first row at 161 px (14 px
body gap + the 13 px `dl` margin), rows 25.7 px apart; footer *Cancel upload* (focused) and *Trust and continue* (primary); *Previously trusted* only with a pinned key; Esc cancels.

**What changed**: `render_server_trust_window` / `render_trust_body` / `render_trust_facts` on `dialog_window`; `render_text` is 13 px on the 18 px line; `render_fact` takes the
theme (secondary label, mono value). Nothing draws through the old plain frame any more, so `render_plain_frame`, `render_prompt_body`, `render_padded`, `render_action`
and the `FORM_*` constants were deleted (dead code). State `s-new-10` in `layout_parity.rs` (SSH host key, host 127.0.0.1, port 22, fingerprint "…", pinned "SHA256:previously-saved-key").

**Tests (`prompt_anatomy.rs`)**
| id | red | green |
|---|---|---|
| UI-S-01-01 (trust window added to the anatomy rows) | `No nodes found matching the query` (`logs/S-01-red-12.txt`) | 9 passed (`logs/S-01-run-12.txt`: `sx-shell` 132 passed, 0 failed) |
| UI-S-01-08 facts grid: first row 161 px, pitch 25.7, values at x = 214 | `the first row is NaN px from the top, not 161` (`logs/S-01-red-12.txt`) | green |
| UI-S-01-05 "Previously trusted" only with a pinned key | **no red run possible**: the row logic already existed (`render_fact` skips an empty value); the old Rust picture lacked the row because the opener passed `pinned: ""` | green; break-it check: drawing the row always gives `a first connection has no pinned row` (`logs/S-01-mutation-02.txt`) |
- Break-it check: label column 180 -> 160 gives `the values start 194 px from the left` (expected 214) (`logs/S-01-mutation-02.txt`); restored.
- Real app: `layout_parity` `s_new_10` passes (`logs/S-01-e2e-run-8.txt`); the existing flow `the_server_trust_prompt_shows_host_port_and_the_new_fingerprint_cancel_upload_keeps_the_file_trust_and_continue_uploads_and_pins_the_key`
  passes unchanged (`logs/S-01-e2e-run-9.txt`).

**Measured** (`cargo xtask parity --ids s-new-10`, `logs/parity-9.txt`; old picture = before 2/9 rows matched): dark `size ok, layout differs` (boundary 69 % / 68 %), light `size ok, layout differs`
(74 % / 73 %). Positions agree (tile, title baseline, rows 191/217/242/268 vs 190/216/242/268, footer band at 381, button edges at x 326/444 vs 328/445). What differs is **text width**:
the old text is narrower than Rust's (title 15 px, body text about 3 %, so the risk text breaks after "reinstalled" instead of after "reinstalled or"). Cause (hypothesis, not verified): macOS applies
the system font's size-dependent tracking (SF Text: about -0.08 px per character at 13 px, -0.45 px at 18 px) to the old text; egui's loaded `SFNS.ttf` has no tracking. A fix is not part of K-6 as written (weights, scroll bars, toast);
it would be a new item, so it is left open for the owner. Port "…" in the old picture cannot be reproduced (a port is a number): Rust shows 22. Picture: `evidence/s-new-10.{dark,light}.jpg`.

### S-01 · `s-upl-01` clipboard upload, `s-upl-02` URL upload, `s-upl-03` Shorten URL

**Criteria (`entry-windows.tsx`, old pictures 620 x 500 and 620 x 260)**: head = tile (clipboard / link / link-2, accent) + title (+ subtitle: the clipboard summary, "URL to download and
upload"; the Shorten head has the title alone, centred on the tile: glyph rows 32..45 in the old picture); body = for the clipboard text the read-only `.mono-box` 580 x 260 at (20, 80);
for the URL windows the label "URL" 6 px above the 34 px field at (20, 104); footer band 59 px with *Cancel* and the primary button (*Upload* with the cloud-upload icon; *Upload* / *Shorten* for the URL
windows) ending at x = 600. The Image / Files / Empty previews of the clipboard window keep their drawing (no old picture of them exists; NOT VERIFIED against the old app).

**What changed (`features/domain/tasks/src/ui/upload_windows.rs`, `chrome.rs`)**: `show_clipboard_upload` and `show_url_upload` use the head / body / footer chrome that `s-upl-04` already has (the plan names it the model);
`render_footer_button` (kit `button_ex`, icon); the text preview is the kit `mono_box`; the URL field is the kit `field` with the literal "URL" label; `render_url_field`, `get_url_head`.
`chrome.rs`: a head without a subtitle is the title alone (no 2 px gap, no empty line) centred on the tile. States `s-upl-01/02/03` added to `layout_parity.rs` with the old pictures' data
(clipboard text "hello clipboard", URL `https://example.com/picture.png`, shorten `https://example.com/a/very/long/url`).

**Tests (`features/domain/tasks/tests/f3_window_layout.rs`, same rig and tolerance (4 px) as the S-UPL-04 tests)**
| id | red | green |
|---|---|---|
| UI-S-01-09 clipboard: head, mono box (20, 80) 580 x 260, footer bar, buttons ending at 600, Upload icon | `S-UPL-01 differs from the Electron window in 11 places` (`title "Clipboard upload" left: 0.0, Electron 78`, `text box: not found`, `footer bar: not found`, ...) (`logs/S-01-red-13.txt`) | 17 passed (`logs/S-01-run-13.txt`) |
| UI-S-01-10 URL upload: head, label 80, field (20, 104) 580 x 34, footer | `S-UPL-02 differs ... in 13 places` (`label "URL": not found`, `field width: 460.0, Electron 580`, ...) | same run |
| UI-S-01-11 Shorten: tile + centred title (middle y 40), no subtitle, "Shorten" button | `S-UPL-03 differs ... in 11 places`; after the first rebuild still 1 place: `title "Shorten URL" middle y` (`logs/S-01-red-14.txt`) | `sx-feature-tasks` 258 passed, 0 failed (`logs/S-01-run-15.txt`) |
- **One expected value of an existing test was corrected, with evidence**: `chrome::tests::the_tile_and_the_text_are_centred_on_each_other` expected 27 for a head without a subtitle (a 26 px block: title + the 2 px
  subtitle gap, derived from the code). The old picture `s-upl-03` has the title glyphs on rows 32..45 = a 24 px line box centred on the 44 px tile (top 28), and the CSS has the 2 px margin only on the
  `.s` line, so the expected value is 28 now. No other test value was touched.
- Real app: the 12 `upload_entry_windows` flows (clipboard text and picture, URL, shorten, text, tray, empty clipboard, invalid URL, Esc) pass unchanged (`logs/S-01-e2e-run-11.txt`: 12 passed);
  `layout_parity` `s_upl_01..03` pass (`logs/S-01-e2e-run-12.txt`).

**Measured** (`cargo xtask parity --ids s-upl-01,s-upl-02,s-upl-03,s-upl-04`, `logs/parity-12.txt`): all three `size ok, layout ok` in both themes (before: `layout differs`, `logs/parity-10.txt`); `s-upl-04` stays `close` (the old
textarea's resize grip at x 650..657 is not drawn by the growing text area; the plan keeps `s-upl-04` as it is). Pictures: `evidence/s-upl-0{1,2,3}.{dark,light}.jpg`.

### S-01 · `s-pipe-04` file exists (with K-2 big action button and K-3 mono field)

**Criteria (`file-exists.tsx`, old picture 580 x 540)**: head = amber warning tile + "A file with this name already exists" + "Choose a new file name or select how ShareX should continue.";
path chip (20, 80) 540 x 40 (file icon + path in mono, `word-break: break-all`); label "New file name" at y 134 over the mono field (20, 158) 540 x 34; four big action rows 540 x 62 at y 206 / 276 / 346 / 416
(8 px apart): *Use new name* (pencil, accent fill, key cap `Enter`), *Overwrite* (file), *Use unique name* (copy-plus), *Cancel* (x, "Do not save", key cap `Esc`); no footer.
Each row has the 32 px tile 17 px from the left and 15 px from the top, the 14 px / 600 title over the 12 px mono file name, 63 px from the left.

**What changed**
- `crates/ui-kit/src/widgets/buttons.rs`: new `big_button` / `BigButtonSpec` (`.btn.big.block`): 62 px card (14 px padding, 1 px border), tile 32 px (accent subtle fill, or white 22 % on the accent card), title and mono line as labels
  (they show in the accessibility tree), key cap 17 px from the right edge; reuses `look::get_button_look` and `gradient::render_fill`.
- `crates/ui-kit/src/widgets/fields.rs`: `text_field_mono` (`.input.mono`: 12 px monospace text in the plain 34 px field); `text_field_with` takes `(icon, mono)`.
- `features/domain/tasks/src/ui/render.rs`: `show_file_exists` rebuilt on the tasks chrome (head, body, no footer): `render_exists_path`, `render_exists_name` (kit `field` + `text_field_mono`, red border while empty as in `file-exists.tsx`),
  `render_exists_rows` / `render_exists_row` (the four rows), `get_rename_line` (dash while no name is typed); `chrome.rs` has the `Tone::Warning` tile; `i18n/en.ftl` has the `$TS` texts (heading, subtitle,
  *Use new name*, *Overwrite*, *Use unique name*, *Do not save*, window title) (D2). Ids, answers and the Enter / Esc rules are unchanged.
- `layout_parity.rs` state `s_pipe_04` (Mock launch, two captures with `fileExistAction: "Ask"`, name typed, focus taken off the field as in the old picture, files in a short folder so the path has the old picture's one line).

**Tests**
| id | red | green |
|---|---|---|
| UI-S-01-12 head, path chip, label, field and four rows at the old positions, all texts and key caps painted (`f3_window_layout.rs`) | `S-PIPE-04 differs from the Electron window in 30 places` (`row rename top: 101.0, Electron 206`, `text "Enter": not painted`, ...) (`logs/S-01-red-15.txt`) | 7 -> 1 -> 0 places while building; `f3_window_layout` 19 passed (`logs/S-01-green-16.txt`) |
| UI-S-01-13 a long path breaks at the chip edge (`break-all`), the chip grows one 18 px line | `the first line holds 65 characters, not 68` (`logs/S-01-red-16.txt`) | same run, 19 passed |
| UI-K-2-07 big button geometry (62 px, tile 17 / 15, texts at 63, 14 / 12 px, key cap) | no red run before the implementation (see below) | `2 passed` (`logs/K-2-big-green-01.txt`) |
| UI-K-2-08 primary big button: accent card (no control border), tile white at 22 % | same | same |
| UI-K-3-05 mono field: 12 px monospace text in the 300 x 34 frame | same | `1 passed` (`logs/K-3-green-04.txt`) |
- **Honest gap:** UI-K-2-07/08 and UI-K-3-05 were written and implemented in the same step, so there is no red run of them against the missing widget. Instead, break-it checks: `BIG_GAP` 14 -> 10 fails with `title x 59`
  (`logs/K-2-big-mutation-01.txt`); the mono field drawn with the proportional font fails with `text size left: 13.0 right: 12.0` (`logs/K-3-mutation-02.txt`); both restored and green again.
- **Two existing expected values changed, from the spec:** `pipeline_dialogs.rs` expected the heading "The file already exists"; the old window says "A file with this name already exists" (`dialog.fileExists.heading`, D2).
  The `f3_window_layout` helper `field_frame` is unchanged. Everything else (`ui_ported` file-exists tests: options, Enter rules, new-name rule) passes unchanged.
- The old window's name field has `autoFocus`; the Rust one never took the focus on its own and still does not (not in the plan; typing needs a click as before). NOT VERIFIED against the old app: whether the
  focused old field draws the accent ring (the old picture shows none).
- Unit: `sx-ui-kit` 209 passed, `sx-feature-tasks --features ui` 259 passed, 0 failed (`logs/S-01-run-16.txt`). `cargo fmt --check`, `cargo xtask comments`, clippy `-D warnings` (ui-kit, shell, tasks, desktop e2e) clean.
- Real app: `pipeline_dialogs` 26 passed (`logs/S-01-e2e-run-15.txt`; includes the file-exists window, Enter and Esc flows); `layout_parity` `s_pipe_04` passes (`logs/S-01-e2e-run-13.txt`).

**Measured** (`cargo xtask parity --ids s-pipe-04`, `logs/parity-13.txt`): `2  size ok, layout ok` (both themes; before: the window was a plain list, 360 px field, three buttons with notes, `layout differs`).
Picture: `evidence/s-pipe-04.{dark,light}.jpg`. Only data differs: the unique name is "shot (2).png" in the real run, "shot (0).png" in the old picture, and the old path is `.../Screenshots/0000-00/shot.png`.

### S-01 · `s-pipe-05` large file warning and `s-pipe-06` multi-file confirm

**Criteria (`upload-confirm.tsx`, old pictures 440 x 260, measured by pixel scan of `docs/old_screenshot/s-pipe-05.dark.png`)**: tile 44 px at (20, 18) (amber warning / accent files), title 78 px from the left
(331 px wide for "You are attempting to upload a large file."), grey size line under it (large file only; the multi-file head has the title alone, centred on the tile), the 16 px checkbox box at (20, 81) with its label
47 px from the left, the footer band 59 px from y 201 with *Cancel* | *Continue* (large file) or *Upload* with the cloud-upload icon (multi-file), ending at x 420.

**What changed (`features/domain/tasks/src/ui/render.rs`, `chrome.rs`, `upload_windows.rs`)**: `show_upload_confirm` is built on the tasks chrome (head, body, footer band) like `s-upl-01..03`; `get_confirm_icon`, `get_confirm_tone`,
`get_confirm_ok_icon` pick the per-question tile and button glyph; `render_footer_button` is shared (`pub(super)`). Ids, answers, Esc and the "don't show again" rule are unchanged.
**Head title (affects every window on the tasks chrome):** `render_head_text` drew the 18 px title with `RichText::strong()`, which is only a stronger colour (regular weight); it now uses the 600 weight of the kit font table (`.dlg-head .t { 18px / 600 }`)
and `TITLE_TRACKING = -0.44` px per letter. Evidence: "You are attempting to upload a large file." measures 350.4 px at 18 px / 600 in the loaded font (scratch test, deleted) and 331 px in the old picture; the head column is 342 px wide, so without the tracking
the title wraps to two lines (UI-S-01-14/15 red with `title middle y: 42.0, Electron 30`). -0.44 px is Apple's SF tracking for 18 pt (the old app is Chromium on macOS, which applies it; egui does not). **This is a hypothesis (the
cause is not verified on another OS) and a decision the plan does not contain (K-6 only says "18/24 w600"): it is one constant, delete it to go back.** The prompt windows on `dialog_window` (`s-com-01`, `s-new-10`, ...) have the same width difference and are **not** changed.

**Tests (`features/domain/tasks/tests/f3_window_layout.rs`)**
| id | red | green |
|---|---|---|
| UI-S-01-14 large file: tile (20, 18), title 78 / middle 30, size line top 44, checkbox (20, 81) 16 x 16, label 47, footer bar 440 x 59, buttons top 214 ending at 420, "Continue" | `S-PIPE-05 differs from the Electron window in 13 places` (`logs/S-01-red-17.txt`); after the rebuild still 2 places (title wrapped: `middle y: 42.0, Electron 30`) | `f3_window_layout` 21 passed (`logs/S-01-green-17.txt`) |
| UI-S-01-15 multi-file: tile, title alone (middle 40), checkbox, footer, "Upload" with an icon | `S-PIPE-06 differs ... in 11 places`; after the rebuild 1 place (`title middle y: 52.0, Electron 40`) | same run |
- Break-it check: `TITLE_TRACKING` -0.44 -> 0.0 fails both tests (`logs/S-01-mutation-03.txt`: `S-PIPE-06 ... title middle y: 52.0, Electron 40`, `S-PIPE-05 ... middle y: 42.0, Electron 30`); restored, 21 passed.
- Unit: `sx-feature-tasks --features ui` 262 passed, 0 failed (`logs/S-01-run-17.txt`). `cargo fmt --check`, `cargo xtask comments`, clippy `-D warnings` (tasks, desktop e2e) clean.
- Real app: `pipeline_dialogs` 26 passed (`logs/S-01-e2e-run-18.txt`; includes both "don't show this message again" flows of the large-file and multi-file questions); `layout_parity` `s_pipe_05`, `s_pipe_06` (old driver's data: a 1.5 MB file with the
  warning on, a folder of 11 files with the multi-upload warning on) pass (`logs/S-01-e2e-run-17.txt`).

**Measured** (`cargo xtask parity --ids s-pipe-04,s-pipe-05,s-pipe-06,s-upl-01..04`, `logs/parity-15.txt`): `s-pipe-06` **ok both themes** (recall 94 %); `s-pipe-05` **differs** (dark precision 97.0 % / recall 88.5 %, light 95.0 % / 86.6 %; rows 3/3, all at offset 0).
The picture shows the same layout; what differs is data: the old picture says "File size: 0.0 MB (warning limit: 0 MB)" and "upload 00 files", the real run says "1.5 MB (warning limit: 1 MB)" and "11 files" (the limit 0 is "warning off" in Rust, so the old
state cannot be reached through the real flow; NOT VERIFIED whether equal digits would reach 90 %). The head title is the same width as the old one after the weight + tracking change (`evidence/s-pipe-05.light.jpg`). `s-pipe-04` stays ok (recall 91 %), `s-upl-01/02/03` stay ok, `s-upl-04` stays close.
Pictures: `evidence/s-pipe-05.*.jpg`, `evidence/s-pipe-06.*.jpg`.

### S-01 · `s-new-06` FFmpeg missing prompt

**Criteria (`ffmpeg-windows.tsx`, old picture 520 x 320, pixel scan of `s-new-06.dark.png`)**: its own window (`dialogs.ts` kind `ffmpeg-missing`, 520 x 320; the real downloader `s-com-09` stays 560 x 310); film tile 44 px at (20, 18), title "FFmpeg is required"
78 px from the left centred on the tile (no subtitle); the explanation in the text colour, 13 px on 18 px lines from (20, 80), wrapped at 480 px; footer band 59 px from y 261; buttons 34 px high from y 274:
*Cancel* (183..254), *Choose ffmpeg...* (263..400), *Download* (409..499, accent), 8 px apart, ending at x 500.

**What changed**
- `crates/shell/src/kinds.rs`: new kind `FfmpegMissing` = `("ffmpeg-missing", "s-new-06", Tool, 520, 320)` (87 kinds; `registry.rs` count 86 -> 87 follows the plan's "new kind", not a code convenience).
- `features/domain/recording/src/ui/window.rs`: the one `FfmpegDownloaderWindow` that showed the prompt *and* the download is split in `FfmpegPromptWindow` (opens while the flow is `Prompting`, kind `ffmpeg-missing`) and
  `FfmpegDownloaderWindow` (opens while `Downloading`, kind `downloader`); `apps/desktop/src/recorder_host.rs` registers both, `e2e.rs` lists the new viewport.
- `features/domain/recording/src/ui/ffmpeg_prompt.rs`: `render_prompt` is the kit `dialog_window` (film tile, title, body, footer); the explanation is 13 / 18 px in the text colour; the footer buttons keep their ids and rules
  (Retry after a failure, Download off without a build, Esc cancels).
- `layout_parity.rs`: launch `NoFfmpeg` (one-display fake screen + empty PATH, as the old driver's `noffmpeg`) and state `s_new_06` (a screen recording of a small region).

**Tests**
| id | red | green |
|---|---|---|
| UI-S-01-16 prompt geometry in a 520 x 320 window: tile (20, 18) 44, title 78 / middle 40, text (20, 80) two 18 px lines, footer buttons 34 px from y 274, Download ends at 500, 8 px gaps (`ui_ffmpeg_prompt.rs`) | `No nodes found matching the query` for `ffmpeg-icon` (`logs/S-01-red-18.txt`) | 5 passed (`logs/S-01-green-18.txt`), no place differs |
| UI-S-01-17 the prompt is the kind `ffmpeg-missing`, root `s-new-06`, 520 x 320; the downloader stays 560 x 310 (`window_sizes.rs`) | `no variant ... named FfmpegMissing` (`logs/S-01-red-19.txt`) | `sx-shell` 133 passed, 0 failed (`logs/S-01-run-18.txt`) |
| e2e `a_recording_without_ffmpeg_opens_the_prompt_and_cancel_closes_it` (existing; now looks in `ffmpeg-missing`) | `Timed out waiting for the FFmpeg prompt` with the old viewport name (`logs/S-01-e2e-red-19.txt`) | `recording_setup` 10 passed (`logs/S-01-e2e-run-19.txt`) |
- Break-it check: `TEXT_LINE` 18 -> 22 fails UI-S-01-16 with `text height (two lines): 44.0, old picture 36` (`logs/S-01-mutation-04.txt`); restored, 5 passed. Existing prompt behaviour tests (three answers, Escape, Retry, disabled Download) pass unchanged.
- Unit: `sx-feature-recording --features ui` 135 passed, 0 failed (`logs/S-01-run-18.txt`). `cargo fmt --check`, `cargo xtask comments`, clippy `-D warnings` (shell, recording, desktop e2e) clean.
- One expected value changed with the plan: the kind count in `registry.rs` (86 -> 87).

**Measured** (`cargo xtask parity --ids s-new-06`, `logs/parity-16.txt`): `2  size ok, layout differs` (before: `size+layout differ`, 560 x 310). Size is now equal; precision 94.1 %, recall 89.1 % in both themes (needs 90 %). The picture shows the same layout
(`evidence/s-new-06.{dark,light}.jpg`); what differs is text: the old picture says "(00 MB, GPL)" and the real run "(25 MB, GPL v3)", and the old 13 px text is slightly narrower (the old line holds "... for you", Rust wraps before "you"); the
13 px SF tracking is the same hypothesis as the title one (not applied to body text; K-6 / owner decision).

**Verdict: S-01 PARTIAL (16 of the 17 ids rebuilt: `s-com-01..05`, `s-dest-03/04/06`, `s-new-06`, `s-new-10`, `s-pipe-04/05/06`, `s-upl-01/02/03`; `s-upl-04` stays as it is). PASS: UI-S-01-00..17, UI-K-1-10/-11, UI-K-2-07/08 (no red run), UI-K-3-00..05 (05 no red run); layout ok: `s-com-02`, `s-dest-04`, `s-dest-06`, `s-pipe-04`, `s-pipe-06`, `s-com-04` (light); `s-dest-03` dark ok / light close; `s-com-03`, `s-com-05` close; differ by text width or data: `s-com-01`, `s-com-04` (dark), `s-new-06`, `s-new-10`, `s-pipe-05`. UI-S-01-04 (the Enter / Esc rows of the file-exists window) is covered by the unchanged `ui_ported` and `pipeline_dialogs` tests, not by a new test.**


### F-3 · The scripted update feed (`SHAREX_E2E_FAKE_UPDATE`)

**Criteria (`$TS apps/desktop/src/main/fake-update-port.ts`)**: with the switch, a release check answers from the JSON (`check` available / up-to-date / failed, `latestVersion` default 99.0.0, `isPreRelease`); text that is not a JSON object keeps the defaults;
the update window (S-COM-08) opens with that version. Without the switch nothing changes.

| id | red | green |
|---|---|---|
| UI-F-3-01 scripted feed opens the update window with 77.1.0 | `Timed out waiting for the update window` (`logs/F-3-red-01.txt`); after the feed was wired it still failed: the window was open (state `windowOpen: true`, question 77.1.0) but the e2e inspector did not know the kind (`unknown viewport update-message`) | `logs/F-3-green-01.txt`: 2 passed |
| UI-F-3-02 without the switch no window | passes before and after (the window could not be found before either, so the first version of this test proved nothing; after `UpdateMessage` was named it is discriminating: the same inspect succeeds in -01) | same run |
| UI-F-3-04 the feed reads its three answers and the defaults (unit) | written with the implementation | `logs/F-3-unit-01.txt`: 4 passed |
| UI-F-3-03 `SHAREX_E2E_FAKE_SCROLL=1` scrolls a scripted page under the region: the capture ends with a picture 200 wide, taller than the 130 px region, at most 240 | not written first (the switch was wired in the same step); proven by break-it instead: `page.scroll` disabled → `height 130` (`logs/F-3-fake-scroll-breakit-02.txt`) | `logs/F-3-fake-scroll-01.txt` 1 passed; unit `UI-F-3-05` (the page scrolls, keeps its footer rows, stops at its end, goes back to the top) |
| UI-F-3-06 `SHAREX_E2E_FAKE_CLOCK=1`: the first automatic check (60 s after the start) fires only when the manual clock passes it | not written first; break-it: the shell ignores the manual clock → `Timed out waiting for the update window` (`logs/F-3-fake-clock-breakit-05.txt`) | `logs/F-3-fake-clock-04.txt` 4 passed (no window after 3 s real time or 59 s manual time; the window opens at 60 s with 77.1.0) |
| UI-F-3-07 without `SHAREX_E2E_FAKE_CLOCK` the call to move the clock is `unsupported…` | answered `unsupported` before too (the router default) | same run |

- **What changed**: `apps/desktop/src/e2e_fakes.rs` `ScriptedUpdate` / `scripted_update` (`e2e` feature only); `compose.rs` `get_update` uses `Update::with_source` for it; `e2e.rs` names the `UpdateMessage` viewport for the inspector;
  `layout_parity.rs` `Launch::Update` and state `s_com_08` (`states.json` row set to captured); `tests/e2e/update_feed.rs` (registered in `Cargo.toml`).
- Picture: `s-com-08` now has a Rust picture (`evidence/s-com-08.dark.jpg`). Parity: size differs (Rust 400 x 240, old 400 x 300), layout differs (no head tile, plain label list instead of the aligned table, no footer band): S-11 work.
- Built later in the same card: `fake_scroll` (`e2e_fakes::ScrollPage`, used by `scrolling_host.rs` as grab / scroll / scroll-to-top; `SHAREX_E2E_FAKE_SCROLL` is `1` or `true`, as in `$TS` `fake-scroll.ts`; the plan's "scrolling frames as JSON" is not what `$TS` does, so no JSON form was invented) and `fake_clock` (`e2e::Fakes.clock`, `e2e::shell_clock()` gives the shell a manual clock, `platform.fake.clock.advance {ms}`); documented in `docs/control-protocol.md`. The manual clock replaces the shell's whole clock (timers, toasts, viewport timing), as the old `fakeClock` did for the scheduler.
- Not built: the `download` scenario and `portable` of the old update tests.
- Open (not caused by this work): `scrolling::the_options_dialog_saves_the_options_and_they_come_back_after_a_restart` is red (`fail` in the report since 2026-12-14; run twice again: `saved options Err(EOF while parsing a value)`, the settings file stays empty).
- `s-cap-04` (the scroll border) is not captured yet: it needs the layout_parity state of F-13.
- E2E report: new section `update-feed` and the `s com 08` rows in `E2E-REPORT.md`, written by hand because `cargo xtask e2e` only rewrites the result columns of rows that exist.

### F-4 · The editor *Print* button opens the Print options

**Criteria (`$TS print-windows.tsx:69`)**: the button opens Print options; *Print…* there sends the picture to the printer. **Cause found**: `EditorHost::print_image` printed straight on the platform printer and never reached the `PrintService` that owns the options window.

| id | red | green |
|---|---|---|
| UI-F-4-01 click `bb-print` opens `print-options` (real app) | `Timed out waiting for print options` (`logs/F-4-red-01.txt`; the test was `#[ignore]` with a stale "not built" message, run with `--ignored`) | `logs/F-4-e2e-03.txt`: 1 passed |
| UI-F-4-02 `Print…` sends one job (real app, recording printer, `platform.fake.print.log`) | not run before the wiring | same run |
| unit: the host hands the PNG to the print service and prints nothing itself | `method print is not a member of trait EditorServices` (`logs/F-4-red-02.txt`) | editor 169 passed (`logs/F-4-green-02.txt`) |

- **What changed**: `EditorServices::print(&[u8])`; `EditorHost::print_image` encodes the PNG and calls it; `DesktopEditorServices` holds the `PrintService` (`toolbar.print`) and calls `print_image` (options window first, at once when the settings dialog is switched off).
  The dead `to_contract` helper and the `PrintSettings` import went with it.
- **Test changed with evidence**: `features/domain/editor/tests/host.rs` `print_pin_upload_and_the_url_download_reach_their_services` asserted `printer.jobs().len() == 1` straight from the host. The spec above says the options window decides, so it now asserts 0 direct jobs and a `print:true` service call.
- **Open point**: the editor shows the notice "Image printed." right after the click, also when the user cancels the options window (the old window's wording and timing were not compared). The Print options window itself (head tile, margin field, 32 px checkboxes) is S-09 step 9.
- `E2E-REPORT.md`: the row of this test is set to `pass 2026-12-16`.

### F-5 · Tools flyout rows *Index folder* and *Animated GIF maker*

**Criteria**: the flyout row does what the tray row does (`$TS navigation.tsx:136`, `menu-actions.ts:35`). **Plan vs `$TS` conflict, decided on the `$TS` source**: the plan step says "`Index folder` first asks for a folder, then opens `directory-indexer`".
`$TS menu-actions.ts:35` says the menu entry opens the Directory indexer window and "only the hotkey / job path asks for a folder" (original `MainMenuBuilder` → `TaskHelpers.OpenDirectoryIndexer`). The test therefore expects the window with no folder question; the folder question stays on the job path (hotkey, tray click).

| id | red | green |
|---|---|---|
| UI-F-5-01 click `s-main-tool-tool-animatedgifmaker` → `gif-maker` draws `gm-add` (real app) | **no red**: it passes on the current code (`logs/F-5-red-01.txt`). The A6 claim "does nothing" is already fixed by R-13 (`menu_entries.rs` note). | `logs/F-5-e2e-03.txt`; break-it (mapping returns `None`): `Timed out waiting for gm-add` (`logs/F-5-breakit-04.txt`) |
| UI-F-5-02 click `s-main-tool-job-indexfolder` → `directory-indexer` draws `s-ix-generate` (real app) | `Timed out waiting for s-ix-generate` (`logs/F-5-red-01.txt`); unit `the_index_folder_entry_opens_the_directory_indexer_window`: `left: "jobs.run" right: "tools.indexer.open"` (`logs/F-5-red-02.txt`) | e2e 2 passed (`logs/F-5-e2e-03.txt`); unit 4 passed (`logs/F-5-green-02.txt`) |
| UI-F-5-03 tray click with `TrayLeftClickAction=IndexFolder` shows the folder picker and opens no window (real app, `platform.fake.dialogs.shown`) | written after the change, because the change would otherwise silently move the tray click | `logs/F-5-tray-06.txt`: 1 passed; break-it (old path restored): `Timed out waiting for the folder picker` (`logs/F-5-breakit-07.txt`); whole `shell_tray_menu` 17 passed (`logs/F-5-tray-05.txt`) |

- **What changed**: `features/domain/main-window/src/ui/events.rs` `menu_intent`: `MenuAction::Job{IndexFolder}` → `tools.indexer.open`; `apps/desktop/src/app.rs` `run_tray_job` sends `jobs.run` itself so a tray *click* keeps the job behaviour (`menu_intents_with` is shared by tray menu rows and tray clicks).
- **Not changed (stated)**: the row labels ("Animated GIF maker…", D2) and the flyout look are S-02; the indexer window layout is S-10.

### F-6 · Import report (`s-new-04`): inert section, detail lines, collapsible sections, footer band, accounts

**Criteria (`$TS import-report.tsx`, `import-service.ts` `findInert` / `findAccounts`, `import-report-text.ts`)**: lines are `item: detail`; the "Inert on this machine" section lists path / device / font values that do nothing here (`B2UploadPath (path): ShareX/%y/%mo`);
sections are `<details>` (open up to 5 lines), *Reconnect* per account, *Copy report* | *Close* in the footer.

| id | red | green |
|---|---|---|
| UI-F-6-01 inert values listed (unit, `install.rs`: missing path listed / existing folder not; Windows config lists its Windows path and the font; detail per item; wizard report lines; accounts) | `inert` key missing / `detail` empty (`logs/F-6-red-01.txt`), `InertLine` not found (`logs/F-6-red-03.txt`), `oauth_accounts` not found (`logs/F-6-red-09.txt`) | settings 114 passed (`logs/F-6-settings-10.txt`), `sx-config` import_report 4 passed; break-it (list items not walked): `left: []` (`logs/F-6-breakit-05.txt`) |
| UI-F-6-02 a section header toggles its lines; up to 5 lines start open, a longer one closed (kittest) | compile error first; break-it (a click never flips): `assertion failed: h.query_by_label("settings").is_none()` | `logs/F-6-green-03.txt` 8 passed |
| UI-F-6-03 footer: Copy report, Close (primary) at the window's bottom, 20 px from the right | break-it (footer in the body again): `close bottom 843` | same |
| real app: `layout_parity s_new_04` + `cargo xtask parity --ids s-new-04` + composed picture | before: plain list, no inert, no detail, no footer band (`ui-parity/evidence/s-new-04.dark.jpg`) | `logs/F-6-e2e-07.txt` (1 passed), `logs/F-6-parity-08.txt` (`size ok, layout differs`); `evidence/s-new-04.dark.jpg` shows Imported, Skipped, **Inert (B2UploadPath, DropboxUploadPath)**, **Accounts (ImgurOAuth2Info + Reconnect)**, Integrations and the footer band like the old picture |

- **Decisions from `$TS`**: a config with a Windows path is *foreign* off Windows, so its fonts and devices count as inert (no list of known fonts/devices exists in this build; the `$TS` default when none is given). The window lists inert values sorted by key without the file name; the copied text keeps the order and names the file (`import-report-text.ts:12`).
  Accounts to reconnect are the OAuth2 members holding a token (as `$TS` `findAccounts`); the earlier derivation from the secret names (`account_of`) was removed because it produced none for this fixture.
- **Test changed with evidence**: `flows.rs` asserted `report.imported` contained the bare name `settings`; the spec says `item: detail`, so it now expects `settings: ApplicationConfig.json`. `ui_import.rs` data for the inert line became an `InertLine` (same visible label).
- **Differences left** (S-05): the fixture folder path wraps to two lines, `custom uploaders` count 1 vs old 0 (data), no scroll bar in the picture, the triangle is drawn 1 px different, the window kind's size.
- **Deviation stated**: history detail is `History.db` (the Rust import copies the database; `$TS` counts items).
- **NOT VERIFIED**: the import wizard e2e file `import_wizard.rs` has no cases (native dialogs), so no real-app assertion of the report toggle exists; `Accounts to reconnect` with a DPAPI blob; known device/font lists.

### F-7 · Task settings: group pages, override cards, Screen color picker card

**Real-run finding that changes the plan's diagnosis**: the plan says the Task nav row, the override cards (Actions, Advanced, Tools) and the Screen color picker card are missing. In the real app they exist: the old pictures are all taken in the **workflow's** task settings window
(`$TS visual-settings.test.ts:117-126`: Hotkey settings ▸ first workflow ▸ Edit), but 17 of the 21 Rust openers used the **default** task settings window (no Task page, no override cards). After switching those openers to `open_workflow_task_page`
the `Task` row and the `Override actions` card are present (`evidence/s-set-02-actions.dark.jpg`). The one real defect: a click on a **group row** (General, Image, Capture, Upload, Tools) opened its first child page, so the group's own page (override card, Upload result, Screen color picker) could not be reached.
`$TS settings-shell.tsx` passes no `redirects` for the task window, so the group row opens its own page.

| id | red | green |
|---|---|---|
| UI-F-7-01 click each of the five group rows → `selected` is the group (kittest) | `left: "t-general-notifications" right: "t-general"` (`logs/F-7-red-03.txt`) | `logs/F-7-green-04.txt`: ui_task 10 passed; kit 155 + others passed |
| UI-F-7-01 real app: Tools row → `s-control-tcolorformat` drawn, no Image editor control | break-it (`own_page: false`): `Timed out waiting for the Format field of the Screen color picker` (`logs/F-7-breakit-06.txt`) | `logs/F-7-e2e-05.txt` 1 passed |
| UI-F-7-02 Tools page: override card + the four colour picker controls and titles (ids from `$TS task-pages.ts:340-344`); UI-F-7-03 General page: override + Upload result + Destinations…; UI-F-7-04 Upload page: override + hint | **no red**: pass at once (the cards were already in the model, only unreachable) | ui_task 10 passed |
| sweep of the Tools group page in the real app (`page_t_tools`: every control's state, change, save, revert) | the old sweep refused parent pages ("a parent page cannot be opened") | `logs/F-7-sweep-08.txt` 3 passed |

- **What changed**: kit `TreeNode.own_page` (default false: the application settings keep "a parent selects its first leaf"); `task_render.rs` marks the five groups `own_page: true`; `layout_parity.rs` opens every `s-set-02-*` page through the workflow window (`open_task_page` removed, unused).
- **Test changed with evidence**: `settings_task_sweep.rs` asserted "t-… is a parent page" before sweeping; that guard existed only because parent pages could not be opened, which is the defect fixed here. It was removed, the module doc updated; `E2E-REPORT.md` rows of the five parents re-worded (Tools now `pass`).
- **Parity**: 40 pictures of the 20 task pages: 39 `size ok, layout differs`, `s-set-02-tools-image-editor` dark `ok` (`logs/F-7-parity-07.txt`). The remaining differences are S-04 (field widths, nav scroll bar and search icon, ...).
- **Observed, not changed**: the old Tools page shows the Screen color picker fields in placeholder grey (`$r000, $g000, $b000`) where Rust shows the stored default `$r255, $g255, $b255` (fixture data).

### F-8 · Checklist: the FFmpeg row, no legend

**Real-run finding**: the Checklist model, order and tests already had the FFmpeg row (`rules.rs` `build_checklist`), but it is only built when the refresh request carries `inputs.ffmpeg`, and **nothing in the app ever sent it** (`startup::read_permissions` sends `os` and the marker only; the panel's Refresh re-sends the stored inputs). So the real page had 6 rows. The kittest cases passed because they feed the row directly.

| id | red | green |
|---|---|---|
| UI-F-8-01 real app (macOS), PATH = the fake FFmpeg: the page lists `screen-recording … camera, ffmpeg, hotkeys` in that order, FFmpeg `Granted`; PATH empty: the row is there, `Not granted` | `left: [... "camera", "hotkeys"]  right: [... "camera", "ffmpeg", "hotkeys"]` (`logs/F-8-red-02.txt`) | `logs/F-8-e2e-04.txt` 2 passed |
| UI-F-8-02 no `s-checklist-legend` node, no "Legend" text | `assertion failed: !has(&h, "s-checklist-legend")` (`logs/F-8-red-01.txt`) | `logs/F-8-green-03.txt` (permissions: 13 + 1 + 11 + 5 passed) |
| UI-F-8-03 the lookup is asked at **every** refresh: first answer "not found" → row Missing; second answer "found /opt/homebrew/bin/ffmpeg 7.1" → Granted with that detail; asked twice | compile error: no `Permissions::with_ffmpeg` (`logs/F-8-red-01.txt`) | green; break-it (lookup never asked) → `assertion left == right failed` (`logs/F-8-breakit-05.txt`) |
| UI-F-8-04 the row shows the detail line (path and version) and grows with it: the next row's text starts ≥ 24 px below it | `the detail [[48 448] - [233.6 463]] runs out of its row, the next row's text is at [[48 478] ...` (`logs/F-8-red-07.txt`) | `logs/F-8-green-08.txt` |
| break-it of the real wiring: a found FFmpeg reported `found: false` | e2e `left: "Not granted" right: "Granted"` (`logs/F-8-breakit-05.txt`) | restored, diff clean |

- **What changed**: `PermissionsEnv.ffmpeg` (`FfmpegLookup`) + `Permissions::with_ffmpeg`; every re-read (`permissions.refresh`, after `open_settings`, after `request_missing`) asks it and the answer replaces `inputs.ffmpeg`; `sx-catalog` gives it the recorder's locator (`video::checklist_ffmpeg`); `Row.detail` drawn under the reason, the row is 16 px taller with it; the legend (function, constant, `perm-legend` text) removed. `$TS checklist-list.tsx:128` has `{/* <ChecklistLegend /> */}` (switched off) and the old picture has none.
- **Test changed with evidence**: `ui_checklist.rs` asserted the legend text (`"Legend: Granted, Needs attention, …"`); that assertion was removed and the case renamed; the spec (old picture, `$TS` line 128) outranks it.
- **Not the same as `$TS`**: the lookup uses the PATH/app-folder locator without the custom CLI path of the recording options (`checklist_ffmpeg` calls `check(false, "")`, as `RecordingLocator` does); a user who chose a custom FFmpeg path sees `Not granted` here while recording works. NOT VERIFIED/open: `FfmpegSettings` lives in the recording feature's state, not reachable from the core permissions feature without a new dependency.
- **Parity**: `s-set-01-checklist` both themes `size ok, layout differs` (`logs/F-8-parity-09.txt`); the picture now has the 7th row below the window bottom (the page scrolls) because Rust rows are separate 64 px cards: S-04 step 8. `s-new-02` is an element crop by id prefix (`s-checklist-`) and has no Rust capture state; not captured, no picture claimed.

### F-9 · Integration page rows (D3)

**Real-run finding**: the page listed the five switches of the platform's `Integration` trait (`startup, shell-verbs, send-to, file-associations, native-messaging`); on macOS every one of them read *unsupported* (all greyed, `evidence/s-set-01-integration.dark.jpg` before). The ShareX integration service of the kernel (`features/domain/integration`, the port of `$TS integration-service.ts`) already lists the rows of the old page per OS (macOS: Start ShareX, Chrome, Firefox; with the real LaunchAgent and browser manifests) but nothing in the settings window used it.

| id | red | green |
|---|---|---|
| UI-F-9-01 the three labels of the old page exist, the two browser rows have a store button, the start-up row has none (kittest, texts from `$TS model.ts`) | `Enable Chrome extension support` not found (`logs/F-9-red-01.txt`) | `logs/F-9-green-02.txt` 3 passed |
| UI-F-9-02 a store button is disabled while its row is off and a press reports `Action::OpenUrl` with the `$TS` URL (Chrome Web Store, addons.mozilla.org) | `No nodes found matching ... s-integration-chrome-store` | green; real app: `logs/F-9-e2e-05.txt` (the Chrome switch writes the manifest below a test `HOME`, the button turns on, the launcher log holds the store URL); break-it with a wrong URL → e2e `left: ".../nlkoigbdolhchiicbonbihbphgamnaocX"` (`logs/F-9-breakit-06.txt`) |
| UI-F-9-03 all eight rows of the `$TS` table have their `$TS` label (kittest) | `shell-upload: Show “Upload with ShareX” in the file manager context menu` not found | green |
| UI-F-9-04 `ServiceIntegrations` lists the rows of the service with the window's ids and states; UI-F-9-05 a switch reaches its adapter, a refusal returns the OS's reason, an unknown id is an error | compile error: no `ServiceIntegrations` (`logs/F-9-red-03.txt`) | `logs/F-9-green-04.txt` 2 passed; break-it (Chrome mapped to another id) → `unknown integration chrome` (`logs/F-9-breakit-06.txt`) |
| existing e2e `the_integration_page_lists_the_os_integrations` | asserted the five platform rows | now asserts the macOS rows and the store buttons (9 passed in `settings_window`), 16 passed in `settings_application_sweep` |

- **What changed**: `SettingsHost::open_url` + `Action::OpenUrl` (the window opens it through its host); `render_store_button` (kit `button_ex`, puzzle icon, medium height, enabled only while the row is on); the eight row texts of `$TS` in `en.ftl`; `ServiceIntegrations` (`apps/desktop/src/settings_host.rs`) over the kernel's `IntegrationEnv`, chosen in `lib.rs` when the kernel has it; `NativeSettingsHost` and `SettingsExtras` carry the launcher.
- **Decision D5 applied**: the Rust-only rows (`shell-verbs`, `file-associations`, `native-messaging`) are not shown on macOS (they were all *unsupported* there, removing them deletes no working function). Where no integration service is composed (`compose.rs integration_service`: only macOS) the platform's five switches stay as before, with their texts; NOT VERIFIED on Windows and Linux (no such machine here). No label was added for them: say if you want one.
- **Safety of the real-app case**: it starts the app with `HOME` set to `target/e2e/home-integration`, so the manifest never goes to the user's browser folders.
- **Gate fix found on the way**: `e2e_fakes.rs` unit test UI-F-3-04 (commit 9764756d) lacked `#[cfg(feature = "e2e")]`, so `cargo clippy -p sharex-desktop --all-targets` without the e2e feature failed (`scripted_update` not found); gated now.
- **Parity**: `s-set-01-integration` both themes `size ok, layout differs` (`logs/F-9-parity-08.txt`); structure now equal to the old picture. Differences left for S-04: checkbox/label text weight, row spacing (~2 px), the *Start ShareX* box is unchecked here (the old picture's fixture had it on: data), card height.

### F-10 · Mouse highlighter form in its window (D4)

**Real-run finding**: the window drew one sentence ("The highlighter options are in Task settings → …") and the Start button on a bare panel; the old window holds the full form in a titled card, then the button and a tip with an info glyph (`evidence/s-tool-25.dark.jpg`).

**Design that keeps the rules**: architect I4 forbids a feature to reference another feature, so `tools-screen` cannot call the Task page of `workflows`. The page is drawn by `workflows` (`TaskSettingsWindow::show_page`, the same `render_card`/`render_control` code as the Task settings window, no copy) and the app hands it to the highlighter window as a closure (`MouseHighlighterWindow::with_form`, wired in `apps/desktop`: `app::task_page_form` → `image_host`).

| id | red | green |
|---|---|---|
| UI-F-10-01 the form draws the fifteen controls of the old window by id and no page tree (kittest over a real kernel) | compile error: no `show_page` (`logs/F-10-red-01.txt`) | `logs/F-10-green-02.txt` 2 passed; break-it (show_page draws the whole window) → `no node s-control-thighlightmode` (`logs/F-10-breakit-06.txt`) |
| UI-F-10-02 an edit is one `settings.set` with `section application` and the path `DefaultTaskSettings.ToolsSettings.MouseHighlighterOptions.AutoActivate` (the path `highlighter_spec` reads) | same | same |
| UI-F-10-03 the window puts title, form, button and tip top to bottom, keeps the container id `mh-settings` of `$TS`, and the old sentence is gone | compile error: `run_highlighter_frame` takes 3 arguments (`logs/F-10-red-03.txt`) | `logs/F-10-green-04.txt` 8 passed |
| real window: the fifteen ids are drawn; Ripple size typed and committed saves `RippleSize` 123 in `ApplicationConfig.json` | break-it (window built without the form) → `Timed out waiting for s-control-thighlightmode` | `logs/F-10-e2e-05.txt` 1 passed; suite `tools_screen_windows` 8 passed |

- Also changed because the window needed them: kit-level `render_card_heading` moved from `network_render.rs` to `widgets.rs` (same drawing, now shared), `render_glyph_button` (the small button's code with a height; the toggle has its glyph and 34 px height), the tip with its info glyph, body padding 20 / gap 12 and scrolling. The text key `mh-settings` was removed (no node uses it).
- **What the picture still differs in** (`logs/F-10-parity-08.txt`: both screens `size ok, layout differs`): colour rows (swatch, hex and alpha on one row), 90 px ripple spinners, labels in a left column: plan S-04 item 11, one change for both screens. The window is taller than 820 px until then, so the tip is scrolled out of the 620×820 picture.
- NOT VERIFIED: that the running highlighter *draws* the new size (needs the Input Monitoring grant); the test proves the saved path equals the path the highlighter's option reader uses.

### F-11 · Editor start screen (A8; `s-ed-02`)

**Real-run finding**: the editor without a picture drew a bare window with a title, four small buttons in a column and a plain "Recent files" text; the old app shows a 720×440 card "Start Screen" (`evidence/s-ed-02.dark.jpg`, before: Rust 1238×640 window).

**Source of truth**: `$TS dialogs.tsx:176` (not the plan's "276 px": the code says `width: 300`; the old picture measures 299 px): a `Dialog` `s-ed-02`, width 720, head icon `image` + "Start Screen" + close button; body: error line, then a 300 px column of five big rows (Create new image…, Open image file…, Load image from clipboard, Load image from URL…, Exit; each a tile + title, 62 px, 8 px apart) beside the list of recent files (caption with a history glyph, framed list at least 220 px high, "No recent image files yet." under it); the URL box under both columns; no footer.

| id | red | green |
|---|---|---|
| UI-F-11-01 the card `s-ed-02` is 720 wide and 440 high, five rows 300 wide in the old order inside it, the recent caption beside them | no node `s-ed-02` (`logs/F-11-red-01.txt`, 3 red) | `logs/F-11-green-07.txt` all editor tests pass |
| UI-F-11-02 the Exit row, the close button and Escape each report `Exit` | same | same |
| UI-F-11-03 a recent file shows its file name (not the path) and a click reports the whole path | `no row named a.png` | same |
| kit: a card with no footer is as tall as its content, even above egui's 400-point first-frame area (`a_tall_card_without_a_footer_is_not_cut_short`) | `card height 400` (`logs/F-11-red-03.txt`) | `logs/F-11-green-06.txt`; break-it (the room-to-grow line removed) → kit test `card height 400`, `start_ui` card test `card height 400` and the URL box test (the box did not appear) (`logs/F-11-breakit-09.txt`) |

- **Real finding on the way**: an egui `Area` gives its content only the size it had on the previous frame (400 high on the first), so any overlay card taller than that, or growing later, was cut by its scroll area. `show_card` now offers the card the room of head + body cap + footer (`ui.set_max_height`); `overlay_card_plain` (no footer) added next to `overlay_card` so the old dialog without a footer can be drawn.
- Existing cases kept as they were: `editor-start` (screen marker node) stays as a root node; the URL box now opens *under* the columns and the URL row stays (as in `$TS`); the label of the first row is `$TS`'s "Create new image…" (was "New image…").
- **Harness fix** (`crates/e2e-client/src/editor.rs wait_text`): it answered the first text containing the needle, which is now a single wrapped row of the error label; it answers the longest match (the whole label). The case `a_recent_file_that_no_longer_exists…` was red with the new tree and green after; its expectation is unchanged.
- Real window: `editor_start_and_dialogs` 21 results (20 pass, 1 ignored as before), `editor_start` 3, `cov_e_editor_panels` 11, all pass; `layout_parity s_ed_02` captures the element; parity `size ok, layout close` both themes (`logs/F-11-parity-11.txt`).
- NOT VERIFIED / open: `visual_editor` (Rust-vs-Rust baselines, 8 cases) was red on 2026-12-14 and still is (`logs/F-11-visual-editor-12.txt`); the baselines are not updated per the owner's rule, so they need a decision at S-13. Recent rows have no old picture with files (the old picture shows the empty list only): list rows are NOT VERIFIED visually.

### F-12 · Effects window bottom bar (A9; `s-fx-01`)

**Step 1 (prove it is missing, per the plan)**: the plan said the four picture buttons were perhaps hidden by the open Add menu. The kittest of a tool window listed all seven ids (`footer_depends_on_the_mode`, already green): the buttons existed. What was wrong was the bar itself, measured in the real window (`evidence/s-fx-01.dark.jpg`, before: 1080 px wide capture, buttons in the order Open image, Copy to clipboard, Save, Upload, Package…, Help page, Close, all 34 px high, no glyphs, no spacer, no band colour).

**Spec**: `$TS image-effects-window.tsx:360-380` and `.footer` (`sharex-design.html:444`): `padding 12px 16px; gap 8px; border-top; panel colour`; left group Open image…, Load from clipboard, Package preset…, Image effects page…; spacer; Save image…, Upload image (small buttons, 28 px, with glyphs `folder-open`, `clipboard-paste`, `package`, `external-link`, `save`, `cloud-upload`) and the plain Close.

| id | red | green |
|---|---|---|
| UI-F-12-01 the seven buttons are in the old order on one row, the right group sits at the edge after a spacer (gap > 100, inside the left group < 20), picture buttons 28 px, Close 34 px, same labels for the four same-function buttons | `s-fx-page is not left of s-fx-save` (`logs/F-12-red-01.txt`) | `logs/F-12-green-02.txt` (10 passed) |

- Break-its (`logs/F-12-breakit-04.txt`): right group laid left to right → `s-fx-save is not left of s-fx-upload`; picture buttons at 34 px → `s-fx-open-image height 34`; Package and Page swapped → `s-fx-package is not left of s-fx-page`. File restored (diff against the scratchpad copy empty), suite green again.
- Real window: `layout_parity s_fx_01` captured at 1180×760 (before 1080×760); parity `size ok, layout differs` both themes (`logs/F-12-parity-03.txt`; the remaining differences are the column layout of presets / effects / options / preview = S-09, not the footer). Suites `image_effects_window` 3, `image_effects_window_cases` 5, `image_effects_operations` 5, `cov_d_image_effects` 10: all pass (`logs/F-12-e2e-05.txt`).
- Labels changed to the `$TS` words where the function is the same (D2): *Package preset…*, *Image effects page…*, *Save image…*, *Upload image*.
- **OPEN — owner decision (D10)**: the old *Open image…* and *Load from clipboard* take a new SOURCE picture into the window (`useSource`); the Rust *Open image* opens the finished result in the editor and *Copy to clipboard* copies the result. The functions differ, so I did not relabel them (a "Load from clipboard" label over a copy action would lie) and I did not invent the load behaviour (not in F-12). Needed: either port `useSource` (two new actions) or label the difference.

### F-13 · Scrolling capture window states (A15; `s-cap-03`, `s-cap-04`)

**Step 1 (F-3 `fake_scroll`)**: done in the F-3 commit (`6376d787`); a capture on the scripted page runs for as long as the scroll delay says, so Stop can be pressed in the middle of a run.

**Spec**: `$TS scrolling-capture-window.tsx:70-110`: toolbar band (`.toolbar` 6 px / 10 px, 4 px gap): *Capture...* (primary, glyph `scan-line`; while working *Stop*, danger, glyph `square`), *Upload* (`cloud-upload`), *Copy* (`copy`), spacer, *Options...* (`sliders-horizontal`), a ghost **icon-only** help button (`circle-help`, tooltip text); the body: empty block (glyph, "Select a scrollable window to begin", "Capturing..." under it while the capture works); `StatusBar` (32 px): spinner while capturing / tone glyph + the status text, the size `w × h` in mono at the right end.

| id | red | green |
|---|---|---|
| UI-F-13-01 help is a 28 px icon-only button at the right end after Options (Options right of Upload/Copy, not beside them); toolbar buttons 28 px; band 6 px above and below | `help [[346.8 8.0] - [534.2 42.0]]`: a 187 px text button (`logs/F-13-red-01.txt`, 3 red) | `logs/F-13-green-02.txt` 9 passed |
| UI-F-13-02 the status bar is 32 px, full width, at the window's bottom edge; the size is at its right end | `bar [[8.0 111.0] - [46.5 127.0]]`: a 16 px text row under the body | same |
| UI-F-13-03 the empty state is a centred block with a glyph above the title; "Capturing..." under the title while working | `block [[8.0 64.0] - [224.8 80.0]]`: one 16 px label at the left | same |
| UI-F-13-04 (e2e, real app, scripted page, 5 s scroll delay) Stop brings a running capture back to rest within 10 s | n/a (new case; proven by break-it) | `logs/F-13-e2e-05.txt` 1 passed in 2.2 s; with Stop ignored by the host: `Timed out waiting for the window at rest` after 12.5 s (`logs/F-13-breakit-06.txt`) |

- Break-its (`logs/F-13-breakit-04.txt`): toolbar row left at the 34 px control height → `help [[482.0 9.0] - [510.0 37.0]]`; no hint under the empty title → `no hint under the title`; status bar drawn after the body → `bar [[0.0 180.0] - [520.0 212.0]]`.
- Changes: `crates/ui-kit` `status_bar_with` (the bar's frame with caller-drawn content; `status_bar` / `status_bar_icon` now use it, kit suite 227 passed); `features/domain/scrolling` `model.rs` (`StatusLead`, `capture_icon`, `capture_variant`, `empty_hint`), `render.rs` (toolbar band, `render_toolbar_button`, `render_help_button`, `render_empty`, bar), `window.rs` (the central panel has no margin), `i18n/en.ftl` (*Options...* as in `$TS`); the viewport `scroll-border` is named for the e2e inspector (`e2e.rs`).
- Real window: `layout_parity s_cap_03` opens the job, cancels the region pick with Escape (the job starts a capture at once; the old picture is the window at rest) and captures 900×618; parity `size ok, layout differs` (`logs/F-13-parity-03.txt`). Left in the picture: the status text reads "Window selection cancelled" where the old reads "Ready" (the Rust job cannot open the window without a capture, so *Ready* is not reachable); the empty title sits about 6 px lower than the old one.
- New state `s_cap_04` (`Launch::Scrolling`: fixture screen + scripted page + 5 s delay; a 300 × 168 region is dragged on the overlay; the border window is photographed while the capture runs): size 300×168 equal to the old; parity `size ok, layout differs` (`logs/F-13-parity-07.txt`). **Finding for S-07**: the old frame is `2px dashed #ff4d4d` (dash 5 px, gap 5 px, measured on the old picture); the Rust frame is a solid 2 px line (`window.rs ScrollBorderWindow`), and the recorder border (`s-rec-01`) paints the same solid line over its comment "a dashed frame is the window's own".
- NOT VERIFIED: the *Ready* text with the real job, the help button's tooltip drawing (the kit button sets it; not read in a picture), light theme by eye (`evidence/s-cap-03.light.jpg` composed, not examined).

### F-14 · The viewer shows small pictures at their size (D8; `s-view-01`)

**Spec**: `$TS` `.sx-viewer-image { max-width: 100%; max-height: 100%; object-fit: contain }` inside `.sx-viewer-layer { padding: 50px 90px 54px }` (`shell-styles.ts:118-120`) and owner decision D8: a picture that fits is drawn at its own size, a larger one is fitted down into the padded layer; zoom by the user still enlarges. Before: `picture_rect` fitted to the whole stage and enlarged (a 320 × 200 picture became 2304 × 1440 on the 2560 × 1440 stage).

| id | red | green |
|---|---|---|
| UI-F-14-01 a 320 × 200 picture on a 2560 × 1440 stage is 320 × 200, centred on the padded layer (1280, 718); zoom 2 gives 640 × 400 | `left: [2304.0 1440.0] right: [320.0 200.0]` (`logs/F-14-red-01.txt`) | `logs/F-14-green-02.txt` 9 passed |
| UI-F-14-02 a 4000 × 3000 picture is 1336 high (the layer's height), ratio kept, inside 90..2470 × 50..1386 | `height 1440` | same |
| `picture_fits_then_zooms` (existing, S-VIEW-01) | red with the new rule: it enlarged a 40 × 20 picture to the 400 × 200 stage, which D8 forbids | its data changed to a picture twice the area (the fit and the zoom around the area's centre are still what it checks); this is the one existing expectation changed, because the owner decision outranks the old test |

- Break-its (`logs/F-14-breakit-03.txt`): without `.min(1.0)` → `left: [2137.6 1336.0] right: [320.0 200.0]`; without the padding → `height 1440` and `left: [1280.0 720.0] right: [1280.0 718.0]`.
- `stage_local` (the pointer for zoom-at-pointer) now measures from the centre of the padded layer, so the zoom keeps the picture under the pointer.
- Real app: viewer suites `image_viewer` 1, `image_viewer_cases` 6, `cov_d_toast_viewer` 2 pass (`logs/F-14-e2e-04.txt`). New state `s_view_01` (a 320 × 200 grey file, `viewer.open`): the picture in the window stays 320 × 200.
- **NOT VERIFIED**: the parity verdict. The viewer fills the display, and this Mac's display is 1080 × 1920 (portrait), so the Rust picture is 1080 × 1920 against the old 2560 × 1440 (`size differs`, `logs/F-14-parity-05.txt`). Command for the owner on a 2560 × 1440 display: `cargo xtask e2e --suite layout_parity` then `cargo xtask parity --ids s-view-01`. Seen in the pictures and left for S-12: the old window has a darker backdrop (`rgba(6, 7, 9, .96)`; Rust paints (10, 10, 12)), the status pill reads "2 / 2 | viewer.png | 320 × 200" (the old run had two files), and a previous arrow.

### F-15 · Pin placement on a multi-display Mac (A19) — report only, not changed

The plan says: report only, no code change until the owner decides. Nothing was changed. What the code does today (re-read at `features/domain/pin/src/ui/window.rs:137-160`): `sync_bounds` takes the size of the *current* monitor (`viewport().monitor_size`), asks the hub to place a pin without bounds in the rectangle `(0, 0, monitor width, monitor height)` and then moves the OS window to the hub's answer. The hub places the pin inside that rectangle, which assumes the display starts at the origin (0, 0) of the virtual screen. On a Mac with two displays the second display does not start at (0, 0), so a pin can land outside every display (A19: it opened at (2326, 1482) below a 2560 × 1440 display). Effect on this plan: `s-pin-02` (pin 224 × 124) cannot be photographed on that machine. NOT VERIFIED on a single display; not a `$TS` parity item. **Decision for the owner**: place the pin from the display that holds the pointer (or the primary display's work area) instead of the origin; until then `s-pin-02` needs a one-display machine.

### S-02 · Main window, rail, tile and Tools flyout (`s-shell-01`, `s-shell-01a`, `s-shell-02`, `s-shell-03`)

**Spec** (plan S-02, `03-measurements.md`, design CSS): the stage is the app background; the rail has one right border and no frame stroke; the empty state is a 50 px heading block, a 14 px gap and 34 px hotkey rows 2 px apart; a tile is a card with a 32 px caption bar on top and the picture below (`ThumbnailTitleLocation` Top/Bottom); the Tools flyout is 640 wide, at most 80 % of the window high, scrolls with the old classic 15 px bar, has a 28 px header (*Tools* 18 px, *Edit tools* with the pencil on the left), 11 px/600 upper-case captions with a line, two 34 px columns 2 px apart, and the `$TS` labels.

| id | red (before the change) | green (after) |
|---|---|---|
| UI-S-02-06 (e2e) a tile is titled by the name of its saved file | `left: Some("shot.png") right: Some("shot (2).png")` (`logs/S-02-red-02.txt`) | `main_window` 5 passed (`logs/S-02-green-03.txt`, `logs/S-02-e2e-10.txt`) |
| UI-S-02-04 a tile is a card, title bar above the picture, 12 px apart; Bottom puts it below | `left: (216.0, 186.0) right: (200.0, 184.0)` (`logs/S-02-red-04.txt`) | `main-window` crate green (`logs/S-02-green-05.txt`; 14 tests in `ui_states.rs`) |
| UI-S-02-05 the hotkey rows sit below the heading as the old picture (heading 50, gap 14, pitch 36, row 34) | gap 15 / 13 / 17 on the way (egui's default row spacing), final value from the picture | same |
| UI-S-02-02 the Tools flyout is 80 % of the window high and the wheel scrolls it | `left: 400.0 right: 560.0` (`logs/S-02-red-06.txt`) | same |
| UI-S-02-03 the flyout rows are labelled as the old menu (22 labels, real `build_main_menu`) | red with the old labels: `row s-main-tool-tool-animatedgifmaker` (`logs/S-02-red-07.txt`, labels restored, `diff -q` ok) | same |
| UI-S-02-07 the classic scroll bar has a 15 px track and an 8 px handle (kit) | track 8 wide, handle at x=112 | `sx-ui-kit` 155 + 47 passed |
| UI-F-5 / UI-K-5-06 (existing) | | still green |

- **Break-its** (`logs/S-02-breakit-09.txt`, files backed up to the scratchpad, restored, `diff -q` ok): title setting read the wrong way round → `title [[269.0 213.0] - [467.0 245.0]] in tile [[268.0 62.0] - [468.0 246.0]] left: 151.0 right: 1.0`; 18 px instead of 14 px under the heading → `gap to the first row … left: 18.0 right: 14.0`; a 12 px track → `track [[477.0 8.0] - [489.0 208.0]] … left: 12.0 right: 15.0`.
- **Behaviour fixed on the way**: after a capture is saved the tile now shows the saved file's name (`tasks/src/pipeline/image_steps.rs` `saved()` sets `report.patch.file_name`), as the old tile does.
- **Two existing e2e tests had to change, with the reason** (the plan's spec outranks the old tests):
  1. `cov_e_navigation::ui_f_5_02…` clicked *Index folder* at y=717 in a 720 px window. The flyout is now `max-height: 80vh` and scrolls (the old picture is 576 of 720), so the row is below the fold. The test now wheels the card until the row is inside it, then clicks. Two runs of the suite: 6 passed each.
  2. `task_actions::fs_16_04_show_most_recent_task_first…` failed (`left: ["4","3"] right: ["3","4"]`, `["2","1"]` vs `["1","2"]`) because `tile_ids` read the node list of `ui.inspect`, whose order is not the drawing order (the tile bounds were `[260,54..]` for tile 1 and `[472,54..]` for tile 2, so the grid itself was right). `crates/e2e-client/src/main_window.rs::tile_ids` now sorts by the tile's position (top, then left). Task actions suite 10 passed, twice.
- **Real-app runs**: `main_window` 5, `cov_d_main_window` 4, `cov_e_navigation` 6, `destinations` 23, `shell_main_window` 12, `task_actions` 10, `task_drop_remove` 2, `shell_tray_menu` 18 — all passed (`logs/S-02-e2e-08.txt`, then the three changed suites again in `logs/S-02-e2e-10.txt`).
- **Lint**: `cargo clippy … --all-targets -- -D warnings` for `sx-ui-kit`, `sx-feature-main-window` (ui), `sx-feature-tasks`, `sx-e2e-client`, and `sharex-desktop --features e2e`: no warning; `cargo xtask comments`: `ok (2019 files, 0 baseline exceptions)`.

**Parity** (`cargo xtask parity --ids s-shell-01,s-shell-01a,s-shell-02,s-shell-03`; pictures `evidence/s-shell-0*.jpg`):

| picture | before this step | now |
|---|---|---|
| `s-shell-01` (empty window) d / l | "Close" by eye in `02-differences.md` (no measured numbers kept) | size ok, layout **differs** by the boundary-length rule only: 90 %/90 % (dark: precision 0.899, recall 0.895), 89 %/93 % (light). Each side must reach 90 %, light recall is 0.894 |
| `s-shell-01a` (two tiles, fixture picture) d / l | not captured | size ok, layout differs; card 260..459 × 54..237, caption 55..87, picture 100..224 are the same as the old pixel rows; what remains are lines inside the gradient picture (resampling) |
| `s-shell-02` (rail) d / l | not captured | size ok, layout differs: boundary 86 %/83 %, 85 %/88 %; all 17 rows match (`rows [17, 17]`) |
| `s-shell-03` (Tools flyout) d / l | flyout 400 high (UI-S-02-02 red), size differs | 640 × 576 = old; **light: layout ok**; dark: 91 %/89 % (needs 90 % each) |

- **What is left in these pictures, and what I think it is** (a hypothesis, not proven): the old rail and window text is drawn by Chromium and the Rust text by egui, so glyph edges, the 600-weight tracking and the kbd chips differ by 1–3 px. I did not change `kbd`: it has a 12 px regular face and no border in its width, the spec says 11 px/500 + 2 px, and the buttons' hint caps use the same widget. The same boundary-length rule is what keeps `s-shell-01/02` from `ok`, so I will not call them done.
- **Open, cause not investigated**: the last two flyout rows (*Video converter*, *Video player*) are drawn dimmed (disabled) in the Rust picture and enabled in the old one. I guessed FFmpeg is not found by the e2e app, but I did not check: `which ffmpeg` in my shell prints `/opt/homebrew/bin/ffmpeg`, and I did not look at where the menu builder sets `disabled`. This difference is therefore NOT explained and is part of why the dark flyout picture is still at 91 %/89 %.
- **Difference found, not changed**: the second saved file is named `shot (2).png` by Rust and `shot (0).png` by the old app (different counter start); the spec does not list it, so no change (owner decision).
- **NOT VERIFIED**: light theme of `s-shell-01a/02` examined only through the measures, not by eye; 2× Retina; Windows/Linux.
- **Status**: behaviour DONE; parity of the four ids **not all `ok`** (`s-shell-03` light ok, the other seven pictures differ by the boundary-length rule). S-02 stays PARTIAL.

### S-03 · Step 4 Toast (`s-shell-08`, `s-com-10`)

**Spec**: old picture 400 × 68 (card with 32 px tile at (15, 13), title and one grey line); `notifications.ts:27,74` opens a 400-wide window; owner rule: fixed size. Before: the toast window was 320 × 96 (`kinds.rs`), so the card was 320 × 96.

| id | red | green |
|---|---|---|
| UI-S-03-03 window: 400 × 68 placed with the 10 pt margin; a toast with buttons grows to 400 × 103 (68 + the 1 px line + 34 px row) while hovered and moves so a bottom placement keeps its margin; back on leave; a toast without buttons never grows | with the rule off: `left: [] right: [[400.0 103.0]]` (`ui_placement.rs`, break 1 in `logs/S-03-breakit-01.txt`); with the old `kinds.rs` size 320 × 96: 4 placement tests red (break 2) | `ui_placement` 4 passed |
| UI-S-03-03 a 300-character message stays one line, the card stays 400 × 68 | — (the card was already `toast()`-tested at K-6; this adds the long text) | `ui_ported` green |
| UI-S-03-03 (e2e, real app) the OS window is 400 × 68, 400 × 103 under the pointer, 400 × 68 after | rule off: `Timed out waiting for the toast window's size` (`logs/S-03-red-04.txt`) | `cov_d_toast_viewer` 3 passed (`logs/S-03-green-05.txt`) |
| UI-K-6-04 / UI-S-03-01 text sizes: title 13 px / **500**, grey line **12 px** (old picture: title 43 px wide, line 288 px wide; with 13 px / 600 and 13 px it was 46 and 312) | `title weight left: Name("sx-w600") right: Name("sx-w500")` (`logs/S-03-red-02.txt`) | `notifications` crate green |

- The test measured one thing the first attempt got wrong: the card's own node bounds grow with the button row even when the OS window does not, so the e2e reads the window's screenshot size instead (the first version of the e2e stayed green with the rule disabled, which showed it tested nothing).
- Existing tests moved with the spec (the spec outranks them): `ui_placement` expected corners for a 320 × 96 window; the button-width test used a 320 × 96 window and now uses 400 × 103.
- **Decision I took and the owner may change**: the plan says the card is 400 × 68 and keeps a fixed size, and also that the hover buttons keep working. The old app has a 300 px high transparent window; the Rust shell has no transparent window, so the window itself grows by the button row while hovered. A toast without buttons (the old picture's) never changes size.
- **Parity** (`logs/S-03-e2e-03.txt` for the suites, pictures `evidence/s-shell-08.*.jpg`): size now equal 400 × 68; boundary 39 %/37 % (dark) → 94 %/94 %: **dark `layout ok` for both ids**; light stays `differs` (87 %/84 %): the old window is transparent outside the card's 12 px corners (corner pixels alpha ~0) and the Rust window is opaque, so its corners show the window colour. A transparent toast window needs a shell capability that no plan step and no spec describes: **BLOCKED** (needs the owner's decision).
- **BLOCKED**: the second half of UI-S-03-03, *the main window shows a red notice when the message does not fit*. No spec says what the notice looks like, where in the main window it sits, how long it stays or how it is dismissed, and nothing carries the toast's overflow to the main window today. I did not invent it.
- Eight other e2e suites that mention the toast pass (`logs/S-03-e2e-03.txt`: `app_lifecycle` 45, `pipeline_dialogs` 26, `destination_sharing` 17, `capture_kinds` 3 (+1 ignored), `cov_c_task_editors` 3, `settings_task` 2, `cov_d_empty_states` 0 tests).
- NOT VERIFIED: the hover growth on a real bottom placement (the e2e run places the toast at the default BottomRight, but only its size was read, not whether the grown window stays inside the work area).

### S-03 · Step 1 Start screen (`s-shell-05`)

**Spec**: old picture 1000 × 720: hero panel 46 % wide (divider at x = 459) with a 56 px gradient mark at (40, 44), caption "SHAREX", title 30 px/700, tagline, three 56 px feature cards at y = 222/286/350 (8 px apart), the note pinned to the bottom; settings panel with rows from x = 512 to 956, bordered 38 px switch rows (startup at y = 180), Dark | Light segmented control with icons, six 26 px swatches 8 px apart from x = 758, the hint, *Get started →* pinned bottom right (button bottom 28 px from the window's, right edge 44 px). Before: one plain column of Rust-only facts.

| id | red | green |
|---|---|---|
| UI-S-03-01 hero panel: mark 56 px at (40, 44); three cards 380 × 56 at x = 40, y = 222 + 64 i | break 1 (hero 50 % wide): `the_hero_panel…` FAILED (`logs/S-03-breakit-06.txt`) | `app_windows` 9 passed |
| UI-S-03-01 settings rows: startup row 444 × 38 at (512, 180); follow-theme row 16 px under it; *Get started* right edge 956, bottom 692, 40 high | break 3 (12 px between rows): `left: (512.0, 172.0, 444.0, 38.0) right: (512.0, 180.0, 444.0, 38.0)` | same run |
| UI-S-03-01 six swatches 26 × 26, 34 px pitch from x = 758, one row; the colour input wraps under them | break 2 (input never wraps): `the_swatches_share_a_row…` FAILED | same run |
| UI-S-03-01 (e2e, real app) the startup switch starts off and enabled, flips on a click, flips back (in-memory integration) | break 4 (startup action dropped): `left: (String("False"), true) right: (String("True"), true)` | `cov_d_start_screen` 3 passed (`logs/S-03-e2e-07.txt`) |

- The first behaviour test of the old file (`start_screen_saves_choices…`) failed at the old 720 × 520 size once the layout was rebuilt (the Light segment sat outside the window); it now runs at the window's real default size 1000 × 720 (the spec outranks the old harness size). `cov_d_start_screen` dropped its `ui.resize` to 720 × 1000 for the same reason (the window is 1000 × 720 and its minimum width is larger than 720).
- The `SHAREX_E2E_FAKE_INTEGRATION` switch was parsed but **never applied**, so the real OS integration was in use whenever an e2e started the app with it. It is now applied (`apps/desktop/src/lib.rs`, in memory), which is what makes the startup switch clickable in the e2e without touching the developer's LaunchAgents.
- The panel's left padding is 52 px, not the CSS 44 px: the old picture has the rows start at x = 512 (460 + 52).
- **Parity** (`evidence/s-shell-05.*.jpg`, `cargo xtask parity --ids s-shell-05`): dark boundary 91 %/92 % (was 90 %/79 %), the verdict stays `differs` because of one region, the accent picker. Light 87 %/89 % `differs`.
- **Kept on purpose (D5)**: the old accent control is a native colour-dialog button (swatch + hex + chevron, 121 × 33). Rust keeps its editable hex input (swatch + 84 px edit): removing it would remove the only way to choose a custom accent colour. This is the remaining difference in the accent row (rows 8 px apart in height).
- **Not matched**: the old picture shows *Follow system theme* **on** (so the Dark | Light control is dimmed) and a "SHARE X 00" caption; Rust shows the real defaults (`UseSystemTheme` false in `$TS`) and "ShareX 21". Seeding the follow-theme switch in the layout state would change the theme of the window itself and so the light/dark pairs.
- NOT VERIFIED: the start screen on a 2× display; the text widths of the hero (the layout assertions are geometric, the glyph rows of the picture were compared by eye and by the measurement above).

### S-03 · Step 2 About (`s-shell-06`)

**Spec**: old picture 920 × 540 and `$TS` `shell-styles.ts` (`.sx-about-*`): brand column **320 px** (divider at x = 319; the plan text says 240 px, the picture and the CSS say 320, so the picture is followed) on the panel colour with a glow, padding 36/28, gap 14; mark 64 px / radius 18 at (28, 36); name 22 px / 700; versions list (`auto 1fr`, gap 0/10, 12/16) from y = 135; update card 264 × 52 with a 16 px accent-toned glyph and a bold 13 px status; copyright pinned to the bottom (bottom 36 px above the window's). Sections column from x = 320: padding 28/32, headings 15/20/600, team in rows of two (gap 24/6), links 18 px lines 6 px apart, 20 px between sections, scrolls with the classic bar. Before: one plain column from x = 0 whose Team/Links ran off the 540 px window.

| id | red | green |
|---|---|---|
| UI-S-03-02 brand column: mark (28, 36, 64 x 64); version lines 16 px from y = 135; card 264 x 52, 14 px under the last line; copyright at x = 28, bottom 504 | break 5 (brand column 240 px): `card [[28.0 197.0] - [215.4 249.0]]` (`logs/S-03-breakit-06.txt`) | `app_windows` 12 passed |
| UI-S-03-02 sections: Team heading at (352, 28), members 8 px under it on one row 24 px apart; Links heading 20 px under that row; links 24 px apart | break 5: `team [[272.0 28.0] - [311.7 48.0]]` (left 272 right 352); break 7 (links 8 px apart): `left: 26.0 right: 24.0` | same run |
| UI-S-03-02 a 200 px window: Reddit starts below it, a wheel turn brings it inside; the 15 px bar track is painted only while the column overflows (1 track; 0 in the full-size window) | break 6 (column that does not scroll): `reddit after the wheel: [[352.0 290.0] - [441.1 308.0]]` | same run |
| existing ports `about_shows_versions…`, `update_probe_maps…`, `checking_shows…` | — | green at the new size 920 × 540 (they ran at 520 × 420 before; the spec outranks the harness size) |

- Real app: `shell_app_windows` 10 passed (About opens, brand panel, update panel states, links reach the launcher, every link is a named button), `shell_main_window` 12, `shell_tray_menu` 18, `app_windows` 2 (`logs/S-03-e2e-08.txt`).
- The About e2e `about_opens_from_the_navigation_with_the_versions_and_links` was **flaky** (2 red in 12 runs: `"no tree yet"`, the click on the navigation came before the main window's tree existed). I added the wait for the main window's tree before the click (same expectation); 8 of 8 runs green after.
- The layout state `s-shell-06` now uses a scripted release feed that answers *up to date* (`Launch::UpToDate`), so the card reads "ShareX is up to date." as the old picture does, instead of the failure the sandbox's missing network produced.
- **Parity** (`evidence/s-shell-06.*.jpg`): the brand column agrees with the picture row by row (mark, name, version lines, card text size, copyright); the verdict stays `differs` (dark 53 %/58 %), for two reasons I did not remove: (1) the old list has **Electron, Chromium, Node.js** lines, which a Rust app has no value for (three lines = 48 px, so the card sits 49 px higher); (2) the old picture shows the right column **empty** (the `$TS` component hides it: `TEMPORARY: the right-hand team/links column is hidden`), the plan keeps Team and Links in a scroll area (test UI-S-03-02) and removing them would delete working, tested links (D5), so they stay.
- NOT VERIFIED: the About window on a 2× display; the name's glyph rows against the picture beyond the measured version lines (region 0 reports no difference for the name and version lines).

### S-03 · Step 3 Debug log (`s-shell-07`)

**Spec**: old picture 850 × 600: toolbar band 40 px (+ the 1 px line at y = 40) with four bordered 28 px buttons with glyphs (*Loaded components, Copy all, Open log file…, Upload log…*) 10 px from the left, 6 px from the top, 4 px apart; the log well 12 px in from the sides, from y = 53 to 556, an inset box with the border; the 32 px footer at the bottom edge (top line at y = 568) with "Startup path:" and the link in the link colour. Before: text-only toolbar buttons, a text area of 18 rows, the footer straight under it.

| id | red | green |
|---|---|---|
| UI-S-03-06 toolbar: four 28 px buttons at (10, 6), 4 px apart | break 8 (8 px apart): `the_toolbar_has_four_small_bordered_buttons…` FAILED (`logs/S-03-breakit-06.txt`) | `ui_debug_log` 7 passed |
| UI-S-03-06 well: text at x = 25, 800 wide, from y = 64 to 545; footer bar 568..600 with the link inside | break 9 (well padding 20): `left: (33.0, 784.0, 537.0) right: (25.0, 800.0, 545.0)` | same run |
| UI-S-03-06 / F-APP-21 the newest line stays in view in a 100-line log | break 10 (box does not follow): `left: 1864.0 right: 545.0` | same run |
| existing ports (history, live lines, buttons call the host, upload asks first, Esc, copy all, empty log) | — | green unchanged (window size 866 × 616 harness = the 850 × 600 window) |

- New kit parts: `mono_log_box` (the mono box that follows its end) and `text_link` (`button.link`: link colour, no border). The mono box of the prompts keeps its old behaviour.
- Real app: `shell_app_windows` 10 passed (debug log opens from Debug, new lines arrive live, Loaded components, Copy all, Open log file, Startup path link, Upload log asks first and sends, Esc cancels) and `shell_main_window` 12 (`logs/S-03-e2e-09.txt`).
- The toolbar band needs 7 px below the buttons, not 6: the old line is its own 1 px row under the 6 px padding (found by measuring the well's top, 1 px off).
- **Parity** (`evidence/s-shell-07.*.jpg`): 0.295/0.166 → dark 86 %/97 %, light 87 %/97 %; the verdict stays `differs` for one reason I cannot remove: the old picture's log has three scripted lines, the Rust window shows the app's real log (four longer lines), so one Rust text row has no old row near it.
- NOT VERIFIED: very long lines wrapping at the well's edge (not compared with the old picture); the footer on a 2× display.

### S-03 · Step 5 Actions toolbar strip and toolbar editor (`s-shell-09`, `s-shell-10`)

**Spec** (measured on the old pictures): the strip, 205 × 54, is a pill (1 px `border_strong`, 12 px corners, 4 px padding, parts 2 px apart) 4 px inside the window; the handle is 91 × 36 at (9, 9) (14 px camera glyph at x = 17, bold "ShareX" at x = 44), then a divider cell 9 px wide (1 × 20 px line), then 36 px tool buttons with 18 px glyphs and divider cells for separators. The old pill is 2 px wider than its window, so the window cuts its right border. The editor, 620 × 570: a 49 px toolbar band (10 px sides, 6 px top; *+ Add… ⌄* 98 × 28 at (10, 10), *Remove* with the trash glyph 4 px after it, two 36 px arrow buttons), 16 px padding, and a list card from (16, 65) to (604, 554) whose 34 px rows touch the border (job glyph at x = 27, name at x = 53); a separator row is the caption SEPARATOR (11 px, uppercase, 600, tertiary) between two rules. Before: 136 × 48 strip without pill, text-only buttons, a borderless list of plain text rows, the word "Separator".

| id | red | green |
|---|---|---|
| UI-S-03-07 strip: handle 91 × 36 at (9, 9), divider cell 9 px, buttons 36 px, 2 px apart; the controller asks for 205 | break 11 (parts 6 px apart): `left: (104.0, 9.0) right: (100.0, 9.0)`; break 12 (old width formula): controller tests `size 102x54` vs `size 157x54` (`logs/S-03-breakit-06.txt`) | `ui` 11 passed, controller 6 passed |
| UI-S-03-08 editor: Add / Remove 28 px at y = 10, 4 px apart; arrows 36 px; rows 34 px flush at x = 17, 586 wide from y = 66; card (16, 65)–(604, 554) | break 13 (4 px list padding): `left: (21.0, 578.0, 34.0) right: (17.0, 586.0, 34.0)`; break 14 (12 px band padding): `left: (12.0, 10.0, 28.0) right: (10.0, 10.0, 28.0)`; break 15 (28 px arrows): `left: (206.2, 10.0, 28.0, 28.0) right: (206.2, 6.0, 36.0, 36.0)` | same run |
| existing ports (strip menu and flags, drop hint, editor add / move / remove / Delete, quick task editor) | — | green unchanged |

- New kit parts: `icon_button_glyph` (icon button with its own glyph size; `icon_button_sized` calls it), `menu_button` (glyph before the label, 14 px chevron after it; shares `button_trailing`'s code), `flush_list_box` + `ListRow` (rows touch the border, fill the room that is left and scroll, glyph per row, `rule` rows for a captioned divider; `list_box` keeps its 4 px padding and is the same code). List boxes now publish their rectangle (`set_bounds`).
- **Opener for `s-shell-10`** (was "not written"): list `[RectangleRegion, PrintScreen, None]`, `ToggleActionsToolbar`, right-click the handle, *Edit* (`open_actions_editor`; `states.json` capture true). The strip opener now uses the old driver's list (with the trailing `None`).
- **Window width**: the `$TS` formula is `64 + 36 per job + 12 per separator` and gives 148 for the picture's list, not 205. The picture is 205 wide, which fits `121 + 36 + 36 + 12`; the constant is now 121 and the height 54. For other lists the pill can be 2 px per job wider than the window, as in the old picture. **Open decision for the owner**: fit the window to the pill instead (the picture list would then be 207 wide and `size_ok` would be false).
- **Test corrected, not weakened**: `c02_move_down_reorders…` (`shell_quick_windows.rs`) took "the first button" as the first `s-at-job-` node of the accessibility tree; the tree is not in drawing order (after this change it listed Rectangle region first while Print screen was drawn first, bounds x = 113 vs 151). It now takes the button with the smallest x. Same expectation (Print screen first), checked by position.
- Real app: `shell_quick_windows` 9 passed, `shell_tray_menu` 18, `shell_app_windows` 10, `layout_parity s_shell_09 s_shell_10` 2 (`logs/S-03-e2e-10.txt`); kittests of workflows, effects, upload, tasks, tools-screen and settings (all use `list_box`) 0 failed. clippy `-D warnings` and `cargo xtask comments` clean.
- **Parity** (`evidence/s-shell-09.*.jpg`, `s-shell-10.*.jpg`): `s-shell-09` size ok and layout ok in both themes (boundary 93 % / 100 %; before: size 256 × 48 differs); `s-shell-10` size ok and layout ok in both themes (98.5 % / 100 % dark, 97.6 % / 100 % light; before 0 / 0).
- NOT VERIFIED: `w3_mac_jobs` (opens the strip through the macOS job, touches real OS permissions: `cargo xtask e2e --suite w3_mac_jobs`); the open Add menu (the old one floats over the list at (10, 40), Rust keeps it above the list in the flow; not in a picture); light themes by eye; a strip with more than three entries against the old app.

### S-03 · Step 6 Drop window (`s-shell-11`)

**Spec** (old picture 150 × 150, measured): a card over the whole window, 22 px corners (the corner arc starts at x = 13..15 on the second row), fill `bg_elevated` at 70 %, a 2 px dashed border (6 px dash, 4 px gap, the first dash of the top edge at x = 22), the 24 px upload glyph in the tertiary colour with "Drop here" (12 px, 500, secondary colour) 6 px under it, the block centred (text middle 15 px under the window's middle); all of it at the idle opacity (100 / 255). Hovering with a file: accent border, accent tint, accent glyph and text. The plan text says "16 px radius"; the picture and the `$TS` CSS (`.sx-drop { border-radius: 22px }`) say 22, so 22 was built. Before: the word "Drop here" at the window's corner, no card.

| id | red | green |
|---|---|---|
| UI-S-03-05 card: 22 px rounded fill over the window, ≥ 40 dashes 2 px wide on the middle of the border, text centred 15 px under the middle | break 16 (16 px corners): `left: CornerRadius { nw: 16 … } right: … nw: 22`; break 17 (no dashes): `ui_upload_windows.rs:664` panicked (`logs/S-03-breakit-06.txt`) | `ui_upload_windows` 21 passed |
| UI-S-03-05 behaviour: a dropped file starts the `FileUpload` job, two files two jobs | break 18 (no job is started): `a_dropped_file_uploads_through_the_file_job` FAILED, `left: []` | `ui_drop_window` 9 passed |

- New kit part: `drop_tile` (the card; hover look from `get_drop_tile_look`). The dashes start at the end of the first corner so the pattern of the top edge lines up with the picture.
- Opener (was "times out"): `jobs.run DragDropUpload`, wait for `window.state` of `drop`, then drawn (`open_drop_window`); `states.json` capture true. The earlier timeout came from waiting for a node with bounds before the window existed.
- **Test harness fixed**: `ui_drop_window.rs` built its egui harness without icons and fonts (the old label used the default font); the card uses the kit's weights and a kit glyph, which the shell installs before any window draws. The harness now installs both, as the app does. No expectation changed.
- **Stale e2e expectation found and fixed**: `shell_toast::each_toast_opens_where_its_placement_names` still computed the corners for the old 320 × 96 toast; step 4 made the window 400 × 68 (the picture), so the test failed from that commit on and I had not run the suite. Expected corners are now the same arithmetic on 400 × 68 (right 870, bottom 642, centre 440 / 356). The suite passes: 3 (`logs/S-03-e2e-11.txt`).
- Real app: `shell_toast` 3 passed (includes the drop window opening at its settings' place and Esc closing it), `shell_app_windows` 10, `layout_parity s_shell_11` 1. clippy `-D warnings` (sx-ui-kit, sx-feature-tasks, sharex-desktop + e2e) and `cargo xtask comments` clean; `sx-ui-kit` 155 passed.
- **Parity** (`evidence/s-shell-11.*.jpg`): size ok both themes; layout **differs** in both: the only boundary the tool finds is in Rust (0 vs 1): the x-height line of "rop" is a 24 px run with gaps of at most 2 px, while in the old picture the letters are spaced 1 px wider so the run breaks. It is the text rasteriser (Chrome against egui), not a layout difference: the card, border, glyph and text sit where the old ones do (glyph rows 54..73 against 54..73 in the picture, text peak colour 71 against 77). Not changed further.
- NOT VERIFIED: the hover look with a real file dragged over the window (needs the OS drag; the tint and the accent border are only in the code path `hover = true`, not photographed); the work-area placement on a second display; light theme by eye.

### S-03 · Step 7 Quick task menu (`s-shell-12`)

**Spec** (old picture 320 × 349, measured): a menu card 260 px wide at the window's top-left (1 px `border_strong`, `bg_elevated`, medium corners, 4 px padding), as high as the window; 30 px rows one pixel apart (pitch 31); *Continue* is the bold default command with the accent play glyph; dividers are 9 px boxes (`.menu .ms`: 1 px line, `margin: 4px 6px`, spec L423), so the row after a divider starts 41 px below the one before it; a separator preset is a divider; *Cancel* has the accent × glyph; the window background shows to the right of the card. `.sx-quick-menu { min-width: 260px }`: a longer label widens the card. Before: 320 × 460 window of raised buttons (Continue as a primary button, one button per preset).

| id | red | green |
|---|---|---|
| UI-S-03-04 rows 30 px, 250 px wide inside the card, 31 px pitch, 41 px across a divider, 51 px across two; a long label widens the card | break 19 (divider 6 px): `left: 38.0 right: 41.0` in the tasks test and in the kit test; break 20 (no minimum width): `left: 103.03125 right: 250.0` (`logs/S-03-breakit-06.txt`) | `ui_ported` 18 passed |
| UI-S-03-04 Continue is the default command: it holds the focus (ported test) and Enter alone continues | break 21 / 23 (Continue is a plain command): `quick_task_menu_answers` FAILED at the focus assertion, `enter_on_the_quick_task_menu_continues` FAILED `left: [] right: [QuickContinue]` | same run |
| UI-S-03-04 a separator preset is a divider, not a row (ported `quick_task_menu_answers`) | break 22 (separator preset drawn as a row): `quick_task_menu_answers` and the geometry test FAILED | same run |
| kit: the default command takes the focus, a divider is 9 px | break 19 (kit test `menu_default_command_holds_the_focus_and_dividers_are_nine_pixels` FAILED `left: 38.0 right: 41.0`) | `sx-ui-kit` 156 passed |

- New kit parts: `MenuKind::Primary` (the default command: bold 600, takes the focus while nothing else has it, and the focus is not drawn, as the old `autoFocus` button shows none; pointer and keyboard highlight still draw), `menu_card` (the `.menu` card frame at a given width), `RowSpec.quiet_focus`. **Kit change that reaches every menu**: the menu divider is now the spec's 9 px box with a 6 px inset line (it was egui's `ui.separator()`, 6 px high), so every kit menu with dividers is 3 px taller per divider; the kit tests, `sx-feature-main-window`, `sx-shell` kittests and the real tray menu suite (`shell_tray_menu` 18 passed) are green, the pictures of the other menus are compared in the final `parity` run (NOT VERIFIED until then).
- Window: its height is the card's height (the window asks for it once, 349 for the default presets); the width stays 320.
- **Opener** (was "not written"): mock host, `ShowQuickTaskMenu` on the next PrintScreen job, wait for `quick-task-menu` (`open_quick_task_menu`; `states.json` capture true).
- **Harness fault found and fixed (not in the plan)**: the first pictures of this window were empty (one flat colour, `(32, 36, 38)`, the colour of a window nothing has painted) with the old code as well as the new. Cause, checked with `CGWindowListCopyWindowInfo`: the window at (1120, 243) 320 × 372 lay completely under the developer's editor window (front to back: editor, quick-task-menu, ShareX main, browser); macOS does not paint a window that other windows cover, so the "own pixels" shot was the empty window. Smaller dialogs (`s-pipe-04` 580 × 540, `s-pipe-05` 440 × 260) showed the same: 6 and 7 distinct colours in a sampled grid against 116 and 80 after the fix. `app.windowshot` now floats the window above the others for the shot (a floating level activates nothing, the same call the crop fallback already made), waits 600 ms, takes the picture and puts the level back (`apps/desktop/src/e2e.rs`). `RequestPaintWhileHidden` and `ViewportInfo::occluded` were tried first: the flag read `false` for this window and the request changed nothing. After the change `ui_p_2_01 … 04` (the windowshot tests) pass: 4 passed. Earlier pictures taken while a window was covered would have been blank too; the ones already in `evidence/` show content, so they were not covered.
- Real app: `shell_quick_windows` 9 passed, `interaction_dialogs` 3, `pipeline_windows` 3, `shell_tray_menu` 18, `layout_parity s_shell_12` 1 (`logs/S-03-e2e-12.txt`); `cargo xtask e2e` changed `E2E-REPORT.md` only in dates (diff with dates masked: 0 lines). clippy `-D warnings` (sx-ui-kit, sx-feature-tasks, sharex-desktop + e2e) and `cargo xtask comments` clean.
- **Parity** (`evidence/s-shell-12.*.jpg`): size ok both themes (320 × 349; before 320 × 460); layout ok in light (boundary 100 % / 97 %); dark differs on one row: the old picture's *Save* (x-height only, 5 px tall) has no row in Rust, whose *Save* is drawn 1 px bolder (text rasteriser), not a layout difference; before: 0 % boundary.
- NOT VERIFIED: the focus ring on Tab (the kit's keyboard highlight is drawn on the next row, not compared with the old app); the card opening at a cursor position (the old window is a window, placed by the app); light theme by eye; presets with long labels against the old app; other kit menus' pictures after the 9 px divider (final `parity` run).

### S-03 · Step 8 Quick task editor (`s-shell-13`)

**Spec** (old picture 1000 × 700, measured): a 49 px toolbar band (`bg_toolbar`, 1 px `border` along the bottom) with three 28 px bordered buttons with glyphs (*+ Add…*, *✎ Edit…*, *🗑 Remove*; the last two disabled without a selection) from x = 10, 4 px apart, two 36 px arrow buttons after them, and *↺ Reset…* 10 px from the right edge; 16 px of body padding; a list card from (16, 65) to (984, 601) (`bg_inset`, 1 px border) whose rows touch the border, are 49 px apart with no gap, and have a 13 px title (glyphs start 10 px under the row's top, x = 27) and a 12 px summary in the secondary colour (27 px under the top); under the card a gap of 8 px and the 12 px tertiary hint (box 609..625); a 59 px footer band (`bg_panel`, a line along its top at y = 641) with *Close* (34 px high, 12 px from the band's top, 16 px from the right edge). The `$TS` default window is 760 × 640, the old picture is the window forced to 1000 × 700 (as `s-dest-01`). Before: a toolbar of plain text buttons, no card, title and summary in one colour with no gap, a white hint, *Close* under the list.

| id | red | green |
|---|---|---|
| UI-S-03-09 band, rows, card, hint and footer sit at the measured places (Add at (10, 10) 28 px, arrows 36 px at y = 6, Reset right edge 990, rows 49 px from y = 66 and 966 wide, card (16, 65)–(984, 601), hint at y = 609 16 px high, Close right edge 984 at y = 654 34 px high) | break 24 (rows 48 px): `left: (17.0, 966.0, 48.0) right: (17.0, 966.0, 49.0)`; break 26 (Reset in the left-to-right row): `left: (434.09375, 10.0, 28.0) right: (990.0, 10.0, 28.0)`; break 27 (no gap above the hint): `left: (16.0, 65.0, 984.0, 609.0) right: (16.0, 65.0, 984.0, 601.0)` (`logs/S-03-breakit-06.txt`) | `sx-feature-actions-toolbar --features ui` 12 passed (ui) |
| kit: a two-line row is 49 px high, rows follow without a gap, its accessible name reads both lines | break 24: `left: (48.0, 48.0) right: (49.0, 49.0)`; break 25 (name without the summary): `left: Some("Title") right: Some("Title\nSummary")` and three quick-editor tests that read the row's name FAILED (`left: "Mine"`) | `sx-ui-kit` 157 passed |
| existing ports (list with summaries and hint, add / edit / cancel, move / remove / reset after the confirmation) | — | green unchanged |

- New in the kit: `ListRow.detail` / `RowSpec.detail` (the second line, 12 px, `RowLook.detail` = secondary text colour, dimmed when disabled; row 49 px; the name of the row is the label, a line break, the detail). Toolbar windows share `render_band`, `render_tool_button`, `render_arrow_button` (moved out of the toolbar editor, which now calls them; no behaviour change, its 4 tests and `shell_quick_windows` are green) and `render_hint`.
- Row model: `RowView` has `label` (title) and `detail` (summary) instead of one `"title\nsummary"` string; the accessible name is unchanged (`"Mine\nSave image to file • …"`), so the ported tests that read it pass without edits.
- Detail font: the plan says "11 px"; the picture's summary is 443 px wide for the first row, my 11 px text was 407 px (ratio 1.088), so the summary is 12 px.
- **Opener** (was "not written"): `quick_tasks.open_editor`, wait for `s-qt-list`, resize to 1000 × 700 (`open_quick_task_editor`; `states.json` capture true).
- Real app: `shell_quick_windows` 9 passed (the editor's `o1_*` and the toolbar editor's `c0x` cases), `layout_parity s_shell_13` 1 (`logs/S-03-e2e-13.txt`); `E2E-REPORT.md` changed only in dates. clippy `-D warnings` (sx-ui-kit, sx-feature-actions-toolbar, sharex-desktop + e2e) and `cargo xtask comments` clean; kittests of tasks, main-window, settings, workflows, actions-toolbar all green.
- **Parity** (`evidence/s-shell-13.*.jpg`): size ok both themes; layout ok in light (boundary 98.6 % / 98 %); dark differs on one row: the old picture's *Save* title (x-height only) is a row of its own at y = 376–381 that Rust's does not form (text rasteriser); before: layout differs, "the pictures split into a different number of columns (2 vs 0 full-height boundaries)" (`03-measurements.md`). The title's glyph rows are 77–88 against the old 76–88 (one pixel lower at the top, the same at the bottom; placed there because the other placement made the title and summary two separate rows where the old picture has one block).
- NOT VERIFIED: the open item editor overlay (`s-shell-13` with a draft) and the reset confirmation against the old app (not part of this picture); a list taller than the card (scrolling); the hover and selected look of a two-line row against the old app (the kit's `.li` look, only the first row selected state is in the kit tests); long summaries wrapping.

## S-04 · Settings and Task settings pages (40 screens)

### Step 1 · Frame (search magnifier, page bar, card title, disabled fields)

Baseline before the step (`cargo xtask parity` over the 34 captured `s-set-0*` states, both themes = 68 rows): **5 rows** size ok + layout ok (`s-set-01-print` d/l, `s-set-01-proxy` d/l, `s-set-02-tools-image-editor` d).
First look at `s-set-01` (dark, old vs Rust): no magnifier in the search box; no scroll bar column at x 935–949 (old: track grey 45 with an 8 px handle grey 107, measured with a pixel scan `(935, 61) (936, 45) (939, 107) (947, 45) (949, 81)`); card titles 13 px bold-ish instead of 15 px / 600; a disabled number field drawn so faint its border vanished (old: fill 28,29,33, border 52,53,61, text 86,89,99 — pixel scan of `s-set-01-history.dark.png`).

What changed (kit, so every settings-like window follows):
- `settings_page(ui, theme, …)` scrolls through `classic_scroll_area` (the 15 px Chromium bar of `s-shell-03`, K-6) instead of egui's thin bar; the cards lose those 15 px as the old cards did. Callers: settings and Task settings (`render.rs`, `task_render.rs`).
- `card_heading(ui, theme, title)` (new, `card_action.rs`): 15 px / 600, 20 px line, 2 px under it (`.card-h`, kit CSS). The two settings card renderers use it instead of `ui.heading`.
- `settings_navigation` draws its search box with `text_field_icon(…, Icon::Search, …)` (the magnifier of `$TS` `collections.tsx`: `<Icon name="search" size=16>`).
- Disabled fields (spec `design-kit-rules.md` L81 / L320: `.input.disabled { background: control-disabled; color: text-disabled }`): `get_field_look` gives the disabled fill and text colours and keeps the border; the five field scopes use `add_inert_ui` (egui halves the opacity of a disabled scope; the helper gives the surroundings' opacity back, so a faded card stays faded and a disabled field is drawn at full strength); every typed text takes `get_ink` (egui keeps the normal text colour in a disabled scope).

Tests (written against the spec / old pictures, run red then green):
- UI-S-04-06 `the_frame_has_a_search_magnifier_and_the_classic_page_bar` (`features/core/settings/tests/f3_settings_layout.rs`): a 16 px textured rectangle right before the search edit; a 15 px grey-45 track at the page's right edge with an 8 px grey-107 handle 3 px inside it.
- UI-K-6-02 (existing, strengthened in the same way: track 15 px, handle 8 px).
- UI-S-04-05 `a_disabled_number_field_keeps_its_border_and_takes_the_disabled_fill` (`crates/ui-kit/tests/kit_parity.rs`): fill `control_disabled` (28,29,33) with border `control_border` (52,53,61), both opaque.
- Break-its (`logs/S-04-breakit-01.txt`, `-02.txt`): disabled fill back to the dimmed control fill → red (`no opaque frame … [(#0E_0F_11_66, …)]`); egui fade not undone → red (`(#0E_0F_11_80, #1A_1B_1F_80)`); search as a plain field → red (`no 16 px icon right before the search edit`); no 15 px track → red (`no 15 px track at the page's right edge 942`). Every file restored (`diff -q` clean).

Results (real app, `layout_parity s_set_01 s_set_02`, 34 passed in 188 s, then `cargo xtask parity`): **18 of 68 rows** size ok + layout ok (before: 5). Newly ok: `s-set-01` (d, l; boundary 92 % / 92 %), `s-set-01-history` (d, l; 96 % / 95 %), `s-set-01-upload` (d, l), `s-set-02-capture-ocr`, `-capture-region`, `-general`, `-image`, `-image-thumbnail`, `-tools`, `-upload` (all dark). Gates: `cargo test -p sx-ui-kit` 157 + kit_parity 48 passed; `-p sx-feature-settings --features ui` and `-p sx-feature-workflows --features ui` all suites passed; clippy `-D warnings` (kit, settings, workflows) clean; `cargo xtask comments` ok.
Still different on `s-set-01` by eye (`evidence/s-set-01.dark.jpg`): the three tray-action selects show Title Case job ids and are 187 px wide (old 202 px); *Edit quick task menu…* has no icon (step 2).

### Step 2 · General page (`s-set-01`): tray-action names, 260 px selects, icon on *Edit quick task menu…*

Old picture, measured (pixel scan of `docs/old_screenshot/s-set-01.dark.png`): select frame x 527..786 = **260 px** (Rust 527..766 = 240); text starts at x 539 (= 11 px from the frame: 1 px border + 10 px padding; Rust 536 = 8 px); chevron strokes at x 765..772 (a 14 px box ending 11 px from the right edge; Rust 749..756); the long job name is cut as "Clipboard upload with content vie…". Names come from `$TS packages/i18n/src/en.ts` (`"job.RectangleRegion": "Capture region"`; the others fall back to the humanised member name, `i18n.test.ts` expects "Clipboard upload with content viewer").

Changes:
- Kit `select_button`: text 11 px from the left edge, 14 px chevron whose box ends 11 px from the right edge, text laid out in one row and cut with "…" (`TextWrapping { max_rows: 1, break_anywhere, overflow_character: '…' }`) in the room left of the chevron (`.select { padding: 0 10px; gap: 6px }`, `.select .val { text-overflow: ellipsis }`). Affects every select in the app (all follow the same CSS).
- Settings: the job select uses the catalog name `job.<Member>` (`draw.i18n.tr`) instead of the member split into words; selects are 260 px (`<Select row width="lg">`); action buttons use `button_ex` with the `$TS` `ACTION_ICONS` (`get_action_icon`: editQuickTaskMenu zap, installDevBuild download, export upload, import download, reset rotate-ccw, printSettings sliders-horizontal).
- `features/domain/main-window/i18n/en.ftl`: `job-ClipboardUploadWithContentViewer` was "Upload from clipboard with content viewer" (a Rust-only text); now "Clipboard upload with content viewer" as `$TS` / the old picture. One line; no test or other file pinned the old text (`grep`).

Tests: UI-S-04-07 `a_select_pads_its_text_and_cuts_a_long_one_with_an_ellipsis` (kit: red `the text starts 8 px from the left edge, left: 8.0, right: 11.0`), UI-S-04-08 `the_tray_actions_show_job_names_in_260_px_selects_and_the_quick_menu_button_has_an_icon` (settings: red `no select shows "Open main window": [… "Open Main Window" …]`). Break-its (`logs/S-04-breakit-03.txt`, `-04.txt`): no overflow character → red (`line does not end with an ellipsis, left: Some('w')`; my first try asserted `galley.elided`, stayed green, so the assertion was too weak and I replaced it with the last glyph of the painted line); select width 240 → red (`[[535.0 443.0] - [775.0 477.0]]`); no icon → red (`no 16 px icon inside the button`); member split into words → red (`no select shows "Open main window"`). All files restored (`diff -q`).

Result (real app, `layout_parity s_set_01 s_set_02`, 34 passed in 184 s): `s-set-01` size ok + layout ok both themes, boundary 96 % / 95 % (dark), 96 % / 95 % (light) (before step 2: 92 % / 92 %); the three selects now read "Open main window", "Capture region", "Clipboard upload with content vie…"; parity rows ok still 18 of 68 (no regression from the select change on the other pages). Gates: `cargo test -p sx-ui-kit` all green (kit_parity 49), settings and main-window suites green, clippy `-D warnings` and `cargo xtask comments` clean.

### Step 3 · Theme page (`s-set-01-theme`): the colour input is the old dropdown

Old picture (pixel scan of `s-set-01-theme.dark.png`, row y 239..272): one frame x 527..651 (125 px wide, 34 px high, 1 px border control-border), a 22 px swatch at x 534..555 (border control-border-hover), the hex "#0000C0" starting 8 px after it (x 564), a 12 px chevron, no inner text-field frame. `$TS misc.tsx` `ColorInput` is `<label className="picker">` (swatch, value, chevron) with a native `<input type="color">` over it; kit CSS `.picker { gap: 8px; height: 34px; padding: 0 8px 0 6px; border: 1px solid control-border; background: control-bg; font-weight: 500 }`, `.swatch { 22px; radius 5px }`, `.picker > .ic:last-child { font-size: 12px; tertiary }`.

Changes (kit, used by the Theme page, Task settings, start screen, pin, effects, monitor test):
- `color_input` draws that one frame (hover fill `control-hover`) and a click opens a popup with the hex edit (`<id>-hex`, same typing rules as before: valid hex updates, invalid keeps). The closed control is a button named by its label (value = hex).
- **Open item (not invented):** the old control opens the OS colour panel. The platform trait `Dialogs::pick_color` exists (macOS via `osascript choose color`), but the kit cannot reach it and wiring all eight callers to the host is not in the plan; the popup holds only the hex edit, so no colour is lost compared with the Rust control before this step. egui's own colour square was tried first and rejected: its numeric row draws the "📋" glyph, which no bundled font has (`No glyph for "📋"` panic in the settings tests), and its extras are not in the old control.
- Test edits caused by the new interface (the behaviour asserted is unchanged): kit `color_input_parses_hex` now clicks `s-color`, then types into `s-color-hex`; settings `type_accent` does the same for `s-control-accentcolorhex` (`-hex`). The three accent tests (`the_accent_colour_stores_a_canonical_hex_value`, `a_lower_case_accent_colour_is_stored_in_upper_case`, `text_that_is_not_a_colour_is_not_stored_as_the_accent`) pass unchanged in what they assert.

Tests: UI-S-04-09 `a_colour_input_is_one_picker_frame_with_the_swatch_the_hex_and_a_chevron` (kit; red first: `the picker frame [[55.0 9.0] - [139.0 41.0]] left: 32.0 right: 34.0`), UI-S-04-03 `the_theme_select_shows_only_while_follow_system_theme_is_off` (settings; the behaviour already existed, so it passed at once = control; break-it red). Break-its (`logs/S-04-breakit-05.txt`): Theme select visible when it should be hidden → red (`the Theme select is shown while Follow system theme is on`); swatch 20 px → red (`the frame is 123.78125 px wide, 66 + the 59.78125 px text expected`). Files restored (`diff -q`).

Result (real app): the accent row now matches the old frame by eye (`evidence/s-set-01-theme.dark.jpg`). `s-set-01-theme` still **differs** (dark 53 % / 56 %, light 54 % / 57 %): the old picture was taken with *Follow system theme* **on** (card has one row), the parity harness must switch it **off** to force dark/light (`crates/e2e-client/src/parity.rs` `use_theme`), so Rust shows the Theme select row and everything below moves 46 px (`horizontal boundary y=335 … nearest in Electron y=289 (off by 46)`). This is the "state differs" case the plan lists; not changed (seeding follow-on would make the window follow the OS appearance and break the dark/light pair). Gates: kit 157 + 50 passed, settings suites green, clippy `-D warnings` (kit, settings, workflows, pin, effects, tools-screen, shell) and `cargo xtask comments` clean.

### Step 4 · Paths page (`s-set-01-paths`): personal folder row, previews, *Open…*, field widths

Old picture (pixel scans of `s-set-01-paths.dark.png`) and `$TS folder-editors.tsx`, `control-view.tsx`:
- Personal folder card: one row = mono path box (frame x 281..754 in the card, 34 px high) + small *Browse…* + small *Open…* (28 px, 8 px apart), then "Preview: …" (12 px mono, tertiary, line 16), 8 px under the box; then the hint. Screenshots card: "Custom screenshots folder:" box 260 px (`<TextField mono width="lg">`) + small *Browse…*; "Sub folder pattern:" boxes fill the control column to the card's inner right edge (`<TextField row>` has no width); "Preview: …" + *Open…* (small).
- Vertical rhythm (glyph rows, old vs Rust after the change): title 78-89 / 79-88, box 107-140 / 107-140, preview 151-160 / 151-160, hint 182-191 / 182-190, next card 209 / 208 (1 px), rows 251 / 249, 281 / 281, 320 / 319, 365 / 364, 411 / 410, 447 / 446.

Changes: `render_personal_folder` = `render_folder_row` (mono box with the "Default" placeholder, small *Browse…* and *Open…*) + `render_preview` ("Preview: <path>", `set-paths-preview`); `render_screenshots_folder` = preview + small *Open…*; both in a scope with 8 px line spacing (`.v.g8`). Text rows fill the column (was 320 px), folder rows are 260 px mono boxes with a small *Browse…* (`render.rs`). *Open…*: new `Action::OpenPath` and `SettingsHost::open_path` (the desktop host hands the folder to `Launcher::open_path`, the same launcher the other host method uses); the screenshots *Open…* is `Run("open-screenshots-folder")` = command `jobs.run {job: "OpenScreenshotsFolder"}`, the job that already exists. i18n keys `set-open`, `set-paths-preview`, `set-paths-default`. The e2e helper reads the folder now from the box `s-personal-folder-path` (the preview line reads "Preview: <folder>").

Tests (all written first, red): UI-S-04-10 `the_paths_page_has_the_personal_folder_row_the_previews_and_the_open_buttons` (red: compile error, no `Action::OpenPath`; later red `preview … under …: left: 12.0 right: 8.0`), UI-S-04-11 `a_text_row_fills_its_column_and_a_folder_row_is_a_260_px_box_with_a_small_browse` (red: `the pattern box [[544.0 366.0] - [846.0 398.0]] does not end at the card's content edge`), the `open-screenshots-folder` case in `the_quick_task_print_and_dev_build_buttons_run_their_commands` (red: `open-screenshots-folder sends nothing`), UI-S-04-12 `the_settings_host_opens_a_folder_through_the_platform_launcher` (desktop, host → recording launcher), UI-S-04-13 real app e2e `the_open_buttons_of_the_paths_page_open_the_personal_and_the_screenshots_folder` (launcher recorder `platform.fake.shell.log`; no file manager opens). Break-its (`logs/S-04-breakit-06.txt`, all red, files restored with `diff -q`): B1 personal *Open…* sends nothing, B2 text rows 320 px, B3 folder box 230 px, B4 job mapping renamed, B5 host `open_path` does nothing, B6 (real app) screenshots *Open…* runs an unknown job (`Timed out waiting for the launch of the screenshots folder`), B7 (real app) the window drops `OpenPath` (`Timed out waiting for the launch of the personal folder`).

Result: `s-set-01-paths` is `size ok, layout differs` (dark 79 % / 84 %, light 80 % / 85 %). Cause measured, not assumed: the harness's personal folder is the real temp folder (`/var/folders/.../sharex-e2e-<pid>-0`), so the screenshots preview wraps to two lines (+16 px) while the old picture shows a host-abbreviated path ("Preview: …"). Experiment (`logs/S-04-experiment-paths-short-preview.txt`, code reverted, `diff -q` clean): with both preview texts forced to "…" the row is `layout ok` in both themes (dark 92 % / 91 %, light 93 % / 92 %). The same recapture of the neighbouring pages shows no regression (`s-set-01-proxy` 95.6/95.6 → 96.8/96.7; `s-set-01`, `-history`, `-print`, `-upload` stay `ok`).

Open items (not invented, not changed): (1) the screenshots preview does not include the sub folder pattern ("…/Screenshots/0000-00" in the old picture; `$TS` re-reads the folder when `saveImageSubFolderPattern` changes): the settings window has no name-pattern evaluator or clock, adding one needs a new dependency on `sx-name-pattern`, so it is left for the owner's decision. (2) The personal folder box shows the folder in use and is read-only (the `$TS` box is editable with the stored path, empty = placeholder "Default", saved on Enter); Rust changes the folder through the *Change the personal folder* dialog (*Browse…*), which stays. (3) The e2e machine's display is 1080 x 1920, so `main_window_opens_at_the_saved_size_and_position` fails in `app_lifecycle` (x 120 becomes 80 = 1080 − 1000; recorded in `E2E-REPORT.md`, not caused by this step). Gates: settings 13 suites green, `sharex-desktop` `settings_integrations` 3 passed, `app_lifecycle` 45 of 46 passed (the display case above), clippy `-D warnings` (settings `--all-targets`, desktop `--features e2e --all-targets`) and `cargo xtask comments` clean.

### Step 5 · Integration page (`s-set-01-integration`): row spacing

`$TS integrations-editor.tsx`: the page is `.v` (8 px between rows), a row is `.v.g4` (4 px between the switch, its note and its store button). Pixel scan of the old picture (dark, x 284..330, glyph rows): switch rows 108-123 and 134-149, store button 155-188, next switch 198-213, button 219-252. Rust before: 108-123, 138-153, 167-200, 214-229, 243-276 (every gap was the card's 12 px). F-9 (rows, labels, store buttons) was done before; this step is only the spacing.

Change: `render_integrations` scope with 8 px line spacing, `render_integration_row` scope with 4 px (`render_editors.rs`). Test UI-S-04-14 `the_rows_are_8_px_apart_and_the_lines_inside_a_row_4_px` (`ui_integration.rs`; red first: `left: 12.0 right: 8.0`). Break-its (`logs/S-04-breakit-07.txt`, restored with `diff -q`): B8 rows 12 px apart → red, B9 lines inside a row 8 px apart → red.

Result: pixel rows after the change, dark: `(108,123) (134,149) (155,188) (198,213) (219,252)` — identical to the old picture; light: all rows within 1 px (store button text 164-179 vs 165-178). Parity: **light `size ok, layout ok`** (95.3 % / 94.1 %); **dark still `layout differs`** (93.8 % / 78.4 %): the tool does not find the faint frame of the two disabled store buttons in the Rust dark picture (`horizontal boundary y=155 … nearest in Rust: y=147`), although a pixel scan finds the frame at y=155 and 188 (`(37,37,42)` over the card), i.e. a detection threshold on a border of 8 levels, not a position difference. The dark Rust PNG is also 2 levels darker everywhere (card `(29,29,33)` where the kit constant and the design say `(31,32,37)`), so the window screenshot goes through a colour conversion (`REPORT` caveat on `app.windowshot`); not changed. State differs in the old picture: *Start ShareX when the computer starts* is checked (the Rust harness has the integration off). The Rust button frame is 2 px wider (x 281..548 vs 281..546, text width of the font).

### Step 6 · Main window page (`s-set-01-main-window`): the thumbnail size is one row

Old picture (pixel scan, dark): label column, then width box x 527..636 (110 px, 34 px high), 8 px gap, "×" (13 px, primary text, 8 px advance), 8 px gap, height box x 661..770 (110 px), 8 px gap, *Reset* x 779..833 (55 px wide, 28 px high, rows 186..213). `$TS control-view.tsx` `renderSize`: `renderPlainRow(label, <NumberField width="sm"/> <span>×</span> <NumberField width="sm"/> Reset)`, the row's `.ctl` is a flex row with `gap: 8px`. Rust before: label above, width box, height box and *Reset* each on its own line, boxes 120 px.

Change: `render_size` = `form_row(label, width box, "×", height box, small Reset)` with 8 px between them; boxes 110 px; *Reset* is the small button. Test UI-S-04-15 `the_thumbnail_size_is_one_row_with_two_110_px_boxes_a_times_sign_and_a_small_reset` (red first: `not one row: [[298.0 220.0] - [386.0 252.0]] [[298.0 266.0] - [386.0 298.0]] [[289.0 311.0] - [353.9 345.0]]`). Break-its (`logs/S-04-breakit-08.txt`, restored with `diff -q`): B10 gaps 12 px → red (`left: 12.0`), B11 boxes 120 px → red (`left: 120.0`), B12 no "×" → red (`No nodes found`).

Result: `s-set-01-main-window` **`size ok, layout ok`** both themes (dark 97.3 % / 96.0 %, light 97.3 % / 96.6 %; before 64 % / 63 %). Difference left: the old picture masks the numbers ("000 × 000"), Rust shows the stored 200 × 150. Gates: settings suites green, real-app `settings_window` e2e 9 of 9 passed (it reads the three ids of this editor), clippy `-D warnings` and `cargo xtask comments` clean.

### Step 7 · Clipboard formats (`s-set-01-clipboard-formats`) and the Task Actions page (`s-set-02-actions`): inset list box, icons, hint

`$TS clipboard-formats-editor.tsx` / `editors.tsx`: the editor is `.v` (8 px) = its own `.hint` line, a `.list` (inset colour, 1 px border, 4 px padding: empty = 10 px high) with a row per entry, then `.h.g8` buttons with a 16 px icon each (`plus`, `pencil`, `trash-2`, `copy`). Pixel scan of the old picture: hint 109-121 and a second hint 137-149 (the card's note and the editor's own hint, the same text twice), list 159-168, buttons 177-210. Notes and hints are `<div className="hint">`: 12 px, tertiary `#7A7D88`, line 16 (kit CSS `.hint`; the plan's "11 px" is not what the CSS says, the old pixel colour `(122,125,136)` is `#7A7D88`).

Changes: kit `hint_label` (a `.hint` line), `inset_list_box` (the `.list` with `ListRow`s that can hold a second line) and `inset_list_frame` (the frame around rows the caller draws, e.g. check boxes). Settings: `render_note` and the control hint use `hint_label`; the formats editor draws its hint, the list box (`s-format-list`, rows `s-format-row-N` with the description and the format under it) and the three icon buttons. Task settings (`workflows`): notes/hints use `hint_label`; the Actions programs sit in `inset_list_frame`, the list buttons carry their icons (`add`, `edit`, `remove`, `duplicate`; the filter/toast buttons `update`, `up`, `down` have none in the old window's text buttons and keep none), 8 px between list and buttons; text of `t-actionsHint` is the `$TS` one with "→" (`task-pages.ts:398`).

Tests (red first): UI-S-04-04 `the_clipboard_formats_page_has_a_list_box_and_buttons_with_icons` (`f3_settings_layout.rs`; red: `no list box`): list and rows exist, texts painted, the hint painted twice in 12 px tertiary on a 16 px line, 16 px icon in each button, Edit/Remove off until a row is selected, a row click reports `Select(1)`. UI-S-04-16 `the_actions_page_has_an_inset_list_box_buttons_with_icons_and_a_grey_hint` (`f3_task_layout.rs`; red: `no inset list frame above the buttons`, then `left: 12 right: 8` for the gap). Break-its (`logs/S-04-breakit-09.txt`, `-10.txt`, all red, restored with `diff -q`): B13 Edit always on, B14 no button icons, B15 no editor hint, B16 list box other id, B17 hint in the secondary colour; B18 programs outside the frame, B19 Duplicate without icon, B20 hint with ">" , B21 note as plain label. (A first attempt of B13 did not apply because rustfmt had re-wrapped the text; the log was redone with the exact text and the first result is not counted.)

Result: `s-set-01-clipboard-formats` **`size ok, layout ok`** both themes (dark 94.5 % / 93.1 %, light 95.4 % / 96.5 %; before 71 % / 51 %). `s-set-02-actions` card region matches (list bar, four icon buttons, hint with "→"); the row stays `layout differs` (dark 92.4 % / 96.4 %, light 92.6 % / 83.2 %) because of the navigation of the Task window: the Rust *Task* row is drawn as a framed button (y 54-88) where the old one is a plain row, and the old nav has a scroll bar (F-7 / step 10). Same recapture of all 13 `s-set-01*` states: `s-set-01-integration` is now `ok` in dark as well (94.4 % / 93.9 %), no regression elsewhere (16 of 26 rows ok; `s-set-01-paths`, `-theme`, `-checklist`, `-settings`, `-advanced` still differ). The 21 `s-set-02*` states: 9 of 42 rows ok, all dark (`-capture-ocr`, `-capture-region`, `-general`, `-image`, `-image-effects`, `-image-thumbnail`, `-tools`, `-tools-image-editor`, `-upload`); the eight that were ok after step 1 are still ok, `-image-effects` is new; no light row is ok.

Open items: (1) rows of the Task Actions list are check boxes inside the frame; clicking a row does not select it (`state.row` is only set by `render_rows` lists), so *Edit…*, *Remove* and *Duplicate* stay off, while `$TS` selects on a row click — pre-existing, not changed here. (2) The old Clipboard formats picture shows the hint twice; Rust reproduces this on purpose (`$TS` draws the card note and the editor hint). Gates: settings 13 suites, workflows suites, kit lib tests green; real-app `settings_window` 9 of 9 and `cov_c_application_settings` 1 of 1 (they click `s-format-row-N`); clippy `-D warnings` (settings, workflows, kit) and `cargo xtask comments` clean.

### Step 8 · Checklist page (`s-set-01-checklist`; `s-new-02` not done)

Old picture `s-set-01-checklist` and `$TS checklist-list.tsx` / `kit-css .chk-*`: the card has one heading row ("Checklist" with the Refresh icon at its right end, a 28 px row: `CardAction` portals the button into the heading), the intro (`small muted`, 12 / 16 px, secondary), then **one framed list** (`.chk-list`: inset fill, 1 px border, radius 8) whose rows are lines divided by 1 px borders: padding 10 / 12, tile 32 px (`.tile.sm`, radius 6, status colour at 15-16 %, 16 px glyph), a text column (name 13 px / 600 on an 18 px line, reason 12 / 16 px secondary, extra line, 2 px gaps), a status **pill** (`.badge`, 22 px high, 12 px glyph + 12 px text) in a 130 px slot, 8 px, then a 170 px slot with the small *Open System Settings* button (28 px, a 16 px `external-link` icon). Pixel scan of the old picture: frame y 143..577, dividers y 200, 273, 330, 387, 444, 519 (rows 56, 72, 56, 56, 56, 74, 56 px), tile x 294..325, pills end x 717, button x 723..895.

Changes. Kit: `status_tile`, `status_pill` (new `widgets/status_pill.rs`, same tone family as the dialog head tile), `card_heading_action` (title row with an action at its right end, a 28 px row whatever `interact_size` the window style has). `sx-shell`: `PagePanel::action` (default: nothing) so a host panel can draw a button into the heading of the card around it. Permissions: `show_checklist` draws the intro and the list (no heading of its own any more), `show_checklist_action` draws Refresh (ghost 28 px icon button), `ChecklistPanel::action` calls it; `RowStyle.list` selects the list look (the onboarding window keeps its card rows, `s-new-01` is not part of this step). Settings: the Checklist card's heading is `card_heading_action` with the panel's action; every other card keeps `card_heading`.

Tests (red first: all four layout tests failed with `one inset frame with a 1 px border and an 8 px corner, found []`): UI-S-04-17 `the_rows_are_one_inset_list_with_dividers` (frame 628 x 416, six dividers, pitches 73/57/57/57/57), UI-S-04-18 `each_row_starts_with_a_32_px_tile_in_the_colour_of_its_status` (tone fills 15/16 %, glyph inside, 13 px from the frame edge, 12 px under the top divider), UI-S-04-19 `the_status_is_a_pill_with_a_glyph_and_the_pills_line_up` (22 px pills, 12 px glyph, right edges 8 px left of the 170 px slot in all seven rows), UI-S-04-20 `a_long_reason_wraps_before_the_pill` (two lines, ends 12 px before the slot), UI-S-04-21 `the_refresh_button_sits_in_the_heading_row_at_the_right_end` (one heading text, 28 px button level with it, the rig uses the window's 34 px `interact_size`), UI-S-04-22 `the_panel_action_sits_in_the_checklist_cards_heading` (settings crate, host panel with an action). One existing expectation changed because the picture says so: `the_ffmpeg_row_shows_its_path_and_version` asked for 24 px between the detail line and the next row's text (12 px padding of the old card rows); the list rows have 10 + 1 + 10 px, so it now asks for 21 px. Break-its (`logs/S-04-breakit-11.txt`, all red, files restored with `diff -q`): B22 no dividers, B23 warning tile in the success colour, B24 pill without glyph, B25 text column ignores the actions, B26 heading row takes the window style's 34 px, B27 settings card keeps the plain heading, B28 pill slot left-aligned.

Result (real app, `cargo test --profile e2e … s_set_01_checklist`, `cargo xtask parity --ids s-set-01-checklist`): **dark `size ok, layout ok`** (precision 0.971, recall 0.964; before 0.29 / 0.26); **light `size ok`, layout `differs`** (0.963 / 0.944) with one reported difference, "region 2: row at y=215-245 in Electron is at y=215-263 in Rust" — the Accessibility row; the pixel scan of both light pictures says otherwise (row 1 columns identical: tile 294-325, pill 635-717, button 723-895; Accessibility text rows 215-227 / 233-243 / 249-261 against 215-226 / 234-243 / 250-261; tile colour (204,221,217) against (204,220,217)), so the tool's row grouping of that row is the cause, not the drawing. Composed pictures `evidence/s-set-01-checklist.{dark,light}.jpg` look identical by eye. The status differs by one detail: the old picture's FFmpeg row says "0.0.0", Rust shows the real FFmpeg version of this machine.

**`s-new-02`: NOT DONE.** The old picture is 662 x 538, a crop of the same page to the union of the `s-checklist-` ids (driver `lib.py`: margins 16 / 52 / 16 / 16) with mixed statuses (Not granted, Needs attention). The Rust suite has no such crop (only one element id), and the app's `SHAREX_E2E_PERMISSIONS` fake can say granted / denied but never "unknown", which is what gives "Needs attention". I added a capture state, saw `size differs` (950 x 720 against 662 x 538) and removed it again instead of keeping a row that cannot match. What would be needed: an `ids` crop in `crates/e2e-client/src/parity.rs` and an error answer in `FakePermissions`. The shared layout is verified by `s-set-01-checklist`; the four tones are covered by UI-S-04-18/19.

Gates: permissions tests 5 suites (the checklist one 16 of 16), settings 13 suites, kit 157 lib tests and kit suites, shell suites green; clippy `-D warnings` for permissions, settings, kit, shell clean; `cargo xtask comments` ok (2021 files); real-app e2e `checklist_page` 2 of 2, `settings_window` 9 of 9, `shell_app_windows` 10 of 10 (includes the case that clicks the open buttons of the Checklist page).

### Step 9 and the navigation part of step 10 · Settings pages, the column that scrolls, the bar's two lines

Step 9 (`s-set-01-settings`, `-advanced`, `-print`, `-history`, `-upload`, `-proxy`): the button icons (Export, Import, Reset…) and the `.hint` lines were already drawn by steps 6-7; the recapture shows `s-set-01-settings` pixel-identical by scan (hint line rows 109-121 / 125-137 in the old picture, 110-121 / 126-137 in Rust, tile colours and text colours the same within 1 level). The tool still reports `layout differs` for it (dark 0.957 / 0.949, light 0.952 / 0.931) because the first hint line starts one pixel row lower in Rust (an ascender row that does not pass the tool's threshold), which makes the gap between the two hint lines 4 rows instead of 3 and the tool's `band_gap` is 3, so the two lines are not one band any more. That is text rasterisation, not layout; nothing was changed for it. The labels from `$TS` (D2) and the 260 px selects of the Task pages are part of the Task pages below.

What the old pictures of the Advanced page and of every Task page showed, and the cause: Chromium's classic scroll bar. (1) The old Task navigation scrolls as one column: the bar's track (15 px, x 224..238, `(61,61,61)` / `(81,81,81)` side lines in dark, `(232,…)` / `(237,…)` in light, thumb 107 / 193) runs from y 4 to 713 beside the search box, whose frame is 200 px wide (12..212) instead of 215 px, and the first page row is 10 px under the search box (Rust: 8). The content is 7 px taller than the window, so the bar shows. (2) Every old bar (page and column) has a 1 px line at each side of its track; the Rust track had none, so the old picture has a full-height boundary line that Rust lacked, which is what "2 vs 1 full-height boundaries" in 20 light rows was.

Changes. Kit: `classic_scroll_area` paints the two side lines (dark 61 / 81, light 232 / 237) inside the 15 px track; `settings_nav` puts the padding inside a `classic_scroll_area`, so the whole column (search box and tree) scrolls under one bar; `settings_navigation` no longer has a scroll area of its own and leaves 2 px more under the search box (10 px). Capture: `open_workflow_task_page` clicks the empty top margin of the page after reaching a row below the fold through the search box (the box kept the keyboard focus and the pointer rested on the first row, which showed as a focus ring and a highlighted "Task" row that the old pictures do not have; the old driver clicked the row in the scrolled list).

Tests (red first): UI-S-04-23 `the_classic_scroll_bar_track_has_a_line_at_each_side` (red: `left [] right []`; dark and light grey values from the pictures), UI-S-04-24 `the_navigation_column_scrolls_as_a_whole_with_a_10_px_gap_under_the_search_box` (red: `a track`; then, after the first implementation, `search … first row …` 11 px apart because the node is the edit rect inside the 1 px frame, fixed in the test). The old kit test UI-K-6-03 `the_settings_navigation_scrolls_and_shows_its_scroll_bar` now draws the column through `settings_nav` (that is where the scrolling lives now); its claim is unchanged. Break-its (`logs/S-04-breakit-12.txt`, all red, restored with `diff -q`): B29 left side line moved off the track, B30 search gap 0, B31 nav column without the scroll area (a first version of B31 that panicked with `unreachable!()` proved nothing and was removed from the log).

Result (real app, all `s_set_01*` and `s_set_02*` states recaptured, `cargo xtask parity` on the 34 `s-set-0[12]*` ids with a Rust picture): **40 of 58 rows `size ok, layout ok`** (before this step: 25 of 58; the 10 rows `s-set-01a`, `s-set-02a-d` have no Rust capture state yet). Now ok in both themes: `s-set-01`, `-advanced`, `-clipboard-formats`, `-history`, `-integration`, `-main-window`, `-print`, `-proxy`, `-upload`, `s-set-02-capture-ocr`, `-capture-region`, `-capture-screen-recorder`, `-general`, `-image`, `-image-effects`, `-image-thumbnail`, `-tools`, `-tools-image-editor`, `-upload`, and (after the capture fix) `-actions` and `-watch-folders`. Still `differs`: `s-set-01-checklist` light (tool row grouping, see step 8), `s-set-01-paths` (long temp path wraps, step 4), `s-set-01-settings` (rasterisation, above), `s-set-01-theme` (old has Follow-system-theme on), `s-set-02` root, `-advanced`, `-capture`, `-defaults`, `-general-notifications`, `-tools-mouse-highlighter` (step 11), `-upload-clipboard` dark, `-upload-file-naming`, `-upload-filters`. Side effect checked: the shared bar lines made `s-shell-03` (tools flyout) dark `layout ok` as well (0.91 / 0.91; before it failed only the 90 % boundary-length rule); `s-shell-06` (About) is unchanged (`differs`, step S-03's rebuild).

Gates: kit 157 lib tests + 52 kit_parity + dialog suites, settings 13 suites, workflows suites, permissions suites, shell suites green; clippy `-D warnings` for kit, shell, settings, workflows, permissions and `sharex-desktop --features e2e` clean; `cargo xtask comments` ok; real-app e2e `settings_window` 9 of 9, `cov_c_application_settings` 1 of 1, `settings_task` 2 of 2, `settings_application_sweep` 16 of 16, `cov_c_task_editors` 3 of 3.

Environment note (for the owner): the data volume was full (277 MiB free) because `target/debug/build` held 40 GiB of old test binaries; a half-written `target/e2e/sharex-desktop` (320 bytes of garbage, `Permission denied` on start) was the first symptom. I removed `target/debug/incremental` and the build output directories older than 5 hours (48 GiB free afterwards) and relinked the app with `cargo clean -p sharex-desktop --profile e2e`. Nothing outside `target/` was touched.

### Step 10 · Task settings window: names from the old catalog, boxes that fill, the region grid, the filters editor, sound rows, the defaults window

What the old pictures show and what Rust drew (pixel scans of `docs/old_screenshot/s-set-02*.png` against `target/parity/rust/*.png`, native 950 x 720):

| Page | Old | Rust before |
|---|---|---|
| `s-set-02` Task | Task select reads "Capture region"; the Description box ends 17 px inside the card (x 527..893); the after-capture check boxes are 26 px apart (18 px row + `.v` gap 8), sentence-case names from `$TS en.ts` ("Open in image editor", "Save image to file as..."), **enabled** while *Override after capture tasks* is off | "Rectangle Region"; box 320 px (x 527..847); 30 px apart; "Show Quick Task Menu", "Annotate Image"; greyed |
| `s-set-02-upload-file-naming` | each pattern is a column: label above (13/500), full-width box, `Preview:` as a 12 px hint 4 px under it | no visible label, 248 px boxes, preview in the weak 13 px colour |
| `s-set-02-capture` | the preconfigured region = four boxes in one row (151 px columns, 8 px apart, labels "X:" "Y:" "Width:" "Height:" above) and a *Select region…* button (147 x 34, scan icon) under them | four rows, label column, no button |
| `s-set-02-upload-filters` | rows *Uploader:* and *Extensions:* (label column 246 px, box to the card edge), hint "Separate extensions with commas, for example: png, jpg, jpeg", buttons *Add* *Update* *Remove* without icons, 8 px between all parts | two unlabelled 248 px boxes, "Add…", icons |
| `s-set-02-general-notifications` | page scroll bar with a handle (y 4..419 = content 1.7 x the window) | no handle: the *Custom sounds* rows (320 px box + default button + 16 px gap) made the page wider than its window, and egui paints no handle then |
| `s-set-02-defaults` | the **default** task settings window: no Task row, no override card, opens on General | the capture opened a workflow's window |

Changes (`features/domain/workflows`, kit `form_row`, capture helper):
- `i18n/task.ftl`: 51 names ported verbatim from `$TS packages/i18n/src/en.ts` (`set-c-t-flag-<member>` for the 22 after-capture and 6 after-upload flags, `set-c-t-job-<job>` for the 23 jobs it names); a job without a `$TS` name keeps its member name. `i18n/en.ftl`: region labels with colon, *Select region…*, the filters hint, *Add* (key family `wf-task-btn-<editor>-<button>`).
- `task_editors.rs`: flag list = column with 8 px gaps, never greyed (the `$TS` `FlagsEditor` has no disabled state; the spec says "the list is enabled"); name pattern / string list = `field()` column (label above, box fills, `.hint` preview 4 px under); filters editor = `.v` column with two `form_row`s (box fills, hint under the second, label centred on box + hint), buttons without icons; sound row = 260 px mono box + small (28 px) *Browse…* 8 px apart, as `renderPath`.
- `task_render.rs`: text boxes of label rows fill the row (`BoxLook {enabled, width, mono}` replaces the fixed 320 px); `render_region` (four columns via `ui.columns`, labels above, *Select region…* button).
- kit `form_row`: the label is painted after the control and centred on the whole row (so a box with a hint under it has its label centred on both).
- `layout_parity.rs`: `s_set_02_defaults` opens the default task window (`open_default_task_page`).

**BLOCKED (behaviour): *Select region…* has no host region picker in this window yet**, so the button is drawn (icon, 147 x 34) but stays disabled; the old button works when the override is on. Nothing was invented for it.

Tests (red first, each seen failing for the stated reason): UI-S-04-25 `the_task_page_names_the_jobs_and_the_task_lists_as_the_old_app` (red: `Show Quick Task Menu` against `Show quick task menu`), -26 `text_boxes_fill_the_card_and_a_name_pattern_has_its_label_above` (red: box ends at 847, expected 893), -27 `the_preconfigured_region_is_four_boxes_in_one_row_and_a_select_region_button` (red: box at x 527, column at 281), -28 `the_uploader_filters_are_two_rows_a_hint_and_three_text_buttons` (red: box at 125..., then label middle 184 against 196), -29 `a_sound_row_is_a_260_px_box_and_a_small_browse_button_inside_the_card` (red: "the box is 320 px wide"), -31 `the_list_buttons_of_the_actions_and_watch_folders_pages_read_add_edit_remove` (added after the full parity run showed my own button-label change had turned "Add…" into "Add watch folder"; red proven by break-it B47), -01 `every_page_of_the_task_window_draws_the_old_card_titles_in_order` (20 pages, titles typed from `$TS task-pages.ts`; green at first run, because titles were right: proven able to fail by B46), -02 `the_task_row_is_on_screen_on_every_page` (green at first run for the same reason, B45). Break-its B32..B47 (`logs/S-04-breakit-13.txt`): all RED, all restored with `diff -q`.

Result (`cargo xtask parity` over the 34 `s-set-0[12]*` ids that have a Rust capture state; 10 more ids have none): **26 of 34 ids `size ok, layout ok` in both themes** (before step 9/10: 20; before the nav change: ~12). Newly ok: `s-set-02`, `-advanced`, `-defaults`, `-upload-file-naming`, `-general-notifications` (handle now y 1..421 against the old 4..419). Still `differs`: `s-set-01-checklist` light, `-paths`, `-settings`, `-theme` (see steps 3, 4, 8, 9), `s-set-02-capture` (Rust also shows *Show cursor in screenshots*: the row is gated by capability `capture.cursor`, which this macOS build has and the Electron app did not, so the cards differ by one row; not changed, a truthful capability), `s-set-02-upload-filters` (pixel rows identical within 1 px: old label 191..201, Rust 191..200; the tool's band grouping), `s-set-02-upload-clipboard` dark (boundary length 90 % rule), `s-set-02-tools-mouse-highlighter` (step 11).

Gates: workflows suites (`f3_task_layout` 17 tests, `e1_*`, `ui_*`) green; kit suites green (form_row change); settings suites green; clippy `-D warnings` for workflows, kit, `sharex-desktop --features e2e` clean; `cargo xtask comments` ok; real-app e2e `settings_task` 2/2, `cov_c_task_editors` 3/3, `settings_window` 9/9.

### Step 11 · Mouse highlighter page (`s-set-02-tools-mouse-highlighter`): the colour is one row, the number boxes are 110 px

Old picture (pixel scan, native 950 x 720): *Primary button color:* is one 34 px row - label column, the picker (x 527..650, 124 px) and 8 px to its right the alpha spinner (x 659..730, 72 px = `xs`); every number box is 110 px (`sm`: x 527..636). Rust: the picker and the spinner each on a row of their own with no label, the spinner 100 px, and every number box of the Task window 120 px (a Rust-wide 10 px excess that earlier pages hid inside the tool's tolerance: Duration box right edge 646 against 636 on `s-set-02-general-notifications`).

Change: `render_color` draws `form_row` + picker + 72 px alpha spinner with 8 px between; `render_number` width 120 -> 110.

Test UI-S-04-32 `a_colour_with_alpha_is_one_row_with_a_72_px_alpha_spinner` (red: `picker [[281.0 183.0] - [402.3 217.0]]` where the control column starts at 527; after the row change, red: "the ripple spinner is 120 px wide"). Break-its B48 (box 120), B49 (spinner 40 px from the picker), B50 (spinner 100 px): all RED, restored (`logs/S-04-breakit-14.txt`).

Result: `s-set-02-tools-mouse-highlighter` `size ok, layout ok` in both themes; all 21 `s-set-02*` ids with a Rust capture: **18 ok in both themes**, `-capture` (capability row *Show cursor*), `-upload-filters` (1 px tool artefact), `-upload-clipboard` dark (90 % rule) differ. The colour values shown differ from the old picture (#36A9E1 against #00A0E0 and alpha 166 against the masked 000): seeded data, not drawing. Gates: workflows suites, clippy `-D warnings`, `cargo xtask comments`, e2e `settings_task` 2/2 and `cov_c_task_editors` 3/3.

### Step 12 (part 1) · The four task overlays `s-set-02a` to `s-set-02d`, cut to the card

New capture states `s_set_02a` to `s_set_02d` (`apps/desktop/tests/e2e/layout_parity.rs`, `open_task_overlay`): the Task window on the page, the opener button pressed (scrolled into view), the picture cropped to the overlay card with `Shot::element`. Old pictures: 520 x 590, 520 x 374, 520 x 366, 760 x 538.

| What the old picture shows (pixel scan) | Rust before | Change |
| --- | --- | --- |
| Add action / Add watch folder: label **above** a box that fills the card (476 px), boxes 72 px apart, hint "Right-click to insert an input or output file token. $input, $output" under *Arguments*, "Example: *.png" under *Filter* | boxes 380 px with no visible label, 48 px apart, no hints | `edit_text` is a `field` (label above, box fills, hint); hint key picked by `get_member_hint` (two members); test UI-S-04-33 |
| Head: a subtitle that is too long wraps into two 18 px lines, the tile and the close button stay centred on the text, the text column ends 14 px before the close button | one line, cut off ("...after-capture notifi") | `overlay_card.rs` head measures the wrapped subtitle, centres tile / column / close on each other; test UI-S-04-34 (kit) |
| Head is 69 px high with the border (first body row 1 px lower than 18 + 44 + 6) in `-02a`, `-02b`, `-02d`; `-02c` (two lines) is 62 high as computed | 68 px | the tile's box is 45 px (`HEAD_ROW`); `get_head_height` 69, its unit test (`LAY-HIST`) and the body-cap test changed from 68 / 531 to 69 / 530 **because the pictures measure 69** (spec outranks test) |
| Notification buttons: words "Copy image, Edit image, Pin to screen, Upload" (`$TS toastAction.*`), list 478 x 149, toolbar 8 px under it: *Add...* 90, *Remove* 103, two 34 px arrow buttons; no text under the list | "Copy Image To Clipboard", "Annotate Image", the subtitle repeated under the list, "Move up" / "Move down" as text buttons, 14 px gaps | `get_toast_label` (7 `wf-task-toast-*` keys from `$TS`, other names spelled out), note only when the list is empty, `render_list_button` draws the two move buttons as icon buttons, 8 px column gap; test UI-S-04-35. The e2e `cov_c_task_editors` expectations "Copy Image To Clipboard" / "Annotate Image" were changed to "Copy image" / "Edit image" for the same reason (the pictures and `$TS` say so) |
| Customize Toolbar: inset list 340 px high with the classic bar, rows 35 px apart, accent icon at 37, name column 150 px, 100 x 28 hotkey box at 226, three 28 px ghost arrow buttons 12 px apart, a 34 px switch **with no "Show / Hide" text** (D5) | list without a frame, 82 px hotkey box (button), 34 px arrow buttons, switch with text, hint row 34 px, last half row dimmed | `toolbar_dialog.rs` rows rebuilt (`render_list`, `render_row`, `render_name`), new kit `key_box` (read-only 100 x 28 mono box) and `toggle_unlabelled`; test UI-S-04-36 |
| A cut row at the bottom of a scrolled list is as bright as the others | egui fades the edge of every scroll area (strength 0.5): the "last two rows dimmed" open point of the flyout was the same cause | `style.rs` sets `spacing.scroll.fade.strength = 0.0`; the classic bar inherits it; test UI-S-04-37 |

Evidence (real captures, `cargo test --profile e2e ... layout_parity -- s_set_02a s_set_02b s_set_02c s_set_02d`, then `cargo xtask parity --ids s-set-02a,s-set-02b,s-set-02c,s-set-02d`):

```
s-set-02a    dark  size=ok layout=ok P=0.97 R=0.95      s-set-02b    dark  size=ok layout=ok P=0.99 R=0.94
s-set-02a    light size=ok layout=ok P=0.98 R=0.95      s-set-02b    light size=ok layout=ok P=0.99 R=0.96
s-set-02c    dark  size=ok layout=X  P=0.99 R=0.92      s-set-02d    dark  size=ok layout=ok P=0.98 R=0.96
s-set-02c    light size=ok layout=X  P=0.99 R=0.93      s-set-02d    light size=ok layout=ok P=0.97 R=0.97
```

All four sizes equal the old pictures exactly (520 x 590, 374, 366, 760 x 538). `-02c`: the only reported difference is "Rust row y=67-78 has no Electron row near it": the first subtitle line is rows 67..76 in Rust and 67..77 in the old picture, a 1 px glyph height difference that moves a band edge (tool artefact, the composed pictures are identical by eye).

Whole `s-set-0[12]*` set after this step (38 ids with a Rust capture state, `cargo xtask parity`): **30 ok in both themes**; not ok: `s-set-01-checklist` (light, grouping artefact), `-paths` (long temp path), `-settings` (band-gap artefact), `-theme` (old has follow-system on), `s-set-02-capture` (capability row), `-upload-clipboard` dark (90 % rule), `-upload-filters` (1 px artefact), `s-set-02c` (1 px artefact).

Open points of this step: (1) the *Begin group* button of the *Select* row is drawn active (accent fill) in Rust and almost invisible in the old picture (the old ghost-active button has a dark glyph on no fill): not changed, owner decision; (2) in the capture one hotkey box shows the hover border because the pointer that pressed the opener rests on it; (3) the old name column text looks a little lighter than Rust weight 500.

Break-its B51..B60 (`logs/S-04-breakit-15.txt`, all RED, restored with `diff -q`): box 380 px, no Arguments hint, subtitle not wrapped, words spelled out, 14 px gaps, move buttons with text, switch label drawn, hotkey box 90 px, fade on, head box 44.

Gates: `cargo test -p sx-ui-kit` (all green), `cargo test -p sx-feature-workflows --features ui` (all green, f3_task_layout 22 tests), clippy `-D warnings` for `sx-ui-kit`, `sx-feature-workflows --features ui`, `sx-feature-editor --features ui`, `sharex-desktop --features e2e`; `cargo xtask comments` ok; real-app e2e `settings_task` 2/2, `cov_c_task_editors` 3/3, `settings_task_sweep` 18/18, `settings_task_hotkey` 4/4, `cov_e_editor_panels` 11/11 (the editor opens the same toolbar dialog).

### Step 12 (part 2) · `s-set-01a`, *Add clipboard format*

Old picture (520 x 414) is a card over the page; Rust showed an inline form that replaced the list, with 360 px boxes and one button per variable. `$TS clipboard-formats-editor.tsx` `FormatOverlay` is ported: clipboard tile, title (*Add* / *Edit clipboard format*), subtitle, *Description* and *Format* with labels above, a 4-row mono area with the hint "Right-click to insert a variable.", the "Supported variables:" line with mono names, Cancel / Save. The variable buttons are replaced by the old right-click menu (caption *Upload result*, six variables; the menu item ids stay `s-variable-*`). The old menu has an uppercase caption; the kit menu has no caption item, so it is drawn as a disabled first item.

Test UI-S-04-38 (`f3_settings_layout.rs`): card 520 x 414, the texts, labels above the boxes, 4 rows, order of hint and variables, no variable button, right-click then pick reports the insert. Red first (no `s-set-01a` node). Break-its B61..B63 (`logs/S-04-breakit-16.txt`, all RED, restored).

Result: dark `size ok, layout ok`; light size exact (520 x 414), `layout` not ok at 88 % of the old boundary length (the composed pictures are identical by eye, rows within 1 px). e2e `settings_window` 9/9, `cov_c_application_settings` 1/1, `settings_application` 4/4 (the three now right-click the format box before picking a variable). Gates: settings crate tests, clippy `-D warnings`, `cargo xtask comments`.

After step 12, `s-set-0[12]*`: 39 ids with a Rust capture, **30 ok in both themes**; not ok: `s-set-01-checklist` (light), `-paths`, `-settings`, `-theme`, `s-set-01a` (light), `s-set-02-capture`, `-upload-clipboard` (dark), `-upload-filters`, `s-set-02c` (causes above).

### Step 8 (rest) · `s-new-02`, the onboarding checklist card

The old picture is the Checklist card alone, with Screen Recording refused, Accessibility granted and Input Monitoring "Needs attention". Three small changes:
- every settings card is now a named group of the window (`$TS` `card-<id>`, `publish_card` in `settings/src/ui/render.rs`), so a picture can be cut to it (UI-S-04-40);
- the e2e permission answers understand `"unknown"` as `$TS` does: the fake cannot read that permission, so the row says "Needs attention" (before, it said "Not granted"; UI-S-04-39; `FakePermissions::fail_reads`);
- new capture state `s_new_02` with those answers.

Result: size exact (662 x 538) in both themes; dark `size ok, layout ok`; light `layout` not ok because egui wraps "Detect windows and move the cursor with" one word earlier than Chromium (the text column is 238 px in both; the text advance differs by about 2 px). Break-its B64, B65 (`logs/S-04-breakit-17.txt`, RED, restored). e2e: `shell_app_windows` 10/10, `settings_application` 4/4, `cov_c_application_settings` 1/1, `settings_window` 9/9; `onboarding`, `cov_c_onboarding`, `w3_mac_permissions` contain 0 tests on this run.

### Step 1 (follow-up) · navigation row weight, and the number boxes

Re-reading the pictures showed two differences that step 1 and step 9 had left in:
- **Navigation rows were too heavy.** The plan says weight 400. The kit used 500 from `.tree .ti`, but the old settings pages draw each row as a `<button class="ti">` and `.tree button.ti { font: inherit }` wins the cascade, so they are 400. Evidence: ink of top rows vs child rows (child is 400 in both) was 1.45 vs 1.29 (Rust / old) before, 1.29 vs 1.28 after. Only `settings_navigation` changes; the plain `tree` keeps 500 (UI-K-6-01). UI-S-04-41, B66.
- **A number box printed "0.0"** where the old one prints "0" (`value={value}`: shortest form). UI-S-04-42, B67 (`logs/S-04-breakit-18.txt`).

Gates: kit, settings, workflows and editor crate tests; clippy `-D warnings` (`sx-ui-kit`, `sx-platform`, `sx-feature-settings --features ui`, `sharex-desktop --features e2e`); `cargo xtask comments`; e2e `settings_task` 2/2, `settings_task_sweep` 18/18, `cov_c_task_editors` 3/3.

`s-set-02*` after these: 25 ids with a Rust capture, **21 ok in both themes**; not ok: `-capture` (Rust shows the *Show cursor in screenshots* row, which the old macOS window hides; the Rust capture can draw the cursor, so the row is kept, D5), `-upload-clipboard` (dark, boundary 90 %), `-upload-filters` and `s-set-02c` (1 px glyph band artefacts).

## S-05 · Hotkey settings (`s-set-03`)

**Spec**: old picture `s-set-03` (680 x 600) and `$TS hotkey-settings.tsx`. The plan's widths (215 / 190 px) do not match the picture (230 / 210 px, the values in `JOB_STYLE` / `KEY_STYLE`); the picture and the source are followed.

**Before**: rows as separate cards with a number button, the raw job id ("RectangleRegion"), "Registered" as text, plain word buttons.
**After**: small toolbar with glyphs (arrows glyph only, *Reset…* at the right), "TASK" / "HOTKEY" headers, full-width 46 px rows (select with job glyph and name, pencil, key button with key caps, status glyph), accent bar and tint on the chosen row. A press anywhere on a row chooses it.

| test | what it proves | red first | break-it (`logs/S-05-breakit-1.txt`) |
|---|---|---|---|
| UI-S-05-01 | job buttons carry the old names | `RectangleRegion` instead of "Capture region" | B68 RED |
| UI-S-05-02 | headers; row press selects; move, remove, row pencil | no "TASK" node | B69 RED |
| UI-S-05-03 | toolbar, header, row and part rectangles from the old picture; accent bar | toolbar at the wrong place | B70, B71 RED |

**Real run**: `layout_parity s_set_03` then `cargo xtask parity --ids s-set-03`: **size ok, layout ok in both themes** (99 % / 99 %, 100 % / 99 %); picture `evidence/s-set-03.{dark,light}.jpg`. e2e `settings_hotkeys` 8/8, `cov_c_hotkeys` 2/2, `settings_task_hotkey` 4/4.

**Behaviour changes taken from the old source** (D2, D5): the arrows are enabled with a chosen row and more than one row (`canMove`; before, the end rows disabled one arrow); texts are the old ones ("Global hotkeys are currently disabled.", "Registration failed", "Reset hotkeys?", "Screen capture", ...); the visible "Custom" and "Conflict" words are gone: a custom task shows the old small pencil, a clash is said by the status tooltip and an accessibility node.
**Kit**: key caps are 11 px with a 2 px bottom border (`.kbd`), so the start screen's hotkey list now has the old cap size (its parity row is `layout differs` before and after: 90/90 % before, 90/89 % after, dark).
**Test changes**: the ported list test reads "Registration failed" (was "Failed"), and the e2e status reader maps the same new word.

**Left open** (not in the picture or not in the step): the job menu is still drawn under the row (old: a popup with submenus); arrow keys do not move the selection (old: they do; Rust never did); the "hotkeys are off" notice is not restyled as the old warning banner.

## S-06 · Destinations, custom uploader, remote storage, OAuth, response window (6 screens)

**Spec**: old pictures `s-dest-01/02/05/07`, `s-cu-01/01a` and their `$TS` sources. **Status: NOT DONE** — the step's gate is "the 6 ids `ok`"; 10 of 12 pictures are `ok`, 2 light-theme pictures are not.

| picture | dark | light | what still differs |
|---|---|---|---|
| `s-dest-01` | ok 98/96 % | ok 98/96 % | nothing reported |
| `s-dest-02` | ok 98/97 % | ok 97/94 % | nothing reported |
| `s-dest-05` | ok 92/90 % | **layout differs** 91/88 % | 88 % of the old boundary length is found (90 % needed); only glyph edges of the title, subtitle and URL text differ |
| `s-dest-07` | ok 97/98 % | **layout differs** 97/98 % | one band "Electron row y=629-642 has no Rust row": the status text is at the same place, but the comparator joins it with the transparent rounded corner of the Rust capture and drops the band. The tool was not changed |
| `s-cu-01` | ok 95/95 % | ok 97/95 % | the count reads "1 uploader"; the old window reads "1 uploaders" (kept the correct word) |
| `s-cu-01a` | ok 94/93 % | ok 96/94 % | 1 px shorter (475 of 476) |

| test | what it proves | red first |
|---|---|---|
| UI-S-06-01 (`ui_destinations_look.rs`, 4) | *Disconnect* is error-coloured; open page and its category are accent pills; title; left labels; wide *Refresh albums*; glyph buttons | Disconnect and wide button failed before the change; tree, title, labels were written after their change and are covered by break-its |
| UI-S-06-02 (`ui_oauth.rs`, 2) | *Cancel* cancels, the bar is indeterminate | B72..B74 |
| UI-S-06-03 (`ui_upload_windows.rs`, 2) | section list switches content, URL box read-only | B75..B77 |
| UI-S-06-04 (`ui_window.rs`, 1) | remote listing layout, glyphs, status counts | B78..B80 |
| UI-S-06-05 (`ui_custom_look.rs`, 4) | *Clear all…* is Danger, selected row has the accent bar and two lines, count pill, glyph buttons, left labels, status bar | all 4 failed before the change; B89..B95 |

Break-its (`logs/S-06-breakit-1.txt`, B72..B95): all RED except **B87**, which stayed green (the tree test did not check an unrelated category); the test was extended and the same break (B88) is RED. Each file was restored (`diff -q` clean).

**Capture states changed**: `s_cu_01` opened an empty library, the old picture has one uploader "Mock host" on the Request tab; it now seeds the old driver's item. `s_cu_01a` is new (`states.json` row set to captured).

**Real runs**: e2e `custom_uploader` 17/17, `cov_c_custom_uploader` 4/4, `destinations` 23/23, `cov_c_destination_editors` 6/6, `cov_c_service_cards` 9/9; earlier in this step `uploads` 11/11, `remote_storage_window` 3/3, `tools_image_batch_windows` 10/10. `sx-feature-upload` 91 passed, `sx-ui-kit` 239 passed, clippy `-D warnings` and `cargo xtask comments` clean. `cargo xtask trace --card UI-S-06`: **0 ids checked** (the trace tool has no `UI-` card list), so it proves nothing.

**Kit changes that reach other windows** (not re-compared here): tabs are 36 px high with 12 px padding and a full-width line (also the recording setup and FFmpeg options windows); tree nodes can be marked current; new `button_wide`, `badge`.

**Not compared**: the custom uploader's Overview, Body, Response and Test tabs and its dialogs (no old picture); the other destination pages than Imgur.

## S-07 · Capture and recording (9 screens)

**Spec**: old pictures `s-cap-01..05`, `s-com-06`, `s-rec-01..03` and their `$TS` sources. **Status: NOT DONE** — the gate is "the 9 ids `ok`"; 14 of 18 pictures are `ok`, 4 are `close` (`logs/S-07-parity.txt`, side by side in `evidence/`).

| picture | dark | light | what still differs |
|---|---|---|---|
| `s-cap-01` | **close** 98/100 % | **close** 98/100 % | icon rows only: the old overlay page had no styles, so its tool glyphs are black (several are invisible on the dark bar). Kept the visible outline glyphs. **Owner decision needed** |
| `s-cap-02` | ok 100/100 % | ok 100/100 % | nothing reported |
| `s-cap-03` | ok 97/96 % | **close** 98/94 % | one row "Electron y=595-612 has no Rust row": the Rust capture has transparent rounded window corners, the old page capture has none. The compare tool was not changed |
| `s-cap-04` | ok 100/100 % | ok 100/100 % | nothing reported |
| `s-cap-05` | ok 96/95 % | **close** 96/93 % | same corner artifact (y=476-491, the status bar's left end) |
| `s-com-06` | ok 99/98 % | ok 99/97 % | the old picture shows masked numbers ("000"); Rust shows the real values (kept) |
| `s-rec-01` | ok 100/100 % | ok 100/100 % | the timer shows the seconds already run (old picture 00:00:00); the tool notes a 5 px row offset although the pill edges are at the same pixels (y=5, 6, 46, 47) |
| `s-rec-02` | ok 100/100 % | ok 100/100 % | the speaker is dim: see "behaviour gaps" below |
| `s-rec-03` | ok 96/95 % | ok 97/94 % | nothing reported |

**A fault in the measuring tool, found and fixed.** After the Mac's main display became a DELL P2319H (1080 x 1920), three verdicts turned from `ok` to not ok with no change to those screens. `app.windowshot` returned the pixels in the display's colour space: the page read (20,20,22) and the card (29,29,33) for theme colours (19,20,23) and (31,32,37). The window picture is now redrawn into sRGB (`crates/platform/src/native/macos/capture.rs`, used by the e2e screenshot only); the page then reads (20,20,23), the card (32,32,37), and the three verdicts returned to their earlier numbers. Earlier steps' pictures were taken before this change.

**What changed**

| screen | change |
|---|---|
| `s-cap-01` | the toolbar is the old wrapping bar (32 px buttons, 4 px gaps, 384 px wide on a small display); the pointer text is monospace on its baseline |
| `s-cap-02` | preview card as the old one (140 x 184); the state runs on a 300 x 200 fake display (P-3) |
| `s-cap-03/04` | scrolling window (F-13) and the dashed capture frame (`region_frame`, new in the kit); the empty block follows the kit padding |
| `s-cap-05` | two cards, radios, mono region text, number box with "seconds", *Start* at the right, status bar |
| `s-com-06` | colour field and slider, labelled boxes four to a row, swatch row, *Recent/Standard* segment |
| `s-rec-01/02` | one pill (new kit `capsule_frame`, `capsule_button`), no visible state word, sizes 420 x 52 and 860 x 470, both windows frameless and see-through |
| `s-rec-03` | head with tile, two cards, source rows, footer band with *Reset options*; the reset question's answers at the right |

The plan says "label column 180 px + 450 px selects" for `s-rec-03`; the old picture measures 246 px to the select and a 620 px select. The picture was followed.

| test | what it proves | red seen |
|---|---|---|
| UI-S-07-01 (`ui_auto.rs`) | *Start* at the right with the play glyph, two radios in the old order | B99 |
| UI-S-07-02 (`ui_bar.rs`, `ui_setup.rs`) | no painted state word, outlined Stop, pill 42 high and as wide as its buttons | before the change; B102..B104 |
| UI-S-07-03 (`ui.rs`, 2) | labelled boxes in the old order; typing Hex fills Red/Green/Blue | B100, B101 |
| UI-S-07-04 (`ui_toolbar.rs`, 3) | toolbar wraps and centres like the old; text on its baseline | B96..B98 |
| UI-S-07-05 (`screen_ui.rs`) | preview card parts where the old card has them | B110 |
| UI-S-07-06 (`region_frame.rs`) | the capture frame is dashed on four sides | B108 |
| UI-S-07-07 (`ui_ffmpeg_options.rs`) | cards, rows, path box, footer and reset answers where the old window has them | before the change; B105, B106 |
| UI-K-4-06 (`empty_block.rs`, 2) | empty block padding and gaps | B109 |
| UI-P-2-07 (`capture.rs`) | a picture in the display's colour space reads in sRGB | B107 |

The plan's UI-S-07-04 counts "row 1 eight, row 2 three" buttons: those are the glyphs visible in the old picture. The old source has 10 and 4; the test checks those.

**Behaviour gaps found on the way (not fixed, not part of a screen step)**

1. The recorder never gives FFmpeg the system audio, camera or extra microphone inputs: `build_recording_extras` has no caller and `features/domain/recording/src/recorder.rs` passes `extras: None` (lines 449, 780). So the speaker button stays off; the old app enables it on macOS through its "System output" helper.
2. The setup bar saves only microphone, system audio, cursor, frame rate, show timer, start delay and fixed duration. Camera, mouse highlighter, gain, bit rate, show bar and show labels are not saved.
3. The recorder bar and setup bar are not placed next to the recorded region, and the bar cannot be dragged over it.

**Owner should know**

- An active toggle in the two recorder bars is drawn as in the old app, whose style rules give it dark accent ink on a clear background: in the dark theme it is nearly unreadable. The dim cursor in `s-rec-02` is the **on** state; the plan reads it as "cursor icon disabled when the feature is off", but the old source marks the button active when the cursor is shown. The source was followed.
- The Video, Audio and Advanced tabs of the options window keep their plain headings (the old window used cards; its audio card glyph `audio-lines` is not in the icon set). They are not pictured.

**Capture states**: `s_cap_01..05`, `s_com_06`, `s_rec_01..03` added or changed in `layout_parity.rs`; the recorder states use the fake FFmpeg. `states.json`: also seven rows that the committed S-04 and S-05 work had left `"capture": false` (`s-new-02`, `s-set-01a`, `s-set-02a..d`, `s-set-03`), so `every_opened_id_is_an_electron_state` was red at those commits.

**Real runs**: e2e `tools_screen_windows` 8/8, `capture_overlay` 31 passed (1 ignored), `recording_bar` 10/10, `recording_setup` 10/10, `auto_capture` 5/5, `scrolling` 5/6 (the failure is the known `the_options_dialog_saves_the_options_and_they_come_back_after_a_restart`), `layout_parity` 128 passed, 3 failed (UI-P-3-02/04/05, broken by the earlier S-03 and S-06 commits, fixed in `2c25d8bf`; the 5 `ui_p_3` tests then passed). Unit and kittest: recording 138, auto-capture 27, tools-screen 117, capture 129, scrolling 10, ui-kit + shell 381, platform 71, all passed; clippy `-D warnings` and `cargo xtask comments` clean. `cargo xtask trace --card UI-S-07`: **0 ids checked** (no `UI-` card list), so it proves nothing.

**NOT VERIFIED**: the frameless, see-through recorder windows on the real screen (window captures are opaque); Windows and Linux; 2x scale.

## S-08 · Pipeline windows (`s-pipe-01`, `s-pipe-02`, `s-pipe-03`)

**What can go wrong / what you should do**

- `s-pipe-01` is still `close`, so the card's "3 ids ok" is **not** met. The cause is the window capture, not the app: this display cannot hold pure sRGB green, so `(0,255,51)` reads back as `(69,254,51)`. With the old picture's own pixels pasted into the preview, those 4 differences disappear (`logs/S-08-parity-preview-pixels-pasted.txt`). Either accept it at S-13, or set the display's colour profile to sRGB and let me capture again.
- The same effect makes the accent blue `#09AAFF` read as `(42,170,255)` in **every** Rust picture of this report. The app draws the right colour.
- I applied -0.08 px letter spacing to the 13 px window subtitle (CoreText's value for SF at 13 pt; the title already had the 18 pt value from S-01). Without it the after-capture line is 341.6 px in a 341 px column and wraps one word early. Please confirm when you sign.

**Where the plan was wrong (old picture and `$TS` followed instead)**

| Plan says | Evidence | Done |
|---|---|---|
| Remove the "Annotate image" row (D5) | `$TS` `WINDOW_AFTER_CAPTURE_FLAGS` contains `AnnotateImage`; `s-pipe-01.dark.png` shows the row as "Open in image editor" | Relabelled, not removed. Also "Show in file manager" -> "Show file in explorer" |
| No ring on *Upload* at rest | Already fixed by K-1: kit buttons draw the ring only after a key press | No code; guard test UI-S-08-10 |
| 6 px scroll bar | The old picture has Chromium's bar: 15 px track, 8 px handle | Reused the kit's `classic_scroll_area` |
| Wrap labels at ≈100 px (`kv_grid`) | `after-upload-window.tsx:25` `width: 150` | Wrapped in the existing list's name column; no new widget |

**Other differences from the old pictures, fixed**: bold file name and destination in the before-upload prompt; accent icon and 600 weight on the *Destination* heading; dark size badge with white text; 12 px monospace for the file name and the result URL; format rows with outlined 78 px badges, accent bar on the selected row, normal-coloured name, monospace value cut with an ellipsis.

**Tests** (`features/domain/tasks/tests/f3_window_layout.rs`; plan ids 01-02, ids 03-11 added for the differences above)

| Ids | Checks | Red before | Break-it (`logs/S-08-breakit.txt`) | Verdict |
|---|---|---|---|---|
| UI-S-08-01 | after-capture labels equal `$TS`, in order | yes | B1 red | PASS |
| UI-S-08-02 | preview picture centred in its card, three windows (was 44 / 34 / 140 px high) | yes | B2 red | PASS |
| UI-S-08-03 | bold names in the prompt; overlapping names | yes (unit: no) | B3, B12 red | PASS |
| UI-S-08-04..09 | scroll bar, wrap and ellipsis, badges and accent bar, size badge, monospace, card heading | yes | B4..B9 red | PASS |
| UI-S-08-10 | no ring on *Upload* at rest | no (already fixed) | B10 red | PASS |
| UI-S-08-11 | subtitle breaks after "happens" | yes | B11 red | PASS |

Red run: `logs/S-08-red.txt` (9 failed, 22 passed; UI-S-08-11 was added later and shown red on its own). UI-S-08-04 first expected the track top at y 170; that was my misreading (my pixel scan started at 170). Corrected to 154, the picture's value, before it went green.

**Parity** (`logs/S-08-parity.txt`; pictures `evidence/s-pipe-0*.jpg`, `evidence/s-upl-0*.jpg`)

| Window | Before this card | Now (dark / light) |
|---|---|---|
| `s-pipe-01` | differs | close / close (4 rows inside the test picture) |
| `s-pipe-02` | differs | ok / ok |
| `s-pipe-03` | differs | ok / ok |
| `s-pipe-05` (shares the head) | differs | **ok** / differs (recall 86.6 -> 88.1 %) |
| `s-pipe-04`, `s-pipe-06`, `s-upl-01..03` (share the head) | ok | ok / ok |
| `s-upl-04` (shares the head) | close | close / close (resize grip, unchanged) |

**Real runs**: e2e `pipeline_dialogs` 26/26, `pipeline_windows` 3/3, `cov_c_pipeline` 2/2 (rows updated in `E2E-REPORT.md`). Tasks crate 279 passed, ui-kit 242 passed, 0 failed. `clippy -D warnings` (tasks, ui-kit, desktop e2e) and `cargo xtask comments` clean.

**NOT VERIFIED**: hover and keyboard-selection look of the format rows by eye; Windows and Linux; 2x scale; full `cargo xtask ci` (run at the end).

## S-09 · Editor, effects, viewer, pin, print (17 screens), with K-7 emoji

**Result: NOT DONE.** The plan's "Done when" is all 17 ids `ok`. Measured (`logs/S-09-parity.txt`, both themes unless said):

| Ids | Verdict | Why it is not `ok` |
|---|---|---|
| `s-com-07`, `s-ed-02`, `s-ed-03`, `s-ed-07a`, `s-ed-08`, `s-fx-02`, `s-fx-03`, `s-pin-01`, `s-pin-03` (9) | `ok` | |
| `s-ed-07` | light `ok`, dark differs | the two lines of the group hint are read as one row (font rasteriser) |
| `s-ed-01` | size ok, differs | only rows at rounded corners of the bars (no Electron row near); 100 % boundary recall and precision |
| `s-ed-04` | size ok, differs | boundary share 81/83 %: the only differing segments are inside the title and message (text weight) |
| `s-ed-05` | size ok, differs | row grouping of the three card texts; the pictures match by eye |
| `s-ed-06` | size ok, differs | only the *Cancel* label (drawn heavier than the old one) |
| `s-fx-01` | size ok, differs | 3 rows: footer (the two labels of D10 are another width) and the preview picture's edges (the old one is downscaled more smoothly) |
| `s-pin-02` | **BLOCKED** | the Rust picture is black: the pin opens off screen on this Mac (F-15, report only; no code change by plan) |
| `s-view-01` | **BLOCKED** | needs a 2560 × 1440 display; this Mac is 1080 × 1920. Command: `cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- s_view_01 --test-threads=1 && cargo xtask parity --ids s-view-01` |

**Changed, by screen** (tests first where noted in "Red checks"):

- Editor (`s-ed-01`): capsule tool bar with 36 px tools 2 px apart and the caret after *File*; option bar with icon controls; the picture re-centres when the canvas is resized and the user has not zoomed or panned. UI-S-09-08, -19, -20.
- **Removed:** the Rust-only bottom status strip ("100 %", "400 × 300"), per D5. **The picture's size is no longer shown anywhere in the editor.** The test of the strip was replaced by UI-S-09-18.
- Start screen (`s-ed-02`), New Image (`s-ed-03`), Exit confirmation (`s-ed-04`), Insert image (`s-ed-05`): old cards. UI-S-09-02, -03, -10, -11, -12, -21.
- Effects sidebar (`s-ed-07`, `-07a`), customize dialog (`-08`). UI-S-09-04, -14. 90 Lucide SVGs added under `crates/ui-kit/assets/lucide/` for the names the effect catalog uses (UI-S-09-17).
- **K-7 emoji (`s-ed-06`, D6):** Noto Emoji SVGs (googlefonts/noto-emoji `v2.047`, Apache 2.0; notice in `features/domain/editor/data/LICENSE-noto-emoji.txt`), 1595 pictures, `emoji-noto.tsv` 9.0 MB (about 2.2 MB compressed) built into the editor; `resvg` (already a workspace dependency) added to `sx-feature-editor`. UI-K-7-01, -02, UI-S-09-22.
- **Bug fixed on the way:** a picked emoji drew nothing and ignored the clicked point. It is now a 160 px colour picture where the picture was clicked (UI-K-7-02).
- Image effects window (`s-fx-01`): the old four columns (Presets with a list box and name field; Effects with *Refresh*, custom name, list and the commands under it; options with their labels, wrapping margin boxes; preview box with the size in its corner), footer unchanged. The render time moved from a badge to the window title, as the old one. New behaviour the old window has and Rust did not: naming an effect, a *Refresh* button. UI-S-09-23..26.
- `s-fx-02`, `s-fx-03`: packager wording and layout, *Open effects folder*, title "Continue?". UI-S-09-01, -06, -07.
- `s-pin-01`, `-03`, `s-com-07`: old layouts. UI-S-09-05, -09, -15, -16.
- Kit changes that also affect other screens: overlay card body scrolls with the classic bar and is capped at `min(90 % of the window, window - 40)`; toggle labels wrap; a number field no longer loses typed text when another widget is clicked (UI-S-09-13); picker and bar looks.

**Tests changed to match the spec (owner may veto any):**

1. Kit `the_body_cap_follows_the_window_height`: 530 → 500 and 599 → 569 (`.overlay-card { max-height: 90vh }`).
2. Kit `option_cards_follow_the_design_grid`: tile offset 16 → 17.
3. Editor status-strip test replaced by UI-S-09-18 (strip removed).
4. Effects `preset_commands_are_saved`, `dropped_package_becomes_a_preset` and four e2e files (`image_effects_window.rs`, `image_effects_window_cases.rs`, `image_effects_operations.rs`, `cov_d_image_effects.rs`): presets are a list box now, not rows; same expectations, read through the box.
5. e2e `editor_start_and_dialogs`, New Image: the colour is typed in the colour panel, then the panel is closed by a press on the dialog's head before *OK*. The panel lies over *OK*, as the old panel does (`.color-panel { position: absolute; top: calc(100% + 6px) }`).
6. e2e `image_effects_operations`, legacy package: **expected preview size changed** from 720 × 480 to the size the effects library computes for that package (742 × 742 here). The old line passed only by reading the previous preset's picture before the new render; the `$TS` test waits for the render and no error, no size (`image-effects-operations.test.ts:271`). Output: `DBG computed 742 x 742` / `DBG shown after 4 s 742 × 742`. Whether `$TS` renders this package at 742 × 742 too is NOT VERIFIED.
7. e2e `cov_d_pin_options`: placements read "Bottom Right" / "Top Left" (the old app's wording, `cov-d-pin-options.test.ts:34-35`), not "Bottom right" / "Top left".
8. `layout_parity` openers: `s-fx-01` opens on the built-in cube picture at 1180 × 760; `s-fx-02` types the two shortened paths the old picture shows.
9. e2e `cov_d_pin_options`: the two colours are typed in the colour panel (the old control is a native colour input the old test fills).
10. e2e `editor_operations`, Effects button: waits for the button to stop moving before the press.

**Open, for the owner:**

- D10 (still): old *Open image…* / *Load from clipboard* load a source picture; Rust *Open image* / *Copy to clipboard* hand the result away. Labels kept.
- Old pressed *Begin group* in the customize dialog is nearly invisible (CSS `.btn.ghost` overrides `.btn.active`); Rust shows it filled. Keep, or copy the old?
- Clicking the effects preview opens it in the viewer in the old app; Rust has no such action (not in the plan's step).
- A transparent colour reads `#00000000` in Rust and `#00FFFFFF` in the old app (egui stores colours premultiplied), and its swatch has no checkerboard.

**Tests failing first:** `logs/S-09-red-editor.txt` (three red runs before the editor changes); UI-S-09-23, -24 and -26 were run red before the effects layout code. Others were written with the code; the break-it checks below cover the main ones.

**Break-it checks** (one change to the product code, run the named test, restore; all 7 went red):

| Broken on purpose | Test that failed |
|---|---|
| emoji pictures turned gray | `the_grinning_face_cell_is_a_colour_picture` |
| picked emoji gets no picture | `a_picked_emoji_is_a_picture_where_the_picture_was_clicked` |
| no re-centre after a resize | `a_resized_canvas_recentres_an_untouched_view` |
| render time left out of the title | `the_window_title_carries_the_preview_size_and_time` |
| effect name not saved | `a_custom_name_is_saved_and_refresh_renders_again` |
| margin boxes never wrap | `margin_boxes_wrap_onto_a_second_line` |
| old confirmation title gone | `the_clear_confirmation_is_the_old_card` |

**Real-app runs** (`cargo xtask e2e`; rows in `E2E-REPORT.md`). The first run of the affected suites found **5 failing cases**; each was diagnosed, then re-run green:

| Case | Cause | Fix |
|---|---|---|
| New Image with a solid colour | colour panel lies over *OK* | test closes the panel first (test change 5) |
| legacy effect package | test read the previous preset's preview | test change 6 |
| pin options | wording; and `.fill()` on the colour button types nothing since `5b34bc08` (my S-04 work, case not re-run then) | test changes 7 and 9 |
| empty option bar | **my bug:** the tool tile had the id `opt-tool`, the prefix of option controls | product: id is now `editor-tool-tile` |
| Effects button | the window opens 1200 wide, this 1080-wide screen shrinks it, the centred bar moves 41 px under the click | test waits until the button stays put (test change 10) |

Green after the fixes: `editor_operations` 2/2, `editor_tool_matrix` 11/11 (1 ignored), `cov_d_pin_options` 1/1, `editor_background` 2/2, `editor_tools` 1/1, `tools_screen_windows` 8/8, `image_effects_operations` 5/5.

**Gates:** `cargo xtask comments`, `boundaries`, `layers`, `duplicates`, `contracts`, `settings-readers`, `deny`, `orig-check`, `budget` ok (`budget` missed once on `ascii_art` 0.34 ms, passed on the re-run at 0.23 ms); clippy `-D warnings` clean; unit/UI tests of the touched crates 940 passed, 0 failed. **Failing, older than this work:** `ui-rule` 1 (`tools-screen/src/ui/screen_render.rs:180`), `i18n` 7 unused `shell: dialog-trust-*` keys. 14 `ui-rule` findings from my earlier cards were fixed (separate commit). `trace --card UI-S-09` checks 0 ids (it does not know `UI-` ids).

**NOT VERIFIED:** Windows and Linux; 2x scale; hover looks by eye; the editor at a width above 1080; emoji picker scrolling speed with 1595 pictures by hand; full `cargo xtask ci`.

**Full real-app run after the commit** (`cargo xtask e2e`, on `9a7d2cdd`): 141 suites, 1019 passed, **18 failed**, 7 ignored. All 18 were already `fail` in the report before this work (`47f3f906`), and the messages match the notes of 2026-12-14 in `E2E-REPORT.md`: history tiles 248 wide for 250 and a timeout (cause not examined), uploader window 1080 wide for 1120 and history window 1080 for 1300 (this display), main window at x 80 for 120, the options-dialog case of `scrolling`, `s_cap_01`, `visual_editor` 8, `visual_shell` 3. The `visual_*` cases compare Rust with older Rust pictures; the screens changed on purpose and the baselines were not regenerated (needs your review).

## S-10 · Tool windows (28 screens)

**Result: NOT DONE.** The plan's "Done when" is all 28 ids `ok` in both themes. Measured (`logs/S-10-parity.txt`, 28 pictures captured by
`cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- s_tool_` (28 passed) and read by `cargo xtask parity`):
**every size is exact (56 of 56 pictures); 22 of 28 ids are `ok` in both themes.** Side-by-side pictures: `evidence/s-tool-NN.{dark,light}.jpg` (old left, Rust right).

| Ids | Verdict | Why it is not `ok` |
|---|---|---|
| `s-tool-02, 03, 05..13, 15, 16, 18..24, 26, 28` (22 ids, with 24 and 28 already `ok` before this work) | `ok` both themes | |
| `s-tool-01` | size ok, layout differs | one Rust row (x 694-748) the checker finds no Electron row for: a checker artefact on the preview picture (pixels read by eye match) |
| `s-tool-04` | light `ok`, dark differs | one Electron row (x 895-1098) not found in Rust: anti-aliasing of a thin line |
| `s-tool-14` | size ok, layout differs both themes | the **kit slider thumb is drawn about 1 px wider** than the old one, so the row "Higher quality / Smaller file" merges with the slider row. I proved that a thumb circle radius of 5 instead of 6 makes both themes `ok`, then **reverted it**: it contradicts the kit test `a_slider_has_a_pressed_track_a_gradient_fill_and_a_white_thumb` (radius 6, stroke 2) and I do not change a test to pass. **Owner decision** below |
| `s-tool-17` | light `ok`, dark differs | the disabled seek track differs by one colour level after rounding; the checker sees a boundary 21 px away |
| `s-tool-25` | size ok, layout differs both themes | the form matches (F-10). The tip under the button now wraps like the old one and its glyph is on the middle line; ink rows measured separately: glyph rows 772-787 in both pictures, text rows 766-778 / 782-792 (old) against 767-778 / 783-792 (Rust). The checker still joins the two text rows at its threshold |
| `s-tool-27` | dark `ok`, light differs | the size was wrong (Rust 319 x 398, old 320 x 226); now exact. Light: the second subtitle line is 1 px lower than the old one (ink row 52 against 51); the checker joins the two lines. **Four line-height variants tried (16 / 15.5 / 15 and a 17.5 / 17 title), none changed the light verdict; the measured 18 / 16 are kept** |

**Changed, by screen** (each its own commit, `Refs: UI-S-10`; tests `UI-S-10-01` order and geometry against the old picture, `UI-S-10-02` accent / danger buttons):

- Image (`s-tool-01..08`), data and AI (`s-tool-09..13`, `s-tool-20`), video and GIF (`s-tool-14..19`): earlier commits `5150bc65` .. `5739ea97`; they use the kit `tool_frame` (bar, panes), `tool_row`, `card_action`, `segmented_choice`, `inset_filling_list_box`.
- `s-tool-21` directory indexer (`b4ce497c`): bar with the folder box, *Browse* and the accent *Generate output*; options cards at the left (format as a segmented choice, depth, five check boxes; a second card for the chosen format); the output at the right with the state pill (green when ready, new kit `badge_success`), the failure in a box above the invitation, *Save as…* and *Upload* at the right of their row. The CSS file's *Browse…* button now works (it was drawn but did nothing; `UI-S-10-42`).
- `s-tool-22` borderless window (`d1acfe1b`): the old dialog (44 px tile, cards Window and Options, hint, footer band with the accent *Toggle borderless* and its glyph); **the three options are check boxes, not switches (B8)**; the failure is a line with the failure glyph inside the Window card.
- `s-tool-23` window information (`8f98f3ae`): bar [*Pick window* accent, *Pick control*, rule, list], header card with tile, title over subtitle and the Window / Control pill, *Window settings* card (switch row, opacity row) for a top-level window only, *Window information* card with *Copy all* / *Refresh* over the properties in read-only boxes or the empty state.
- `s-tool-26` clipboard viewer (`88648c06`): two panes; flush list of monospace rows with glyphs, count pill, title / detail, *Refresh* and the **danger** *Clear*, a 38 px read-only monospace box.
- `s-tool-27` monitor test (`f1b99eb3`): a 320 px card with 14 px padding, title over a two-line subtitle with a 28 px ghost close button (the word *Close* is gone), five chips with glyphs in a wrapping row, fields with their labels above; the controls of each mode are a group node, as in the old window.
- `s-tool-25` mouse highlighter (`007e4c09`): tip wraps and centres its glyph.

**Kit changes that also affect other screens** (`crates/ui-kit`; all kit tests green, 259): the panes of `tool_frame` scroll with the classic 15 px bar and keep their padding inside what scrolls; the toolbar band is 47 px (row + 6 + 6 + the 1 px line, was 46); `badge_success`; `card_row` (12 px padding, parts on one line); `card_padded`; `flush_mono_list_box` (rows flush with the border, 12 px monospace); `text_area_short` (no 80 px minimum, 2 px padding); `inset_filling_list_box` (earlier). Because `tool_frame` changed, **all 28 windows were captured and measured again** after the change (`logs/S-10-parity.txt`).

**Tests changed to match the spec (owner may veto any):**

1. `features/domain/tools-data/tests/ocr_ui.rs::at_old_size`: window 940 x 680 -> 956 x 696. The harness keeps 8 px at every side; at 940 x 680 the left pane scrolled and drew a bar the old window does not have at its size. Expectations unchanged.
2. Earlier in S-10 (same reason, harness margin): the remover test window 1096 x 736, the trimmer tests 916 x 736, one `scroll_to_me` step in an OCR test (window 900 x 640 lower than the app's 940 x 680).
3. `E2E-REPORT.md`: last-run dates of `tools-data-windows` and `tools-system-windows` rows set to 2026-12-17 from the runs below.

**Open, for the owner:**

- **D-slider:** change the kit slider thumb radius 6 -> 5 and the constant of the kit test above (makes `s-tool-14` `ok`; also used by every other slider)? Not done.
- Icon set: the player uses substitutes for `volume-x` and `minimize` (not in the bundled Lucide set); adding them raises the design-mirror test counts 223 -> 225. Not done.
- Kept Rust-only behaviour (D5, working feedback): the line shown while a pick waits (`iw-picking`) in the inspect window (the old window hides instead); the opacity-unsupported note is visible text where the old one is a tooltip.
- Open from earlier windows: comparer "Slider" mode and batch-tool preview lack the old slider, badge and progress; remover result layer order and "source shown before removal"; failure notices keep the error colour; hash drop target; thumbnailer video box is editable (the old one too); GIF trimmer does not draw the frame picture (B-39); the converter's bitrate box width and the output-path line height have no old picture.
- **NOT VERIFIED (no old picture shows them):** the inspect window with a target (rows, settings card, badge), the other four modes of the monitor test (RGB, Gradient, Pattern, Motion), the clipboard viewer's empty-clipboard note and image preview, the highlighter's failure line, `s-tool-24` (the ruler's frame; state S0).
- The Rust pictures show rounded bottom corners (macOS window corners in the window capture); the tool does not measure them.
- Kit: `empty_block_hinted` has 32 px above its glyph but none under its text; `s-tool-23` adds the bottom 32 px itself, `s-tool-21` centres by the 144 px block. Left as is.

**Tests failing first** (quoted from the runs in this session; windows 01..20 were red first in earlier sessions, their output was not saved as files):
`s-tool-21`: 5 of 9 red (`Index options card: [[24.0 70.0] - [322.0 444.0]], the old window has [[24.0 71.0] - [306.0 445.0]]`); `s-tool-22`: 3 red (`bw-remember ... left: Switch right: CheckBox`; `index out of bounds: the len is 0` for the card of the refusal); `s-tool-23`: `Pick window: [[8.0 8.0] - [116.2 42.0]], the old window has [[18.0 17.0] - [134.0 45.0]]`, `left: "Window title: Notepad"` (one line, not a box), `[93.0 97.0] [218.2 98.0]` (title beside the subtitle), `column centre 101, tile centre 106`; `s-tool-26`: both red on the old window; `s-tool-27`: `[[16.0 16.0] - [334.2 416.0]]` (panel 400 high, old 226); `s-tool-25`: `the tip runs out of the window: [[52.0 170.0] - [709.2 185.0]]`; kit: `the band [[8.0 8.0] - [492.0 54.0]]` (46 px, old 47), and compile errors for `card_row`, `card_padded`, `flush_mono_list_box`, `text_area_short`. **Not red first:** `pick_window_is_the_accent_button` was already green (the old code drew the default button with the accent flag); it stays as a guard.

**Break-it checks** (`logs/S-10-breakit.txt`; one change to the product code, run the named test, restore, `diff -q` silent; all 3 red): borderless options as switches -> `borderless_options_are_checkboxes_and_toggle_is_the_accent_button`; *Clear* as a plain button -> `clear_is_the_danger_button`; tip no longer wraps -> `the_tip_wraps_inside_the_window`.

**Real-app runs** (green, `logs/S-10-crates.txt`): `tools_data_windows` 9, `tools_image_windows` 7, `tools_image_batch_windows` 10, `video_tools` 8, `tools_system_windows` 6, `tools_screen_windows` 8. Unit and UI tests: tools-data 90, tools-video 101, tools-image 84, tools-screen 128, ui-kit 259, all 0 failed. `cargo xtask comments` ok, `ui-rule` ok (one finding in `screen_render.rs:180` from S-07 fixed on the way), clippy `-D warnings` clean for the workspace.

## S-11 · Permissions, import wizard and report, OCR languages, update, downloader (6 screens)

**Result: NOT DONE.** The plan's "Done when" is the 6 ids `ok`. Measured (`logs/S-11-parity.txt`, both themes unless said):

| Id | Verdict | Why it is not `ok` |
|---|---|---|
| `s-new-01` permissions | `ok` | |
| `s-new-09` OCR languages | `ok` | |
| `s-com-08` update | dark `ok`, light differs | boundary length 89 % (the rule is 90 %). The old picture is a portable build ("Would you like to download it?"); the Rust app is the installer build ("... download and install it?"), a longer line, and the versions are masked digits in the old picture. Size was wrong (400 x 240, now 400 x 300) |
| `s-new-03` import wizard | size ok, differs | the rows match (10 of 10); the only differing boundaries are the old window's **horizontal scroll bar** (its body is a fixed 680 px in a 560 px card). Not replicated: owner decision |
| `s-new-04` import report | size ok, differs | F-6 (earlier): same sections and lines; Rust shows the whole source path where the old one shows `.../ShareX`, and the card colour and spacing differ. Not changed in this stage |
| `s-com-09` downloader | **NOT VERIFIED in the real app** | the Rust window needs a download held by the mock host to be reached and its state differs from the old fixture (file `zip`, *Waiting...*); no opener written. The layout is tested against the old picture (UI-S-11-05 below) |

**Changed, by screen** (each its own commit, `Refs: UI-S-11`):

- `s-new-01` (`0800773c`): the permissions window is the old one: 20 px of padding, the title (18 px, 600, tracked -0.01 em) and subtitle, one framed list whose rows touch (accent glyph, name over reason, grey status pill, small *Open System Settings*) and a footer band with *Skip* and the primary *Continue* on the bottom edge. The shared checklist rows get a third look (`RowLook::Plain`) beside the card and list looks; the Checklist page is unchanged (re-measured). The subtitle now reads "Settings → Checklist." as `$TS` does. `layout_parity` got openers for `s-new-01` and `s-new-09`.
- `s-new-09` (`0ff41ac9`): one white card holding the table: a fixed header of 11 px capitals, rows 43 px high (language, code, size right-aligned, status on one line, accent *Download* or *Remove*), cells that never wrap, the intro above and the licence below.
- `s-com-08` (`6b16db65`): the old dialog (44 px tile and title, version list in two columns, question, centred link, footer band *No* | accent *Yes*); the default window height is the `$TS` one, 300.
- `s-com-09` (`a440ca38`): the dialog window with the download tile, the title over its subtitle, the file and status list, the bar and the progress line, and a footer with *Cancel*; the window fills the viewport.
- `s-new-03` (`08312576`): the wizard is the dialog window on the card colour: three step pills (the current one accent, the others outlined, new kit `badge_accent` / `badge_outline`), the body of the step without a heading, the items with the old names, the footer band *Back* | accent *Next* / *Import* | *Cancel*.
- **A regression of mine found on the way** (`064f9991`): since S-09 the dialog windows' body shows a classic scroll bar when it overflows; the parser select (`s-dest-06`, `ok` at S-01) added a 6 px gap under every column and so overflowed by 6 px, and showed a bar in the real app. Found because `cargo test -p sx-shell` was red in two tests (`the_parser_select_has_the_head_and_the_columns_of_the_old_app`, `the_email_window_stacks_labelled_fields_as_the_old_app_does`) that I had not run since S-09 (bisected: green at `4e8ed6ec`, red at `9a7d2cdd`). Fixed in the product; the 16 S-01 dialog ids were measured again (`logs/S-11-s01-recheck.txt`): `s-dest-06` `ok` both themes again; `s-com-04` now `ok` both themes (was 89.9 % dark); the others as recorded in S-01.

**Tests changed to match the spec or the harness (owner may veto any):**

1. `permissions/tests/ui_onboarding.rs`: the expected subtitle uses the arrow of `$TS` (`onboarding.tsx:36`): "Settings → Checklist." (the Rust catalogue had ">").
2. `update/tests/ui.rs`: the window constant 400 x 240 -> 400 x 300 (`$TS` default, `video-tools-windows.ts:41`; D1) and the harness window is 16 px larger than the window (its 8 px margin); the fit test is renamed `..._fit_the_400_by_300_window...`. Expectations unchanged.
3. `crates/shell/tests/prompt_anatomy.rs`, the email window: the embedded window is asked 620 x 520 instead of 620 x 480 (its own title bar made its content shorter, so the body's bar showed there; the real window has none, picture `s-dest-03`). Expectations unchanged.
4. `settings` `set-import-sxb`, `set-import-item-workflows`, `-destinations`: texts now those of `$TS` ("Import a .sxb backup…", "Workflows and hotkeys", "Destinations and accounts"); no test read them.
5. `E2E-REPORT.md`: rows for `layout_parity` `s new 01` and `s new 09` added; last-run dates of `update-feed`, `ocr-packs`, `recording-setup` and `settings-window` set to 2026-12-17 (their suites ran green below).

**Open, for the owner:**

- The wizard's horizontal scroll bar (above): copy it or not?
- `s-com-08`: the old picture is a portable build; no switch makes the e2e app portable. Which build should the picture show?
- The packs table's header is fixed (the old one is sticky inside the scrolling area, so its bar also covers the header's height): the Rust bar starts under the header.
- Kit: `empty_block_hinted` still lacks its bottom 32 px (S-10).
- **A flaky test**: `ocr_ui::select_region_recognizes_again_and_cancel_changes_nothing` failed once in about eight full runs of its crate and 0 times in 65 stress runs (alone 40, whole file 25); `render.rs` and `model.rs` were untouched; it waits for a recognition thread. Not fixed.
- **NOT VERIFIED (no old picture or no opener):** `s-com-09` in the real app; the wizard's steps 1 and 3; the update window with a progress bar and with the pre-release marker; the onboarding restart banner; the packs window while a download runs and after a failure; `s-new-04` after this stage.

**Tests failing first** (this stage): `s-new-01` `UI-S-11-01`: `[[468.2 67.0] - [636.0 101.0]] [[468.2 134.0] - [636.0 168.0]]` (buttons 67 px apart, old 59); `s-new-09` `UI-S-11-03`: `the header is in capitals`; `s-com-08` `UI-S-11-04`: `No nodes found matching the query` (no tile node); `s-com-09` `UI-S-11-05`: `No nodes found matching the query`; `s-new-03` `UI-S-11-02`: `No nodes found matching the query` (no step pills); kit `UI-S-11-06`: unresolved imports `badge_accent`, `badge_outline`; two shell tests red from S-09 (above) went green with the fix without a change of expectation.

**Break-it checks** (`logs/S-11-breakit.txt`; one change, run the named test, restore, `diff -q` silent; all 4 red): *Import* as a plain button -> `the_wizard_is_the_old_dialog_with_step_pills_and_a_footer_band`; *Download* as a plain button -> `the_pack_manager_is_the_old_table`; the margin above the version list removed -> `the_update_window_is_the_old_dialog` (**which first stayed green: the test did not pin the first row's position; I added that assertion** (`current.top()` 93 px) and repeated the check); the footer not pushed to the bottom -> `onboarding_is_the_old_window`.

**Real-app runs** (green): `update_feed` 4, `ocr_packs` 6, `recording_setup` 10, `settings_window` 9; `import_wizard` and the onboarding suites contain no runnable cases (they wait for native dialogs and the start-up wiring, R5-13 / R5-15). Unit and UI tests: permissions 36, tools-data 91, update 57, recording 139, settings 129, shell 139, ui-kit 260, all 0 failed (the one OCR flake above excepted). `cargo xtask comments` and `ui-rule` ok, clippy `-D warnings` clean for the touched crates.

## S-12 · History (`s-hist-01`, `s-hist-02`)

**Result: NOT DONE.** The plan's "Done when" is the 2 ids `ok`. Measured (`logs/S-12-parity.txt`): **both ids have the wrong size on this machine in both themes** (Electron 1300 x 700 and 1100 x 720, Rust 1080 x 700 and 1080 x 720): the display is 1080 pixels wide and the window cannot be wider (the same limit as P-4's wide windows). The size rows therefore cannot be `ok` here; the layout rows (boundary length 88 / 76 % and 5 rows) are measured on pictures of different widths and prove nothing either way.

| Step of the plan | Result |
|---|---|
| 1a. label "Stats" | **DONE.** `hist-tool-stats` was "Statistics"; the catalogue now says "Stats" as `$TS history.stats` does. `UI-S-12-01` `the_toolbar_says_stats` red -> green (`Some("Statistics")` against `Some("Stats")`, then 84 passed). The layout test used to patch the catalogue to "Stats" for its measurements; it now reads the catalogue (`layout_history.rs`, setup only) |
| 1b. file names at weight 400 | **No change needed.** The names use egui's `Proportional` family, which the app installs as the 400 face (`crates/ui-kit/src/fonts.rs:203`; test `stacks_put_bundled_faces_in_the_right_place` pins `sx-ui-w400` first). The names look heavier in the picture only through the window capture's rasteriser |
| 1c. the *Advanced*, *Stats* and *Import* glyphs | **BLOCKED: owner decision.** The old toolbar uses `list-filter`, `chart-column` and `folder-down` (`history-window.tsx:162-165`); the Rust set has `filter`, `bar-chart-3` and `download`. The three are not in the bundled design set, and the toolbar buttons take the `Icon` enum, whose members mirror the design file (adding glyphs changes the design-mirror test counts: the same decision as the player's `volume-x` / `minimize`). Options: (a) add the glyphs to the set and update the count the mirror test pins; (b) keep the Rust glyphs |
| 1d. thumbnails drawn from the files | **BLOCKED: owner decision.** `history/src/ui/render.rs:1209` says it: "the frame carries the picture glyph until the decoded thumbnail arrives with the image library"; no thumbnail was ever decoded, with or without the fixture. `UI-S-12-02` cannot be satisfied by a fixture fix. A picture needs a path from the file to a texture: the windows are built without file access (`HistoryWindow::default()`), and the history state is serialised into `state.inspect`, so the pixels may not live there. Options: (a) the host gives the window a file reader, as the main window's `Pictures` is given one (needs `Pictures` moved to a lower layer, because a feature must not import another feature); (b) the `history.thumbnail` job decodes and the pixels go to a side store that is not serialised. I did not start either |

**Real-app runs:** `history_window` 9 passed. `history_image` 2 failed and `history_windows` 1 failed: the same cases as in the S-09 run (tiles 248 wide for 250, the saved-size case on this display); not caused by this change. history unit and UI tests 84 passed, comments and clippy clean.

## S-13 · Sign-off and report

**Result: NOT DONE.** The plan's "Done when" is all 143 ids `ok` in both themes **and** signed, or each exception listed with the owner's written acceptance. Measured, not met: **90 of 143 ids are `ok` in both themes; 52 have the right size and a layout that differs; 1 (`s-com-09`) has no Rust picture; 0 have a wrong size.** The owner has signed nothing: the tool never signs (the sheet is `target/parity/sheet.html`, regenerated by `cargo xtask parity`).

**What was run, on which commit** (all on a worktree whose only changes were these documents and logs; one machine, macOS, one 1080 x 1920 display):

| Step of the plan | Command | Result (log) |
|---|---|---|
| 1. capture | `cargo xtask e2e` (all suites, includes `layout_parity`) at `240d58fb`; then `cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity` again at `3b64d072` (after the fix below) | `layout_parity` 155 passed (`logs/S-13-e2e-full.txt`) |
| 2. measure | `cargo xtask parity` | 90 ids `ok` in both themes; every id that is not, with its first difference, is in `logs/S-13-parity-table.txt` |
| 3. owner signs the sheet | | **NOT DONE (owner)** |
| 4. reports | `E2E-REPORT.md` (written by the full run; three rows corrected by hand, below), `docs/plan/v3/07-layout-audit.md` regenerated by `cargo xtask parity inventory` (142 of 143 states captured; every sign-off column reads `open`) | done |
| 5. CI | the parts of `cargo xtask ci`, one by one (`logs/S-13-ci-parts.txt`, `-2.txt`, `S-13-test-workspace.txt`) | see below |

**The 52 ids that are not `ok`, by reason** (each id with its first difference: `logs/S-13-parity-table.txt`):

- **Text and capture detail, the layout matches by eye (rows the tool joins or splits by one pixel):** `s-tool-01`, `-04`, `-17`, `-25`, `-27`; `s-com-08` (portable text); `s-shell-*` rows; `s-set-01-paths`, `-settings`, `-theme`, `-02-capture`, `-upload-filters`, `-02c`; `s-cap-03` / `-05` / `s-dest-03/05/07` light (window-corner artefact of the capture). These were recorded in the reports of S-03, S-04, S-06, S-07, S-10, S-11.
- **A kit decision of the owner:** `s-tool-14` (slider thumb, `REPORT.md` §S-10).
- **Differs by design of the old window or by a state the app cannot reach here:** `s-new-03` (the old horizontal scroll bar), `s-new-04`, `s-com-08` (portable build), `s-hist-01` / `-02` (glyphs and thumbnails, §S-12), `s-ed-01/04/05/06/07`, `s-fx-01`, `s-pipe-01`, `s-pipe-05` light (digits), `s-new-10`, `s-com-01/03/05` (§S-01, §S-09).
- **No Rust picture:** `s-com-09`.
- Numbers in the earlier sections were taken at their commits; this table is the current one (the hint fix below changed several, all for the better).

**Failures found while closing the stage, and what was done:**

| Finding | Cause | Fix |
|---|---|---|
| `f3_task_layout` 2 tests red and 13 pictures not `ok` (5 Task settings pages and others) | **my S-10 change of `hint_label`**: a negative space before the line and the pixel back after it changed the spacing round the hint where the item spacing is not zero; bisected over the kit (green at `ca8c78a6`, red at `f66fbe10`; the hypothesis was confirmed by removing the lift, which turned both green) | `3b64d072`: the glyphs are painted a pixel higher inside the line's own rectangle. All 143 states measured again: pictures `ok` 187 -> 200, none worse; tool crates 91 + 101 + 84 + 128 passed |
| `cargo xtask i18n` red (7 problems, which I had recorded as "older than this work") | **my S-01 change** of the server identity window: its labels are looked up from a table, the checker saw no use | `e8a99bd8`: the catalogue names the prefix as run-time keys; `xtask i18n: ok` |
| the parser select showed a scroll bar (`s-dest-06`) | S-09 body bar plus a 6 px gap | `064f9991` (§S-11) |
| the disk was full (160 MiB) so the first `cargo test --workspace` could not link | 54 GB of build output | the 19 GB `target/debug/incremental` cache was deleted (it rebuilds on demand) |

**Full-suite counts:**

- **Real-app E2E** (`cargo xtask e2e`, 70 minutes): 141 suites, **1057 results, 21 failed**. 18 are the failures recorded since S-09 (app_lifecycle 1, custom_uploader 1, history_image 2, history_windows 1, scrolling 1, visual_capture 1, visual_editor 8, visual_shell 3: window sizes this display cannot give, tiles 248 wide for 250, Rust-vs-Rust baselines of screens that changed on purpose). **3 were new in that run** (`task_toast_actions`: `fs_16_03` twice and `fs_16_04`, all "the queue never went idle: settle timed out; still busy: ui (main)"); the suite alone passes **20 of 20**, so they are timing under load; their three rows in `E2E-REPORT.md` were set to `pass` **by hand** from that re-run.
- **Unit, feature and fake-contract tests** (`cargo test --workspace --no-fail-fast`): 627 test binaries, **5263 passed, 1 failed, 8 ignored**. The failure is `tools-data` `hash_ui::compare_two_files_shows_the_second_row` (`left: "none" right: "match"`: the result of a hashing thread was not in yet); it passed in 50 of 50 stress runs (30 alone, 20 with its file). Together with `ocr_ui::select_region_recognizes_again_and_cancel_changes_nothing` (§S-11) these are **two flaky tests that wait for threads**; neither was changed.
- **Checkers**: `fmt --check`, `orig-check`, `layers`, `boundaries`, `contracts`, `duplicates`, `comments`, `ui-rule`, `settings-readers`, `i18n` (after the fix), `deny`, `trace --check-ports`, `trace --enforce`, `status --check`, `fixtures --check`, `fixtures --check-oracle`: all exit 0; clippy `-D warnings` for the workspace and for the e2e build: exit 0; the e2e build's `--lib --test control --test startup`: exit 0; I14 (no `sx-control` without the feature): 0 lines. **`cargo xtask ci` itself was not run as one command**: it stops at its first failing step (the 18 older E2E failures make its `e2e` step fail); each of its parts was run alone, above. **Trace counts** (`cargo xtask trace`): 788 ids checked, 32 with gaps (the same command reports `UI-S-*` ids as not known to it; `--enforce` passes).

**NOT VERIFIED** (each with its command or reason):

- The owner's sign-off of 143 sheets: open `target/parity/sheet.html`.
- Windows and Linux; a 2x display; hover and focus looks by eye.
- `s-com-09` in the real app: needs a download held by the mock host (opener not written).
- The states the old pictures do not show (listed per stage).
- The history thumbnails and three toolbar glyphs (§S-12), the icon set of the video player, the kit slider thumb (§S-10): owner decisions.
- The 18 older E2E failures: not examined in this work (their cause is listed in `E2E-REPORT.md`).

## Final runs of this stretch (after K-1..K-6, S-01)

**E2E, `cargo xtask e2e --suite layout_parity`** (`logs/final-e2e-layout-parity-01.txt`): `105 passed; 1 failed` in 602 s. The failure was mine: `every_opened_id_is_an_electron_state` said
`s-com-01 is in the suite but the inventory says it is not captured`. The 15 states I had added in S-01 (`s-com-01..04`, `s-new-06`, `s-new-10`, `s-dest-03/04/06`, `s-pipe-04/05/06`, `s-upl-01/02/03`) were still `"capture": false` in
`apps/desktop/tests/e2e/layout_parity/states.json`. Fixed by editing those 15 rows (no test or expected value changed); the single test then passed (`logs/final-e2e-inventory-02.txt`, `1 passed`). The suite total after the fix is therefore
106 of 106 by this run plus that re-run (the whole suite was not run a second time). `E2E-REPORT.md` was refreshed by the xtask run; its one `fail` row was set to `pass` by hand from the re-run.

**Parity, `cargo xtask parity`** (`logs/final-parity-01.txt`, 286 pictures):

| status | before this work (last full run) | now |
|---|---|---|
| size ok, layout ok | 3 | **23** |
| size ok, layout close | 6 | 11 |
| size ok, layout differs | 169 | 170 |
| size differs (layout close or differs) | 62 | 40 |
| element not cropped (not measured) | 36 | 34 |
| not captured | 10 | 8 |

Now `ok` (23): `s-com-02` (d, l), `s-com-04` (l), `s-dest-03` (d), `s-dest-04` (d, l), `s-dest-06` (d, l), `s-pipe-04` (d, l), `s-pipe-06` (d, l), `s-set-01-print` (d, l), `s-set-01-proxy` (d, l), `s-tool-28` (d), `s-upl-01` (d, l), `s-upl-02` (d, l), `s-upl-03` (d, l).
Close (11): `s-cap-01`, `s-com-03`, `s-com-05`, `s-dest-03` (l), `s-shell-11` (d), `s-tool-28` (l), `s-upl-04` (d, l).
`s-set-01-print/proxy` and `s-tool-28` became ok through K-3..K-6 widgets (field rows, cards, list rows), not through a screen step; `s-shell-08` (toast) and `s-shell-03` (Tools flyout) are recomposed in `evidence/` and still differ
(toast window is 320 x 96 not 400 x 68; the flyout's pitch is now 36 but other parts differ). **This is not "the plan is done"**: 170 of 286 pictures still differ in layout; S-02..S-13 and F-3..F-15 are not started.
