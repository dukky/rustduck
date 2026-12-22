//! Diagnostic (branch pos-pilot-1222, never for main): label positions with a fresh fixed-node
//! search, using datagen's score sign, unit and quiet filter.
//!
//! `poslabel own FILE nodes`: label the positions of FILE.
//! `poslabel search FILE nodes root_nodes stride max`: search each position of FILE for
//! `root_nodes`, take every `stride`-th position whose static eval that search computes (at most
//! `max` per root, no duplicates, not in check), and label those.
//! FILE lines: `gid | FEN | score | result` (datagen fields). Output on stderr, kept positions only:
//! `FEN | label | result | static | gid` (label and static: White's view, net units).

use super::*;
use crate::search::{LAST_SEARCH_SCORE, QUIET_SEARCH};
use std::cell::RefCell;

pub(crate) struct Tap {
    stride: u64,
    seen: u64,
    max: usize,
    fens: Vec<String>,
}

thread_local! {
    pub(crate) static TAP: RefCell<Option<Tap>> = const { RefCell::new(None) };
}

/// Called by `EvalCache::eval` for each position it evaluates (cache misses).
pub(crate) fn tap(board: &Board) {
    TAP.with(|t| {
        if let Some(t) = t.borrow_mut().as_mut() {
            t.seen += 1;
            if t.seen % t.stride == 0 && t.fens.len() < t.max && !board.is_in_check(board.side_to_move) {
                let fen = crate::tune::board_to_fen(board);
                if !t.fens.contains(&fen) {
                    t.fens.push(fen);
                }
            }
        }
    });
}

/// White-view net units, as datagen records them (LABEL_SCALE_1024 is 1024 here).
fn units(score: i32, white: bool) -> i32 {
    assert_eq!(crate::nnue::LABEL_SCALE_1024, 1024);
    (if white { score } else { -score }) * crate::eval::NNUE_EVAL_DIV
}

fn label(fen: &str, go: &str, board: &mut Board, engine: &mut EngineState) -> Option<(i32, i32)> {
    engine.clear_for_new_game();
    handle_position(&format!("position fen {fen}"), board, engine);
    let white = board.side_to_move == Color::White;
    if board.is_in_check(board.side_to_move) {
        return None;
    }
    board.attach_nnue(engine.nnue_net.clone());
    let stat = eval::eval_for_side(board);
    let mv = handle_go(go, board, engine)?;
    let mv = parse_uci_move(board, &mv)?;
    let score = LAST_SEARCH_SCORE.with(|s| s.get());
    let noisy = mv.is_en_passant() || mv.promotion().is_some() || board.squares[mv.to() as usize].is_some();
    (!noisy && score.abs() < MATE_SCORE - 1000).then(|| (units(score, white), units(stat, white)))
}

pub(crate) fn handle_poslabel(cmd: &str) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    let num = |i: usize| a[i].parse::<u64>().unwrap();
    QUIET_SEARCH.with(|q| q.set(true));
    let mut board = Board::new();
    let new_engine = |mb| {
        let mut e = EngineState::new();
        e.set_hash(mb);
        e.own_book = false;
        e.threads = 1;
        e
    };
    let mut labeller = new_engine(1);
    let mut searcher = new_engine(if a[1] == "search" { 64 } else { 1 });
    let go = format!("go nodes {}", num(3));
    let (mut tried, mut kept, mut t_root, mut t_label) = (0u64, 0u64, 0.0, 0.0);
    for line in std::fs::read_to_string(a[2]).unwrap().lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let t = Instant::now();
        let fens = if a[1] == "search" {
            searcher.clear_for_new_game();
            handle_position(&format!("position fen {}", f[1]), &mut board, &mut searcher);
            TAP.with(|t| *t.borrow_mut() = Some(Tap { stride: num(5), seen: 0, max: num(6) as usize, fens: Vec::new() }));
            let _ = handle_go(&format!("go nodes {}", num(4)), &mut board, &mut searcher);
            TAP.with(|t| t.borrow_mut().take()).unwrap().fens
        } else {
            vec![f[1].to_string()]
        };
        t_root += t.elapsed().as_secs_f64();
        let t = Instant::now();
        for fen in &fens {
            tried += 1;
            if let Some((l, s)) = label(fen, &go, &mut board, &mut labeller) {
                kept += 1;
                eprintln!("{fen} | {l} | {} | {s} | {}", f[3], f[0]);
            }
        }
        t_label += t.elapsed().as_secs_f64();
    }
    println!("poslabel done tried {tried} kept {kept} root_s {t_root:.1} label_s {t_label:.1}");
}
