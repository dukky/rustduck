//! Diagnostic only (feature `lmrprobe`, unix, one thread; never for games):
//! samples late move reduction decisions. The process is forked at the
//! decision, so every arm (full depth, the chosen reduction, one ply less, one
//! more) starts from the same tables and the running search is not touched.
//! One row per sample in $LMRPROBE_OUT, one per arm; columns are named in
//! `scripts/diag/lmr_signals.py`.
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

#[derive(Clone, Copy)]
struct State {
    /// Samples per million eligible moves at depth 3; doubles per ply (0 = off).
    rate: u64,
    rng: u64,
    next: u64,
}

thread_local! {
    static ST: Cell<State> = const { Cell::new(State { rate: 0, rng: 1, next: 0 }) };
}
static OUT: OnceLock<File> = OnceLock::new();

pub(crate) fn row(line: &str) {
    let mut f = OUT.get_or_init(|| {
        let path = std::env::var("LMRPROBE_OUT").expect("LMRPROBE_OUT");
        OpenOptions::new().append(true).create(true).open(path).unwrap()
    });
    f.write_all(line.as_bytes()).unwrap();
}

/// `lmrprobe <rate at depth 3, per million> <seed>`
pub(crate) fn configure(args: &str) {
    let v: Vec<u64> = args.split_whitespace().map(|x| x.parse().unwrap()).collect();
    ST.set(State { rate: v[0], rng: v[1].wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, next: ST.get().next });
}

pub(crate) fn rate_at(depth: i32) -> u64 {
    (ST.get().rate << (depth - 3).clamp(0, 6)).min(1_000_000)
}

/// Whether to sample this decision; returns its id.
pub(crate) fn sample(depth: i32) -> Option<u64> {
    let mut s = ST.get();
    if s.rate == 0 {
        return None;
    }
    s.rng ^= s.rng << 13;
    s.rng ^= s.rng >> 7;
    s.rng ^= s.rng << 17;
    let hit = (s.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 24) % 1_000_000 < rate_at(depth);
    s.next += u64::from(hit);
    ST.set(s);
    hit.then_some(s.next)
}

/// Run `f` in a forked copy of the process and wait for it.
pub(crate) fn in_child(f: impl FnOnce()) {
    // SAFETY: diagnostic; the engine runs one thread and the child only
    // searches, appends to a file and exits without unwinding.
    unsafe {
        let pid = fork();
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let mut s = ST.get();
            s.rate = 0;
            ST.set(s);
            f();
            _exit(0);
        }
        let mut status = 0;
        assert_eq!(waitpid(pid, &mut status, 0), pid);
        assert_eq!(status, 0, "child died");
    }
}
