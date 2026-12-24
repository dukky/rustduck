//! Diagnostic only (feature `skipcount`, unix, one thread; never for games):
//! what skipping single late quiets would save and lose. Every eligible quiet
//! of the running search is counted by its child's table entry and static eval
//! (nodes, evaluations, whether it beat alpha as played); for a set of skip
//! rules the outermost skipped moves are added up, so nothing counts twice; a
//! sample is searched to full depth in a forked copy of the process, which
//! leaves the running search untouched. Written to $SKIPCOUNT_OUT at `quit`.
use std::cell::RefCell;
use std::io::Write;

extern "C" {
    fn fork() -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn _exit(code: i32) -> !;
}

pub(crate) const RULES: usize = SHAPES.len();
/// (plies short at most, margin, margin per ply short, unreduced child depth at least).
pub(crate) const SHAPES: [(i32, i32, i32, i32); 36] = [
    (4, 25, 0, 3),
    (4, 50, 0, 3),
    (4, 75, 0, 3),
    (4, 0, 10, 3),
    (4, 20, 10, 3),
    (4, 0, 20, 3),
    (6, 25, 0, 3),
    (6, 50, 0, 3),
    (6, 75, 0, 3),
    (6, 0, 10, 3),
    (6, 20, 10, 3),
    (6, 0, 20, 3),
    (8, 25, 0, 3),
    (8, 50, 0, 3),
    (8, 75, 0, 3),
    (8, 0, 10, 3),
    (8, 20, 10, 3),
    (8, 0, 20, 3),
    (99, 25, 0, 3),
    (99, 50, 0, 3),
    (99, 75, 0, 3),
    (99, 0, 10, 3),
    (99, 20, 10, 3),
    (99, 0, 20, 3),
    (6, 50, 0, 1),
    (6, 50, 0, 2),
    (6, 50, 0, 5),
    (6, 50, 0, 7),
    (6, 50, 0, 9),
    (8, 0, 10, 2),
    (8, 0, 10, 5),
    (8, 0, 10, 7),
    (3, 50, 0, 3),
    (3, 25, 0, 3),
    (5, 50, 0, 3),
    (5, 0, 10, 3),
];
/// Lower edges of the "below alpha by" bins, in cp.
pub(crate) const EDGES: [i32; 9] = [0, 25, 50, 75, 100, 150, 200, 300, 450];

#[derive(Clone, Copy, Default)]
pub(crate) struct Cell {
    /// moves, nodes, evaluations, beat alpha as played, moves over in one node,
    /// sampled, of these beat alpha at full depth (both weighted by 1/rate).
    v: [f64; 7],
}

pub(crate) struct Counts {
    pub(crate) evals: u64,
    pub(crate) mute: bool,
    rng: u64,
    /// Forks per million eligible moves (0 = none).
    rate: u64,
    cells: std::collections::HashMap<[u8; 6], Cell>,
    /// By rule: moves, nodes, evaluations, beat alpha as played, one-node moves.
    pub(crate) rules: [[u64; 5]; RULES],
    /// Rules of which some skipped move is being searched.
    inside: u64,
    /// Skip thresholds of the eval rules by remaining depth, and random rates.
    evals_at: Vec<[i32; 16]>,
    random: Vec<u64>,
    nodes: u64,
    total_evals: u64,
}

thread_local! {
    pub(crate) static C: RefCell<Counts> = RefCell::new(Counts {
        evals: 0, mute: false, rng: 0x9E37_79B9_7F4A_7C15, rate: 0, cells: Default::default(), rules: [[0; 5]; RULES],
        inside: 0, evals_at: vec![], random: vec![], nodes: 0, total_evals: 0,
    });
}

/// One eligible quiet.
#[derive(Clone, Copy)]
pub(crate) struct Quiet {
    /// Depth the child is about to be searched at, and the move index.
    pub(crate) rd: i32,
    pub(crate) full: i32,
    pub(crate) idx: usize,
    pub(crate) cut_node: bool,
    /// Child entry: depth, score from the mover's side, bound from the mover's
    /// side (1 exact, 2 lower, 3 upper: the move is worth at most that).
    pub(crate) entry: Option<(i32, i32, u8)>,
    /// Child's static eval from the mover's side.
    pub(crate) eval: i32,
    pub(crate) alpha: i32,
}

fn below(margin: i32) -> u8 {
    EDGES.iter().filter(|&&e| margin >= e).count() as u8
}

/// 0 none, 1 above alpha, 2 at or below alpha but the wrong bound, 3 upper bound
/// or exact at or below alpha with depth enough, 4.. as 3 but 1, 2, ... plies short.
fn state(q: &Quiet) -> (u8, i32) {
    match q.entry {
        None => (0, 0),
        Some((_, s, _)) if s > q.alpha => (1, 0),
        Some((_, s, 2)) => (2, q.alpha - s),
        Some((d, s, _)) => (3 + (q.rd - d).clamp(0, 8) as u8, q.alpha - s),
    }
}

