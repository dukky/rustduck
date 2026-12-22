//! Shape study only (never merge): bench evals recorded by one build and
//! replayed by another, so nets of any shape search exactly the same tree
//! while paying their own inference cost.
//!
//! Environment: `TAPE` = file, `TAPE_MODE` = rec | replay | free | lazy,
//! `TAPE_DEPTH` = the bench depth it applies to (other depths run normally),
//! `TAPE_T` = lazy: skip the net when |value| > T (engine units, before
//! `NNUE_EVAL_DIV`).

use std::cell::UnsafeCell;
use std::sync::OnceLock;

const OFF: u8 = 0;
const REC: u8 = 1;
const REPLAY: u8 = 2;
const FREE: u8 = 3;
const LAZY: u8 = 4;
const STAT: u8 = 5;
const SEL: u8 = 6;

struct Tape {
    mode: u8,
    pos: usize,
    data: Vec<i16>,
    t: i32,
    skipped: usize,
    stats: Vec<[f64; 5]>,
}
struct Shared(UnsafeCell<Tape>);
// SAFETY: bench is single-threaded; the tape is only on inside a bench.
unsafe impl Sync for Shared {}
static TAPE: Shared = Shared(UnsafeCell::new(Tape { mode: OFF, pos: 0, data: Vec::new(), t: 0, skipped: 0, stats: Vec::new() }));

struct Cfg {
    path: String,
    mode: u8,
    depth: usize,
    t: i32,
}
fn cfg() -> Option<&'static Cfg> {
    static C: OnceLock<Option<Cfg>> = OnceLock::new();
    C.get_or_init(|| {
        let v = |k: &str| std::env::var(k).ok();
        Some(Cfg {
            path: v("TAPE")?,
            mode: match v("TAPE_MODE")?.as_str() {
                "rec" => REC,
                "replay" => REPLAY,
                "free" => FREE,
                "lazy" => LAZY,
                "stat" => STAT,
                "sel" => SEL,
                _ => panic!("TAPE_MODE"),
            },
            depth: v("TAPE_DEPTH")?.parse().unwrap(),
            t: v("TAPE_T").map_or(0, |s| s.parse().unwrap()),
        })
    })
    .as_ref()
}

pub(crate) fn start(depth: usize) {
    let Some(c) = cfg() else { return };
    if c.depth != depth {
        return;
    }
    // SAFETY: see `Shared`.
    let t = unsafe { &mut *TAPE.0.get() };
    if !matches!(c.mode, REC | STAT | SEL) && t.data.is_empty() {
        let b = std::fs::read(&c.path).expect("tape");
        t.data = b.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]])).collect();
    }
    (t.mode, t.pos, t.t, t.skipped) = (c.mode, 0, c.t, 0);
}

/// Positions from the file `TAPE_FENS` instead of the bench set.
pub(crate) fn fens(depth: usize) -> Option<Vec<String>> {
    let f = std::env::var("TAPE_FENS").ok().filter(|_| cfg().is_some_and(|c| c.depth == depth))?;
    Some(std::fs::read_to_string(f).unwrap().lines().map(str::to_string).collect())
}

pub(crate) fn stop() {
    // SAFETY: see `Shared`.
    let t = unsafe { &mut *TAPE.0.get() };
    if t.mode == REC || t.mode == SEL {
        let b: Vec<u8> = t.data.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(&cfg().unwrap().path, b).unwrap();
        t.data.clear();
    } else if t.mode == STAT {
        let s: String = t.stats.iter().map(|r| format!("{} {} {} {} {}\n", r[0], r[1], r[2], r[3], r[4])).collect();
        std::fs::write(&cfg().unwrap().path, s).unwrap();
    } else if t.mode != OFF {
        assert_eq!(t.pos, t.data.len(), "tape and search disagree");
        println!("info string tape evals {} skipped {}", t.pos, t.skipped);
    }
    if crate::nnue::head::NNZ_STAT {
        let g = |i: usize| crate::nnue::head::NNZ_SUM[i].load(std::sync::atomic::Ordering::Relaxed) as f64;
        println!("info string nnz chunks per eval {:.2} over {} evals", g(1) / g(0), g(0));
    }
    t.mode = OFF;
}

#[inline(always)]
pub(crate) fn evaluate(board: &crate::Board, st: &crate::nnue::NnueState) -> i32 {
    // SAFETY: see `Shared`.
    let t = unsafe { &mut *TAPE.0.get() };
    let net = || st.evaluate(board.side_to_move, board.bb.occ_all().count_ones());
    if t.mode < REPLAY {
        let v = net();
        if t.mode == REC {
            t.data.push(v as i16);
        }
        return v;
    }
    if t.mode == STAT {
        t.skipped += 1;
        if t.skipped % 13 == 0 {
            t.stats.resize(crate::nnue::H / 2, [0.0; 5]);
            st.pair_stats(board.side_to_move, board.bb.occ_all().count_ones(), &mut t.stats);
        }
        return net();
    }
    if t.mode == SEL {
        let v = net();
        let m = if board.side_to_move == crate::Color::White { board.eval_acc.eg } else { -board.eval_acc.eg };
        t.data.extend([v as i16, m as i16]);
        return v;
    }
    let v = t.data[t.pos] as i32;
    t.pos += 1;
    if t.mode == FREE || (t.mode == LAZY && v.abs() > t.t) {
        t.skipped += 1;
        return v;
    }
    std::hint::black_box(net());
    v
}
