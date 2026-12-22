//! Diagnostic only (feature `forkprobe`, unix, one thread): samples reduced
//! quiets and forks the process at the reduction decision, so every arm runs
//! from the exact same search state (TT, histories, windows) and leaves the
//! parent search untouched. See docs/archive/fork-probe-2026-12-22.md.
use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::OnceLock;

extern "C" {
    fn fork() -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn _exit(code: i32) -> !;
}

#[derive(Clone, Copy, Default)]
struct State {
    /// Sampling rate per million eligible moves (0 = off).
    rate: u64,
    rng: u64,
    /// Next sample id (0 = none taken yet).
    next: u64,
    eligible: u64,
    /// Impact runs for non-events, per million samples.
    control: u64,
    /// Only confirmed replies get arms, and changed arms run on to the root.
    events: bool,
    /// In an impact child: which arm it is, the sample id and the lowest ply returned from.
    impact: Option<(u64, u8, usize)>,
}

thread_local! {
    static ST: Cell<State> = const { Cell::new(State { rate: 0, rng: 1, next: 0, eligible: 0, control: 0, events: false, impact: None }) };
}

static OUT: OnceLock<File> = OnceLock::new();

fn emit(line: &str) {
    let mut f = OUT.get_or_init(|| {
        let path = std::env::var("PROBE_OUT").expect("PROBE_OUT");
        OpenOptions::new().append(true).create(true).open(path).unwrap()
    });
    f.write_all(line.as_bytes()).unwrap();
}

/// `forkprobe <rate per million> <seed> <control per million>`
pub(crate) fn configure(args: &str) {
    let v: Vec<u64> = args.split_whitespace().map(|x| x.parse().unwrap()).collect();
    ST.set(State { rate: v[0], rng: v[1].wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, control: v[2], events: v.get(3) == Some(&1), next: ST.get().next, ..State::default() });
}

pub(crate) fn report() {
    let s = ST.get();
    if s.rate > 0 {
        emit(&format!("G {} {}\n", s.next, s.eligible));
    }
}

fn draw(s: &mut State) -> u64 {
    s.rng ^= s.rng << 13;
    s.rng ^= s.rng >> 7;
    s.rng ^= s.rng << 17;
    s.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40
}

/// Whether to sample this move (at the rate divided by `thin`); returns its id.
pub(crate) fn sample(thin: u64) -> Option<u64> {
    let mut s = ST.get();
    if s.rate == 0 || s.impact.is_some() {
        return None;
    }
    s.eligible += 1;
    let hit = draw(&mut s) % 1_000_000 < s.rate / thin;
    if hit {
        s.next += 1;
    }
    ST.set(s);
    hit.then_some(s.next)
}

pub(crate) fn events_only() -> bool {
    ST.get().events
}

pub(crate) fn row(line: &str) {
    if ST.get().impact.is_none() {
        emit(line);
    }
}

/// Run `f` in a forked copy of the process; its return value (0-255) comes back.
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
            let code = f();
            _exit(code);
        }
        let mut status = 0;
        assert_eq!(waitpid(pid, &mut status, 0), pid);
        assert_eq!(status & 0x7f, 0, "child died");
        (status >> 8) & 0xff
    }
}

pub(crate) fn wants_control() -> bool {
    let mut s = ST.get();
    let hit = draw(&mut s) % 1_000_000 < s.control;
    ST.set(s);
    hit
}

/// Fork a child that returns into the search (true in the child) and runs to
/// the end of the root iteration; the parent waits and gets false.
pub(crate) fn impact_child(id: u64, arm: u8, ply: usize) -> bool {
    // SAFETY: as in `in_child`.
    unsafe {
        let pid = fork();
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let mut s = ST.get();
            s.impact = Some((id, arm, ply + 1));
            ST.set(s);
            return true;
        }
        let mut status = 0;
        assert_eq!(waitpid(pid, &mut status, 0), pid);
        assert_eq!(status, 0, "impact child died");
        false
    }
}

/// Ancestors of the sampled node report their result the first time they return.
#[inline(always)]
pub(crate) fn returned(ply: usize, alpha: i32, beta: i32, score: i32, stop: bool) {
    let mut s = ST.get();
    if let Some((id, arm, low)) = s.impact {
        if ply < low && !stop {
            let side = i32::from(score > alpha) + i32::from(score >= beta);
            emit(&format!("C {id} {arm} {ply} {side} {score} {}\n", i32::from(beta - alpha > 1)));
            s.impact = Some((id, arm, ply));
            ST.set(s);
        }
    }
}

pub(crate) fn iteration_done(depth: i32, score: i32, best: &str, nodes: u64) {
    if let Some((id, arm, _)) = ST.get().impact {
        emit(&format!("R {id} {arm} {depth} {score} {best} {nodes}\n"));
        // SAFETY: the impact child's work ends here.
        unsafe { _exit(0) }
    }
}
