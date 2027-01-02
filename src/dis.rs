//! Research only (disagreement-0102), never merged: records reverse-futility decisions and nodes that dropped late quiets,
//! each with what a second engine (own hash table and histories, nodes never counted) finds without that rule at that node.
//! Off by default (`DisMode` 0). Columns: research/disagreement-0102/rows.py.
use super::*;
use crate::hugebox::HugeBox;
use std::io::Write;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

static MODE: AtomicI32 = AtomicI32::new(0);
/// Nodes one question may take; past it the answer is unknown.
const CAP: u64 = 200_000;
const UNKNOWN: i32 = -99_999;
/// Lowest static value recorded, from beta.
const BAND: i32 = -50;
/// One in so many, by depth 1, 2, 3, 4, 5 and more.
const EVERY_RFP: [u64; 5] = [50, 30, 15, 8, 8];
/// So many times fewer where the static value is more than FAR over beta: hardly any cut is wrong there.
const FAR: i32 = 200;
const FEWER: u64 = 6;
const EVERY_QUIET: [u64; 5] = [100, 50, 25, 10, 5];

pub(crate) fn set(name: &str, v: i32) -> bool {
    if name == "dismode" {
        MODE.store(v, Relaxed);
    }
    name == "dismode"
}

struct Row {
    quiet: bool,
    ply: usize,
    mv: Option<Move>,
    /// beta for reverse futility, alpha for late quiets
    bound: i32,
    weight: u64,
    text: String,
    fen: String,
    /// score from the bound at +0 and +2, and the nodes of each
    v: [i32; 2],
    n: [u64; 2],
    live: i32,
    live_nodes: u64,
}

pub(crate) struct Dis {
    e: HugeBox<EngineState>,
    s: Search,
    rows: Vec<Row>,
    rng: u64,
    /// Everything so many times fewer (RUSTDUCK_DISRATE), for long searches.
    rate: u64,
    out: std::io::BufWriter<std::fs::File>,
}

/// The move that led to a node, as its parent saw it.
#[derive(Copy, Clone, Default)]
pub(crate) struct Came {
    pub(crate) history: i32,
    pub(crate) idx: i32,
    pub(crate) stage: i32,
    pub(crate) less: i32,
}

pub(crate) struct Node {
    pub(crate) depth: i32,
    pub(crate) alpha: i32,
    pub(crate) beta: i32,
    pub(crate) raw: i32,
    pub(crate) corr: i32,
    pub(crate) se: i32,
    pub(crate) improving: bool,
    pub(crate) tt_pv: bool,
    pub(crate) cut_node: bool,
    pub(crate) margin: i32,
}

fn rand(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
}

pub(crate) fn start(e: &mut EngineState) {
    if MODE.load(Relaxed) == 0 {
        e.dis = None;
        return;
    }
    if e.dis.is_none() {
        let mut h = HugeBox::new(e.helper_clone());
        h.tt = crate::tt::TransTable::new(64);
        h.clear_thread_tables();
        h.syzygy = None;
        let path = crate::env_var("DISLOG").ok().expect("RUSTDUCK_DISLOG=file");
        let out = std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap());
        let seed = crate::env_var("DISSEED").ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(1);
        let rate = crate::env_var("DISRATE").ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(1);
        e.dis = Some(Box::new(Dis { e: h, s: Search::new(None), rows: Vec::new(), rng: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, rate, out }));
    }
    let d = e.dis.as_mut().unwrap();
    d.e.prepare_for_search();
    d.e.position_history.clone_from(&e.position_history);
    d.rows.clear();
}

pub(crate) fn finish(e: &mut EngineState, nodes: u64) {
    if let Some(d) = e.dis.as_mut() {
        d.rows.clear();
        writeln!(d.out, "G {nodes}").unwrap();
        d.out.flush().unwrap();
    }
}

impl Dis {
    /// Makes the second engine stand where the first does.
    fn follow(&mut self, search: &Search, ply: usize) {
        self.s.null_idx = search.null_idx;
        self.s.static_evals[..=ply].copy_from_slice(&search.static_evals[..=ply]);
        self.s.se_ext[ply] = search.se_ext[ply];
    }

    #[allow(clippy::too_many_arguments)]
    fn ask(&mut self, board: &mut Board, depth: i32, alpha: i32, ply: usize, key: u64, rep: &mut Vec<u64>, prev: Option<Move>, null: bool, cut: bool) -> (i32, u64) {
        self.s.stop = false;
        let before = self.s.nodes;
        self.s.node_limit = before + CAP;
        let v = negamax(board, depth, alpha, alpha + 1, ply, &mut self.s, &mut self.e, rep, key, prev, null, None, cut);
        (if self.s.stop { UNKNOWN } else { v }, self.s.nodes - before)
    }
}

