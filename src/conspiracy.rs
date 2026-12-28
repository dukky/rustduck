//! Experiment conspiracy-1228: how many leaves, or how likely a set of leaves, must change
//! for the root's decision to change. Offline tools (`cn...`); play is not changed.
use crate::bestfirst::{load, moves_of, new_leaf, up, win, Rng};
use crate::movegen::move_to_uci;
use crate::search::{bf_deepen, bf_search};
use crate::tt::{board_hash, child_hash};
use crate::{Board, EngineState, Move, MATE_SCORE};
use std::cell::UnsafeCell;
use std::io::Write;

const LAM: [f64; 4] = [0.0, 0.1, 0.3, 1.0];
const D0: [i32; 3] = [0, 4, 8];
const V: usize = 12; // D0 x LAM
const FAR: f64 = 1e6;
const DELTA: f64 = 20.0;

#[derive(Clone, Copy)]
pub(crate) struct R {
    // probabilities that the value rises above / falls below what matters, and leaf counts for it
    up: [f64; V],
    dn: [f64; V],
    nup: [f64; 3],
    ndn: [f64; 3],
    kind: u8, // 1 fail high, 2 fail low, 3 exact
}
const ZERO: R = R { up: [0.0; V], dn: [0.0; V], nup: [FAR; 3], ndn: [FAR; 3], kind: 0 };

struct Kid {
    key: u64,
    null: bool,
    score: i32, // for the parent
    r: R,
}
struct Frame {
    key: u64,
    kids: Vec<Kid>,
}
struct State {
    on: bool,
    frames: Vec<Frame>,
    side: Vec<(u64, R)>,
    coef: Vec<f64>,
}
struct Cell(UnsafeCell<State>);
unsafe impl Sync for Cell {}
static ST: Cell = Cell(UnsafeCell::new(State { on: false, frames: Vec::new(), side: Vec::new(), coef: Vec::new() }));
/// The tools run one search thread only.
#[allow(clippy::mut_from_ref)]
fn st() -> &'static mut State {
    unsafe { &mut *ST.0.get() }
}

#[inline(always)]
pub(crate) fn on() -> bool {
    st().on
}
pub(crate) fn fullness_of(b: &Board) -> f64 {
    crate::search::fullness(b) as f64 / 22.0
}
/// Mean absolute error of a value found at depth `d` (Laplace scale). Coefficients:
/// fullness, |score|, change since the last depth, then one level per depth 0..=20.
pub(crate) fn scale(d: i32, full: f64, s: i32, delta: f64) -> f64 {
    let c = &st().coef;
    (c[3 + d.clamp(0, 20) as usize] + c[0] * full + c[1] * (s.abs().min(900) as f64 / 300.0) + c[2] * (1.0 + delta).ln()).exp()
}
pub(crate) fn load_coef(f: &str) {
    st().coef = std::fs::read_to_string(f).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    assert_eq!(st().coef.len(), 24);
}
pub(crate) fn enter(key: u64) {
    st().frames.push(Frame { key, kids: Vec::new() });
}
pub(crate) fn root_enter(key: u64) {
    if on() {
        st().frames.clear();
        enter(key);
    }
}

fn tail(margin: f64, sc: f64) -> f64 {
    if margin >= 0.0 { 0.5 * (-margin / sc).exp() } else { 1.0 - 0.5 * (margin / sc).exp() }
}

fn hz(p: f64) -> f64 {
    -(1.0 - p.min(1.0 - 1e-15)).ln()
}

