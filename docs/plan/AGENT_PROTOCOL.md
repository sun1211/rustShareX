# Agent protocol: how humans and AI agents work on the Rust migration

For everyone who implements cards: the owner, Claude Code (local and cloud) and other agents. It is the `$TS`
master-plan protocol adapted to Rust and to a port with an oracle. Direct mode (README §9, the default) keeps §4.3,
§4.5 evidence and §6, and replaces PRs with per-card commits on `rust_migrate`.

## 1. Roles

| Role | Who | Does |
|---|---|---|
| Owner | the human | Priorities, decisions (report §8), ADR acceptance, reviews, merges, `human` cards |
| Implementer | an agent or the owner | Executes one card end to end (§4) |
| Reviewer | an agent asked by the owner | `/code-review` or the §8 checklist |

Agent ids in `STATUS.md`: `tam`, `claude-cli`, `claude-cloud`, `copilot-cli`; add `#n` for parallel sessions.

## 2. Which agent for which card

| Agent | Best for | Avoid |
|---|---|---|
| Cloud agents | `Fit: any`: libraries, kernel, features with fakes, uploader batches, effect batches, xtask checks, docs | Anything needing a window, OS permissions, hardware, a `$TS` worktree with Node, or real accounts |
| Local agent (CLI) | `local-*`: native platform code, overlays, UI, E2E, spikes, oracle exports (R0-09), packaging; also any card | — |
| Owner | `human` cards, ADRs, real-account smoke tests, signing | — |

## 3. Standard context pack (load before every card)

Read only these, in order:

1. `CLAUDE.md`.
2. `docs/convention.md` §0, §7, §7.1, §8, §17.2 (verification) and the sections the card names.
3. `docs/plan/README.md` §5–§7.
   Then [`IMPLEMENTATION_GUIDE.md`](IMPLEMENTATION_GUIDE.md) §2 (the loop) and §3 (what to take next); §4 when you write tests.
4. Your card in its phase file.
5. The card's **Port from** list: the `$TS` source **and its tests** (`git show main:<path>`, or a worktree at
   `../sharex-ts`), then the `$ORIG` members it cites, the flow and screen sections.
