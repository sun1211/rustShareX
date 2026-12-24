# v8 handoff, 2026-12-24

Both `wip(studio)` commits hold combined code, not one card each. The cards from U-01 on have no REPORT, ledger or E2E-REPORT entries yet.

## State
- Committed per card: P-01..P-04, K-01..K-09. K-04 is PARTIAL (the resting pointer is in the video on macOS 27.3, needs D11).
- Code written, U-01..U-36 and U-38: break-its are in `logs/<card>-breakit.txt`. U-02 and U-16 were not red; their tests were strengthened afterwards and must be run again.
- U-06 STUCK: excluding a window has no effect on macOS 27.3 (evidence still to be written up, ties to D11).
- U-31 PARTIAL: the preview plays no sound.
- U-39: code and 6 tests are green; E-U39-4 and E-U39-5 are not written.
- U-41/U-42: sizes, bitrates, estimate, GIF passes and `studio.export {prefs}` are done and tested. Missing: the dialog (S-STU-18), keeping the choices in `StudioExport.json`, refusing an invalid typed size, E-U41-4, E-U41-5, break-its, real runs.
- Not started: U-40, U-43, U-44, I-01..I-06, C-01..C-03. Blocked on the owner: U-37 (D7), U-45 (D12), U-46 and U-47 (D11).

## E2E on the U-38 state (before the second commit)
Green: studio_recording 11, studio_export 3, recording_bar 10, recording_setup 10, capture_overlay 31 (2 ignored), settings_hotkeys 8, jobs 2, w3_mac_jobs 81. studio_editor: 7 passed, 3 failed.
- `the_keys_split_and_trim_at_the_playhead`, `a_refused_merge_is_told`: green alone. The key test left its new Split key behind; it now resets the keys.
- `every_inspector_changes_the_picture`: a real fault, the Settings icon kept showing the panel of the selected zoom. `studio.tool` now clears the selection, as `$RL` `EditorShell.tsx:498` does.
- Neither fix has been run in E2E.

## Found and fixed
- An export could hang for ever: `apad` without an end, 4 of 24 runs. Now `apad=whole_dur`: 0 of 96 (`logs/K-09-run/apad-hang.txt`).

## Not run
The second commit was tested only with `cargo test -p sx-feature-studio -p sx-studio-model -p sx-ffmpeg --all-features` (230 passed, 0 failed, 1 ignored). `cargo check -p sharex-desktop --features e2e --tests` compiles. Open: clippy, `cargo xtask ci`, E2E, every real run from U-01 on.

## Spec conflict for the owner
U-U41-1 says a 2560x1600 source with QHD gives 1920x1200. The cited `$RL` source gives that for FHD, and 2560x1600 for QHD. The code follows the source.
