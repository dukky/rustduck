//! Work counters (feature `count`, single thread, diagnosis only): how many
//! evaluations, updates, rows and refreshes a search does, by kind of node.
//! `counts` (UCI) prints and clears them.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

thread_local! {
    static C: RefCell<BTreeMap<String, u64>> = const { RefCell::new(BTreeMap::new()) };
    /// Kind of node asking for an evaluation.
    pub(crate) static CTX: Cell<&'static str> = const { Cell::new("root") };
    /// Where the last evaluation asked for came from: "cache" or "net".
    pub(crate) static SRC: Cell<&'static str> = const { Cell::new("") };
    /// Key evaluated by the net for a reduction, until the child asks for it.
    pub(crate) static LMR_KEY: Cell<(u64, bool)> = const { Cell::new((0, false)) };
    static TOP: Cell<usize> = const { Cell::new(0) };
    /// Per ply of the accumulator stack: what its node did about an evaluation.
    static WHY: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn add(k: impl Into<String>, v: usize) {
    C.with(|c| *c.borrow_mut().entry(k.into()).or_insert(0) += v as u64);
}
pub(crate) fn top(t: usize, fresh: bool) {
    TOP.set(t);
    WHY.with(|w| {
        let mut w = w.borrow_mut();
        if w.len() <= t {
            w.resize(t + 1, "unseen");
        }
        if fresh {
            w[t] = "unseen";
        }
    });
}
pub(crate) fn mark(s: &'static str) {
    WHY.with(|w| {
        if let Some(x) = w.borrow_mut().get_mut(TOP.get()) {
            *x = s;
        }
    });
}
pub(crate) fn why(t: usize) -> &'static str {
    WHY.with(|w| w.borrow().get(t).copied().unwrap_or("unseen"))
}
pub(crate) fn lmr_end() {
    let (k, _) = LMR_KEY.get();
    if k != 0 {
        add("lmr.net.child never asked", 1);
        LMR_KEY.set((0, false));
    }
}
pub(crate) fn print() {
    C.with(|c| {
        for (k, v) in c.borrow().iter() {
            println!("cnt {v} {k}");
        }
        c.borrow_mut().clear();
    });
}
