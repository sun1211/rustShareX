//! Named counters the app bumps and the e2e suites read through `app.counters` (plan v6 card P2b).
//!
//! Original: none. The counters exist only in the e2e build (the control crate is not linked into a normal build, invariant
//! I14); the app's own `counters` module turns `bump` and `set` into nothing there. A name is a static string with no user
//! content. Registered names answer 0 until something bumps them; a gauge (`parked_windows`) is `set`.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

/// The table of the process, by name.
fn table() -> &'static Mutex<BTreeMap<&'static str, u64>> {
    static TABLE: OnceLock<Mutex<BTreeMap<&'static str, u64>>> = OnceLock::new();
    TABLE.get_or_init(Mutex::default)
}

/// Makes every name in `names` exist at 0; a name that exists keeps its value.
pub fn register(names: &[&'static str]) {
    let mut table = table().lock().unwrap_or_else(PoisonError::into_inner);
    // Each name starts at 0 unless it was already counted
    for name in names {
        table.entry(name).or_insert(0);
    }
}

/// Adds one to `name`.
pub fn bump(name: &'static str) {
    let mut table = table().lock().unwrap_or_else(PoisonError::into_inner);
    let value = table.entry(name).or_insert(0);
    *value = value.saturating_add(1);
}

/// Sets `name` to `value` (a gauge such as the number of parked windows).
pub fn set(name: &'static str, value: u64) {
    table()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name, value);
}

/// Every name with its value, in name order.
pub fn snapshot() -> BTreeMap<&'static str, u64> {
    table().lock().unwrap_or_else(PoisonError::into_inner).clone()
}
