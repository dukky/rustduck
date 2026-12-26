//! Diagnostic only (feature `budgetprobe`, one thread, never for games):
//! samples moves from the second on, before any rule has judged them, and searches
//! them at full depth on the spot. The tables see that extra search; at a few
//! samples per 10,000 nodes this hardly matters. One line per sample in
//! $BUDGETPROBE_OUT; the columns are named in `scripts/diag/budget_fit.py`.
use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::OnceLock;

/// Nodes an arm may use before it is given up (reported as such).
pub(crate) const ARM_NODES: u64 = 400_000;

thread_local! {
    /// The lowest depth sampled.
    static MIN: Cell<i32> = const { Cell::new(1) };
    /// Samples per million decisions at depth 1 (doubles every ply), random state.
    static ST: Cell<(u64, u64)> = const { Cell::new((0, 1)) };
}
static OUT: OnceLock<File> = OnceLock::new();

pub(crate) fn row(text: &str, more: bool) {
    let mut f = OUT.get_or_init(|| {
        let path = std::env::var("BUDGETPROBE_OUT").expect("BUDGETPROBE_OUT");
        OpenOptions::new().append(true).create(true).open(path).unwrap()
    });
    f.write_all(format!("{text}{}", if more { " " } else { "\n" }).as_bytes()).unwrap();
}

/// `budgetprobe <rate at depth 1, per million> <seed> [lowest depth]`
pub(crate) fn configure(args: &str) {
    let v: Vec<u64> = args.split_whitespace().map(|x| x.parse().unwrap()).collect();
    MIN.set(v.get(2).map_or(1, |&d| d as i32));
    ST.set((v[0], v[1].wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1));
}

pub(crate) fn rate_at(depth: i32) -> u64 {
    if depth < MIN.get() {
        return 0;
    }
    (ST.get().0 << (depth - 1).clamp(0, 9)).min(1_000_000)
}

pub(crate) fn sample(depth: i32) -> bool {
    let (rate, mut x) = ST.get();
    if rate == 0 {
        return false;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    ST.set((rate, x));
    (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 24) % 1_000_000 < rate_at(depth)
}

/// Run `f` with sampling off.
pub(crate) fn quietly(f: impl FnOnce()) {
    let old = ST.get();
    ST.set((0, 1));
    f();
    ST.set(old);
}
