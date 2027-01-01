//! Research switches (quiet-survivors-0101), all off by default: a late quiet move that still stands above alpha after the
//! opponent's captures (quiescence of its child, null window) is reduced a ply less, or kept where it would be pruned.
use super::*;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering::Relaxed};

macro_rules! opts {
    ($($id:ident $uci:literal $def:literal $min:literal $max:literal;)*) => {
        $(pub(crate) static $id: AtomicI32 = AtomicI32::new($def);)*
        pub(crate) fn set(name: &str, v: i32) -> bool {
            $(if name == $uci.to_ascii_lowercase() { $id.store(v.clamp($min, $max), Relaxed); return true; })*
            false
        }
        pub(crate) fn options() -> String {
            [$(format!("option name {} type spin default {} min {} max {}\n", $uci, $def, $min, $max)),*].concat()
        }
    };
}
opts! {
    BACK "SurvBack1024" 0 0 3072;     // R: taken off the reduction of the first survivor of a node, 1/1024 ply
    KEEP "SurvKeep" 0 0 8;            // K: quiets a node keeps although the move count or futility would prune them
    REFUTED "SurvRefuted1024" 0 0 3072; // W: added to the reduction of a quiet whose value clears alpha only until the captures
    BACK_DEPTH "SurvBackDepth" 5 1 64;  // R and W from this depth on
    KEEP_DEPTH "SurvKeepDepth" 1 1 64;  // K from this depth on
    FREE "SurvFree" 0 0 1;            // the probes' nodes are not counted (ceiling test)
    SIGN "SurvSign" 0 0 3;            // 0 captures, 1 value of the child alone (control), 2 captures asked but ignored (control), 3 chance (control)
    MARGIN "SurvMargin" 0 -500 2000;  // sign 1: the value must clear alpha by this; sign 3: so many in 1024 moves
    STAT "SurvStat" 0 0 1;
    GATE "SurvGate" 10000 -500 10000; // K asks only where static value + lately gained by the piece on that square + this clears alpha
}
/// asked after the value, captures asked, survivors: for R, K, W.
static N: [[AtomicU64; 3]; 3] = [const { [const { AtomicU64::new(0) }; 3] }; 3];

#[inline(always)]
pub(crate) fn get(o: &AtomicI32) -> i32 {
    o.load(Relaxed)
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Word {
    /// The child's own value already rules the move out.
    Low,
    Refuted,
    Survives,
}

/// What the child's side to move would stand pat on, seen from the mover: quiescence after the move cannot give the mover more.
fn ceiling(board: &Board, engine: &mut EngineState, child_key: u64, mv: Move, ply: usize) -> i32 {
    let ci = CorrIdx::new(board, Some(mv));
    let tt = engine.tt.probe(child_key);
    let raw = tt.and_then(|e| e.static_eval()).unwrap_or_else(|| engine.eval_cache.eval(board, child_key));
    let v = engine.corr.apply(&ci, scale_static_eval(board, raw, &engine.search_params));
    -tt_refine_eval(tt, v, ply + 1, board.halfmove_clock)
}

/// The move has been made and does not give check.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn ask(board: &mut Board, search: &mut Search, engine: &mut EngineState, rep_stack: &mut Vec<u64>, child_key: u64, mv: Move, alpha: i32, ply: usize, place: usize) -> Word {
    if get(&SIGN) == 3 {
        let h = (child_key ^ alpha as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 54;
        return if (h as i32) < get(&MARGIN) { Word::Survives } else { Word::Low };
    }
    let top = ceiling(board, engine, child_key, mv, ply);
    N[place][0].fetch_add(1, Relaxed);
    if get(&SIGN) == 1 {
        return if top > alpha + get(&MARGIN) { Word::Survives } else { Word::Low };
    }
    if top <= alpha {
        return Word::Low;
    }
    N[place][1].fetch_add(1, Relaxed);
    let nodes = search.nodes;
    let v = -quiescence(board, -alpha - 1, -alpha, search, engine, rep_stack, child_key, ply + 1, None, Some(mv));
    if get(&FREE) != 0 && !search.stop {
        search.nodes = nodes;
    }
    if v > alpha && !search.stop { Word::Survives } else { Word::Refuted }
}

/// The slot of a piece and the square it goes to, before the move.
#[inline(always)]
pub(crate) fn slot(board: &Board, mv: Move) -> usize {
    board.squares[mv.from() as usize].map_or(0, |p| (color_index(p.color) * 6 + crate::bitboard::kind_index(p.kind)) * 64 + mv.to() as usize)
}
/// Learns from a child's value: up at once, down slowly.
#[inline(always)]
pub(crate) fn learn(engine: &mut EngineState, slot: usize, gain: i32) {
    let g = &mut engine.gains[slot];
    let (x, old) = (gain.clamp(-2000, 2000), *g as i32);
    *g = if x > old { x } else { old - ((old - x) / 8).max(1).min(old - x) } as i16;
}
/// The node just valued was reached by `mv` from a parent of value `before` (its mover's view).
#[inline(always)]
pub(crate) fn arrived(board: &Board, engine: &mut EngineState, mv: Option<Move>, before: i32, value: i32) {
    if get(&KEEP) != 0 && before != NO_EVAL && (board.halfmove_clock != 0 || mv.is_some_and(|m| board.squares[m.to() as usize].is_some_and(|p| p.kind == PieceType::Pawn))) {
        if let Some((mv, p)) = mv.and_then(|m| board.squares[m.to() as usize].map(|p| (m, p))) {
            learn(engine, (color_index(p.color) * 6 + crate::bitboard::kind_index(p.kind)) * 64 + mv.to() as usize, -value - before);
        }
    }
}
#[inline(always)]
pub(crate) fn gate(board: &Board, engine: &EngineState, mv: Move, value: Option<i32>, alpha: i32) -> bool {
    let g = get(&GATE);
    g >= 10000 || value.is_some_and(|v| v + engine.gains[slot(board, mv)] as i32 + g > alpha)
}

/// For a move that is about to be pruned, not made yet. Checks are left to the rules of today.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn keep(board: &mut Board, search: &mut Search, engine: &mut EngineState, rep_stack: &mut Vec<u64>, key: u64, mv: Move, alpha: i32, ply: usize, value: Option<i32>, pass: Option<bool>) -> bool {
    if !pass.unwrap_or_else(|| gate(board, engine, mv, value, alpha)) {
        return false;
    }
    let slot = slot(board, mv);
    let undo = board.make_move(mv);
    let child_key = child_hash(key, board, mv, undo, &engine.zobrist);
    rep_stack.push(child_key);
    let quiet_child = !board.is_in_check(board.side_to_move);
    if quiet_child && get(&GATE) < 10000 {
        let v = ceiling(board, engine, child_key, mv, ply);
        learn(engine, slot, v - value.unwrap_or(v));
    }
    let yes = quiet_child
        && ask(board, search, engine, rep_stack, child_key, mv, alpha, ply, 1) == Word::Survives;
    rep_stack.pop();
    board.undo_move(mv, undo);
    if yes {
        N[1][2].fetch_add(1, Relaxed);
    }
    yes
}
pub(crate) fn count(place: usize) {
    N[place][2].fetch_add(1, Relaxed);
}
pub(crate) fn report() {
    if get(&STAT) != 0 {
        println!("info string survivors (values, captures asked, acted on) back {:?} keep {:?} refuted {:?}", N[0], N[1], N[2]);
    }
}
