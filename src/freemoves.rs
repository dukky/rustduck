//! Study (free-moves-1228): plans from free moves, and plans handed to the search.
//! `plan clear` | `plan opt <order> <spare1024> <exempt>` | `plan <w|b> <moves..>`
//! `fmplan <w|b> <k> <width> <d>`; `fmfeat <w|b> <d>`; `ttline`
use crate::movegen::{move_to_uci, parse_square};
use crate::search::{node_value, plain_history};
use crate::*;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, Ordering::Relaxed};

pub(crate) static ON: AtomicBool = AtomicBool::new(false);
static TABLE: [AtomicU8; 8192] = [const { AtomicU8::new(0) }; 8192];
pub(crate) static ORDER: AtomicI32 = AtomicI32::new(0);
pub(crate) static SPARE: AtomicI32 = AtomicI32::new(0);
pub(crate) static EXEMPT: AtomicBool = AtomicBool::new(false);

fn slot(side: Color, from: u8, to: u8) -> usize {
    (side as usize) << 12 | (from as usize) << 6 | to as usize
}
/// Is `mv` a plan move of the side to move? The table holds the kind of the piece + 1.
#[inline(always)]
pub(crate) fn planned(board: &Board, mv: Move) -> bool {
    ON.load(Relaxed) && {
        let v = TABLE[slot(board.side_to_move, mv.from(), mv.to())].load(Relaxed);
        v != 0 && board.squares[mv.from() as usize].is_some_and(|p| p.kind as u8 + 1 == v)
    }
}

fn side_of(s: &str) -> Color {
    if s == "w" { Color::White } else { Color::Black }
}
fn pass(b: &mut Board) {
    b.en_passant = None;
    b.side_to_move = b.side_to_move.opposite();
}
fn kind(b: &Board, mv: Move) -> u8 {
    b.squares[mv.from() as usize].map_or(0, |p| p.kind as u8)
}
/// Moves as kind digit + uci, e.g. `1g1f3`.
fn named(b: &Board, mv: Move) -> String {
    format!("{}{}", kind(b, mv), move_to_uci(mv))
}

struct Line { board: Board, moves: String, values: Vec<i32>, open: bool }

fn plans(root: &Board, engine: &mut EngineState, side: Color, k: usize, width: usize, d: i32, nodes: &mut u64) -> Vec<Line> {
    let mut b = root.clone();
    if b.side_to_move != side {
        if b.is_in_check(b.side_to_move) { return Vec::new(); }
        pass(&mut b);
    }
    let base = -{ let mut o = b.clone(); if o.is_in_check(o.side_to_move) { INF } else { pass(&mut o); node_value(&mut o, engine, d, nodes) } };
    let mut beam = vec![Line { board: b, moves: String::new(), values: vec![base], open: true }];
    for _ in 0..k {
        let mut next: Vec<(u64, Line)> = Vec::new();
        for l in beam {
            if !l.open { next.push((0, l)); continue; }
            let mut b = l.board.clone();
            let mut ms = Vec::new();
            b.generate_legal_moves(false, &mut ms);
            for mv in ms {
                let name = named(&b, mv);
                let undo = b.make_move(mv);
                let key = crate::tt::board_hash(&b, &engine.zobrist);
                if !next.iter().any(|x| x.0 == key) {
                    let v = -node_value(&mut b, engine, d, nodes);
                    let mut c = b.clone();
                    let open = !b.is_in_check(b.side_to_move);
                    if open { pass(&mut c); }
                    let mut values = l.values.clone();
                    values.push(v);
                    next.push((key, Line { board: c, moves: format!("{} {}", l.moves, name), values, open }));
                }
                b.undo_move(mv, undo);
            }
        }
        next.sort_by_key(|x| -x.1.values.last().unwrap());
        next.truncate(width);
        beam = next.into_iter().map(|x| x.1).collect();
    }
    beam
}

pub(crate) fn handle(cmd: &str, board: &mut Board, engine: &mut EngineState) {
    let t: Vec<&str> = cmd.split_whitespace().collect();
    match (t[0], t.get(1).copied().unwrap_or("")) {
        ("plan", "clear") => {
            ON.store(false, Relaxed);
            TABLE.iter().for_each(|x| x.store(0, Relaxed));
        }
        ("plan", "opt") => {
            ORDER.store(t[2].parse().unwrap(), Relaxed);
            SPARE.store(t[3].parse().unwrap(), Relaxed);
            EXEMPT.store(t[4] == "1", Relaxed);
        }
        ("plan", s) => {
            for m in &t[2..] {
                let (f, to) = (parse_square(&m[1..3]).unwrap(), parse_square(&m[3..5]).unwrap());
                TABLE[slot(side_of(s), f, to)].store(m[..1].parse::<u8>().unwrap() + 1, Relaxed);
                ON.store(true, Relaxed);
            }
        }
        ("fmplan", s) => {
            let mut nodes = 0;
            let r = plans(board, engine, side_of(s), t[2].parse().unwrap(), t[3].parse().unwrap(), t[4].parse().unwrap(), &mut nodes);
            for l in r { println!("fm {:?}{}", l.values, l.moves); }
            println!("fmdone {nodes}");
        }
        ("fmfeat", s) => {
            // every move the side can make now or after one free move of its own
            let (side, d) = (side_of(s), t[2].parse().unwrap());
            let mut nodes = 0;
            let one = plans(board, engine, side, 1, 999, d, &mut nodes);
            let mut seen: Vec<String> = Vec::new();
            for l in &one {
                let m = l.moves.trim().to_string();
                let (v, h) = (l.values[1] - l.values[0], plain_history(engine, side, &m));
                println!("ff {m} 1 {v} {h}");
                seen.push(m);
            }
            for l in &one {
                if !l.open { continue; }
                let mut b = l.board.clone();
                let mut ms = Vec::new();
                b.generate_legal_moves(false, &mut ms);
                for mv in ms {
                    let m = named(&b, mv);
                    if !seen.contains(&m) { println!("ff {m} 0 0 {}", plain_history(engine, side, &m)); seen.push(m); }
                }
            }
            println!("fmdone {nodes}");
        }
        ("ttline", _) => {
            let mut b = board.clone();
            let mut out = String::new();
            for _ in 0..10 {
                let key = crate::tt::board_hash(&b, &engine.zobrist);
                let Some(mv) = engine.tt.probe(key).and_then(|e| e.best) else { break };
                let mut ms = Vec::new();
                b.generate_legal_moves(false, &mut ms);
                if !ms.contains(&mv) { break; }
                out += &format!(" {}", named(&b, mv));
                b.make_move(mv);
            }
            println!("ttline{out}");
        }
        _ => {}
    }
    println!("fmok");
    crate::flush_stdout();
}
