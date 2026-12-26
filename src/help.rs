//! Experiment `help-ceiling`: what would a helper beside the search be worth? At nodes with much depth left the search
//! may ask a helper, which is a small search with tables of its own whose nodes are NOT counted. Nothing the
//! helper finds reaches the search except through `ask`. For measurements only; never meant for `main`.

use crate::search::{aspiration_search, is_capture_move, Search};
use crate::{Board, Color, EngineState, Move};
use std::collections::HashMap;
use std::io::Write;

#[derive(Clone, Copy)]
pub(crate) struct Answer {
    pub(crate) score: i32,
    pub(crate) mv: Move,
    pub(crate) depth: i32,
    /// The best move is no capture or promotion and the side to move is not in check.
    pub(crate) quiet: bool,
    ready: u64,
}

pub(crate) struct Oracle {
    eng: crate::hugebox::HugeBox<EngineState>,
    answers: HashMap<u64, Answer>,
    /// Nodes searched in this game before the current search, twice over: the opponent thinks as long.
    clock: u64,
    /// When the helper can take the next question.
    free: u64,
    asked: u64,
    used: u64,
    nodes: u64,
    last_gap: i32,
    rng: u64,
    log: Vec<(u64, i32, u64, u8)>,
}

/// `off` is White's view.
#[inline(always)]
pub(crate) fn shifted(eval: i32, off: i32, board: &Board) -> i32 {
    if off == 0 {
        return eval;
    }
    (if board.side_to_move == Color::White { eval + off } else { eval - off }).clamp(-20000, 20000)
}

pub(crate) fn begin(engine: &mut EngineState) {
    if crate::tunables::help_min_depth() == 0 {
        engine.oracle = None;
        return;
    }
    if engine.oracle.is_none() {
        let mut eng = crate::hugebox::HugeBox::new(engine.helper_clone());
        eng.tt = crate::tt::TransTable::new(crate::tunables::help_hash() as usize);
        eng.clear_thread_tables();
        engine.oracle = Some(Box::new(Oracle {
            eng, answers: HashMap::new(), clock: 0, free: 0, asked: 0, used: 0, nodes: 0, last_gap: 0, rng: 0x9e37_79b9_7f4a_7c15, log: Vec::new(),
        }));
    }
    if let Some(o) = engine.oracle.as_mut() {
        o.eng.tt.new_search();
        o.log.clear();
    }
}

pub(crate) fn end(engine: &mut EngineState) {
    let nodes = engine.last_search_nodes;
    let Some(o) = engine.oracle.as_mut() else { return };
    o.clock += 2 * nodes;
    if crate::tunables::help_log() == 1 {
        println!("info string help asked {} used {} helpnodes {} clock {}", o.asked, o.used, o.nodes, o.clock);
    } else if crate::tunables::help_log() == 2 {
        let mut out = String::new();
        for (k, d, n, f) in &o.log {
            out.push_str(&format!("V {k:x} {d} {n} {f}\n"));
        }
        let _ = std::io::stderr().write_all(format!("S {nodes}\n{out}").as_bytes());
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn ask(
    board: &mut Board, depth: i32, eval: Option<i32>, search: &Search, engine: &mut EngineState, rep_stack: &[u64], key: u64,
    has_move: bool, pv: bool, cut: bool,
) -> Option<Answer> {
    let mut o = engine.oracle.take()?;
    let now = o.clock + search.nodes;
    if crate::tunables::help_log() == 2 {
        o.log.push((key, depth, search.nodes, has_move as u8 | (pv as u8) << 1 | (cut as u8) << 2));
        engine.oracle = Some(o);
        return None;
    }
    let known = o.answers.get(&key).copied().filter(|a| crate::tunables::help_again() == 0 || a.depth >= depth || a.ready > now);
    let gap = crate::tunables::help_gap() as u64;
    let delay = crate::tunables::help_delay() as u64;
    if known.is_none() && gap > 0 && o.free.max(now) > now + delay {
        engine.oracle = Some(o);
        return None;
    }
    let ans = known.or_else(|| {
        let a = small_search(board, &mut o, rep_stack, key)?;
        let a = Answer { ready: o.free.max(now) + delay, ..a };
        if gap > 0 {
            o.free = o.free.max(now) + gap;
        }
        o.asked += 1;
        o.answers.insert(key, a);
        Some(a)
    });
    let mut ans = ans.filter(|a| a.ready <= now);
    if let Some(a) = ans.as_mut() {
        o.used += 1;
        if crate::tunables::help_random() != 0 {
            if let Some(e) = eval {
                let gap = a.score - e;
                a.score = e + o.last_gap;
                if gap.abs() < 2000 {
                    o.last_gap = gap;
                }
            }
            let mut moves = Vec::new();
            board.generate_legal_moves(false, &mut moves);
            // One move a position, whatever the number of visits.
            let mut x = key ^ o.rng;
            x ^= x >> 33;
            x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
            x ^= x >> 33;
            a.mv = moves[(x % moves.len() as u64) as usize];
        }
    }
    engine.oracle = Some(o);
    ans
}

fn small_search(board: &mut Board, o: &mut Oracle, rep_stack: &[u64], key: u64) -> Option<Answer> {
    let mut moves = Vec::new();
    board.generate_legal_moves(false, &mut moves);
    let first = *moves.first()?;
    let in_check = board.is_in_check(board.side_to_move);
    let mut s = Search::new(None);
    s.node_limit = crate::tunables::help_nodes() as u64;
    let mut rep = rep_stack.to_vec();
    let (mut score, mut mv, mut depth) = (-crate::INF, first, 0);
    for d in 1..64 {
        let (sc, m, done) = aspiration_search(board, d, score, key, &mut s, &mut o.eng, &mut moves, &mut rep);
        if !done {
            break;
        }
        (score, depth) = (sc, d);
        if let Some(m) = m {
            mv = m;
            if let Some(p) = moves.iter().position(|x| *x == m) {
                moves.swap(0, p);
            }
        }
    }
    o.nodes += s.nodes;
    if depth == 0 {
        return None;
    }
    let quiet = !in_check && mv.promotion().is_none() && !is_capture_move(board, mv);
    Some(Answer { score, mv, depth, quiet, ready: 0 })
}

/// One line for a sampled late quiet: would it beat alpha at full depth? Judged by the helper's own tables, not counted.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn label(
    board: &mut Board, undo: crate::Undo, engine: &mut EngineState, nodes: u64, rep_stack: &mut Vec<u64>, child_key: u64, mv: Move, depth: i32, alpha: i32, cut: bool, f: [i32; 11],
) {
    let pm = crate::tunables::help_label() as u64;
    if pm == 0 || alpha.abs() > 2000 {
        return;
    }
    let Some(mut o) = engine.oracle.take() else { return };
    let mut x = child_key ^ nodes.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    if x % 100_000 < pm {
        let raw = board.is_in_check(board.side_to_move);
        let child_eval = if raw { 0 } else { -o.eng.eval_cache.eval(board, child_key) - alpha };
        let mut s = Search::new(None);
        let v = -crate::search::negamax(board, depth - 1, -alpha - 1, -alpha, 1, &mut s, &mut o.eng, rep_stack, child_key, Some(mv), true, None, cut);
        o.nodes += s.nodes;
        board.undo_move(mv, undo);
        let fen = crate::datagen::board_to_fen(board);
        let _ = board.make_move(mv);
        eprintln!("Q|{}|{}|{}|{}|{}|{}|{:?}", fen, crate::move_to_uci(mv), depth, alpha, v - alpha, child_eval, f);
    }
    engine.oracle = Some(o);
}