6. The ids the card owns: `cargo xtask trace --card <id> --list` (until R0-05 lands: the inventory rows whose `$TS`
   owner is in the card's **Ports** line).
7. Handoff notes of the cards in **Depends on** (`docs/plan/handoffs/<ID>.md`).

Open only the files the card names; search `$ORIG` and `$TS` by type or member name. `$ORIG` is not in this branch:
`git grep -n <Name> 6f1119d1 -- docs/reseach/shareX_old`, then `git show 6f1119d1:docs/reseach/shareX_old/<path>`.

## 4. Lifecycle of a card

```
todo ──claim──► in-progress ──ready──► in-review ──merge──► done
                    │                       │
                    └──► blocked ◄──────────┘
```

### 4.1 Pick
A `todo` row whose **Depends on** cards are all `done` (or `partial` with the needed part done, stated in Notes).
Prefer your lane and the current wave.

### 4.2 Claim
- **Direct mode:** first commit changes only your `STATUS.md` row (Status `in-progress`, Owner your id).
- **Card mode:** `git worktree add ../sharex-wt/<ID> -b task/<ID>-<title> origin/rust_migrate`, same first commit,
  draft PR titled `[<ID>] <title>` against `rust_migrate`.

### 4.3 Execute
1. **Port the tests first** (`$TS` cases → Rust tests with the same names and `/// Covers:` tags), then the code.
2. Follow the **Steps** in order; commit after each meaningful step (convention §17.1, `Refs: <ID>`, no AI trailer).
3. Stay inside **Creates / modifies**; hot files by README §6; anything else goes under "Out-of-card changes" in the
   handoff with the reason.
4. **Port behaviour with evidence:** expected values from `$TS` tests, the oracle corpus, `$ORIG` or a flow spec, with
   `// Ported:` / `// Original:` above the case. A `$TS` behaviour that contradicts the original without an X-row is
   reported in the handoff and follows the original (RD6).
5. Write step comments in the same edit as the code (§7.1; the hook checks every edited file).
6. **Verify each task with evidence** (convention §17.2): restate its criteria, pick the strongest method, write a
   missing test first and show it fail, run it and keep the real output, run the edge cases (invalid/empty, boundary,
   failure path), give a verdict. Never edit a test or its expected value to make it pass; if a test looks wrong,
   go to §4.4.
7. Run the card's **Verify** commands, then the full regression run of §17.2 (`cargo build --workspace
   --all-targets`, `cargo xtask ci`, `cargo xtask trace --card <id>`, `cargo xtask e2e --filter <suite>` for UI/E2E
   cards) and record the pass/fail counts.

### 4.4 Blocked
Row → `blocked` with a one-line reason; numbered questions with options and your recommendation in the handoff (or
PR); keep working on what does not depend on the answer. Never change the architecture silently: a deviation needs an
ADR draft (`Proposed`) in the same change.

### 4.5 Finish
1. Every **Acceptance** box checked with evidence (test names, command output, case counts `$TS → Rust`, golden diff
   numbers, timings, screenshots for UI), in the §17.2 final report table. Any `FAIL` → keep working or `blocked`;
   any `NOT VERIFIED` → state `partial`, with the exact command for the owner in the handoff and STATUS Notes.
2. Handoff note `handoffs/<ID>.md` (§5).
3. `STATUS.md` row → `done` with the commit hash (direct mode) or `in-review` + PR (card mode); `partial` lists the
   missing items.
4. Plan updates: if the card was wrong, fix it (and later cards) in the same change and say so.
5. Direct mode: append the session to `PROGRESS.md`.

### 4.6 Abandon or hand over
Push everything, write the handoff with the exact next step, set the row to `todo` with Notes `partial: see
handoffs/<ID>.md`.

## 5. Handoff note (`handoffs/<ID>.md`)

```md
# R2-05 · Name-pattern parser: handoff
- **State:** done | partial
- **Commits / PR:** abc1234..def5678 · **Agent:** claude-cli
- **What exists now:** libs/name-pattern/{lib,tokenizer,eval,tokens}.rs
- **Tests ported:** $TS formats/name-pattern*.test.ts 41 → 41; oracle corpus 512/512 equal
- **Public API:** `evaluate(pattern, &Context) -> String` …
- **Decisions (and why):** …
- **`$TS` vs original differences found:** none | …
- **Deviations from card / convention:** none | …
- **Known gaps / follow-ups:** …
- **Next step (if partial):** …
- **Verify:** `cargo test -p sx-name-pattern` → 41 passed

## Verification (convention §17.2)
| Task | Criteria | Method | Command | Result (evidence) | Verdict |
|---|---|---|---|---|---|
| … | … | unit (failed first on stub) | `cargo test -p sx-name-pattern -- random` | `ok. 6 passed; 0 failed` | PASS |

- **Failures found → fixes (re-run output):** …
- **Full run:** build ok · clippy 0 warnings · tests N passed / 0 failed / M ignored · trace green · e2e …
- **NOT VERIFIED (owner to run):** `<exact command>` — reason
```

Phase summaries: `handoffs/PHASE-R<n>-SUMMARY.md`, written by whoever closes the gate.

## 6. STATUS.md rules

Columns `ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes`. Change only your row; on a
rebase conflict keep both sides' rows. Regenerate with `cargo xtask status` after editing cards (it keeps Status,
Owner and Notes). Stale `in-progress` rows (no commit for 3 days) go back to `todo` at the owner's weekly sync.

## 7. PR template (`.github/pull_request_template.md`, created by R0-07)

```md
## [<ID>] <title>
**Card:** docs/plan/phase-R?-*.md#<anchor> · **Lane:** … · **Agent:** …

### What changed
### Ported from `$TS` / original
- `$TS <path>` → `<rust path>` · tests: N → N · oracle: …
### Acceptance (with evidence)
### Verification (convention §17.2: per-task table, failures + fixes, full-suite counts, NOT VERIFIED list)
### Contracts / capabilities touched
### Out-of-card changes
### Plan updates
### Questions for owner
```

## 8. Review checklist

- [ ] Only this card's scope; hot-file rules followed.
- [ ] Convention §0: no UI or OS crates below L4/L1; OS only via platform traits; argv only from library builders; no
      shell; no feature → feature dependency (`cargo xtask layers boundaries` green).
- [ ] §7: no `unwrap`/`expect`/`panic` outside tests; no external indexing; checked arithmetic on file/network sizes;
      exhaustive matches; `unsafe` only in `platform/native` with `// SAFETY:`.
- [ ] §7.1 comments; §8 UI rule (`cargo xtask comments ui-rule` green).
- [ ] §11.4 safety: persist before risk, delete last, no silent overwrite, secrets only in `SecureStore`.
- [ ] Tests: `$TS` cases ported with counts; oracle comparisons; goldens within tolerance; native contract suites when
      platform code changed; `cargo xtask trace --card <id>` green.
- [ ] Verification (§17.2): a report row per task with the real command and output; missing tests shown failing
      first; edge cases run; no test or expected value edited to pass; nothing under test mocked; NOT VERIFIED items
      have an exact command; full-suite counts reported. Re-run at least one row to confirm.
- [ ] Parity (D18/RD6): nothing added without a label and X-row; nothing in the screen or flow section left out.
- [ ] Commits: Conventional Commits, `Refs:`, no co-author or AI trailers.
- [ ] No secrets or user content in logs, comments, fixtures. Handoff written; STATUS row updated.

## 9. Communication

Everything important is written in the repo (cards, handoffs, ADRs, PROGRESS). Reference cards by id (`R5-11`), the
original by `Type.Member`, `$TS` by path, docs by file + section. Decisions become ADRs; questions and answers are
recorded in the handoff or the ADR.
