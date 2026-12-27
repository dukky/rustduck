//! What the search rules (`rules.rs`, written once for this engine and for the graphics card) may ask for, by this engine's own
//! means: its board, move picker, tables, prefetches and net, the clock and the state shared by threads. A child of `search`,
//! whose private parts it uses. The card's counterpart is `rt.h` in engine-learning, experiments/gpu-compiler.
use super::*;
pub(super) use super::SearchParams;
pub(crate) use crate::tunables::*;
pub(crate) use std::cmp::{max, min};
use std::mem::MaybeUninit;

pub(crate) type Score = i32;
pub(crate) type Eval = i32;
pub(crate) type Depth = i32;
pub(crate) type Ply = i32;
pub(crate) type Count = i32;
pub(crate) type Ext = i32;
pub(crate) type Move = u16; // Move::raw, 0 for none
pub(crate) type Entry = u64; // the hash table's own word, 0 for none
pub(crate) type Board = u64;
pub(crate) const INF: i32 = super::INF;
pub(crate) const MATE: i32 = MATE_SCORE;
pub(crate) const MAX_PLY: i32 = super::MAX_PLY as i32;
pub(crate) const TB_WIN: i32 = syzygy::TB_WIN;
pub(crate) const NO_EVAL: i32 = super::NO_EVAL;
pub(crate) const NONE: i32 = i16::MIN as i32;
pub(crate) const EXACT: i32 = 0;
pub(crate) const LOWER: i32 = 1;
pub(crate) const UPPER: i32 = 2;
pub(crate) const DRAW: i32 = 1;
pub(crate) const UPCOMING: i32 = 2;
pub(crate) const FIFTY: i32 = 3;
pub(crate) const KNIGHTS: i32 = 4;
const DEEP: i32 = 5;
pub(crate) const CAPTURES: i32 = 0;
pub(crate) const EVASIONS: i32 = 1;
pub(crate) const PROBCUT: i32 = 2;
pub(crate) const ALL: i32 = 3;
pub(crate) const TT: i32 = 0;
pub(crate) const GOOD: i32 = 1;
pub(crate) const PRIORITY: i32 = 2;
pub(crate) const QUIET: i32 = 3;
pub(crate) const BAD: i32 = 4;
type Mv = crate::Move;
#[inline(always)]
fn mv_of(m: Move) -> Option<Mv> { if m == 0 { None } else { Some(Mv::from_raw(m)) } }
#[inline(always)]
fn sure(m: Move) -> Mv { Mv::from_raw(m) }
#[inline(always)]
fn raw(m: Option<Mv>) -> Move { m.map_or(0, Mv::raw) }

