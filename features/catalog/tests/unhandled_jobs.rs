//! Every job has a handler or a marker naming the card that brings it (R4-05, invariant I12).

mod common;

use sx_contracts::origin::Origin;
use sx_kernel::Request;

#[test]
fn every_job_is_handled_or_marked_pending() {
    let mut k = common::start();
    let status = k
        .dispatch(Request::new("jobs.status", Origin::Cli))
        .expect("jobs.status runs");
    let value = serde_json::to_value(status.output).expect("status serialises");
    // An unhandled job is a wiring gap: either a handler is missing or `PENDING` lacks its card.
    assert_eq!(
        value["unhandled"],
        serde_json::json!([]),
        "unhandled jobs: {}",
        value["unhandled"]
    );
}
