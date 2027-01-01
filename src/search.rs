use crate::picklist::{take_best, Kernel, QuietList, Scored, PICK_CAP, SCORED_CAP};
#[cfg(target_arch = "x86_64")]
use crate::picklist::QuietInputs;
use super::*;
use crate::movegen::{threat_maps, CheckInfo, ThreatMaps};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Arc;

// Singular extensions: minimum depth, and singular-beta margin per ply of depth.
// Iteration cap for timed searches; leaves MAX_PLY headroom for extensions and qsearch.
const MAX_SEARCH_DEPTH: i32 = 64;
// Sudden-death clocks are budgeted as if this many moves remain.
const DEFAULT_MOVES_TO_GO: u64 = 20;
/// Upper bound on a GUI-sent `movestogo` (repeating controls such as 40/15).
const MAX_MOVES_TO_GO: u64 = 80;
// The hard limit (checked mid-iteration) is this multiple of the soft target.
const HARD_LIMIT_FACTOR: u64 = 3;
// Soft-target scale in percent by how many iterations the best move has held.
const STABILITY_SCALE: [u64; 5] = [150, 120, 100, 85, 70];
// A score drop of more than tunables::score_drop_margin() cp since the last
// iteration scales the soft target by tunables::score_drop_extend_pct() percent.
// Node-fraction time management (single-threaded searches only): from this
// depth on, the soft target is also scaled by (NodeTmBase - f) * NodeTmScale
// percent, f = percent of all search nodes spent under the current best move.
// Defaults are neutral at f ~ 41, the median measured in 120+1 self-play (the
// root has no LMR, so alternatives are expensive and f runs low): f = 90 (an
// obvious move) ends at ~0.64x, f = 10 (contested root) gets ~1.24x. The
// average comes out near 0.95x, so this redistributes time, not adds it.
const NODE_TM_MIN_DEPTH: i32 = 8;
// Internal iterative reduction: nodes at least tunables::iir_min_depth() deep
// with no TT move search one ply less.
// Reverse futility pruning applies up to this depth; beyond the tunable d1..d3
// margins it grows by RFP_DEEP_STEP per ply, and shrinks by a quarter when improving.
const RFP_MAX_DEPTH: i32 = 7;
// Static-eval stack sentinel for nodes searched in check.
const NO_EVAL: i32 = i32::MIN;

// ---- Correction history ----------------------------------------------------
// The static eval has errors that depend on parts of the position the net
// sees only coarsely. Correction history learns them online: several additive
// tables, each indexed by side to move and a hash of one slice of the
// position, hold a running estimate of (search score - static eval):
//   - pawn structure (CK_PAWN),
//   - non-pawn pieces (N, B, R, Q, K) of white, and of black (CK_NONPAWN),
//   - knights + bishops + kings of both colours (CK_MINOR),
//   - continuation: the previous move's piece and to-square.
//
// Keys: hashed from the bitboards at the node (`CorrIdx::new`), not kept in
// make/undo. Each (colour, kind) bitboard is folded and multiplied by its own
// odd constant; a slice's key is the xor of its bitboards' products, and the
// top bits index the table. Measured cheaper than incremental zobrist-subset
// keys (those cost ~4 xor-updates per make/undo pair on every node, also on
// nodes that never evaluate), and there is no incremental state to get wrong.
//
// corrected eval = raw + sum(weight_k * entry_k) / 2^CORR_WEIGHT_SHIFT, clamped
// to +-CORR_EVAL_BOUND (clear of mate scores). It is the static eval for every
// decision: futility/razoring, RFP, the NMP condition, improving, ProbCut and
// qsearch stand-pat (the existing TT-bound refinement is applied on top).
//
// TT: stores the *raw* eval (net output, neither corrected nor TT-refined);
// the correction is applied on every load, so stored evals never go stale as
// the tables learn.
//
// Update (negamax only: not qsearch, not singular-verification searches):
// when the node is not in check, the best move is neither a capture nor a
// promotion, the score is not a mate score, and the bound is informative (a
// fail-high only if score > corrected eval, a fail-low only if score <
// corrected eval). Every entry used is pushed toward the residual
// r = score - corrected eval (one shared residual for the additive tables, a
// gradient step) with bonus = clamp(r * depth / CorrBonusDepthDiv,
// +-CorrLimit / 4) and gravity e += bonus - e * |bonus| / CorrLimit, which
// keeps every entry within +-CorrLimit. Entries are in centipawns. CorrLimit,
// CorrBonusDepthDiv and the weights are tunables (src/tunables.rs).
pub(crate) const CORR_BITS: u32 = 14;
pub(crate) const CORR_SIZE: usize = 1 << CORR_BITS;
const CORR_WEIGHT_SHIFT: u32 = 10;
const CK_PAWN: usize = 0;
const CK_NONPAWN: [usize; 2] = [1, 2];
const CK_MINOR: usize = 3;
const CK_COUNT: usize = 4;
// Weights out of 2^CORR_WEIGHT_SHIFT, by CK_* slot: pawn, non-pawn white,
// non-pawn black, minor; then continuation. Conservative: a table can
// move the eval by at most weight * CorrLimit / 2^CORR_WEIGHT_SHIFT cp.
// Defaults 64, 56, 56, 40 and continuation 40 (tunables CorrWeight*).
#[inline(always)]
fn corr_weights() -> [i32; CK_COUNT] {
    let np = crate::tunables::corr_weight_nonpawn();
    [crate::tunables::corr_weight_pawn(), np, np, crate::tunables::corr_weight_minor()]
}
const CORR_EVAL_BOUND: i32 = MATE_SCORE - 2 * MAX_PLY as i32 - 1;
// Odd multipliers per [colour][kind] bitboard (fixed random values). A static
// read through black_box: loading them from memory is cheaper than the four
// instructions per 64-bit immediate that constant folding would emit on ARM.
static CK_MUL: [[u64; 6]; 2] = [
    [0x04ABCDAB2DBC1C77, 0x21709310D5842321, 0xEB4995A65D3437A3, 0xE9686BEFA32F445F, 0x753B4FAC0276969B, 0x83EEEB6E10D13959],
    [0x1854234621EBEA3B, 0x64374F030C657BB7, 0x8D6E3FF40D57462F, 0x99A4FA061C160B2B, 0x07F4651D4E08B4EF, 0xE2D49E4A4CAE7BE7],
];

/// The per-slice keys of a position, from its bitboards.
#[inline(always)]
fn corr_keys(bb: &crate::bitboard::BoardBB) -> [u64; CK_COUNT] {
    // Without the fold, a piece on a high square would set only the top few
    // product bits, the same ones for every multiplier.
    #[inline(always)]
    fn h(b: u64, m: u64) -> u64 {
        (b ^ (b >> 29)).wrapping_mul(m)
    }
    let p = &bb.pieces;
    let m: &[[u64; 6]; 2] = std::hint::black_box(&CK_MUL);
    let (wp, wn, wb, wr, wq, wk) = (
        h(p[0][0], m[0][0]),
        h(p[0][1], m[0][1]),
        h(p[0][2], m[0][2]),
        h(p[0][3], m[0][3]),
        h(p[0][4], m[0][4]),
        h(p[0][5], m[0][5]),
    );
    let (bp, bn, bbi, br, bq, bk) = (
        h(p[1][0], m[1][0]),
        h(p[1][1], m[1][1]),
        h(p[1][2], m[1][2]),
        h(p[1][3], m[1][3]),
        h(p[1][4], m[1][4]),
        h(p[1][5], m[1][5]),
    );
    let (wminor, bminor, wmajor, bmajor) = (wn ^ wb, bn ^ bbi, wr ^ wq, br ^ bq);
    let mut keys = [0u64; CK_COUNT];
    keys[CK_PAWN] = wp ^ bp;
    keys[CK_NONPAWN[0]] = wminor ^ wmajor ^ wk;
    keys[CK_NONPAWN[1]] = bminor ^ bmajor ^ bk;
    keys[CK_MINOR] = wminor ^ bminor ^ wk ^ bk;
    keys
}

/// Where a node's correction lives: computed once per node, reused by the update.
#[derive(Copy, Clone)]
pub(crate) struct CorrIdx {
    stm: usize,
    slots: [u16; CK_COUNT],
    /// piece_index(moved piece) * 64 + to of the move that led here.
    cont: Option<u16>,
}