/// Any of several leaves is enough. In hazards, so `lam` 1 = independent, 0 = all errors shared.
fn any(ps: impl Iterator<Item = f64>, lam: f64) -> f64 {
    let (mut sum, mut max) = (0.0f64, 0.0f64);
    for p in ps {
        let h = -(1.0 - p.min(1.0 - 1e-15)).ln();
        sum += h;
        max = max.max(h);
    }
    1.0 - (-(max + lam * (sum - max))).exp()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn leave(key: u64, null: bool, depth: i32, alpha: i32, beta: i32, s: i32, se: Option<i32>, tt: Option<i32>, full: f64) {
    let t = st();
    let me = t.frames.pop().unwrap();
    let Some(parent) = t.frames.last_mut() else { return };
    if parent.key == key {
        return; // singular verification of the parent itself
    }
    let kind = if s >= beta { 1 } else if s <= alpha { 2 } else { 3 };
    let (m_dn, m_up) = match kind {
        1 => ((s - beta) as f64, 1e9),
        2 => (1e9, (alpha - s) as f64),
        _ => (DELTA, DELTA),
    };
    let slot = (key >> 20) as usize & (t.side.len() - 1);
    let mut r = ZERO;
    r.kind = kind;
    let cut = me.kids.iter().rposition(|k| k.score >= beta);
    let inner = match kind {
        1 => cut.is_some(),
        _ => me.kids.iter().any(|k| !k.null),
    };
    let settled = s.abs() > 20_000 || (s == 0 && !inner);
    if !settled {
        let stored = &t.side[slot];
        let known = !inner && stored.0 == key && (stored.1.kind == kind || stored.1.kind == 3);
        let d = if inner { depth.max(0) } else { tt.unwrap_or(0).max(depth.min(20)).max(0) };
        for (g, d0) in D0.iter().enumerate() {
            let leaf = d <= *d0 || (!inner && !known);
            if leaf {
                let sc = scale(d, full, s, 0.0);
                for v in g * 4..g * 4 + 4 {
                    r.dn[v] = if m_dn < 1e8 { tail(m_dn, sc) } else { 0.0 };
                    r.up[v] = if m_up < 1e8 { tail(m_up, sc) } else { 0.0 };
                }
                r.ndn[g] = if m_dn < 1e8 { 1.0 } else { FAR };
                r.nup[g] = if m_up < 1e8 { 1.0 } else { FAR };
            } else if !inner {
                for v in g * 4..g * 4 + 4 {
                    r.dn[v] = stored.1.dn[v];
                    r.up[v] = stored.1.up[v];
                }
                r.ndn[g] = stored.1.ndn[g];
                r.nup[g] = stored.1.nup[g];
            } else {
                if kind != 2 {
                    // The value falls when the best move's child rises and no other move holds.
                    let b = if kind == 1 { cut.unwrap() } else {
                        (0..me.kids.len()).filter(|&i| !me.kids[i].null).max_by_key(|&i| me.kids[i].score).unwrap()
                    };
                    let b = &me.kids[b];
                    let (hold, extra) = match se {
                        Some(e) if kind == 1 => (tail((e - beta) as f64, scale(0, full, e, 0.0)), (e >= beta) as i32 as f64),
                        _ => (1.0, 0.0),
                    };
                    for v in g * 4..g * 4 + 4 {
                        r.dn[v] = b.r.up[v] * hold;
                    }
                    r.ndn[g] = (b.r.nup[g] + extra).min(FAR);
                }
                if kind != 1 {
                    for (l, lam) in LAM.iter().enumerate() {
                        r.up[g * 4 + l] = any(me.kids.iter().filter(|k| !k.null).map(|k| k.r.dn[g * 4 + l]), *lam);
                    }
                    r.nup[g] = me.kids.iter().filter(|k| !k.null).fold(FAR, |a, k| a.min(k.r.ndn[g]));
                }
            }
        }
        if inner || !known {
            t.side[slot] = (key, r);
        }
    }
    let k = Kid { key, null, score: -s, r };
    match parent.kids.iter().position(|x| x.key == key) {
        Some(i) => {
            parent.kids.remove(i);
            parent.kids.push(k);
        }
        None => parent.kids.push(k),
    }
}

/// Signals at the root after a finished iteration: counts, then probabilities (best falls, a sibling rises).
fn root_signals(best: u64) -> String {
    let f = &st().frames[0];
    let Some(b) = f.kids.iter().find(|k| k.key == best) else { return "x".into() };
    let sib = || f.kids.iter().filter(|k| k.key != best);
    let top = sib().map(|k| k.score).max().unwrap_or(-30_000);
    let mut o = format!("{}", b.score - top);
    for g in 0..3 {
        o += &format!(" {} {}", b.r.nup[g], sib().fold(FAR, |a, k| a.min(k.r.ndn[g])));
    }
    for g in 0..3 {
        for (l, lam) in LAM.iter().enumerate() {
            o += &format!(" {:.4e} {:.4e}", hz(b.r.up[g * 4 + l]), hz(any(sib().map(|k| k.r.dn[g * 4 + l]), *lam)));
        }
    }
    o
}

pub(crate) fn handle(cmd: &str, b: &mut Board, e: &mut EngineState) {
    let t: Vec<&str> = cmd.split_whitespace().collect();
    let n = |i: usize| t[i].parse::<usize>().unwrap();
    match t[0] {
        "cnerr" => errors(t[1], n(2), n(3), t[4], b, e),
        "cnfore" => forecast(&t, b, e),
        _ => println!("unknown"),
    }
}

/// Positions a few plies (half of them random moves) from the roots: value at each depth and the deep value.
fn errors(file: &str, part: usize, parts: usize, out: &str, b: &mut Board, e: &mut EngineState) {
    let text = std::fs::read_to_string(file).unwrap();
    let mut f = std::fs::File::create(out).unwrap();
    for (i, line) in text.lines().enumerate().filter(|x| x.0 % parts == part) {
        load(line, b, e);
        let mut r = Rng(i as u64 + 5);
        for _ in 0..r.below(9) {
            let mv = moves_of(b);
            if mv.is_empty() { break }
            let m = if r.below(2) == 0 { mv[r.below(mv.len())] } else {
                crate::bestfirst::curve(b, r.next(), 500, e).last().unwrap().2.unwrap_or(mv[0])
            };
            b.make_move(m);
        }
        if moves_of(b).is_empty() { continue }
        let se = if b.is_in_check(b.side_to_move) { 99_999 } else { let k = board_hash(b, &e.zobrist); e.eval_cache.eval(b, k) };
        let q = crate::search::qsearch_value(b, e);
        e.clear_histories();
        let c = crate::bestfirst::curve(b, r.next(), 300_000, e);
        let v: Vec<String> = c.iter().map(|x| x.1.to_string()).collect();
        writeln!(f, "{i} {:.3} {se} {q} {}", fullness_of(b), v.join(" ")).unwrap();
    }
}

/// cnfore <roots> <part> <parts> <out> <first> <count> <coef> <plain 0/1>
fn forecast(t: &[&str], b: &mut Board, e: &mut EngineState) {
    let (part, parts): (usize, usize) = (t[2].parse().unwrap(), t[3].parse().unwrap());
    let (first, count): (usize, usize) = (t[5].parse().unwrap(), t[6].parse().unwrap());
    load_coef(t[7]);
    let plain = t[8] == "1";
    st().side = vec![(0, ZERO); 1 << 18];
    let text = std::fs::read_to_string(t[1]).unwrap();
    let mut f = std::fs::File::create(t[4]).unwrap();
    for (i, line) in text.lines().enumerate().skip(first).take(count).filter(|x| x.0 % parts == part) {
        load(line, b, e);
        let mut r = Rng(i as u64 + 4242);
        e.clear_histories();
        let salt = r.next();
        let key = board_hash(b, &e.zobrist) ^ salt;
        let mut l = new_leaf(moves_of(b));
        let mut rep = vec![key];
        e.tt.new_search();
        let mut s = bf_search(1_000_000);
        let mut o = format!("R {i} {:.3} {}\n", fullness_of(b), l.moves.len());
        let mut asked: Vec<Move> = Vec::new();
        let mut at100 = None;
        while l.depth < 64 {
            st().on = !plain && s.nodes < 100_000;
            let ok = bf_deepen(b, key, &mut l, &mut s, e, &mut rep);
            let was_on = st().on;
            st().on = false;
            if !ok { break }
            let Some(m) = l.best else { break };
            if s.nodes <= 100_000 {
                at100 = Some(m);
            }
            if s.nodes >= 5_000 && !asked.contains(&m) && s.nodes <= 100_000 {
                asked.push(m);
            }
            let sig = if was_on && s.nodes <= 100_000 {
                let u = b.make_move(m);
                let ck = child_hash(key, b, m, u, &e.zobrist);
                b.undo_move(m, u);
                root_signals(ck)
            } else { "-".into() };
            o += &format!("I {} {} {} {} {sig}\n", s.nodes, l.score, move_to_uci(m), s.root_share(m));
        }
        let Some(m1) = at100 else { continue };
        if let Some(m) = l.best {
            if !asked.contains(&m) { asked.push(m); }
        }
        if !asked.contains(&m1) { asked.push(m1); }
        // The second move's own value, for the baseline's gap.
        let mut g = new_leaf(moves_of(b).into_iter().filter(|x| *x != m1).collect());
        g.restricted = true;
        let gk = board_hash(b, &e.zobrist) ^ r.next();
        let mut rep = vec![gk];
        let mut s2 = bf_search(30_000);
        while g.depth < 64 && bf_deepen(b, gk, &mut g, &mut s2, e, &mut rep) {}
        o += &format!("G {} {}\n", g.score, g.best.map(move_to_uci).unwrap_or_default());
        if asked.len() > 1 {
            for m in &asked {
                e.clear_histories();
                let u = b.make_move(*m);
                let c = crate::bestfirst::curve(b, r.next(), 1_000_000, e);
                b.undo_move(*m, u);
                let v = up(c.last().unwrap().1);
                o += &format!("J {} {v} {:.5}\n", move_to_uci(*m), win(v));
            }
        }
        write!(f, "{o}E\n").unwrap();
        let _ = MATE_SCORE;
    }
}
