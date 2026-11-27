//! Interface counters for the network monitor (`sysinfo`, safe API over `getifaddrs`, `/proc/net/dev`, `GetIfTable2`).
//!
//! Original: `NetworkInterface.GetIPv4Statistics` in `ShareX.HelpersLib` (`NetworkManager`). `$TS` has no counter reader
//! (its `ping.ts` is the latency probe, a different feature), so this is new code for the `NetworkStats` trait.

use crate::error::{PlatformError, PlatformResult};
use crate::net::{InterfaceCounters, NetworkStats};
use sysinfo::Networks;

/// Reads the counters the OS keeps for every interface.
#[derive(Default)]
pub struct NativeNetworkStats;

impl NetworkStats for NativeNetworkStats {
    fn counters(&self) -> PlatformResult<Vec<InterfaceCounters>> {
        // A fresh list each call: interfaces come and go (VPN, Wi-Fi)
        let networks = Networks::new_with_refreshed_list()
            .map_err(|e| PlatformError::Io(format!("interface list unavailable: {e}")))?;
        let mut out: Vec<InterfaceCounters> = Vec::new();
        // One row per interface
        for (name, data) in &networks {
            out.push(InterfaceCounters {
                name: name.to_string_lossy().into_owned(),
                bytes_received: data.total_received(),
                bytes_sent: data.total_transmitted(),
            });
        }
        // The OS order is arbitrary; a stable one lets the monitor diff two readings
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }
}
