//! Bounded mate search. An attacking move must work against every legal reply.
use super::*;

pub(super) fn run(
    board: &mut Board,
    engine: &mut EngineState,
    search: &mut Search,
    root_moves: &[Move],
    moves: usize,
    depth_limit: Option<i32>,
    start: Instant,
) -> Option<Move> {
    let nnue = board.nnue.take();
    let hce_live = std::mem::replace(&mut board.hce_live, false);
    let key = board_hash(board, &engine.zobrist);
    let mut history = if engine.position_history.last() == Some(&key) {
        engine.position_history.clone()
    } else {
        vec![key]
    };
    let requested_plies = 2 * moves - 1;
    let limit = depth_limit.map_or(requested_plies, |d| requested_plies.min(d.max(1) as usize));
    let mut buffers: Vec<_> = (0..limit).map(|_| Vec::new()).collect();
    let mut result = None;
    let drawn = dead_material(board)
        || board.halfmove_clock >= 150
        || repetitions(&history, key, board.halfmove_clock) >= 5;
    if !root_moves.is_empty() && !drawn {
        for plies in (1..=limit).step_by(2) {
            result = try_moves(
                board,
                key,
                root_moves,
                plies,
                true,
                &engine.zobrist,
                &mut history,
                search,
                &mut buffers,
            );
            if result.is_some() || search.stop {
                break;
            }
        }
    }
    board.nnue = nnue;
    board.hce_live = hce_live;
    engine.last_search_nodes = search.nodes;
    if let Some(pv) = result {
        let best = pv.first().copied();
        let score = MATE_SCORE - pv.len() as i32;
        LAST_SEARCH_SCORE.with(|s| s.set(score));
        LAST_SEARCH_DEPTH.with(|d| d.set(pv.len() as i32));
        print_info(
            pv.len() as i32,
            score,
            search.nodes,
            start.elapsed().as_millis() as u64,
            best,
            &pv,
            None,
        );
        best
    } else {
        LAST_SEARCH_SCORE.with(|s| s.set(0));
        LAST_SEARCH_DEPTH.with(|d| d.set(0));
        if search.stop || (!drawn && limit < requested_plies) {
            println!("info string mate search stopped before proving mate in {moves}");
        } else {
            println!("info string no forced mate in {moves} for the side to move");
        }
        root_moves.first().copied()
    }
}

fn repetitions(history: &[u64], key: u64, clock: u32) -> usize {
    history
        .iter()
        .rev()
        .step_by(2)
        .take(clock as usize / 2 + 1)
        .filter(|&&old| old == key)
        .count()
}

fn dead_material(board: &Board) -> bool {
    // The playing search also shortcuts KNN vs K. Some such positions do
    // permit a forced mate, so the proof search must still consider them.
    is_insufficient_material(board)
        && (board.bb.pieces[0][1] | board.bb.pieces[1][1]).count_ones() != 2
}

fn prove(
    board: &mut Board,
    key: u64,
    plies: usize,
    attacker: bool,
    zobrist: &Zobrist,
    history: &mut Vec<u64>,
    search: &mut Search,
    buffers: &mut [Vec<Move>],
) -> Option<Vec<Move>> {
    if search.should_stop() {
        return None;
    }
    search.nodes += 1;
    let in_check = board.is_in_check(board.side_to_move);
    if plies == 0 && (attacker || !in_check) {
        return None;
    }
    let (moves, children) = buffers.split_first_mut().unwrap();
    moves.clear();
    board.generate_legal_moves(false, moves);
    if moves.is_empty() {
        return (!attacker && in_check).then(Vec::new);
    }
    // A defender can claim a draw here or by playing the preceding move.
    // Checkmate takes precedence over a draw under the move-count rule.
    if plies == 0
        || dead_material(board)
        || board.halfmove_clock >= 100
        || repetitions(history, key, board.halfmove_clock) >= 3
    {
        return None;
    }
    try_moves(
        board, key, moves, plies, attacker, zobrist, history, search, children,
    )
}

fn try_moves(
    board: &mut Board,
    key: u64,
    moves: &[Move],
    plies: usize,
    attacker: bool,
    zobrist: &Zobrist,
    history: &mut Vec<u64>,
    search: &mut Search,
    buffers: &mut [Vec<Move>],
) -> Option<Vec<Move>> {
    let last_checks = (attacker && plies == 1).then(|| CheckInfo::new(board));
    let mut longest: Option<Vec<Move>> = None;
    for &mv in moves {
        if search.should_stop() {
            return None;
        }
        if last_checks
            .as_ref()
            .is_some_and(|checks| !checks.gives_check(board, mv))
        {
            continue;
        }
        let undo = board.make_move(mv);
        let child = child_hash(key, board, mv, undo, zobrist);
        history.push(child);
        let pv = prove(
            board,
            child,
            plies - 1,
            !attacker,
            zobrist,
            history,
            search,
            buffers,
        );
        history.pop();
        board.undo_move(mv, undo);

        if let Some(mut line) = pv {
            if attacker
                || longest
                    .as_ref()
                    .is_none_or(|old| line.len() + 1 > old.len())
            {
                line.insert(0, mv);
                if attacker {
                    return Some(line);
                }
                longest = Some(line);
            }
        } else if !attacker || search.stop {
            return None;
        }
    }
    longest
}
