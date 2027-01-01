//! Research only (limit-test-0101), never merged: an oracle tells the search, free of charge, which moves and nodes matter,
//! exactly or blurred to a chosen accuracy. Its nodes are searched by a second engine and never counted.
use super::*;
use crate::hugebox::HugeBox;
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

macro_rules! opts {
    ($($id:ident $uci:literal $def:literal;)*) => {
        $(static $id: AtomicI32 = AtomicI32::new($def);)*
        pub(crate) fn set(name: &str, v: i32) -> bool {
            $(if name == $uci.to_ascii_lowercase() { $id.store(v, Relaxed); return true; })*
            false
        }
        pub(crate) fn options() -> String {
            [$(format!("option name {} type spin default {} min -1000000 max 1000000\n", $uci, $def)),*].concat()
        }
    };
}
opts! {
    KINDS "LtKinds" 0;     // sum of the constants below
    DEEP "LtDeep" 2;       // plies the oracle looks deeper than the decision
    ACC "LtAcc" 9999;      // d' * 100 of the independent signal; 9000 and more = exact
    SLOPE "LtSlope" 50;    // plies * 100 of reduction per nat of evidence
    CAP "LtCap" 3;         // most plies added
    SKIP "LtSkip" 400;     // skip a move whose log odds are below -this / 100
    SKIPD "LtSkipDepth" 99;// only up to this depth
    SKIPQ "LtSkipQ" 400;
    SEED "LtSeed" 1;
    SHUF "LtShuffle" 0;    // control: labels of other nodes
    SRC "LtSrc" 0;         // 0 blurred truth, 1 quiescence after the move, 2 a search of LtSmall nodes after the move
    SMALL "LtSmall" 100;
    DUMP "LtDump" 0;       // log the decisions of one node in so many
    WASTE "LtWaste" 0;     // planted waste: this many percent of late moves (fixed by position) searched two plies deeper
}
pub(crate) const ORDER: i32 = 1;
pub(crate) const REDUCE: i32 = 2;
pub(crate) const PRUNE: i32 = 4;
pub(crate) const NULL: i32 = 8;
pub(crate) const SINGULAR: i32 = 16;
pub(crate) const QS: i32 = 32;
pub(crate) const RESEARCH: i32 = 64;
pub(crate) const ROOT: i32 = 128;
pub(crate) const FIRST: i32 = 256;
pub(crate) const RESCUE: i32 = 512;

#[inline(always)]
pub(crate) fn on(k: i32) -> bool {
    KINDS.load(Relaxed) & k != 0
}
fn dump_rate() -> u64 {
    DUMP.load(Relaxed) as u64
}

pub(crate) struct Lim {
    e: HugeBox<EngineState>,
    small: HugeBox<EngineState>,
    s: Search,
    ring: [Vec<bool>; 6],
    rng: u64,
    memo: HashMap<u64, i32>,
    prior: Vec<f32>,
    ord: [Vec<f32>; 2],
    real: [Vec<(f32, f32)>; 3],
    roots: u64,
    out: Option<std::io::BufWriter<std::fs::File>>,
    nodes_out: Option<std::io::BufWriter<std::fs::File>>,
    serial: u32,
    /// By ply: the row of the move being decided, the reply that beat the last move searched, the facts of the node.
    pend: Vec<Vec<i16>>,
    reply: Vec<[Option<Move>; 2]>,
    facts: Vec<Option<guide::NodeFacts>>,
    pub(crate) n: [u64; 8], // asked nodes, asked moves, skipped, rescued, null skipped, qs skipped, extra plies, oracle nodes
}

/// What is known of a node: made before the null move, used through the move loop.
pub(crate) struct Lab {
    high: bool,
    pv: bool,
    depth: i32,
    llr: f32,
    log: bool,
    id: std::cell::Cell<u32>,
}
impl Lab {
    pub(crate) fn log(&self) -> bool {
        self.log
    }
}
pub(crate) struct Item {
    pub(crate) mv: Move,
    pub(crate) stage: Stage,
    truth: Option<bool>,
}
impl Item {
    pub(crate) fn truth(&self) -> Option<bool> {
        self.truth
    }
}
#[derive(Clone, Copy, Default)]
pub(crate) struct Word {
    pub(crate) llr: f32,
    pub(crate) post: f32,
}

