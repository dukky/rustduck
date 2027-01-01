//! Research only (excluded-value-0101), never merged: after the first move of a null-window node has failed to beat alpha,
//! does ANY other move beat it? A second engine with its own hash table and histories answers; its nodes are never counted.
//! Everything is off by default (`ExMode` 0).
use super::*;
use crate::hugebox::HugeBox;
use std::io::Write;
#[path = "excl_prior.rs"]
mod excl_prior;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

macro_rules! opts {
    ($($id:ident $uci:literal $def:literal;)*) => {
        $(pub(super) static $id: AtomicI32 = AtomicI32::new($def);)*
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
    MODE "ExMode" 0;       // 1 log, 2 reduce the remaining late quiets more, 4 skip the rest
    DEEP "ExDeep" 2;       // plies the answer looks deeper than the node
    MIN "ExMinDepth" 3;
    MAX "ExMaxDepth" 99;
    PLIES "ExPlies" 1;     // mode 2
    SHUF "ExShuffle" 0;    // control: answers of other nodes of the same depth, kind and margin band
    ACC "ExAcc" 9999;      // strength d' * 100 of a blurred answer on top of the prior table; 9000 and more = exact, 0 = the table alone
    CUTOFF "ExCutoff" 300; // blurred: "no other" when the log odds of another winner are below -this / 100
    SEED "ExSeed" 1;
    SAMPLE "ExSample" 0;   // log mode: every move checked on its own at one parent in so many
}

pub(crate) struct Ex {
    e: HugeBox<EngineState>,
    s: Search,
    ring: Vec<Vec<bool>>,
    rng: u64,
    go: u64,
    out: Option<std::io::BufWriter<std::fs::File>>,
    /// parents asked, answers "no other", moves reduced more, oracle nodes
    pub(crate) n: [u64; 4],
}

/// A parent being logged, from its first failure to the end of its loop.
pub(crate) struct Row {
    start: u64,
    text: String,
}

#[derive(Default)]
pub(crate) struct Verdict {
    pub(crate) skip: bool,
    pub(crate) plies: i32,
    pub(crate) row: Option<Row>,
}

pub(crate) struct Parent {
    pub(crate) entry_nodes: u64,
    pub(crate) mv: Move,
    pub(crate) first_score: i32,
    pub(crate) stage: i32,
    pub(crate) history: i32,
    pub(crate) cont: i32,
    pub(crate) se: i32,
    pub(crate) corr_se: i32,
    pub(crate) improving: bool,
    pub(crate) tt_pv: bool,
    pub(crate) extension: i32,
    /// Score of the singular verification (`NO_EVAL`: none).
    pub(crate) singular: i32,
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

/// Log odds that another move wins, from what the node knows (cells as in prior.py).
fn prior(depth: i32, cut: bool, margin: i32, tt: Option<crate::tt::TTEntry>) -> f32 {
    let m = [-400, -300, -200, -140, -100, -60, -30, 0, 30, 60, 100, 150, 250].iter().filter(|&&x| margin > x).count();
    let t = tt.map_or(0, |t| if t.bound == Bound::Upper { 2 } else { 1 });
    let d = depth.clamp(3, 11) as usize - 3;
    excl_prior::PRIOR[((d * 2 + cut as usize) * 3 + t) * 14 + m] as f32 / 100.0
}

pub(crate) fn new_game(e: &mut EngineState) {
    if let Some(l) = e.ex.as_mut() {
        l.e.tt.clear();
        l.e.clear_thread_tables();
    }
}

/// For one `go`: the second engine lives on between moves, as the first does.
pub(crate) fn start(e: &mut EngineState) {
    if MODE.load(Relaxed) == 0 {
        e.ex = None;
        return;
    }
    if e.ex.is_none() {
        let mut h = HugeBox::new(e.helper_clone());
        h.tt = crate::tt::TransTable::new(64);
        h.clear_thread_tables();
        h.syzygy = None;
        let out = crate::env_var("EXLOG").ok().map(|p| {
            std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap())
        });
        e.ex = Some(Box::new(Ex { e: h, s: Search::new(None), ring: vec![Vec::new(); 9 * 8 * 2], rng: 99, go: 0, out, n: [0; 4] }));
    }
    let l = e.ex.as_mut().unwrap();
    l.e.prepare_for_search();
    l.e.position_history.clone_from(&e.position_history);
    static GO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    l.go = GO.fetch_add(1, Relaxed);
}

pub(crate) fn finish(e: &mut EngineState, nodes: u64) {
    if let Some(l) = e.ex.as_mut() {
        l.n[3] = l.s.nodes;
        println!("info string excluded: asked {} none {} reduced {} oracle nodes {}", l.n[0], l.n[1], l.n[2], l.n[3]);
        if let Some(o) = l.out.as_mut() {
            writeln!(o, "G {} {}", l.go, nodes).unwrap();
            o.flush().unwrap();
        }
    }
}

impl Ex {
    /// Best score of the moves other than `mv`, `add` plies deeper than `depth`, in the window above alpha.
    #[allow(clippy::too_many_arguments)]
    fn others(&mut self, board: &mut Board, mv: Move, key: u64, rep: &mut Vec<u64>, depth: i32, alpha: i32, ply: usize, prev: Option<Move>, cut: bool) -> i32 {
        // The node pays the ply for a missing hash move again on entry: `depth` already has it off.
        let none = self.e.tt.probe(key).is_none_or(|t| t.best.is_none());
        let d = depth + (none && depth + 1 >= crate::tunables::iir_min_depth()) as i32;
        self.s.excluded[ply] = Some(mv);
        let v = negamax(board, d, alpha, alpha + 1, ply, &mut self.s, &mut self.e, rep, key, prev, false, Some(false), cut);
        self.s.excluded[ply] = None;
        v
    }

    #[allow(clippy::too_many_arguments)]
    fn beats(&mut self, board: &mut Board, mv: Move, key: u64, rep: &mut Vec<u64>, depth: i32, alpha: i32, ply: usize, cut: bool) -> bool {
        let undo = board.make_move(mv);
        let ck = child_hash(key, board, mv, undo, &self.e.zobrist);
        rep.push(ck);
        self.s.se_ext[ply + 1] = self.s.se_ext[ply];
        let v = -negamax(board, depth - 1, -alpha - 1, -alpha, ply + 1, &mut self.s, &mut self.e, rep, ck, Some(mv), true, None, !cut);
        rep.pop();
        board.undo_move(mv, undo);
        v > alpha
    }
}

fn band(depth: i32, margin: i32, cut: bool) -> usize {
    let m = [-300, -150, -60, 0, 60, 150, 300].iter().filter(|&&x| margin > x).count();
    (depth.clamp(3, 11) as usize - 3) * 16 + m * 2 + cut as usize
}

/// Called once per null-window node outside check, when its first move has been searched and did not beat alpha.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn after_first(board: &mut Board, search: &Search, e: &mut EngineState, rep: &mut Vec<u64>, key: u64, depth: i32, alpha: i32, ply: usize, prev: Option<Move>, cut: bool, p: &Parent) -> Verdict {
    let mode = MODE.load(Relaxed);
    let mut r = Verdict::default();
    let logging = mode & 1 != 0;
    if ply + 4 >= MAX_PLY || alpha.abs() > MATE_SCORE - 1000 || (!logging && !(MIN.load(Relaxed)..=MAX.load(Relaxed)).contains(&depth)) {
        return r;
    }
    let Some(mut l) = e.ex.take() else { return r };
    l.s.null_idx = search.null_idx;
    l.s.static_evals[..=ply].copy_from_slice(&search.static_evals[..=ply]);
    l.s.se_ext[ply] = search.se_ext[ply];
    l.s.stop = false;
    l.n[0] += 1;
    if logging {
        let (mut v0, mut v2) = (NO_EVAL, NO_EVAL);
        let mut w = [-1i32; 4]; // others that win at +0 and +2 searched one by one, first move at +0 and +2
        if depth >= MIN.load(Relaxed) {
            v0 = l.others(board, p.mv, key, rep, depth, alpha, ply, prev, cut) - alpha;
            v2 = l.others(board, p.mv, key, rep, depth + 2, alpha, ply, prev, cut) - alpha;
        }
        let mut moves = Vec::new();
        board.generate_legal_moves(false, &mut moves);
        l.rng = mix(l.rng.wrapping_add(0x9E37_79B9));
        if depth >= MIN.load(Relaxed) && SAMPLE.load(Relaxed) > 0 && l.rng % SAMPLE.load(Relaxed) as u64 == 0 {
            w = [0; 4];
            for &m in &moves {
                for (i, add) in [0, 2].into_iter().enumerate() {
                    let b = l.beats(board, m, key, rep, depth + add, alpha, ply, cut) as i32;
                    w[if m == p.mv { 2 + i } else { i }] += b;
                }
            }
        }
        let caps = moves.iter().filter(|&&m| m != p.mv && is_tactical_move(board, m)).count();
        let bestsee = moves.iter().filter(|&&m| m != p.mv && is_tactical_move(board, m)).map(|&m| see(board, m)).max().unwrap_or(0);
        let maps = node_threat_maps(board, &e.search_params);
        let threats = history_threats(&maps, &e.search_params);
        let side = board.side_to_move;
        let besthist = moves.iter().filter(|&&m| m != p.mv && !is_tactical_move(board, m))
            .map(|&m| history_score(&e.history, side, threats, m) + continuation_history_score(e, board, prev, m)).max().unwrap_or(-99999);
        let hung = threatened_pieces(board, &maps, 1).count_ones();
        let tt = e.tt.probe(key);
        let (tb, td, ts) = tt.map_or((0, -9, 0), |t| (match t.bound { Bound::Exact => 1, Bound::Lower => 2, Bound::Upper => 3 }, t.depth as i32, score_from_tt(t.score, ply) - alpha));
        let inside = (0..ply).any(|i| search.excluded[i].is_some()) as u8;
        // Columns: see research/excluded-value-0101/rows.py.
        let text = [
            l.go as i64, p.entry_nodes as i64, search.nodes as i64, depth as i64, ply as i64, cut as i64, inside as i64, p.stage as i64,
            (p.first_score - alpha) as i64, (p.se - alpha) as i64, (p.corr_se - alpha) as i64, p.history as i64, p.cont as i64, p.improving as i64,
            p.tt_pv as i64, p.extension as i64, if p.singular == NO_EVAL { -9999 } else { (p.singular - alpha) as i64 }, tb as i64, td as i64, ts as i64,
            moves.len() as i64, caps as i64, bestsee as i64, besthist as i64, hung as i64, board.bb.occ_all().count_ones() as i64, prev.is_none() as i64,
            board.halfmove_clock as i64, alpha as i64, v0 as i64, v2 as i64, w[0] as i64, w[1] as i64, w[2] as i64, w[3] as i64,
        ]
        .map(|x| x.to_string())
        .join(" ");
        r.row = Some(Row { start: search.nodes, text });
    }
    if mode & 6 != 0 {
        let acc = ACC.load(Relaxed);
        // The table alone needs no second search.
        let mut none = acc != 0 && l.others(board, p.mv, key, rep, depth + DEEP.load(Relaxed), alpha, ply, prev, cut) <= alpha;
        if SHUF.load(Relaxed) != 0 {
            l.rng = mix(l.rng.wrapping_add(0x9E37_79B9));
            let i = (l.rng % 64) as usize;
            let ring = &mut l.ring[band(depth, p.se - alpha, cut)];
            if ring.len() < 64 {
                ring.push(none);
                none = ring[i % ring.len()];
            } else {
                none = std::mem::replace(&mut ring[i], none);
            }
        }
        if acc < 9000 {
            let d = acc as f32 / 100.0;
            // The noise is fixed for a position and a failed move, so asking again does not wash it out.
            let noise = gauss(key ^ ((p.mv.from() as u64) << 6 | p.mv.to() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let said = d * ((if none { -d } else { d }) / 2.0 + noise);
            none = prior(depth, cut, p.se - alpha, e.tt.probe(key)) + said < CUTOFF.load(Relaxed) as f32 / -100.0;
        }
        l.n[1] += none as u64;
        r.skip = none && mode & 4 != 0;
        r.plies = if none && mode & 2 != 0 { PLIES.load(Relaxed) } else { 0 };
    }
    e.ex = Some(l);
    r
}

/// The end of a logged parent: `idx` and `stage` of the move that beat alpha and the nodes before it (-1: none did).
pub(crate) fn close(e: &mut EngineState, row: Option<Row>, nodes: u64, idx: i32, stage: i32, before: u64) {
    let (Some(l), Some(r)) = (e.ex.as_mut(), row) else { return };
    if let Some(o) = l.out.as_mut() {
        writeln!(o, "P {} {} {idx} {stage} {}", r.text, nodes - r.start, before - r.start).unwrap();
    }
}
