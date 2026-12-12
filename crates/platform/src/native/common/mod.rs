//! Native code shared by every OS (no `cfg(target_os)`): the network clients of R7-01 and the updater of E4.

pub mod net;
pub mod updater;
