# 0016 · Custom uploader engines: sxd-xpath, fancy-regex, serde_json + own JSONPath

- **Status:** Proposed
- **Date:** 2026-11-27
- **Card:** R7-03
- **Deciders:** owner (+ copilot-cli)

## Context

`.sxcu` templates run `{json:}`, `{xml:}` and `{regex:}` over server responses, which are hostile input. `$TS` used
JSONPath (Newtonsoft dialect), XPath 1.0 and .NET regex. The engine must never freeze or crash on bad input (convention
§11, `libs/sxcu` card R7-03).

## Options

| Option | Pros | Cons |
|---|---|---|
| `sxd-xpath` + `sxd-document` | Pure Rust XPath 1.0, no C | Small crate, no XPath 2.0 (not needed) |
| `regex` only | Linear time | No lookaround or backreferences that .NET patterns use |
| `fancy-regex` with backtrack limit | .NET-like syntax, bounded work | Needs extra guards (nested repetition, input cap) |
| Hand-written JSONPath over `serde_json` | Exactly the Newtonsoft subset in use | No filters until a case needs them |

## Decision

`libs/sxcu` uses `sxd-xpath`/`sxd-document` for XPath, `fancy-regex` for `{regex:}` and a small JSONPath over
`serde_json::Value` (`$`, `.name`, `..`, `['n']`, `[n]`, `[-n]`, `[a:b]`, `*`). Regex runs with a backtrack limit of
1,000,000 (error "Regular expression took too long and was stopped."), refuses nested repetition such as `(a+)+`, and
caps the searched text at 1,000,000 characters. The syntax parser limits nesting to 64 levels.

## Consequences

JSONPath filters (`[?()]`) answer an error until a corpus case needs them. The three crates are pure Rust, so there is
no C dependency. The proptest hostile-input properties in `libs/sxcu/tests/corpus.rs` guard the no-panic rule.
