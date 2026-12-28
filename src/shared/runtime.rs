//! What the search rules (`rules.rs`, written once for this engine and for the graphics card) may ask for, by this engine's own
//! means: its board, move picker, tables, prefetches and net, the clock and the state shared by threads. A child of `search`,
//! whose private parts it uses. The card's counterpart is `rt.h` in engine-learning, experiments/gpu-compiler.
use super::*;
pub(super) use super::{Bound, Move, SearchParams, Stage};
pub(crate) use crate::tunables::*;
use std::mem::MaybeUninit;

pub(crate) type Score = i32;
pub(crate) type Eval = i32;
pub(crate) type Count = i32;
pub(crate) type Ext = i32;
/// What `make_null` gives and `unmake_null` wants back.
pub(crate) type Mark = i32;
pub(crate) type Board = u64;
pub(crate) const INF: i32 = super::INF;
pub(crate) const MATE: i32 = MATE_SCORE;
pub(crate) const MAX_PLY: i32 = super::MAX_PLY as i32;
pub(crate) const TB_WIN: i32 = syzygy::TB_WIN;
pub(crate) const NO_EVAL: i32 = super::NO_EVAL;
pub(crate) const NONE: i32 = i16::MIN as i32;

/// Numbers that must not take each other's place: they count with plain ones, and only what stays such a number keeps its type.
macro_rules! own_number { ($(#[$d:meta])* $t:ident) => {
    $(#[$d])*
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
    pub(crate) struct $t(pub(crate) i32);
    impl From<i32> for $t { #[inline(always)] fn from(v: i32) -> Self { $t(v) } }
    impl PartialEq<i32> for $t { #[inline(always)] fn eq(&self, o: &i32) -> bool { self.0 == *o } }
    impl PartialOrd<i32> for $t { #[inline(always)] fn partial_cmp(&self, o: &i32) -> Option<std::cmp::Ordering> { self.0.partial_cmp(o) } }
    impl std::ops::Add<i32> for $t { type Output = $t; #[inline(always)] fn add(self, o: i32) -> $t { $t(self.0 + o) } }
    impl std::ops::Mul<i32> for $t { type Output = i32; #[inline(always)] fn mul(self, o: i32) -> i32 { self.0 * o } }
    impl std::ops::Mul<$t> for i32 { type Output = i32; #[inline(always)] fn mul(self, o: $t) -> i32 { self * o.0 } }
} }
own_number!(/** Plies from the root. */ Ply);
own_number!(/** Plies left to search. */ Depth);
// Scores of mates and tablebase wins count plies.
impl std::ops::Sub<i32> for Ply { type Output = i32; #[inline(always)] fn sub(self, o: i32) -> i32 { self.0 - o } }
impl std::ops::Sub<Ply> for i32 { type Output = i32; #[inline(always)] fn sub(self, o: Ply) -> i32 { self - o.0 } }
impl std::ops::Sub<i32> for Depth { type Output = Depth; #[inline(always)] fn sub(self, o: i32) -> Depth { Depth(self.0 - o) } }
impl std::ops::Sub<Depth> for Depth { type Output = Depth; #[inline(always)] fn sub(self, o: Depth) -> Depth { Depth(self.0 - o.0) } }
impl std::ops::Div<i32> for Depth { type Output = Depth; #[inline(always)] fn div(self, o: i32) -> Depth { Depth(self.0 / o) } }
impl std::ops::AddAssign<i32> for Depth { #[inline(always)] fn add_assign(&mut self, o: i32) { self.0 += o } }
impl std::ops::SubAssign<i32> for Depth { #[inline(always)] fn sub_assign(&mut self, o: i32) { self.0 -= o } }
/// The larger, and the smaller, of a number and one of its kind or a plain one.
#[inline(always)]
pub(crate) fn max<T: PartialOrd, U: Into<T>>(a: T, b: U) -> T { let b = b.into(); if b > a { b } else { a } }
#[inline(always)]
pub(crate) fn min<T: PartialOrd, U: Into<T>>(a: T, b: U) -> T { let b = b.into(); if b < a { b } else { a } }

/// The hash table's own word, 0 for no entry.
#[derive(Copy, Clone)]
pub(crate) struct Entry(pub(crate) u64);
impl Entry {
    #[inline(always)]
    pub(crate) fn is_some(self) -> bool { self.0 != 0 }
    #[inline(always)]
    pub(crate) fn is_none(self) -> bool { self.0 == 0 }
}
/// What `enter` finds before a position is searched.
#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum Draw {
    No,
    /// By repetition or for want of material.
    Now,
    /// The side to move can repeat.
    CanRepeat,
    /// The clock has run out; mate takes precedence.
    Fifty,
    /// Two knights against a bare king: a draw unless a mate is on the board.
    TwoKnights,
    /// Not a draw: the path is as long as the arrays by ply are.
    TooDeep,
}
/// Which moves `gen` makes.
#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum Wanted { Captures, Evasions, ProbCut, All }

#[inline(always)]
pub(crate) fn abs(v: i32) -> i32 { v.abs() }
#[inline(always)]
pub(crate) fn clamp(v: i32, lo: i32, hi: i32) -> i32 { v.max(lo).min(hi) }
#[inline(always)]
pub(crate) fn from_tt(s: i32, ply: Ply) -> i32 { score_from_tt(s, ply.0 as usize) }
#[inline(always)]
pub(crate) fn tt_score(e: Entry) -> i32 { (e.0 >> 17) as i16 as i32 }
#[inline(always)]
pub(crate) fn tt_bound(e: Entry) -> Bound { match e.0 >> 57 & 3 { 1 => Bound::Lower, 2 => Bound::Upper, _ => Bound::Exact } }
#[inline(always)]
pub(crate) fn tt_depth(e: Entry) -> Depth { Depth(((e.0 >> 49) & 0xff) as i32 - 1) }
#[inline(always)]
pub(crate) fn tt_eval(e: Entry) -> i32 { (e.0 >> 33) as i16 as i32 }
#[inline(always)]
pub(crate) fn tt_best(e: Entry) -> Option<Move> { if e.0 as u16 == 0 { None } else { Some(Move::from_raw(e.0 as u16)) } }
#[inline(always)]
pub(crate) fn tt_was_pv(e: Entry) -> bool { e.0 >> 63 != 0 }
#[inline(always)]
pub(crate) fn is_queening(m: Move) -> bool { m.promotion() == Some(PieceType::Queen) }
/// A node's moves: the engine's picker, built in place by `gen`. Moving it here afterwards would read, with wide loads, fields that
/// were just written one by one, which stalls on the store buffer; so the room is there before the picker is.
pub(crate) struct Picker {
    /// The moves `gen` has found; read by `count`. The picker is there exactly if this is not 0; every use asks.
    n: i32,
    pub(crate) stage: Stage,
    m: MaybeUninit<MovePicker>,
    check: Option<CheckInfo>,
    early: u64, // the key the picked move's child was asked for with
}
#[inline(always)]
pub(crate) fn lists() -> Picker { Picker { n: 0, stage: Stage::Tt, m: MaybeUninit::uninit(), check: None, early: 0 } }
#[cold]
#[inline(never)]
fn no_moves() -> ! { panic!("a move list used before `gen` or without moves") }
/// A list's picker, `n` being the list's.
#[inline(always)]
fn filled(n: i32, m: &MaybeUninit<MovePicker>) -> &MovePicker {
    if n == 0 { no_moves() }
    // SAFETY: a list's `n` is set only after its `m` has been written.
    unsafe { m.assume_init_ref() }
}
#[inline(always)]
fn filled_mut(n: i32, m: &mut MaybeUninit<MovePicker>) -> &mut MovePicker {
    if n == 0 { no_moves() }
    // SAFETY: as in `filled`.
    unsafe { m.assume_init_mut() }
}
impl Drop for Picker {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: `n` is set only after `m` has been written.
        if self.n != 0 { unsafe { self.m.assume_init_drop() } }
    }
}
impl Picker {
    #[inline(always)]
    pub(crate) fn count(&self) -> i32 { self.n }
    #[inline(always)]
    fn get(&self) -> &MovePicker { filled(self.n, &self.m) }
    #[inline(always)]
    fn get_mut(&mut self) -> &mut MovePicker { filled_mut(self.n, &mut self.m) }
    #[inline(always)]
    pub(crate) fn quiets_wait(&self) -> bool {
        let m = self.get();  // also before the first move, if the table has none: the scores want this node's refutations
        !m.bufs.unscored_quiets.is_empty() && m.bufs.good_captures.is_empty() && (m.tt_yielded || m.tt_move.is_none())
    }
    #[inline(always)]
    pub(crate) fn drop_waiting(&mut self) { self.get_mut().bufs.unscored_quiets.clear() }
    #[inline(always)]
    pub(crate) fn drop_quiets(&mut self) { self.get_mut().bufs.quiets.clear() }
}
/// Where a node's correction stands, and the corrected eval it gave.
#[derive(Copy, Clone)]
pub(crate) struct Corr { idx: CorrIdx, eval: i32 }
/// For nodes in check, which have none.
#[inline(always)]
pub(crate) fn no_corr() -> Corr { Corr { idx: CorrIdx { stm: 0, slots: [0; CK_COUNT], cont: None }, eval: 0 } }

/// One thread's search as the rules see it (`s`): this engine's board, tables and clock behind one name.
pub(crate) struct Searcher<'a, 'r> {
    pub(crate) board: &'a mut crate::Board,
    pub(crate) of: &'a mut super::Search,
    pub(crate) engine: &'a mut EngineState,
    pub(crate) rep: &'a mut Vec<u64>,
    pub(crate) key: u64,
    pub(crate) ply: usize,
    /// By ply: what takes the move back, None before the first.
    undo: [Made; UNDOS],
    /// What a null move changes: key, en passant, both clocks.
    nulls: [(u64, Option<u8>, u32, u32); super::MAX_PLY],
    root: Option<&'a mut Root<'r>>,
}
const UNDOS: usize = super::MAX_PLY + 128;
#[derive(Copy, Clone)]
struct Made { undo: Undo, mv: Option<Move>, key: u64 }
const NOT_MADE: Made = Made {
    undo: Undo { captured: None, captured_sq: 0, castling: 0, en_passant: 0, halfmove_clock: 0, fullmove_number: 0, moved_piece: Piece { color: Color::White, kind: PieceType::Pawn } },
    mv: None, key: 0,
};

impl<'r> Searcher<'_, 'r> {
    #[inline(always)]
    pub(crate) fn stopped(&self) -> bool { if self.of.stop { cold_path(); true } else { false } }
    #[inline(always)]
    pub(crate) fn enter(&mut self, below: bool, ex: Option<Move>, main: bool) -> Draw {
        self.of.nodes += 1;
        if self.of.should_stop() { cold_path(); return Draw::No; }
        // Quiescence has no limit of its own; its room ends far beyond any line of captures and evasions (it then says draw).
        if self.ply >= if main { super::MAX_PLY - 1 } else { UNDOS - 1 } { cold_path(); return Draw::TooDeep; }
        let clock = self.board.halfmove_clock;
        if clock >= 100 { cold_path(); return Draw::Fifty; }
        if is_repetition(self.rep, self.key, clock) { return Draw::Now; }
        if is_insufficient_material(self.board) {
            cold_path();
            return if (self.board.bb.pieces[0][1] | self.board.bb.pieces[1][1]).count_ones() == 2 { Draw::TwoKnights } else { Draw::Now };
        }
        if below {
            if upcoming(self.board, self.rep, self.key, self.of.null_idx, ex) {
                return Draw::CanRepeat;
            }
        }
        Draw::No
    }
    /// The path is as long as the arrays by ply are.
    #[inline(always)]
    pub(crate) fn too_deep(&self, draw: Draw) -> bool { draw == Draw::TooDeep }
    #[cold]
    #[inline(never)]
    pub(crate) fn plain_eval(&mut self) -> i32 { eval_for_side(self.board) }
    #[inline(always)]
    pub(crate) fn params(&self) -> &SearchParams { &self.engine.search_params }
    /// Endgame tables are loaded and the last move was a zeroing one.
    #[inline(always)]
    pub(crate) fn tables(&self) -> bool {
        if self.engine.syzygy.is_some() && self.ply > 0 && self.board.halfmove_clock == 0 { cold_path(); true } else { false }
    }
    #[cold]
    #[inline(never)]
    pub(crate) fn probe_tables(&mut self) -> i32 {
        if self.board.castling != 0 || syzygy::piece_count(self.board) > self.engine.syzygy_probe_limit { return NONE; }
        let Some(tb) = self.engine.syzygy.clone() else { return NONE };
        syzygy::probe_wdl(&tb, self.board).unwrap_or(NONE)
    }
    #[inline(always)]
    pub(crate) fn probe(&mut self) -> Entry { Entry(self.engine.tt.probe_word(self.key)) }
    /// The fifty-move clock, in halfmoves.
    #[inline(always)]
    pub(crate) fn clock(&self) -> i32 { self.board.halfmove_clock as i32 }
    /// The null move's child is probed almost as soon as it is made, so its entries are requested before this node's evaluation,
    /// which then hides the loads. With the AVX-512 kernels only: no gain on a Broadwell server.
    #[inline(always)]
    pub(crate) fn expect_null(&mut self) {
        if crate::emit::vector_lists() {
            let key = null_move_hash(self.key, self.board.en_passant, &self.engine.zobrist);
            self.engine.tt.prefetch(key);
            self.engine.eval_cache.prefetch(key);
        }
    }
    #[inline(always)]
    pub(crate) fn corrections(&mut self, prev: Option<Move>) -> Corr {
        let idx = CorrIdx::new(self.board, prev);
        self.engine.corr.prefetch(&idx);
        Corr { idx, eval: 0 }
    }
    /// The net's value corrected by what the node's correction entries have learnt and tightened by the table's entry.
    #[inline(always)]
    pub(crate) fn static_eval(&mut self, c: &mut Corr, raw: Eval, tt: Entry) -> Eval {
        c.eval = self.engine.corr.apply(&c.idx, scale_static_eval(self.board, raw, &self.engine.search_params));
        super::shared_rules::refined(tt, c.eval, Ply(self.ply as i32), self.clock())
    }
    #[inline(always)]
    pub(crate) fn correct(&mut self, c: &Corr, depth: Depth, best: i32, best_move: Option<Move>, bound: Bound) {
        update_correction(self.engine, self.board, &c.idx, depth, best, best_move, c.eval, bound);
    }
    /// The net's value of the position: from the table's entry, the evaluation cache or the net.
    #[inline(always)]
    pub(crate) fn eval(&mut self, tt: Entry) -> Eval {
        if tt.is_some() && tt_eval(tt) != NONE { return tt_eval(tt); }
        self.engine.eval_cache.eval(self.board, self.key)
    }
    #[inline(always)]
    pub(crate) fn eval_child(&mut self) -> Eval { self.engine.eval_cache.eval(self.board, self.key) }
    #[inline(always)]
    pub(crate) fn set_eval(&mut self, v: i32) { self.of.static_evals[self.ply] = v; }
    #[inline(always)]
    pub(crate) fn is_improving(&self, v: i32) -> bool {
        self.ply >= 2 && self.of.static_evals[self.ply - 2] != NO_EVAL && v > self.of.static_evals[self.ply - 2]
    }
    #[inline(always)]
    pub(crate) fn fullness(&self) -> i32 { fullness(self.board) }
    #[inline(always)]
    pub(crate) fn has_pieces(&self) -> bool {
        let p = &self.board.bb.pieces[color_index(self.board.side_to_move)];
        p[1] | p[2] | p[3] | p[4] != 0
    }
    #[cold]
    #[inline(never)]
    pub(crate) fn any_move(&mut self) -> bool { !no_king_or_pawn_move(self.board, &mut self.of.move_buf) }
    #[cold]
    #[inline(never)]
    pub(crate) fn two_knights(&mut self) -> i32 { two_knights_score(self.board, self.ply) }

    /// Makes the node's moves and its picker, and returns the opponent's attacks the histories are read with.
    #[inline(always)]
    pub(crate) fn gen(&mut self, pk: &mut Picker, wanted: Wanted, tt_move: Option<Move>) -> Board {
        if pk.n != 0 { *pk = lists(); }  // a list used again
        let (board, engine, buf) = (&*self.board, &*self.engine, &mut self.of.move_buf);
        if wanted == Wanted::ProbCut { cold_path(); }
        let captures = wanted == Wanted::Captures || wanted == Wanted::ProbCut;
        // All enemy attacks together also settle the king's moves in the generator (an empty map: the threat features are off).
        let maps = if wanted == Wanted::All { Some(node_threat_maps(board, &engine.search_params)) } else { None };
        self.board.generate_legal_moves_with(captures, maps.and_then(|m| (m.all != 0).then_some(m.all)), buf);
        let board = &*self.board;
        if buf.is_empty() { cold_path(); return 0; }
        let n = buf.len() as i32;
        let maps = if wanted == Wanted::Evasions { Some(node_threat_maps(board, &engine.search_params)) } else { maps };
        // The first capture is made, and its child probed, right after the picker is built, so in quiescence the entries are
        // requested before the exchanges are worked out. Not on Apple's CPUs, where this has not been timed.
        let early = crate::emit::vector_lists() && wanted == Wanted::Captures;
        if early { for &mv in &*buf { prefetch_child(self.key, board, mv, engine); } }
        fill(&mut pk.m, board, engine, tt_move, if wanted == Wanted::All { pawn_slot(board) } else { None }, maps, buf);
        pk.n = n;
        if wanted != Wanted::ProbCut && !early { prefetch_captures(self.key, board, pk.get(), engine); }
        pk.get().threats
    }
    /// The quiets' scores, with this node's refutations.
    #[inline(always)]
    pub(crate) fn score(&mut self, pk: &mut Picker, k0: Option<Move>, k1: Option<Move>, counter: Option<Move>, prev: Option<Move>) {
        let m = pk.get_mut();
        m.killers = [k0, k1];
        m.counter_move = counter;
        m.prev_move = prev;
        m.score_quiets(self.board, self.engine);
    }
    /// The next move. Its child's hash and evaluation entries are requested at once, before the pruning checks and `make`.
    #[inline(always)]
    pub(crate) fn pick(&mut self, pk: &mut Picker) -> Option<Move> {
        let (mv, stage) = pk.get_mut().next(self.board, self.engine)?;
        pk.stage = stage;
        pk.early = prefetch_child(self.key, self.board, mv, self.engine);
        Some(mv)
    }
    #[inline(always)]
    pub(crate) fn any_special(&mut self, pk: &mut Picker, k0: Option<Move>, k1: Option<Move>, counter: Option<Move>, ex: Option<Move>) -> bool {
        let board = &*self.board;
        let ci = pk.check.get_or_insert_with(|| CheckInfo::new(board));
        filled(pk.n, &pk.m).bufs.unscored_quiets.iter().any(|&mv| { let m = Some(mv); m == k0 || m == k1 || m == counter || m == ex || ci.gives_check(board, mv) })
    }
    #[inline(always)]
    pub(crate) fn gives_check(&mut self, pk: &mut Picker, mv: Move) -> bool {
        let board = &*self.board;
        pk.check.get_or_insert_with(|| CheckInfo::new(board)).gives_check(board, mv)
    }
    #[inline(always)]
    pub(crate) fn retain(&mut self, pk: &mut Picker, k0: Option<Move>, k1: Option<Move>, counter: Option<Move>) {
        let board = &*self.board;
        let ci = pk.check.get_or_insert_with(|| CheckInfo::new(board));
        filled_mut(pk.n, &mut pk.m).retain_quiets(|mv| { let m = Some(mv); m == k0 || m == k1 || m == counter || ci.gives_check(board, mv) });
    }
    #[inline(always)]
    pub(crate) fn see_ge(&self, mv: Move, least: i32) -> bool { see_ge(self.board, mv, least) }
    #[inline(always)]
    pub(crate) fn make(&mut self, pk: &mut Picker, mv: Move) -> bool {
        // Let the next quiet's entries arrive while this move is searched: the request in `pick` comes too late to hide main
        // memory. Only on Apple's CPUs (-3% time) and those with the AVX-512 kernels, which can have many more loads under way:
        // on a Broadwell server it cost 0.5-1%.
        if cfg!(target_vendor = "apple") || crate::emit::vector_lists() {
            let stage = pk.stage;
            if let Some(next) = pk.get_mut().peek(stage) { prefetch_child(self.key, self.board, next, self.engine); }
        }
        let undo = self.board.make_move(mv);
        let child = prefetched_child_key(pk.early, self.key, self.board, mv, undo, self.engine);
        if let Some(st) = self.board.nnue.as_deref() { st.prefetch_pending(); }
        self.undo[self.ply] = Made { undo, mv: Some(mv), key: self.key };
        self.down(child);
        self.board.is_in_check(self.board.side_to_move)
    }
    pub(crate) fn make_root(&mut self, mv: Move) -> bool {
        let undo = self.board.make_move(mv);
        let child = child_hash(self.key, self.board, mv, undo, &self.engine.zobrist);
        self.undo[self.ply] = Made { undo, mv: Some(mv), key: self.key };
        self.down(child);
        self.board.is_in_check(self.board.side_to_move)
    }
    #[inline(always)]
    fn down(&mut self, key: u64) { self.rep.push(key); self.key = key; self.ply += 1; }
    #[inline(always)]
    pub(crate) fn unmake(&mut self) {
        self.rep.pop();
        self.ply -= 1;
        let made = &self.undo[self.ply];
        self.key = made.key;
        self.board.undo_move(made.mv.expect("a move to take back"), made.undo);
    }
    #[inline(always)]
    pub(crate) fn make_null(&mut self) -> Mark {
        let b = &mut *self.board;
        let child = null_move_hash(self.key, b.en_passant, &self.engine.zobrist);
        self.engine.tt.prefetch(child);
        self.engine.eval_cache.prefetch(child);
        self.nulls[self.ply] = (self.key, b.en_passant, b.halfmove_clock, b.fullmove_number);
        b.en_passant = None;
        if b.side_to_move == Color::Black { b.fullmove_number = b.fullmove_number.saturating_add(1); }
        b.side_to_move = b.side_to_move.opposite();
        b.halfmove_clock = b.halfmove_clock.saturating_add(1);
        self.down(child);
        let was = self.of.null_idx;
        self.of.null_idx = self.rep.len() - 1;
        was as i32
    }
    #[inline(always)]
    pub(crate) fn unmake_null(&mut self, was: Mark) {
        self.rep.pop();
        self.ply -= 1;
        self.of.null_idx = was as usize;
        let b = &mut *self.board;
        (self.key, b.en_passant, b.halfmove_clock, b.fullmove_number) = self.nulls[self.ply];
        b.side_to_move = b.side_to_move.opposite();
    }
    #[inline(always)]
    pub(crate) fn killer(&self, k: i32) -> Option<Move> { self.of.killers[self.ply][k as usize] }
    #[inline(always)]
    pub(crate) fn set_killer(&mut self, mv: Move) {
        let k = &mut self.of.killers[self.ply];
        if k[0] != Some(mv) { k[1] = k[0]; k[0] = Some(mv); }
    }
    #[inline(always)]
    pub(crate) fn counter(&self, prev: Option<Move>) -> Option<Move> { counter_move_for(self.engine, self.board.side_to_move, prev) }
    #[inline(always)]
    pub(crate) fn set_counter(&mut self, prev: Option<Move>, mv: Move) {
        if let Some(p) = prev { self.engine.counter_moves[color_index(self.board.side_to_move)][p.from() as usize][p.to() as usize] = Some(mv); }
    }
    #[inline(always)]
    pub(crate) fn is_capture(&self, mv: Move) -> bool { is_capture_move(self.board, mv) }
    #[inline(always)]
    pub(crate) fn rook_takes_minor(&self, mv: Move) -> bool {
        let at = |s: u8| self.board.squares[s as usize].map(|p| p.kind);
        at(mv.from()) == Some(PieceType::Rook) && matches!(at(mv.to()), Some(PieceType::Knight | PieceType::Bishop))
    }
    /// Neither square of the move is attacked by the opponent, as far as the node knows: nothing can take the piece, and a line
    /// the move opens would have attacked `from`.
    #[inline(always)]
    pub(crate) fn safe(&self, pk: &Picker, mv: Move) -> bool {
        let attacked = pk.get().maps.all;
        attacked != 0 && attacked & (1 << mv.from() | 1 << mv.to()) == 0
    }
    /// All quiet histories of a move together (each within +-HIST_UNIT), for the options that couple prunes and reductions to them.
    #[inline(always)]
    pub(crate) fn quiet_history(&self, pk: &Picker, mv: Move, prev: Option<Move>, thr: Board) -> i32 {
        history_score(&self.engine.history, self.board.side_to_move, thr, mv)
            + continuation_history_score(self.engine, self.board, prev, mv)
            + pawn_history_score(self.engine, self.board, pk.get().pawn_slot, mv) * pawn_hist_coupled_pct() / 100
    }
    #[inline(always)]
    pub(crate) fn capture_history(&self, mv: Move) -> i32 { capture_history_score(self.engine, self.board.side_to_move, self.board, mv) }
    #[inline(always)]
    pub(crate) fn quiet_is_good(&self, mv: Move, prev: Option<Move>, thr: Board) -> bool {
        history_score(&self.engine.history, self.board.side_to_move, thr, mv) > 0
            || continuation_history_score(self.engine, self.board, prev, mv) > 0
    }
    #[inline(always)]
    pub(crate) fn lmr(&self, depth: Depth, idx: i32) -> i32 { self.engine.lmr_table[(depth.0 & 63) as usize][(idx & 63) as usize] }
    // The tried moves of a node: quiets from the front, captures from the back, in the room of the picker's list.
    #[inline(always)]
    pub(crate) fn set_tried(&mut self, pk: &mut Picker, i: i32, mv: Move) {
        pk.get_mut().bufs.tried[i as usize & (PICK_CAP - 1)] = Some(mv);
    }
    #[inline(always)]
    pub(crate) fn tried(&self, pk: &Picker, i: i32) -> Move { pk.get().bufs.tried[i as usize & (PICK_CAP - 1)].expect("a tried move") }
    #[inline(always)]
    pub(crate) fn add_capture(&mut self, mv: Move, d: i32) { apply_capture_history_delta(self.engine, self.board.side_to_move, self.board, mv, d) }
    #[inline(always)]
    pub(crate) fn add_quiet(&mut self, pk: &Picker, mv: Move, prev: Option<Move>, thr: Board, d: i32, continuation: i32) {
        apply_history_delta(self.engine, self.board.side_to_move, thr, mv, d);
        apply_continuation_history_delta(self.engine, self.board, prev, mv, continuation);
        apply_pawn_history_delta(self.engine, self.board, pk.get().pawn_slot, mv, d);
    }
    #[inline(always)]
    pub(crate) fn store(&mut self, depth: Depth, score: i32, has_eval: bool, v: Eval, bound: Bound, mv: Option<Move>, pv: bool) {
        self.engine.tt.store(self.key, depth.0, score_to_tt(score, self.ply), has_eval.then_some(v), bound, mv, pv);
    }

    // ---- The root ----
    fn at_root(&mut self) -> &mut Root<'r> { self.root.as_mut().expect("a search from the root") }
    pub(crate) fn no_move(&mut self) {}
    #[inline(always)]
    pub(crate) fn told_to_stop(&mut self) -> bool { self.of.should_stop() }
    /// A root of selected moves leaves no table entry; its own last best move goes first.
    pub(crate) fn root_move_first(&mut self, tt_move: Option<Move>) -> Option<Move> { if self.of.restricted_root && self.of.root_best.is_some() { self.of.root_best } else { tt_move } }
    pub(crate) fn order_root(&mut self, tt_move: Option<Move>) {
        #[cfg(test)]
        ROOT_SEARCHES.with(|n| n.set(n.get() + 1));
        if self.of.root_nodes.is_empty() { self.of.root_nodes = vec![0; 64 * 64]; }
        order_moves(self.board, self.engine, self.root.as_mut().unwrap().moves, tt_move);
    }
    pub(crate) fn root_move(&mut self, i: i32) -> Move { self.at_root().moves[i as usize] }
    pub(crate) fn root_mark(&mut self) { let nodes = self.of.nodes; self.at_root().mark = nodes; }
    pub(crate) fn root_count(&mut self, mv: Move) { let from = self.at_root().mark; self.of.root_nodes[root_node_index(mv)] += self.of.nodes - from; }
    pub(crate) fn set_window_move(&mut self, mv: Option<Move>) { self.at_root().window_move = mv; }
    pub(crate) fn window_move(&mut self) -> Option<Move> { self.at_root().window_move }
    /// `best`: none after a fail low, whose best move is only the highest of upper bounds; the entry then keeps the last one.
    pub(crate) fn store_root(&mut self, depth: Depth, score: i32, bound: Bound, best: Option<Move>) {
        if !self.of.restricted_root { self.store(depth, score, false, 0, bound, best, true); }
        else if best.is_some() { self.of.root_best = best; }
    }
    pub(crate) fn last_score(&mut self) -> i32 { self.at_root().score }
    pub(crate) fn next_depth(&mut self) -> Depth {
        let stop = self.of.should_stop();
        Depth(self.at_root().next(stop))
    }
    pub(crate) fn depth_done(&mut self, score: i32, mv: Option<Move>) {
        let root = self.root.as_mut().unwrap();
        root.done(score, mv, self.of, self.engine);
    }

    // ---- The recorder of the search tests (search_rules.rs) ----
    #[cfg(not(test))]
    #[inline(always)]
    pub(crate) fn recorded(&mut self, _ex: Option<Move>, _xs: i32) -> bool { false }
    #[cfg(not(test))]
    pub(crate) fn record_quiescence(&mut self, _: Ply, _: Score, _: Score, _: Option<Move>, _: bool, _: bool) -> Score { unreachable!() }
    #[cfg(not(test))]
    pub(crate) fn record_negamax(&mut self, _: Ply, _: Depth, _: Score, _: Score, _: Option<Move>, _: bool, _: bool, _: bool, _: Option<Move>, _: Count) -> Score { unreachable!() }
    /// `xs`: below 0 in quiescence.
    #[cfg(test)]
    pub(crate) fn recorded(&mut self, _ex: Option<Move>, xs: i32) -> bool {
        if xs >= 0 { self.of.se_ext[self.ply] = xs as u8; }
        super::rules::recording()
    }
    #[cfg(test)]
    pub(crate) fn record_quiescence(&mut self, _: Ply, alpha: Score, beta: Score, prev: Option<Move>, check: bool, handed: bool) -> Score {
        let handoff = handed.then_some(AfterNegamax { in_check: check });
        super::rules::quiescence(self.board, alpha, beta, self.of, self.engine, self.rep, self.key, self.ply, handoff, prev)
    }
    #[cfg(test)]
    pub(crate) fn record_negamax(&mut self, _: Ply, depth: Depth, alpha: Score, beta: Score, prev: Option<Move>, allow_null: bool, check: bool, cut: bool, ex: Option<Move>, _: Count) -> Score {
        let was = std::mem::replace(&mut self.of.excluded[self.ply], ex);
        let v = super::rules::negamax(self.board, depth.0, alpha, beta, self.ply, self.of, self.engine, self.rep, self.key, prev, allow_null, Some(check), cut);
        self.of.excluded[self.ply] = was;
        v
    }
}

/// What the root keeps from depth to depth.
pub(super) struct Root<'a> {
    pub(super) moves: &'a mut Vec<Move>,
    /// Score and best move of the last completed depth.
    pub(super) score: i32,
    pub(super) best: Option<Move>,
    pub(super) completed: i32,
    pub(super) max_depth: i32,
    /// Completed depths for which the best move has held.
    stable: usize,
    window_move: Option<Move>,
    mark: u64,
    pub(super) pace: Pace,
}
/// Who says when to go on.
pub(super) enum Pace {
    /// The thread that manages the time, reports and picks the move.
    Main { start: Instant, soft_ms: Option<u64>, reported_nodes: u64, over: bool },
    /// A Lazy SMP helper: it keeps level with the main thread. Each depth starts above the main thread's last completed one,
    /// for odd-numbered helpers one ply further ahead, so that the threads spread over two depths.
    Helper { smp: Arc<SmpShared>, idx: usize },
}
impl<'a> Root<'a> {
    pub(super) fn new(moves: &'a mut Vec<Move>, max_depth: i32, pace: Pace) -> Self {
        let best = moves.first().copied();
        Self { moves, score: -INF, best, completed: 0, max_depth: max_depth.max(1), stable: 0, window_move: None, mark: 0, pace }
    }
    fn next(&mut self, stop: bool) -> i32 {
        let depth = match &self.pace {
            Pace::Main { over, .. } => if *over { return 0 } else { self.completed + 1 },
            Pace::Helper { smp, idx } => (self.completed + 1).max(smp.main_depth.load(Ordering::Relaxed) + 1 + (idx & 1) as i32),
        };
        if stop || depth > self.max_depth { return 0; }
        self.completed = depth - 1; // `done` adds the one now begun
        depth
    }
    fn done(&mut self, score: i32, mv: Option<Move>, search: &mut super::Search, engine: &EngineState) {
        let before = std::mem::replace(&mut self.score, score);
        self.completed += 1;
        let d = self.completed;
        self.stable = if mv.is_some() && mv != self.best { 0 } else { self.stable + 1 };
        if let Some(m) = mv {
            self.best = mv;
            if let Some(pos) = self.moves.iter().position(|x| *x == m) { self.moves.swap(0, pos); }
        }
        let Pace::Main { start, soft_ms, reported_nodes, over } = &mut self.pace else { return };
        if let Some(smp) = &search.smp { smp.main_depth.store(d, Ordering::Relaxed); }
        let elapsed = start.elapsed().as_millis() as u64;
        let nodes = search.total_nodes();
        if !QUIET_SEARCH.with(|q| q.get()) {
            print_info(d, score, nodes, elapsed, self.best);
            *reported_nodes = nodes;
        }
        *over = nodes >= SOFT_NODE_LIMIT.with(|s| s.get())
            || soft_ms.is_some_and(|soft| elapsed >= soft_target(soft, self.stable, d, score, before, self.best, search, engine));
    }
}

/// The side to move can play a reversible move, other than the one left out, back into a position that `is_repetition` would
/// score as a draw (see `cycle.rs`). The scan stops at the last null move on the path.
#[inline(always)]
fn upcoming(board: &crate::Board, rep: &[u64], key: u64, null_idx: usize, ex: Option<Move>) -> bool {
    let back = rep.len() - 1 - null_idx;
    crate::cycle::upcoming_repetition(board, rep, key, back)
        && ex.is_none_or(|mv| crate::cycle::upcoming_repetition_except(board, rep, key, back, mv))
}
/// Out of line: four places in the rules ask for it.
#[inline(never)]
fn fill(at: &mut MaybeUninit<MovePicker>, board: &crate::Board, engine: &EngineState, tt_move: Option<Move>, pawn_slot: Option<usize>, maps: Option<ThreatMaps>, buf: &mut Vec<Move>) {
    at.write(MovePicker::new(board, engine, tt_move, None, None, &[None, None], pawn_slot, maps, buf));
}
fn new_search<'a, 'r>(
    board: &'a mut crate::Board, search: &'a mut super::Search, engine: &'a mut EngineState, rep: &'a mut Vec<u64>, key: u64, ply: usize,
    root: Option<&'a mut Root<'r>>,
) -> Searcher<'a, 'r> {
    Searcher {
        board, of: search, engine, rep, key, ply, undo: [NOT_MADE; UNDOS],
        nulls: [(0, None, 0, 0); super::MAX_PLY], root,
    }
}

/// Iterative deepening from `board` by the shared rules.
#[inline(never)]
pub(super) fn deepen(
    board: &mut crate::Board, search: &mut super::Search, engine: &mut EngineState, rep: &mut Vec<u64>, key: u64, root: &mut Root,
) {
    let check = board.is_in_check(board.side_to_move);
    let n = root.moves.len() as i32;
    super::shared_rules::root(&mut new_search(board, search, engine, rep, key, 0, Some(root)), Ply(0), n, check);
}

/// Quiescence of a position that stands for itself (no path, no draw by the last moves).
pub(super) fn settled(board: &mut crate::Board, search: &mut super::Search, engine: &mut EngineState, rep: &mut Vec<u64>, key: u64) -> i32 {
    let check = board.is_in_check(board.side_to_move);
    super::shared_rules::quiescence(&mut new_search(board, search, engine, rep, key, 0, None), Ply(0), -INF, INF, None, check, true)
}

// ---- The search's parts one at a time, as the tests call them ----
#[cfg(test)]
pub(super) mod parts {
    use super::*;
    /// Quiescence entered from negamax at the same position.
    pub(in crate::search) struct AfterNegamax { pub(in crate::search) in_check: bool }
    pub(in crate::search) fn stalemated(board: &mut crate::Board, moves: &mut Vec<Move>) -> bool {
        let own = &board.bb.pieces[color_index(board.side_to_move)];
        own[1] | own[2] | own[3] | own[4] == 0 && no_king_or_pawn_move(board, moves)
    }
    pub(in crate::search) fn upcoming_repetition(board: &crate::Board, rep: &[u64], key: u64, search: &super::super::Search, ply: usize) -> bool {
        super::upcoming(board, rep, key, search.null_idx, search.excluded.get(ply).copied().flatten())
    }
    pub(in crate::search) fn tt_refine_eval(e: Option<crate::tt::TTEntry>, v: i32, ply: usize, clock: u32) -> i32 {
        crate::search::shared_rules::refined(Entry(e.map_or(0, |e| e.word())), v, Ply(ply as i32), clock as i32)
    }
    pub(in crate::search) fn is_tactical_move(board: &crate::Board, mv: Move) -> bool { is_queening(mv) || is_capture_move(board, mv) }
    pub(in crate::search) fn insufficient_material_score(board: &mut crate::Board, ply: usize) -> i32 {
        if (board.bb.pieces[0][1] | board.bb.pieces[1][1]).count_ones() == 2 { two_knights_score(board, ply) } else { 0 }
    }
    pub(in crate::search) fn tb_score(wdl: i32, ply: usize) -> (i32, Bound) {
        (crate::search::shared_rules::tables_score(wdl, Ply(ply as i32)), crate::search::shared_rules::tables_bound(wdl))
    }
    pub(in crate::search) use crate::search::shared_rules::LateQuiet;
    impl LateQuiet {
        pub(in crate::search) fn reduction(&self, base: i32, depth: i32, p: &SearchParams) -> i32 { crate::search::shared_rules::late_reduction(p, base, Depth(depth), self) }
    }
    pub(in crate::search) fn history_bonus(depth: i32) -> i32 { crate::search::shared_rules::history_bonus(Depth(depth)) }
    pub(in crate::search) fn whole_plies(r: i32, depth: i32) -> i32 { crate::search::shared_rules::whole_plies(r, Depth(depth)).0 }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn negamax(
        board: &mut crate::Board, depth: i32, alpha: i32, beta: i32, ply: usize, search: &mut super::super::Search, engine: &mut EngineState, rep: &mut Vec<u64>,
        key: u64, prev: Option<Move>, allow_null: bool, known_check: Option<bool>, cut: bool,
    ) -> i32 {
        let check = known_check.unwrap_or_else(|| board.is_in_check(board.side_to_move));
        let (ex, xs) = (search.excluded[ply], search.se_ext[ply] as i32);
        crate::search::shared_rules::negamax(&mut new_search(board, search, engine, rep, key, ply, None), Ply(ply as i32), Depth(depth), alpha, beta, prev, allow_null, check, cut, ex, xs)
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn quiescence(
        board: &mut crate::Board, alpha: i32, beta: i32, search: &mut super::super::Search, engine: &mut EngineState, rep: &mut Vec<u64>, key: u64, ply: usize,
        handoff: Option<AfterNegamax>, prev: Option<Move>,
    ) -> i32 {
        let check = handoff.as_ref().map_or_else(|| board.is_in_check(board.side_to_move), |h| h.in_check);
        crate::search::shared_rules::quiescence(&mut new_search(board, search, engine, rep, key, ply, None), Ply(ply as i32), alpha, beta, prev, check, handoff.is_some())
    }
    fn at_root(
        board: &mut crate::Board, key: u64, search: &mut super::super::Search, engine: &mut EngineState, moves: &mut Vec<Move>, rep: &mut Vec<u64>,
        run: impl FnOnce(&mut Searcher, i32, bool) -> i32,
    ) -> (i32, Option<Move>, bool) {
        let check = board.is_in_check(board.side_to_move);
        let n = moves.len() as i32;
        let mut root = Root::new(moves, 1, Pace::Main { start: Instant::now(), soft_ms: None, reported_nodes: 0, over: false });
        let mut s = new_search(board, search, engine, rep, key, 0, Some(&mut root));
        let score = run(&mut s, n, check);
        let best = s.window_move();
        (score, best, !s.of.stop)
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn search_root(
        board: &mut crate::Board, depth: i32, alpha: i32, beta: i32, key: u64, search: &mut super::super::Search, engine: &mut EngineState, moves: &mut Vec<Move>,
        rep: &mut Vec<u64>,
    ) -> (i32, Option<Move>, bool) {
        at_root(board, key, search, engine, moves, rep, |s, n, check| crate::search::shared_rules::search_window(s, Ply(0), n, check, Depth(depth), alpha, beta))
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn aspiration_search(
        board: &mut crate::Board, depth: i32, last: i32, key: u64, search: &mut super::super::Search, engine: &mut EngineState, moves: &mut Vec<Move>, rep: &mut Vec<u64>,
    ) -> (i32, Option<Move>, bool) {
        at_root(board, key, search, engine, moves, rep, |s, n, check| crate::search::shared_rules::aspiration(s, Ply(0), n, check, Depth(depth), last))
    }
}