/// Which rules skip the move.
fn fires(c: &mut Counts, q: &Quiet) -> u64 {
    let (st, _) = state(q);
    let mut bits = 0u64;
    let mut n = 0;
    let mut rule = |on: bool| {
        bits |= u64::from(on) << n;
        n += 1;
    };
    // The entry is an upper bound below alpha; n plies short of the unreduced
    // depth; skipped if n is at most `far` and the margin at least a + b n.
    if let Some((d, sc, b)) = q.entry {
        let (n, m) = (q.full - d, q.alpha - sc);
        let ok = b != 2 && m >= 0 && d >= 1;
        for (far, a, b, from) in SHAPES {
            rule(ok && n <= far && m >= a + b * n.max(0) && q.full >= from);
        }
    } else {
        for _ in SHAPES {
            rule(false);
        }
    }
    let _ = st;
    let rd = q.rd.clamp(0, 15) as usize;
    for t in &c.evals_at {
        rule(q.alpha - q.eval >= t[rd]);
    }
    for i in 0..c.random.len() {
        c.rng ^= c.rng << 13;
        c.rng ^= c.rng >> 7;
        c.rng ^= c.rng << 17;
        let hit = (c.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 24) % 1_000_000 < c.random[i];
        bits |= u64::from(hit) << (SHAPES.len() + c.evals_at.len() + i);
    }
    bits
}

/// Before the move is searched: (rules entered, nodes, evaluations, fork it?).
pub(crate) fn enter(q: &Quiet, nodes: u64, evals: u64) -> (u64, u64, u64, bool) {
    C.with_borrow_mut(|c| {
        let new = fires(c, q) & !c.inside;
        c.inside |= new;
        c.rng ^= c.rng << 13;
        c.rng ^= c.rng >> 7;
        c.rng ^= c.rng << 17;
        let fork = !c.mute && (c.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 24) % 1_000_000 < fork_rate(c.rate, q);
        (new, nodes, evals, fork)
    })
}

fn fork_rate(rate: u64, q: &Quiet) -> u64 {
    // Entries that speak are rarer and are what this is about.
    let k = if q.entry.is_some() { 8 } else { 1 };
    (rate * k << (q.rd - 1).clamp(0, 5)).min(1_000_000)
}

pub(crate) fn leave(q: &Quiet, (new, nodes, evals, fork): (u64, u64, u64, bool), now: u64, high: bool, full: Option<bool>) {
    C.with_borrow_mut(|c| {
        c.inside &= !new;
        let (n, e) = (now - nodes, c.evals - evals);
        let add = [1, n, e, u64::from(high), u64::from(n <= 1)];
        for r in 0..RULES {
            if new >> r & 1 != 0 {
                for (a, b) in c.rules[r].iter_mut().zip(add) {
                    *a += b;
                }
            }
        }
        let (st, margin) = state(q);
        let key = [q.rd.clamp(0, 15) as u8, st, if st >= 2 { below(margin) } else { 0 }, below(q.alpha - q.eval), u8::from(q.idx >= 3), u8::from(q.cut_node)];
        let w = if fork { 1e6 / fork_rate(c.rate, q) as f64 } else { 0.0 };
        let cell = c.cells.entry(key).or_default();
        for (a, b) in cell.v.iter_mut().zip(add.map(|x| x as f64).into_iter().chain([w, w * f64::from(full == Some(true))])) {
            *a += b;
        }
    });
}

/// `skipcount <fork rate> [e:t0,t1,...] [r:ppm]`: eval rules by child depth, random rules.
pub(crate) fn configure(args: &str) {
    C.with_borrow_mut(|c| {
        for (i, a) in args.split_whitespace().enumerate() {
            if i == 0 {
                c.rate = a.parse().unwrap();
            } else if let Some(t) = a.strip_prefix("e:") {
                let mut v = [i32::MAX; 16];
                for (x, t) in v.iter_mut().zip(t.split(',')) {
                    *x = t.parse().unwrap();
                }
                c.evals_at.push(v);
            } else if let Some(r) = a.strip_prefix("r:") {
                c.random.push(r.parse().unwrap());
            }
        }
    });
}

pub(crate) fn searched(nodes: u64) {
    C.with_borrow_mut(|c| {
        c.nodes += nodes;
        c.inside = 0;
    });
}

pub(crate) fn dump() {
    C.with_borrow_mut(|c| {
        c.total_evals = c.evals;
        let Some(path) = std::env::var_os("SKIPCOUNT_OUT") else { return };
        let mut f = std::io::BufWriter::new(std::fs::OpenOptions::new().append(true).create(true).open(path).unwrap());
        writeln!(f, "T {} {}", c.nodes, c.total_evals).unwrap();
        for (i, r) in c.rules.iter().enumerate() {
            writeln!(f, "R {i} {} {} {} {} {}", r[0], r[1], r[2], r[3], r[4]).unwrap();
        }
        for (k, v) in &c.cells {
            let j = |x: Vec<String>| x.join(" ");
            writeln!(f, "C {} {}", j(k.iter().map(u8::to_string).collect()), j(v.v.iter().map(|x| format!("{x:.0}")).collect())).unwrap();
        }
    });
}

/// Run `f` in a forked copy of the process and wait for its answer.
pub(crate) fn in_child(f: impl FnOnce() -> bool) -> bool {
    // SAFETY: diagnostic; the engine runs one thread and the child only
    // searches and exits without unwinding.
    unsafe {
        let pid = fork();
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            C.with_borrow_mut(|c| c.mute = true);
            _exit(i32::from(f()));
        }
        let mut status = 0;
        assert_eq!(waitpid(pid, &mut status, 0), pid);
        assert_eq!(status & 0x7f, 0, "child died");
        (status >> 8) & 0xff == 1
    }
}
