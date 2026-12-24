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
    /// Percent of missed or found fail highs, and per 100,000 of the others,
    /// that are also run on to the end of the root iteration.
    impact: (u64, u64),
    /// In such a run: the sample id, whether its move got full depth, and the
    /// lowest ply returned from so far.
    run: Option<(u64, bool, usize)>,
}

thread_local! {
    static ST: Cell<State> = const { Cell::new(State { rate: 0, rng: 1, next: 0, impact: (0, 0), run: None }) };
}
static OUT: OnceLock<File> = OnceLock::new();

pub(crate) fn row(line: &str) {
    let mut f = OUT.get_or_init(|| {
        let path = std::env::var("LMRPROBE_OUT").expect("LMRPROBE_OUT");
        OpenOptions::new().append(true).create(true).open(path).unwrap()
    });
    f.write_all(line.as_bytes()).unwrap();
}

/// `lmrprobe <rate at depth 3, per million> <seed> [impact %] [control per 100,000]`
pub(crate) fn configure(args: &str) {
    let v: Vec<u64> = args.split_whitespace().map(|x| x.parse().unwrap()).collect();
    ST.set(State { rate: v[0], rng: v[1].wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, next: ST.get().next, impact: (v.get(2).copied().unwrap_or(0), v.get(3).copied().unwrap_or(0)), run: None });
}

pub(crate) fn rate_at(depth: i32) -> u64 {
    (ST.get().rate << (depth - 3).clamp(0, 6)).min(1_000_000)
}

fn draw(s: &mut State) -> u64 {
    s.rng ^= s.rng << 13;
    s.rng ^= s.rng >> 7;
    s.rng ^= s.rng << 17;
    s.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 24
}

/// Whether to sample this decision; returns its id.
pub(crate) fn sample(depth: i32) -> Option<u64> {
    let mut s = ST.get();
    if s.rate == 0 {
        return None;
    }
    let hit = draw(&mut s) % 1_000_000 < rate_at(depth);
    s.next += u64::from(hit);
    ST.set(s);
    hit.then_some(s.next)
}

/// Run `f` in a forked copy of the process and wait for its result.
pub(crate) fn in_child(f: impl FnOnce() -> i32) -> i32 {
    // SAFETY: diagnostic; the engine runs one thread and the child only
    // searches, appends to a file and exits without unwinding.
    unsafe {
        let pid = fork();
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let mut s = ST.get();
            s.rate = 0;
            ST.set(s);
            _exit(f());
        }
        let mut status = 0;
        assert_eq!(waitpid(pid, &mut status, 0), pid);
        assert_eq!(status & 0x7f, 0, "child died");
        (status >> 8) & 0xff
    }
}

pub(crate) fn wants_impact(event: bool) -> bool {
    let mut s = ST.get();
    if s.impact == (0, 0) {
        return false;
    }
    let hit = if event { draw(&mut s) % 100 < s.impact.0 } else { draw(&mut s) % 100_000 < s.impact.1 };
    ST.set(s);
    hit
}

/// Fork a copy that goes on searching (true there) until the root iteration
/// ends; the parent waits and gets false.
pub(crate) fn impact_child(id: u64, full: bool, ply: usize, nodes: u64) -> bool {
    // SAFETY: as in `in_child`.
    unsafe {
        let pid = fork();
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let mut s = ST.get();
            s.rate = 0;
            s.impact = (0, 0);
            s.run = Some((id, full, ply + 1));
            ST.set(s);
            row(&format!("I {id} {} {ply} {nodes}\n", full as u8));
            return true;
        }
        let mut status = 0;
        assert_eq!(waitpid(pid, &mut status, 0), pid);
        assert_eq!(status, 0, "impact child died");
        false
    }
}

/// The nodes on the path report how they ended: 0 failed low, 1 between, 2 failed high.
#[inline(always)]
pub(crate) fn returned(ply: usize, alpha: i32, beta: i32, score: i32, cut_node: bool, nodes: u64, stop: bool) {
    let mut s = ST.get();
    if let Some((id, full, low)) = s.run {
        if stop {
            row(&format!("R {id} {} -1 0 0000 {nodes}\n", full as u8));
            // SAFETY: the copy's work ends here.
            unsafe { _exit(0) }
        }
        if ply < low {
            let end = i32::from(score > alpha) + i32::from(score >= beta);
            row(&format!("C {id} {} {ply} {end} {score} {} {} {nodes}\n", full as u8, i32::from(beta - alpha > 1), cut_node as u8));
            s.run = Some((id, full, ply));
            ST.set(s);
        }
    }
}

pub(crate) fn iteration_done(depth: i32, score: i32, best: &str, nodes: u64) {
    if let Some((id, full, _)) = ST.get().run {
        row(&format!("R {id} {} {depth} {score} {best} {nodes}\n", full as u8));
        // SAFETY: the copy's work ends here.
        unsafe { _exit(0) }
    }
}
