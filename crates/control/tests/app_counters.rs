//! `app.counters`: the counters the app registers and bumps are what the e2e suites read.
//!
//! Spec: plan v6 card P2b (`docs/plan/v6/PLAN_v6_improve_resource_consume.md`): "the method `app.counters` answers
//! `{ counters: { <name>: u64 } }` with static names … registers the names at 0".
#![allow(clippy::expect_used, clippy::unwrap_used)]

use serde_json::json;
use std::sync::Arc;
use sx_control::{EngineQueue, Handler, Router, UiBridge, counters};

/// A router with no window and no engine: `app.counters` needs neither.
fn router() -> Router {
    Router::new(
        UiBridge::new(),
        EngineQueue::new(Arc::new(|| {})),
        Arc::new(|_| {}),
    )
}

/// Covers: [P2b] the method lists every registered name at 0, and a bump or a set is read back
#[test]
fn app_counters_lists_every_registered_name_at_zero() {
    counters::register(&["test_alpha", "test_beta"]);
    // 1. Both names are there before anything happened, and at 0
    let answer = router().call("app.counters", &json!({})).unwrap();
    assert_eq!(answer["counters"]["test_alpha"], 0, "{answer}");
    assert_eq!(answer["counters"]["test_beta"], 0, "{answer}");
    // 2. A bump adds one, a set replaces the value (a gauge)
    counters::bump("test_alpha");
    counters::bump("test_alpha");
    counters::set("test_beta", 7);
    let answer = router().call("app.counters", &json!({})).unwrap();
    assert_eq!(answer["counters"]["test_alpha"], 2, "{answer}");
    assert_eq!(answer["counters"]["test_beta"], 7, "{answer}");
}
