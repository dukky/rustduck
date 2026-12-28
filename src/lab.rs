//! Laboratory switches for the thread-teamwork study of 28 Dec 2026. Not for merging.
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// Smallest depth of a node whose moves are announced and checked (0 = off).
pub(crate) static DEFER: AtomicI32 = AtomicI32::new(0);
/// 1 = put a busy move off to the end; 2 = search a busy move one ply shallower;
/// +4 = also put off a busy first move where all moves are expected to fail;
/// +8 = also at expected cut nodes; +16 = the depth does not have to match.
pub(crate) static MODE: AtomicI32 = AtomicI32::new(1);
/// Control: call this many moves in 1024 busy at random instead of asking the table.
pub(crate) static RAND: AtomicI32 = AtomicI32::new(0);
/// 0 = helpers spread over two depths (today); 1 = all at the main thread's depth.
pub(crate) static SKIP: AtomicI32 = AtomicI32::new(0);
/// 1 = helpers rotate the root moves after the first; 2 = even helpers first
/// refute the other root moves against the main thread's score.
pub(crate) static ROOT: AtomicI32 = AtomicI32::new(0);
/// 1 = play the move of the deepest finished iteration of any thread.
pub(crate) static VOTE: AtomicI32 = AtomicI32::new(0);
/// Smallest depth at which a node looks between its moves whether another
/// thread has meanwhile finished it (0 = off).
pub(crate) static STOP: AtomicI32 = AtomicI32::new(0);
pub(crate) static ASKED: AtomicU64 = AtomicU64::new(0);
pub(crate) static HIT: AtomicU64 = AtomicU64::new(0);

pub(crate) fn get(a: &AtomicI32) -> i32 { a.load(Relaxed) }
pub(crate) fn set(n: &str, v: i32) -> bool {
    let a = match n {
        "teamdefer" => &DEFER, "teammode" => &MODE, "teamrand" => &RAND, "teamskip" => &SKIP,
        "teamroot" => &ROOT, "teamvote" => &VOTE, "teamstop" => &STOP, _ => return false,
    };
    a.store(v, Relaxed);
    true
}

