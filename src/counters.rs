//! Named counters a library bumps as it works (Fumola's `Counters`): outside the graph, so counting changes nothing a
//! computation depends on. Report 92's benches count the elements sorted in leaf chunks and merged into output chunks.

use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static COUNTERS: RefCell<HashMap<&'static str, u64>> = RefCell::new(HashMap::new());
}

/// Add `n` to the counter `name`.
pub fn add(name: &'static str, n: u64) {
    COUNTERS.with(|c| *c.borrow_mut().entry(name).or_insert(0) += n)
}
/// Add one to the counter `name`.
pub fn inc(name: &'static str) {
    add(name, 1)
}
/// The counter `name` now (0 if never counted).
pub fn get(name: &'static str) -> u64 {
    COUNTERS.with(|c| c.borrow().get(name).copied().unwrap_or(0))
}
/// Every counter back to 0.
pub fn clear() {
    COUNTERS.with(|c| c.borrow_mut().clear())
}
