//! Measurement only (never merge): record a search's evaluations and replay
//! them with parts of the network bypassed; counters of accumulator work.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub(crate) const REC: u32 = 1;
pub(crate) const REPLAY: u32 = 2;
/// Return the recorded score without calling the network.
pub(crate) const WHOLE: u32 = 4;
/// Skip the layers after the L1 input.
pub(crate) const HEAD: u32 = 8;
pub(crate) const NOREF: u32 = 16;
pub(crate) const NOUPD: u32 = 32;
pub(crate) const NOACT: u32 = 64;
/// Ordinary updates read the same 8 feature rows, over and over.
pub(crate) const HOTROWS: u32 = 128;
/// The same for refreshes.
pub(crate) const HOTREF: u32 = 256;
/// Refreshes read and write one fixed accumulator instead of their entry's.
pub(crate) const HOTENT: u32 = 512;
/// Accumulators of all plies in one place.
pub(crate) const HOTACC: u32 = 1024;
pub(crate) const NOPF: u32 = 2048;
pub(crate) const COUNT: u32 = 4096;
/// Skip the updates of plies below the evaluated one.
pub(crate) const NOMAT: u32 = 8192;

/// `position` empties the finny table (bypassed runs leave it wrong).
pub(crate) const RESET: u32 = 16384;

static MODE: AtomicU32 = AtomicU32::new(0);
#[inline(always)]
pub(crate) fn on(bit: u32) -> bool {
    MODE.load(Relaxed) & bit != 0
}

pub(crate) const NC: usize = 80;
static mut C: [u64; NC] = [0; NC];
#[inline(always)]
pub(crate) fn cnt(i: usize, n: usize) {
    if on(COUNT) {
        // SAFETY: one search thread.
        unsafe { C[i] += n as u64 };
    }
}

static mut TRACE: Vec<(u64, i32)> = Vec::new();
static mut AT: usize = 0;

#[allow(static_mut_refs)]
pub(crate) fn eval(key: u64, full: impl FnOnce() -> i32) -> i32 {
    let m = MODE.load(Relaxed);
    cnt(0, 1);
    if m & COUNT != 0 {
        // SAFETY: one search thread.
        #[allow(static_mut_refs)]
        unsafe {
            if SITE {
                cnt(76, 1);
                EARLY.get_or_insert_default().insert(key);
            }
        }
    }
    if m & (REC | REPLAY) == 0 {
        return full();
    }
    // SAFETY: one search thread.
    unsafe {
        if m & REC != 0 {
            let e = full();
            TRACE.push((key, e));
            return e;
        }
        let (k, e) = TRACE[AT];
        AT += 1;
        assert!(k == key, "replay left the recorded tree at {AT}");
        if m & WHOLE == 0 {
            let got = std::hint::black_box(full());
            let exact = HEAD | NOREF | NOUPD | NOACT | HOTROWS | HOTREF | HOTENT | HOTACC | NOMAT;
            assert!(m & exact != 0 || got == e, "replay score differs at {AT}");
        }
        e
    }
}

#[repr(C, align(4096))]
pub(crate) struct Fixed(pub(crate) [i16; 1536 * 4]);
pub(crate) static mut FIXED: Fixed = Fixed([0; 1536 * 4]);
/// One of the two fixed pairs of accumulators (`HOTACC`: 0 source, 1 result; `HOTENT`: 2).
#[allow(static_mut_refs)]
#[inline(always)]
pub(crate) fn fixed(i: usize) -> *mut [i16; 1536] {
    // SAFETY: in bounds; one search thread.
    unsafe { FIXED.0.as_mut_ptr().add(1536 * i) as *mut [i16; 1536] }
}

#[allow(static_mut_refs)]
pub(crate) fn command(cmd: &str) {
    let w: Vec<&str> = cmd.split_whitespace().collect();
    // SAFETY: no search is running.
    unsafe {
        match w[1] {
            "mode" => {
                let m: u32 = w[2].parse().unwrap();
                if m & REC != 0 {
                    TRACE.clear();
                    TRACE.reserve(4 << 20);
                }
                AT = 0;
                MODE.store(m | RESET, Relaxed);
            }
            "counts" => {
                println!("counts {}", C.map(|x| x.to_string()).join(" "));
                C = [0; NC];
                println!("policies {}", S.map(|x| x.to_string()).join(" "));
                S = [0; NP * 2];
            }
            _ => {}
        }
    }
    println!("diag ok");
    crate::uci::flush_stdout();
}

/// Rows and stores of refreshes under other rules for what an entry keeps
/// (bitboards only). `new` the position, `parent` the one before the move.
type Bb = [[u64; 6]; 2];
pub(crate) const NP: usize = 12;
static mut WAYS: [[[Bb; 4]; 256]; NP] = [[[[[0; 6]; 2]; 4]; 256]; NP];
static mut NEXT: [[u8; 256]; NP] = [[0; 256]; NP];
fn dist(a: &Bb, b: &Bb) -> usize {
    a.iter().flatten().zip(b.iter().flatten()).map(|(x, y)| (x ^ y).count_ones() as usize).sum()
}
/// Counters 56..56 + NP: rows; `S`: stores.
pub(crate) static mut S: [u64; NP * 2] = [0; NP * 2];
#[allow(static_mut_refs)]
pub(crate) fn refresh_policies(slot: usize, new: &Bb, parent: &Bb, n: usize) {
    // SAFETY: one search thread.
    unsafe {
        for p in 0..NP {
            let w = &mut WAYS[p][slot];
            // (ways, keep limit, store the parent)
            let (ways, keep, par) = [
                (1, 0, false),
                (1, 4, false),
                (1, 6, false),
                (1, 0, true),
                (1, 4, true),
                (2, 0, false),
                (2, 4, false),
                (4, 4, false),
                (2, 3, true),
                (2, 4, true),
                (4, 4, true),
                (4, 0, false),
            ][p];
            let (d, i) = (0..ways).map(|i| (dist(&w[i], new), i)).min().unwrap();
            if d <= keep {
                S[p] += d as u64;
                continue;
            }
            // Two ways and more: the nearest gives the start; the victim is the
            // nearest if close, else the oldest.
            let victim = if ways > 1 && d > 8 {
                NEXT[p][slot] = (NEXT[p][slot] + 1) % ways as u8;
                NEXT[p][slot] as usize
            } else {
                i
            };
            if par {
                let (dp, _) = (0..ways).map(|i| (dist(&w[i], parent), i)).min().unwrap();
                S[p] += (dp + n) as u64;
                w[victim] = *parent;
                S[NP + p] += (dp != 0) as u64;
            } else {
                S[p] += d as u64;
                w[victim] = *new;
                S[NP + p] += 1;
            }
        }
    }
}

/// Evaluations asked for by the reduction rule ahead of the child (counter 60:
/// calls, 61: computed), and how many of them the child then reads (62).
static mut SITE: bool = false;
static mut EARLY: Option<std::collections::HashSet<u64>> = None;
pub(crate) fn site(f: impl FnOnce() -> i32) -> i32 {
    if !on(COUNT) {
        return f();
    }
    cnt(75, 1);
    // SAFETY: one search thread.
    unsafe { SITE = true };
    let e = f();
    unsafe { SITE = false };
    e
}
#[allow(static_mut_refs)]
#[inline(always)]
pub(crate) fn hit(key: u64) {
    if on(COUNT) {
        // SAFETY: one search thread.
        if unsafe { EARLY.get_or_insert_default().remove(&key) } {
            cnt(77, 1);
        }
    }
}
