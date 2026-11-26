//! `PolicySource`: system policies (X5: registry, managed preferences, `/etc/sharex/policy.json`).

use crate::error::PlatformResult;
use std::collections::BTreeMap;

/// Policy name to value, as the administrator set them.
pub type PolicyMap = BTreeMap<String, serde_json::Value>;

/// Reads policies at start-up.
pub trait PolicySource: Send + Sync {
    /// All policies; empty when none are set.
    fn read(&self) -> PlatformResult<PolicyMap>;
}
