//! Named counters a library bumps as it works (Fumola's `Counters`): report 92's benches count the elements sorted in
//! leaf chunks and merged into output chunks.
//!
//! In performance mode a counter lives outside the graph, so counting changes nothing a computation depends on, and
//! the benches can read it. In history mode a counter is what Fumola's is: a cell named by the counter alone (in no
//! space), read with [`peek`] and written with [`poke`] -- each bump one poke, so it shows
//! in the history (a `PokeNode` event and a node version) exactly where Fumola's does.

use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;

use crate::{history_mode, peek, poke, Cell, Symbol};

thread_local! {
    static COUNTERS: RefCell<HashMap<&'static str, u64>> = RefCell::new(HashMap::new());
}

fn graph_cell(name: &'static str) -> Cell<u64> {
    // (Fumola's `Counters.ptr`: `A.pointer(symbol)`, the symbol alone, whatever the current space)
    Cell { name: Symbol::text(name), _t: PhantomData }
}

/// Add `n` to the counter `name` (Fumola: `Counters.add`).
pub fn add(name: &'static str, n: u64) {
    if !crate::counting() {
        // (Timing mode: nothing counted)
        return;
    }
    if history_mode() {
        let c = graph_cell(name);
        let now = peek(&c).unwrap_or(0);
        poke(&c, now + n);
    } else {
        COUNTERS.with(|c| *c.borrow_mut().entry(name).or_insert(0) += n)
    }
}
/// Add one to the counter `name` (Fumola: `Counters.inc`).
pub fn inc(name: &'static str) {
    add(name, 1)
}
/// The counter `name` now (0 if never counted).
pub fn get(name: &'static str) -> u64 {
    if history_mode() {
        peek(&graph_cell(name)).unwrap_or(0)
    } else {
        COUNTERS.with(|c| c.borrow().get(name).copied().unwrap_or(0))
    }
}
/// Every counter back to 0 (in history mode, [`crate::reset`] clears them with the graph).
pub fn clear() {
    COUNTERS.with(|c| c.borrow_mut().clear())
}
