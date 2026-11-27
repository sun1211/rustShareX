# ShareX (Rust): quick reference for AI agents

<!-- AGENTS.md is a byte-for-byte copy of this file: edit CLAUDE.md, then `cp CLAUDE.md AGENTS.md`. -->

Read `docs/convention.md` (rules), `docs/architect.md` (design) and `docs/plan/migrations_rust/AGENT_PROTOCOL.md` before changing code.
Work queue: `docs/plan/completion/PLAN.md`.

## Core rules

1. Non-UI logic lives below the UI layer (contracts, libs, kernel, features without `ui`); the OS only through
   `crates/platform` traits; argv only from library builders, never a shell (§0, §11).
2. Never lose a capture: persist before upload/action/editor; these policies live in the `tasks` feature (§11.4).
3. No secrets or user content in logs, settings JSON or `state.inspect`; secrets live in `SecureStore` (§13).
4. Parity first: build what `$TS` and the original do — no unlabelled additions, no silent omissions (plan D18, RD6).
5. **No inline decisions in egui drawing code**: an `if`/`match` arm is one `render_*` call (§8).
6. **Comment every step as you write it**: guards, loops, matches, regex, formulas, argv, workarounds (§7.1).
7. Port tests first: every `$TS` case becomes a Rust test with the same ids (`/// Covers: [F-…]`); a card is done only
   when `cargo xtask trace --card <id>` is green.
8. Commits: Conventional Commits, `Refs: <card>`, **no `Co-Authored-By:` or AI trailer** (§17.1).
9. **Verify with evidence, no assumptions** (convention §17.2): per task restate the criteria, use the strongest
   method (e2e > integration > unit > manual), write a missing test first and show it fail, run it and show the real
   output, run edge cases (invalid/empty, boundary, failure path), verdict PASS / FAIL / NOT VERIFIED. Never change a
   test or expected value to pass; never mock the thing under test; what you cannot run is NOT VERIFIED with the exact
   command. Then build + `cargo xtask ci` + trace with counts, and the report table in the handoff.
10. **Keep the E2E report in sync:** when you add, change, remove or re-run an E2E or visual case, update its entry in
   `apps/desktop/tests/e2e/E2E-REPORT.md` with the latest result (pass/fail, OS, date).

## Traps

- `$TS` = branch `main` @ `6f1119d1` (the TypeScript/Electron app being ported): read it with `git show main:<path>`
  or a worktree; never edit it from this branch.
- `$ORIG` = the original ShareX 21 (upstream HEAD `f9607b8f8f`). It is **not in this branch**: read it from the pinned
  `$TS` commit, `git show 6f1119d1:docs/reseach/shareX_old/<path>` (search: `git grep <name> 6f1119d1 --
  docs/reseach/shareX_old`), or in the `$TS` worktree. Pin `6f1119d1`, not `main`. Read-only, cite by type/member.
- `reseach/` is misspelled on purpose — do not rename it.
- Flow/design/inventory "owner" columns name `$TS` cards (`P3-12`); the Rust owner is the card whose **Ports** line
  lists it.
- Until R0-01 lands there is no Cargo workspace; this branch is docs only.

## How to answer

Address the specific point directly; skip unrelated or long background explanations. Lead with **what can go wrong
and what should be done about it**, with just enough context that someone new to the code can follow.

## Before finishing

`cargo xtask ci` (includes tests; available from R0-07), then the convention §17.2 final report: per-task table,
failures + fixes (re-run), full-suite pass/fail counts, and the NOT VERIFIED list with commands for the owner.
