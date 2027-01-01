//! Research only (bet-bitboards-1231): learned bit circuits read by the search. The gates are interpreted here, slowly; play tests are at equal nodes.
use super::*;
use crate::bitlits as bl;
use std::sync::Mutex;

pub(crate) struct Gate { w: f32, tab: u8, view: u8, region: u8, i: [(u8, u8, u8); 3] }
/// `base`: weights of today's sum (history, continuation, positive, killer, counter, killer, escape), `con` the constant.
pub(crate) struct Circuit { pub(crate) base: Vec<f32>, pub(crate) con: f32, gates: Vec<Gate> }
static LOADED: Mutex<Vec<(String, &'static Circuit)>> = Mutex::new(Vec::new());

pub(crate) fn load(path: &str) -> Option<&'static Circuit> {
    if path.is_empty() || path == "<empty>" || path == "none" { return None }
    let mut l = LOADED.lock().unwrap();
    if let Some(c) = l.iter().find(|c| c.0 == path) { return Some(c.1) }
    let mut c = Circuit { base: vec![], con: 0.0, gates: vec![] };
    for t in std::fs::read_to_string(path).expect("circuit file").lines() {
        let v: Vec<&str> = t.split_whitespace().collect();
        let n = |i: usize| v[i].parse::<u8>().unwrap();
        match v[0] {
            "B" => c.base = v[1..].iter().map(|x| x.parse().unwrap()).collect(),
            "C" => c.con = v[1].parse().unwrap(),
            "G" => c.gates.push(Gate { w: v[1].parse().unwrap(), tab: n(2), view: n(3), region: n(4), i: [(n(5), n(6), n(7)), (n(8), n(9), n(10)), (n(11), n(12), n(13))] }),
            _ => panic!("circuit line"),
        }
    }
    let c: &'static Circuit = Box::leak(Box::new(c));
    l.push((path.into(), c));
    Some(c)
}

pub(crate) fn turned(board: &Board, last: Option<Move>) -> bl::Pos {
    let us = color_index(board.side_to_move);
    let t = |s: [u64; 6]| if us == 1 { s.map(|m| m.swap_bytes()) } else { s };
    let f = if us == 1 { 56 } else { 0 };
    bl::Pos { b: [t(board.bb.pieces[us]), t(board.bb.pieces[1 - us])], last: last.map(|m| (m.from() as u32 ^ f, m.to() as u32 ^ f)) }
}

/// Log odds of a set of moves at one node.
pub(crate) struct Moves<'a> { c: &'a Circuit, m: Vec<[u64; 3]>, flip: u8 }
impl<'a> Moves<'a> {
    pub(crate) fn new(c: &'a Circuit, board: &Board, last: Option<Move>) -> Self {
        let l = turned(board, last).literals();
        let m = c.gates.iter().map(|g| g.i.map(|(lit, _, place)| if place == 2 { 0 } else { l[lit as usize] })).collect();
        Self { c, m, flip: if board.side_to_move == Color::Black { 56 } else { 0 } }
    }
    pub(crate) fn score(&self, kind: usize, mv: Move) -> f32 {
        let (f, t) = (mv.from() ^ self.flip, mv.to() ^ self.flip);
        let mut s = 0.0;
        for (g, m) in self.c.gates.iter().zip(&self.m) {
            let b = |j: usize| match g.i[j].2 { 0 => (m[j] >> t & 1) as u8, 1 => (m[j] >> f & 1) as u8, _ => (g.i[j].0 as usize == kind) as u8 };
            if g.tab >> (b(0) | b(1) << 1 | b(2) << 2) & 1 == 1 { s += g.w }
        }
        s
    }
}

/// Log odds (beyond `base`) of a position: gates count squares.
pub(crate) fn position(c: &Circuit, board: &Board, last: Option<Move>) -> f32 {
    let p = turned(board, last);
    let v = [p.literals(), p.turned().literals()];
    let kz = bl::NAMES.iter().position(|n| *n == "Kzone").unwrap();
    let mut s = c.con;
    for g in &c.gates {
        let l = &v[g.view as usize];
        let m = g.i.map(|(lit, step, _)| bl::step(step, l[lit as usize]));
        let mut o = 0u64;
        for t in 0..8 { if g.tab >> t & 1 == 1 { o |= (0..3).fold(!0u64, |a, j| a & if t >> j & 1 == 1 { m[j] } else { !m[j] }) } }
        let r = match g.region { 0 => !0, 1 => l[kz], _ => !0 << 32 };
        s += g.w * (o & r).count_ones() as f32;
    }
    s
}

