//! `uncdump <in.txt> <out-prefix> <depth> <threads> <stride> <child>`:
//! diagnostics for eval-reliability experiments (not used in play).
//! For every `stride`-th line `<FEN> | ...` of `in.txt` (with `child` = 1,
//! the position after one pseudo-random legal move instead), skipping
//! positions in check or without moves, writes one TSV line to
//! `<out-prefix>.<thread>`: static eval (search units, side to move), the
//! cheap features, the net's bucket / linear output / head output / hidden
//! activations, and the root score of each iteration 1..=depth of a fresh
//! fixed-depth search (16 MB hash, tables cleared per position).

use std::io::{BufRead, BufReader, BufWriter, Write};

use crate::movegen::threat_maps;
use crate::search::{handle_go, piece_value, DEPTH_SCORES, QUIET_SEARCH, SAMPLES, SAMPLE_EVERY};
use crate::{color_index, Board, Color, EngineState, PieceType};

const KINDS: [PieceType; 5] = [PieceType::Pawn, PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen];

/// Cheap hand features, side-to-move view: (hanging value of ours, count,
/// hanging value of theirs, count, material diff, non-pawn material, piece
/// type imbalance, our pawns on the 7th, theirs, legal moves).
pub(crate) fn cheap_features(board: &mut Board) -> [i32; 10] {
    let us = board.side_to_move;
    let them = us.opposite();
    let mu = threat_maps(board, us);
    let mt = threat_maps(board, them);
    let hang = |side: Color, own: &crate::movegen::ThreatMaps, opp: &crate::movegen::ThreatMaps| -> (i32, i32) {
        let p = &board.bb.pieces[color_index(side)];
        let (mut best, mut n) = (0, 0);
        for (i, &k) in KINDS.iter().enumerate() {
            let bad = p[i] & ((opp.all & !own.all) | opp.by_lesser(k));
            if bad != 0 {
                best = best.max(piece_value(k));
                n += bad.count_ones() as i32;
            }
        }
        (best, n)
    };
    let (hu, nu) = hang(us, &mu, &mt);
    let (ht, nt) = hang(them, &mt, &mu);
    let pu = &board.bb.pieces[color_index(us)];
    let pt = &board.bb.pieces[color_index(them)];
    let mut mat = 0;
    let mut npm = 0;
    let mut imb = 0;
    for (i, &k) in KINDS.iter().enumerate() {
        let (a, b) = (pu[i].count_ones() as i32, pt[i].count_ones() as i32);
        mat += (a - b) * piece_value(k);
        if i > 0 {
            npm += (a + b) * piece_value(k);
            imb += (a - b).abs();
        }
    }
    let (r7u, r7t) = if us == Color::White { (0x00FF_0000_0000_0000u64, 0xFF00u64) } else { (0xFF00, 0x00FF_0000_0000_0000) };
    let r7 = ((pu[0] & r7u).count_ones() as i32, (pt[0] & r7t).count_ones() as i32);
    let mut moves = Vec::new();
    board.generate_legal_moves(false, &mut moves);
    [hu, nu, ht, nt, mat, npm, imb, r7.0, r7.1, moves.len() as i32]
}

pub(crate) fn handle_uncdump(cmd: &str) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    if a.len() < 7 {
        eprintln!("usage: uncdump <in.txt> <out-prefix> <depth> <threads> <stride> <child>");
        return;
    }
    let input = a[1].to_string();
    let out = a[2].to_string();
    let depth: i32 = a[3].parse().unwrap_or(8);
    let threads: usize = a[4].parse().unwrap_or(1);
    let stride: usize = a[5].parse().unwrap_or(1);
    let child = a[6] == "1";
    let lines: Vec<String> = BufReader::new(std::fs::File::open(&input).expect("open input"))
        .lines()
        .map_while(Result::ok)
        .enumerate()
        .filter(|(i, _)| i % stride == 0)
        .map(|(_, l)| l)
        .collect();
    let lines = std::sync::Arc::new(lines);
    let mut hs = Vec::new();
    for t in 0..threads {
        let lines = lines.clone();
        let out = format!("{}.{}", out, t);
        hs.push(std::thread::Builder::new().stack_size(64 << 20).spawn(move || worker(&lines, t, threads, &out, depth, child)).unwrap());
    }
    for h in hs {
        let _ = h.join();
    }
    println!("uncdump done");
}