/// At a null-window node outside check, before the reverse-futility test.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn node(board: &mut Board, search: &Search, e: &mut EngineState, rep: &mut Vec<u64>, key: u64, ply: usize, prev: Option<Move>, allow_null: bool, n: &Node) {
    let Some(mut d) = e.dis.take() else { return };
    let band = (n.depth.clamp(1, 5) - 1) as usize;
    let every_rfp = EVERY_RFP[band] * d.rate * if n.se - n.beta > FAR { FEWER } else { 1 };
    let every_quiet = EVERY_QUIET[band] * d.rate;
    let rfp = n.depth <= RFP_MAX_DEPTH && n.se - n.beta >= BAND && rand(&mut d.rng) % every_rfp == 0;
    let quiet = n.depth <= 8 && n.se - n.margin < n.beta && rand(&mut d.rng) % every_quiet == 0;
    if (rfp || quiet) && ply >= 2 && ply + 4 < MAX_PLY && n.beta.abs() < MATE_SCORE - 1000 {
        let came = search.came[ply];
        let maps = node_threat_maps(board, &e.search_params);
        let hung = threatened_pieces(board, &maps, 1).count_ones();
        let mut moves = Vec::new();
        board.generate_legal_moves(true, &mut moves);
        let bestsee = moves.iter().filter(|&&m| is_tactical_move(board, m)).map(|&m| see(board, m)).max().unwrap_or(0);
        let tt = e.tt.probe(key);
        let (tb, td, ts, tm) = tt.map_or((0, -9, 0, 0), |t| {
            let kind = match t.bound { Bound::Exact => 1, Bound::Lower => 2, Bound::Upper => 3 };
            (kind, t.depth as i32, score_from_tt(t.score, ply) - n.beta, t.best.map_or(0, |m| 1 + is_tactical_move(board, m) as i32))
        });
        let before = search.static_evals[ply - 2];
        let gain = if before == NO_EVAL { UNKNOWN } else { n.se - before };
        let parent = search.static_evals[ply - 1];
        let parent = if parent == NO_EVAL { UNKNOWN } else { parent + n.beta };
        let big = board.bb.pieces.iter().map(|p| p[1].count_ones() + p[2].count_ones() + p[3].count_ones() + p[4].count_ones()).sum::<u32>();
        let text = [
            n.depth, ply as i32, n.beta, n.se - n.beta, n.corr - n.beta, n.raw - n.beta, n.margin, n.improving as i32, gain, parent, n.tt_pv as i32, n.cut_node as i32,
            tb, td, ts, tm, came.history, came.idx, came.stage, came.less, prev.is_none() as i32, search.excluded[ply - 1].is_some() as i32,
            hung as i32, bestsee, board.bb.occ_all().count_ones() as i32, big as i32, board.halfmove_clock as i32,
        ]
        .map(|x| x.to_string())
        .join(" ");
        let fen = crate::tune::board_to_fen(board);
        let row = |quiet, weight| Row {
            quiet, ply, mv: prev, bound: if quiet { n.alpha } else { n.beta }, weight, text: text.clone(), fen: fen.clone(),
            v: [UNKNOWN; 2], n: [0; 2], live: 0, live_nodes: 0,
        };
        if rfp && prev.is_some() && search.excluded[ply - 1].is_none() {
            let mut r = row(false, every_rfp);
            d.follow(search, ply);
            d.s.no_rfp = ply;
            for i in 0..2 {
                let (v, nodes) = d.ask(board, n.depth + 2 * i as i32, n.beta - 1, ply, key, rep, prev, allow_null, n.cut_node);
                (r.v[i], r.n[i]) = (v, nodes);
            }
            d.s.no_rfp = usize::MAX;
            d.rows.push(r);
        }
        if quiet {
            d.rows.push(row(true, every_quiet));
        }
    }
    e.dis = Some(d);
}

pub(crate) fn mark(e: &EngineState) -> usize {
    e.dis.as_ref().map_or(0, |d| d.rows.len())
}

/// The end of a node, `from` = `mark` at its start: its own rows get what the search found, its children's are finished.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn leave(board: &mut Board, search: &Search, e: &mut EngineState, rep: &mut Vec<u64>, key: u64, depth: i32, ply: usize, prev: Option<Move>, allow_null: bool, cut: bool, from: usize, score: i32, nodes: u64) {
    let Some(mut d) = e.dis.take() else { return };
    let rows = d.rows.split_off(from.min(d.rows.len()));
    for mut r in rows {
        if search.stop {
            continue;
        }
        if r.ply == ply && !r.quiet {
            // Its parent finishes it.
            (r.live, r.live_nodes) = (score - r.bound, nodes);
            d.rows.push(r);
            continue;
        }
        let (mut others, mut other_nodes) = (UNKNOWN, 0);
        if r.quiet {
            if r.ply != ply || !search.dropped[ply] || score > r.bound {
                continue;
            }
            (r.live, r.live_nodes) = (score - r.bound, nodes);
            d.follow(search, ply);
            d.s.no_drop = ply;
            for i in 0..2 {
                let (v, n) = d.ask(board, depth + 2 * i as i32, r.bound, ply, key, rep, prev, allow_null, cut);
                (r.v[i], r.n[i]) = (v, n);
            }
            d.s.no_drop = usize::MAX;
        } else if r.ply == ply + 1 {
            if search.excluded[ply].is_some() {
                continue;
            }
            // Does any other move of this parent beat its alpha? Only asked where a cut would be wrong.
            if r.v.iter().any(|&v| v != UNKNOWN && v < r.bound) {
                d.follow(search, ply);
                d.s.excluded[ply] = r.mv;
                (others, other_nodes) = d.ask(board, depth.max(1), -r.bound, ply, key, rep, prev, false, cut);
                d.s.excluded[ply] = None;
                if others != UNKNOWN {
                    others += r.bound;
                }
            }
        } else {
            continue;
        }
        let v = r.v.map(|v| if v == UNKNOWN { v } else { v - r.bound });
        writeln!(
            d.out,
            "{} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
            if r.quiet { "Q" } else { "R" }, r.weight, r.text, v[0], v[1], r.n[0], r.n[1], r.live, r.live_nodes, depth, others, other_nodes, score - if r.quiet { r.bound } else { -r.bound }, r.fen
        )
        .unwrap();
    }
    e.dis = Some(d);
}
