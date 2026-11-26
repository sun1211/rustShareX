//! Robustness harness (R1-09): every registered command gets junk JSON params from every origin. No panic may
//! escape the dispatcher and a failed dispatch must leave the state exactly as it was (invariants I1, I2).
//!
//! Original: none. Ported from: the `$TS` command-bus fuzz cases.

use crate::testing::kit::TestKernel;
use std::panic::{AssertUnwindSafe, catch_unwind};
use sx_contracts::origin::Origin;

/// One broken promise found by the harness.
#[derive(Clone, Debug, PartialEq)]
pub struct Violation {
    /// The command id.
    pub command: &'static str,
    /// The origin it was dispatched from.
    pub origin: Origin,
    /// The junk params.
    pub params: serde_json::Value,
    /// What went wrong.
    pub what: String,
}

/// What a run did and found.
#[derive(Debug, Default)]
pub struct Report {
    /// Dispatches made (commands x origins x shapes).
    pub dispatched: usize,
    /// Dispatches that succeeded (junk happened to be valid for that command).
    pub succeeded: usize,
    /// Dispatches the dispatcher answered with a typed error.
    pub rejected: usize,
    /// Errors that were a caught panic (`CommandError::Internal`).
    pub internal_errors: usize,
    /// Everything that broke a rule; empty means clean.
    pub violations: Vec<Violation>,
}

/// JSON of every basic kind in awkward shapes: wrong type, empty, extreme, deep, huge, unusual text.
pub fn junk_params() -> Vec<serde_json::Value> {
    use serde_json::{Value, json};
    // Nest arrays and objects a few dozen levels deep to catch recursion limits.
    let mut deep = Value::Null;
    // Wrap the value once per level.
    for _ in 0..64 {
        deep = json!({ "a": [deep] });
    }
    vec![
        Value::Null,
        json!(true),
        json!(0),
        json!(-1),
        json!(i64::MAX),
        json!(u64::MAX),
        json!(1.5e308),
        json!(""),
        json!("x".repeat(10_000)),
        json!("\u{0}\u{202e}\u{1f600}"),
        json!([]),
        json!([null, 1, "a"]),
        json!({}),
        json!({ "by": "not a number" }),
        json!({ "by": null, "ms": -5 }),
        json!({ "": "", "__proto__": {} }),
        deep,
    ]
}

/// Runs the harness over every command of `kit`; `kit` is settled after each dispatch so background work of a
/// lucky valid dispatch cannot disturb the next comparison.
pub fn run(kit: &mut TestKernel) -> Report {
    let mut report = Report::default();
    let junk = junk_params();
    // Every command id, from every origin, with every junk shape.
    for id in kit.command_ids() {
        for origin in Origin::ALL {
            for params in &junk {
                report.dispatched += 1;
                let before = kit.view().inspect();
                // A panic must never escape the dispatcher: catch it here to report instead of aborting.
                let outcome = catch_unwind(AssertUnwindSafe(|| kit.dispatch_as(origin, id, params.clone())));
                let violate = |what: String| Violation {
                    command: id,
                    origin,
                    params: params.clone(),
                    what,
                };
                // Classify the outcome: escaped panic, success, or typed error.
                match outcome {
                    // A panic got out of the pipeline.
                    Err(_) => report
                        .violations
                        .push(violate("panic escaped the dispatcher".to_owned())),
                    Ok(Ok(_)) => report.succeeded += 1,
                    Ok(Err(error)) => {
                        report.rejected += 1;
                        // A caught command panic is allowed, but counted so the caller can see it happened.
                        if error == crate::CommandError::Internal {
                            report.internal_errors += 1;
                        }
                        // A refused or failed dispatch must not have changed anything.
                        if kit.view().inspect() != before {
                            report
                                .violations
                                .push(violate(format!("state changed despite error `{error}`")));
                        }
                    }
                }
                // A settle failure means a job never finished: also a robustness problem.
                if let Err(error) = kit.settle() {
                    report.violations.push(violate(format!("settle failed: {error}")));
                }
            }
        }
    }
    report
}