use std::cell::Cell;
macro_rules! opts { ($($n:ident $u:literal $d:expr;)*) => {
    thread_local! { $(pub(super) static $n: Cell<i32> = const { Cell::new($d) };)* }
    /// `setoption` for the numbers and files below; every option's name starts with `Bit`.
    pub(crate) fn set(n: &str, v: &str) -> bool {
        match n { "bitord" => ORDER.set(load(v.trim())), "bitval" => VALUE.set(load(v.trim())), "bitturn" => TURN.set(load(v.trim())), "bitcap" => CAP.set(load(v.trim())), $($u => $n.with(|c| c.set(v.trim().parse().unwrap())),)* _ => return false }
        true
    }
    pub(crate) fn list() -> String { let mut s = String::new(); for f in ["bitord", "bitval", "bitturn", "bitcap"] { s += &format!("option name {f} type string default none\n") } $(s += &format!("option name {} type spin default {} min -100000 max 100000\n", $u, $d);)* s }
} }
opts! {
    // Order: share in percent; 1 = only expected cut nodes, 2 = only the others; least depth.
    MUL "bitmul" 100; CUT "bitcut" 0; MIND "bitmindepth" 0;
    // 1 = order by the circuit written out in bitgen.rs, 2 = work it out and throw it away.
    FAST "bitfast" 0;
    // Reductions: 1/1024 ply for one unit of log odds above the node's mean.
    LMR "bitlmr" 0;
    // Value: share of the predicted error added at stand pat and at reverse futility, percent.
    QS "bitqs" 0; RFP "bitrfp" 0;
    // 1 = only where nothing sound can be captured.
    CALM "bitcalm" 0;
    // Verdicts: score (x100) from which a node is searched a ply deeper, and below which a ply less.
    HI "bithi" 100000; LO "bitlo" -100000;
    // Captures in quiescence: skipped below this log odds (x100).
    SKIP "bitskip" -100000;
}
type C = Option<&'static Circuit>;
thread_local! { static ORDER: Cell<C> = const { Cell::new(None) }; static VALUE: Cell<C> = const { Cell::new(None) }; static TURN: Cell<C> = const { Cell::new(None) }; static CAP: Cell<C> = const { Cell::new(None) }; }
/// Predicted error of the static value in centipawns (the circuit speaks in tenths of expected score).
pub(super) fn value(board: &mut Board, last: Option<Move>, se: i32, share: i32) -> i32 {
    let (Some(c), true) = (VALUE.get(), share != 0) else { return 0 };
    if CALM.get() != 0 && bitlog::noisy(board) { return 0 }
    let p = 1.0 / (1.0 + (-se as f32 / 180.0).exp());
    let d = position(c, board, last) / 10.0 / (p * (1.0 - p)).max(0.05) * 180.0;
    (d.clamp(-200.0, 200.0) * share as f32 / 100.0) as i32
}
/// One ply more, less or none for a null-window node of depth 2 to 7.
pub(super) fn turn(board: &Board, last: Option<Move>, depth: i32, se: i32, alpha: i32) -> i32 {
    let Some(c) = TURN.get() else { return 0 };
    if !(2..=7).contains(&depth) { return 0 }
    let f = |x: i32| (x as f32 / 100.0).clamp(-6.0, 6.0);
    let s = ((position(c, board, last) + c.base[0] * f(se - alpha) + c.base[1] * f((se - alpha).abs()) + c.base[2] * depth as f32) * 100.0) as i32;
    (s >= HI.get()) as i32 - (s < LO.get()) as i32
}
pub(super) fn cap() -> C { CAP.get() }
/// Log odds that a capture in quiescence passes alpha.
pub(super) fn capture(c: &Circuit, node: &Moves, board: &Board, engine: &EngineState, mv: Move, se: i32, alpha: i32) -> i32 {
    let f = |x: i32| (x as f32 / 100.0).clamp(-6.0, 6.0);
    let v = see(board, mv);
    let s = c.con + c.base[0] * f(se + v - alpha) + c.base[1] * f(se - alpha) + c.base[2] * capture_history_score(engine, board.side_to_move, board, mv) as f32 / 16384.0 + c.base[3] * (se + v > alpha) as i32 as f32 + node.score(mover_kind(board, mv), mv);
    (s * 100.0) as i32
}
/// A node's log odds for reductions: the circuit and its mean over the legal quiets.
pub(super) fn lmr(board: &Board, last: Option<Move>, quiets: &[Move]) -> Option<(Moves<'static>, f32)> {
    let c = ORDER.get()?;
    if LMR.get() == 0 || quiets.is_empty() { return None }
    let m = Moves::new(c, board, last);
    let s: f32 = quiets.iter().map(|&q| m.score(mover_kind(board, q), q)).sum();
    Some((m, s / quiets.len() as f32))
}
pub(super) fn order() -> Option<&'static Circuit> { ORDER.get() }

impl MovePicker {
    /// `score_quiets` with the circuit's log odds added; one list, in history units.
    pub(super) fn score_quiets_circuit(&mut self, board: &Board, engine: &EngineState, c: &Circuit) {
        let unit = 13_000.0;
        let node = Moves::new(c, board, self.prev_move);
        let side = board.side_to_move;
        let escape = engine.search_params.threat_escape_bonus;
        let b = &mut **self.bufs;
        let mut n = 0;
        for mv in b.unscored_quiets.drain(..) {
            let (h, ch) = (history_score(&engine.history, side, self.threats, mv), continuation_history_score(engine, board, self.prev_move, mv));
            let m = Some(mv);
            let mut s = c.base[0] * h as f32 / 16384.0 + c.base[1] * ch as f32 / 16384.0 + if h > 0 || ch > 0 { c.base[2] } else { 0.0 };
            s += if m == self.killers[0] { c.base[5] } else if m == self.counter_move { c.base[4] } else if m == self.killers[1] { c.base[3] } else { 0.0 };
            if threat_escape_bonus(board, &self.maps, self.threatened, mv, escape) != 0 { s += c.base[6] }
            s += node.score(mover_kind(board, mv), mv) * MUL.get() as f32 / 100.0;
            b.priority_quiets.put(n, mv, (s * unit) as i32);
            n += 1;
        }
        b.priority_quiets.set_len(n);
        b.quiets.set_len(0);
    }
}