const N: usize = 1 << 15;
static BUSY: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
/// Name of the search of position `child` from a parent at `depth`.
pub(crate) fn sig(child: u64, depth: i32, mode: i32) -> u64 {
    if mode & 16 != 0 { child | 1 } else { (child ^ (depth as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1 }
}
pub(crate) fn busy(sig: u64, nodes: u64) -> bool {
    let r = get(&RAND) as u64;
    if r > 0 {
        return (sig ^ nodes).wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 54 < r;
    }
    BUSY[(sig >> 20) as usize & (N - 1)].load(Relaxed) == sig
}
/// Announces the search; false when the slot belongs to another one.
pub(crate) fn mark(sig: u64) -> bool {
    let s = &BUSY[(sig >> 20) as usize & (N - 1)];
    s.load(Relaxed) == 0 && { s.store(sig, Relaxed); true }
}
pub(crate) fn unmark(sig: u64) {
    let s = &BUSY[(sig >> 20) as usize & (N - 1)];
    if s.load(Relaxed) == sig { s.store(0, Relaxed) }
}
pub(crate) fn wipe() { BUSY.iter().for_each(|s| s.store(0, Relaxed)) }

// ---- Tree log (only in a build with TEAMLOG set) ----
pub(crate) const LOG: bool = option_env!("TEAMLOG").is_some();
#[derive(Clone, Copy)]
pub(crate) struct Visit { pub key: u64, pub depth: i32, pub alpha: i32, pub beta: i32, pub start: u64, pub end: u64, pub nodes: u64, pub score: i32 }
pub(crate) static TREES: Mutex<Vec<Vec<Visit>>> = Mutex::new(Vec::new());
static LAST: Mutex<Vec<(u64, i32)>> = Mutex::new(Vec::new());
pub(crate) fn now() -> u64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

/// One line per depth class of the search that just ended.
pub(crate) fn report(total: u64) {
    let trees = std::mem::take(&mut *TREES.lock().unwrap());
    let mut by: HashMap<u64, Vec<(usize, Visit)>> = HashMap::new();
    for (t, v) in trees.iter().enumerate() {
        for x in v { by.entry(x.key).or_default().push((t, *x)); }
    }
    // class: 0 alone, 1 same search running now elsewhere, 2 finished elsewhere before
    // the start, 3 same position and depth, other window, running now
    let class = |t: usize, v: &Visit| {
        let mut c = 0;
        for (u, o) in &by[&v.key] {
            if *u == t { continue; }
            let same = o.depth == v.depth && o.alpha == v.alpha && o.beta == v.beta;
            let now = o.start <= v.start && o.end > v.start;
            if same && now { return 1; }
            if same && o.end <= v.start { c = 2; }
            else if o.depth == v.depth && now && c == 0 { c = 3; }
        }
        c
    };
    let mut rows = [[0u64; 6]; 24]; // depth: visits, nodes, nodes by class 1, 2, 3, visits class 1
    let mut covered = [0u64; 4];
    let (mut stale, mut stale_by) = (0u64, [0u64; 3]);
    for (t, v) in trees.iter().enumerate() {
        let mut v = v.clone();
        v.sort_by_key(|x| (x.start, std::cmp::Reverse(x.end)));
        let (mut upto, mut stale_upto) = (0, 0);
        for x in &v {
            // Nodes spent here after another thread's finished result (at least
            // as deep) would already have ended this search.
            let done = by[&x.key].iter()
                .filter(|(u, o)| *u != t && o.depth >= x.depth && o.end > x.start && o.end < x.end
                    && x.beta - x.alpha == 1
                    && ((o.score >= o.beta || o.score > o.alpha) && o.score >= x.beta
                        || (o.score <= o.alpha || o.score < o.beta) && o.score <= x.alpha))
                .map(|(_, o)| o.end).min();
            if let Some(e) = done.filter(|_| x.start >= stale_upto) {
                let n = (x.nodes as f64 * (x.end - e) as f64 / (x.end - x.start) as f64) as u64;
                stale += n;
                stale_by[if x.depth <= 3 { 0 } else if x.depth <= 7 { 1 } else { 2 }] += n;
                stale_upto = x.end;
            }
            let c = class(t, x);
            let r = &mut rows[x.depth.clamp(0, 23) as usize];
            r[0] += 1; r[1] += x.nodes;
            if c > 0 { r[1 + c] += x.nodes; }
            if c == 1 { r[5] += 1; }
            if (c == 1 || c == 2) && x.start >= upto { covered[c] += x.nodes; upto = x.end; }
        }
    }
    for (d, r) in rows.iter().enumerate() {
        if r[0] > 0 { println!("info string teamrow {d} {} {} {} {} {} {}", r[0], r[1], r[2], r[3], r[4], r[5]); }
    }
    // Trees: distinct (position, depth) and distinct positions against visits,
    // how many threads saw each position, and the share also in the last search.
    let visits: usize = trees.iter().map(Vec::len).sum();
    let mut set: Vec<(u64, i32)> = by.iter().map(|(k, v)| (*k, v.iter().map(|x| x.1.depth).max().unwrap())).collect();
    let mut pairs: Vec<(u64, i32)> = trees.iter().flatten().map(|x| (x.key, x.depth)).collect();
    pairs.sort_unstable(); pairs.dedup();
    let mut seen = 0usize;
    for v in by.values() { let mut t: Vec<usize> = v.iter().map(|x| x.0).collect(); t.sort_unstable(); t.dedup(); seen += t.len(); }
    set.sort_unstable();
    let last = std::mem::replace(&mut *LAST.lock().unwrap(), set.clone());
    let old: HashMap<u64, i32> = last.into_iter().collect();
    let both = |lo: i32, hi: i32| {
        let s: Vec<_> = set.iter().filter(|x| x.1 >= lo && x.1 <= hi).collect();
        (s.len(), s.iter().filter(|x| old.get(&x.0).is_some_and(|d| *d >= x.1)).count(), old.values().filter(|d| **d >= lo && **d <= hi).count())
    };
    let (a, b, c) = (both(1, 3), both(4, 7), both(8, 99));
    println!("info string teamsum total {total} visits {visits} positions {} pairs {} threadpositions {seen} now {} before {} stale {} {} {} {} low {} {} {} mid {} {} {} high {} {} {}",
        by.len(), pairs.len(), covered[1], covered[2], stale, stale_by[0], stale_by[1], stale_by[2], a.0, a.1, a.2, b.0, b.1, b.2, c.0, c.1, c.2);
}
