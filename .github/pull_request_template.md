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

---
Review checklist (AGENT_PROTOCOL §8):
- [ ] Only this card's scope; hot-file rules followed
- [ ] `cargo xtask layers boundaries contracts duplicates` green; no UI/OS crate below L4/L1
- [ ] No `unwrap`/`expect`/`panic` outside tests; `unsafe` only in `platform/native` with `// SAFETY:`
- [ ] `cargo xtask comments ui-rule` green; every step commented (§7.1)
- [ ] `cargo xtask ci` green; `cargo xtask trace --card <id>` green
- [ ] No secrets or user content in logs, settings or `state.inspect`
- [ ] Commits are Conventional Commits with `Refs: <card>` and no AI trailer
