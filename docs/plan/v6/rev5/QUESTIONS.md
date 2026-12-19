# Rev 5 questions (`QUESTIONS.md`)

Plan: `docs/plan/v7/plan_v6_rev5_remain.md` §9 and §8.2. Ledger: `TASKS.md`. Opened 2026-12-19 by P-01/P-03.

**Numbering.** D-numbers were reused three times. In this file `D13` and `D15` … `D27` are **this plan's** (§3.2). Older meanings are written with their source: *V6-D14* = execution mode (V6 §9, `PLAN_v6_improve_resource_consume.md:939`), *E20-D14* = the L5 floor (`handoffs/E-20.md` §6), *E22-D15* = the FFmpeg lookup (`handoffs/E-22.md`).

---

## §A · Answers already in the repo (quoted; no new question)

| Decision | Quote | Source |
|---|---|---|
| D1 … D9 | "**Answered 2026-12-15:** D1 yes · D2 as written · D3 **no** · D4 60 s and pre-warm on · D5 **no** (C6 closed) · D6 as written · D7 ask · D8 crate `sx-shell-core` · D9 yes." | `PLAN_v6_improve_resource_consume.md:941` |
| D10 | "D10 = **A**" | `handoffs/P0-red-list.md:62` ("Owner answers (2026-12-17)") |
| D11 | "D11 = **all 12 ids of table C**" | same line |
| D12 | "D12 = adopt Revision 4 (EC11, EC12, flake, resume, borderline, ±1 MB)" | same line. **Rev 5 D12 is therefore answered**, nothing to ask. |
| D13 (first part) | "D13 = measure the emoji table first, ask at E-16" | same line; the measured numbers are in `handoffs/E-16.md` §4 (8,994,611 B `.tsv`, −6.8 to −7.3 MB if compressed or downloaded) |
| D13 (later) | "The 9 MB emoji table (owner decision D13: kept)"; "compress or download the emoji table (−7 MB, declined as D13)" | `target-verdict/README.md:62-63`, `:70` (the owner's own words are not in the repo; Q-C2 asks to confirm) |
| D14 (execution mode) | "D14 = one agent, run directly" (2026-12-17) and, on 2026-12-19: "do it your self, do not assign for any sub agent, sub ai" | `handoffs/P0-red-list.md:62`; the request that started this run |
| Z2 variant (a) | commit message "build: lto = "fat" for the release profile (owner decision, Z2 variant (a)): 55.79 to 49.87 MB" | `git show 482e40c0` |

D10 and D11 are read from `handoffs/P0-red-list.md`, not from `handoffs/E-01.md`: **that file does not exist** (new row N-19).

---

## §B · Open questions for the owner (P-03, one numbered batch)

Each question stands alone. "Recommended" is the plan's recommendation, not an answer. Status of every item: **open** until an answer is quoted here with its date. Answered 2026-12-19 (dialog, then the blanket "approve all"); only Q-D26 is still not asked.

| # | Id | Question | Options and consequences | Recommended | Blocks | Answer |
|---|---|---|---|---|---|---|
| 1 | Q-D13b | The owner kept the 9 MB emoji table and declined to shrink it. Does the **T4a hard gate (≤ 38 MB) stay**, so T4a is reported FAIL (49.87 MB now), or does the gate change? | (a) the gate stays, U-09 is closed "declined", T4a FAIL is reported. (b) the owner names a new T4a value (EC7: no gate moves without the owner). (c) reopen the shrink (−7 MB) as new work. | (a) | U-09, C-01 | **Gate stays, FAIL reported** (owner dialog 2026-12-19). U-09 closed as declined. |
| 2 | Q-D15 | The E-09 report judged T3e (hotkey → overlay) against **250 / 200 ms**; plan v6 §1.2 says **≤ 150 ms hard, ≤ 100 ms goal** (`PLAN_v6_improve_resource_consume.md:192`). Was 250 ever approved? | (a) not approved: F-01 sets the budgets file to 150 / 100 and E-09's T3e verdict becomes FAIL (246.7 ms). (b) approved: the approval is quoted and the plan's gate changes. | (a) | F-01, U-10, U-21, C-01 | **Not approved** (owner dialog 2026-12-19). F-01 restores 150 / 100. |
| 3 | Q-D16 | T1a's window is "+30 s … +5 min" but the spec does not say how that becomes one number. Base: 74 MB at +30 s, 48–49 MB at +5 min. | (a) the highest sample in the window. (b) the +5 min sample. (c) the median of the samples. | (a) | P-04 step 2, every T1a verdict | **Highest sample** (owner dialog 2026-12-19). |
| 4 | Q-D17 | Attempt budget per card. | 2 (the owner's checklist) or 3 (the template). | 2 | §8.2 loop guard | **2** (the recommended value; owner message 2026-12-19: "all your suggest is good, approve all"). |
| 5 | Q-D18 | The capture conversion makes three full copies per display (`to_vec`, `to_rgba`, `rgba_image`), on the warm-up and on every real capture. No V6 card covers it. | (a) new card K-01: one RGBA buffer per grab. (b) add it to L2 (already closed). (c) record only. | (a) | K-01 | **New card K-01** (owner dialog 2026-12-19). |
| 6 | Q-D19 | E-27 already implemented S2 item (f) (list the displays only when a saved window position needs it; commits `9683b82d`, `befb9f69`) without asking. | (a) retro-approve (f). (b) revert it. | (a) | U-03 | **Retro-approve (f)** (owner dialog 2026-12-19). |
| 7 | Q-D20 | Add four static perf marks (`hotkey_received`, `grab_started`, `grab_done`, `overlay_window_created`) to split the 236–247 ms of T3e. Same mechanism as D1: names only, off unless `SHAREX_PERF=1`, no content. | approve / reject | approve | P-05, K-01 | **Approve** (owner dialog 2026-12-19). |
| 8 | Q-D21 | E-11 (start-up profile) ran on `052141c4`, after E-22/E-23, not before E-12 as V6 says. | (a) accept as run. (b) accept and also record the plain profile on `$BASE` (one more recording, P-09). | (b) | P-09 | **Accept + record `$BASE`** (owner dialog 2026-12-19). |
| 9 | Q-D22 | E-25 replaced the 64 KiB allocation tracer with `malloc_history` (the tracer cannot see non-Rust or < 64 KiB allocations) without asking. | retro-approve / redo with the tracer | retro-approve | P-08 | **Retro-approve `malloc_history`** (owner dialog 2026-12-19). |
| 10 | Q-D23 | E-09's second pass missed ±10 % on T2b (1.58 → 2.03 /s) and T3c (145 → 175 ms). | (a) re-run those two with 10 runs each and judge on that. (b) accept as is. | (a) | P-06 | **Accept as is** (owner dialog 2026-12-19). **Conflict:** the later message (owner message 2026-12-19: "all your suggest is good, approve all") would mean the recommended "re-run, 10 runs". The explicit choice is kept; P-06 asks once more before it runs. **Asked again 2026-12-19 before P-06 (dialog): "Accept as is" (final).** P-06 does not re-run T2b and T3c ten times; both stay marked as missing the 10 % rule. |
| 11 | Q-D24 | Gate numbers on two displays (the V6 machine, 2560×1440 + 1080×1920) or on one? This Mac has one display on now (`displays=1`); two means the owner connects the second display before the runs. | two (the owner connects it) / one (every number says so) | two | P-02, P-06 | **Two displays** (owner dialog 2026-12-19). The owner connects the 2560×1440 display before P-02 / P-06 can pass. |
| 12 | Q-D25 | Timed runs use an empty `HOME` (no Keychain read; a real `HOME` showed 34–443 s waiting on a password dialog that only a person can answer). | (a) empty `HOME` for all gates; one real-`HOME` run stays NOT VERIFIED. (b) real `HOME` with a build the owner approved once. | (a) | P-02 | **Empty `HOME`** (owner dialog 2026-12-19). |
| 13 | Q-D27 | 5–11 transient 1 MiB icon buffers at start (`render_logo`, `dock_icon`, `to_winit_icon`, `set_title_and_icon_mac`); the spec has no value for them. | (a) new fix card. (b) record only. | (b) | F-04 | **Record only** (owner dialog 2026-12-19). |
| 14 | Q-D26 | Fix scope for the soak growth (+141 … +307 MB in the e2e soak). **Asked after P-07, with its numbers.** | — | — | F-03 | not asked yet |

---

## §C · Confirmations (answers used earlier whose wording is not in the repo)

| # | Id | What is to be confirmed | Why it is asked | Answer |
|---|---|---|---|---|
| C1 | Q-C1 | E-14: the custom allocator adds 1.3 MB to the binary (EC11 FAIL "owner decides"). Keep it? | `handoffs/E-14.md` §4 left it to the owner; `target-verdict/README.md` §4 counts it in the 49.87 MB without saying it was accepted. | **Confirmed: keep** (owner message 2026-12-19: "all your suggest is good, approve all"). |
| C2 | Q-C2 | D13 "kept" / "declined": confirm the wording used in `target-verdict/README.md` (kept = the table stays in the binary; the shrink is not built). | R11: the owner's words are quoted, and they are only paraphrased in the repo. | **Confirmed** (owner message 2026-12-19: "all your suggest is good, approve all"). |
| C3 | Q-C3 | E20-D14, the L5 floor (`handoffs/E-20.md` §6): option A (accept the system part, 118 MB, as a known floor), B (avoid the font parse) or C (keep the e2e as the failing guard). | The handoff leaves the row open; nothing in the repo records the answer. | **Confirmed** (owner message 2026-12-19: "all your suggest is good, approve all"); no option was named, so the state of the code stands (option A: no B or C work exists). The owner may correct this. |
| C4 | Q-C4 | E22-D15, the FFmpeg lookup: the Checklist page looks it up when first drawn (commit `c7379a6e`). Confirm. | Done in code (`Refs: V6-S1`); the answer is not in the repo. | **Confirmed** (owner message 2026-12-19: "all your suggest is good, approve all"). |

---

## §D · STUCK / BLOCKED cards

Opened 2026-12-19 (card P-02). Each row says what is stuck, what I did, and the one thing only the owner can give.

| # | Id | Stuck | What I did | What the owner decides |
|---|---|---|---|---|
| S1 | Q-Quiet | The quiet check FAILED at the first check of the day and again at all four sample sets of the later block (`evidence/P-02-quiet.txt`: Finder up to 80 % (its `TFolderSizingThread` is sizing folders of the boot volume: an Info window or a list view with "Calculate All Sizes"), a VS Code renderer 6-17 %, a Chrome helper 5-8 %, WindowServer 7-9 %, `duetexpertd` 43 % once). The rule is "a process above 5 % CPU means not quiet" (P-02 step 2). | No CPU, wake-up, power or latency number has been taken and none will be (R7). Work that needs no such number goes on (harness, ledger, docs, code cards without a timing proof). | One of: (a) close the Finder info windows, Chrome and VS Code for a measuring session of about 2 h and tell me; (b) name a time window when you are away; (c) say the 5 % rule may be relaxed (then I need the new number: it changes every gate verdict). **Recommended: (b) or (a).** Until then P-02 stays PARTIAL and the timing steps of P-05, P-06, P-07, P-08, P-09, K-01, U-01, U-03 stay blocked. |

**S1 answered 2026-12-19 (owner, chat):** "Verify and continue with normal running OS, not need quite" (I read: option (c), the quiet precondition is waived; the gates themselves are unchanged). **Applied as:** (1) every measuring session writes the top processes by CPU before and after (`evidence/<card>-load.txt`) next to its numbers; (2) every gate still reports min / median / max and the reproduction rule of V6 EC12 (second pass within ±10 %) still applies, so a noisy run is visible and not hidden; (3) the old FAIL of the quiet check in `P-02-quiet.txt` stays as the record of the machine's state, it no longer blocks. S2, S3, S4 are not answered by this line.
| S2 | Q-Keychain | P-02 break-it: "start the run with the real `HOME`: the Keychain wait must show". A binary the OS has not seen, started with your real `HOME`, raises a Keychain dialog on your screen that needs your click, and it asks for items in your login keychain (R13: never touch the owner's data). | Not run. The empty-`HOME` launch is proven instead (N-21, `evidence/N-21-launch-env.txt`; RR-2: `tray_ready` at +432 ms, no dialog, `evidence/P-02-rr2-tray.txt`). | Allow the break-it while you sit at the machine and click **Deny** yourself (then I run it once on a copy of the binary), or accept NOT VERIFIED with its command: `HOME=$HOME SHAREX_PERF=1 SHAREX_PERF_FILE=<file> <fresh copy of the release binary> -silent` and read `tray_ready`. **Recommended: NOT VERIFIED.** |

**S2 answered 2026-12-19 (dialog): "Run it now".** Done in P-02: `evidence/P-02-keychain-breakit.txt`. Same fresh copy of the release binary: `tray_ready` at +675.3 ms with an empty `HOME`, at +8735.7 ms with the real `HOME` (the Keychain wait; `HIDIdle` 0.2 s at the end shows someone answered the dialog). Stopped by its own pid; nothing of mine left running; no SecurityAgent process left.
| S3 | Q-Commit | N-22: the results JSON names the commit of the checkout, not of the binary. Two ways to fix it: (a) a `--commit <id>` flag that labels the run, default the checkout's HEAD; (b) read the build id from the binary if it carries one (it does not today). | Row N-22 opened; fixed before P-06, not before. | **Recommended: (a)**: the smaller change, no product code (R-rule: harness only). Say if you want (b). |

**S3 handled 2026-12-19 (no answer yet; recommended option taken):** the row says "Say if you want (b)", and (a) is a harness-only flag that is removed by deleting one function, so N-22 was built as (a): `--commit <id>` (plain id, 1 to 40 of letters, digits, `.`, `-`, `_`; default the checkout's HEAD). If you want (b) (the build id read from the binary, which means product code), say so and N-22 is reopened.
| S4 | Q-CI | U-10 (X1) as built: the `resource` job fails the pull request for every row of scope `ci`. Today that is red on arrival: on the release build of `4adcb05f` the real budgets file gives `FAIL T4a 49.88 MB` (gate 38), `FAIL T4b-gzip 21.81` (17), `FAIL T4b-xz 14.57` (11) (`logs/U-10-real-run-1.txt`), gates you decided to keep and report as FAIL (Q-D13b); the footprint, thread and wake-up rows of the idle run are red the same way until T1 and T2 are met. And `T4d` (the no-regression ratchet) has no number yet, so it passes whatever the size is. | Built to the letter of X1: scope `ci` = binary size, footprints, wake-ups, frames, threads; scope `local` = latency, CPU share, CPU time. The red check with a scratch budgets file (ratchet 49.885 MB, size rows `local`) is shown: the real binary passes, the same binary + 3 MB fails on `T4d` (`logs/U-10-real-run-2.txt`). Nothing was pushed, so no GitHub job ran. | (1) Which rows should fail a pull request today: **(a)** as built (CI red until the targets are met); **(b)** only the no-regression rows (`T4d`, and the footprint, thread and wake-up rows once each has a ratchet) and the hard size rows `local`; **(c)** your own list. **Recommended: (b)**, because a job that is red on every pull request is soon ignored. (2) Which build is "accepted" for the size ratchet? A person runs `cargo xtask resource --scenario size --update-ratchet` on it; I did not, because the number is yours. |

**S4 answered 2026-12-19 (dialog): "Only no-regression rows (Recommended)".** Built: `T4a`, `T4b-gzip`, `T4b-xz` are scope `local` (warn only in CI); `T4d` (the ratchet) and the other `ci` rows stay. **What this leaves open:** (1) `T4d` has no number, so today the CI job cannot fail on size at all (shown: the +3 MB copy passes, `logs/S4-real-run.txt`); the number is yours: build the release you accept and run `cargo xtask resource --scenario size --update-ratchet`. A build on the hosted runner may differ in size from yours by more than the 0.1 MB tolerance, so the first CI run will say. (2) The footprint, thread and wake-up rows (`T1a`..`T1e`, `T2b`..`T2d`) are still `ci` with their absolute hard gates; P-06 measures them on HEAD, and any that fail there must be decided the same way (local until it has a ratchet), so I do not change them without a number. (3) `T4c` stays `ci`: it compares with `$BASE` and is skipped in CI (no base size there).