#[inline(always)]
pub(crate) fn abs(v: i32) -> i32 { v.abs() }
#[inline(always)]
pub(crate) fn clamp(v: i32, lo: i32, hi: i32) -> i32 { v.max(lo).min(hi) }
#[inline(always)]
pub(crate) fn from_tt(s: i32, ply: i32) -> i32 { score_from_tt(s, ply as usize) }
#[inline(always)]
pub(crate) fn tt_score(e: Entry) -> i32 { (e >> 17) as i16 as i32 }
#[inline(always)]
pub(crate) fn tt_bound(e: Entry) -> i32 { ((e >> 57) & 3) as i32 }
#[inline(always)]
pub(crate) fn tt_depth(e: Entry) -> i32 { ((e >> 49) & 0xff) as i32 - 1 }
#[inline(always)]
pub(crate) fn tt_eval(e: Entry) -> i32 { (e >> 33) as i16 as i32 }
#[inline(always)]
pub(crate) fn tt_best(e: Entry) -> Move { e as u16 }
#[inline(always)]
pub(crate) fn tt_was_pv(e: Entry) -> bool { e >> 63 != 0 }
#[inline(always)]
pub(crate) fn is_queening(m: Move) -> bool { (m >> 12) & 7 == 4 }
/// A node's moves: the engine's picker, made in place by `gen`.
pub(crate) struct Picker {
    pub(crate) n: i32,
    pub(crate) stage: i32,
    made: bool,
    m: MaybeUninit<MovePicker>,
    check: Option<CheckInfo>,
    early: u64, // the key the picked move's child was asked for with
}
#[inline(always)]
pub(crate) fn lists() -> Picker { Picker { n: 0, stage: 0, made: false, m: MaybeUninit::uninit(), check: None, early: 0 } }
impl Drop for Picker {
    #[inline(always)]
    fn drop(&mut self) { if self.made { unsafe { self.m.assume_init_drop() } } }
}
impl Picker {
    // SAFETY of the two: the rules look at a picker only after `gen` has found moves and made it.
    #[inline(always)]
    fn get(&self) -> &MovePicker { debug_assert!(self.made); unsafe { self.m.assume_init_ref() } }
    #[inline(always)]
    fn get_mut(&mut self) -> &mut MovePicker { debug_assert!(self.made); unsafe { self.m.assume_init_mut() } }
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
#[derive(Copy, Clone)]
pub(crate) struct Corr { idx: MaybeUninit<CorrIdx>, eval: i32 }
#[inline(always)]
pub(crate) fn no_corr() -> Corr { Corr { idx: MaybeUninit::uninit(), eval: 0 } }

pub(crate) struct Search<'a, 'r> {
    pub(crate) board: &'a mut crate::Board,
    pub(crate) of: &'a mut super::Search,
    pub(crate) engine: &'a mut EngineState,
    pub(crate) rep: &'a mut Vec<u64>,
    pub(crate) key: u64,
    pub(crate) ply: usize,
    pub(crate) undo: [MaybeUninit<(Undo, Mv, u64)>; UNDOS],
    /// What a null move changes: key, en passant, both clocks.
    nulls: [MaybeUninit<(u64, Option<u8>, u32, u32)>; super::MAX_PLY],
    root: Option<&'a mut Root<'r>>,
}
const UNDOS: usize = super::MAX_PLY + 128;

impl<'r> Search<'_, 'r> {
    #[inline(always)]
    pub(crate) fn stopped(&self) -> bool { if self.of.stop { cold_path(); true } else { false } }
    #[inline(always)]
    pub(crate) fn enter(&mut self, below: bool, ex: Move, main: bool) -> i32 {
        self.of.nodes += 1;
        if self.of.should_stop() { cold_path(); return 0; }
        // Quiescence has no limit of its own; its room ends far beyond any line of captures and evasions (it then says draw).
        if self.ply >= if main { super::MAX_PLY - 1 } else { UNDOS - 1 } { cold_path(); return DEEP; }
        let clock = self.board.halfmove_clock;
        if clock >= 100 { cold_path(); return FIFTY; }
        if is_repetition(self.rep, self.key, clock) { return DRAW; }
        if is_insufficient_material(self.board) {
            cold_path();
            return if (self.board.bb.pieces[0][1] | self.board.bb.pieces[1][1]).count_ones() == 2 { KNIGHTS } else { DRAW };
        }
        if below {
            if upcoming(self.board, self.rep, self.key, self.of.null_idx, mv_of(ex)) {
                return UPCOMING;
            }
        }
        0
    }
    /// The path is as long as the arrays by ply are.
    #[inline(always)]
    pub(crate) fn too_deep(&self, draw: i32) -> bool { draw == DEEP }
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
    /// What it is given says which other tables the node will read: the card fetches them on the same way.
    #[inline(always)]
    pub(crate) fn probe(&mut self, _check: bool, _prev: Move) -> Entry { self.engine.tt.probe_word(self.key) }
    /// The fifty-move clock, in halfmoves.
    #[inline(always)]
    pub(crate) fn clock(&self) -> i32 { self.board.halfmove_clock as i32 }
    #[inline(always)]
    pub(crate) fn expect_null(&mut self) {
        if crate::emit::vector_lists() {
            let key = null_move_hash(self.key, self.board.en_passant, &self.engine.zobrist);
            self.engine.tt.prefetch(key);
            self.engine.eval_cache.prefetch(key);
        }
    }
    #[inline(always)]
    pub(crate) fn corrections(&mut self, prev: Move) -> Corr {
        let idx = CorrIdx::new(self.board, mv_of(prev));
        self.engine.corr.prefetch(&idx);
        Corr { idx: MaybeUninit::new(idx), eval: 0 }
    }
    #[inline(always)]
    pub(crate) fn corrected(&mut self, c: &mut Corr, v: Eval) -> i32 {
        // SAFETY: the rules ask only after `corrections`.
        c.eval = self.engine.corr.apply(unsafe { c.idx.assume_init_ref() }, scale_static_eval(self.board, v, &self.engine.search_params));
        c.eval
    }
    #[inline(always)]
    pub(crate) fn correct(&mut self, c: &Corr, depth: i32, best: i32, best_move: Move, bound: i32) {
        update_correction(self.engine, self.board, unsafe { c.idx.assume_init_ref() }, depth, best, mv_of(best_move), c.eval, bound_of(bound));
    }
    #[inline(always)]
    pub(crate) fn eval(&mut self) -> Eval { self.engine.eval_cache.eval(self.board, self.key) }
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

