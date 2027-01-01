//! Keep one quiet that the move count or futility would prune, if it still
//! stands above alpha after the opponent's captures (docs/keep-survivor.md).
//!
//! The question costs a net evaluation, so a gate picks the few moves to ask
//! about: static value, what this piece on this square lately gained, and what
//! the move does (leaves the attack of a lesser piece, makes a new attack).
use super::*;
use crate::bitboard::kind_index;
use crate::movegen::piece_attacks;

/// Deeper pruned quiets almost never survive.
pub(super) const MAX_DEPTH: i32 = 3;
/// The forecast value must clear alpha by this.
const GATE: i32 = 10;
const ESCAPES: i32 = 72;
const ATTACKS: i32 = 56;
const GAIN_MAX: i32 = 300;
/// No forecast adds more than this to the static value.
const MOST: i32 = GAIN_MAX / 2 + ESCAPES + ATTACKS;

/// What a move must add for the gate to open; None where none can.
#[inline(always)]
pub(super) fn needed(static_eval: Option<i32>, alpha: i32) -> Option<i32> {
    let need = alpha + GATE - static_eval?;
    (need < MOST).then_some(need)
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

/// Is the move worth the question?
#[inline(always)]
pub(super) fn gate(board: &Board, gains: &[i16; 768], maps: &ThreatMaps, mv: Move, need: i32) -> bool {
    let Some(p) = board.squares[mv.from() as usize] else { return false };
    let gain = (gains[slot(p, mv.to())] as i32).clamp(-150, GAIN_MAX) / 2;
    let sum = gain + ESCAPES * (maps.by_lesser(p.kind) >> mv.from() & 1) as i32;
    sum + ATTACKS > need && (sum > need || attacks_anew(board, maps, mv, p)) && see_ge(board, mv, 0)
}

/// The piece attacks from its new square, and did not before, a dearer piece
/// or one that nothing guards.
#[inline(never)]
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
        // The value the opponent would stand pat on, as quiescence has it.
        let tt = engine.tt.probe(child_key);
        let raw = tt.and_then(|e| e.static_eval()).unwrap_or_else(|| engine.eval_cache.eval(board, child_key));
        let v = engine.corr.apply(&CorrIdx::new(board, Some(mv)), scale_static_eval(board, raw, &engine.search_params));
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
        let gains = [0i16; 768];
        let mv = |s: &str| crate::movegen::parse_uci_move(&mut b.clone(), s).unwrap();
        assert!(gate(&b, &gains, &maps, mv("c4e5"), ATTACKS - 1)); // attacks the rook
        assert!(!gate(&b, &gains, &maps, mv("c4e5"), ATTACKS));
        assert!(!gate(&b, &gains, &maps, mv("c4a3"), 0)); // attacks nothing
        assert!(!gate(&b, &gains, &maps, mv("c4d6"), -200)); // the rook takes it
    }
}
