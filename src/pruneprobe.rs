//! Diagnostic only (feature `pruneprobe`, unix, one thread, never for games):
//! samples quiet-move pruning decisions, whatever the rules say about them.
//! The process is forked twice at the decision, so that searching the move at
//! full depth and as the engine would (reduced, then again if it beats alpha)
//! start from the same tables and leave the running search alone. One line per
//! sample in $PRUNEPROBE_OUT; columns in `scripts/diag/prune_aim_study/an.py`.
use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::OnceLock;

extern "C" {
    fn fork() -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn _exit(code: i32) -> !;
}

/// Nodes an arm may use before it is given up (reported as such).
pub(crate) const ARM_NODES: u64 = 400_000;

thread_local! {
    /// The lowest depth sampled.
    static MIN: Cell<i32> = const { Cell::new(1) };
    /// Samples per million decisions at depth 1 (doubles every two plies), random state.
    static ST: Cell<(u64, u64)> = const { Cell::new((0, 1)) };
}
static OUT: OnceLock<File> = OnceLock::new();

pub(crate) fn row(text: &str, more: bool) {
    let mut f = OUT.get_or_init(|| {
        let path = std::env::var("PRUNEPROBE_OUT").expect("PRUNEPROBE_OUT");
        OpenOptions::new().append(true).create(true).open(path).unwrap()
    });
    f.write_all(format!("{text}{}", if more { " " } else { "\n" }).as_bytes()).unwrap();
}

/// `pruneprobe <rate at depth 1, per million> <seed> [lowest depth]`
pub(crate) fn configure(args: &str) {
    let v: Vec<u64> = args.split_whitespace().map(|x| x.parse().unwrap()).collect();
    MIN.set(v.get(2).map_or(1, |&d| d as i32));
    ST.set((v[0], v[1].wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1));
}

pub(crate) fn rate_at(depth: i32) -> u64 {
    if depth < MIN.get() {
        return 0;
    }
    (ST.get().0 << ((depth - 1) / 2).clamp(0, 6)).min(1_000_000)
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

/// Run `f` in a forked copy of the process and wait for it.
pub(crate) fn in_child(f: impl FnOnce()) {
    // SAFETY: diagnostic; the engine runs one thread and the child only
    // searches, appends to a file and exits without unwinding.
    unsafe {
        let pid = fork();
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            ST.set((0, 1));
            f();
            _exit(0);
        }
        let mut status = 0;
        assert_eq!(waitpid(pid, &mut status, 0), pid);
        assert_eq!(status, 0, "child died");
    }
}
