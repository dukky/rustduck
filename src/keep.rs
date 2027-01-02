//! Keep one quiet that the move count or futility would prune, if it still
//! stands above alpha after the opponent's captures (docs/keep-survivor.md).
//!
//! The question costs a net evaluation, so a gate picks the few moves to ask
//! about: static value, what this piece on this square lately gained, and what
//! the move does (leaves the attack of a lesser piece, makes a new attack).
use super::*;
use crate::bitboard::kind_index;
use crate::movegen::piece_attacks;

/// Deeper pruned quiets almost never survive; at depth 1 the question costs
/// most and brings least.
pub(super) const DEPTHS: std::ops::RangeInclusive<i32> = 2..=3;
/// The forecast value may miss alpha by this.
const GATE: i32 = -20;
/// So much further off, the move's own hash entry may still speak for it.
const LOOK: i32 = 40;
const ESCAPES: i32 = 72;
const ATTACKS: i32 = 56;
const GAIN_MAX: i32 = 300;
/// No forecast adds more than this to the static value.
const MOST: i32 = GAIN_MAX / 2 + ESCAPES + ATTACKS;

/// What a move must add for the gate to open; None where no move can add enough for a look.
#[inline(always)]
pub(super) fn needed(static_eval: Option<i32>, alpha: i32) -> Option<i32> {
    let need = alpha + GATE - static_eval?;
    (need - LOOK < MOST).then_some(need)
}

#[inline(always)]
fn slot(p: Piece, to: u8) -> usize {
    (color_index(p.color) * 6 + kind_index(p.kind)) * 64 + to as usize
}

#[inline(always)]
fn learn(engine: &mut EngineState, slot: usize, gain: i32) {
    let g = &mut engine.gains[slot];
    let (x, old) = (gain.clamp(-2000, 2000), *g as i32);
    *g = if x > old { x } else { old - ((old - x) / 8).max(1).min(old - x) } as i16;
}

/// A node was reached by `mv` and is worth `value` to its side to move;
/// `before` is its parent's static value. Captures teach nothing (but a
/// pawn's does: the clock cannot tell it from a push).
#[inline(always)]
pub(super) fn arrived(board: &Board, engine: &mut EngineState, mv: Option<Move>, before: i32, value: i32) {
    if before == NO_EVAL {
        return;
    }
    if let Some((mv, p)) = mv.and_then(|m| board.squares[m.to() as usize].map(|p| (m, p))) {
        if board.halfmove_clock != 0 || p.kind == PieceType::Pawn {
            learn(engine, slot(p, mv.to()), -value - before);
        }
    }
}

/// The quiets near the gate, in the order they were shown to it.
pub(super) struct Near {
    n: usize,
    next: usize,
    moves: [std::mem::MaybeUninit<(Move, i32)>; CAP],
}
/// More than this many near the gate at one node has not been seen; those
/// beyond wait for their hash entry one by one.
const CAP: usize = 48;

/// By how much the forecast clears alpha, where it comes near enough for the
/// move's hash entry to matter.
#[inline(always)]
fn over(board: &Board, engine: &EngineState, maps: &ThreatMaps, mv: Move, need: i32) -> Option<i32> {
    let p = board.squares[mv.from() as usize]?;
    let gain = (engine.gains[slot(p, mv.to())] as i32).clamp(-150, GAIN_MAX) / 2;
    let sum = gain + ESCAPES * (maps.by_lesser(p.kind) >> mv.from() & 1) as i32 - need;
    if sum + ATTACKS <= -LOOK {
        return None;
    }
    let sum = if sum <= 0 && attacks_anew(board, maps, mv, p) { sum + ATTACKS } else { sum };
    (sum > -LOOK).then_some(sum)
}

/// The rest of the gate: what the hash table knows of the move, and its exchange.
#[inline(always)]
fn passes(board: &Board, engine: &EngineState, key: u64, mv: Move, over: i32, alpha: i32) -> bool {
    if let Some(e) = engine.tt.probe(approx_child_hash(key, board, mv, &engine.zobrist)) {
        match e.bound {
            Bound::Upper if -e.score > alpha => return true,
            Bound::Lower if -e.score <= alpha => return false,
            _ => {}
        }
    }
    over > 0 && see_ge(board, mv, 0)
}

/// Is the move worth the question? `key` is the node's.
#[inline(never)]
pub(super) fn gate(board: &Board, engine: &EngineState, maps: &ThreatMaps, key: u64, mv: Move, need: i32, alpha: i32) -> bool {
    over(board, engine, maps, mv, need).is_some_and(|o| passes(board, engine, key, mv, o, alpha))
}

impl Near {
    /// First pass over the quiets about to be dropped: finds those near the
    /// gate and requests their hash entries together, so that the second pass
    /// (`keeps`) need not wait for each.
    #[inline(always)]
    pub(super) fn new(board: &Board, engine: &EngineState, maps: &ThreatMaps, key: u64, need: i32, moves: impl Iterator<Item = Move>) -> Self {
        let mut s = Near { n: 0, next: 0, moves: [const { std::mem::MaybeUninit::uninit() }; CAP] };
        for mv in moves {
            if let Some(o) = over(board, engine, maps, mv, need) {
                let child = approx_child_hash(key, board, mv, &engine.zobrist);
                engine.tt.prefetch(child);
                if o > 0 {
                    engine.eval_cache.prefetch(child);
                }
                if s.n < CAP {
                    s.moves[s.n].write((mv, o));
                    s.n += 1;
                }
            }
        }
        s
    }

