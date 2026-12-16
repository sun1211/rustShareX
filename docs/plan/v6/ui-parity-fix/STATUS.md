# UI parity fix: status per plan item

Plan: `docs/plan/v6/ui-parity/04-implementation-plan.md` (the spec). This file lists **every** item of that plan in plan
order with one of: **DONE** (criteria met, evidence linked), **BLOCKED: <reason>**, **NOT STARTED**, or **PARTIAL** (what is
done and what is not). Nothing is called complete unless the row says DONE.

Owner decisions answered on 2026-12-15: D1-D9 approved as recommended in plan §P-6. Commit policy: one Conventional Commit
per finished card, `Refs: <card>`, no Co-Authored-By trailer.

Logs of the real command output are in `logs/`. Before/after side-by-side pictures are in `evidence/`.

| Item | Status | Evidence / note |
|---|---|---|
| P-1 reference folder + scale from the capture | DONE | `REPORT.md` §P-1, `logs/P-1-*.txt`. NOT VERIFIED: a 2x display; `trace --card` checks 0 ids |
| P-2 reliable window pictures, element crops (D7) | PARTIAL | mechanism DONE (`REPORT.md` §P-2, `logs/P-2-*.txt`). Open: pictures of the 18 element + 5 not-captured states need P-3 openers and P-5 hooks. Display is now 1 x 1080x1920: wide-window sizes NOT VERIFIED |
| P-3 same state as the old picture (openers) | PARTIAL | 12 of 18 rows DONE, `s-set-01-theme` BLOCKED (owner decision), 5 rows wait for F-1/F-11/P-5 (`REPORT.md` §P-3) |
| P-4 window sizes (groups A, B, C) | PARTIAL | group A 9 of 11 DONE (select dialog -> F-1, ffmpeg-missing -> S-11); group B/C 6 resizes DONE; wide windows NOT VERIFIED on a 1080x1920 display (`REPORT.md` §P-4) |
| P-5 hooks to reach states | PARTIAL | prompt hooks (`prompts.select/error/result`) DONE with test UI-P-5-01 red -> green (`REPORT.md` §P-5, `logs/P-5-*.txt`); the other 6 rows NOT STARTED |
| K-1 window dialog frame | DONE (widget) | `dialog_window` + `footer_buttons` + ring only after a key press; tests UI-K-1-01..05 red -> green, break-it check red (`REPORT.md` §K-1, `logs/K-1-*.txt`). NOT VERIFIED: windows that use it (S-01) |
| K-2 buttons | DONE | full-width centred label (UI-K-2-01 red -> green), danger tints control (UI-K-2-02); other rows covered by existing passing tests (`REPORT.md` §K-2); big action button `big_button` for `s-pipe-04` (UI-K-2-07/08, no red run, break-it check red; `REPORT.md` §S-01 s-pipe-04) |
| K-3 fields and form rows | DONE (widgets) | label-above `field`, text area padding 10/8 + 18 px line, resize grip with vertical drag: UI-K-3-00..04 red -> green, break-it check red (`REPORT.md` §K-3 part 2). mono field (UI-K-3-05, no red run), number field unit `suffix` (UI-K-3-06 red -> green, break-it check red; not used by a screen yet) (`REPORT.md` §K-3 part 3). K-3 widgets DONE; use in S-04/S-10 pending |
| K-4 cards, banners, drop zone, kv grid, status bar | DONE (widgets) | `banner`, `drop_zone`, `kv_grid`, `capsule_icon`, `status_bar_icon`, card heading 18 px icon / 15 px title / 20 px line / 2 px margin; tests UI-K-4-01..08 (`REPORT.md` §K-4). Not used by a screen yet except through `card_action`, `capsule`, `status_bar` (callers unchanged) |
| K-5 lists, trees, tabs, menus, nav rows | PARTIAL | list box inset/34 px rows/accent bar, tree child guide line, menu rows 30 px with the accent gradient on hover, Tools flyout pitch 36 (UI-K-5-01..06, `REPORT.md` §K-5). Tab strip and nav rows (`.navrail .ni` 31 px) not changed: no test in the plan's six ids covers them |
| K-6 type weights, scroll bars, toast card | PARTIAL | weights already matched (UI-K-6-01 passes at once, break-it red); settings page and navigation show their bar (UI-K-6-02, 03); toast card drawn as the old one (UI-K-6-04). Bars also applied to the Tools flyout, effects rows, OCR languages and pin options with no per-place test (NOT VERIFIED). Toast window stays 320x96, hover buttons vs 68 px and the overflow notice are S-03 (`REPORT.md` §K-6) |
| K-7 emoji (D6) | NOT STARTED | |
| F-1 select dialog | PARTIAL | behaviour + picture structure DONE (UI-F-1-01/-04/-05 red -> green, UI-P-5-01 covers -02/-03); `s-com-05` measures `size ok, layout close`, not `ok` (`REPORT.md` §F-1, `evidence/s-com-05.*.jpg`) |
| F-2 error window trigger (D9) | DONE (trigger + behaviour) | panic hook + `ErrorReporter`; UI-F-2-01..04 red -> green, 3 break-it checks red (`REPORT.md` §F-2). Look of the window = S-01; UI-thread panics still end the process |
| F-3 fake update / clock / scroll switches | DONE (switches) | `SHAREX_E2E_FAKE_UPDATE` (UI-F-3-01, 02, 04), `SHAREX_E2E_FAKE_SCROLL` (UI-F-3-03, 05), `SHAREX_E2E_FAKE_CLOCK` + `platform.fake.clock.advance` (UI-F-3-06, 07); `docs/control-protocol.md` written. `s-com-08` picture differs (S-11); `s-cap-04` picture waits for F-13. Scrolling options e2e was already red (`REPORT.md` §F-3) |
| F-4 editor Print button opens Print options | DONE (behaviour) | UI-F-4-01 (click `bb-print` -> `print-options`) and UI-F-4-02 (`Print…` -> one job on the recording printer) in one real-app test, no longer `#[ignore]`; window content/look is S-09 step 9 (`REPORT.md` §F-4) |
| F-5 flyout rows Index folder / Animated GIF maker | DONE (behaviour) | UI-F-5-01 (GIF maker, already worked: R-13), UI-F-5-02 (Index folder: fixed), UI-F-5-03 (tray click keeps the job); plan wording "asks for a folder first" differs from `$TS` (`REPORT.md` §F-5) |
| F-6 import report: inert, details, collapsible, footer | DONE (behaviour); `s-new-04` still `size ok, layout differs` | UI-F-6-01 (inert, detail, accounts), 02 (toggle), 03 (footer); real-app picture shows the same sections and lines as the old one (`REPORT.md` §F-6) |
| F-7 task settings pages and cards | DONE (behaviour) | UI-F-7-01 (a group row opens its own page: fixed), 02-04 (Tools / General / Upload cards: already existed); (a) Task row and (b) override cards were opener problems (`REPORT.md` §F-7). `s-set-02-*` still `size ok, layout differs` except `s-set-02-tools-image-editor` dark `ok` (S-04) |
| F-8 checklist FFmpeg row | DONE (behaviour) | UI-F-8-01 (real app: 7 rows, FFmpeg 6th), 02 (no legend), 03 (lookup asked at every refresh), 04 (detail line, row grows). `s-set-01-checklist` still `size ok, layout differs` (S-04: one list with dividers, status pills, double title); `s-new-02` has no Rust capture state (element crop by id prefix, P-2) |
| F-9 Integration rows (D3) | DONE (macOS behaviour) | UI-F-9-01..05: rows Start ShareX / Chrome / Firefox with the store buttons, backed by the integration service; `s-set-01-integration` still `size ok, layout differs` (S-04). Windows/Linux: no integration service is composed there, the platform's five switches stay (NOT VERIFIED on those systems) |
| F-10 mouse highlighter form (D4) | DONE (behaviour) | UI-F-10-01..03: the window holds the page `t-tools-mouse-highlighter` (one definition, same code as Task settings); edits save below `DefaultTaskSettings.ToolsSettings.MouseHighlighterOptions`; `s-tool-25` and `s-set-02-tools-mouse-highlighter` both `size ok, layout differs` (form row layout is S-04 item 11) |
| F-11 editor start screen | DONE (behaviour) | UI-F-11-01..03 + kit test; `s-ed-02` both themes `size ok, layout close` (720×440 element crop). Rust-vs-Rust `visual_editor` baselines were already red on 2026-12-14 and are not touched (owner rule) |
| F-12 effects bottom bar | DONE (bar); OPEN (2 functions) | UI-F-12-01 + 3 break-its; `s-fx-01` footer matches the old picture (7 buttons, order, spacer, 28 px glyph buttons). The old *Open image…* / *Load from clipboard* LOAD a source picture; the Rust *Open image* / *Copy to clipboard* hand the RESULT away: labels kept, owner decision needed (`REPORT.md` §F-12). Picture overall still `layout differs` (column layout = S-09) |
| F-13 scrolling capture window | DONE (behaviour) | UI-F-13-01..04 + 3 kit break-its + Stop break-it; `s-cap-03` and `s-cap-04` have Rust pictures (`size ok, layout differs`). Open for S-07: dashed frame of the scroll border; *Ready* text not reachable (job starts a capture) |
| F-14 viewer small images | DONE (behaviour); parity NOT VERIFIED here | UI-F-14-01, 02 + 2 break-its; viewer e2e suites pass; the display is 1080 × 1920 so `s-view-01` size differs (needs a 2560 × 1440 display; command in `REPORT.md` §F-14) |
| F-15 pin placement (report only) | REPORT ONLY (no code change, by plan) | cause re-read in `window.rs:137-160`; owner decision needed (`REPORT.md` §F-15); `s-pin-02` stays without a picture on a multi-display Mac |
| S-01 dialogs and prompts (17) | PARTIAL (16 of 17 rebuilt; 8 not yet layout ok) | `s-com-01/02/03` rebuilt on `dialog_window` + new `mono_box`: UI-S-01-00..03 red -> green; `s-com-02` layout ok, `s-com-03` close, `s-com-01` differs (font width, K-6); real run found + fixed a footer pushed out of the window (UI-K-1-10); `s-com-05` close. `s-com-04` look rebuilt (light ok, dark 89.9 % recall). `s-dest-06` rebuilt (layout ok both themes). `s-dest-03` email + `s-dest-04` YouTube rebuilt (UI-S-01-03/06/07 red -> green; `s-dest-04` ok both, `s-dest-03` dark ok / light close). `s-new-10` rebuilt (UI-S-01-05/08, positions match, layout differs by text width). `s-upl-01/02/03` rebuilt (UI-S-01-09..11 red -> green, layout ok both themes). `s-pipe-04` rebuilt with the new kit `big_button` + `text_field_mono` (UI-S-01-12/13 red -> green, layout ok both themes, `pipeline_dialogs` 26 passed). `s-pipe-05/06` rebuilt on the tasks chrome (UI-S-01-14/15 red -> green; `s-pipe-06` ok both themes, `s-pipe-05` differs by data digits only; head title now 600 weight + -0.44 px tracking, a hypothesis the owner must confirm). `s-new-06` rebuilt as its own window kind `ffmpeg-missing` 520x320 (UI-S-01-16/17 red -> green, size ok, layout differs by text only). S-01 has no id NOT STARTED left (`REPORT.md` §S-01) |
| S-02 main window, rail, flyout (4) | NOT STARTED | |
| S-03 small shell windows (10) | NOT STARTED | |
| S-04 settings and task settings (40) | NOT STARTED | |
| S-05 hotkey settings (1) | NOT STARTED | |
| S-06 destinations, custom uploader, remote storage (6) | NOT STARTED | |
| S-07 capture and recording (9) | NOT STARTED | |
| S-08 pipeline windows (3) | NOT STARTED | |
| S-09 editor, effects, viewer, pin, print (17) | NOT STARTED | |
| S-10 tool windows (28) | NOT STARTED | |
| S-11 permissions, import, OCR, update, downloader (6) | NOT STARTED | |
| S-12 history (2) | NOT STARTED | |
| S-13 sign-off and report | NOT STARTED | the owner signs; the tool never signs |