    #[inline(always)]
    pub(crate) fn gen(&mut self, pk: &mut Picker, kind: i32, tt_move: Move) -> Board {
        let (board, engine, buf) = (&*self.board, &*self.engine, &mut self.of.move_buf);
        debug_assert!(!pk.made);
        if kind == PROBCUT { cold_path(); }
        let captures = kind == CAPTURES || kind == PROBCUT;
        let maps = if captures { None } else if kind == ALL { Some(node_threat_maps(board, &engine.search_params)) } else { None };
        self.board.generate_legal_moves_with(captures, maps.and_then(|m| (m.all != 0).then_some(m.all)), buf);
        let board = &*self.board;
        pk.n = buf.len() as i32;
        if buf.is_empty() { cold_path(); return 0; }
        let maps = if kind == EVASIONS { Some(node_threat_maps(board, &engine.search_params)) } else { maps };
        let early = crate::emit::vector_lists();
        if early && kind == CAPTURES { for &mv in &*buf { prefetch_child(self.key, board, mv, engine); } }
        fill(&mut pk.m, board, engine, mv_of(tt_move), if kind == ALL { pawn_slot(board) } else { None }, maps, buf);
        pk.made = true;
        if kind != PROBCUT && !(early && kind == CAPTURES) { prefetch_captures(self.key, board, pk.get(), engine); }
        pk.get().threats
    }
    /// The quiets' scores, with this node's refutations.
    #[inline(always)]
    pub(crate) fn score(&mut self, pk: &mut Picker, k0: Move, k1: Move, counter: Move, prev: Move, _threats: Board) {
        let m = pk.get_mut();
        m.killers = [mv_of(k0), mv_of(k1)];
        m.counter_move = mv_of(counter);
        m.prev_move = mv_of(prev);
        m.score_quiets(self.board, self.engine);
    }
    #[inline(always)]
    pub(crate) fn pick(&mut self, pk: &mut Picker, _tt_move: Move) -> Move {
        let Some((mv, stage)) = pk.get_mut().next(self.board, self.engine) else { return 0 };
        pk.stage = match stage { Stage::Tt => TT, Stage::GoodCapture => 1, Stage::PriorityQuiet => PRIORITY, Stage::Quiet => QUIET, Stage::BadCapture => BAD };
        pk.early = prefetch_child(self.key, self.board, mv, self.engine);
        mv.raw()
    }
    #[inline(always)]
    pub(crate) fn any_special(&mut self, pk: &mut Picker, k0: Move, k1: Move, counter: Move, ex: Move) -> bool {
        let board = &*self.board;
        let ci = pk.check.get_or_insert_with(|| CheckInfo::new(board));
        let list = unsafe { pk.m.assume_init_ref() };
        list.bufs.unscored_quiets.iter().any(|&mv| { let m = mv.raw(); m == k0 || m == k1 || m == counter || m == ex || ci.gives_check(board, mv) })
    }
    #[inline(always)]
    pub(crate) fn gives_check(&mut self, pk: &mut Picker, mv: Move) -> bool {
        let board = &*self.board;
        pk.check.get_or_insert_with(|| CheckInfo::new(board)).gives_check(board, sure(mv))
    }
    #[inline(always)]
    pub(crate) fn retain(&mut self, pk: &mut Picker, k0: Move, k1: Move, counter: Move) {
        let board = &*self.board;
        let ci = pk.check.get_or_insert_with(|| CheckInfo::new(board));
        unsafe { pk.m.assume_init_mut() }.retain_quiets(|mv| { let m = mv.raw(); m == k0 || m == k1 || m == counter || ci.gives_check(board, mv) });
    }
    #[inline(always)]
    pub(crate) fn see_ge(&self, mv: Move, least: i32) -> bool { see_ge(self.board, sure(mv), least) }
    #[inline(always)]
    pub(crate) fn make(&mut self, pk: &mut Picker, mv: Move) -> bool {
        if cfg!(target_vendor = "apple") || crate::emit::vector_lists() {
            let stage = match pk.stage { PRIORITY => Stage::PriorityQuiet, QUIET => Stage::Quiet, _ => Stage::Tt };
            if let Some(next) = pk.get_mut().peek(stage) { prefetch_child(self.key, self.board, next, self.engine); }
        }
        let mv = sure(mv);
        let undo = self.board.make_move(mv);
        let child = prefetched_child_key(pk.early, self.key, self.board, mv, undo, self.engine);
        if let Some(st) = self.board.nnue.as_deref() { st.prefetch_pending(); }
        // Part by part, as `make_move` has just written it: one wide load of it would wait for all those stores (a stall at every node).
        let part = |k: usize| unsafe { (&raw const undo).cast::<u8>().add(k) };
        let at = self.undo[self.ply].as_mut_ptr();
        unsafe {
            use std::mem::offset_of;
            macro_rules! copy { ($($f:ident: $t:ty),*) => { $( (&raw mut (*at).0).cast::<u8>().add(offset_of!(Undo, $f)).cast::<$t>().write(part(offset_of!(Undo, $f)).cast::<$t>().read_volatile()); )* } }
            copy!(captured: Option<Piece>, captured_sq: u8, castling: u8, en_passant: u8, halfmove_clock: u32, fullmove_number: u32, moved_piece: Piece);
            (*at).1 = mv;
            (*at).2 = self.key;
        }
        self.down(child);
        self.board.is_in_check(self.board.side_to_move)
    }
    pub(crate) fn make_root(&mut self, mv: Move) -> bool {
        let mv = sure(mv);
        let undo = self.board.make_move(mv);
        let child = child_hash(self.key, self.board, mv, undo, &self.engine.zobrist);
        self.undo[self.ply].write((undo, mv, self.key));
        self.down(child);
        self.board.is_in_check(self.board.side_to_move)
    }
    #[inline(always)]
    fn down(&mut self, key: u64) { self.rep.push(key); self.key = key; self.ply += 1; }
    #[inline(always)]
    pub(crate) fn unmake(&mut self) {
        self.rep.pop();
        self.ply -= 1;
        // SAFETY: written by `make` at this ply.
        let u = unsafe { self.undo[self.ply].assume_init_ref() };  // field by field: a wide load of what was just written in parts would stall
        self.key = u.2;
        self.board.undo_move(u.1, u.0);
    }
    #[inline(always)]
    pub(crate) fn make_null(&mut self) -> i32 {
        let b = &mut *self.board;
        let child = null_move_hash(self.key, b.en_passant, &self.engine.zobrist);
        self.engine.tt.prefetch(child);
        self.engine.eval_cache.prefetch(child);
        self.nulls[self.ply].write((self.key, b.en_passant, b.halfmove_clock, b.fullmove_number));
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
    pub(crate) fn unmake_null(&mut self, was: i32) {
        self.rep.pop();
        self.ply -= 1;
        self.of.null_idx = was as usize;
        let b = &mut *self.board;
        (self.key, b.en_passant, b.halfmove_clock, b.fullmove_number) = unsafe { self.nulls[self.ply].assume_init() }; // SAFETY: written by `make_null` at this ply
        b.side_to_move = b.side_to_move.opposite();
    }
    #[inline(always)]
    pub(crate) fn killer(&self, k: i32) -> Move { raw(self.of.killers[self.ply][k as usize]) }
    #[inline(always)]
    pub(crate) fn set_killer(&mut self, mv: Move) {
        let k = &mut self.of.killers[self.ply];
        if raw(k[0]) != mv { k[1] = k[0]; k[0] = mv_of(mv); }
    }
    #[inline(always)]
    pub(crate) fn counter(&self, prev: Move) -> Move { raw(counter_move_for(self.engine, self.board.side_to_move, mv_of(prev))) }
    #[inline(always)]
    pub(crate) fn set_counter(&mut self, prev: Move, mv: Move) {
        if let Some(p) = mv_of(prev) { self.engine.counter_moves[color_index(self.board.side_to_move)][p.from() as usize][p.to() as usize] = mv_of(mv); }
    }
    #[inline(always)]
    pub(crate) fn is_capture(&self, mv: Move) -> bool { is_capture_move(self.board, sure(mv)) }
    #[inline(always)]
    pub(crate) fn rook_takes_minor(&self, mv: Move) -> bool {
        let at = |s: u8| self.board.squares[s as usize].map(|p| p.kind);
        at(sure(mv).from()) == Some(PieceType::Rook) && matches!(at(sure(mv).to()), Some(PieceType::Knight | PieceType::Bishop))
    }
    /// Neither square of the move is attacked by the opponent, as far as the node knows: nothing can take the piece, and a line
    /// the move opens would have attacked `from`.
    #[inline(always)]
    pub(crate) fn safe(&self, pk: &Picker, _thr: Board, mv: Move) -> bool {
        let attacked = pk.get().maps.all;
        attacked != 0 && attacked & (1 << sure(mv).from() | 1 << sure(mv).to()) == 0
    }
    /// All quiet histories of a move together (each within +-HIST_UNIT), for the options that couple prunes and reductions to them.
    #[inline(always)]
    pub(crate) fn quiet_history(&self, pk: &Picker, mv: Move, prev: Move, thr: Board) -> i32 {
        history_score(&self.engine.history, self.board.side_to_move, thr, sure(mv))
            + continuation_history_score(self.engine, self.board, mv_of(prev), sure(mv))
            + pawn_history_score(self.engine, self.board, pk.get().pawn_slot, sure(mv)) * pawn_hist_coupled_pct() / 100
    }
    #[inline(always)]
    pub(crate) fn capture_history(&self, mv: Move) -> i32 { capture_history_score(self.engine, self.board.side_to_move, self.board, sure(mv)) }
    #[inline(always)]
    pub(crate) fn quiet_is_good(&self, mv: Move, prev: Move, thr: Board) -> bool {
        history_score(&self.engine.history, self.board.side_to_move, thr, sure(mv)) > 0
            || continuation_history_score(self.engine, self.board, mv_of(prev), sure(mv)) > 0
    }
    #[inline(always)]
    pub(crate) fn lmr(&self, depth: i32, idx: i32) -> i32 { self.engine.lmr_table[(depth & 63) as usize][(idx & 63) as usize] }
    // The tried moves of a node: quiets from the front, captures from the back, in the room of the picker's list.
    #[inline(always)]
    pub(crate) fn set_tried(&mut self, pk: &mut Picker, i: i32, mv: Move) {
        let v = &mut pk.get_mut().bufs.quiets_tried;
        debug_assert!((i as usize) < v.capacity());
        unsafe { v.as_mut_ptr().add(i as usize & (PICK_CAP - 1)).write(sure(mv)) }
    }
    #[inline(always)]
    pub(crate) fn tried(&self, pk: &Picker, i: i32) -> Move { unsafe { pk.get().bufs.quiets_tried.as_ptr().add(i as usize & (PICK_CAP - 1)).read().raw() } }
    #[inline(always)]
    pub(crate) fn add_capture(&mut self, mv: Move, d: i32) { apply_capture_history_delta(self.engine, self.board.side_to_move, self.board, sure(mv), d) }
    #[inline(always)]
    pub(crate) fn add_quiet(&mut self, pk: &Picker, mv: Move, prev: Move, thr: Board, d: i32, continuation: i32) {
        apply_history_delta(self.engine, self.board.side_to_move, thr, sure(mv), d);
        apply_continuation_history_delta(self.engine, self.board, mv_of(prev), sure(mv), continuation);
        apply_pawn_history_delta(self.engine, self.board, pk.get().pawn_slot, sure(mv), d);
    }
    #[inline(always)]
    pub(crate) fn store(&mut self, depth: i32, score: i32, has_eval: bool, v: Eval, bound: i32, mv: Move, pv: bool) {
        self.engine.tt.store(self.key, depth, score_to_tt(score, self.ply), has_eval.then_some(v), bound_of(bound), mv_of(mv), pv);
    }

    // ---- The root ----
    fn at_root(&mut self) -> &mut Root<'r> { self.root.as_mut().expect("a search from the root") }
    pub(crate) fn no_move(&mut self, _check: bool) {}
    #[inline(always)]
    pub(crate) fn told_to_stop(&mut self) -> bool { self.of.should_stop() }
    /// A root of selected moves leaves no table entry; its own last best move goes first.
    pub(crate) fn root_move_first(&mut self, tt_move: Move) -> Move { if self.of.restricted_root && self.of.root_best.is_some() { raw(self.of.root_best) } else { tt_move } }
    pub(crate) fn order_root(&mut self, tt_move: Move, _n: i32) {
        #[cfg(test)]
        ROOT_SEARCHES.with(|n| n.set(n.get() + 1));
        if self.of.root_nodes.is_empty() { self.of.root_nodes = vec![0; 64 * 64]; }
        order_moves(self.board, self.engine, self.root.as_mut().unwrap().moves, mv_of(tt_move));
    }
    pub(crate) fn root_move(&mut self, i: i32) -> Move { self.at_root().moves[i as usize].raw() }
    pub(crate) fn root_mark(&mut self) { let nodes = self.of.nodes; self.at_root().mark = nodes; }
    pub(crate) fn root_count(&mut self, mv: Move, _n: i32) { let from = self.at_root().mark; self.of.root_nodes[root_node_index(sure(mv))] += self.of.nodes - from; }
    pub(crate) fn set_window_move(&mut self, mv: Move) { self.at_root().window_move = mv; }
    pub(crate) fn window_move(&mut self) -> Move { self.at_root().window_move }
    /// `best`: none after a fail low, whose best move is only the highest of upper bounds; the entry then keeps the last one.
    pub(crate) fn store_root(&mut self, depth: i32, score: i32, bound: i32, best: Move) {
        if !self.of.restricted_root { self.store(depth, score, false, 0, bound, best, true); }
        else if best != 0 { self.of.root_best = mv_of(best); }
    }
    pub(crate) fn last_score(&mut self) -> i32 { self.at_root().score }
    pub(crate) fn next_depth(&mut self, _n: i32) -> i32 {
        let stop = self.of.should_stop();
        self.at_root().next(stop)
    }
    pub(crate) fn depth_done(&mut self, score: i32, mv: Move, _n: i32) {
        let root = self.root.as_mut().unwrap();
        root.done(score, mv_of(mv), self.of, self.engine);
    }

    // ---- The recorder of the search tests (search_rules.rs) ----
    #[cfg(not(test))]
    #[inline(always)]
    pub(crate) fn recorded(&mut self, _ex: Move, _xs: i32) -> bool { false }
    #[cfg(not(test))]
    pub(crate) fn record_quiescence(&mut self, _: Ply, _: Score, _: Score, _: Move, _: bool, _: bool) -> Score { unreachable!() }
    #[cfg(not(test))]
    pub(crate) fn record_negamax(&mut self, _: Ply, _: Depth, _: Score, _: Score, _: Move, _: bool, _: bool, _: bool, _: Move, _: Count) -> Score { unreachable!() }
    /// `xs`: below 0 in quiescence.
    #[cfg(test)]
    pub(crate) fn recorded(&mut self, _ex: Move, xs: i32) -> bool {
        if xs >= 0 { self.of.se_ext[self.ply] = xs as u8; }
        super::rules::recording()
    }
    #[cfg(test)]
    pub(crate) fn record_quiescence(&mut self, _: Ply, alpha: Score, beta: Score, prev: Move, check: bool, handed: bool) -> Score {
        let handoff = handed.then_some(AfterNegamax { in_check: check });
        super::rules::quiescence(self.board, alpha, beta, self.of, self.engine, self.rep, self.key, self.ply, handoff, mv_of(prev))
    }
    #[cfg(test)]
    pub(crate) fn record_negamax(&mut self, _: Ply, depth: Depth, alpha: Score, beta: Score, prev: Move, allow_null: bool, check: bool, cut: bool, ex: Move, _: Count) -> Score {
        let was = std::mem::replace(&mut self.of.excluded[self.ply], mv_of(ex));
        let v = super::rules::negamax(self.board, depth, alpha, beta, self.ply, self.of, self.engine, self.rep, self.key, mv_of(prev), allow_null, Some(check), cut);
        self.of.excluded[self.ply] = was;
        v
    }
}

/// What the root keeps from depth to depth.
pub(super) struct Root<'a> {
    pub(super) moves: &'a mut Vec<Mv>,
    /// Score and best move of the last completed depth.
    pub(super) score: i32,
    pub(super) best: Option<Mv>,
    pub(super) completed: i32,
    pub(super) max_depth: i32,
    /// Completed depths for which the best move has held.
    stable: usize,
    window_move: Move,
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
    pub(super) fn new(moves: &'a mut Vec<Mv>, max_depth: i32, pace: Pace) -> Self {
        let best = moves.first().copied();
        Self { moves, score: -INF, best, completed: 0, max_depth: max_depth.max(1), stable: 0, window_move: 0, mark: 0, pace }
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
    fn done(&mut self, score: i32, mv: Option<Mv>, search: &mut super::Search, engine: &EngineState) {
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
fn upcoming(board: &crate::Board, rep: &[u64], key: u64, null_idx: usize, ex: Option<Mv>) -> bool {
    let back = rep.len() - 1 - null_idx;
    crate::cycle::upcoming_repetition(board, rep, key, back)
        && ex.is_none_or(|mv| crate::cycle::upcoming_repetition_except(board, rep, key, back, mv))
}
/// Out of line: four places in the rules ask for it.
#[inline(never)]
fn fill(at: &mut MaybeUninit<MovePicker>, board: &crate::Board, engine: &EngineState, tt_move: Option<Mv>, pawn_slot: Option<usize>, maps: Option<ThreatMaps>, buf: &mut Vec<Mv>) {
    at.write(MovePicker::new(board, engine, tt_move, None, None, &[None, None], pawn_slot, maps, buf));
}
#[inline(always)]
fn bound_of(b: i32) -> Bound { match b { LOWER => Bound::Lower, UPPER => Bound::Upper, _ => Bound::Exact } }


fn new_search<'a, 'r>(
    board: &'a mut crate::Board, search: &'a mut super::Search, engine: &'a mut EngineState, rep: &'a mut Vec<u64>, key: u64, ply: usize,
    root: Option<&'a mut Root<'r>>,
) -> Search<'a, 'r> {
    Search {
        board, of: search, engine, rep, key, ply, undo: [const { MaybeUninit::uninit() }; UNDOS],
        nulls: [const { MaybeUninit::uninit() }; super::MAX_PLY], root,
    }
}

/// Iterative deepening from `board` by the shared rules.
#[inline(never)]
pub(super) fn deepen(
    board: &mut crate::Board, search: &mut super::Search, engine: &mut EngineState, rep: &mut Vec<u64>, key: u64, root: &mut Root,
) {
    let check = board.is_in_check(board.side_to_move);
    let n = root.moves.len() as i32;
    super::shared::root(&mut new_search(board, search, engine, rep, key, 0, Some(root)), 0, n, check);
}

/// Quiescence of a position that stands for itself (no path, no draw by the last moves).
pub(super) fn settled(board: &mut crate::Board, search: &mut super::Search, engine: &mut EngineState, rep: &mut Vec<u64>, key: u64) -> i32 {
    let check = board.is_in_check(board.side_to_move);
    super::shared::quiescence(&mut new_search(board, search, engine, rep, key, 0, None), 0, -INF, INF, 0, check, true)
}

// ---- The search's parts one at a time, as the tests call them ----
#[cfg(test)]
pub(super) mod parts {
    use super::*;
    /// Quiescence entered from negamax at the same position.
    pub(in crate::search) struct AfterNegamax { pub(in crate::search) in_check: bool }
    pub(in crate::search) fn stalemated(board: &mut crate::Board, moves: &mut Vec<Mv>) -> bool {
        let own = &board.bb.pieces[color_index(board.side_to_move)];
        own[1] | own[2] | own[3] | own[4] == 0 && no_king_or_pawn_move(board, moves)
    }
    pub(in crate::search) fn upcoming_repetition(board: &crate::Board, rep: &[u64], key: u64, search: &super::super::Search, ply: usize) -> bool {
        super::upcoming(board, rep, key, search.null_idx, search.excluded.get(ply).copied().flatten())
    }
    pub(in crate::search) fn tt_refine_eval(e: Option<crate::tt::TTEntry>, v: i32, ply: usize, clock: u32) -> i32 {
        crate::search::shared::refined(e.map_or(0, |e| e.word()), v, ply as i32, clock as i32)
    }
    pub(in crate::search) fn is_tactical_move(board: &crate::Board, mv: Mv) -> bool { is_queening(mv.raw()) || is_capture_move(board, mv) }
    pub(in crate::search) fn insufficient_material_score(board: &mut crate::Board, ply: usize) -> i32 {
        if (board.bb.pieces[0][1] | board.bb.pieces[1][1]).count_ones() == 2 { two_knights_score(board, ply) } else { 0 }
    }
    pub(in crate::search) fn tb_score(wdl: i32, ply: usize) -> (i32, Bound) {
        (crate::search::shared::tables_score(wdl, ply as i32), bound_of(crate::search::shared::tables_bound(wdl)))
    }
    /// What late move reductions look at for one quiet move, by name.
    pub(in crate::search) struct LateQuiet {
        pub(in crate::search) extra: bool,
        pub(in crate::search) gives_check: bool,
        pub(in crate::search) history: i32,
        pub(in crate::search) cut_node: bool,
        pub(in crate::search) pv_node: bool,
        pub(in crate::search) was_pv: bool,
        pub(in crate::search) improving: bool,
        pub(in crate::search) near_alpha: bool,
    }
    impl LateQuiet {
        pub(in crate::search) fn reduction(&self, base: i32, depth: i32, p: &SearchParams) -> i32 {
            crate::search::shared::late_reduction(p, base, depth, self.extra, self.gives_check, self.history, self.cut_node, self.pv_node, self.was_pv, self.improving, self.near_alpha)
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn negamax(
        board: &mut crate::Board, depth: i32, alpha: i32, beta: i32, ply: usize, search: &mut super::super::Search, engine: &mut EngineState, rep: &mut Vec<u64>,
        key: u64, prev: Option<Mv>, allow_null: bool, known_check: Option<bool>, cut: bool,
    ) -> i32 {
        let check = known_check.unwrap_or_else(|| board.is_in_check(board.side_to_move));
        let (ex, xs) = (raw(search.excluded[ply]), search.se_ext[ply] as i32);
        crate::search::shared::negamax(&mut new_search(board, search, engine, rep, key, ply, None), ply as i32, depth, alpha, beta, raw(prev), allow_null, check, cut, ex, xs)
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn quiescence(
        board: &mut crate::Board, alpha: i32, beta: i32, search: &mut super::super::Search, engine: &mut EngineState, rep: &mut Vec<u64>, key: u64, ply: usize,
        handoff: Option<AfterNegamax>, prev: Option<Mv>,
    ) -> i32 {
        let check = handoff.as_ref().map_or_else(|| board.is_in_check(board.side_to_move), |h| h.in_check);
        crate::search::shared::quiescence(&mut new_search(board, search, engine, rep, key, ply, None), ply as i32, alpha, beta, raw(prev), check, handoff.is_some())
    }
    fn at_root(
        board: &mut crate::Board, key: u64, search: &mut super::super::Search, engine: &mut EngineState, moves: &mut Vec<Mv>, rep: &mut Vec<u64>,
        run: impl FnOnce(&mut Search, i32, bool) -> i32,
    ) -> (i32, Option<Mv>, bool) {
        let check = board.is_in_check(board.side_to_move);
        let n = moves.len() as i32;
        let mut root = Root::new(moves, 1, Pace::Main { start: Instant::now(), soft_ms: None, reported_nodes: 0, over: false });
        let mut s = new_search(board, search, engine, rep, key, 0, Some(&mut root));
        let score = run(&mut s, n, check);
        let best = s.window_move();
        (score, mv_of(best), !s.of.stop)
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn search_root(
        board: &mut crate::Board, depth: i32, alpha: i32, beta: i32, key: u64, search: &mut super::super::Search, engine: &mut EngineState, moves: &mut Vec<Mv>,
        rep: &mut Vec<u64>,
    ) -> (i32, Option<Mv>, bool) {
        at_root(board, key, search, engine, moves, rep, |s, n, check| crate::search::shared::search_window(s, 0, n, check, depth, alpha, beta))
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::search) fn aspiration_search(
        board: &mut crate::Board, depth: i32, last: i32, key: u64, search: &mut super::super::Search, engine: &mut EngineState, moves: &mut Vec<Mv>, rep: &mut Vec<u64>,
    ) -> (i32, Option<Mv>, bool) {
        at_root(board, key, search, engine, moves, rep, |s, n, check| crate::search::shared::aspiration(s, 0, n, check, depth, last))
    }
}