    /// `gate` for the moves of the first pass, shown in the same order.
    #[inline(always)]
    pub(super) fn keeps(&mut self, board: &Board, engine: &EngineState, maps: &ThreatMaps, key: u64, mv: Move, need: i32, alpha: i32) -> bool {
        if self.next < self.n {
            // SAFETY: the first `n` were written.
            let (m, o) = unsafe { self.moves[self.next].assume_init() };
            if m != mv {
                return false;
            }
            self.next += 1;
            return passes(board, engine, key, mv, o, alpha);
        }
        self.n == CAP && gate(board, engine, maps, key, mv, need, alpha)
    }
}

/// The piece attacks from its new square, and did not before, a dearer piece
/// or one that nothing guards.
#[inline(always)]
fn attacks_anew(board: &Board, maps: &ThreatMaps, mv: Move, p: Piece) -> bool {
    let occ = board.bb.occ_all();
    let after = occ & !(1u64 << mv.from()) | 1u64 << mv.to();
    let new = piece_attacks(mv.to(), p, after) & !piece_attacks(mv.from(), p, occ);
    let o = &board.bb.pieces[color_index(p.color.opposite())];
    let dearer = match p.kind {
        PieceType::Pawn => o[1] | o[2] | o[3] | o[4],
        PieceType::Knight | PieceType::Bishop => o[3] | o[4],
        PieceType::Rook => o[4],
        PieceType::Queen | PieceType::King => 0,
    };
    new & (dearer | (o[0] | o[1] | o[2] | o[3] | o[4]) & !maps.all) != 0
}

/// For a move about to be pruned that the gate let through: make it, and see
/// whether it stands above alpha after the opponent's captures. Checks stay
/// with the rules that prune them.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn survives(
    board: &mut Board, search: &mut Search, engine: &mut EngineState, rep_stack: &mut Vec<u64>,
    key: u64, mv: Move, alpha: i32, ply: usize, static_eval: i32,
) -> bool {
    let Some(p) = board.squares[mv.from() as usize] else { return false };
    let undo = board.make_move(mv);
    let child_key = child_hash(key, board, mv, undo, &engine.zobrist);
    rep_stack.push(child_key);
    let mut yes = false;
    if !board.is_in_check(board.side_to_move) {
        // As for a move that is searched: load early what its value will read.
        let ci = CorrIdx::new(board, Some(mv));
        engine.corr.prefetch(&ci);
        if let (false, Some(st)) = (crate::nnue::ROWS_LATE, board.nnue.as_deref()) {
            st.prefetch_pending();
        }
        // The value the opponent would stand pat on, as quiescence has it.
        let tt = engine.tt.probe(child_key);
        let raw = tt.and_then(|e| e.static_eval()).unwrap_or_else(|| engine.eval_cache.eval(board, child_key));
        let v = engine.corr.apply(&ci, scale_static_eval(board, raw, &engine.search_params));
        let value = -tt_refine_eval(tt, v, ply + 1, board.halfmove_clock);
        learn(engine, slot(p, mv.to()), value - static_eval);
        yes = value > alpha
            && -quiescence(board, -alpha - 1, -alpha, search, engine, rep_stack, child_key, ply + 1, None, Some(mv)) > alpha
            && !search.stop;
    }
    rep_stack.pop();
    board.undo_move(mv, undo);
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_rise_at_once_and_fall_slowly() {
        let mut e = EngineState::new();
        learn(&mut e, 5, 80);
        assert_eq!(e.gains[5], 80);
        learn(&mut e, 5, 0);
        assert_eq!(e.gains[5], 70);
        learn(&mut e, 5, 69);
        assert_eq!(e.gains[5], 69);
        learn(&mut e, 5, 100_000);
        assert_eq!(e.gains[5], 2000);
    }

    #[test]
    fn the_gate_wants_enough_and_no_losing_exchange() {
        let mut b = Board::new();
        b.set_fen("4k3/3r4/8/8/2N5/8/8/4K3 w - - 0 1");
        let maps = threat_maps(&b, Color::Black);
        let mut e = EngineState::new();
        let key = board_hash(&b, &e.zobrist);
        let mv = |s: &str| crate::movegen::parse_uci_move(&mut b.clone(), s).unwrap();
        let ask = |e: &EngineState, s: &str, need: i32| gate(&b, e, &maps, key, mv(s), need, 0);
        assert!(ask(&e, "c4e5", ATTACKS - 1)); // attacks the rook
        assert!(!ask(&e, "c4e5", ATTACKS));
        assert!(!ask(&e, "c4a3", 0)); // attacks nothing
        assert!(!ask(&e, "c4d6", -200)); // the rook takes it
        // What the hash table knows of the position after the move decides near the gate.
        let child = approx_child_hash(key, &b, mv("c4a3"), &e.zobrist);
        e.tt.store(child, 0, -30, None, Bound::Upper, None, false);
        assert!(ask(&e, "c4a3", LOOK - 1));
        assert!(!ask(&e, "c4a3", LOOK));
        e.tt.store(child, 1, 30, None, Bound::Lower, None, false);
        assert!(!ask(&e, "c4a3", -50));
    }
}
