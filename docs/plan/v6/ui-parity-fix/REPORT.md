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
