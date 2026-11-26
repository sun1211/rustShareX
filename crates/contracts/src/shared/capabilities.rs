//! The capability table of the running platform.

use crate::capabilities::Capability;
use serde::{Deserialize, Serialize};

/// Every feature the platform lists; unlisted features are `none`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityTable {
    /// One row per listed feature.
    pub rows: Vec<Capability>,
}