impl CorrIdx {
    #[inline(always)]
    fn new(board: &Board, prev_move: Option<Move>) -> Self {
        let keys = corr_keys(&board.bb);
        let cont = prev_move.and_then(|mv| {
            let piece = board.squares[mv.to() as usize]?;
            Some((crate::tt::piece_index(piece) * 64 + mv.to() as usize) as u16)
        });
        Self {
            stm: color_index(board.side_to_move),
            slots: [
                (keys[0] >> (64 - CORR_BITS)) as u16,
                (keys[1] >> (64 - CORR_BITS)) as u16,
                (keys[2] >> (64 - CORR_BITS)) as u16,
                (keys[3] >> (64 - CORR_BITS)) as u16,
            ],
            cont,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CorrectionHistory {
    /// [side to move][CK_* slice][key slot]
    tables: [[[i16; CORR_SIZE]; CK_COUNT]; 2],
    /// [side to move][piece_index(moved piece) * 64 + to]
    cont: [[i16; 12 * 64]; 2],
}

impl CorrectionHistory {
    pub(crate) fn new_boxed() -> crate::hugebox::HugeBox<Self> {
        // SAFETY: all-zero is a valid table of integers.
        unsafe { crate::hugebox::HugeBox::zeroed() }
    }

    pub(crate) fn clear(&mut self) {
        self.tables.as_flattened_mut().as_flattened_mut().fill(0);
        self.cont.as_flattened_mut().fill(0);
    }

    /// Correction in centipawns for the side to move.
    #[inline]
    fn correction(&self, idx: &CorrIdx) -> i32 {
        let t = &self.tables[idx.stm];
        let weights = corr_weights();
        let mut sum = 0i32;
        for k in 0..CK_COUNT {
            sum += weights[k] * t[k][idx.slots[k] as usize] as i32;
        }
        if let Some(i) = idx.cont {
            sum += crate::tunables::corr_weight_cont() * self.cont[idx.stm][i as usize] as i32;
        }
        sum >> CORR_WEIGHT_SHIFT
    }

    /// Start loading the entries `correction` will read. A pure hint, given
    /// before the net runs, whose evaluation then hides the loads.
    #[inline(always)]
    fn prefetch(&self, idx: &CorrIdx) {
        let t = &self.tables[idx.stm];
        for k in 0..CK_COUNT {
            crate::tt::prefetch_line(&t[k][idx.slots[k] as usize]);
        }
    }

    /// Raw static eval -> corrected static eval.
    #[inline]
    fn apply(&self, idx: &CorrIdx, raw: i32) -> i32 {
        (raw + self.correction(idx)).clamp(-CORR_EVAL_BOUND, CORR_EVAL_BOUND)
    }

    /// Pushes every entry used at a node toward `residual` (score - corrected eval).
    fn update(&mut self, idx: &CorrIdx, depth: i32, residual: i32) {
        let limit = crate::tunables::corr_limit();
        let bonus = (residual * depth / crate::tunables::corr_bonus_depth_div()).clamp(-limit / 4, limit / 4);
        #[inline(always)]
        fn gravity(e: &mut i16, bonus: i32) {
            let limit = crate::tunables::corr_limit();
            let v = *e as i32;
            *e = (v + bonus - v * bonus.abs() / limit).clamp(-limit, limit) as i16;
        }
        let t = &mut self.tables[idx.stm];
        for k in 0..CK_COUNT {
            gravity(&mut t[k][idx.slots[k] as usize], bonus);
        }
        if let Some(i) = idx.cont {
            gravity(&mut self.cont[idx.stm][i as usize], bonus);
        }
    }
}

/// Drawishness scaling of the static eval, applied to the raw net output
/// before correction history (the TT and eval cache keep the unscaled value:
/// the halfmove clock is not part of their key). Positions fade towards 0 as
/// the 50-move clock runs: eval * (Rule50Div - clock) / Rule50Div. Measured on
/// the 25/26 Nov ladder games: at our eval >= +1.5 the share of positions in
/// games that were drawn rises from 15% (clock 0-9) to 59% (20-39) and 89%
/// (40-59). Search results (mates, TB scores) are never scaled.
#[inline]
fn scale_static_eval(board: &Board, raw: i32, p: &SearchParams) -> i32 {
    let clock = (board.halfmove_clock as i32).min(100);
    raw * (p.rule50_div - clock) / p.rule50_div
}

/// Folds a finished negamax node into the correction history, when its
/// result says something about the static eval's error (see above).
#[allow(clippy::too_many_arguments)]
fn update_correction(
    engine: &mut EngineState,
    board: &Board,
    idx: &CorrIdx,
    depth: i32,
    best: i32,
    best_move: Option<Move>,
    corr_eval: i32,
    bound: Bound,
) {
    // Tablebase and mate scores say who wins, not how far the eval is off.
    if best.abs() >= syzygy::TB_WIN - MAX_PLY as i32 {
        return;
    }
    if best_move.is_some_and(|mv| mv.promotion().is_some() || is_capture_move(board, mv)) {
        return;
    }
    match bound {
        Bound::Lower if best <= corr_eval => return,
        Bound::Upper if best >= corr_eval => return,
        _ => {}
    }
    engine.corr.update(idx, depth, best - corr_eval);
}

// Stop requests from the stdin reader (uci.rs). Each `go` the reader forwards
// gets a sequence number; `stop` marks every go issued so far as stopped. Tying
// stops to go numbers means a `stop` read before its `go` starts still applies,
// and a stale stop can't abort a later search. ACTIVE_GO is 0 when no
// stdin-driven search is running (e.g. during `bench`), so nothing stops it.
pub(crate) static GO_ISSUED: AtomicU64 = AtomicU64::new(0);
pub(crate) static STOP_UPTO: AtomicU64 = AtomicU64::new(0);
pub(crate) static ACTIVE_GO: AtomicU64 = AtomicU64::new(0);
/// The last `go` whose search has begun; ACTIVE_GO is set before it.
pub(crate) static GO_STARTED: AtomicU64 = AtomicU64::new(0);
/// Set by the stdin reader on quit or EOF.
pub(crate) static INPUT_CLOSED: AtomicBool = AtomicBool::new(false);

fn stop_requested() -> bool {
    let active = ACTIVE_GO.load(Ordering::Relaxed);
    active != 0 && STOP_UPTO.load(Ordering::Relaxed) >= active
}

fn wait_for_infinite_stop() {
    while ACTIVE_GO.load(Ordering::Relaxed) != 0
        && !stop_requested()
        && !INPUT_CLOSED.load(Ordering::Relaxed)
    {
        thread::sleep(Duration::from_millis(1));
    }
}
// Quiet SEE pruning: at depth <= SeeQuietMaxDepth, a quiet other than a killer or
// the counter-move in a non-PV node is skipped when SEE < -SeeQuietMargin * depth^2.
// Non-PV nodes up to SeeCaptureMaxDepth skip losing captures with SEE below
// -SeeCaptureMargin * depth (shifted by capture history). All in src/tunables.rs.
// ProbCut: minimum depth (ProbcutMinDepth), margin over beta (ProbcutMargin), and depth
// reduction for the verification search (child searched at depth - 1 - PROBCUT_REDUCTION).
const PROBCUT_REDUCTION: i32 = 3;
const LMR_MAX_DEPTH: usize = 64;
const LMR_MAX_MOVES: usize = 64;
// Root LMR: after the early root moves, search late moves one ply shallower
// first. A reduced move that beats alpha is re-searched at full depth, so this
// only saves work on moves that fail low.
const ROOT_LMR_MIN_DEPTH: i32 = 5;
const ROOT_LMR_MIN_INDEX: usize = 4;
const ROOT_LMR_REDUCTION: i32 = 1;

/// The late move reduction before any adjustment, by depth and move index, in
/// 1/1024 ply (`tunables::LMR_ONE`).
pub(crate) fn build_lmr_table() -> [[i32; LMR_MAX_MOVES]; LMR_MAX_DEPTH] {
    let mut table = [[0i32; LMR_MAX_MOVES]; LMR_MAX_DEPTH];
    for d in 1..LMR_MAX_DEPTH {
        for m in 1..LMR_MAX_MOVES {
            let ln_d = {
                let mut x = d as f64;
                let mut result = 0.0f64;
                while x >= 2.0 {
                    x /= 2.0;
                    result += 0.693_147_180_559_945_3; // ln(2)
                }
                // ln(1+y) for y in [0,1) via Taylor
                let y = x - 1.0;
                let mut term = y;
                for k in 1..20 {
                    if k % 2 == 1 {
                        result += term / k as f64;
                    } else {
                        result -= term / k as f64;
                    }
                    term *= y;
                }
                result
            };
            let ln_m = {
                let mut x = m as f64;
                let mut result = 0.0f64;
                while x >= 2.0 {
                    x /= 2.0;
                    result += 0.693_147_180_559_945_3;
                }
                let y = x - 1.0;
                let mut term = y;
                for k in 1..20 {
                    if k % 2 == 1 {
                        result += term / k as f64;
                    } else {
                        result -= term / k as f64;
                    }
                    term *= y;
                }
                result
            };
            // ln d * ln m / div + base, kept in 1/1024 ply: the terms added at
            // the node could not tip the final rounding from a whole-ply table.
            let div = crate::tunables::lmr_table_div() as f64 / 1000.0;
            let base = crate::tunables::lmr_table_base() as f64 / 1000.0;
            table[d][m] = ((ln_d * ln_m / div + base) * crate::tunables::LMR_ONE as f64).round() as i32;
        }
    }
    table
}

// Per-thread datagen hooks: QUIET_SEARCH suppresses `info` output from
// handle_go, LAST_SEARCH_SCORE holds the last completed iteration's score
// (side to move) and LAST_SEARCH_DEPTH its depth. SOFT_NODE_LIMIT stops
// iterative deepening once an iteration completes past that many nodes
// (datagen's `softnodes=`). Normal play never sets QUIET_SEARCH or
// SOFT_NODE_LIMIT (u64::MAX: never triggers).
thread_local! {
    pub(crate) static QUIET_SEARCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static LAST_SEARCH_SCORE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    pub(crate) static LAST_SEARCH_DEPTH: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    pub(crate) static SOFT_NODE_LIMIT: std::cell::Cell<u64> = const { std::cell::Cell::new(u64::MAX) };
}

pub(crate) struct Search {
    deal: guide::Deal,
    pub(crate) nodes: u64,
    // `go nodes N`: stop once this many nodes are searched (u64::MAX = no limit).
    node_limit: u64,
    deadline: Option<Instant>,
    pub(crate) stop: bool,
    stop_on_input_close: bool,
    /// A score from a user-selected root subset is not a full-position bound.
    restricted_root: bool,
    /// Best move of the last root search that did not fail low, for ordering a
    /// restricted root: that one leaves no table entry to take it from.
    root_best: Option<Move>,
    pub(crate) killers: [[Option<Move>; 2]; MAX_PLY],
    /// Plies of singular extension on the path from the root to each ply (the
    /// singular path budget below); written for ply + 1 by its parent.
    pub(crate) se_ext: [u8; MAX_PLY],
    // Static eval per ply (NO_EVAL when in check), for the improving heuristic.
    static_evals: [i32; MAX_PLY],
    /// Move skipped by a singular-extension verification search at this ply.
    excluded: [Option<Move>; MAX_PLY],
    move_buf: Vec<Move>,
    /// Nodes spent under each root move (from * 64 + to) over the whole search,
    /// for node-fraction time management. Allocated by the first search_root.
    root_nodes: Vec<u64>,
    /// rep_stack index of the position after the most recent null move on
    /// the current path (0 when there is none); repetition lookahead must
    /// not reach behind it.
    null_idx: usize,
    /// Lazy SMP state shared with the other threads of this `go` (None when
    /// searching alone), and how many of `nodes` were already added to it.
    smp: Option<Arc<SmpShared>>,
    flushed_nodes: u64,
}

/// What the threads of one multi-threaded `go` share besides the TT.
pub(crate) struct SmpShared {
    /// Set by the main thread when its search ends; helpers then unwind.
    stop: AtomicBool,
    /// Nodes of all threads, each adding its count every 2048 nodes (and at
    /// the end), so `info nodes` and `go nodes` count the whole search.
    nodes: AtomicU64,
    /// `go nodes N` applied to the total; u64::MAX = no limit.
    node_limit: u64,
    /// The main thread's last completed depth; helpers start above it.
    main_depth: AtomicI32,
}

impl SmpShared {
    fn new(node_limit: u64) -> Self {
        Self { stop: AtomicBool::new(false), nodes: AtomicU64::new(0), node_limit, main_depth: AtomicI32::new(0) }
    }
}

impl Search {
    pub(crate) fn new(deadline: Option<Instant>) -> Self {
        Self {
            deal: Default::default(),
            nodes: 0,
            node_limit: u64::MAX,
            deadline,
            stop: false,
            stop_on_input_close: false,
            restricted_root: false,
            root_best: None,
            killers: [[None; 2]; MAX_PLY],
            static_evals: [NO_EVAL; MAX_PLY],
            excluded: [None; MAX_PLY],
            se_ext: [0; MAX_PLY],
            move_buf: Vec::with_capacity(256),
            root_nodes: Vec::new(),
            null_idx: 0,
            smp: None,
            flushed_nodes: 0,
        }
    }

    /// Add the nodes searched since the last flush to the shared total.
    /// Returns the new total (or this thread's count when searching alone).
    fn flush_nodes(&mut self) -> u64 {
        match &self.smp {
            None => self.nodes,
            Some(smp) => {
                let delta = self.nodes - self.flushed_nodes;
                self.flushed_nodes = self.nodes;
                smp.nodes.fetch_add(delta, Ordering::Relaxed) + delta
            }
        }
    }

    /// Nodes of the whole search so far: every thread's flushed count plus
    /// this thread's unflushed ones (exact once the helpers have finished).
    pub(crate) fn total_nodes(&self) -> u64 {
        match &self.smp {
            None => self.nodes,
            Some(smp) => smp.nodes.load(Ordering::Relaxed) + (self.nodes - self.flushed_nodes),
        }
    }

    #[cold]
    #[inline(never)]
    fn smp_should_stop(&mut self) -> bool {
        let total = self.flush_nodes();
        let smp = self.smp.as_ref().unwrap();
        smp.stop.load(Ordering::Relaxed) || total >= smp.node_limit
    }

    pub(crate) fn should_stop(&mut self) -> bool {
        if self.stop {
            cold_path();
            return true;
        }
        if self.nodes >= self.node_limit {
            cold_path();
            self.stop = true;
            return true;
        }
        if self.nodes & 2047 == 0 {
            cold_path();
            if stop_requested()
                || (self.stop_on_input_close && INPUT_CLOSED.load(Ordering::Relaxed))
                || (self.smp.is_some() && self.smp_should_stop())
            {
                self.stop = true;
                return true;
            }
            if let Some(dl) = self.deadline {
                if Instant::now() >= dl {
                    self.stop = true;
                    return true;
                }
            }
        }
        false
    }
}

/// Threat bits of a move for history indexing: whether `threats` (the
/// opponent's attacks, or 0 with ThreatHistory off) covers its from/to squares.
#[inline(always)]
fn threat_slot(threats: u64, mv: Move) -> (usize, usize) {
    (((threats >> mv.from()) & 1) as usize, ((threats >> mv.to()) & 1) as usize)
}

fn history_score(history: &HistoryTable, side: Color, threats: u64, mv: Move) -> i32 {
    let (tf, tt) = threat_slot(threats, mv);
    history[color_index(side)][tf][tt][mv.from() as usize][mv.to() as usize] as i32
}

/// Opponent threat maps at a node that orders quiets; all-zero (and free)
/// when both threat features are off, which reproduces the threat-blind search.
#[inline(always)]
fn node_threat_maps(board: &Board, params: &SearchParams) -> ThreatMaps {
    if params.threat_history || params.threat_escape_bonus != 0 {
        threat_maps(board, board.side_to_move.opposite())
    } else {
        ThreatMaps::default()
    }
}

/// The opponent attack mask history is indexed by (0 = threat-blind).
#[inline(always)]
fn history_threats(maps: &ThreatMaps, params: &SearchParams) -> u64 {
    if params.threat_history {
        maps.all
    } else {
        0
    }
}

/// Side-to-move pieces attacked by a lesser enemy piece (0 when the escape
/// bonus is off), so the per-move check is one bit test for most quiets.
fn threatened_pieces(board: &Board, maps: &ThreatMaps, bonus: i32) -> u64 {
    if bonus == 0 {
        return 0;
    }
    let p = &board.bb.pieces[color_index(board.side_to_move)];
    ((p[1] | p[2]) & maps.pawn) | (p[3] & maps.minor) | (p[4] & maps.rook)
}

/// Ordering bonus for a quiet that takes a piece attacked by a lesser enemy
/// piece to a square no lesser enemy piece attacks.
#[inline(always)]
fn threat_escape_bonus(board: &Board, maps: &ThreatMaps, threatened: u64, mv: Move, bonus: i32) -> i32 {
    if (threatened >> mv.from()) & 1 == 0 {
        return 0;
    }
    let Some(piece) = board.squares[mv.from() as usize] else {
        return 0;
    };
    let lesser = maps.by_lesser(piece.kind);
    if (lesser >> mv.from()) & 1 != 0 && (lesser >> mv.to()) & 1 == 0 {
        bonus
    } else {
        0
    }
}

/// Continuation-history row of the move that led to `board` (the piece now on
/// its to-square), or None without one.
#[inline(always)]
fn cont_row(board: &Board, prev_move: Option<Move>) -> Option<usize> {
    let prev = prev_move?;
    let piece = board.squares[prev.to() as usize]?;
    Some(crate::tt::piece_index(piece) * 64 + prev.to() as usize)
}

/// Moving kind of `mv` on `board` (before it is made).
#[inline(always)]
fn mover_kind(board: &Board, mv: Move) -> usize {
    board.squares[mv.from() as usize].map_or(0, |p| p.kind as usize)
}

fn continuation_history_score(
    engine: &EngineState,
    board: &Board,
    prev_move: Option<Move>,
    mv: Move,
) -> i32 {
    cont_row(board, prev_move)
        .map(|row| engine.continuation_history[row][mover_kind(board, mv)][mv.to() as usize] as i32)
        .unwrap_or(0)
}

/// Bound on |history| and |continuation history| under the gravity update.
const HISTORY_MAX: i32 = 16_384;
/// Unit of the history-coupling coefficients (src/tunables.rs *HistMul*): the
/// per-table bound; main + continuation history can reach twice this.
const HIST_UNIT: i32 = HISTORY_MAX;
// The tables store i16 (see `HistoryTable`).
const _: () = assert!(HISTORY_MAX <= i16::MAX as i32);
/// Cap on a single history bonus/malus (reached at depth 10), so one deep
/// cutoff moves an entry at most ~9% of the way to the bound.
/// LMR reduces a quiet one ply less when its child's static eval (our view)
/// is above alpha - this margin. Measured with a what-if sampler (ext-diag): a
/// reduced quiet that fails low but beats alpha at full depth is 6-10x more
/// likely when the move's static result is within 25 cp of alpha or above
/// (0.7-2.0%) than when it is 100+ cp below (0.005-0.1%).

/// Linear in depth: 82% of fail highs happen at depth 1-3, where 16 * d^2
/// gave 16..144 and barely trained the tables (search-diagnosis-2026-11-19).
fn history_bonus(depth: i32) -> i32 {
    (crate::tunables::history_bonus_mul() * depth).min(crate::tunables::history_bonus_max())
}

/// "Gravity" update: h += delta - h * |delta| / HISTORY_MAX. Large values
/// move less in their own direction and more against it, so entries
/// self-limit to [-HISTORY_MAX, HISTORY_MAX] without a hard clamp.
fn apply_gravity(h: &mut i16, delta: i32) {
    let delta = delta.clamp(-HISTORY_MAX, HISTORY_MAX);
    let v = *h as i32;
    // |v| <= HISTORY_MAX and |delta| <= HISTORY_MAX keep the result within
    // +-HISTORY_MAX, so the i16 store is exact.
    *h = (v + delta - v * delta.abs() / HISTORY_MAX) as i16;
}

/// Pawn-structure history slots (1.5 MB of i16).
pub(crate) const PAWN_HIST_SLOTS: usize = 1024;

/// The node's pawn-structure history slot, when either pawn-history weight
/// is on (`None` otherwise: the table is then neither read nor written).
#[inline]
fn pawn_slot(board: &Board) -> Option<usize> {
    if crate::tunables::pawn_hist_order_pct() == 0 && crate::tunables::pawn_hist_coupled_pct() == 0 {
        return None;
    }
    Some((corr_keys(&board.bb)[CK_PAWN] >> 54) as usize % PAWN_HIST_SLOTS)
}

#[inline]
fn pawn_history_score(engine: &EngineState, board: &Board, slot: Option<usize>, mv: Move) -> i32 {
    match (slot, board.squares[mv.from() as usize]) {
        (Some(s), Some(p)) => engine.pawn_history[s][crate::tt::piece_index(p)][mv.to() as usize] as i32,
        _ => 0,
    }
}

fn apply_pawn_history_delta(engine: &mut EngineState, board: &Board, slot: Option<usize>, mv: Move, delta: i32) {
    if let (Some(s), Some(p)) = (slot, board.squares[mv.from() as usize]) {
        apply_gravity(&mut engine.pawn_history[s][crate::tt::piece_index(p)][mv.to() as usize], delta);
    }
}

fn apply_history_delta(engine: &mut EngineState, side: Color, threats: u64, mv: Move, delta: i32) {
    let (tf, tt) = threat_slot(threats, mv);
    let h = &mut engine.history[color_index(side)][tf][tt][mv.from() as usize][mv.to() as usize];
    apply_gravity(h, delta);
}

fn apply_continuation_history_delta(
    engine: &mut EngineState,
    board: &Board,
    prev_move: Option<Move>,
    mv: Move,
    delta: i32,
) {
    let Some(row) = cont_row(board, prev_move) else {
        return;
    };
    let h = &mut engine.continuation_history[row][mover_kind(board, mv)][mv.to() as usize];
    apply_gravity(h, delta);
}

/// Capture-history slot of a capture: (moving kind, to, victim kind).
#[inline(always)]
fn capture_slot(board: &Board, mv: Move) -> (usize, usize, usize) {
    let mover = board.squares[mv.from() as usize]
        .map(|p| crate::bitboard::kind_index(p.kind))
        .unwrap_or(0);
    let victim = if mv.is_en_passant() {
        cold_path();
        0
    } else {
        board.squares[mv.to() as usize]
            .map(|p| crate::bitboard::kind_index(p.kind))
            .unwrap_or(0)
    };
    (mover, mv.to() as usize, victim)
}

fn capture_history_score(engine: &EngineState, side: Color, board: &Board, mv: Move) -> i32 {
    let (m, t, v) = capture_slot(board, mv);
    engine.capture_history[color_index(side)][m][t][v] as i32
}

fn apply_capture_history_delta(engine: &mut EngineState, side: Color, board: &Board, mv: Move, delta: i32) {
    let (m, t, v) = capture_slot(board, mv);
    apply_gravity(&mut engine.capture_history[color_index(side)][m][t][v], delta);
}

// Capture history counts tunables::capture_history_div() times less than one
// SEE unit in capture ordering (SEE is weighted 16 per centipawn, so at the
// default 8 the bound 16384 is worth ~128 cp of SEE). Capture SEE pruning
// shifts its threshold by capture history / tunables::capture_history_see_div():
// a losing capture that has often cut is kept to a deeper SEE loss, one that
// keeps failing is pruned sooner (at the default 64 the bound is worth 256 cp).

/// Non-pawn material of both sides (minor 3, rook 5, queen 9; 62 at the start)
/// against 40, held to 22 either way.
const FULL_SPAN: i32 = 22;
fn fullness(board: &Board) -> i32 {
    let count = |kind: usize| (board.bb.pieces[0][kind] | board.bb.pieces[1][kind]).count_ones() as i32;
    (3 * (count(1) + count(2)) + 5 * count(3) + 9 * count(4) - 40).clamp(-FULL_SPAN, FULL_SPAN)
}

/// `margin` with MarginFullPct % more on a full board and as much less on an empty one.
#[inline(always)]
fn by_fullness(margin: i32, full: i32) -> i32 {
    margin + margin * crate::tunables::margin_full_pct() * full / (100 * FULL_SPAN)
}

/// What late move reductions look at for one quiet move.
struct LateQuiet {
    /// Deep and late enough for the extra term.
    extra: bool,
    gives_check: bool,
    /// The refutation or history term, in 1/1024 ply.
    history: i32,
    cut_node: bool,
    pv_node: bool,
    /// The position was on the principal variation before (not a PV node now).
    was_pv: bool,
    improving: bool,
    /// The move's static result already reaches (nearly) alpha.
    near_alpha: bool,
}

impl LateQuiet {
    /// The reduction in 1/1024 ply: `base`, the table's value, and every term
    /// in the same unit. Rounded only by `whole_plies`.
    #[inline(always)]
    fn reduction(&self, base: i32, depth: i32, p: &SearchParams) -> i32 {
        use crate::tunables as t;
        let when = |on: bool, term: i32| if on { term } else { 0 };
        let mut r = base;
        r += when(self.extra, t::lmr_extra_1024());
        // Quiet checks are more forcing than ordinary quiets, so they are
        // reduced less rather than exempt.
        r -= when(self.gives_check, t::lmr_check_1024());
        r -= self.history;
        // Node type: expected cut nodes reduce more, PV nodes less.
        r += when(self.cut_node, p.lmr_cut_node_1024);
        r -= when(self.pv_node, p.lmr_pv_node_1024);
        r += when(
            !self.pv_node && !self.cut_node,
            t::lmr_all_node_slope_1024() * (depth - t::lmr_all_node_min_depth()).max(0),
        );
        r -= when(self.was_pv, t::tt_pv_lmr_1024());
        r += when(!self.improving, p.lmr_not_improving * t::LMR_ONE + t::lmr_not_improving_1024());
        // This is where a reduction hides a fail high.
        r -= when(self.near_alpha, t::lmr_child_eval_1024());
        r
    }
}

/// A reduction in 1/1024 ply as whole plies, leaving at least one ply to search
/// (`max(0)`: LmrMinDepth = 1 allows depth-1 nodes).
#[inline(always)]
fn whole_plies(r: i32, depth: i32) -> i32 {
    (r + crate::tunables::lmr_round_1024())
        .div_euclid(crate::tunables::LMR_ONE)
        .clamp(0, (depth - 2).max(0))
}

fn counter_move_for(engine: &EngineState, side: Color, prev_move: Option<Move>) -> Option<Move> {
    prev_move.and_then(|mv| engine.counter_moves[color_index(side)][mv.from() as usize][mv.to() as usize])
}

/// Tightens a static eval with the TT entry's score bound, if not a mate score
/// or a tablebase score that the fifty-move clock has overtaken.
fn tt_refine_eval(tt_entry: Option<crate::tt::TTEntry>, mut se: i32, ply: usize, clock: u32) -> i32 {
    let Some(entry) = tt_entry else { return se };
    let tt_score = score_from_tt(entry.score, ply);
    if tt_score.abs() < MATE_SCORE - 1000 && entry.fits_clock(clock) {
        match entry.bound {
            Bound::Lower => se = se.max(tt_score),
            Bound::Upper => se = se.min(tt_score),
            Bound::Exact => se = tt_score,
        }
    }
    se
}

struct PickerBufs {
    // Share the picker lifetime and allocation pool. Only prior moves
    // need a malus, so a cutoff move never enters either list.
    quiets_tried: Vec<Move>,
    captures_tried: Vec<Move>,
    good_captures: Vec<Scored>,
    bad_captures: Vec<Scored>,
    priority_quiets: QuietList,
    quiets: QuietList,
    /// Quiet moves in generation order, scored when the quiet stage starts.
    unscored_quiets: Vec<Move>,
}

impl PickerBufs {
    /// Empty lists with room for as many moves as the generator can write, so
    /// `push_either` never reallocates.
    fn new() -> Box<Self> {
        Box::new(Self {
            quiets_tried: Vec::with_capacity(PICK_CAP),
            captures_tried: Vec::with_capacity(PICK_CAP),
            good_captures: Vec::with_capacity(SCORED_CAP),
            bad_captures: Vec::with_capacity(SCORED_CAP),
            priority_quiets: QuietList::default(),
            quiets: QuietList::default(),
            unscored_quiets: Vec::with_capacity(PICK_CAP),
        })
    }

    /// Empty the move lists; they keep the room `new` made.
    #[inline(always)]
    fn clear(&mut self) {
        self.good_captures.clear();
        self.bad_captures.clear();
        self.priority_quiets.clear();
        self.quiets.clear();
        self.unscored_quiets.clear();
    }
}

/// Append `e0` to `v0` if `to0`, else `e1` to `v1`, without a branch on
/// `to0`: both values are written into spare capacity and only one length
/// moves. Same contents as the branchy push.
#[inline(always)]
fn push_either(v0: &mut Vec<Scored>, v1: &mut Vec<Scored>, to0: bool, e0: Scored, e1: Scored) {
    let (n0, n1) = (v0.len(), v1.len());
    assert!(n0 < v0.capacity() && n1 < v1.capacity());
    // SAFETY: both slots are inside the capacity (checked above), and the
    // lengths grow by exactly the one element written at the old end.
    unsafe {
        v0.as_mut_ptr().add(n0).write(e0);
        v1.as_mut_ptr().add(n1).write(e1);
        v0.set_len(n0 + to0 as usize);
        v1.set_len(n1 + !to0 as usize);
    }
}

thread_local! {
    /// Boxed, so taking and returning a set moves one pointer. Moving the
    /// seven `Vec` headers themselves reads back, with wide loads, lengths
    /// that were just written one by one, which stalls on the store buffer.
    static PICKER_BUF_POOL: std::cell::RefCell<Vec<Box<PickerBufs>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum Stage {
    Tt,
    GoodCapture,
    PriorityQuiet,
    Quiet,
    BadCapture,
}

struct MovePicker {
    tt_move: Option<Move>,
    tt_yielded: bool,
    /// Always initialised; taken only by `drop`, which returns it to the pool.
    bufs: std::mem::ManuallyDrop<Box<PickerBufs>>,
    /// Opponent attack mask the quiet history was read with (see `history_threats`).
    threats: u64,
    /// What `score_quiets` needs, from the node's start.
    maps: ThreatMaps,
    threatened: u64,
    killers: [Option<Move>; 2],
    counter_move: Option<Move>,
    prev_move: Option<Move>,
    /// Pawn-structure history slot (`pawn_slot`), None when that history is off.
    pawn_slot: Option<usize>,
}

impl Drop for MovePicker {
    fn drop(&mut self) {
        // SAFETY: `bufs` is initialised by `new`, taken only here, and not
        // used after `drop` (its `ManuallyDrop` glue does nothing).
        let bufs = unsafe { std::mem::ManuallyDrop::take(&mut self.bufs) };
        PICKER_BUF_POOL.with(|pool| pool.borrow_mut().push(bufs));
    }
}

impl MovePicker {
    /// A picker over the moves the caller generated into `moves`: all of them,
    /// with the node's `node_threat_maps`, or captures only (`None`). Only the
    /// tactical ones are left there. The picker is returned by value, not as an
    /// `Option`, so that it is built where it stays: moving it out of an `Option` reads
    /// fields that were just written one by one back with wide loads, which
    /// stalls on the store buffer.
    fn new(
        board: &Board,
        engine: &EngineState,
        tt_move: Option<Move>,
        counter_move: Option<Move>,
        prev_move: Option<Move>,
        killers: &[Option<Move>; 2],
        pawn_slot: Option<usize>,
        maps: Option<ThreatMaps>,
        moves: &mut Vec<Move>,
    ) -> Self {
        let captures_only = maps.is_none();
        let maps = maps.unwrap_or_default();
        let params = &engine.search_params;
        let mut bufs = PICKER_BUF_POOL
            .with(|pool| pool.borrow_mut().pop())
            .unwrap_or_else(PickerBufs::new);
        bufs.clear();

        let side = board.side_to_move;
        let threats = history_threats(&maps, params);
        let escape = params.threat_escape_bonus;
        let threatened = threatened_pieces(board, &maps, escape);
        let mut picker = Self {
            tt_move: None,
            tt_yielded: false,
            bufs: std::mem::ManuallyDrop::new(bufs),
            threats,
            maps,
            threatened,
            killers: *killers,
            counter_move,
            prev_move,
            pawn_slot,
        };

        let b = &mut **picker.bufs;
        // Captures and queen promotions stay in `moves`, ordinary quiets
        // go to their own list, both in generation order.
        let them = board.bb.occ[color_index(side.opposite())];
        if crate::emit::split_tactical(moves, &mut b.unscored_quiets, them, tt_move) {
            picker.tt_move = tt_move;
        }
        // Per mover, the victims a capture-only node need not look at: with a
        // pawn guarding a victim worth over a pawn less than the mover, the
        // exchange loses whatever follows.
        let mut lost = [0u64; 8];
        if captures_only {
            let guarded = crate::movegen::pawn_attacks(board, side.opposite());
            let v = &board.bb.pieces[color_index(side.opposite())];
            lost[1] = guarded & v[0];
            lost[2] = lost[1];
            lost[3] = guarded & (v[0] | v[1] | v[2]);
            lost[4] = guarded & (v[0] | v[1] | v[2] | v[3]);
        }
        for mv in moves.iter().copied() {
            if (lost[mover_kind(board, mv)] >> mv.to()) & 1 != 0 {
                debug_assert!(see(board, mv) < 0);
                continue;
            }
            // Queen promotions are tactical: ordered (and pruned) with the
            // captures by SEE, never treated as quiets.
            let see_score = see(board, mv);
            // Both capture-only callers discard the entire losing stage.
            // TT moves above still use the caller's own SEE threshold.
            if captures_only && see_score < 0 {
                continue;
            }
            let history = if captures_only { 0 } else { capture_history_score(engine, side, board, mv) };
            let mut score = capture_stage_score_from_see(board, mv, see_score) + history / crate::tunables::capture_history_div();
            if see_score >= 0 {
                score += history * crate::tunables::capture_history_win_mul();
            }
            let e = Scored::new(mv, score);
            push_either(&mut b.good_captures, &mut b.bad_captures, see_score >= 0, e, e);
        }

        picker
    }

    /// Score the quiet moves with the history as it is now (after the
    /// earlier stages' searches). The scores are `quiet_stage_score` /
    /// `is_priority_quiet` with each history table read once per move.
    /// Out of line: most calls of `next` do not come here.
    #[inline(never)]
    fn score_quiets(&mut self, board: &Board, engine: &EngineState) {
        self.score_quiets_with(board, engine, Kernel::best());
    }

    /// `score_quiets` with the given kernel (a scalar one for pawn history).
    #[inline(always)]
    fn score_quiets_with(&mut self, board: &Board, engine: &EngineState, kernel: Kernel) {
        #[cfg(not(target_arch = "x86_64"))]
        let _ = kernel;
        let side = board.side_to_move;
        let (threats, maps, threatened) = (self.threats, &self.maps, self.threatened);
        let escape = engine.search_params.threat_escape_bonus;
        let (killers, counter_move, pawn_slot) = (self.killers, self.counter_move, self.pawn_slot);
        let side_hist = &engine.history[color_index(side)];
        let row = cont_row(board, self.prev_move);
        // Squares a lesser enemy piece attacks, by mover (none for pawns and
        // the king; `threatened` holds none of those either).
        let lesser = [0, maps.pawn, maps.pawn, maps.minor, maps.rook, 0, 0, 0];
        let PickerBufs { priority_quiets, quiets, unscored_quiets, .. } = &mut **self.bufs;
        #[cfg(target_arch = "x86_64")]
        if pawn_slot.is_none() && kernel != Kernel::Scalar {
            // What the scalar loop below adds for promotions and castling.
            let value = |kind| piece_value(kind) - piece_value(PieceType::Pawn);
            let plain = -piece_value(PieceType::Pawn);
            let raw = |m: Option<Move>| m.map_or(0, Move::raw);
            let inputs = QuietInputs {
                hist: side_hist,
                cont: row.map(|r| (&engine.continuation_history, r)),
                pieces: &board.bb.pieces[color_index(side)],
                threats,
                threatened,
                lesser,
                escape,
                refutations: [(raw(killers[0]), 30_000), (raw(counter_move), 20_000), (raw(killers[1]), 10_000)],
                kind_bonus: [plain, value(PieceType::Knight), value(PieceType::Bishop), value(PieceType::Rook), value(PieceType::Queen), plain, plain + 10, plain],
            };
            // SAFETY: `vector_lists` covers the features, and quiets are moves
            // of the side to move's pieces.
            match kernel {
                Kernel::Avx512 => unsafe { crate::picklist::avx512::score(&inputs, unscored_quiets, priority_quiets, quiets) },
                #[cfg(target_feature = "avx2")]
                Kernel::Avx2 => crate::picklist::avx2::score(&inputs, unscored_quiets, priority_quiets, quiets),
                Kernel::Scalar => unreachable!(),
            }
            unscored_quiets.clear();
            return;
        }
        // No previous move: a row of zeros, so that the loop need not ask.
        let cont_row = row.map_or(&crate::picklist::NO_ROW, |r| &engine.continuation_history[r]);
        // Off by default, which the compiler then knows.
        let pawn_history = crate::tunables::pawn_hist_order_pct() != 0 && pawn_slot.is_some();
        let lists = [&mut *priority_quiets, &mut *quiets];
        let mut n = [0usize; 2];
        for mv in unscored_quiets.drain(..) {
            let (from, to, kind) = (mv.from() as usize, mv.to() as usize, mover_kind(board, mv));
            let (tf, tt) = threat_slot(threats, mv);
            let h = side_hist[tf][tt][from][to] as i32;
            let ch = cont_row[kind][to] as i32;
            let is_k0 = Some(mv) == killers[0];
            let is_k1 = Some(mv) == killers[1];
            let is_counter = Some(mv) == counter_move;
            // A pawn less for all but promotions: it matters in `score.max(h)`.
            let mut score = h + ch - piece_value(PieceType::Pawn);
            if pawn_history {
                score += pawn_history_score(engine, board, pawn_slot, mv) * crate::tunables::pawn_hist_order_pct() / 100;
            }
            let refutation = is_k0 | is_k1 | is_counter;
            // One rarely taken branch for everything that is not an ordinary move.
            if refutation | (mv.raw() & 0x7000 != 0) {
                cold_path();
                if is_k0 {
                    score += 30_000;
                } else if is_counter {
                    score += 20_000;
                } else if is_k1 {
                    score += 10_000;
                }
                if mv.is_castle() {
                    score += 10;
                }
                score += mv.promotion().map_or(0, piece_value);
            }
            // As `threat_escape_bonus`, without a branch.
            let esc = escape * ((threatened >> from) & !(lesser[kind] >> to) & 1) as i32;
            debug_assert_eq!(esc, threat_escape_bonus(board, maps, threatened, mv, escape));
            let priority = refutation | (h > 0) | (ch > 0);
            // The list is an index, not a branch.
            let list = !priority as usize;
            lists[list].put(n[list], mv, if priority { score } else { score.max(h) } + esc);
            n[list] += 1;
        }
        lists[0].set_len(n[0]);
        lists[1].set_len(n[1]);
    }

    /// The next move comes from quiets that have not been scored yet.
    #[inline(always)]
    fn quiets_next(&self) -> bool {
        self.tt_yielded && self.bufs.good_captures.is_empty() && !self.bufs.unscored_quiets.is_empty()
    }

    /// Drop the scored quiets for which `keep` is false. The kept ones come
    /// out in the same order as before: by score, and a list whose kept
    /// moves tie (where the order depends on list positions) is left whole.
    fn retain_quiets(&mut self, mut keep: impl FnMut(Move) -> bool) {
        let b = &mut **self.bufs;
        for list in [&mut b.priority_quiets, &mut b.quiets] {
            let mut kept = 0;
            let mut order = [0u8; PICK_CAP];
            for i in 0..list.len() {
                if keep(list.mv(i)) {
                    order[kept] = i as u8;
                    kept += 1;
                }
            }
            let kept = &order[..kept];
            let tie = kept.iter().enumerate().any(|(n, &a)| {
                kept[..n].iter().any(|&b| list.score(a as usize) == list.score(b as usize))
            });
            if !tie {
                for (n, &i) in kept.iter().enumerate() {
                    list.put(n, list.mv(i as usize), list.score(i as usize));
                }
                list.set_len(kept.len());
            }
        }
    }

    /// The quiet that follows a move of the quiet stage `stage`, unless the
    /// lists change first: good enough to prefetch for.
    #[inline(always)]
    fn peek(&mut self, stage: Stage) -> Option<Move> {
        let b = &mut **self.bufs;
        match stage {
            Stage::PriorityQuiet => b.priority_quiets.peek().or_else(|| b.quiets.peek()),
            Stage::Quiet => b.quiets.peek(),
            _ => None,
        }
    }

    fn next(&mut self, board: &Board, engine: &EngineState) -> Option<(Move, Stage)> {
        if !self.tt_yielded {
            self.tt_yielded = true;
            if let Some(mv) = self.tt_move {
                return Some((mv, Stage::Tt));
            }
        }

        if let Some(mv) = take_best(&mut self.bufs.good_captures) {
            return Some((mv, Stage::GoodCapture));
        }
        if !self.bufs.unscored_quiets.is_empty() {
            self.score_quiets(board, engine);
        }
        self.bufs.priority_quiets.take_best()
            .map(|mv| (mv, Stage::PriorityQuiet))
            .or_else(|| self.bufs.quiets.take_best().map(|mv| (mv, Stage::Quiet)))
            .or_else(|| {
                take_best(&mut self.bufs.bad_captures).map(|mv| (mv, Stage::BadCapture))
            })
    }
}

/// The prefetch key includes side, old EP, ordinary piece movement
/// and destination captures. Recompute only for other board changes.
#[inline(always)]
fn prefetched_child_key(early: u64, key: u64, board: &Board, mv: Move, undo: Undo, engine: &EngineState) -> u64 {
    if mv.is_castle() || mv.is_en_passant() || mv.promotion().is_some()
        || board.en_passant.is_some() || board.castling != undo.castling
    {
        cold_path();
        let exact = child_hash(key, board, mv, undo, &engine.zobrist);
        engine.tt.prefetch(exact);
        engine.eval_cache.prefetch(exact);
        exact
    } else {
        debug_assert_eq!(early, child_hash(key, board, mv, undo, &engine.zobrist));
        early
    }
}

/// Start loading the table entries of the position after `mv`, which need not
/// be made (nor be legal). Returns the key they are requested for.
#[inline(always)]
fn prefetch_child(key: u64, board: &Board, mv: Move, engine: &EngineState) -> u64 {
    let child = approx_child_hash(key, board, mv, &engine.zobrist);
    engine.tt.prefetch(child);
    engine.eval_cache.prefetch(child);
    child
}

/// Start loading the table entries behind all good captures of a new picker:
/// there are few, and most of them are searched unless the first cuts off.
/// Only on CPUs that can have many loads under way (see the quiets' prefetch
/// in `negamax_body`).
#[inline(always)]
fn prefetch_captures(key: u64, board: &Board, picker: &MovePicker, engine: &EngineState) {
    if cfg!(target_vendor = "apple") || crate::emit::vector_lists() {
        for e in &picker.bufs.good_captures {
            prefetch_child(key, board, e.mv(), engine);
        }
    }
}

#[cfg(feature = "limit")]
#[path = "limit.rs"]
pub(crate) mod limit;
#[path = "guide.rs"]
pub(crate) mod guide;
#[path = "late.rs"]
pub(crate) mod late;
#[path = "survive.rs"]
pub(crate) mod survive;

const DARK_SQUARES: u64 = 0x55AA_55AA_55AA_55AA;

/// Score of a node whose halfmove clock reached 100: a draw, unless the move
/// that got here mated, which takes precedence over the 50-move rule. Rare
/// enough that the move generation only runs when in check.
#[cold]
fn fifty_move_score(board: &mut Board, ply: usize) -> i32 {
    if board.is_in_check(board.side_to_move) {
        let mut moves = Vec::new();
        board.generate_legal_moves(false, &mut moves);
        if moves.is_empty() {
            return -MATE_SCORE + ply as i32;
        }
    }
    0
}

/// Positions with no winning play against any defence: K vs K, KN vs K,
/// KB vs K, KNN vs K, and kings plus up to four bishops on one square colour.
/// KNN vs K can still contain a mate on the board: score it with
/// `insufficient_material_score`. The leading popcount check rejects nearly
/// every node immediately.
#[inline]
pub(crate) fn is_insufficient_material(board: &Board) -> bool {
    let bb = &board.bb;
    let all = bb.occ_all();
    if all.count_ones() > 6 {
        return false;
    }
    let p = &bb.pieces;
    let heavy_or_pawns = p[0][0] | p[1][0] | p[0][3] | p[1][3] | p[0][4] | p[1][4];
    if heavy_or_pawns != 0 {
        return false;
    }
    let knights = p[0][1] | p[1][1];
    let bishops = p[0][2] | p[1][2];
    let minors = knights | bishops;
    match minors.count_ones() {
        0 | 1 => true,
        _ => {
            if knights == 0 {
                // Bishops only: dead draw if all share a square colour.
                bishops & DARK_SQUARES == 0 || bishops & !DARK_SQUARES == 0
            } else {
                // KNN vs K: exactly two knights, both owned by one side.
                bishops == 0
                    && knights.count_ones() == 2
                    && (p[0][1] == 0 || p[1][1] == 0)
            }
        }
    }
}

/// Exact score of a position `is_insufficient_material` accepts. Two knights
/// cannot force mate, but the bare king may already be mated or have walked
/// into mate in one. Every other KNN vs K position is a draw.
#[cold]
#[inline(never)]
fn insufficient_material_score(board: &mut Board, ply: usize) -> i32 {
    if (board.bb.pieces[0][1] | board.bb.pieces[1][1]).count_ones() == 2 {
        two_knights_score(board, ply)
    } else {
        0
    }
}

fn two_knights_score(board: &mut Board, ply: usize) -> i32 {
    let stm = board.side_to_move;
    let mut moves = Vec::with_capacity(32);
    board.generate_legal_moves(false, &mut moves);
    if moves.is_empty() {
        return if board.is_in_check(stm) { -MATE_SCORE + ply as i32 } else { 0 };
    }
    if board.bb.pieces[color_index(stm)][1] == 0 {
        return 0;
    }
    let mut replies = Vec::with_capacity(8);
    for mv in moves {
        let undo = board.make_move(mv);
        let mut mate = board.is_in_check(board.side_to_move);
        if mate {
            board.generate_legal_moves(false, &mut replies);
            mate = replies.is_empty();
        }
        board.undo_move(mv, undo);
        if mate {
            return MATE_SCORE - ply as i32 - 1;
        }
    }
    0
}

pub(crate) fn is_repetition(rep_stack: &[u64], key: u64, halfmove_clock: u32) -> bool {
    if rep_stack.len() < 3 || halfmove_clock < 4 {
        return false;
    }

    let mut idx = rep_stack.len() - 3;
    let mut remaining = halfmove_clock as usize;
    loop {
        if rep_stack[idx] == key {
            cold_path();
            return true;
        }
        if idx < 2 || remaining < 2 {
            break;
        }
        idx -= 2;
        remaining -= 2;
    }
    false
}

/// The side to move can play a reversible move back into a position that
/// `is_repetition` would score as a draw (see `cycle.rs`). The scan stops at
/// the last null move on the path.
#[inline]
fn upcoming_repetition(board: &Board, rep_stack: &[u64], key: u64, search: &Search, ply: usize) -> bool {
    let max_back = rep_stack.len() - 1 - search.null_idx;
    crate::cycle::upcoming_repetition(board, rep_stack, key, max_back)
        // Quiescence has no ply cap, so `ply` can pass the end of the array.
        && search.excluded.get(ply).copied().flatten()
            .is_none_or(|mv| crate::cycle::upcoming_repetition_except(board, rep_stack, key, max_back, mv))
}

pub(crate) fn handle_go(cmd: &str, board: &mut Board, engine: &mut EngineState) -> Option<String> {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    let mut depth: Option<i32> = None;
    let mut movetime: Option<u64> = None;
    let mut wtime: Option<u64> = None;
    let mut btime: Option<u64> = None;
    let mut winc: u64 = 0;
    let mut binc: u64 = 0;
    let mut movestogo: Option<u64> = None;
    let mut node_limit: Option<u64> = None;
    let mut infinite = false;
    let mut search_moves = None::<Vec<&str>>;

    let mut i = 1;
    while i < tokens.len() {
        match tokens[i] {
            "depth" if i + 1 < tokens.len() => {
                depth = Some(tokens[i + 1].parse().unwrap_or(8));
                i += 2;
            }
            "movetime" if i + 1 < tokens.len() => {
                movetime = Some(tokens[i + 1].parse().unwrap_or(0));
                i += 2;
            }
            "wtime" if i + 1 < tokens.len() => {
                wtime = Some(tokens[i + 1].parse().unwrap_or(0));
                i += 2;
            }
            "btime" if i + 1 < tokens.len() => {
                btime = Some(tokens[i + 1].parse().unwrap_or(0));
                i += 2;
            }
            "winc" if i + 1 < tokens.len() => {
                winc = tokens[i + 1].parse().unwrap_or(0);
                i += 2;
            }
            "binc" if i + 1 < tokens.len() => {
                binc = tokens[i + 1].parse().unwrap_or(0);
                i += 2;
            }
            "movestogo" if i + 1 < tokens.len() => {
                movestogo = tokens[i + 1].parse().ok();
                i += 2;
            }
            "nodes" if i + 1 < tokens.len() => {
                node_limit = tokens[i + 1].parse().ok();
                i += 2;
            }
            "infinite" => {
                infinite = true;
                i += 1;
            }
            "searchmoves" => {
                i += 1;
                let start = i;
                while i < tokens.len()
                    && !matches!(tokens[i],
                        "searchmoves" | "ponder" | "wtime" | "btime" | "winc" | "binc"
                        | "movestogo" | "depth" | "nodes" | "mate" | "movetime" | "infinite")
                {
                    i += 1;
                }
                search_moves.get_or_insert_with(Vec::new).extend_from_slice(&tokens[start..i]);
            }
            _ => i += 1,
        }
    }

    if engine.own_book && !infinite && search_moves.is_none() {
        if let Some(book) = try_book_move(board, engine) {
            return Some(book);
        }
    }
    // Refresh the NNUE accumulators for this search or detach them for HCE.
    board.attach_nnue(engine.active_net());

    // Timed and infinite searches deepen until stopped; a bare `go` keeps the old fixed depth.
    let timed = movetime.is_some() || wtime.is_some() || btime.is_some() || node_limit.is_some();
    let depth_given = depth.is_some();
    let depth = depth.unwrap_or(if timed || infinite { MAX_SEARCH_DEPTH } else { 8 });

    let (time_left, inc, opponent_time, opponent_inc) = match board.side_to_move {
        Color::White => (wtime, winc, btime, binc),
        Color::Black => (btime, binc, wtime, winc),
    };
    // soft_ms is checked between iterations; the deadline aborts mid-iteration.
    let (soft_ms, deadline) = if infinite {
        (None, None)
    } else if let Some(ms) = movetime {
        let ms = ms.saturating_sub(engine.move_overhead).max(1);
        (None, Some(Instant::now() + Duration::from_millis(ms)))
    } else if let Some(t) = time_left {
        let (soft, hard) = clock_limits(
            t,
            inc,
            movestogo,
            engine.move_overhead,
            engine.search_params.tm_base_pct,
            opponent_time.map(|ms| (ms, opponent_inc)),
            engine.search_params.tm_opponent_clock_pct,
        );
        (Some(soft), Some(Instant::now() + Duration::from_millis(hard)))
    } else {
        (None, None)
    };

    engine.prepare_for_search();
    #[cfg(feature = "limit")]
    limit::start(engine);

    let start = Instant::now();
    let mut search = Search::new(deadline);
    search.node_limit = node_limit.unwrap_or(u64::MAX);
    search.stop_on_input_close = infinite;
    let mut best_score = -INF;

    let mut root_moves = Vec::new();
    board.generate_legal_moves(false, &mut root_moves);
    if let Some(allowed) = search_moves {
        let full_count = root_moves.len();
        root_moves.retain(|&mv| allowed.contains(&move_to_uci(mv).as_str()));
        search.restricted_root = root_moves.len() != full_count;
    }
    if root_moves.is_empty() {
        if infinite {
            wait_for_infinite_stop();
        }
        return None;
    }
    // Clock management proper: fixed depth, node, movetime and infinite
    // searches (bench, datagen) are left alone by the two rules below.
    let on_clock = soft_ms.is_some() && !depth_given && node_limit.is_none();
    let mut soft_ms = soft_ms;
    let mut root_tables = None;
    if let Some(tb) = engine.syzygy.as_ref().filter(|_| syzygy::piece_count(board) <= engine.syzygy_probe_limit) {
        let h = board_hash(board, &engine.zobrist);
        let repeated = engine.position_history.iter().filter(|&&x| x == h).count() >= 2;
        root_tables = syzygy::filter_root_moves(tb, board, &mut root_moves, repeated).filter(|_| on_clock);
    }
    // The tables have settled the result: think briefly, and stop inside a
    // depth too.
    if let (Some(tables), Some(soft)) = (&root_tables, soft_ms) {
        let budget = tables_budget(soft, tables.won);
        soft_ms = Some(budget);
        let limit = Instant::now() + Duration::from_millis(budget);
        search.deadline = Some(search.deadline.map_or(limit, |dl| dl.min(limit)));
    }
    // A forced reply needs no thinking time: under clock management, search
    // one ply (so a score and PV are still reported) and play it.
    let depth = if root_moves.len() == 1 && on_clock {
        1
    } else {
        depth
    };

    let hash = board_hash(board, &engine.zobrist);
    let tt_root_move = engine.tt.probe(hash).and_then(|e| e.best);
    let mut rep_stack = if engine.position_history.last().copied() == Some(hash) {
        engine.position_history.clone()
    } else {
        vec![hash]
    };
    order_moves(
        board,
        engine,
        &mut root_moves,
        tt_root_move,
        None,
        None,
        &search.killers[0],
        &engine.history,
    );

    if let Some(entry) = engine.tt.probe(hash) {
        if let Some(best) = entry.best {
            if let Some(pos) = root_moves.iter().position(|m| *m == best) {
                root_moves.swap(0, pos);
            }
        }
    }
    let mut best_move = Some(root_moves[0]);
    let mut stable_iterations = 0usize;
    let mut completed_depth = 0i32;
    let mut reported_nodes = 0;

    // Lazy SMP: with Threads > 1, helper threads run their own iterative
    // deepening from the root on the shared TT until this (main) thread's
    // search ends. The main thread alone manages time and picks the move.
    let threaded = engine.threads > 1;
    let mut helpers = Vec::new();
    let mut helper_inputs = Vec::new();
    if threaded {
        // `go nodes` limits the total over all threads.
        search.smp = Some(Arc::new(SmpShared::new(search.node_limit)));
        helpers = take_helpers(engine);
        helper_inputs = helpers
            .iter_mut()
            .map(|h| (board.clone_with_net_state(h.net_state.take()), rep_stack.clone(), root_moves.clone()))
            .collect();
    }
    let smp = search.smp.clone();
    let restricted_root = search.restricted_root;

    let mut run_main = || {
        for d in 1..=depth.max(1) {
            if search.should_stop() {
                break;
            }

            let (score, mv, completed) =
                aspiration_search(board, d, best_score, hash, &mut search, engine, &mut root_moves, &mut rep_stack);
            if !completed {
                break;
            }

            let prev_score = best_score;
            best_score = score;
            if mv.is_some() && mv != best_move {
                stable_iterations = 0;
            } else {
                stable_iterations += 1;
            }
            if let Some(m) = mv {
                best_move = Some(m);
                if let Some(pos) = root_moves.iter().position(|x| *x == m) {
                    root_moves.swap(0, pos);
                }
            }

            completed_depth = d;
            if let Some(smp) = &search.smp {
                smp.main_depth.store(d, Ordering::Relaxed);
            }
            let elapsed = start.elapsed().as_millis() as u64;
            let nodes = search.total_nodes();
            if !QUIET_SEARCH.with(|q| q.get()) {
                print_info(d, best_score, nodes, elapsed, best_move);
                reported_nodes = nodes;
            }
            if nodes >= SOFT_NODE_LIMIT.with(|s| s.get()) {
                break;
            }

            if let Some(soft) = soft_ms {
                let scale = STABILITY_SCALE[stable_iterations.min(STABILITY_SCALE.len() - 1)];
                let mut target = soft * scale / 100;
                if d >= 4 && best_score < prev_score - crate::tunables::score_drop_margin() {
                    target = target * crate::tunables::score_drop_extend_pct() as u64 / 100;
                }
                // Node fractions are the main thread's own: it searches the
                // whole tree whatever the helpers do.
                if d >= NODE_TM_MIN_DEPTH && search.nodes > 0 {
                    if let Some(m) = best_move {
                        let params = &engine.search_params;
                        let frac = search.root_nodes[root_node_index(m)] * 100 / search.nodes;
                        let pct = params.node_tm_base.saturating_sub(frac) * params.node_tm_scale / 100;
                        target = target * pct / 100;
                    }
                }
                if elapsed >= target {
                    break;
                }
            }
        }

    };

    if let Some(smp) = &smp {
        thread::scope(|scope| {
            for (i, (h, (mut b, rs, rm))) in helpers.iter_mut().zip(helper_inputs).enumerate() {
                let smp = smp.clone();
                thread::Builder::new()
                    .name(format!("helper{}", i + 1))
                    .stack_size(8 * 1024 * 1024)
                    .spawn_scoped(scope, move || {
                        helper_search(&mut b, h, rs, rm, depth, hash, smp, i + 1, restricted_root);
                        h.net_state = b.nnue.take();
                    })
                    .expect("spawn a search thread");
            }
            run_main();
            // The scope then joins the helpers; each sees this within 2048
            // of its own nodes.
            smp.stop.store(true, Ordering::Relaxed);
        });
        engine.helpers = helpers;
    } else {
        run_main();
    }
    // Exact: every helper has added its last nodes before the join returned.
    engine.last_search_nodes = search.total_nodes();
    // Include unfinished iterations and the helpers' final batches. A separate
    // line without depth keeps the completed-depth curve and PV intact.
    if engine.last_search_nodes != reported_nodes
        && ACTIVE_GO.load(Ordering::Relaxed) != 0
        && !QUIET_SEARCH.with(|q| q.get())
    {
        let elapsed = start.elapsed();
        let nodes = engine.last_search_nodes;
        let nps = u128::from(nodes) * 1_000_000_000 / elapsed.as_nanos().max(1);
        println!("info nodes {nodes} time {} nps {nps}", elapsed.as_millis());
    }
    // A won root the search found no mate in: play the tables' way forward
    // rather than one of many moves that merely keep the win.
    if let Some(tables) = root_tables.filter(|t| t.won && best_score < MATE_SCORE - MAX_PLY as i32) {
        best_move = tables.progress_move(best_move, |mv| allows_threefold(board, engine, hash, mv));
    }
    // Wait after reporting the elapsed search time. The GUI may leave a
    // depth-limited infinite search idle before sending stop.
    if infinite {
        wait_for_infinite_stop();
    }
    #[cfg(feature = "limit")]
    limit::finish(engine);
    survive::report();
    LAST_SEARCH_SCORE.with(|s| s.set(best_score));
    LAST_SEARCH_DEPTH.with(|s| s.set(completed_depth));
    best_move.map(move_to_uci)
}

/// One iteration at depth `d` with an aspiration window around the previous
/// iteration's score, widened and re-searched on a fail high or low.
fn aspiration_search(
    board: &mut Board,
    d: i32,
    prev_score: i32,
    hash: u64,
    search: &mut Search,
    engine: &mut EngineState,
    root_moves: &mut Vec<Move>,
    rep_stack: &mut Vec<u64>,
) -> (i32, Option<Move>, bool) {
    let mut alpha = -INF;
    let mut beta = INF;
    // `prev_score > -INF`: a Lazy SMP helper whose first iteration starts at
    // depth >= 4 (the main thread already passed depth 3) has no score yet;
    // a window around -INF would take ~16k trivial fail-high re-searches,
    // 60 cp at a time, to climb back to real scores.
    if d >= 4 && prev_score > -INF {
        alpha = prev_score - crate::tunables::aspiration_window();
        beta = prev_score + crate::tunables::aspiration_window();
    }
    // Widening step per fail; it grows by AspirationWidenGrowthPct % per fail
    // (default 0: linear widening, the original rule).
    let mut widen = crate::tunables::aspiration_window() * crate::tunables::aspiration_widen_mul();
    let mut fails = 0;
    loop {
        let result = search_root(board, d, alpha, beta, hash, search, engine, root_moves, rep_stack);
        if !result.2 || d < 4 {
            return result;
        }
        let failed_low = result.0 <= alpha;
        if !failed_low && result.0 < beta {
            return result;
        }
        fails += 1;
        if failed_low {
            alpha = -widened_edge(-alpha, -result.0, widen, fails);
        } else {
            beta = widened_edge(beta, result.0, widen, fails);
        }
        widen = (widen + widen * crate::tunables::aspiration_widen_growth_pct() / 100).min(INF);
    }
}

/// Scores from here on come from a tablebase or a mate, also after a pruning
/// margin was taken off (24,387 for a tablebase win was seen). The net's own
/// scores end at 20,000.
const DECIDED_SCORE: i32 = 22_500;

/// Safety stop: a mate found by the null move comes back cut to the window
/// edge, so the score does not always tell how far away the result lies.
const ASPIRATION_STEP_FAILS: u32 = 40;

/// The new place of a window edge that `score` failed (written for the upper
/// edge; the lower one passes negated values). Ordinary scores move it by
/// `step`. A decided score lies thousands of points from an ordinary edge:
/// stepping there took hundreds of searches, so the side opens at once.
fn widened_edge(edge: i32, score: i32, step: i32, fails: u32) -> i32 {
    if score >= DECIDED_SCORE || edge.abs() >= DECIDED_SCORE || fails > ASPIRATION_STEP_FAILS {
        INF
    } else {
        (edge + step).min(INF)
    }
}

/// The helpers for a multi-threaded search, made on first use and kept
/// across searches (their history carries over like the main thread's).
/// Kept out of line: a new helper passes a multi-MB `EngineState` through
/// the stack, and inlined into `handle_go` that made every search
/// (single-threaded ones included) probe a large stack frame on entry.
#[inline(never)]
#[cold]
fn take_helpers(engine: &mut EngineState) -> Vec<crate::hugebox::HugeBox<EngineState>> {
    let mut helpers = std::mem::take(&mut engine.helpers);
    let want = engine.threads - 1;
    helpers.truncate(want);
    while helpers.len() < want {
        helpers.push(crate::hugebox::HugeBox::new(engine.helper_clone()));
    }
    for h in helpers.iter_mut() {
        engine.sync_helper(h);
    }
    helpers
}

/// A Lazy SMP helper: iterative deepening from the root on the shared TT,
/// with its own history, killers and eval cache, until the main thread
/// stops it. Its results reach the main thread only through the TT.
/// Helpers keep level with the main thread: each iteration starts above
/// the main thread's last completed depth, odd-numbered helpers one ply
/// further ahead, so the threads spread over two depths instead of all
/// repeating the same one.
fn helper_search(
    board: &mut Board,
    engine: &mut EngineState,
    mut rep_stack: Vec<u64>,
    mut root_moves: Vec<Move>,
    max_depth: i32,
    hash: u64,
    smp: Arc<SmpShared>,
    idx: usize,
    restricted_root: bool,
) {
    engine.tick_history_decay();
    let mut search = Search::new(None);
    search.restricted_root = restricted_root;
    search.smp = Some(smp.clone());
    let mut best_score = -INF;
    let mut last_depth = 0i32;
    loop {
        let main_depth = smp.main_depth.load(Ordering::Relaxed);
        let d = (last_depth + 1).max(main_depth + 1 + (idx & 1) as i32);
        if d > max_depth.max(1) || search.should_stop() {
            break;
        }
        let (score, mv, completed) =
            aspiration_search(board, d, best_score, hash, &mut search, engine, &mut root_moves, &mut rep_stack);
        if !completed {
            break;
        }
        best_score = score;
        last_depth = d;
        if let Some(m) = mv {
            if let Some(pos) = root_moves.iter().position(|x| *x == m) {
                root_moves.swap(0, pos);
            }
        }
    }
    search.flush_nodes();
}

fn root_node_index(mv: Move) -> usize {
    mv.from() as usize * 64 + mv.to() as usize
}

/// Time in ms for a move whose result the tables have settled, given the
/// normal soft target: enough to look for a mate, and twice that to set
/// problems in a drawn or lost position, where the opponent can still err.
fn tables_budget(soft: u64, won: bool) -> u64 {
    let (share, cap) = if won { (8, 1000) } else { (4, 2000) };
    (soft / share).clamp(10, cap).min(soft)
}

/// Whether `mv` reaches a position seen twice before in the game, or lets the
/// opponent's reply reach one.
fn allows_threefold(board: &mut Board, engine: &EngineState, key: u64, mv: Move) -> bool {
    let seen_twice = |k: u64| engine.position_history.iter().filter(|&&x| x == k).count() >= 2;
    let undo = board.make_move(mv);
    let child = child_hash(key, board, mv, undo, &engine.zobrist);
    let mut replies = Vec::new();
    board.generate_legal_moves(false, &mut replies);
    let found = seen_twice(child)
        || replies.into_iter().any(|reply| {
            let undo = board.make_move(reply);
            let k = child_hash(child, board, reply, undo, &engine.zobrist);
            board.undo_move(reply, undo);
            seen_twice(k)
        });
    board.undo_move(mv, undo);
    found
}

/// Soft target and hard limit in ms for a clock search. The soft target is
/// time/movestogo plus the whole increment, scaled by `base_pct` percent
/// (TmBasePct); the hard limit allows a few times that but never more than
/// 4/5 of the usable clock.
///
/// TmBasePct went from 100 to 107 before the 24 Dec tune: the ladder analysis of 2026-12-10 (1760 games,
/// 120+1) found our total think time per game 3-5% below the opponents'
/// (145-170 s vs 147-178 s), and we finish long games with 14.6 s left vs
/// their 10.7 s, with no time losses. 100 = the old allocation.
fn clock_limits(
    time_left: u64,
    inc: u64,
    movestogo: Option<u64>,
    overhead: u64,
    base_pct: u64,
    opponent_clock: Option<(u64, u64)>,
    opponent_clock_pct: i32,
) -> (u64, u64) {
    let usable = time_left.saturating_sub(overhead).max(1);
    // A GUI-sent movestogo is used as given (capped so a silly value can't
    // starve a move); only sudden death falls back to the default estimate.
    let mtg = movestogo.map_or(DEFAULT_MOVES_TO_GO, |m| m.clamp(1, MAX_MOVES_TO_GO));
    let cap = if mtg == 1 { usable * 4 / 5 } else { usable / 2 };
    let soft = ((usable / mtg + inc) * base_pct / 100).min(cap).max(1);
    let hard = (soft * HARD_LIMIT_FACTOR).min(usable * 4 / 5).max(soft);
    let Some((opp_time, opp_inc)) = opponent_clock else {
        return (soft, hard);
    };

    // Compare both clocks over the same horizon. Use the existing hard
    // deadline and caps to bound what the adjustment can spend.
    let own = i128::from(time_left) + i128::from(mtg) * i128::from(inc);
    let opp = i128::from(opp_time) + i128::from(mtg) * i128::from(opp_inc);
    let adjustment = i128::from(soft) * i128::from(opponent_clock_pct) * (own - opp)
        / (100 * (own + opp).max(1));
    let adjusted = (i128::from(soft) + adjustment).clamp(1, i128::from(cap.max(1).min(hard)));
    (adjusted as u64, hard)
}

#[cfg(test)]
thread_local! {
    /// Root searches on this thread, retries included.
    static ROOT_SEARCHES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn search_root(
    board: &mut Board,
    depth: i32,
    mut alpha: i32,
    beta: i32,
    key: u64,
    search: &mut Search,
    engine: &mut EngineState,
    root_moves: &mut Vec<Move>,
    rep_stack: &mut Vec<u64>,
) -> (i32, Option<Move>, bool) {
    #[cfg(test)]
    ROOT_SEARCHES.with(|n| n.set(n.get() + 1));
    let alpha_orig = alpha;
    let root_entry = engine.tt.probe(key);
    let mut tt_move = root_entry.and_then(|e| e.best);
    if search.restricted_root && search.root_best.is_some() {
        tt_move = search.root_best;
    }
    // The root's static eval, computed as negamax computes a node's, so the
    // ply-2 nodes' `improving` has something to compare with (it was always
    // NO_EVAL here, so improving was false at every ply-2 node).
    search.static_evals[0] = if board.is_in_check(board.side_to_move) {
        NO_EVAL
    } else {
        let raw = root_entry
            .and_then(|e| e.static_eval())
            .unwrap_or_else(|| engine.eval_cache.eval(board, key));
        let corr = engine.corr.apply(&CorrIdx::new(board, None), scale_static_eval(board, raw, &engine.search_params));
        tt_refine_eval(root_entry, corr, 0, board.halfmove_clock)
    };
    order_moves(
        board,
        engine,
        root_moves,
        tt_move,
        None,
        None,
        &search.killers[0],
        &engine.history,
    );

    #[cfg(feature = "limit")]
    limit::root_order(board, search, engine, root_moves, rep_stack, key, depth, alpha, beta);

    let mut best_move = None;
    let mut best_score = -INF;
    if search.root_nodes.is_empty() {
        search.root_nodes = vec![0; 64 * 64];
    }

    for (idx, mv) in root_moves.iter().copied().enumerate() {
        if search.should_stop() {
            return (best_score, best_move, false);
        }

        let nodes_before = search.nodes;
        #[cfg(feature = "limit")]
        let word = if idx > 0 { limit::root_word(board, search, engine, mv, rep_stack, key, depth, alpha, idx) } else { limit::Word::default() };
        let undo = board.make_move(mv);
        let child_key = child_hash(key, board, mv, undo, &engine.zobrist);
        rep_stack.push(child_key);

        let mut score;
        if idx == 0 {
            score = -negamax(
                board,
                depth - 1,
                -beta,
                -alpha,
                1,
                search,
                engine,
                rep_stack,
                child_key,
                Some(mv),
                true,
                None,
                false,
            );
        } else {
            let reduction = if idx >= ROOT_LMR_MIN_INDEX && depth >= ROOT_LMR_MIN_DEPTH {
                ROOT_LMR_REDUCTION
            } else {
                0
            };
            #[cfg(feature = "limit")]
            let reduction = limit::plies(reduction, &word, depth, limit::ROOT);
            score = -negamax(
                board,
                depth - 1 - reduction,
                -alpha - 1,
                -alpha,
                1,
                search,
                engine,
                rep_stack,
                child_key,
                Some(mv),
                true,
                None,
                true,
            );
            // Cancellation returns a placeholder zero that can beat a negative
            // alpha. Unwind without spending another node on verification.
            if reduction > 0 && score > alpha && !search.stop {
                // The reduced search says this move might beat alpha; verify it
                // at full depth before accepting the score.
                score = -negamax(
                    board,
                    depth - 1,
                    -alpha - 1,
                    -alpha,
                    1,
                    search,
                    engine,
                    rep_stack,
                    child_key,
                    Some(mv),
                    true,
                    None,
                    true,
                );
            }
            if score > alpha && score < beta && !search.stop {
                score = -negamax(
                    board,
                    depth - 1,
                    -beta,
                    -alpha,
                    1,
                    search,
                    engine,
                    rep_stack,
                    child_key,
                    Some(mv),
                    true,
                    None,
                    false,
                );
            }
        }

        rep_stack.pop();
        board.undo_move(mv, undo);
        search.root_nodes[root_node_index(mv)] += search.nodes - nodes_before;

        if search.stop {
            return (best_score, best_move, false);
        }

        if score > best_score {
            best_score = score;
            best_move = Some(mv);
        }
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            break;
        }
    }

    let bound = if best_score <= alpha_orig {
        Bound::Upper
    } else if best_score >= beta {
        Bound::Lower
    } else {
        Bound::Exact
    };
    // As in negamax: after a fail low (an aspiration miss) the best move is
    // only the highest of upper bounds, so keep the stored move (the last
    // iteration's best), which the re-search then orders first.
    let tt_best = if bound == Bound::Upper { None } else { best_move };
    if !search.restricted_root {
        engine.tt.store(key, depth, score_to_tt(best_score, 0), None, bound, tt_best, true);
    } else if tt_best.is_some() {
        search.root_best = tt_best;
    }

    (best_score, best_move, true)
}

pub(crate) fn print_info(depth: i32, score: i32, nodes: u64, time_ms: u64, best: Option<Move>) {
    if score.abs() >= MATE_SCORE - 1000 {
        let mate = if score > 0 {
            (MATE_SCORE - score + 1) / 2
        } else {
            -(MATE_SCORE + score + 1) / 2
        };
        println!(
            "info depth {} score mate {} nodes {} time {} pv {}",
            depth,
            mate,
            nodes,
            time_ms,
            best.map(move_to_uci).unwrap_or_else(|| "0000".to_string())
        );
    } else {
        println!(
            "info depth {} score cp {} nodes {} time {} pv {}",
            depth,
            score,
            nodes,
            time_ms,
            best.map(move_to_uci).unwrap_or_else(|| "0000".to_string())
        );
    }
    flush_stdout();
}

fn negamax(
    board: &mut Board,
    depth: i32,
    alpha: i32,
    beta: i32,
    ply: usize,
    search: &mut Search,
    engine: &mut EngineState,
    rep_stack: &mut Vec<u64>,
    key: u64,
    prev_move: Option<Move>,
    allow_null: bool,
    // Whether the side to move is in check, when the caller already knows.
    known_in_check: Option<bool>,
    // Expected cut node: a null-window node whose parent expects it to fail
    // high (alternates on null-window chains; never true at PV nodes).
    cut_node: bool,
) -> i32 {
    #[cfg(test)]
    if rules::recording() {
        return rules::negamax(
            board, depth, alpha, beta, ply, search, engine, rep_stack, key, prev_move, allow_null, known_in_check, cut_node,
        );
    }
    search.nodes += 1;
    if search.should_stop() {
        cold_path();
        return 0;
    }

    if ply >= MAX_PLY - 1 {
        cold_path();
        return eval_for_side(board);
    }

    if board.halfmove_clock >= 100 {
        return fifty_move_score(board, ply);
    }
    if is_repetition(rep_stack, key, board.halfmove_clock) {
        return 0;
    }
    if is_insufficient_material(board) {
        return insufficient_material_score(board, ply);
    }
    let (mut alpha, mut floor) = (alpha, -INF);
    if alpha < 0 && upcoming_repetition(board, rep_stack, key, search, ply) {
        if beta <= 0 {
            return 0;
        }
        // The side to move can repeat, so the node is worth at least the
        // draw score: search with alpha raised to it and never report less.
        // A fail-low value below 0 would tell the parent its opponent cannot
        // draw here and could cut it off wrongly. The TT keeps the unclamped
        // bound (the draw is path-dependent, the subtree's bound is not).
        (alpha, floor) = (0, 0);
    }
    // One call site, so the body is inlined and its 13 arguments stay put.
    negamax_body(
        board, depth, alpha, beta, ply, search, engine, rep_stack, key, prev_move, allow_null,
        known_in_check, cut_node,
    )
    .max(floor)
}

/// negamax after the draw and repetition checks.
/// Score a tablebase WDL result; wins/losses sit below mate scores.
fn tb_score(wdl: i32, ply: usize) -> (i32, Bound) {
    match wdl {
        2 => (syzygy::TB_WIN - ply as i32, Bound::Lower),
        -2 => (-syzygy::TB_WIN + ply as i32, Bound::Upper),
        _ => (wdl.signum(), Bound::Exact),
    }
}

/// Whether a node of remaining `depth` (StaleIirDepth or more) has only an
/// entry StaleIirGap or more plies shallower. A gap of 0 turns the rule off.
#[inline(always)]
fn stale_entry(depth: i32, entry_depth: i32, gap: i32, min_depth: i32) -> bool {
    // Never less than 3: a gap of 1 catches every revisit by iterative deepening and hollows out the search (review).
    gap > 0 && depth >= min_depth && entry_depth + gap.max(3) <= depth
}

#[cold]
#[inline(never)]
fn syzygy_cutoff(board: &mut Board, depth: i32, alpha: i32, beta: i32, ply: usize, engine: &mut EngineState, key: u64) -> Option<i32> {
    if board.castling != 0 || syzygy::piece_count(board) > engine.syzygy_probe_limit {
        return None;
    }
    let tb = engine.syzygy.clone()?;
    let wdl = syzygy::probe_wdl(&tb, board)?;
    let (score, bound) = tb_score(wdl, ply);
    let cut = match bound {
        Bound::Exact => true,
        Bound::Lower => score >= beta,
        Bound::Upper => score <= alpha,
    };
    if cut {
        engine.tt.store(key, (depth + 6).min(MAX_PLY as i32), score_to_tt(score, ply), None, bound, None, false);
        return Some(score);
    }
    None
}

/// Plies to extend a singular TT move whose alternatives stayed `gap` cp below
/// the singular beta: two at non-PV nodes when they are far below, else one.
fn singular_plies(gap: i32, pv_node: bool) -> i32 {
    if !pv_node && gap > crate::tunables::se_double_margin() {
        2
    } else {
        1
    }
}

fn negamax_body(
    board: &mut Board,
    mut depth: i32,
    mut alpha: i32,
    mut beta: i32,
    ply: usize,
    search: &mut Search,
    engine: &mut EngineState,
    rep_stack: &mut Vec<u64>,
    key: u64,
    prev_move: Option<Move>,
    allow_null: bool,
    known_in_check: Option<bool>,
    cut_node: bool,
) -> i32 {
    // Children searched before the move loop (null move, ProbCut) inherit the
    // path's singular count; the move loop sets it per move.
    if ply + 1 < MAX_PLY {
        search.se_ext[ply + 1] = search.se_ext[ply];
    }
    let in_check = known_in_check.unwrap_or_else(|| board.is_in_check(board.side_to_move));
    if in_check {
        cold_path();
        depth += 1;
    }

    let mate_low = -MATE_SCORE + ply as i32;
    let mate_high = MATE_SCORE - ply as i32 - 1;
    if alpha < mate_low {
        cold_path();
        alpha = mate_low;
    }
    if beta > mate_high {
        cold_path();
        beta = mate_high;
    }
    if alpha >= beta {
        cold_path();
        return alpha;
    }

    // Singular verification searches omit one move. Quiescence searches
    // the unrestricted node, so verification needs at least one full ply.
    let excluded = search.excluded[ply];
    if depth <= 0 {
        if excluded.is_none() {
            return quiescence(board, alpha, beta, search, engine, rep_stack, key, ply, Some(AfterNegamax { in_check }), prev_move);
        }
        depth = 1;
    }

    let alpha_orig = alpha;
    let pv_node = beta - alpha > 1;
    let tt_entry = engine.tt.probe(key);
    let mut tt_move = None;
    // The position is or was on the principal variation (sticky TT bit).
    let tt_pv = pv_node || tt_entry.is_some_and(|e| e.pv);
    if let Some(entry) = tt_entry {
        tt_move = entry.best;
        // A moveless entry means this node will take the IIR ply below, so
        // its search would be exactly as deep as an entry one ply shallower.
        let iir = entry.best.is_none() && depth >= crate::tunables::iir_min_depth();
        let needed = if iir { depth - 1 } else { depth };
        if excluded.is_none() && !pv_node && entry.depth as i32 >= needed {
            let tt_score = score_from_tt(entry.score, ply);
            match entry.bound {
                Bound::Exact if entry.fits_clock(board.halfmove_clock) => return tt_score,
                Bound::Lower if tt_score >= beta && entry.fits_clock(board.halfmove_clock) => return tt_score,
                Bound::Upper if tt_score <= alpha && entry.fits_clock(board.halfmove_clock) => return tt_score,
                _ => {}
            }
        }
    }

    // Syzygy WDL probe (off unless SyzygyPath is set): only right after a
    // zeroing move, where the tables' 50-move semantics are exact, and not at
    // the root (root moves are filtered with DTZ instead).
    if engine.syzygy.is_some() && ply > 0 && board.halfmove_clock == 0 && excluded.is_none() {
        cold_path();
        if let Some(score) = syzygy_cutoff(board, depth, alpha, beta, ply, engine, key) {
            return score;
        }
    }

    // The null move's child is probed almost as soon as it is made, so its
    // entries are requested here: the net's evaluation then hides the loads.
    // With the AVX-512 kernels only: no gain on a Broadwell server.
    if crate::emit::vector_lists() && allow_null && excluded.is_none() && depth >= 3 && !in_check && !pv_node {
        let child_key = null_move_hash(key, board.en_passant, &engine.zobrist);
        engine.tt.prefetch(child_key);
        engine.eval_cache.prefetch(child_key);
    }

    // raw_static_eval: the net's eval (TT field or eval cache); the TT stores this.
    // corr_eval: raw + correction history. static_eval: corr_eval tightened by
    // the TT bound; drives every pruning decision below.
    let corr_idx = (!in_check).then(|| CorrIdx::new(board, prev_move));
    let raw_static_eval = corr_idx.map(|ci| {
        engine.corr.prefetch(&ci);
        tt_entry
            .and_then(|entry| entry.static_eval())
            .unwrap_or_else(|| engine.eval_cache.eval(board, key))
    });
    let corr_eval = raw_static_eval
        .zip(corr_idx)
        .map(|(raw, ci)| engine.corr.apply(&ci, scale_static_eval(board, raw, &engine.search_params)));
    let static_eval = corr_eval.map(|ce| tt_refine_eval(tt_entry, ce, ply, board.halfmove_clock));
    search.static_evals[ply] = static_eval.unwrap_or(NO_EVAL);
    if let (Some(v), true) = (corr_eval, ply > 0 && excluded.is_none()) {
        survive::arrived(board, engine, prev_move, search.static_evals[ply - 1], v);
    }
    // Improving: our static eval beats the one from our previous move (two plies up).
    let improving = match static_eval {
        Some(se) if ply >= 2 && search.static_evals[ply - 2] != NO_EVAL => {
            se > search.static_evals[ply - 2]
        }
        _ => false,
    };

    let full = if crate::tunables::lmr_full_1024() != 0 || crate::tunables::margin_full_pct() != 0 { fullness(board) } else { 0 };
    if let Some(se) = static_eval {
        if excluded.is_none() && beta - alpha <= 1 && depth <= 2 {
            let margin = if depth == 1 {
                crate::tunables::razor_margin_d1()
            } else {
                crate::tunables::razor_margin_d2()
            };
            if se + margin <= alpha {
                return quiescence(board, alpha, beta, search, engine, rep_stack, key, ply, Some(AfterNegamax { in_check }), prev_move);
            }
        }

        if excluded.is_none()
            && beta - alpha <= 1
            && depth <= RFP_MAX_DEPTH
            && beta.abs() < MATE_SCORE - 1000
        {
            let mut margin = match depth {
                1 => engine.search_params.reverse_futility_margin_d1,
                2 => engine.search_params.reverse_futility_margin_d2,
                d => engine.search_params.reverse_futility_margin_d3 + (d - 3) * crate::tunables::rfp_deep_step(),
            };
            if improving {
                margin -= margin / 4;
            }
            margin = by_fullness(margin, full);
            if se - margin >= beta {
                return se;
            }
        }
    }

    #[cfg(feature = "limit")]
    let lab = if excluded.is_none() && engine.lim.is_some() {
        limit::node(board, search, engine, rep_stack, key, depth, alpha, beta, ply, prev_move, allow_null, in_check, cut_node)
    } else {
        None
    };
    #[cfg(feature = "limit")]
    let try_null = limit::try_null(&lab, engine);
    #[cfg(not(feature = "limit"))]
    let try_null = true;

    // The depth asked for, before the ply that the next rules may take off: what the guide was fitted with.
    let depth_asked = depth;
    // IIR: with no TT move the node is likely poorly ordered and unexplored, so
    // search it one ply shallower instead of paying for an IID pre-search. It sits
    // after futility/RFP so those prunes are decided on the node's true depth
    // (and IirMinDepth > 3 keeps them from triggering on reduced depth here),
    // but before null move so its reduction and the main loop use the cheaper depth.
    // The same ply comes off a deep node whose only entry is from a much shallower search (on since the tune of 31 Dec 2026).
    if tt_move.is_none() && depth >= crate::tunables::iir_min_depth()
        || excluded.is_none() && tt_entry.is_some_and(|e| stale_entry(depth, e.depth as i32, crate::tunables::stale_iir_gap(), crate::tunables::stale_iir_depth()))
    {
        depth -= 1;
    }

    if allow_null && try_null && excluded.is_none() && depth >= 3 && !in_check && beta - alpha <= 1 {
        let side_c = color_index(board.side_to_move);
        let side_pcs = &board.bb.pieces[side_c];
        let has_non_pawn = (side_pcs[1] | side_pcs[2] | side_pcs[3] | side_pcs[4]) != 0;
        if has_non_pawn && static_eval.is_some_and(|se| se >= beta + crate::tunables::nmp_eval_margin()) {
            let old_ep = board.en_passant;
            let old_halfmove = board.halfmove_clock;
            let old_fullmove = board.fullmove_number;
            let old_side = board.side_to_move;

            board.en_passant = None;
            board.side_to_move = board.side_to_move.opposite();
            board.halfmove_clock = board.halfmove_clock.saturating_add(1);
            if old_side == Color::Black {
                board.fullmove_number = board.fullmove_number.saturating_add(1);
            }

            let child_key = null_move_hash(key, old_ep, &engine.zobrist);
            if !crate::emit::vector_lists() {
                engine.tt.prefetch(child_key);
                engine.eval_cache.prefetch(child_key);
            }
            rep_stack.push(child_key);
            let null_idx_before = search.null_idx;
            search.null_idx = rep_stack.len() - 1;
            let p = &engine.search_params;
            let reduction = (p.null_reduction_base_1024 + depth * p.null_reduction_depth_1024) / crate::tunables::LMR_ONE;
            let score = -negamax(
                board,
                depth - 1 - reduction,
                -beta,
                -beta + 1,
                ply + 1,
                search,
                engine,
                rep_stack,
                child_key,
                None,
                false,
                None,
                !cut_node,
            );
            rep_stack.pop();
            search.null_idx = null_idx_before;

            board.en_passant = old_ep;
            board.halfmove_clock = old_halfmove;
            board.fullmove_number = old_fullmove;
            board.side_to_move = old_side;

            if search.stop {
                return 0;
            }
            if score >= beta {
                // A mate found after passing is not proven for the real
                // position (and its distance counts the null ply): fail high
                // with beta instead.
                return if score >= MATE_SCORE - MAX_PLY as i32 { beta } else { score };
            }
        }
    }

    // ProbCut: if a good capture beats beta by a wide margin in qsearch and
    // then in a shallow (depth - PROBCUT_REDUCTION) null-window search, the
    // full-depth search would almost surely fail high too. Not in a singular
    // verification search: it would search the excluded move (its picker
    // does not skip it) and store a bound for the full node.
    if !in_check
        && try_null
        && excluded.is_none()
        && beta - alpha <= 1
        && depth >= crate::tunables::probcut_min_depth()
        && beta.abs() < MATE_SCORE - MAX_PLY as i32 * 2
    {
        let probcut_beta = beta + crate::tunables::probcut_margin();
        let tt_says_no = tt_entry
            .map(|e| {
                e.depth as i32 >= depth - 3 && score_from_tt(e.score, ply) < probcut_beta
            })
            .unwrap_or(false);
        if let (false, Some(se)) = (tt_says_no, static_eval) {
            cold_path();
            let see_threshold = probcut_beta - se;
            board.generate_legal_moves(true, &mut search.move_buf);
            let mut picker = MovePicker::new(
                board,
                engine,
                tt_move,
                None,
                None,
                &[None, None],
                None,
                None,
                &mut search.move_buf,
            );
            while let Some((mv, _)) = picker.next(board, engine) {
                if !see_ge(board, mv, see_threshold) {
                    continue;
                }
                let undo = board.make_move(mv);
                let child_key = child_hash(key, board, mv, undo, &engine.zobrist);
                engine.tt.prefetch(child_key);
                engine.eval_cache.prefetch(child_key);
                rep_stack.push(child_key);
                let mut score = -quiescence(
                    board,
                    -probcut_beta,
                    -probcut_beta + 1,
                    search,
                    engine,
                    rep_stack,
                    child_key,
                    ply + 1,
                    None,
                    Some(mv),
                );
                if score >= probcut_beta && !search.stop {
                    score = -negamax(
                        board,
                        depth - 1 - PROBCUT_REDUCTION,
                        -probcut_beta,
                        -probcut_beta + 1,
                        ply + 1,
                        search,
                        engine,
                        rep_stack,
                        child_key,
                        Some(mv),
                        true,
                        None,
                        !cut_node,
                    );
                }
                rep_stack.pop();
                board.undo_move(mv, undo);
                if search.stop {
                    return 0;
                }
                if score >= probcut_beta {
                    engine.tt.store(
                        key,
                        depth - 3,
                        score_to_tt(score, ply),
                        raw_static_eval,
                        Bound::Lower,
                        Some(mv),
                        tt_pv,
                    );
                    return score;
                }
            }
        }
    }

    let counter_move = counter_move_for(engine, board.side_to_move, prev_move);
    let killers = search.killers[ply];
    let pawn_slot = pawn_slot(board);
    // All enemy attacks together also settle the king's moves in the generator
    // (an empty map means none was computed: the threat features are off).
    let maps = node_threat_maps(board, &engine.search_params);
    board.generate_legal_moves_with(false, (maps.all != 0).then_some(maps.all), &mut search.move_buf);
    if search.move_buf.is_empty() {
        cold_path();
        if in_check {
            return -MATE_SCORE + ply as i32;
        }
        return 0;
    }
    let mut picker = MovePicker::new(
        board,
        engine,
        tt_move,
        counter_move,
        prev_move,
        &killers,
        pawn_slot,
        Some(maps),
        &mut search.move_buf,
    );

    prefetch_captures(key, board, &picker, engine);

    #[cfg(feature = "limit")]
    let mut drained = lab.as_ref().map(|x| limit::list(board, search, engine, x, &mut picker, rep_stack, key, alpha, ply, cut_node).into_iter());

    let threats = picker.threats;
    let mut best = -INF;
    let mut best_move = None;
    let side = board.side_to_move;
    picker.bufs.quiets_tried.clear();
    picker.bufs.captures_tried.clear();
    let mut idx = 0usize;
    let mut check_info: Option<CheckInfo> = None;

    // Move futility (below) with its default, history-free margin gives one
    // value for the whole node, and at a null window alpha is fixed too: once
    // a move has been searched, either no ordinary quiet passes or all do.
    // Where none does, only quiet checks, killers and the counter move are
    // left to look at, so the others need no scoring, selection or prefetch.
    let mut futile_node = !in_check
        && beta - alpha <= 1
        && depth <= crate::tunables::futility_max_depth()
        && crate::tunables::futility_hist_mul() == 0
        && crate::tunables::lmp_hist_mul_16() == 0;
    let node_futility = static_eval.map_or(i32::MAX, |se| {
        se + crate::tunables::futility_base() + by_fullness(engine.search_params.futility_margin_d1 * depth / 2, full)
    });
    futile_node &= node_futility <= alpha;
    // Research: quiets this node may still keep although a rule prunes them, and whether its survivor has had its ply.
    let mut keep_left = if !in_check && beta - alpha <= 1 && excluded.is_none() && depth >= survive::get(&survive::KEEP_DEPTH) {
        survive::get(&survive::KEEP)
    } else {
        0
    };
    let mut ply_given = false;
    // The quiets left hold only those the gate lets ask.
    let light = (keep_left > 0 && survive::get(&survive::LIGHT) != 0).then(|| survive::Light::new(board, &picker.maps, depth_asked, static_eval.unwrap_or(0) - alpha, cut_node, improving));
    if light.as_ref().is_some_and(|l| l.shut) {
        keep_left = 0;
    }
    let mut sifted = keep_left == 0 || light.is_none() && survive::get(&survive::GATE) >= 10000;

    // The guide replaces the move-count, futility and SEE prunes of this loop.
    let guide_mode = guide::GUIDE.load(Ordering::Relaxed);
    let guiding = guide_mode != 0 && !in_check && beta - alpha <= 1 && (guide::MIND.load(Ordering::Relaxed)..=guide::MAXD.load(Ordering::Relaxed)).contains(&depth)
        && (excluded.is_none() || guide::VERIFY.load(Ordering::Relaxed) != 0)
        && !(futile_node && node_futility + guide::BAND.load(Ordering::Relaxed) <= alpha);
    // Part 4 speaks last, only of moves that today's rules let through: their short cuts stay.
    let speaks_last = guide::PART.load(Ordering::Relaxed) == 4;
    futile_node &= !guiding || speaks_last;
    sifted |= guiding && !speaks_last;
    #[cfg(feature = "limit")]
    let marking = guiding || lab.as_ref().is_some_and(|x| x.log());
    #[cfg(not(feature = "limit"))]
    let marking = guiding;
    let mut guide_facts: Option<(guide::NodeFacts, guide::NodeBins)> = None;
    let mut pos = 0usize;
    let late_on = late::SKIP.load(Ordering::Relaxed) != 0 && !in_check && beta - alpha <= 1 && excluded.is_none() && depth <= late::MAX_DEPTH;
    let mut late_node: Option<late::Late> = None;

    loop {
        if futile_node && idx > 0 && keep_left > 0 && !sifted && picker.quiets_next() {
            // As below, but the moves that may ask for the captures stay.
            sifted = true;
            let ci = check_info.get_or_insert_with(|| CheckInfo::new(board));
            let before = picker.bufs.unscored_quiets.len();
            picker.bufs.unscored_quiets.retain(|&mv| {
                let m = Some(mv);
                m == killers[0] || m == killers[1] || m == counter_move || survive::gate(board, engine, mv, static_eval, alpha, &light) || ci.gives_check(board, mv)
            });
            let lmp_limit = match depth {
                1 => engine.search_params.lmp_limit_d1,
                2 => engine.search_params.lmp_limit_d2,
                3 => engine.search_params.lmp_limit_d3,
                _ => usize::MAX,
            };
            if picker.bufs.unscored_quiets.len() < before && (best <= -(MATE_SCORE - 1000) || idx < lmp_limit.max(1)) {
                best = best.max(node_futility);
            }
        }
        if futile_node && idx > 0 && keep_left == 0 && picker.quiets_next() {
            let ci = check_info.get_or_insert_with(|| CheckInfo::new(board));
            let special = |mv: Move| {
                let m = Some(mv);
                m == killers[0] || m == killers[1] || m == counter_move || m == excluded || ci.gives_check(board, mv)
            };
            if !picker.bufs.unscored_quiets.iter().any(|&mv| special(mv)) {
                picker.bufs.unscored_quiets.clear();
                // As move by move: the move-count prune comes first and
                // leaves `best` alone, the futility prune raises it.
                let lmp_limit = match depth {
                    1 => engine.search_params.lmp_limit_d1,
                    2 => engine.search_params.lmp_limit_d2,
                    3 => engine.search_params.lmp_limit_d3,
                    _ => usize::MAX,
                };
                if best <= -(MATE_SCORE - 1000) || idx < lmp_limit.max(1) {
                    best = best.max(node_futility);
                }
            }
        }
        #[cfg(not(feature = "limit"))]
        let picked = picker.next(board, engine);
        #[cfg(feature = "limit")]
        let (mut truth, mut picked) = (None, None);
        #[cfg(feature = "limit")]
        if let Some(it) = &mut drained {
            if let Some(i) = it.next() {
                truth = i.truth();
                picked = Some((i.mv, i.stage));
            }
        } else {
            picked = picker.next(board, engine);
        }
        let Some((mv, stage)) = picked else {
            break;
        };
        if Some(mv) == excluded {
            cold_path();
            continue;
        }
        // Where many loads can be under way, start the child's TT/eval-cache loads
        // before the pruning checks and make_move; elsewhere only once the move
        // is certain to be searched: a fifth of all moves picked are pruned, and
        // the request alone can wait for the page's address, for 200 cycles on
        // a virtual machine.
        let soon = cfg!(target_vendor = "apple") || crate::emit::vector_lists();
        let early = if soon { prefetch_child(key, board, mv, engine) } else { 0 };
        // Singular extension: if every alternative to the TT move fails low
        // against a margin below the TT score, the TT move is singular.
        let mut extension = 0;
        // Singular path budget: at most one ply of singular extension per
        // SePathPliesX4 / 4 plies from the root (a double extension takes two,
        // so it may overshoot by one). Unbounded, a line of singular
        // TT moves (most often the PV) is extended at every ply and its depth
        // stops running down; singular verification and its extensions are
        // ~40% of the depth-16 tree. Over budget the node skips the
        // verification (so no multi-cut or negative extension either).
        let se_budget_ok =
            i32::from(search.se_ext[ply]) * crate::tunables::se_path_plies_x4() < 4 * ply as i32;
        if stage == Stage::Tt && excluded.is_none() && se_budget_ok && depth >= crate::tunables::se_min_depth() {
            cold_path();
            if let Some(entry) = tt_entry {
                let tt_score = score_from_tt(entry.score, ply);
                if entry.best == Some(mv)
                    && matches!(entry.bound, Bound::Lower | Bound::Exact)
                    && entry.depth as i32 >= depth - crate::tunables::se_tt_depth_slack()
                    && tt_score.abs() < MATE_SCORE - MAX_PLY as i32
                {
                    let singular_beta = tt_score - crate::tunables::se_margin_per_depth_16() * depth / 16;
                    #[cfg(feature = "limit")]
                    let free = limit::singular(board, search, engine, rep_stack, key, (depth - crate::tunables::se_verify_depth_offset()) / 2 - in_check as i32, singular_beta, ply, mv, prev_move, in_check, cut_node);
                    #[cfg(not(feature = "limit"))]
                    let free: Option<i32> = None;
                    search.excluded[ply] = Some(mv);
                    // `depth` already carries this node's check extension and
                    // the verification search re-enters this node, which adds
                    // it again: take it off here so it counts once.
                    let s = if let Some(s) = free { s } else { negamax(
                        board,
                        (depth - crate::tunables::se_verify_depth_offset()) / 2 - in_check as i32,
                        singular_beta - 1,
                        singular_beta,
                        ply,
                        search,
                        engine,
                        rep_stack,
                        key,
                        prev_move,
                        false,
                        Some(in_check),
                        cut_node,
                    ) };
                    search.excluded[ply] = None;
                    if search.stop {
                        return 0;
                    }
                    if s < singular_beta {
                        extension = singular_plies(singular_beta - s, pv_node);
                    } else if singular_beta >= beta && beta - alpha <= 1 {
                        // Multi-cut: the TT move and at least one alternative
                        // both beat beta.
                        return singular_beta
                            - (singular_beta - beta) * crate::tunables::se_multicut_blend_16() / 16;
                    } else if tt_score >= beta {
                        // Negative extension: not singular, and the TT score
                        // already beats beta, so an alternative likely cuts too.
                        extension = -engine.search_params.se_negative_extension;
                    }
                }
            }
        }
        if ply + 1 < MAX_PLY {
            search.se_ext[ply + 1] = search.se_ext[ply].saturating_add(extension.max(0) as u8);
        }
        let quiet = match stage {
            Stage::Tt => !is_tactical_move(board, mv),
            Stage::GoodCapture | Stage::BadCapture => false,
            Stage::PriorityQuiet | Stage::Quiet => true,
        };
        let quiet_history = if quiet {
            history_score(&engine.history, side, threats, mv)
        } else {
            0
        };
        let quiet_continuation = if quiet {
            continuation_history_score(engine, board, prev_move, mv)
        } else {
            0
        };
        // Only killers and the counter-move are exempt from the move-count,
        // futility and SEE prunes; a merely positive history is not.
        let prune_exempt = quiet
            && (Some(mv) == killers[0] || Some(mv) == killers[1] || Some(mv) == counter_move);
        // History coupling (search-coupling programme): one quiet-history
        // signal, main + continuation history (each within +-HISTORY_MAX), for
        // the LMP, futility, quiet SEE and LMR terms below. The prune terms are
        // linear coefficients, 0 (off) by default; a positive coefficient makes
        // a prune harder for good history and easier for bad history.
        // HIST_UNIT = the per-table history bound, the unit of the coefficients.
        let coupled_history = quiet_history
            + quiet_continuation
            + if quiet && pawn_slot.is_some() {
                pawn_history_score(engine, board, pawn_slot, mv) * crate::tunables::pawn_hist_coupled_pct() / 100
            } else {
                0
            };

        #[cfg(feature = "limit")]
        let word = match &lab {
            Some(x) => {
                let class = match stage {
                    Stage::Tt => 0,
                    Stage::GoodCapture => 1,
                    Stage::BadCapture => 2,
                    _ if prune_exempt => 3,
                    _ if coupled_history > 0 => 4,
                    _ => 5,
                };
                let kind = if pv_node { 2 } else { cut_node as usize };
                let b = limit::bucket(depth, idx, class, static_eval.map(|se| se - alpha), kind);
                let cap = if quiet { 0 } else { capture_history_score(engine, side, board, mv) };
                let (se, chk, men) = (static_eval.unwrap_or(0) - alpha, CheckInfo::new(board).gives_check(board, mv), board.bb.occ_all().count_ones());
                let see_mv = see(board, mv);
                let note = |o: &mut Vec<i16>| {
                    for v in [class as i32, kind as i32, se, quiet_history, quiet_continuation, cap, see_mv, improving as i32, tt_pv as i32, in_check as i32, tt_entry.map_or(-1, |t| t.depth as i32), chk as i32, men as i32, best.max(-20000) - alpha] {
                        o.push(v.clamp(-32000, 32000) as i16);
                    }
                };
                limit::word(board, search, engine, x, truth, mv, rep_stack, key, alpha, ply, cut_node, b, idx, &note)
            }
            None => limit::Word::default(),
        };
        #[cfg(feature = "limit")]
        if !in_check && beta - alpha <= 1 && idx > 0 && best > -(MATE_SCORE - 1000) && limit::skip(&word, depth, engine) {
            continue;
        }
        #[cfg(feature = "limit")]
        let rescued = limit::rescued(&word, engine);
        #[cfg(not(feature = "limit"))]
        let rescued = false;

        let class = match stage {
            Stage::Tt => 0,
            Stage::GoodCapture => 1,
            Stage::BadCapture => 2,
            _ if prune_exempt => 3,
            _ if coupled_history > 0 => 4,
            _ => 5,
        };
        let part = guide::PART.load(Ordering::Relaxed);
        let mut kept = false;
        // Part 3: the guide's word on whether a quiet that today's rules drop may ask for the captures.
        let mut pass: Option<bool> = None;
        let mut guided = guiding && part == 0;
        // The guide's word: is the move marked under the threshold?
        macro_rules! marked_low {
            () => {{
            let (facts, node) = guide_facts.get_or_insert_with(|| {
                let facts = guide::NodeFacts::new(board, &picker.maps);
                let n = guide::NodeIn {
                    depth: depth_asked,
                    kind: cut_node as usize,
                    se: static_eval.unwrap_or(0) - alpha,
                    improving,
                    tt_pv,
                    tt: tt_entry.map(|t| (t.depth as i32, t.score - alpha)),
                    men: board.bb.occ_all().count_ones(),
                };
                let bins = guide::NodeBins::new(&n, facts.hanging, guide_mode == 2);
                (facts, bins)
            });
            let m = guide::MoveIn {
                class,
                pos,
                hist: quiet_history,
                cont: quiet_continuation,
                cap: if quiet { 0 } else { capture_history_score(engine, side, board, mv) },
                check: check_info.get_or_insert_with(|| CheckInfo::new(board)).gives_check(board, mv),
                best: best.max(-20000) - alpha,
            };
            let threshold = -guide::SKIP.load(Ordering::Relaxed) - guide::SLOPE.load(Ordering::Relaxed) * depth;
            // The logs and the shuffled control want every mark to the end.
            let floor = if guiding && guide_mode != 3 && !m.check { threshold } else { i32::MIN };
            #[cfg(feature = "limit")]
            let floor = if lab.as_ref().is_some_and(|x| x.log()) { i32::MIN } else { floor };
            let mut z = node.mark(facts, board, mv, &m, guide_mode == 2, floor, || see(board, mv));
            if guide_mode == 3 {
                z = search.deal.swap(depth, class, pos, z);
            }
            #[cfg(feature = "limit")]
            if lab.as_ref().is_some_and(|x| x.log()) {
                limit::mark(engine, ply, z);
            }
            let mut low = false;
            if guiding
                && z < threshold
                && (!m.check || guide::CHECKS.load(Ordering::Relaxed) != 0)
            {
                low = true;
            }
            low
            }};
        }
        if marking && !speaks_last && idx > 0 && class > 0 && best > -(MATE_SCORE - 1000) {
            let low = marked_low!();
            guided |= guiding && part == 1 && !low;
            if guiding && part == 3 {
                pass = Some(!low);
            }
            if low && part == 0 && quiet && keep_left > 0 && survive::keep(board, search, engine, rep_stack, key, mv, alpha, ply, static_eval, None, &light) {
                keep_left -= 1;
                kept = true;
                guided = true;
            }
            if search.stop {
                return 0;
            }
            if low && !kept && (part == 0 || part == 2) {
                if quiet && node_futility <= alpha {
                    best = best.max(node_futility);
                }
                #[cfg(feature = "limit")]
                if lab.as_ref().is_some_and(|x| x.log()) {
                    limit::verdict(engine, 5, 0, ply, None);
                }
                pos += 1;
                continue;
            }
        }
        pos += 1;

        // Not while every move searched so far is mated (as for the SEE
        // prunes below): the fail-soft upper bound would then be a mate
        // score that the pruned moves never had a chance to refute.
        if quiet
            && !(rescued || guided)
            && !prune_exempt
            && !in_check
            && beta - alpha <= 1
            && depth <= 3
            && best > -(MATE_SCORE - 1000)
        {
            let mut limit = match depth {
                1 => engine.search_params.lmp_limit_d1,
                2 => engine.search_params.lmp_limit_d2,
                _ => engine.search_params.lmp_limit_d3,
            };
            // Good history lets a quiet through the move-count gate later, bad
            // history closes it sooner: LmpHistMul16 / 16 moves per HIST_UNIT.
            if crate::tunables::lmp_hist_mul_16() != 0 {
                let shift = coupled_history * crate::tunables::lmp_hist_mul_16() / (16 * HIST_UNIT);
                limit = (limit as i32 + shift).max(1) as usize;
            }
            // `max(1)`: LmpLimit* = 0 (allowed by the UCI option) would also
            // prune the first move, and a node with every move pruned returns
            // -INF to its parent.
            if idx >= limit.max(1) {
                if keep_left > 0 {
                    if !sifted && crate::tunables::lmp_hist_mul_16() == 0 {
                        sifted = true;
                        picker.bufs.quiets.sift(|mv| survive::gate(board, engine, mv, static_eval, alpha, &light));
                    }
                    let yes = survive::keep(board, search, engine, rep_stack, key, mv, alpha, ply, static_eval, pass, &light);
                    #[cfg(feature = "limit")]
                    if lab.as_ref().is_some_and(|x| x.log()) {
                        limit::verdict(engine, survive::LAST.load(Ordering::Relaxed) as i16, 0, ply, None);
                    }
                    if !yes {
                        if search.stop {
                            return 0;
                        }
                        continue;
                    }
                    keep_left -= 1;
                    kept = survive::get(&survive::SIGN) != 2;
                    if !kept {
                        continue;
                    }
                } else {
                // The searched count and best score can only rise. With a
                // fixed limit every remaining ordinary quiet will also fail.
                // Killers and the counter move are in the priority bucket.
                if crate::tunables::lmp_hist_mul_16() == 0 && !(guiding && part < 3) {
                    picker.bufs.quiets.clear();
                }
                #[cfg(feature = "limit")]
if lab.as_ref().is_some_and(|x| x.log()) { limit::verdict(engine, 1, 0, ply, None); }
                continue;
                }
            }
        }

        // Per-move futility: a late quiet that cannot raise static eval to
        // alpha, and does not give check, is uninteresting at a zero window.
        // Fail-soft: the pruned move is assumed to score up to the futility
        // value, so the node's upper bound (`best`) must not claim less.
        if quiet
            && !(rescued || guided)
            && !prune_exempt
            && !in_check
            && beta - alpha <= 1
            && depth <= crate::tunables::futility_max_depth()
            && idx > 0
            && !kept
        {
            // Good history widens the margin (harder to prune), bad history narrows it.
            // FutilityHistMul cp per HIST_UNIT.
            let history_margin = if crate::tunables::futility_hist_mul() != 0 {
                coupled_history * crate::tunables::futility_hist_mul() / HIST_UNIT
            } else {
                0
            };
            let futility_value = static_eval.map_or(i32::MAX, |se| {
                se + crate::tunables::futility_base() + by_fullness(engine.search_params.futility_margin_d1 * depth / 2, full) + history_margin
            });
            if futility_value <= alpha {
                let ci = check_info.get_or_insert_with(|| CheckInfo::new(board));
                if !ci.gives_check(board, mv) {
                    let asked = keep_left > 0;
                    let yes = asked && survive::keep(board, search, engine, rep_stack, key, mv, alpha, ply, static_eval, pass, &light);
                    #[cfg(feature = "limit")]
                    if asked && lab.as_ref().is_some_and(|x| x.log()) {
                        limit::verdict(engine, survive::LAST.load(Ordering::Relaxed) as i16, 0, ply, None);
                    }
                    if yes {
                        keep_left -= 1;
                        kept = survive::get(&survive::SIGN) != 2;
                    }
                    if search.stop {
                        return 0;
                    }
                }
                if !kept && !ci.gives_check(board, mv) {
                    best = best.max(futility_value);
                    if futile_node && keep_left == 0 {
                        futile_node = false;
                        picker.retain_quiets(|mv| {
                            let m = Some(mv);
                            m == killers[0] || m == killers[1] || m == counter_move || ci.gives_check(board, mv)
                        });
                    }
                    #[cfg(feature = "limit")]
if lab.as_ref().is_some_and(|x| x.log()) { limit::verdict(engine, 2, 0, ply, None); }
                    continue;
                }
            }
        }

        // Quiet SEE pruning: skip late, unremarkable quiets that hang material
        // by more than a depth-scaled margin. Good history lets a quiet lose
        // more material before it is pruned, bad history less (SeeQuietHistMul
        // cp per HIST_UNIT).
        if quiet
            && !(rescued || guided)
            && !prune_exempt
            && !in_check
            && beta - alpha <= 1
            && idx > 0
            && !kept
            && depth <= crate::tunables::see_quiet_max_depth()
            && best > -(MATE_SCORE - 1000)
        {
            let history_margin = if crate::tunables::see_quiet_hist_mul() != 0 {
                coupled_history * crate::tunables::see_quiet_hist_mul() / HIST_UNIT
            } else {
                0
            };
            // Nothing can take a piece that moves between two squares the
            // opponent does not attack (a line opened by the move would have
            // attacked `from`), so its exchange is worth at least 0. An
            // empty map means the node did not compute one.
            let threshold = -(crate::tunables::see_quiet_margin() * depth * depth + history_margin);
            let attacked = picker.maps.all;
            let safe = threshold <= 0 && attacked != 0 && attacked & (1 << mv.from() | 1 << mv.to()) == 0;
            debug_assert!(!safe || see_ge(board, mv, threshold));
            if !safe && !see_ge(board, mv, threshold) {
                #[cfg(feature = "limit")]
if lab.as_ref().is_some_and(|x| x.log()) { limit::verdict(engine, 3, 0, ply, None); }
                continue;
            }
        }

        // A rook taking a knight or bishop (the exchange sacrifice) is kept
        // at depth 1: there it proves right more often than other losing
        // captures the SEE prune would drop.
        if stage == Stage::BadCapture
            && !(rescued || guided)
            && !in_check
            && !(depth == 1
                && board.squares[mv.from() as usize].is_some_and(|p| p.kind == PieceType::Rook)
                && board.squares[mv.to() as usize]
                    .is_some_and(|p| matches!(p.kind, PieceType::Knight | PieceType::Bishop)))
            && beta - alpha <= 1
            && depth <= crate::tunables::see_capture_max_depth()
            && idx > 0
            && best > -(MATE_SCORE - 1000)
            && !see_ge(
                board,
                mv,
                -crate::tunables::see_capture_margin() * depth - capture_history_score(engine, side, board, mv) / crate::tunables::capture_history_see_div(),
            )
        {
            #[cfg(feature = "limit")]
if lab.as_ref().is_some_and(|x| x.log()) { limit::verdict(engine, 4, 0, ply, None); }
            continue;
        }

        if speaks_last && guiding && !kept && idx > 0 && class > 0 && best > -(MATE_SCORE - 1000) {
            pos -= 1;
            let low = marked_low!();
            pos += 1;
            if low {
                continue;
            }
        }

        // `pos` already counts this move.
        if late_on && idx > 0 && class > 0 && !kept && best > -(MATE_SCORE - 1000) {
            let l = late_node.get_or_insert_with(|| {
                late::Late::new(&picker.maps, depth_asked, static_eval.unwrap_or(0) - alpha, cut_node, tt_entry.map(|t| (t.depth as i32, t.score - alpha)))
            });
            let mut z = l.mark(board, mv, pos - 1, class - 1);
            if late::DEAL.load(Ordering::Relaxed) != 0 {
                z = search.deal.swap(depth, class, pos - 1, z);
            }
            if z < 0 && !check_info.get_or_insert_with(|| CheckInfo::new(board)).gives_check(board, mv) {
                continue;
            }
        }

        // Let the next quiet's entries arrive while this move is searched: the
        // request at the top of the loop comes too late to hide main memory.
        // Only on Apple's CPUs (-3% time) and those with the AVX-512 kernels,
        // which can have many more loads under way: on a Broadwell server it
        // cost 0.5-1%.
        if cfg!(target_vendor = "apple") || crate::emit::vector_lists() {
            if let Some(next) = picker.peek(stage) {
                prefetch_child(key, board, next, engine);
            }
        }
        let early = if soon { early } else { prefetch_child(key, board, mv, engine) };
        let undo = board.make_move(mv);
        let child_key = prefetched_child_key(early, key, board, mv, undo, engine);
        if let (false, Some(st)) = (crate::nnue::ROWS_LATE, board.nnue.as_deref()) {
            st.prefetch_pending();
        }
        rep_stack.push(child_key);
        let gives_check = board.is_in_check(board.side_to_move);

        #[cfg(feature = "limit")]
        let nodes_before = search.nodes;
        let mut score;
        #[cfg(feature = "limit")]
        let first_cut = {
            let r = limit::plies(0, &word, depth, limit::FIRST);
            if idx == 0 && r > 0 && !pv_node && !in_check {
                score = -negamax(board, depth - 1 - r, -beta, -alpha, ply + 1, search, engine, rep_stack, child_key, Some(mv), true, Some(gives_check), !cut_node);
                (score <= alpha || search.stop).then_some(score)
            } else {
                None
            }
        };
        #[cfg(not(feature = "limit"))]
        let first_cut: Option<i32> = None;
        if let Some(s) = first_cut {
            score = s;
        } else if idx == 0 {
            score = -negamax(
                board,
                depth - 1 + extension,
                -beta,
                -alpha,
                ply + 1,
                search,
                engine,
                rep_stack,
                child_key,
                Some(mv),
                true,
                Some(gives_check),
                !pv_node && !cut_node,
            );
        } else {
            let reduction = if quiet
                && !in_check
                && depth >= engine.search_params.lmr_min_depth
                && idx >= engine.search_params.lmr_min_move_index
            {
                let d = (depth as usize).min(LMR_MAX_DEPTH - 1);
                let m = idx.min(LMR_MAX_MOVES - 1);
                // Killers and the counter-move are reduced LmrPriority1024 less,
                // and so are quiets with positive main or continuation history.
                // LmrHistContinuous = 1 replaces that history step by
                // LmrHistOffset1024 + (main + cont history) * LmrHistMul1024 / HIST_UNIT,
                // an OLS fit of the step on the history sum over 935k late quiets.
                let history = if prune_exempt {
                    crate::tunables::lmr_priority_1024()
                } else if crate::tunables::lmr_hist_continuous() != 0 {
                    crate::tunables::lmr_hist_offset_1024()
                        + coupled_history * crate::tunables::lmr_hist_mul_1024() / HIST_UNIT
                } else if quiet_history > 0 || quiet_continuation > 0 {
                    crate::tunables::lmr_priority_1024()
                } else {
                    0
                };
                let late = LateQuiet {
                    extra: depth >= engine.search_params.lmr_extra_depth && idx >= engine.search_params.lmr_extra_move_index,
                    gives_check,
                    history,
                    cut_node,
                    pv_node,
                    was_pv: tt_pv && !pv_node,
                    improving,
                    // The child evaluates itself from the same cache entry anyway.
                    near_alpha: !gives_check
                        && -engine.eval_cache.eval(board, child_key) > alpha - crate::tunables::lmr_child_eval_margin(),
                };
                let mut r = late.reduction(engine.lmr_table[d][m] + crate::tunables::lmr_full_1024() * full / FULL_SPAN, depth, &engine.search_params);
                let (back, refuted) = (survive::get(&survive::BACK), survive::get(&survive::REFUTED));
                if back + refuted != 0
                    && !pv_node
                    && !gives_check
                    && excluded.is_none()
                    && depth >= survive::get(&survive::BACK_DEPTH)
                    && (back != 0 && !ply_given && whole_plies(r, depth) >= 1 || refuted != 0 && late.near_alpha)
                {
                    let word = survive::ask(board, search, engine, rep_stack, child_key, mv, alpha, ply, 0);
                    if word == survive::Word::Survives && back != 0 && !ply_given && whole_plies(r, depth) >= 1 {
                        ply_given = true;
                        survive::count(0);
                        if survive::get(&survive::SIGN) != 2 {
                            r -= back;
                        }
                    } else if word == survive::Word::Refuted && refuted != 0 && late.near_alpha {
                        survive::count(2);
                        if survive::get(&survive::SIGN) != 2 {
                            r += refuted;
                        }
                    }
                }
                whole_plies(r, depth)
            } else if !quiet
                && crate::tunables::lmr_capture_1024() > 0
                && !in_check
                && depth >= engine.search_params.lmr_min_depth
                && idx >= engine.search_params.lmr_min_move_index
                && (stage == Stage::BadCapture
                    || (crate::tunables::lmr_capture_bad_only() == 0 && stage == Stage::GoodCapture))
            {
                let d = (depth as usize).min(LMR_MAX_DEPTH - 1);
                let m = idx.min(LMR_MAX_MOVES - 1);
                let mut r = engine.lmr_table[d][m] * crate::tunables::lmr_capture_1024() / crate::tunables::LMR_ONE;
                if gives_check {
                    r -= crate::tunables::lmr_check_1024();
                }
                if cut_node {
                    r += engine.search_params.lmr_cut_node_1024;
                }
                whole_plies(r, depth)
            } else {
                0
            };
            #[cfg(feature = "limit")]
            let reduction = if in_check { reduction } else { limit::plies(reduction, &word, depth, limit::REDUCE) };
            #[cfg(feature = "limit")]
            let reduction = if limit::waste(key, mv) { (reduction - 2).max(0) } else { reduction };
            let reduced = reduction > 0;
            let reduced_depth = (depth - 1 - reduction).max(0);

            score = -negamax(
                board,
                reduced_depth,
                -alpha - 1,
                -alpha,
                ply + 1,
                search,
                engine,
                rep_stack,
                child_key,
                Some(mv),
                true,
                Some(gives_check),
                reduced || !cut_node,
            );

            #[cfg(feature = "limit")]
            if reduced && score > alpha && !search.stop && limit::false_alarm(&word) {
                score = alpha;
            }
            if reduced && score > alpha && !search.stop {
                score = -negamax(
                    board,
                    depth - 1,
                    -alpha - 1,
                    -alpha,
                    ply + 1,
                    search,
                    engine,
                    rep_stack,
                    child_key,
                    Some(mv),
                    true,
                    Some(gives_check),
                    !cut_node,
                );
            }

            if score > alpha && score < beta && !search.stop {
                score = -negamax(
                    board,
                    depth - 1,
                    -beta,
                    -alpha,
                    ply + 1,
                    search,
                    engine,
                    rep_stack,
                    child_key,
                    Some(mv),
                    true,
                    Some(gives_check),
                    false,
                );
            }
        }

        rep_stack.pop();
        board.undo_move(mv, undo);
        #[cfg(feature = "limit")]
        if lab.as_ref().is_some_and(|x| x.log()) { limit::verdict(engine, 0, search.nodes - nodes_before, ply, Some((child_key, idx))); }

        if search.stop {
            cold_path();
            return 0;
        }

        if score > best {
            best = score;
            best_move = Some(mv);
        }
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            let bonus = history_bonus(depth);
            // Update sizes in % of the bonus (all 100 by default, which is exact).
            let malus = bonus * crate::tunables::history_malus_pct() / 100;
            let cont_bonus = bonus * crate::tunables::cont_history_pct() / 100;
            let cont_malus = malus * crate::tunables::cont_history_pct() / 100;
            let cap_bonus = bonus * crate::tunables::capture_history_bonus_pct() / 100;
            let cap_malus = bonus * crate::tunables::capture_history_malus_pct() / 100;
            if !quiet && is_capture_move(board, mv) {
                apply_capture_history_delta(engine, side, board, mv, cap_bonus);
            }
            for tried in picker.bufs.captures_tried.iter().copied() {
                if tried != mv {
                    apply_capture_history_delta(engine, side, board, tried, -cap_malus);
                }
            }
            if quiet {
                if let Some(prev) = prev_move {
                    engine.counter_moves[color_index(side)][prev.from() as usize][prev.to() as usize] =
                        Some(mv);
                }
                if search.killers[ply][0] != Some(mv) {
                    search.killers[ply][1] = search.killers[ply][0];
                    search.killers[ply][0] = Some(mv);
                }
                apply_history_delta(engine, side, threats, mv, bonus);
                apply_continuation_history_delta(engine, board, prev_move, mv, cont_bonus);
                apply_pawn_history_delta(engine, board, pawn_slot, mv, bonus);
                for tried in picker.bufs.quiets_tried.iter().copied() {
                    if tried != mv {
                        apply_history_delta(engine, side, threats, tried, -malus);
                        apply_continuation_history_delta(engine, board, prev_move, tried, -cont_malus);
                        apply_pawn_history_delta(engine, board, pawn_slot, tried, -malus);
                    }
                }
            }
            if excluded.is_none() {
                if let (Some(ce), Some(ci)) = (corr_eval, corr_idx) {
                    update_correction(engine, board, &ci, depth, best, best_move, ce, Bound::Lower);
                }
                engine.tt.store(
                    key,
                    depth,
                    score_to_tt(alpha, ply),
                    raw_static_eval,
                    Bound::Lower,
                    best_move,
                    tt_pv,
                );
            }
            return alpha;
        }
        if quiet {
            picker.bufs.quiets_tried.push(mv);
        } else if is_capture_move(board, mv) {
            picker.bufs.captures_tried.push(mv);
        }
        idx += 1;
    }

    if excluded.is_some() {
        // Only the excluded move was legal: alternatives are "infinitely" bad.
        return if best == -INF { alpha } else { best };
    }

    let bound = if best <= alpha_orig {
        Bound::Upper
    } else {
        Bound::Exact
    };
    if let (Some(ce), Some(ci)) = (corr_eval, corr_idx) {
        update_correction(engine, board, &ci, depth, best, best_move, ce, bound);
    }
    // A fail-low node's best move is only the highest of scores that all
    // failed low; as a TT move it cut 5-26% of the time against 83-93% for
    // fail-high moves (docs/search-diagnosis-2026-11-19.md). Store none, so
    // the slot keeps an older proven move or the next visit orders afresh.
    let tt_best = if bound == Bound::Upper { None } else { best_move };
    engine
        .tt
        .store(key, depth, score_to_tt(best, ply), raw_static_eval, bound, tt_best, tt_pv);

    best
}

/// |quiescence - static eval| for the side to move; 0 means the position is quiet.
/// Used by the tuner's position extractor.
pub(crate) fn qsearch_gap(board: &mut Board, engine: &mut EngineState) -> i32 {
    let key = board_hash(board, &engine.zobrist);
    let mut search = Search::new(None);
    let mut rep_stack = vec![key];
    let q = quiescence(board, -INF, INF, &mut search, engine, &mut rep_stack, key, 0, None, None);
    (q - eval_for_side(board)).abs()
}

/// Only for a same-position handoff. Negamax has tested terminal draws
/// and wraps the result in the upcoming-repetition floor when necessary.
struct AfterNegamax {
    in_check: bool,
}

/// Stalemate test for quiescence, called outside check. Only a side left with
/// king and pawns is examined (one mask test for everyone else): that covered
/// 98% of the stalemates met in searches of recorded games.
#[inline]
fn stalemated(board: &mut Board, moves: &mut Vec<Move>) -> bool {
    let own = &board.bb.pieces[color_index(board.side_to_move)];
    own[1] | own[2] | own[3] | own[4] == 0 && no_king_or_pawn_move(board, moves)
}

#[cold]
#[inline(never)]
fn no_king_or_pawn_move(board: &mut Board, moves: &mut Vec<Move>) -> bool {
    let us = board.side_to_move;
    let Some(king) = board.king_square(us) else { return false };
    let mut escapes = crate::bitboard::king_attacks(king as usize) & !board.bb.occ[color_index(us)];
    let occ_without_king = board.bb.occ_all() & !(1u64 << king);
    while escapes != 0 {
        let to = escapes.trailing_zeros() as u8;
        escapes &= escapes - 1;
        if !crate::movegen::is_square_attacked_occ(board, to, us.opposite(), occ_without_king) {
            return false;
        }
    }
    board.generate_legal_moves(false, moves);
    moves.is_empty()
}

fn quiescence(
    board: &mut Board,
    mut alpha: i32,
    beta: i32,
    search: &mut Search,
    engine: &mut EngineState,
    rep_stack: &mut Vec<u64>,
    key: u64,
    ply: usize,
    handoff: Option<AfterNegamax>,
    // The move that led here (continuation correction history).
    prev_move: Option<Move>,
) -> i32 {
    #[cfg(test)]
    if rules::recording() {
        return rules::quiescence(board, alpha, beta, search, engine, rep_stack, key, ply, handoff, prev_move);
    }
    // A handoff is the position negamax already counted: count it once.
    if handoff.is_none() {
        search.nodes += 1;
    }
    if search.should_stop() {
        cold_path();
        return 0;
    }

    let mut floor = -INF;
    if handoff.is_none() {
        if board.halfmove_clock >= 100 {
            return fifty_move_score(board, ply);
        }

        if is_repetition(rep_stack, key, board.halfmove_clock) {
            return 0;
        }
        // ply > 0 keeps qsearch_gap (tuner, called at ply 0) unaffected.
        if ply > 0 && is_insufficient_material(board) {
            return insufficient_material_score(board, ply);
        }
        // Fail-soft floor: a forced draw is available when the repetition check
        // raised alpha to 0, so the node never scores below it.
        if ply > 0 && alpha < 0 && upcoming_repetition(board, rep_stack, key, search, ply) {
            alpha = 0;
            floor = 0;
            if alpha >= beta {
                return alpha;
            }
        }
    }

    let alpha_orig = alpha;
    let tt_entry = engine.tt.probe(key);
    let mut tt_move = None;
    if let Some(entry) = tt_entry {
        tt_move = entry.best;
        if entry.depth >= 0 {
            // `.max(floor)`: an available repetition draw bounds the node
            // from below whatever the TT says (as the fall-through does).
            let tt_score = score_from_tt(entry.score, ply);
            match entry.bound {
                Bound::Exact if entry.fits_clock(board.halfmove_clock) => return tt_score.max(floor),
                Bound::Lower if tt_score >= beta && entry.fits_clock(board.halfmove_clock) => return tt_score.max(floor),
                Bound::Upper if tt_score <= alpha && entry.fits_clock(board.halfmove_clock) => return tt_score.max(floor),
                _ => {}
            }
        }
    }

    let in_check = handoff.map_or_else(|| board.is_in_check(board.side_to_move), |h| h.in_check);
    let mut best_move = None;
    let corr_idx = (!in_check).then(|| CorrIdx::new(board, prev_move));
    let raw_static_eval = corr_idx.map(|ci| {
        engine.corr.prefetch(&ci);
        tt_entry
            .and_then(|entry| entry.static_eval())
            .unwrap_or_else(|| engine.eval_cache.eval(board, key))
    });
    // Stand pat on the corrected eval; the TT keeps the raw one (see negamax).
    let static_eval = raw_static_eval
        .zip(corr_idx)
        .map(|(raw, ci)| (scale_static_eval(board, raw, &engine.search_params), ci))
        .map(|(raw, ci)| tt_refine_eval(tt_entry, engine.corr.apply(&ci, raw), ply, board.halfmove_clock));

    // Fail-soft: `best` is the highest score seen (stand pat included) and is
    // what a fail-low node returns, as in negamax.
    let mut best = floor;
    if let Some(stand_pat) = static_eval {
        if stand_pat >= beta {
            if stalemated(board, &mut search.move_buf) {
                return 0;
            }
            return stand_pat;
        }
        best = best.max(stand_pat);
        if stand_pat > alpha {
            alpha = stand_pat;
        }
    }

    board.generate_legal_moves(!in_check, &mut search.move_buf);
    if search.move_buf.is_empty() {
        if in_check {
            return -MATE_SCORE + ply as i32;
        }
        if stalemated(board, &mut search.move_buf) {
            return 0;
        }
        return best;
    }
    // The first capture is made, and its child probed, right after the picker
    // is built, so the entries are requested before the exchanges are worked
    // out. Not on Apple's CPUs, where this has not been timed.
    let early = crate::emit::vector_lists();
    if early && !in_check {
        for &mv in &search.move_buf {
            prefetch_child(key, board, mv, engine);
        }
    }
    let mut picker = MovePicker::new(
        board,
        engine,
        tt_move,
        None,
        None,
        &[None, None],
        None,
        in_check.then(|| node_threat_maps(board, &engine.search_params)),
        &mut search.move_buf,
    );

    if !early || in_check {
        prefetch_captures(key, board, &picker, engine);
    }

    #[cfg(feature = "limit")]
    let mut drained = engine.lim.is_some().then(|| {
        limit::qlist(board, search, engine, &mut picker, rep_stack, key, alpha, beta - alpha > 1, ply, in_check, static_eval.map(|se| se - alpha)).into_iter()
    });
    loop {
        #[cfg(feature = "limit")]
        let picked = match &mut drained {
            Some(it) => it.next(),
            None => picker.next(board, engine),
        };
        #[cfg(not(feature = "limit"))]
        let picked = picker.next(board, engine);
        let Some((mv, stage)) = picked else { break };
        // In check we need every evasion, even a losing capture.
        if !in_check && stage == Stage::Tt && !see_ge(board, mv, 0) {
            continue;
        }
        let early = prefetch_child(key, board, mv, engine);

        let undo = board.make_move(mv);
        let child_key = prefetched_child_key(early, key, board, mv, undo, engine);
        if let (false, Some(st)) = (crate::nnue::ROWS_LATE, board.nnue.as_deref()) {
            st.prefetch_pending();
        }
        rep_stack.push(child_key);
        let score = -quiescence(board, -beta, -alpha, search, engine, rep_stack, child_key, ply + 1, None, Some(mv));
        rep_stack.pop();
        board.undo_move(mv, undo);

        if search.stop {
            cold_path();
            return 0;
        }

        if score >= beta {
            engine
                .tt
                .store(
                    key,
                    0,
                    score_to_tt(score, ply),
                    raw_static_eval,
                    Bound::Lower,
                    Some(mv),
                    false,
                );
            return score;
        }
        best = best.max(score);
        if score > alpha {
            alpha = score;
            best_move = Some(mv);
        }
    }

    // In check with every evasion pruned cannot happen (evasions are not
    // pruned), so best > -INF here unless the position had no moves.
    let best = if best == -INF { alpha } else { best };
    let bound = if best <= alpha_orig { Bound::Upper } else { Bound::Exact };
    engine
        .tt
        .store(key, 0, score_to_tt(best, ply), raw_static_eval, bound, best_move.or(tt_move), false);
    best
}

fn order_moves(
    board: &Board,
    engine: &EngineState,
    moves: &mut Vec<Move>,
    tt_move: Option<Move>,
    counter_move: Option<Move>,
    prev_move: Option<Move>,
    killers: &[Option<Move>; 2],
    history: &HistoryTable,
) {
    let maps = node_threat_maps(board, &engine.search_params);
    moves.sort_by_cached_key(|m| {
        Reverse(move_order_score(
            board,
            engine,
            *m,
            tt_move,
            counter_move,
            prev_move,
            killers,
            history,
            &maps,
        ))
    });
}

fn is_capture_move(board: &Board, mv: Move) -> bool {
    mv.is_en_passant() || board.squares[mv.to() as usize].is_some()
}

/// Captures and queen promotions: the moves the picker stages by SEE and the
/// quiet-move pruning, LMR and history leave alone.
#[inline]
fn is_tactical_move(board: &Board, mv: Move) -> bool {
    mv.promotion() == Some(PieceType::Queen) || is_capture_move(board, mv)
}

/// Ordering score for a capture inside the bucket its `see_score` sign selects
/// (see `MovePicker::new`).
///
/// Winning captures go MVV-first: victim value, then the SEE margin, then the
/// cheapest attacker. The dearest victim is the most forcing winning capture
/// even when a cheaper one has the larger SEE margin -- an equal trade of
/// queens is a better first try than winning a pawn outright -- and SEE's
/// centipawn margin is only as exact as its swap sequence and order, so it
/// refines the order rather than choosing which piece to take.
///
/// Losing captures keep the opposite spirit: how close the trade is to equal
/// first (SEE nearest zero), then MVV/LVA. They are yielded after the quiets,
/// where the move worth trying is the sacrifice that is nearly sound.
fn capture_stage_score_from_see(board: &Board, mv: Move, see_score: i32) -> i32 {
    let victim = if mv.is_en_passant() {
        cold_path();
        piece_value(PieceType::Pawn)
    } else {
        board.squares[mv.to() as usize]
            .map(|p| piece_value(p.kind))
            .unwrap_or(0)
    };
    let attacker = board.squares[mv.from() as usize]
        .map(|p| piece_value(p.kind))
        .unwrap_or(piece_value(PieceType::Pawn));
    if see_score >= 0 {
        // 16x leaves SEE able to reorder only the 10cp knight/bishop step, so
        // it refines inside a victim tier; 1024x makes the attacker a pure
        // tie-break, capped below one SEE unit (the king value would other-
        // wise overflow it).
        (victim * 16 + see_score) * 1024 - attacker.min(1023)
    } else {
        see_score * 16 + victim - attacker
    }
}

/// Mailbox-scan SEE by recursive minimax: slow and simple, the reference for
/// the tests of the bitboard `see` and `see_ge` below.
#[cfg(test)]
mod see_reference {
    use super::*;

    fn piece_on_square(squares: &[Option<Piece>; 64], f: i8, r: i8) -> Option<(u8, Piece)> {
        if !in_bounds(f, r) {
            return None;
        }
        let sq = (r as u8) * 8 + (f as u8);
        squares[sq as usize].map(|p| (sq, p))
    }

    /// First blocker along `ray` over occupancy `occ`; `toward_high` says
    /// whether the ray runs toward higher bit indices from the target.
    fn first_blocker(ray: u64, occ: u64, toward_high: bool) -> Option<u8> {
        let blockers = ray & occ;
        if blockers == 0 {
            return None;
        }
        Some(if toward_high {
            blockers.trailing_zeros() as u8
        } else {
            63 - blockers.leading_zeros() as u8
        })
    }

    /// Directional slider probes in the same order as the old mailbox scan, so
    /// equal-valued attacker selection (and therefore x-ray reveal order) is
    /// unchanged. Rays: DIAG_RAYS = [(1,1),(-1,1),(1,-1),(-1,-1)],
    /// ORTHO_RAYS = [(0,1),(1,0),(0,-1),(-1,0)]; first two of each run toward
    /// higher bits.
    fn first_slider_attacker(
        squares: &[Option<Piece>; 64],
        occ: u64,
        target: u8,
        side: Color,
        dirs: &[(usize, bool, bool)],
        allowed: &[PieceType],
    ) -> Option<(u8, Piece)> {
        use crate::bitboard::{DIAG_RAYS, ORTHO_RAYS};
        let t = target as usize;
        for &(idx, diag, toward_high) in dirs {
            let ray = if diag { DIAG_RAYS[idx][t] } else { ORTHO_RAYS[idx][t] };
            if let Some(sq) = first_blocker(ray, occ, toward_high) {
                if let Some(p) = squares[sq as usize] {
                    if p.color == side && allowed.contains(&p.kind) {
                        return Some((sq, p));
                    }
                }
            }
        }
        None
    }

    fn least_valuable_attacker(
        squares: &[Option<Piece>; 64],
        occ: u64,
        target: u8,
        side: Color,
    ) -> Option<(u8, Piece)> {
        let tf = (target % 8) as i8;
        let tr = (target / 8) as i8;

        let pawn_rank = match side {
            Color::White => tr - 1,
            Color::Black => tr + 1,
        };
        for pawn_file in [tf - 1, tf + 1] {
            if let Some((sq, p)) = piece_on_square(squares, pawn_file, pawn_rank) {
                if p.color == side && p.kind == PieceType::Pawn {
                    return Some((sq, p));
                }
            }
        }

        for (df, dr) in [
            (1, 2),
            (2, 1),
            (2, -1),
            (1, -2),
            (-1, -2),
            (-2, -1),
            (-2, 1),
            (-1, 2),
        ] {
            if let Some((sq, p)) = piece_on_square(squares, tf + df, tr + dr) {
                if p.color == side && p.kind == PieceType::Knight {
                    return Some((sq, p));
                }
            }
        }

        const BISHOP_DIRS: &[(usize, bool, bool)] =
            &[(0, true, true), (2, true, false), (1, true, true), (3, true, false)];
        const ROOK_DIRS: &[(usize, bool, bool)] =
            &[(1, false, true), (3, false, false), (0, false, true), (2, false, false)];
        const QUEEN_DIRS: &[(usize, bool, bool)] = &[
            (0, true, true),
            (2, true, false),
            (1, true, true),
            (3, true, false),
            (1, false, true),
            (3, false, false),
            (0, false, true),
            (2, false, false),
        ];

        if let Some(attacker) =
            first_slider_attacker(squares, occ, target, side, BISHOP_DIRS, &[PieceType::Bishop])
        {
            return Some(attacker);
        }

        if let Some(attacker) =
            first_slider_attacker(squares, occ, target, side, ROOK_DIRS, &[PieceType::Rook])
        {
            return Some(attacker);
        }

        if let Some(attacker) =
            first_slider_attacker(squares, occ, target, side, QUEEN_DIRS, &[PieceType::Queen])
        {
            return Some(attacker);
        }

        for df in -1..=1 {
            for dr in -1..=1 {
                if df == 0 && dr == 0 {
                    continue;
                }
                if let Some((sq, p)) = piece_on_square(squares, tf + df, tr + dr) {
                    if p.color == side && p.kind == PieceType::King {
                        return Some((sq, p));
                    }
                }
            }
        }

        None
    }

    pub(super) fn see(board: &Board, mv: Move) -> i32 {
        if mv.is_castle() {
            return 0;
        }

        let mut squares = board.squares;
        let moving = match squares[mv.from() as usize] {
            Some(p) => p,
            None => return 0,
        };

        let mut occ = board.bb.occ_all();

        let captured = if mv.is_en_passant() {
            let cap_sq = if moving.color == Color::White { mv.to() - 8 } else { mv.to() + 8 };
            let c = squares[cap_sq as usize];
            squares[cap_sq as usize] = None;
            occ &= !(1u64 << cap_sq);
            c
        } else {
            squares[mv.to() as usize]
        };
        // A quiet move starts the swap from 0: nothing is won on arrival.
        let captured_value = captured.map(|c| piece_value(c.kind)).unwrap_or(0);

        squares[mv.from() as usize] = None;
        occ &= !(1u64 << mv.from());
        occ |= 1u64 << mv.to();
        let mut placed = moving;
        if let Some(promo) = mv.promotion() {
            placed.kind = promo;
        }
        squares[mv.to() as usize] = Some(placed);

        // Only a promotion changes the value of the capturing piece; a plain
        // capture must not be charged the pawn value.
        let promo_delta = mv.promotion()
            .map(|p| piece_value(p) - piece_value(PieceType::Pawn))
            .unwrap_or(0);

        captured_value + promo_delta - best_recapture(&squares, occ, mv.to(), board.side_to_move.opposite())
    }

    /// The most `side` can win by capturing on `target` with its least
    /// valuable attacker, or by leaving it alone (0). Plain minimax: nothing
    /// is cut short, so the size is right and not only the sign.
    fn best_recapture(squares: &[Option<Piece>; 64], occ: u64, target: u8, side: Color) -> i32 {
        let Some((from, attacker)) = least_valuable_attacker(squares, occ, target, side) else {
            return 0;
        };
        let taken = piece_value(squares[target as usize].unwrap().kind);
        let mut after = *squares;
        after[from as usize] = None;
        after[target as usize] = Some(attacker);
        let reply = best_recapture(&after, occ & !(1u64 << from), target, side.opposite());
        (taken - reply).max(0)
    }
}

/// Pick the attacker the original direction-ordered scan would find first
/// when several sliders of one kind hit the target. Only one live attacker
/// can sit on each ray, so the first ray (in the old probe order) holding a
/// candidate decides. Keeping this order keeps x-ray reveals, and therefore
/// every SEE value, identical to the mailbox implementation.
#[inline(always)]
fn pick_slider(cands: u64, t: usize, order: &[(bool, usize)]) -> u64 {
    use crate::bitboard::{DIAG_RAYS, ORTHO_RAYS};
    if cands & (cands - 1) == 0 {
        return cands;
    }
    for &(diag, d) in order {
        let ray = if diag { DIAG_RAYS[d][t] } else { ORTHO_RAYS[d][t] };
        let m = cands & ray;
        if m != 0 {
            return m;
        }
    }
    cands & cands.wrapping_neg()
}

const SEE_BISHOP_ORDER: &[(bool, usize)] = &[(true, 0), (true, 2), (true, 1), (true, 3)];
const SEE_ROOK_ORDER: &[(bool, usize)] = &[(false, 1), (false, 3), (false, 0), (false, 2)];
const SEE_QUEEN_ORDER: &[(bool, usize)] = &[
    (true, 0),
    (true, 2),
    (true, 1),
    (true, 3),
    (false, 1),
    (false, 3),
    (false, 0),
    (false, 2),
];

/// The piece of `mine` (attackers of `t` by one side, `p` its pieces by kind)
/// that takes next, and its value: the least valuable kind, found without a
/// branch per kind.
#[inline(always)]
fn least_valuable(mine: u64, p: &[u64; 6], t: usize) -> (u64, i32) {
    const VALUES: [i32; 8] = [100, 320, 330, 500, 900, 20_000, 0, 0];
    let mut kinds = 1 << 6;
    for (k, &b) in p.iter().enumerate() {
        kinds |= ((mine & b != 0) as u32) << k;
    }
    let k = kinds.trailing_zeros() as usize;
    let cands = if k < 6 { mine & p[k] } else { mine };
    // Several sliders of a kind: the order of the rays decides which.
    let bit = if cands & (cands - 1) != 0 && (2..=4).contains(&k) {
        pick_slider(cands, t, [SEE_BISHOP_ORDER, SEE_ROOK_ORDER, SEE_QUEEN_ORDER][k - 2])
    } else {
        cands & cands.wrapping_neg()
    };
    (bit, VALUES[k])
}

/// Static exchange evaluation with a bitboard attackers-to-square set:
/// all attackers are computed once, x-rays are added by recomputing slider
/// attacks after any non-knight attacker leaves its square, and the least
/// valuable attacker is found by scanning piece-type bitboards in order.
/// Values match `see_reference::see` exactly (checked by a differential test).
///
/// Works for quiet moves too: the initial gain is 0 (plus any promotion
/// gain), then the opponent may capture the moved piece on `to` and the swap
/// proceeds as for captures. Castling returns 0. Capture values are unchanged.
fn see(board: &Board, mv: Move) -> i32 {
    use crate::bitboard::{Onto, king_attacks, knight_attacks, pawn_attackers};

    if mv.is_castle() {
        cold_path();
        return 0;
    }

    let moving = match board.squares[mv.from() as usize] {
        Some(p) => p,
        None => return 0,
    };

    let mut occ = board.bb.occ_all();

    let captured = if mv.is_en_passant() {
        cold_path();
        let cap_sq = if moving.color == Color::White { mv.to() - 8 } else { mv.to() + 8 };
        occ &= !(1u64 << cap_sq);
        board.squares[cap_sq as usize]
    } else {
        board.squares[mv.to() as usize]
    };
    // A quiet move starts the swap from 0: nothing is won on arrival.
    let captured_value = captured.map(|c| piece_value(c.kind)).unwrap_or(0);

    occ &= !(1u64 << mv.from());
    occ |= 1u64 << mv.to();
    let placed_kind = mv.promotion().unwrap_or(moving.kind);

    // Only a promotion changes the value of the capturing piece; a plain
    // capture must not be charged the pawn value.
    let promo_delta = mv.promotion()
        .map(|p| piece_value(p) - piece_value(PieceType::Pawn))
        .unwrap_or(0);

    // `gain`: what the side that just captured has won if the swap ends here.
    // Either side may stop before any capture, so this is a minimax along one
    // line, kept as a window seen from the side that just captured: `best` is
    // the most it can still get, `sure` what an earlier stop already gives it.
    let mut gain = captured_value + promo_delta;
    let mut best = gain;
    let mut sure = -i32::MAX;
    let mut flipped = false;

    let pc = &board.bb.pieces;
    let t = mv.to() as usize;
    let diag_sliders = pc[0][2] | pc[0][4] | pc[1][2] | pc[1][4];
    let ortho_sliders = pc[0][3] | pc[0][4] | pc[1][3] | pc[1][4];
    let onto = Onto::new(t, diag_sliders, ortho_sliders);
    let mut attackers = (pawn_attackers(0, t) & pc[0][0])
        | (pawn_attackers(1, t) & pc[1][0])
        | (knight_attacks(t) & (pc[0][1] | pc[1][1]))
        | (king_attacks(t) & (pc[0][5] | pc[1][5]))
        | onto.sliders(occ);

    let mut side = board.side_to_move.opposite();
    let mut occupant_value = piece_value(placed_kind);

    loop {
        // Pieces already used (and the captured en-passant pawn / mover)
        // are no longer in `occ`.
        attackers &= occ;
        let c = color_index(side);
        let mine = attackers & board.bb.occ[c];
        if mine == 0 {
            break;
        }

        // Once a recapture exists its gain depends on the occupant, not
        // the recapturing piece. Only pick that piece for a further swap.
        gain = occupant_value - gain;
        // This capture wins its side no more than an earlier choice already
        // gives it, and the replies can only lower it: the rest cannot
        // change the result. (Stopping because the sign is settled would
        // return a wrong size.)
        if gain <= -best {
            break;
        }
        (best, sure) = (gain.min(-sure), -best);
        flipped = !flipped;

        let (bit, value) = least_valuable(mine, &pc[c], t);
        occ &= !bit;
        // Any piece but a knight can uncover a slider behind it. Which kind
        // left is hard to predict, so both lines are looked up again; for
        // the ones it did not stand on that changes nothing.
        attackers |= onto.sliders(occ);
        occupant_value = value;
        side = side.opposite();
    }

    if flipped { -best } else { best }
}

/// Thresholded SEE: returns `see(board, mv) >= threshold` while building only
/// as much of the swap list as the answer needs. The value at each ply is
/// `min(gain[d], -A[d + 1])`, so the test alternates between
/// `gain >= bound` and `gain <= bound`, flipping the bound's sign every ply.
fn see_ge(board: &Board, mv: Move, threshold: i32) -> bool {
    use crate::bitboard::{Onto, king_attacks, knight_attacks, pawn_attackers};

    if mv.is_castle() {
        cold_path();
        return 0 >= threshold;
    }

    let moving = match board.squares[mv.from() as usize] {
        Some(p) => p,
        None => return 0 >= threshold,
    };

    let mut occ = board.bb.occ_all();

    let captured = if mv.is_en_passant() {
        cold_path();
        let cap_sq = if moving.color == Color::White { mv.to() - 8 } else { mv.to() + 8 };
        occ &= !(1u64 << cap_sq);
        board.squares[cap_sq as usize]
    } else {
        board.squares[mv.to() as usize]
    };
    let captured_value = captured.map(|c| piece_value(c.kind)).unwrap_or(0);

    occ &= !(1u64 << mv.from());
    occ |= 1u64 << mv.to();
    let placed_kind = mv.promotion().unwrap_or(moving.kind);

    let promo_delta = mv.promotion()
        .map(|p| piece_value(p) - piece_value(PieceType::Pawn))
        .unwrap_or(0);

    let mut gain = captured_value + promo_delta;
    if gain < threshold {
        return false;
    }
    // Even losing the piece immediately meets the threshold. No attack
    // lookup is needed, including when there is no legal recapture.
    let mut occupant_value = piece_value(placed_kind);
    if gain - occupant_value >= threshold {
        return true;
    }
    // `ge` selects the running bound: true tests `gain >= bound`,
    // false tests `gain <= bound`.
    let mut ge = false;
    let mut bound = -threshold;

    let pc = &board.bb.pieces;
    let t = mv.to() as usize;
    let diag_sliders = pc[0][2] | pc[0][4] | pc[1][2] | pc[1][4];
    let ortho_sliders = pc[0][3] | pc[0][4] | pc[1][3] | pc[1][4];
    let onto = Onto::new(t, diag_sliders, ortho_sliders);
    let mut attackers = (pawn_attackers(0, t) & pc[0][0])
        | (pawn_attackers(1, t) & pc[1][0])
        | (knight_attacks(t) & (pc[0][1] | pc[1][1]))
        | (king_attacks(t) & (pc[0][5] | pc[1][5]))
        | onto.sliders(occ);

    let mut side = board.side_to_move.opposite();
    // At most 31 pieces can recapture.
    for _ in 1..32 {
        attackers &= occ;
        let c = color_index(side);
        let mine = attackers & board.bb.occ[c];
        // No recapture: the last real gain entry is the final result, and it
        // already passed the check that switched to this ply's bound.
        if mine == 0 {
            return !ge;
        }

        gain = occupant_value - gain;
        if ge {
            if gain < bound {
                return false;
            }
        } else if gain <= bound {
            return true;
        }
        ge = !ge;
        bound = -bound;

        let (bit, value) = least_valuable(mine, &pc[c], t);
        occ &= !bit;
        // Any piece but a knight can uncover a slider behind it. Which kind
        // left is hard to predict, so both lines are looked up again; for
        // the ones it did not stand on that changes nothing.
        attackers |= onto.sliders(occ);
        occupant_value = value;
        side = side.opposite();
    }
    !ge
}

fn move_order_score(
    board: &Board,
    engine: &EngineState,
    mv: Move,
    tt_move: Option<Move>,
    counter_move: Option<Move>,
    prev_move: Option<Move>,
    killers: &[Option<Move>; 2],
    history: &HistoryTable,
    maps: &ThreatMaps,
) -> i32 {
    if Some(mv) == tt_move {
        return 2_000_000;
    }

    if is_capture_move(board, mv) {
        let see_score = see(board, mv);
        return 1_000_000 + see_score * 12;
    }

    if Some(mv) == killers[0] {
        return 900_000;
    }
    if Some(mv) == counter_move {
        return 850_000;
    }
    if Some(mv) == killers[1] {
        return 800_000;
    }

    let promo = mv.promotion()
        .map(piece_value)
        .unwrap_or(0)
        .saturating_sub(piece_value(PieceType::Pawn));
    let castle = if mv.is_castle() { 10 } else { 0 };
    let continuation = continuation_history_score(engine, board, prev_move, mv);
    let params = &engine.search_params;
    let threats = history_threats(maps, params);
    let bonus = params.threat_escape_bonus;
    let escape = threat_escape_bonus(board, maps, threatened_pieces(board, maps, bonus), mv, bonus);
    history_score(history, board.side_to_move, threats, mv) + continuation / 2 + promo + castle + escape
}

pub(crate) fn piece_value(kind: PieceType) -> i32 {
    match kind {
        PieceType::Pawn => 100,
        PieceType::Knight => 320,
        PieceType::Bishop => 330,
        PieceType::Rook => 500,
        PieceType::Queen => 900,
        PieceType::King => 20_000,
    }
}

/// What each search rule promises, checked in recorded searches.
#[cfg(test)]
#[path = "search_rules.rs"]
mod rules;

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    const PLAIN: LateQuiet = LateQuiet {
        extra: false, gives_check: false, history: 0, cut_node: false,
        pv_node: false, was_pv: false, improving: true, near_alpha: false,
    };

    #[test]
    fn fullness_counts_the_pieces_of_both_sides() {
        for (fen, want) in [
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 22),
            ("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 13),
            ("r3kb1r/pppppppp/8/8/8/8/PPPPPPPP/R1BQK2R b KQkq - 0 1", -5),
            ("4k3/pppppppp/8/8/8/8/PPPPPPPP/4K3 w - - 0 1", -22),
        ] {
            let mut board = Board::new();
            board.set_fen(fen);
            assert_eq!(fullness(&board), want, "{fen}");
        }
        for full in [-22, 0, 7, 22] {
            assert_eq!(by_fullness(200, full), 200 + 2 * crate::tunables::margin_full_pct() * full / 22);
        }
    }

    #[test]
    fn window_edges_step_for_ordinary_scores_and_open_for_decided_ones() {
        for fails in [1, ASPIRATION_STEP_FAILS] {
            assert_eq!(widened_edge(120, 150, 40, fails), 160);
            assert_eq!(-widened_edge(-80, -50, 40, fails), 40);
        }
        assert_eq!(widened_edge(120, 150, 40, ASPIRATION_STEP_FAILS + 1), INF);
        // A tablebase win less a pruning margin.
        assert_eq!(widened_edge(120, 24_387, 40, 1), INF);
        assert_eq!(-widened_edge(120, MATE_SCORE - 5, 40, 1), -INF);
        // A mate score that did not hold: the edge is far above the new score.
        assert_eq!(-widened_edge(-(MATE_SCORE - 45), -30, 40, 1), -INF);
    }

    /// A mate appearing at depth 9 to 14 restarted these searches about 700
    /// times per depth.
    #[test]
    fn a_new_mate_does_not_restart_the_search_hundreds_of_times() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let mut engine = EngineState::new();
            let mut board = Board::new();
            for fen in ["6Q1/5pp1/4b1k1/7p/2pp4/3P3q/4P2P/5K2 w - - 1 49", "k7/8/8/3K4/2Q5/8/8/8 w - - 0 1"] {
                handle_position(&format!("position fen {fen}"), &mut board, &mut engine);
                ROOT_SEARCHES.with(|n| n.set(0));
                assert!(handle_go("go depth 14", &mut board, &mut engine).is_some());
                let n = ROOT_SEARCHES.with(|n| n.get());
                assert!((14..14 * 9).contains(&n), "{fen}: {n} root searches");
            }
        }).unwrap().join().unwrap();
    }

    #[test]
    fn a_stale_entry_counts_from_its_gap_and_depth_on() {
        for (depth, entry) in [(9, 0), (20, 1), (40, 0)] {
            assert!(!stale_entry(depth, entry, 0, 8), "depth {depth}, entry {entry}");
        }
        assert!(stale_entry(8, 4, 4, 8) && !stale_entry(8, 5, 4, 8) && !stale_entry(7, 0, 4, 8));
        assert!(!stale_entry(9, 7, 1, 8) && stale_entry(9, 6, 1, 8), "a gap below 3 counts as 3");
    }

    #[test]
    fn lmr_terms_move_the_total_by_their_own_amount() {
        use crate::tunables as t;
        let p = SearchParams::default();
        let table = build_lmr_table();
        for (depth, m) in [(3, 3), (6, 11), (12, 20), (30, 40)] {
            let base = table[depth][m];
            // Expected all-nodes (neither cut nor PV node), PLAIN among them,
            // carry a depth-scaled term of their own, 0 by default.
            let all_node = t::lmr_all_node_slope_1024() * (depth as i32 - t::lmr_all_node_min_depth()).max(0);
            assert_eq!(PLAIN.reduction(base, depth as i32, &p), base + all_node);
            let r = |q: LateQuiet| q.reduction(base, depth as i32, &p) - base - all_node;
            assert_eq!(r(LateQuiet { extra: true, ..PLAIN }), t::lmr_extra_1024());
            assert_eq!(r(LateQuiet { gives_check: true, ..PLAIN }), -t::lmr_check_1024());
            assert_eq!(r(LateQuiet { history: 77, ..PLAIN }), -77);
            assert_eq!(r(LateQuiet { cut_node: true, ..PLAIN }) + all_node, p.lmr_cut_node_1024);
            assert_eq!(r(LateQuiet { pv_node: true, ..PLAIN }) + all_node, -p.lmr_pv_node_1024);
            assert_eq!(r(LateQuiet { was_pv: true, ..PLAIN }), -t::tt_pv_lmr_1024());
            assert_eq!(r(LateQuiet { improving: false, ..PLAIN }), p.lmr_not_improving * 1024 + t::lmr_not_improving_1024());
            assert_eq!(r(LateQuiet { near_alpha: true, ..PLAIN }), -t::lmr_child_eval_1024());
        }
    }

    /// A term of x / 1024 ply must change the whole-ply reduction for about
    /// x in 1024 of the (depth, move) pairs. With the table rounded to whole
    /// plies it changed all of them or none.
    #[test]
    fn lmr_small_terms_survive_the_rounding() {
        let table = build_lmr_table();
        let mut cells = 0;
        let mut moved = [0; 3];
        for depth in 6..40usize {
            for m in 3..LMR_MAX_MOVES {
                // Far from both clamps, so only the rounding is tested.
                let base = table[depth][m] + 20 * 1024;
                let plies = |r: i32| whole_plies(r, 64);
                cells += 1;
                for (k, x) in [crate::tunables::lmr_not_improving_1024(), 64, 512].into_iter().enumerate() {
                    moved[k] += plies(base + x) - plies(base);
                }
            }
        }
        for (k, x) in [crate::tunables::lmr_not_improving_1024(), 64, 512].into_iter().enumerate() {
            let expected = cells * x / 1024;
            assert!((moved[k] - expected).abs() <= cells / 40, "term {x}: {} of {cells}, expected {expected}", moved[k]);
        }
    }


    #[test]
    fn clock_limits_honour_movestogo() {
        // 40/15 at the start: a fortieth of the clock, not a twentieth.
        let (soft, hard) = clock_limits(900_000, 0, Some(40), 10, 100, None, 0);
        assert_eq!(soft, 899_990 / 40);
        assert!(hard >= soft && hard <= 899_990 * 4 / 5);
        // 40/2 near the end of a period: 3 moves left.
        let (soft, _) = clock_limits(12_000, 0, Some(3), 10, 100, None, 0);
        assert_eq!(soft, 11_990 / 3);
        // Last move before the time control may use most of the clock.
        let (soft, hard) = clock_limits(5_000, 0, Some(1), 10, 100, None, 0);
        assert_eq!(hard, 4_990 * 4 / 5);
        assert!(soft <= hard);
        // A silly movestogo is capped.
        assert_eq!(clock_limits(800_000, 0, Some(1000), 0, 100, None, 0).0, 800_000 / MAX_MOVES_TO_GO);
        // Sudden death and increment: unchanged default estimate.
        assert_eq!(clock_limits(60_000, 0, None, 10, 100, None, 0).0, 59_990 / DEFAULT_MOVES_TO_GO);
        assert_eq!(clock_limits(60_000, 1_000, None, 10, 100, None, 0).0, 59_990 / DEFAULT_MOVES_TO_GO + 1_000);
    }

    #[test]
    fn clock_limits_scale_base_allocation() {
        // 120+1, sudden death: (time/20 + inc) * 107%.
        let (soft, hard) = clock_limits(120_000, 1_000, None, 10, 107, None, 0);
        assert_eq!(soft, (119_990 / DEFAULT_MOVES_TO_GO + 1_000) * 107 / 100);
        assert_eq!(hard, soft * HARD_LIMIT_FACTOR);
        // 100 = the old allocation.
        assert_eq!(clock_limits(120_000, 1_000, None, 10, 100, None, 0).0, 119_990 / DEFAULT_MOVES_TO_GO + 1_000);
        // The caps still hold: increment bigger than the clock.
        let (soft, hard) = clock_limits(2_000, 5_000, None, 0, 200, None, 0);
        assert_eq!(soft, 1_000);
        assert!(hard <= 2_000 * 4 / 5);
    }

    #[test]
    fn opponent_clock_adjusts_only_the_soft_budget() {
        let clock = |opponent, weight| {
            clock_limits(60_000, 0, Some(20), 0, 100, opponent, weight)
        };
        let (soft, hard) = clock(None, 25);
        assert_eq!(clock(Some((60_000, 0)), 25), (soft, hard));
        assert_eq!(clock(Some((20_000, 0)), 0), (soft, hard));
        assert_eq!(clock(Some((20_000, 0)), 25), (soft + 375, hard));
        assert_eq!(clock(Some((20_000, 0)), -25), (soft - 375, hard));
        assert_eq!(clock(Some((20_000, 2_000)), 25), (soft, hard));
        assert!(clock(Some((60_000, 3_000)), 25).0 < soft);
    }

    #[test]
    fn opponent_clock_preserves_caps_and_a_nonzero_budget() {
        let capped = clock_limits(1_000, 900, Some(2), 0, 107, Some((0, 0)), 50);
        assert_eq!(capped, (500, 800));
        let last_move = clock_limits(1_000, 900, Some(1), 0, 107, Some((0, 0)), 50);
        assert_eq!(last_move, (800, 800));
        assert_eq!(clock_limits(0, 0, Some(1), 10, 107, Some((u64::MAX, u64::MAX)), 50), (1, 1));
    }

    /// The board with only the given [colour][kind] bitboards kept.
    fn bb_subset(bb: &crate::bitboard::BoardBB, keep: impl Fn(usize, usize) -> bool) -> crate::bitboard::BoardBB {
        let mut out = *bb;
        for c in 0..2 {
            for k in 0..6 {
                if !keep(c, k) {
                    out.pieces[c][k] = 0;
                }
            }
        }
        out
    }

    /// Each correction key depends on exactly its slice of the position.
    #[test]
    fn corr_keys_depend_only_on_their_slice() {
        let mut board = Board::new();
        board.set_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
        let bb = board.bb;
        let keys = corr_keys(&bb);
        let slices: [(usize, &dyn Fn(usize, usize) -> bool); CK_COUNT] = [
            (CK_PAWN, &|_, k| k == 0),
            (CK_NONPAWN[0], &|c, k| c == 0 && k != 0),
            (CK_NONPAWN[1], &|c, k| c == 1 && k != 0),
            (CK_MINOR, &|_, k| matches!(k, 1 | 2 | 5)),
        ];
        for (slot, keep) in slices {
            assert_eq!(keys[slot], corr_keys(&bb_subset(&bb, keep))[slot], "slot {slot}");
            // Removing any one piece of the slice changes the key.
            for c in 0..2 {
                for k in 0..6 {
                    if keep(c, k) && bb.pieces[c][k] != 0 {
                        let mut less = bb;
                        less.pieces[c][k] &= less.pieces[c][k] - 1;
                        assert_ne!(keys[slot], corr_keys(&less)[slot], "slot {slot} c {c} k {k}");
                    }
                }
            }
        }
    }

    /// Keys from the incrementally kept bitboards equal keys from scratch
    /// along random games rich in castling, en passant and promotions, after
    /// every make and every undo; and distinct pawn structures spread over
    /// the table.
    #[test]
    fn corr_keys_after_random_moves_match_from_scratch() {
        let fens = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/1P4P1/8/2pPp3/8/8/1p4p1/R3K2R w KQkq e6 0 1",
            "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ];
        let (mut castles, mut eps, mut promos) = (0, 0, 0);
        let mut rng = 0x1234_5678_9abc_def1u64;
        let mut legal = Vec::new();
        let mut pawn_structs = std::collections::HashMap::new();
        for fen in fens {
            for _ in 0..40 {
                let mut board = Board::new();
                board.set_fen(fen);
                let mut line: Vec<(Move, Undo, [u64; CK_COUNT])> = Vec::new();
                for _ in 0..80 {
                    board.generate_legal_moves(false, &mut legal);
                    if legal.is_empty() {
                        break;
                    }
                    let special: Vec<Move> = legal
                        .iter()
                        .copied()
                        .filter(|m| m.is_castle() || m.is_en_passant() || m.promotion().is_some())
                        .collect();
                    let r = crate::tt::splitmix64(&mut rng);
                    let mv = if !special.is_empty() && r % 3 == 0 {
                        special[(r >> 8) as usize % special.len()]
                    } else {
                        legal[(r >> 8) as usize % legal.len()]
                    };
                    castles += mv.is_castle() as u32;
                    eps += mv.is_en_passant() as u32;
                    promos += mv.promotion().is_some() as u32;
                    let before = corr_keys(&board.bb);
                    let undo = board.make_move(mv);
                    let keys = corr_keys(&board.bb);
                    assert_eq!(keys, corr_keys(&board.recompute_bb()), "after {mv:?} from {fen}");
                    let pawns = (board.bb.pieces[0][0], board.bb.pieces[1][0]);
                    pawn_structs.insert(pawns, CorrIdx::new(&board, Some(mv)).slots[CK_PAWN]);
                    line.push((mv, undo, before));
                }
                while let Some((mv, undo, before)) = line.pop() {
                    board.undo_move(mv, undo);
                    assert_eq!(corr_keys(&board.bb), before);
                    assert_eq!(before, corr_keys(&board.recompute_bb()));
                }
            }
        }
        assert!(castles > 0 && eps > 0 && promos > 0, "{castles} {eps} {promos}");
        // n structures into CORR_SIZE slots: expect about n - n^2 / (2 * size) distinct.
        let n = pawn_structs.len() as f64;
        let distinct = pawn_structs.values().collect::<std::collections::HashSet<_>>().len() as f64;
        let expected = CORR_SIZE as f64 * (1.0 - (-n / CORR_SIZE as f64).exp());
        assert!(n > 2000.0 && distinct > 0.97 * expected, "n {n} distinct {distinct} expected {expected}");
    }

    #[test]
    fn mate_beats_fifty_move_rule() {
        let mut board = Board::new();
        // Black is mated on the move that brings the halfmove clock to 100.
        board.set_fen("R5k1/5ppp/8/8/8/8/5PPP/6K1 b - - 100 80");
        assert_eq!(fifty_move_score(&mut board, 1), -MATE_SCORE + 1);
        // In check with a way out: still a 50-move draw.
        board.set_fen("R5k1/5pp1/8/8/8/8/5PPP/6K1 b - - 100 80");
        assert_eq!(fifty_move_score(&mut board, 1), 0);
        board.set_fen("6k1/5ppp/8/8/8/8/5PPP/R5K1 b - - 100 80");
        assert_eq!(fifty_move_score(&mut board, 1), 0);
    }

    #[test]
    fn prefetch_key_matches_rebuilt_hash() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let engine = EngineState::new();
            let z = &engine.zobrist;
            let mut board = Board::new();
            let mut moves = Vec::new();
            for fen in [
                "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
                "4k3/P7/8/3pP3/8/8/8/4K3 w - d6 0 1",
                "4k3/5p2/8/4P3/8/8/8/4K3 b - - 0 1",
                "4k3/8/3p4/4P3/8/8/8/4K3 w - - 0 1",
            ] {
                board.set_fen(fen);
                let key = board_hash(&board, z);
                board.generate_legal_moves(false, &mut moves);
                for &mv in &moves {
                    let early = approx_child_hash(key, &board, mv, z);
                    let undo = board.make_move(mv);
                    let actual = prefetched_child_key(early, key, &board, mv, undo, &engine);
                    assert_eq!(actual, board_hash(&board, z), "{fen} {}", move_to_uci(mv));
                    board.undo_move(mv, undo);
                }
            }
        }).unwrap().join().unwrap();
    }

    #[test]
    fn warm_mate_does_not_survive_a_shorter_fifty_move_horizon() {
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut engine = EngineState::new();
                engine.set_hash(1);
                let mut board = Board::new();
                let mut search = |clock, depth| {
                    handle_position(
                        &format!("position fen k7/8/2K5/2Q5/8/8/8/8 b - - {clock} 2"),
                        &mut board, &mut engine,
                    );
                    handle_go(&format!("go depth {depth}"), &mut board, &mut engine);
                    LAST_SEARCH_SCORE.with(|s| s.get())
                };
                assert!(search(0, 4) <= -MATE_SCORE + 1000);
                assert!(search(98, 1).abs() < MATE_SCORE - 1000);
                assert_eq!(search(98, 2), 0);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// A tablebase bound kept in the TT from a lower fifty-move clock must not
    /// decide the node once the clock leaves no time for the win: either sign,
    /// negamax and quiescence, read here or carried up from a capture.
    #[test]
    fn warm_tablebase_bound_does_not_survive_the_fifty_move_clock() {
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let win = syzygy::TB_WIN;
                // Black is lost, White is won; at clock 99 no move mates or captures.
                for (fen, sign) in [("k7/8/8/8/8/8/7Q/7K b - -", -1), ("k7/8/8/8/8/8/7Q/7K w - -", 1)] {
                    let bound = if sign > 0 { Bound::Lower } else { Bound::Upper };
                    let (alpha, beta) = if sign > 0 { (0, 1) } else { (-1, 0) };
                    let run = |clock: u32, distance: Option<i32>, qsearch: bool| {
                        let mut engine = EngineState::new();
                        engine.set_hash(1);
                        let mut board = Board::new();
                        board.set_fen(&format!("{fen} {clock} 80"));
                        let key = board_hash(&board, &engine.zobrist);
                        if let Some(d) = distance {
                            engine.tt.store(key, 20, score_to_tt(sign * (win - 1 - d), 1), None, bound, None, false);
                        }
                        let (mut search, mut reps) = (Search::new(None), vec![key]);
                        if qsearch {
                            quiescence(&mut board, alpha, beta, &mut search, &mut engine, &mut reps, key, 1, None, None)
                        } else {
                            negamax(&mut board, 4, alpha, beta, 1, &mut search, &mut engine, &mut reps, key, None, true, None, false)
                        }
                    };
                    for qsearch in [false, true] {
                        // In time: the bound cuts.
                        assert_eq!(run(0, Some(0), qsearch), sign * (win - 1));
                        assert_eq!(run(50, Some(10), qsearch), sign * (win - 11));
                        // Too late: as with an empty table.
                        for distance in [0, 2, 10] {
                            assert_eq!(run(99, Some(distance), qsearch), run(99, None, qsearch), "{fen} {distance} {qsearch}");
                        }
                    }
                    // A draw, or White's own eval by static pruning.
                    assert!(run(99, None, false).abs() < 1000);
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// The same through the real tables: the clock-0 search fills the TT.
    #[test]
    fn warm_tablebase_probe_does_not_survive_the_fifty_move_clock() {
        let Some(path) = syzygy::test_tb_path() else { return };
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                for (stm, sign, alpha) in [("b", -1, -1), ("w", 1, 0)] {
                    let mut engine = EngineState::new();
                    engine.set_hash(1);
                    engine.syzygy = Some(Arc::new(syzygy::Tablebases::open(&path)));
                    let mut run = |clock| {
                        let mut board = Board::new();
                        board.set_fen(&format!("k7/8/8/8/8/8/7Q/7K {stm} - - {clock} 80"));
                        let key = board_hash(&board, &engine.zobrist);
                        let (mut search, mut reps) = (Search::new(None), vec![key]);
                        negamax(&mut board, 4, alpha, alpha + 1, 1, &mut search, &mut engine, &mut reps, key, None, true, None, false)
                    };
                    assert_eq!(run(0), sign * (syzygy::TB_WIN - 1));
                    // Black: every move draws. White: static pruning gives its eval.
                    let late = run(99);
                    assert!(if sign < 0 { late == 0 } else { late.abs() < 1000 }, "{late}");
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn tables_budget_is_a_small_capped_share() {
        for won in [true, false] {
            assert_eq!(tables_budget(1, won), 1);
            assert_eq!(tables_budget(40, won), 10);
            for soft in 1..20_000 {
                assert!((1..=soft).contains(&tables_budget(soft, won)));
            }
        }
        assert_eq!((tables_budget(800, true), tables_budget(800, false)), (100, 200));
        assert_eq!((tables_budget(48_000, true), tables_budget(48_000, false)), (1000, 2000));
    }

    #[test]
    fn settled_roots_are_played_quickly_on_the_clock_only() {
        let Some(path) = syzygy::test_tb_path() else { return };
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(move || {
            let clock = "go wtime 720000 btime 720000 winc 8000 binc 8000";
            let mut board = Board::new();
            let mut engine = EngineState::new();
            engine.syzygy = Some(Arc::new(syzygy::Tablebases::open(&path)));
            // Won, drawn and lost: the normal soft target is over 40 s.
            for fen in ["1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1", "4k3/7R/r7/3KP3/8/8/8/8 b - - 0 1", "8/8/3k4/8/3r4/8/8/K6Q b - - 0 1"] {
                handle_position(&format!("position fen {fen}"), &mut board, &mut engine);
                let start = Instant::now();
                assert!(handle_go(clock, &mut board, &mut engine).is_some());
                assert!(start.elapsed() < Duration::from_secs(5), "{fen}");
            }
            // With the clock nearly gone the win still moves on: Kxb3.
            handle_position("position fen 7k/8/8/8/8/1r6/2K5/3Q4 w - - 4 1", &mut board, &mut engine);
            assert_eq!(handle_go("go wtime 12 btime 12", &mut board, &mut engine).as_deref(), Some("c2b3"));
        }).unwrap().join().unwrap();
    }

    #[test]
    fn moves_that_allow_a_threefold_are_seen() {
        let mut board = Board::new();
        let mut engine = EngineState::new();
        handle_position("position startpos moves g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1", &mut board, &mut engine);
        let key = board_hash(&board, &engine.zobrist);
        let mut moves = Vec::new();
        board.generate_legal_moves(false, &mut moves);
        let bad: Vec<String> = moves.into_iter().filter(|&mv| allows_threefold(&mut board, &engine, key, mv)).map(move_to_uci).collect();
        // f6g8 is the third start position itself.
        assert_eq!(bad, ["f6g8"]);
        assert_eq!(board_hash(&board, &engine.zobrist), key);
        // One move earlier the reply f6g8 is what would complete it.
        handle_position("position startpos moves g1f3 g8f6 f3g1 f6g8 g1f3 g8f6", &mut board, &mut engine);
        let key = board_hash(&board, &engine.zobrist);
        let back = crate::movegen::parse_uci_move(&mut board, "f3g1").unwrap();
        assert!(allows_threefold(&mut board, &engine, key, back));
    }

    #[test]
    fn horizon_stalemate_is_a_draw() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let mut engine = EngineState::new();
            engine.use_nnue = false;
            let mut board = Board::new();
            // c8=Q stalemates; c8=R mates next move.
            handle_position("position fen 8/k1P5/2K5/8/8/8/8/8 w - - 0 1", &mut board, &mut engine);
            assert_eq!(handle_go("go depth 1", &mut board, &mut engine).as_deref(), Some("c7c8r"));
            for (fen, expected) in [
                ("k7/2Q5/2K5/8/8/8/8/8 b - - 0 1", true),
                ("k7/2Q5/2K5/8/7p/8/8/8 b - - 0 1", false), // pawn can move
                ("k7/2Q5/2K5/8/7p/7P/8/8 b - - 0 1", true), // pawn blocked
                ("k7/8/2K5/2Q5/8/8/8/8 b - - 0 1", false),  // Kb8
            ] {
                board.set_fen(fen);
                assert_eq!(stalemated(&mut board, &mut Vec::new()), expected, "{fen}");
            }
            // The call before a quiet stand-pat cutoff, not only the detector.
            board.set_fen("k7/2Q5/2K5/8/8/8/8/8 b - - 0 1");
            let key = board_hash(&board, &engine.zobrist);
            let score = quiescence(
                &mut board, -20_001, -20_000, &mut Search::new(None), &mut engine, &mut vec![key], key, 3, None, None,
            );
            assert_eq!(score, 0);
        }).unwrap().join().unwrap();
    }

    #[test]
    fn two_knights_mate_or_draw() {
        let score = |fen: &str| {
            let mut board = Board::new();
            board.set_fen(fen);
            assert!(is_insufficient_material(&board));
            insufficient_material_score(&mut board, 3)
        };
        assert_eq!(score("5N1k/5K2/8/4N3/8/8/8/8 w - - 0 1"), MATE_SCORE - 4); // Ng6#
        assert_eq!(score("5N1k/5K2/6N1/8/8/8/8/8 b - - 1 1"), -MATE_SCORE + 3);
        assert_eq!(score("7k/5K2/8/5N2/8/8/8/7N b - - 0 1"), 0);
        assert_eq!(score("8/8/4k3/8/8/3KNN2/8/8 w - - 0 1"), 0);
        assert_eq!(score("8/8/4k3/8/8/3KN3/8/8 w - - 0 1"), 0);
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let mut board = Board::new();
            let mut engine = EngineState::new();
            handle_position("position fen 5N1k/5K2/8/4N3/8/8/8/8 w - - 0 1", &mut board, &mut engine);
            assert_eq!(handle_go("go depth 1", &mut board, &mut engine).as_deref(), Some("e5g6"));
            assert_eq!(LAST_SEARCH_SCORE.with(|s| s.get()), MATE_SCORE - 1);
        }).unwrap().join().unwrap();
    }

    /// Exhaustive (up to symmetry): with the bare king to move and not yet
    /// mated, some legal reply always avoids mate in one, so scoring KNN vs K
    /// one move deep is exact.
    #[test]
    #[ignore]
    fn bare_king_always_escapes_two_knights() {
        let mut board = Board::new();
        let (mut moves, mut checked) = (Vec::new(), 0u32);
        for bk in [0u8, 1, 2, 3, 9, 10, 11, 18, 19, 27] {
            for wk in 0..64u8 {
                for n1 in 0..64u8 {
                    for n2 in n1 + 1..64u8 {
                        if wk == bk || [bk, wk].contains(&n1) || [bk, wk].contains(&n2) {
                            continue;
                        }
                        if (wk / 8).abs_diff(bk / 8).max((wk % 8).abs_diff(bk % 8)) < 2 {
                            continue;
                        }
                        let mut grid = [b'1'; 64];
                        for (sq, c) in [(bk, b'k'), (wk, b'K'), (n1, b'N'), (n2, b'N')] {
                            grid[sq as usize] = c;
                        }
                        let rows: Vec<&str> =
                            (0..8).rev().map(|r| std::str::from_utf8(&grid[r * 8..r * 8 + 8]).unwrap()).collect();
                        board.set_fen(&format!("{} b - - 0 1", rows.join("/")));
                        board.generate_legal_moves(false, &mut moves);
                        let safe = moves.is_empty()
                            || moves.iter().any(|&mv| {
                                let undo = board.make_move(mv);
                                let score = insufficient_material_score(&mut board, 0);
                                board.undo_move(mv, undo);
                                score == 0
                            });
                        assert!(safe, "bk {bk} wk {wk} knights {n1} {n2}");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 1_000_000);
    }

    #[test]
    fn insufficient_material_detector() {
        let check = |fen: &str, expected: bool| {
            let mut board = Board::new();
            board.set_fen(fen);
            assert_eq!(is_insufficient_material(&board), expected, "{}", fen);
        };
        // Dead draws.
        check("8/8/4k3/8/8/3K4/8/8 w - - 0 1", true); // K vs K
        check("8/8/4k3/8/8/3KN3/8/8 w - - 0 1", true); // KN vs K
        check("8/8/4k3/8/8/3K4/8/5b2 b - - 0 1", true); // KB vs K
        check("8/8/4k3/8/8/3KNN2/8/8 w - - 0 1", true); // KNN vs K
        check("8/8/2n1k3/8/8/3K4/8/4n3 b - - 0 1", true); // K vs KNN
        check("8/8/4k3/8/8/3K4/8/2B1b3 w - - 0 1", true); // KB vs KB, c1 and e1 both dark
        check("8/8/4kb2/8/8/3K4/8/2B5 w - - 0 1", true); // c1 dark, f6 dark
        check("8/8/4k3/8/3B4/3K4/8/2B1B3 w - - 0 1", true); // c1, d4, e1 all dark
        check("8/8/4k3/8/4B3/3K4/8/2B1B3 w - - 0 1", false); // e4 light
        check("8/8/4k3/8/8/3KNN2/3N4/8 w - - 0 1", false); // KNNN vs K
        // Not dead draws.
        check("8/8/4k3/8/8/3K4/8/2B2b2 w - - 0 1", false); // c1 dark vs f1 light: opposite bishops
        check("8/8/4k3/8/8/3KB3/4P3/8 w - - 0 1", false); // KBP vs K
        check("8/8/4k3/8/8/3KR3/8/8 w - - 0 1", false); // KR vs K
        check("8/8/4k3/8/8/3KQ3/8/8 w - - 0 1", false); // KQ vs K
        check("8/8/4k3/8/8/3KBN2/8/8 w - - 0 1", false); // KBN vs K
        check("8/8/4k3/8/8/3KBB2/8/8 w - - 0 1", false); // KBB vs K (opposite colours)
        check("8/8/4kn2/8/8/3KN3/8/8 w - - 0 1", false); // KN vs KN
        check("8/8/4kn2/8/8/3KB3/8/8 w - - 0 1", false); // KB vs KN
        check("8/8/4k3/8/8/3KNN2/4p3/8 w - - 0 1", false); // KNN vs KP
        check("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", false);
    }

    fn see_of(fen: &str, uci: &str) -> i32 {
        let mut board = Board::new();
        board.set_fen(fen);
        let mv = parse_uci_move(&mut board, uci).expect("legal move");
        let v = see(&board, mv);
        assert_eq!(v, see_reference::see(&board, mv), "bitboard vs reference SEE for {}", uci);
        v
    }

    #[test]
    fn see_bitboard_matches_reference() {
        let seeds = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r1bq1rk1/pppn1ppp/3bpn2/3p4/2PP4/2N1PN2/PPQ2PPP/R1B1KB1R w KQ - 2 8",
            "8/2p5/3p4/KP5r/1R3pk1/4P1p1/5P2/8 w - - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "1r1q1rk1/1b2bppp/p2p1n2/1pnPp3/4P3/1BN1BN1P/PP3PP1/R2Q1RK1 w - - 0 1",
            "3r1rk1/1b1q1ppp/p3pn2/1pbnN3/3P4/P1N1B1P1/1PQ1PPBP/2RR2K1 w - - 0 1",
        ];
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let mut board = Board::new();
        let mut legal = Vec::new();
        let mut moves = Vec::new();
        let mut positions = 0usize;
        let mut captures = 0usize;
        let mut quiets = 0usize;
        for i in 0..20_000 {
            board.set_fen(seeds[i % seeds.len()]);
            let plies = (next() % 60) as usize;
            for _ in 0..plies {
                board.generate_legal_moves(false, &mut legal);
                if legal.is_empty() {
                    break;
                }
                let idx = (next() as usize) % legal.len();
                let _ = board.make_move(legal[idx]);
            }
            positions += 1;
            // All pseudo-legal moves, quiet ones included: search calls see()
            // on a TT move, which may be pseudo-legal and/or quiet.
            moves.clear();
            generate_pseudo_moves(&board, false, &mut moves);
            for &mv in &moves {
                if is_capture_move(&board, mv) {
                    captures += 1;
                } else {
                    quiets += 1;
                }
                assert_eq!(
                    see(&board, mv),
                    see_reference::see(&board, mv),
                    "SEE mismatch for {} (iteration {}, seed {}, {} plies)",
                    move_to_uci(mv),
                    i,
                    i % seeds.len(),
                    plies
                );
            }
        }
        eprintln!(
            "see differential: {} positions, {} captures, {} quiet moves",
            positions, captures, quiets
        );
        assert!(positions == 20_000 && captures > 60_000, "captures {}", captures);
    }

    #[test]
    fn see_ge_matches_see_thresholds() {
        let fens = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r1bq1rk1/pppn1ppp/3bpn2/3p4/2PP4/2N1PN2/PPQ2PPP/R1B1KB1R w KQ - 2 8",
            "8/2p5/3p4/KP5r/1R3pk1/4P1p1/5P2/8 w - - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "1r1q1rk1/1b2bppp/p2p1n2/1pnPp3/4P3/1BN1BN1P/PP3PP1/R2Q1RK1 w - - 0 1",
            "3r1rk1/1b1q1ppp/p3pn2/1pbnN3/3P4/P1N1B1P1/1PQ1PPBP/2RR2K1 w - - 0 1",
            "r3k2r/1P4P1/8/2pPp3/8/8/1p4p1/R3K2R w KQkq e6 0 1",
            "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
        ];
        let mut board = Board::new();
        let mut legal = Vec::new();
        let mut moves = Vec::new();
        let mut rng = 0xDEAD_BEEF_CAFE_1234u64;
        let (mut checked, mut castles, mut eps, mut promos) = (0usize, 0, 0, 0);
        for (i, fen) in fens.iter().enumerate() {
            // The initial position guarantees castling, en passant and promotion
            // moves at least once; the random walks then vary the material.
            for walk in 0..=50 {
                board.set_fen(fen);
                if walk > 0 {
                    let plies = (crate::tt::splitmix64(&mut rng) % 70) as usize;
                    for _ in 0..plies {
                        board.generate_legal_moves(false, &mut legal);
                        if legal.is_empty() {
                            break;
                        }
                        let r = crate::tt::splitmix64(&mut rng);
                        let _ = board.make_move(legal[(r >> 8) as usize % legal.len()]);
                    }
                }
                moves.clear();
                generate_pseudo_moves(&board, false, &mut moves);
                for &mv in &moves {
                    castles += mv.is_castle() as usize;
                    eps += mv.is_en_passant() as usize;
                    promos += mv.promotion().is_some() as usize;
                    let v = see_reference::see(&board, mv);
                    for t in (-2000..=2000).step_by(25) {
                        assert_eq!(
                            see_ge(&board, mv, t),
                            v >= t,
                            "SEE {v} vs threshold {t} for {} (fen {i}, walk {walk})",
                            move_to_uci(mv)
                        );
                    }
                    for t in v - 1..=v + 1 {
                        assert_eq!(
                            see_ge(&board, mv, t),
                            v >= t,
                            "SEE {v} vs threshold {t} for {} (fen {i}, walk {walk})",
                            move_to_uci(mv)
                        );
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 10_000, "checked {checked}");
        assert!(castles > 0 && eps > 0 && promos > 0, "castles {castles} eps {eps} promos {promos}");
    }

    #[test]
    fn see_standard_values() {
        // Undefended NxQ wins the queen.
        assert_eq!(see_of("4k3/8/8/3q4/8/4N3/8/4K3 w - - 0 1", "e3d5"), 900);
        // Undefended PxP wins a pawn.
        assert_eq!(see_of("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1", "e4d5"), 100);
        // Pawn-defended PxP is an even trade.
        assert_eq!(see_of("4k3/8/2p5/3p4/4P3/8/8/4K3 w - - 0 1", "e4d5"), 0);
        // QxP defended by a pawn loses the queen for a pawn.
        assert_eq!(see_of("4k3/8/2p5/3p4/8/8/3Q4/4K3 w - - 0 1", "d2d5"), -800);
        // NxB defended by a pawn: wins B, loses N.
        assert_eq!(see_of("4k3/8/2p5/3b4/8/4N3/8/4K3 w - - 0 1", "e3d5"), 10);
    }

    #[test]
    fn see_xray_recapture() {
        // RxP defended by a rook: loses the exchange without backup...
        assert_eq!(see_of("3rk3/8/8/3p4/8/8/3R4/4K3 w - - 0 1", "d2d5"), -400);
        // ...but a second rook behind the first (x-ray) recaptures.
        assert_eq!(see_of("3rk3/8/8/3p4/8/8/3R4/3RK3 w - - 0 1", "d2d5"), 100);
        // Black x-ray too (rooks d8+d7 vs d2+d1): R takes P, RxR, RxR, RxR.
        assert_eq!(see_of("3rk3/3r4/8/3p4/8/8/3R4/3RK3 w - - 0 1", "d2d5"), -400);
    }

    #[test]
    fn see_en_passant_and_promotion() {
        assert_eq!(see_of("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6"), 100);
        // Undefended capture-promotion: rook + (queen - pawn).
        assert_eq!(see_of("r3k3/1P6/8/8/8/8/8/4K3 w - - 0 1", "b7a8q"), 1300);
        // Defended capture-promotion: wins rook + promo, loses the new queen.
        assert_eq!(see_of("r3k3/1Pn5/8/8/8/8/8/4K3 w - - 0 1", "b7a8q"), 400);
    }

    #[test]
    fn see_quiet_move_into_pawn_attack_loses_the_piece() {
        // Qd1-d5 walks into the e6 pawn's attack.
        let fen = "4k3/8/4p3/8/8/8/8/3QK3 w - - 0 1";
        assert_eq!(see_of(fen, "d1d5"), -piece_value(PieceType::Queen));
    }

    #[test]
    fn see_safe_quiet_move_is_zero() {
        let fen = "4k3/8/4p3/8/8/8/8/3QK3 w - - 0 1";
        assert_eq!(see_of(fen, "d1d2"), 0);
    }

    #[test]
    fn see_quiet_move_to_defended_square_counts_recapture() {
        // Nb1-c3 is attacked by the b4 pawn but defended by the b2 pawn:
        // pawn takes knight, pawn retakes => -N + P.
        let fen = "4k3/8/8/8/1p6/8/1P6/1N2K3 w - - 0 1";
        assert_eq!(
            see_of(fen, "b1c3"),
            piece_value(PieceType::Pawn) - piece_value(PieceType::Knight)
        );
    }

    #[test]
    fn see_quiet_promotion_and_castling() {
        // Undefended push-promotion gains queen - pawn.
        assert_eq!(see_of("4k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7a8q"), 800);
        // Rook on b8 takes the new queen: only the pawn is lost.
        assert_eq!(see_of("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7a8q"), -100);
        // Castling is never scored.
        assert_eq!(see_of("4k3/8/8/8/8/8/8/4K2R w K - 0 1", "e1g1"), 0);
    }

    #[test]
    fn see_capture_values_unchanged_by_quiet_support() {
        // Undefended QxP wins a pawn; pawn-defended QxP loses Q for P.
        assert_eq!(see_of("4k3/8/4p3/8/8/8/8/4QK2 w - - 0 1", "e1e6"), 100);
        assert_eq!(see_of("4k3/3p4/4p3/8/8/8/8/4QK2 w - - 0 1", "e1e6"), -800);
    }

    #[test]
    fn see_keeps_the_size_when_a_side_declines() {
        // Two pawns guard g5. After hxg5 White gains nothing by fxg5 fxg5
        // and stops: the knight is gone, and no pawn came back for it.
        let fen = "rnbqkbnr/pp1pp1p1/2p2p1p/8/1P3P2/7N/P1PPP1PP/RNBQKB1R w KQkq - 0 4";
        assert_eq!(see_of(fen, "h3g5"), -piece_value(PieceType::Knight));
        let mut board = Board::new();
        board.set_fen(fen);
        let mv = parse_uci_move(&mut board, "h3g5").unwrap();
        assert!(see_ge(&board, mv, -320) && !see_ge(&board, mv, -319) && !see_ge(&board, mv, -295));
        // QxQ, guarded by a knight, with our pawn behind: Black takes back
        // and loses the knight, so the trade wins a knight, not nothing.
        assert_eq!(see_of("4k3/8/1n6/3q4/4P3/8/8/3QK3 w - - 0 1", "d1d5"), 320);
    }

    #[test]
    fn see_king_as_last_attacker() {
        // Pawn defended only by the king: K recaptures the knight.
        assert_eq!(see_of("8/8/4k3/3p4/8/4N3/8/4K3 w - - 0 1", "e3d5"), -220);
        // With a bishop also covering d5 the king cannot recapture.
        assert_eq!(see_of("8/8/4k3/3p4/8/4N3/B7/4K3 w - - 0 1", "e3d5"), 100);
    }

    /// Quiet lists from the vector kernel equal the scalar loop's, on random
    /// walks with random histories, killers and previous moves.
    #[test]
    fn vector_quiet_scores_match_scalar() {
        // The engine state is too large for a test thread's stack.
        let run = thread::Builder::new().stack_size(64 << 20).spawn(vector_quiet_scores_match_scalar_body);
        run.unwrap().join().unwrap();
    }

    fn vector_quiet_scores_match_scalar_body() {
        let (mut board, mut engine) = (Board::new(), EngineState::new());
        let mut seed = 3u64;
        let mut rnd = move || crate::tt::splitmix64(&mut seed);
        // Half the entries zero or negative: both lists get used.
        for h in engine.history.as_flattened_mut().as_flattened_mut().as_flattened_mut().as_flattened_mut() {
            *h = [0, (rnd() % 32_769) as i32 as i16, -16_384][(rnd() % 3) as usize].clamp(-16_384, 16_384);
        }
        for h in engine.continuation_history.as_flattened_mut().as_flattened_mut() {
            *h = [0, -((rnd() % 16_385) as i16), 16_384][(rnd() % 3) as usize];
        }
        let (mut buf, mut scored) = (Vec::new(), 0);
        for fen in crate::uci::BENCH_FENS {
            for _ in 0..6 {
                board.set_fen(fen);
                let mut prev = None;
                for _ in 0..60 {
                    let mut legal = Vec::new();
                    board.generate_legal_moves(false, &mut legal);
                    if legal.is_empty() {
                        break;
                    }
                    let mut pick = || (rnd() % 2 == 0).then(|| legal[rnd() as usize % legal.len()]);
                    let (tt, counter, killers) = (pick(), pick(), [pick(), pick()]);
                    let lists = Kernel::all().into_iter().map(|kernel| {
                        board.generate_legal_moves(false, &mut buf);
                        let mut p = MovePicker::new(&board, &engine, tt, counter, prev, &killers, None, Some(node_threat_maps(&board, &engine.search_params)), &mut buf);
                        p.score_quiets_with(&board, &engine, kernel);
                        let raw = |v: &QuietList| (0..v.len()).map(|i| (v.mv(i).raw(), v.score(i))).collect::<Vec<_>>();
                        (raw(&p.bufs.priority_quiets), raw(&p.bufs.quiets), p.bufs.unscored_quiets.len())
                    }).collect::<Vec<_>>();
                    assert!(lists.iter().all(|l| *l == lists[0]), "{fen}");
                    scored += lists[0].0.len() + lists[0].1.len();
                    let mv = legal[rnd() as usize % legal.len()];
                    board.make_move(mv);
                    prev = Some(mv);
                }
            }
        }
        assert!(scored > 50_000, "{scored}");
    }

    #[test]
    fn capture_only_picker_skips_losers_but_preserves_tt_and_full_search() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let mut board = Board::new();
            board.set_fen("7k/8/4p3/3p4/8/8/8/3Q3K w - - 0 1");
            let sacrifice = parse_uci_move(&mut board, "d1d5").unwrap();
            assert!(see(&board, sacrifice) < 0);
            let engine = EngineState::new();
            let mut buf = Vec::new();
            let mut pick = |board: &mut Board, tt, captures_only| {
                board.generate_legal_moves(captures_only, &mut buf);
                assert!(!buf.is_empty());
                MovePicker::new(board, &engine, tt, None, None, &[None, None], None, (!captures_only).then(|| node_threat_maps(board, &engine.search_params)), &mut buf)
            };
            let mut captures = pick(&mut board, None, true);
            assert!(captures.next(&board, &engine).is_none());
            let mut tt = pick(&mut board, Some(sacrifice), true);
            assert!(matches!(tt.next(&board, &engine), Some((m, Stage::Tt)) if m == sacrifice));
            let mut all = pick(&mut board, None, false);
            assert!(std::iter::from_fn(|| all.next(&board, &engine)).any(|(m, s)| m == sacrifice && s == Stage::BadCapture));
        }).unwrap().join().unwrap();
    }

    #[test]
    fn upcoming_repetition_is_safe_beyond_the_ply_arrays() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let engine = EngineState::new();
            let mut board = Board::new();
            let mut stack = vec![board_hash(&board, &engine.zobrist)];
            for uci in ["g1f3", "g8f6", "f3g1"] {
                let mv = parse_uci_move(&mut board, uci).unwrap();
                board.make_move(mv);
                stack.push(board_hash(&board, &engine.zobrist));
            }
            let key = *stack.last().unwrap();
            let search = Search::new(None);
            // Quiescence reaches these plies through long runs of checks.
            for ply in [3, MAX_PLY - 1, MAX_PLY, MAX_PLY + 40] {
                assert!(upcoming_repetition(&board, &stack, key, &search, ply), "ply {ply}");
            }
        }).unwrap().join().unwrap();
    }

    #[test]
    fn singular_verification_does_not_enter_unrestricted_quiescence() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let mut board = Board::new();
            board.set_fen("7k/5K2/8/8/8/8/8/R7 b - - 0 1");
            let only_move = parse_uci_move(&mut board, "h8h7").unwrap();
            let mut engine = EngineState::new();
            let key = board_hash(&board, &engine.zobrist);
            engine.tt.store(key, 7, -2000, Some(-2000), Bound::Exact, Some(only_move), false);
            let mut search = Search::new(None);
            search.excluded[1] = Some(only_move);

            for depth in [0, 1, 2] {
                let score = negamax(
                    &mut board, depth, 99, 100, 1, &mut search, &mut engine,
                    &mut vec![key], key, None, false, None, false,
                );
                // No alternative exists. The unrestricted TT score describes
                // the node with h8h7 available.
                assert_eq!(score, 99, "verification depth {depth}");
            }
        }).unwrap().join().unwrap();
    }

    #[test]
    fn restricted_root_searches_its_last_best_move_first() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let mut changed = 0;
            for fen in crate::uci::BENCH_FENS {
                let (mut board, mut engine) = (Board::new(), EngineState::new());
                engine.set_hash(1);
                board.set_fen(fen);
                board.attach_nnue(engine.active_net());
                let key = board_hash(&board, &engine.zobrist);
                let mut moves = Vec::new();
                board.generate_legal_moves(false, &mut moves);
                moves.pop();
                let mut search = Search::new(None);
                search.restricted_root = true;
                let mut last = None;
                for depth in 1..=5 {
                    let (_, best, _) = search_root(
                        &mut board, depth, -INF, INF, key, &mut search, &mut engine, &mut moves, &mut vec![key],
                    );
                    // The list is left in the order it was searched.
                    if last.is_some() {
                        assert_eq!(last, moves.first().copied(), "depth {depth}, {fen}");
                        changed += (best != last) as u32;
                    }
                    last = best;
                }
            }
            assert!(changed > 0, "the best move never changed");
        }).unwrap().join().unwrap();
    }

    #[test]
    fn tablebase_scores_do_not_train_the_correction() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let mut engine = EngineState::new();
            let mut board = Board::new();
            board.set_fen("4k3/8/8/8/8/8/P7/4K3 w - - 0 1");
            let idx = CorrIdx::new(&board, None);
            let mut learnt = |best: i32| {
                let bound = if best > 0 { Bound::Lower } else { Bound::Upper };
                for _ in 0..5 {
                    update_correction(&mut engine, &board, &idx, 8, best, None, 0, bound);
                }
                engine.corr.apply(&idx, 0)
            };
            for wdl in [2, -2] {
                for ply in [1, MAX_PLY - 1] {
                    assert_eq!(learnt(tb_score(wdl, ply).0), 0, "wdl {wdl} at ply {ply}");
                }
            }
            assert!(learnt(200) > 0, "ordinary scores still do");
        }).unwrap().join().unwrap();
    }

    #[test]
    fn double_singular_extension_needs_a_wide_gap_outside_the_pv() {
        let margin = crate::tunables::se_double_margin();
        assert_eq!(singular_plies(margin + 1, false), 2);
        assert_eq!(singular_plies(margin, false), 1);
        assert_eq!(singular_plies(1, false), 1);
        assert_eq!(singular_plies(margin + 1, true), 1);
        // The top of the option's range switches it off, even for lost mates.
        assert!(2 * MATE_SCORE < 100_000);
    }

    /// Rxd5 wins the queen and nothing else comes near: far below the singular
    /// beta. The path count handed to the child shows how far it was extended.
    #[test]
    fn clearly_singular_move_is_extended_twice_only_off_the_pv() {
        thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            // (alpha, singular plies already on the path, expected at the child)
            for (alpha, used, expected) in [(299, 0, 2), (290, 0, 1), (299, 1, 1)] {
                let mut board = Board::new();
                board.set_fen("k7/8/8/3q4/8/8/8/K2R4 w - - 0 1");
                let mv = parse_uci_move(&mut board, "d1d5").unwrap();
                let mut engine = EngineState::new();
                let key = board_hash(&board, &engine.zobrist);
                engine.tt.store(key, 5, 320, None, Bound::Lower, Some(mv), false);
                let mut search = Search::new(None);
                search.se_ext[2] = used;
                let score = negamax(
                    &mut board, 8, alpha, 300, 2, &mut search, &mut engine,
                    &mut vec![key], key, None, false, None, alpha == 299,
                );
                assert!(score >= 300, "the table move must cut: {score}");
                assert_eq!(search.se_ext[3], expected, "alpha {alpha}, used {used}");
            }
        }).unwrap().join().unwrap();
    }

    #[test]
    fn quiescence_checkmate_score_is_ply_aware() {
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut board = Board::new();
                board.set_fen("7k/6Q1/5K2/8/8/8/8/8 b - - 0 1");

                let mut engine = EngineState::new();
                let key = board_hash(&board, &engine.zobrist);
                let mut rep_stack = vec![key];
                let mut search = Search::new(None);

                let score = quiescence(
                    &mut board,
                    -INF,
                    INF,
                    &mut search,
                    &mut engine,
                    &mut rep_stack,
                    key,
                    3,
                    None,
                    None,
                );

                assert_eq!(score, -MATE_SCORE + 3);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// qsearch's move set holds a quiet queen promotion (not the under-
    /// promotions) and finds it: stand pat alone would miss the queen.
    #[test]
    fn quiescence_searches_quiet_queen_promotions() {
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut board = Board::new();
                board.set_fen("8/4P1k1/8/8/8/8/8/4K3 w - - 0 1");
                let mut moves = Vec::new();
                board.generate_legal_moves(true, &mut moves);
                let promos: Vec<_> = moves.iter().map(|m| (m.from(), m.to(), m.promotion())).collect();
                assert_eq!(promos, vec![(52, 60, Some(PieceType::Queen))]);

                let mut engine = EngineState::new();
                let key = board_hash(&board, &engine.zobrist);
                let mut rep_stack = vec![key];
                let mut search = Search::new(None);
                let score = quiescence(
                    &mut board,
                    -INF,
                    INF,
                    &mut search,
                    &mut engine,
                    &mut rep_stack,
                    key,
                    0,
                    None,
                    None,
                );
                assert!(score > 600, "qsearch score {score}");
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn quiescence_tt_probe_is_ply_aware_for_mates() {
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut board = Board::new();
                board.set_fen("7k/6Q1/5K2/8/8/8/8/8 b - - 0 1");

                let mut engine = EngineState::new();
                let key = board_hash(&board, &engine.zobrist);
                engine.tt.store(
                    key,
                    0,
                    score_to_tt(-MATE_SCORE + 5, 5),
                    None,
                    Bound::Exact,
                    None,
                    false,
                );

                let mut rep_stack = vec![key];
                let mut search = Search::new(None);
                let score = quiescence(
                    &mut board,
                    -INF,
                    INF,
                    &mut search,
                    &mut engine,
                    &mut rep_stack,
                    key,
                    5,
                    None,
                    None,
                );

                assert_eq!(score, -MATE_SCORE + 5);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// With no previous score (a helper's first iteration above depth 3),
    /// the aspiration search must be the plain full-window search.
    #[test]
    fn aspiration_without_previous_score_uses_full_window() {
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let run = |aspirate: bool| {
                    let mut engine = EngineState::new();
                    let mut board = Board::new();
                    board.set_startpos();
                    let key = board_hash(&board, &engine.zobrist);
                    let mut rep_stack = vec![key];
                    let mut root_moves = Vec::new();
                    board.generate_legal_moves(false, &mut root_moves);
                    let mut search = Search::new(None);
                    let score = if aspirate {
                        aspiration_search(&mut board, 5, -INF, key, &mut search, &mut engine, &mut root_moves, &mut rep_stack).0
                    } else {
                        search_root(&mut board, 5, -INF, INF, key, &mut search, &mut engine, &mut root_moves, &mut rep_stack).0
                    };
                    (score, search.nodes)
                };
                assert_eq!(run(true), run(false));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// A TT upper bound below zero must not override the draw floor that an
    /// upcoming repetition gives the node (it would tell the parent the side
    /// to move cannot draw, and let the parent cut wrongly).
    #[test]
    fn quiescence_tt_cutoff_respects_repetition_floor() {
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut engine = EngineState::new();
                let mut board = Board::new();
                board.set_startpos();
                let mut rep_stack = vec![board_hash(&board, &engine.zobrist)];
                // Black to move can play Nb8 back into the start position.
                for m in ["g1f3", "b8c6", "f3g1"] {
                    let mv = parse_uci_move(&mut board, m).unwrap();
                    board.make_move(mv);
                    rep_stack.push(board_hash(&board, &engine.zobrist));
                }
                let key = *rep_stack.last().unwrap();
                engine.tt.store(key, 0, score_to_tt(-500, 3), None, Bound::Upper, None, false);
                let mut search = Search::new(None);
                let score = quiescence(
                    &mut board, -1000, 1000, &mut search, &mut engine, &mut rep_stack, key, 3, None, None,
                );
                assert_eq!(score, 0, "direct qsearch lost the draw floor");
                let via_negamax = negamax(
                    &mut board, 0, -1000, 1000, 3, &mut search, &mut engine, &mut rep_stack,
                    key, None, true, None, false,
                );
                assert_eq!(via_negamax, score, "handoff lost the draw floor");
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// Score of capture `from`->`to` in `fen`, with the SEE it was scored from.
    fn capture_see_and_score(fen: &str, from: u8, to: u8) -> (i32, i32) {
        let mut board = Board::new();
        board.set_fen(fen);
        let mut moves = Vec::new();
        board.generate_legal_moves(true, &mut moves);
        let mv = *moves
            .iter()
            .find(|m| m.from() == from && m.to() == to)
            .unwrap_or_else(|| panic!("no capture {from}->{to} in {fen}"));
        let see_score = see(&board, mv);
        let score = capture_stage_score_from_see(&board, mv, see_score);
        (see_score, score)
    }

    /// Winning captures are ordered by victim value, not by SEE margin: an
    /// even queen trade outranks winning a pawn outright. Losing captures stay
    /// ordered by how close the trade is to equal.
    #[test]
    fn capture_ordering_prefers_the_dearest_victim_among_winning_captures() {
        // Qd1xd5 (0 after ...exd5) vs f2xg3 (+100, that pawn hangs).
        let fen = "4k3/8/4p3/3q4/8/6p1/5P2/3QK3 w - - 0 1";
        let (queen_see, queen_score) = capture_see_and_score(fen, 3, 35);
        let (pawn_see, pawn_score) = capture_see_and_score(fen, 13, 22);
        assert_eq!((queen_see, pawn_see), (0, 100));
        assert!(queen_score > pawn_score, "{queen_score} vs {pawn_score}");

        // Nf3xg5 (-220 after ...hxg5) vs Ra1xa5 (-400 after ...bxa5).
        let fen = "4k3/8/1p5p/p5p1/8/5N2/8/R3K3 w - - 0 1";
        let (knight_see, knight_score) = capture_see_and_score(fen, 21, 38);
        let (rook_see, rook_score) = capture_see_and_score(fen, 0, 32);
        assert_eq!((knight_see, rook_see), (-220, -400));
        assert!(knight_score > rook_score, "{knight_score} vs {rook_score}");
    }

    /// An illegal position with 249 quiets, more than any legal one: it is
    /// searched below the root, where the picker orders the moves.
    #[test]
    fn search_survives_more_quiets_than_any_legal_position_has() {
        thread::Builder::new().stack_size(64 << 20).spawn(|| {
            let (mut board, mut engine) = (Board::new(), EngineState::new());
            board.set_fen("1QQQQQQ1/Q6Q/Q6Q/Q6Q/3Q4/1Q5Q/NNQ3Q1/kN2QQK1 w - - 0 1");
            let mut moves = Vec::new();
            board.generate_legal_moves(false, &mut moves);
            assert_eq!(moves.len(), 249);
            let maps = node_threat_maps(&board, &engine.search_params);
            for kernel in Kernel::all() {
                let mut left = moves.clone();
                let mut picker = MovePicker::new(&board, &engine, None, None, None, &[None, None], None, Some(maps), &mut left);
                assert_eq!(picker.bufs.unscored_quiets.len(), 249);
                picker.score_quiets_with(&board, &engine, kernel);
                assert_eq!(std::iter::from_fn(|| picker.next(&board, &engine)).count(), 249);
            }
            let key = board_hash(&board, &engine.zobrist);
            let mut search = Search::new(None);
            let score = negamax(
                &mut board, 1, -INF, INF, 1, &mut search, &mut engine,
                &mut vec![key], key, None, false, None, false,
            );
            // White mates at once, which ends the search early.
            assert_eq!(score, MATE_SCORE - 2, "{} nodes", search.nodes);
        }).unwrap().join().unwrap();
    }

    /// The picker's lists built and picked from in the plainest way, as before
    /// the lists were vectorised: the moves come out in the same order.
    fn picks_by_plain_scan(
        board: &Board, engine: &EngineState, moves: &[Move], tt: Option<Move>, counter: Option<Move>,
        prev: Option<Move>, killers: &[Option<Move>; 2], maps: Option<ThreatMaps>,
    ) -> Vec<Move> {
        let (side, params) = (board.side_to_move, &engine.search_params);
        let captures_only = maps.is_none();
        let maps = maps.unwrap_or_default();
        let (threats, escape) = (history_threats(&maps, params), params.threat_escape_bonus);
        let threatened = threatened_pieces(board, &maps, escape);
        let [mut good, mut first, mut second, mut bad] = [(); 4].map(|_| Vec::new());
        for &mv in moves.iter().filter(|&&mv| Some(mv) != tt) {
            if is_tactical_move(board, mv) {
                let value = see(board, mv);
                let history = if captures_only { 0 } else { capture_history_score(engine, side, board, mv) };
                let extra = if value >= 0 { history * crate::tunables::capture_history_win_mul() } else { 0 };
                let score = capture_stage_score_from_see(board, mv, value) + history / crate::tunables::capture_history_div() + extra;
                if value >= 0 {
                    good.push((mv, score));
                } else if !captures_only {
                    bad.push((mv, score));
                }
                continue;
            }
            let h = history_score(&engine.history, side, threats, mv);
            let ch = continuation_history_score(engine, board, prev, mv);
            let refutation = [(killers[0], 30_000), (counter, 20_000), (killers[1], 10_000)].iter().find(|r| r.0 == Some(mv)).map(|r| r.1);
            let promotion = mv.promotion().map_or(0, piece_value) - piece_value(PieceType::Pawn);
            let score = h + ch + refutation.unwrap_or(0) + if mv.is_castle() { 10 } else { 0 } + promotion;
            let esc = threat_escape_bonus(board, &maps, threatened, mv, escape);
            if refutation.is_some() || h > 0 || ch > 0 {
                first.push((mv, score + esc));
            } else {
                second.push((mv, score.max(h) + esc));
            }
        }
        let mut picks: Vec<Move> = moves.iter().copied().filter(|&mv| Some(mv) == tt).collect();
        for mut list in [good, first, second, bad] {
            while !list.is_empty() {
                let mut best = 0;
                for i in 1..list.len() {
                    if list[i].1 > list[best].1 {
                        best = i;
                    }
                }
                picks.push(list.swap_remove(best).0);
            }
        }
        picks
    }

    #[test]
    fn picker_yields_the_order_of_a_plain_scan() {
        thread::Builder::new().stack_size(64 << 20).spawn(|| {
            let (mut board, mut engine) = (Board::new(), EngineState::new());
            let mut seed = 77u64;
            let mut rnd = move || crate::tt::splitmix64(&mut seed);
            // Many moves, castling, promotions both ways, en passant.
            let special = [
                "R6R/3Q4/1Q4Q1/4Q3/2Q4Q/Q4Q2/pp1Q4/kBNN1KB1 w - - 0 1",
                "r3k2r/8/8/8/4q3/8/8/R3K2R w KQkq - 0 1",
                "4k3/P1P1P1P1/8/8/8/8/p1p1p1p1/4K3 b - - 0 1",
                "1n1rkr1n/P1P3P1/8/8/8/8/1p1p1p1p/R1BNKBNR b - - 0 1",
                "8/8/3p4/KPp4r/5p1k/8/4P1P1/8 w - c6 0 1",
                "4k3/8/8/8/8/8/p7/1B2K3 b - - 0 1",
            ];
            let mut quiets = 0;
            for mode in 0..4 {
                // Ties everywhere, full range, extremes, all zero.
                let mut value = || match mode {
                    0 => (rnd() % 3) as i16 - 1,
                    1 => rnd() as i16,
                    2 => [i16::MIN, i16::MAX, 0, -1, 1][(rnd() % 5) as usize],
                    _ => 0,
                };
                engine.history.iter_mut().flatten().flatten().flatten().flatten().for_each(|h| *h = value());
                engine.continuation_history.iter_mut().flatten().flatten().for_each(|h| *h = value());
                engine.capture_history.iter_mut().flatten().flatten().flatten().for_each(|h| *h = value());
                for fen in crate::uci::BENCH_FENS.iter().chain(&special) {
                    board.set_fen(fen);
                    let mut prev = None;
                    for _ in 0..40 {
                        for captures_only in [true, false] {
                            let mut moves = Vec::new();
                            board.generate_legal_moves(captures_only, &mut moves);
                            if moves.is_empty() {
                                continue;
                            }
                            let mut any = || match rnd() % 4 {
                                0 => None,
                                1 => Some(Move::from_raw(0x8000 | (rnd() % 0x7000) as u16)),
                                _ => Some(moves[rnd() as usize % moves.len()]),
                            };
                            let (tt, counter, killers) = (any(), any(), [any(), any()]);
                            let maps = (!captures_only).then(|| node_threat_maps(&board, &engine.search_params));
                            let want = picks_by_plain_scan(&board, &engine, &moves, tt, counter, prev, &killers, maps);
                            for kernel in Kernel::all() {
                                let mut picker = MovePicker::new(&board, &engine, tt, counter, prev, &killers, None, maps, &mut moves.clone());
                                quiets += (kernel == Kernel::Scalar) as usize * picker.bufs.unscored_quiets.len();
                                picker.score_quiets_with(&board, &engine, kernel);
                                let got: Vec<Move> = std::iter::from_fn(|| picker.next(&board, &engine)).map(|p| p.0).collect();
                                assert!(got == want, "{fen} captures_only={captures_only} {kernel:?} mode={mode}");
                            }
                        }
                        let mut moves = Vec::new();
                        board.generate_legal_moves(false, &mut moves);
                        if moves.is_empty() {
                            break;
                        }
                        let mv = moves[rnd() as usize % moves.len()];
                        board.make_move(mv);
                        prev = Some(mv);
                    }
                }
            }
            assert!(quiets > 50_000, "{quiets}");
        }).unwrap().join().unwrap();
    }
}