fn mix(k: u64) -> u64 {
    let x = (k ^ (k >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let x = (x ^ (x >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 32)
}
fn gauss(k: u64) -> f32 {
    let f = |x: u64| ((x >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
    let a = mix(k ^ (SEED.load(Relaxed) as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    ((-2.0 * f(a).ln()).sqrt() * (std::f64::consts::TAU * f(mix(a ^ 0x1234_5678_9ABC))).cos()) as f32
}

pub(crate) fn new_game(e: &mut EngineState) {
    if let Some(l) = e.lim.as_mut() {
        l.e.tt.clear();
        l.e.clear_thread_tables();
        l.small.tt.clear();
        l.small.clear_thread_tables();
        l.memo.clear();
    }
}

/// For one `go`: the second engine lives until `ucinewgame`.
pub(crate) fn start(e: &mut EngineState) {
    if KINDS.load(Relaxed) == 0 && dump_rate() == 0 {
        e.lim = None;
        return;
    }
    if e.lim.is_none() {
        let mk = |bytes: usize| {
            let mut h = HugeBox::new(e.helper_clone());
            h.tt = crate::tt::TransTable::new(bytes);
            h.clear_thread_tables();
            h.syzygy = None;
            h
        };
        let mut l = Box::new(Lim {
            e: mk(64),
            small: mk(1),
            s: Search::new(None),
            ring: Default::default(),
            rng: 99,
            memo: HashMap::new(),
            prior: vec![0.0; BUCKETS],
            ord: [(0..64).map(|i| 1.0 - 1.5 * (1.0 + i as f32).ln()).collect(), (0..64).map(|i| 0.5 - 1.0 * (1.0 + i as f32).ln()).collect()],
            real: Default::default(),
            roots: 0,
            out: None,
            nodes_out: None,
            serial: 0,
            pend: vec![Vec::new(); MAX_PLY + 1],
            reply: vec![[None; 2]; MAX_PLY + 1],
            facts: (0..=MAX_PLY).map(|_| None).collect(),
            n: [0; 8],
        });
        if let Ok(p) = crate::env_var("LTPRIOR") {
            for line in std::fs::read_to_string(p).expect("prior file").lines() {
                let t: Vec<&str> = line.split_whitespace().collect();
                let f = |i: usize| t[i].parse::<f32>().unwrap();
                match t[0] {
                    "P" => l.prior[t[1].parse::<usize>().unwrap()] = f(2),
                    "O" => l.ord[0][t[1].parse::<usize>().unwrap()] = f(2),
                    "Q" => l.ord[1][t[1].parse::<usize>().unwrap()] = f(2),
                    "S1" => l.real[1].push((f(1), f(2))),
                    "S2" => l.real[2].push((f(1), f(2))),
                    _ => {}
                }
            }
        }
        if dump_rate() != 0 {
            let p = crate::env_var("LTDUMP").expect("RUSTDUCK_LTDUMP");
            let f = |x: &str| Some(std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(format!("{p}{x}")).unwrap()));
            l.out = f(".m");
            l.nodes_out = f(".n");
        }
        e.lim = Some(l);
    }
    let l = e.lim.as_mut().unwrap();
    l.e.prepare_for_search();
    l.e.position_history.clone_from(&e.position_history);
    l.roots += 1;
}

pub(crate) fn finish(e: &mut EngineState) {
    if let Some(l) = e.lim.as_mut() {
        l.n[7] = l.s.nodes;
        println!("info string oracle nodes {} asked {} moves {} skipped {} rescued {} null {} qs {} plies {}", l.n[7], l.n[0], l.n[1], l.n[2], l.n[3], l.n[4], l.n[5], l.n[6]);
        for o in [&mut l.out, &mut l.nodes_out].into_iter().flatten() {
            o.flush().unwrap();
        }
    }
}

const BUCKETS: usize = 9 * 9 * 7 * 8 * 3;
/// Everything cheap that the engine knows of a move, as one cell of a table of log odds (fitted from logs of the plain engine).
pub(crate) fn bucket(depth: i32, idx: usize, class: usize, margin: Option<i32>, kind: usize) -> usize {
    let d = match depth { ..=0 => 0, 1..=5 => depth as usize, 6..=7 => 6, 8..=10 => 7, _ => 8 };
    let i = match idx { 0..=3 => idx, 4..=5 => 4, 6..=8 => 5, 9..=13 => 6, 14..=20 => 7, _ => 8 };
    let m = match margin { None => 7, Some(m) => [-300, -150, -60, 0, 60, 150].iter().filter(|&&x| m > x).count() };
    (((d * 9 + i) * 7 + class) * 8 + m) * 3 + kind
}

impl Lim {
    fn llr(&mut self, mut truth: bool, noise: u64, class: usize) -> f32 {
        if SHUF.load(Relaxed) != 0 {
            self.rng = mix(self.rng.wrapping_add(0x9E37_79B9));
            let r = &mut self.ring[class];
            if r.len() < 1024 {
                r.push(truth);
                truth = r[(self.rng % r.len() as u64) as usize];
            } else {
                truth = std::mem::replace(&mut r[(self.rng % 1024) as usize], truth);
            }
        }
        let d = ACC.load(Relaxed) as f32 / 100.0;
        let sign = if truth { 1.0 } else { -1.0 };
        if d >= 90.0 { sign * 20.0 } else { d * (sign * d / 2.0 + gauss(noise ^ class as u64)) }
    }

    fn sync(&mut self, search: &Search, ply: usize) {
        self.s.null_idx = search.null_idx;
        self.s.static_evals[..=ply].copy_from_slice(&search.static_evals[..=ply]);
        self.s.se_ext[ply] = search.se_ext[ply];
        self.s.stop = false;
    }

    /// Does the move, searched without any reduction (and LtDeep plies deeper), beat alpha?
    #[allow(clippy::too_many_arguments)]
    fn beats(&mut self, board: &mut Board, mv: Move, key: u64, rep: &mut Vec<u64>, depth: i32, alpha: i32, ply: usize, cut: bool) -> bool {
        self.n[1] += 1;
        let undo = board.make_move(mv);
        let ck = child_hash(key, board, mv, undo, &self.e.zobrist);
        rep.push(ck);
        self.s.se_ext[ply + 1] = self.s.se_ext[ply];
        let v = -negamax(board, depth - 1 + DEEP.load(Relaxed), -alpha - 1, -alpha, ply + 1, &mut self.s, &mut self.e, rep, ck, Some(mv), true, None, !cut);
        rep.pop();
        board.undo_move(mv, undo);
        v > alpha
    }

    fn qbeats(&mut self, board: &mut Board, mv: Move, key: u64, rep: &mut Vec<u64>, alpha: i32, ply: usize) -> bool {
        let undo = board.make_move(mv);
        let ck = child_hash(key, board, mv, undo, &self.e.zobrist);
        rep.push(ck);
        let v = -quiescence(board, -alpha - 1, -alpha, &mut self.s, &mut self.e, rep, ck, ply + 1, None, Some(mv));
        rep.pop();
        board.undo_move(mv, undo);
        v > alpha
    }

    /// Values of the position after the move for the mover: the net's, quiescence, a small search.
    fn views(&mut self, board: &mut Board, mv: Move, which: i32) -> [i32; 3] {
        let undo = board.make_move(mv);
        let ck = board_hash(board, &self.e.zobrist);
        let mut r = [0; 3];
        if which & 1 != 0 {
            r[0] = -self.e.eval_cache.eval(board, ck);
        }
        if which & 2 != 0 {
            let mut s = Search::new(None);
            r[1] = -quiescence(board, -INF, INF, &mut s, &mut self.small, &mut vec![ck], ck, 0, None, None);
        }
        if which & 4 != 0 {
            if self.memo.len() > 2_000_000 {
                self.memo.clear();
            }
            r[2] = match self.memo.get(&ck) {
                Some(&v) => v,
                None => {
                    let v = -plain_nodes(board, &mut self.small, ck, SMALL.load(Relaxed) as u64);
                    self.memo.insert(ck, v);
                    v
                }
            };
        }
        board.undo_move(mv, undo);
        r
    }

    fn real_llr(&mut self, board: &mut Board, mv: Move, alpha: i32, src: i32) -> f32 {
        let m = (self.views(board, mv, 1 << src)[src as usize] - alpha).clamp(-2000, 2000) as f32;
        let t = &self.real[src as usize];
        let i = t.iter().take_while(|p| p.0 < m).count();
        if i == 0 {
            t[0].1
        } else if i == t.len() {
            t[i - 1].1
        } else {
            let ((x0, y0), (x1, y1)) = (t[i - 1], t[i]);
            y0 + (y1 - y0) * (m - x0) / (x1 - x0)
        }
    }
}

/// Score of the deepest finished iteration within `nodes` nodes, side to move.
fn plain_nodes(board: &mut Board, e: &mut EngineState, key: u64, nodes: u64) -> i32 {
    let mut moves = Vec::new();
    board.generate_legal_moves(false, &mut moves);
    if moves.is_empty() {
        return if board.is_in_check(board.side_to_move) { -MATE_SCORE } else { 0 };
    }
    let mut s = Search::new(None);
    s.node_limit = nodes;
    let mut last = 0;
    for d in 1..40 {
        let (score, mv, done) = search_root(board, d, -INF, INF, key, &mut s, e, &mut moves, &mut vec![key]);
        if !done {
            break;
        }
        last = score;
        if let Some(i) = mv.and_then(|m| moves.iter().position(|x| *x == m)) {
            moves.swap(0, i);
        }
    }
    last
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn node(board: &mut Board, search: &Search, e: &mut EngineState, rep: &mut Vec<u64>, key: u64, depth: i32, alpha: i32, beta: i32, ply: usize, prev: Option<Move>, allow_null: bool, in_check: bool, cut: bool) -> Option<Lab> {
    let mut l = e.lim.take()?;
    let log = dump_rate() != 0 && mix(key ^ depth as u64) % dump_rate() == 0;
    let r = if ply + 2 >= MAX_PLY || (dump_rate() != 0 && !log) {
        None
    } else {
        l.sync(search, ply);
        l.n[0] += 1;
        let pv = beta - alpha > 1;
        let mut high = true;
        if !pv {
            l.s.excluded[ply] = None;
            let v = negamax(board, depth - in_check as i32 + DEEP.load(Relaxed), alpha, beta, ply, &mut l.s, &mut l.e, rep, key, prev, allow_null, Some(in_check), cut);
            high = v > alpha;
        }
        let llr = l.llr(high, key ^ 0x5A5A, 4);
        Some(Lab { high, pv, depth, llr, log, id: Default::default() })
    };
    e.lim = Some(l);
    r
}

/// Is the null move (or ProbCut) worth trying? It is when the node will be cut.
pub(crate) fn try_null(lab: &Option<Lab>, e: &mut EngineState) -> bool {
    match lab {
        Some(x) if on(NULL) && 1.2 + x.llr < -0.5 => {
            e.lim.as_mut().unwrap().n[4] += 1;
            false
        }
        _ => true,
    }
}

/// All moves of a node in the engine's order, or in the oracle's.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn list(board: &mut Board, search: &Search, e: &mut EngineState, lab: &Lab, picker: &mut MovePicker, rep: &mut Vec<u64>, key: u64, alpha: i32, ply: usize, cut: bool) -> Vec<Item> {
    let mut v = Vec::with_capacity(40);
    while let Some((mv, stage)) = picker.next(board, e) {
        v.push(Item { mv, stage, truth: (!lab.high).then_some(false) });
    }
    if lab.log {
        let mut l = e.lim.take().unwrap();
        l.serial += 1;
        lab.id.set(l.serial);
        l.reply[ply] = [None; 2];
        l.pend[ply].clear();
        l.facts[ply] = Some(guide::NodeFacts::new(board, &picker.maps));
        let tt = e.tt.probe(key);
        let w = board.side_to_move == Color::White;
        let raw = match &board.nnue { Some(n) => n.evaluate_board(board), None => 0 };
        let mut r: Vec<u8> = Vec::with_capacity(1200);
        let se = search.static_evals[ply];
        for x in [l.serial as i32 & 0x7fff, (l.serial >> 15) as i32, l.roots as i32, lab.depth, lab.high as i32, lab.pv as i32, cut as i32, alpha.clamp(-32000, 32000), if se == NO_EVAL { -32000 } else { se }, raw,
            tt.map_or(-1, |t| t.depth as i32), tt.map_or(0, |t| (t.score - alpha).clamp(-32000, 32000)), tt.map_or(-1, |t| t.bound as i32), ply as i32, v.len() as i32, w as i32,
            l.facts[ply].as_ref().unwrap().hanging.count_ones() as i32, board.halfmove_clock as i32, if ply >= 2 && search.static_evals[ply - 2] != NO_EVAL { search.static_evals[ply - 2] } else { -32000 }, 0] {
            r.extend_from_slice(&(x as i16).to_le_bytes());
        }
        r.extend(board.squares.iter().map(|p| p.map_or(0, |p| 1 + color_index(p.color) as u8 * 6 + p.kind as u8)));
        if crate::env_var("LTNOX").is_err() {
            crate::nnue::head::with_scratch(|s| r.extend_from_slice(&s.x.0));
        }
        l.nodes_out.as_mut().unwrap().write_all(&r).unwrap();
        e.lim = Some(l);
    }
    if !on(ORDER) || lab.log {
        return v;
    }
    let mut l = e.lim.take().unwrap();
    l.sync(search, ply);
    if lab.high {
        // The first move known to beat alpha: the oracle's own, else the engine's first that does. The engine's first three are judged too.
        if let Some(b) = l.e.tt.probe(key).and_then(|t| t.best) {
            if let Some(it) = v.iter_mut().find(|i| i.mv == b) {
                it.truth = Some(l.beats(board, b, key, rep, lab.depth, alpha, ply, cut));
            }
        }
        for i in 0..v.len() {
            if i >= 3 && v.iter().any(|x| x.truth == Some(true)) {
                break;
            }
            if v[i].truth.is_none() {
                v[i].truth = Some(l.beats(board, v[i].mv, key, rep, lab.depth, alpha, ply, cut));
            }
        }
    }
    let src = SRC.load(Relaxed);
    let mut keyed: Vec<(f32, Item)> = Vec::with_capacity(v.len());
    for (i, it) in v.into_iter().enumerate() {
        let w = if src != 0 { l.real_llr(board, it.mv, alpha, src) } else { l.llr(it.truth == Some(true), noise(key, it.mv), i.min(4) / 2) };
        keyed.push((l.ord[0][i.min(63)] + w, it));
    }
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    e.lim = Some(l);
    keyed.into_iter().map(|x| x.1).collect()
}

fn noise(key: u64, mv: Move) -> u64 {
    mix(key ^ mix(mv.raw() as u64 + 1))
}

/// The oracle's word on a move about to be decided on.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn word(board: &mut Board, search: &Search, e: &mut EngineState, lab: &Lab, truth: Option<bool>, mv: Move, rep: &mut Vec<u64>, key: u64, alpha: i32, ply: usize, cut: bool, bucket: usize, idx: usize, note: &dyn Fn(&mut Vec<i16>)) -> Word {
    if !on(REDUCE | PRUNE | RESEARCH | FIRST | RESCUE) && !lab.log {
        return Word::default();
    }
    let mut l = e.lim.take().unwrap();
    l.sync(search, ply);
    let src = SRC.load(Relaxed);
    let t = match truth {
        Some(t) if !lab.pv => t,
        _ if src != 0 && !lab.log => false,
        _ => l.beats(board, mv, key, rep, lab.depth, alpha, ply, cut),
    };
    if lab.log {
        let v = l.views(board, mv, 3);
        let quiet = !is_tactical_move(board, mv);
        let undo = board.make_move(mv);
        let ck = child_hash(key, board, mv, undo, &l.e.zobrist);
        rep.push(ck);
        let r = if quiet && lab.depth >= 3 && idx >= 2 { whole_plies(e.lmr_table[(lab.depth as usize).min(LMR_MAX_DEPTH - 1)][idx.min(LMR_MAX_MOVES - 1)], lab.depth) } else { 0 };
        let mut s = Search::new(None);
        s.null_idx = search.null_idx;
        s.static_evals[..=ply].copy_from_slice(&search.static_evals[..=ply]);
        let found = -negamax(board, (lab.depth - 1 - r).max(0), -alpha - 1, -alpha, ply + 1, &mut s, &mut l.small, rep, ck, Some(mv), true, None, true);
        rep.pop();
        board.undo_move(mv, undo);
        let (tt, ec) = (e.tt.probe(ck), e.eval_cache.peek(ck));
        let c = |x: i32| x.clamp(-32000, 32000) as i16;
        let facts = l.facts[ply].as_ref().unwrap();
        let f = facts.of(board, mv);
        let first = (found > alpha) as i16; // would the engine's own, reduced search of the move say so?
        let mut o = vec![lab.id.get() as i16 & 0x7fff, (lab.id.get() >> 15) as i16, idx as i16, mv.raw() as i16, t as i16, c(v[0]), c(v[1]), c(s.nodes as i32), r as i16,
            tt.map_or(-1, |t| t.depth), tt.map_or(0, |t| c(-t.score - alpha)), tt.map_or(-1, |t| t.bound as i16), tt.and_then(|t| t.static_eval()).or(ec).map_or(-32000, |x| c(-x)), first];
        note(&mut o);
        o.extend_from_slice(&f[..10]);
        o.extend_from_slice(&[e.gains[survive::slot(board, mv)], 0]); // what the piece lately gained on that square (learnt only with SurvKeep on)
        o.extend_from_slice(&f[10..]);
        o.push(i16::MIN);
        l.pend[ply] = o;
    }
    let llr = if KINDS.load(Relaxed) == 0 {
        0.0
    } else if src != 0 {
        l.real_llr(board, mv, alpha, src)
    } else {
        l.llr(t, noise(key, mv), idx.min(4) / 2)
    };
    let post = l.prior[bucket] + llr;
    e.lim = Some(l);
    Word { llr, post }
}

pub(crate) fn skip(w: &Word, depth: i32, e: &mut EngineState) -> bool {
    let s = on(PRUNE) && w.llr < 0.0 && depth <= SKIPD.load(Relaxed) && w.post < -SKIP.load(Relaxed) as f32 / 100.0;
    if s {
        e.lim.as_mut().unwrap().n[2] += 1;
    }
    s
}
pub(crate) fn rescued(w: &Word, e: &mut EngineState) -> bool {
    let s = on(RESCUE) && w.llr > 0.0 && w.post > -0.7;
    if s {
        e.lim.as_mut().unwrap().n[3] += 1;
    }
    s
}

pub(crate) fn plies(r: i32, w: &Word, depth: i32, k: i32) -> i32 {
    if !on(k) || w.llr == 0.0 {
        return r;
    }
    let x = (-w.llr * SLOPE.load(Relaxed) as f32 / 100.0).round() as i32;
    (r + x.min(CAP.load(Relaxed))).clamp(0, (depth - 2).max(r))
}
/// After a reduced search beat alpha: is the full one sure to fail?
pub(crate) fn false_alarm(w: &Word) -> bool {
    on(RESEARCH) && w.llr < -1.5
}
/// Planted waste: extra plies for some late moves, always the same ones.
pub(crate) fn waste(key: u64, mv: Move) -> bool {
    let p = WASTE.load(Relaxed) as u64;
    p != 0 && noise(key ^ 0xABCD, mv) % 100 < p
}

/// The singular question answered for nothing. None: the engine must ask itself.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn singular(board: &mut Board, search: &Search, e: &mut EngineState, rep: &mut Vec<u64>, key: u64, depth: i32, sb: i32, ply: usize, mv: Move, prev: Option<Move>, in_check: bool, cut: bool) -> Option<i32> {
    if !on(SINGULAR) {
        return None;
    }
    let mut l = e.lim.take()?;
    l.sync(search, ply);
    l.s.excluded[ply] = Some(mv);
    let s = negamax(board, depth, sb - 1, sb, ply, &mut l.s, &mut l.e, rep, key, prev, false, Some(in_check), cut);
    l.s.excluded[ply] = None;
    let t = s < sb;
    let w = l.llr(t, noise(key ^ 0x51, mv), 5);
    e.lim = Some(l);
    if w.abs() < 1.0 {
        None
    } else if (w > 0.0) == t {
        Some(s)
    } else if t {
        Some(sb) // wrongly called not singular
    } else {
        Some(sb - 1) // wrongly called singular
    }
}

/// Quiescence: the captures in the oracle's order, without those that do not matter.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn qlist(board: &mut Board, search: &Search, e: &mut EngineState, picker: &mut MovePicker, rep: &mut Vec<u64>, key: u64, alpha: i32, pv: bool, ply: usize, in_check: bool, margin: Option<i32>) -> Vec<(Move, Stage)> {
    let mut v = Vec::with_capacity(16);
    while let Some(x) = picker.next(board, e) {
        v.push(x);
    }
    let log = false;
    if (!on(QS) && !log) || ply + 2 >= MAX_PLY {
        return v;
    }
    let mut l = e.lim.take().unwrap();
    l.sync(search, ply);
    let mut keyed = Vec::with_capacity(v.len());
    let src = SRC.load(Relaxed);
    for (i, (mv, st)) in v.into_iter().enumerate() {
        let b = bucket(0, i, if st == Stage::Tt { 0 } else { 6 }, margin, pv as usize);
        let t = if src != 0 && !log { false } else { l.qbeats(board, mv, key, rep, alpha, ply) };
        if log {
            let x = l.views(board, mv, 1);
            let roots = l.roots;
            if let Some(o) = l.out.as_mut() {
                let _ = writeln!(o, "{roots} 0 {b} {i} {} 1 {} 0 0", t as u8, x[0] - alpha);
            }
        }
        let w = if !on(QS) { 0.0 } else if src != 0 { l.real_llr(board, mv, alpha, 1) } else { l.llr(t, noise(key, mv), 3) };
        if on(QS) && !in_check && w < 0.0 && l.prior[b] + w < -SKIPQ.load(Relaxed) as f32 / 100.0 {
            l.n[5] += 1;
            continue;
        }
        keyed.push((if on(QS) { l.ord[1][i.min(63)] + w } else { -(i as f32) }, (mv, st)));
    }
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    e.lim = Some(l);
    keyed.into_iter().map(|x| x.1).collect()
}

/// Root: the order by the oracle's best move of this iteration.
#[allow(clippy::too_many_arguments)]
pub(crate) fn root_order(board: &mut Board, search: &Search, e: &mut EngineState, moves: &mut Vec<Move>, rep: &mut Vec<u64>, key: u64, depth: i32, alpha: i32, beta: i32) {
    if !on(ROOT) || depth < 3 {
        return;
    }
    let Some(mut l) = e.lim.take() else { return };
    l.sync(search, 0);
    let mut m = moves.clone();
    let b = search_root(board, depth + DEEP.load(Relaxed), alpha, beta, key, &mut l.s, &mut l.e, &mut m, rep).1;
    let mut keyed: Vec<(f32, Move)> = Vec::new();
    for (i, &mv) in moves.iter().enumerate() {
        let w = l.llr(Some(mv) == b, noise(key ^ 0x77, mv), i.min(4) / 2);
        keyed.push((l.ord[0][i.min(63)] + w, mv));
    }
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    *moves = keyed.into_iter().map(|x| x.1).collect();
    e.lim = Some(l);
}
pub(crate) fn root_word(board: &mut Board, search: &Search, e: &mut EngineState, mv: Move, rep: &mut Vec<u64>, key: u64, depth: i32, alpha: i32, idx: usize) -> Word {
    if !on(ROOT) || depth < 3 {
        return Word::default();
    }
    let Some(mut l) = e.lim.take() else { return Word::default() };
    l.sync(search, 0);
    let t = l.beats(board, mv, key, rep, depth, alpha, 0, false);
    let llr = l.llr(t, noise(key, mv), idx.min(4) / 2);
    e.lim = Some(l);
    Word { llr, post: llr }
}

/// What main did with the move of the last row at this ply: 0 searched, else the rule that dropped it. Completes the row.
pub(crate) fn verdict(e: &mut EngineState, code: i16, nodes: u64, ply: usize, child: Option<(u64, usize)>) {
    let mut l = e.lim.take().unwrap();
    let mut o = std::mem::take(&mut l.pend[ply]);
    if !o.is_empty() {
        o.push(code);
        o.push(nodes.min(32000) as i16);
        if let Some(w) = l.out.as_mut() {
            assert_eq!(o.len(), 45);
            w.write_all(&o.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        }
    }
    if let Some((ck, idx)) = child {
        let r = e.tt.probe(ck).and_then(|t| t.best);
        l.reply[ply][0] = r;
        if idx == 0 {
            l.reply[ply][1] = r;
        }
    }
    e.lim = Some(l);
}

/// The guide's mark for the move of the last row, to check its code against the fit.
pub(crate) fn mark(e: &mut EngineState, ply: usize, z: i32) {
    if let Some(x) = e.lim.as_mut().unwrap().pend[ply].last_mut() {
        *x = z.clamp(-32000, 32000) as i16;
    }
}
