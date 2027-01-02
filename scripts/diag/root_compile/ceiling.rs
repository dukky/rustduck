//! Offline entry point for the historical all-pairs engine.
use crate::{eval, search, tune, uci, Board, EngineState};
use std::cell::{Cell, RefCell};
use std::io::{self, BufRead, BufWriter, Write};

#[derive(Clone, Copy)]
enum Mode {
    Exact,
    Frozen(u64),
    Ablated,
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Exact) };
    static VISIT: Cell<Option<usize>> = const { Cell::new(None) };
    static BOARDS: RefCell<Vec<(usize, String)>> = const { RefCell::new(Vec::new()) };
    static FEATURES: RefCell<Option<Vec<f32>>> = const { RefCell::new(None) };
}

pub(crate) fn occupancy(live: u64) -> Option<u64> {
    MODE.with(|mode| match mode.get() {
        Mode::Exact => Some(live),
        Mode::Frozen(root) => Some(root),
        Mode::Ablated => None,
    })
}

pub(crate) fn observe(board: &Board) {
    VISIT.with(|visit| {
        if let Some(n) = visit.get() {
            if n < 128 || (n >= 2048 && n % 1024 == 0) {
                BOARDS.with_borrow_mut(|boards| boards.push((n, tune::board_to_fen(board))));
            }
            visit.set(Some(n + 1));
        }
    });
}

pub(crate) fn wants_features() -> bool {
    FEATURES.with_borrow(|features| features.is_some())
}

pub(crate) fn save_features(values: Vec<f32>) {
    FEATURES.with_borrow_mut(|features| *features = Some(values));
}

fn score(board: &Board, mode: Mode) -> i32 {
    MODE.set(mode);
    eval::nnue_for_side(board, board.nnue.as_ref().unwrap())
}

fn emit(out: &mut impl Write, key: &str, group: usize, board: &Board, root_occ: u64) {
    let exact = score(board, Mode::Exact);
    let frozen = score(board, Mode::Frozen(root_occ));
    FEATURES.with_borrow_mut(|features| *features = Some(Vec::new()));
    let ablated = score(board, Mode::Ablated);
    let features = FEATURES.with_borrow_mut(|features| features.take().unwrap());
    assert!(!features.is_empty(), "the ordinary head features were not collected");
    write!(out, "B\t{key}\t{group}\t{exact}\t{frozen}\t{ablated}\t{}", tune::board_to_fen(board)).unwrap();
    for x in features {
        write!(out, "\t{x}").unwrap();
    }
    writeln!(out).unwrap();
}

pub(crate) fn run() {
    let mut args = std::env::args().skip(1);
    let mut out = BufWriter::new(std::fs::File::create(args.next().expect("output path")).unwrap());
    let nodes: usize = args.next().expect("nodes").parse().unwrap();
    let mut engine = crate::hugebox::HugeBox::new(EngineState::new());
    engine.set_hash(16);
    let mut board = Board::new();
    let mut moves = Vec::new();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (key, pos) = line.split_once('|').unwrap();
        let command = format!("position {pos}");
        let mut results = Vec::new();
        let mut root_occ = 0;
        for mode in 0..3 {
            engine.clear_for_new_game();
            uci::handle_position(&command, &mut board, &mut engine);
            root_occ = board.bb.occ_all();
            MODE.set([Mode::Exact, Mode::Frozen(root_occ), Mode::Ablated][mode]);
            if mode == 0 {
                writeln!(out, "R\t{key}\t{}", tune::board_to_fen(&board)).unwrap();
                board.attach_nnue(engine.active_net());
                assert_eq!(score(&board, Mode::Exact), score(&board, Mode::Frozen(root_occ)));
                MODE.set(Mode::Exact);
                VISIT.set(Some(0));
            }
            let chosen = search::handle_go(&format!("go nodes {nodes}"), &mut board, &mut engine);
            VISIT.set(None);
            results.push(chosen.unwrap_or_else(|| "0000".into()));
        }
        writeln!(out, "M\t{key}\t{}", results.join("\t")).unwrap();
        let traced = BOARDS.with_borrow_mut(std::mem::take);
        let mut seen = std::collections::HashSet::new();
        for (visit, fen) in traced {
            if !seen.insert(fen.clone()) {
                continue;
            }
            uci::handle_position(&format!("position fen {fen}"), &mut board, &mut engine);
            board.attach_nnue(engine.active_net());
            if visit < 128 {
                emit(&mut out, key, 0, &board, root_occ);
            } else if !board.is_in_check(board.side_to_move) {
                board.generate_legal_moves(false, &mut moves);
                for &mv in &moves {
                    let undo = board.make_move(mv);
                    emit(&mut out, key, visit, &board, root_occ);
                    board.undo_move(mv, undo);
                }
            }
        }
        out.flush().unwrap();
    }
}