fn worker(lines: &[String], t: usize, threads: usize, out: &str, depth: i32, child: bool) {
    QUIET_SEARCH.with(|q| q.set(true));
    let mut w = BufWriter::new(std::fs::File::create(out).expect("create out"));
    let mut board = Board::new();
    let mut engine = EngineState::new();
    engine.set_hash(16);
    engine.own_book = false;
    engine.threads = 1;
    let go = format!("go depth {}", depth);
    let mut moves = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i % threads != t {
            continue;
        }
        let fen = line.split('|').next().unwrap_or("").trim();
        crate::uci::handle_position(&format!("position fen {}", fen), &mut board, &mut engine);
        if child {
            board.generate_legal_moves(false, &mut moves);
            if moves.is_empty() {
                continue;
            }
            let h = (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
            let mv = moves[(h % moves.len() as u64) as usize];
            let uci = crate::movegen::move_to_uci(mv);
            crate::uci::handle_position(&format!("position fen {} moves {}", fen, uci), &mut board, &mut engine);
        }
        board.attach_nnue(engine.active_net());
        if board.is_in_check(board.side_to_move) {
            continue;
        }
        let cf = cheap_features(&mut board);
        if cf[9] == 0 {
            continue;
        }
        let e = crate::eval::eval_for_side(&board);
        let Some(net) = board.nnue.as_ref().map(|s| s.net()) else { return };
        let Some((b, lin, a1, a2, hout)) = crate::nnue::head_hidden(net, &board) else { return };
        engine.tt.clear();
        engine.clear_thread_tables();
        engine.position_history.truncate(1);
        DEPTH_SCORES.with(|s| s.set([i32::MIN; 32]));
        let _ = handle_go(&go, &mut board, &mut engine);
        let ds = DEPTH_SCORES.with(|s| s.get());
        let mut s = String::with_capacity(1200);
        s.push_str(&format!("{}\t{}", i, e));
        for v in cf {
            s.push_str(&format!("\t{}", v));
        }
        s.push_str(&format!("\t{}\t{}\t{:.5}\t{:.5}", b, board.halfmove_clock, lin, hout));
        for d in 1..=depth as usize {
            s.push_str(&format!("\t{}", ds[d]));
        }
        for v in a1.iter().chain(a2.iter()) {
            s.push_str(&format!("\t{:.4}", v));
        }
        s.push('\n');
        let _ = w.write_all(s.as_bytes());
    }
}

/// `uncsample <in.txt> <out.txt> <nodes> <every> <stride>`: runs a fresh
/// `go nodes` search on every `stride`-th input position and writes the
/// search-tree nodes `SAMPLE_EVERY` picks (non-PV, depth <= 7, static eval).
pub(crate) fn handle_uncsample(cmd: &str) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    if a.len() < 6 {
        eprintln!("usage: uncsample <in.txt> <out.txt> <nodes> <every> <stride>");
        return;
    }
    let nodes: u64 = a[3].parse().unwrap_or(20000);
    let every: u64 = a[4].parse().unwrap_or(997);
    let stride: usize = a[5].parse().unwrap_or(1);
    QUIET_SEARCH.with(|q| q.set(true));
    let mut w = BufWriter::new(std::fs::File::create(a[2]).expect("create out"));
    let mut board = Board::new();
    let mut engine = EngineState::new();
    engine.set_hash(16);
    engine.own_book = false;
    engine.threads = 1;
    let go = format!("go nodes {}", nodes);
    for (i, line) in BufReader::new(std::fs::File::open(a[1]).expect("open input")).lines().map_while(Result::ok).enumerate() {
        if i % stride != 0 {
            continue;
        }
        let fen = line.split('|').next().unwrap_or("").trim();
        crate::uci::handle_position(&format!("position fen {}", fen), &mut board, &mut engine);
        engine.tt.clear();
        engine.clear_thread_tables();
        SAMPLES.with(|v| v.borrow_mut().clear());
        SAMPLE_EVERY.with(|s| s.set(every));
        let _ = handle_go(&go, &mut board, &mut engine);
        SAMPLE_EVERY.with(|s| s.set(0));
        SAMPLES.with(|v| {
            for l in v.borrow().iter() {
                let _ = writeln!(w, "{}", l);
            }
        });
    }
    println!("uncsample done");
}
