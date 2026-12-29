//! Sampling for the input study of 29 Dec 2026 (docs/input-discovery-2026-12-29.md).
//! Study branch only: the hooks sit in the search's hot paths.
//!
//! `discover play <openings.epd> <first> <count> <out> [nodes=2000] [deep=60000] [every=8] [bits=13]`
//!   self-play from the book's lines; one ply in `every` is searched with `deep` nodes, and of the
//!   positions evaluated there one in 2^bits is written:
//!   `game;ply;kind(n|q);depth;raw;alpha;pv;move;parent fen|-;fen` (raw, alpha: side to move's view).
//!   Then `R;game;result`. At the end the hit rates of simulated pawn-king tables.
//! `discover values <in: fen first, ';' after> <out>`: `raw;quiescence value` a line.
//! `discover hits <fens> <nodes>`: the simulated tables alone, one search a position.

use super::*;
use crate::search::{LAST_SEARCH_SCORE, QUIET_SEARCH};
use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{BufRead, BufWriter};

const SIZES: usize = 11; // tables of 2^4 .. 2^14 entries
const KEYS: usize = 4; // pawns+kings, pawns, pawns + white king, pawns + black king

pub(crate) struct Sampler {
    pub(crate) on: bool,
    mask: u64,
    seen: HashSet<u64>,
    last: Option<(Move, String)>,
    lines: Vec<String>,
    tables: Vec<Vec<u64>>,
    hits: [[u64; SIZES]; KEYS],
    evals: u64,
}

thread_local! {
    static S: RefCell<Sampler> = RefCell::new(Sampler { on: false, mask: 0, seen: HashSet::new(), last: None, lines: vec![],
        tables: vec![], hits: [[0; SIZES]; KEYS], evals: 0 });
    static PARENT: std::cell::Cell<Option<([Option<Piece>; 64], Color, u8, Option<u8>, u32, Move)>> = const { std::cell::Cell::new(None) };
    static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Called by `Board::make_move` before the move.
#[inline]
pub(crate) fn before_move(b: &Board, mv: Move) {
    if ON.with(|o| o.get()) {
        PARENT.with(|p| p.set(Some((b.squares, b.side_to_move, b.castling, b.en_passant, b.halfmove_clock, mv))));
    }
}

fn fen_of(sq: &[Option<Piece>; 64], stm: Color, castling: u8, ep: Option<u8>, clock: u32) -> String {
    let mut b = Board::new();
    b.squares = *sq;
    b.side_to_move = stm;
    b.castling = castling;
    b.en_passant = ep;
    b.halfmove_clock = clock;
    datagen::board_to_fen(&b)
}

/// A position whose evaluation the net was asked for.
pub(crate) fn asked(b: &Board, key: u64, kind: char, depth: i32, raw: i32, alpha: i32, pv: bool, prev: Option<Move>) {
    if !ON.with(|o| o.get()) {
        return;
    }
    S.with(|s| {
        let s = &mut *s.borrow_mut();
        s.evals += 1;
        let pw = mix(mix(b.bb.pieces[0][0].wrapping_add(0x9E37_79B9)) ^ b.bb.pieces[1][0]);
        let (wk, bk) = (b.bb.pieces[0][5], b.bb.pieces[1][5]);
        for (k, h) in [mix(mix(pw ^ wk) ^ bk), pw, mix(pw ^ wk), mix(pw ^ bk ^ 1)].into_iter().enumerate() {
            for z in 0..SIZES {
                let t = &mut s.tables[k * SIZES + z];
                let i = (h >> 40) as usize & (t.len() - 1);
                s.hits[k][z] += (t[i] == h) as u64;
                t[i] = h;
            }
        }
        if mix(key ^ 0x1229) & s.mask != 0 || !s.seen.insert(key) {
            return;
        }
        let (m, parent) = match (prev, PARENT.with(|p| p.get())) {
            (Some(m), Some((sq, stm, c, ep, clock, last))) if m == last => (move_to_uci(m), fen_of(&sq, stm, c, ep, clock)),
            _ => ("-".into(), "-".into()),
        };
        s.lines.push(format!("{kind};{depth};{raw};{alpha};{};{m};{parent};{}", pv as u8, datagen::board_to_fen(b)));
    });
}

fn start(bits: u32) {
    S.with(|s| {
        let s = &mut *s.borrow_mut();
        s.mask = (1 << bits) - 1;
        s.tables = (0..KEYS).flat_map(|_| (0..SIZES).map(|z| vec![0; 16 << z])).collect();
    });
}

fn report() {
    S.with(|s| {
        let s = s.borrow();
        println!("evals {}", s.evals);
        for (k, n) in ["pawns+kings", "pawns", "pawns+wk", "pawns+bk"].iter().enumerate() {
            let r: Vec<String> = (0..SIZES).map(|z| format!("{}:{:.2}", 16 << z, 100.0 * s.hits[k][z] as f64 / s.evals as f64)).collect();
            println!("hits {n} {}", r.join(" "));
        }
    });
}

fn engine() -> crate::hugebox::HugeBox<EngineState> {
    QUIET_SEARCH.with(|q| q.set(true));
    let mut e = crate::hugebox::HugeBox::new(EngineState::new());
    e.set_hash(16);
    e.own_book = false;
    e.threads = 1;
    e
}

pub(crate) fn handle(cmd: &str) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    let opt = |name: &str, d: u64| a.iter().find_map(|x| x.strip_prefix(name)?.strip_prefix('=')?.parse().ok()).unwrap_or(d);
    match a[1] {
        "play" => play(a[2], a[3].parse().unwrap(), a[4].parse().unwrap(), a[5], opt("nodes", 2000), opt("deep", 60000), opt("every", 8), opt("bits", 13) as u32, opt("roots", 0) != 0),
        // The book position of every game, for grouping games by opening.
        "lines" => {
            let text = std::fs::read_to_string(a[2]).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            for g in 0..a[3].parse::<u64>().unwrap() {
                println!("{g};{}", lines[(mix(g + 77) % lines.len() as u64) as usize]);
            }
        }
        "values" => values(a[2], a[3]),
        "leaf" => leaf(a[2], a[3]),
        "jac" => jac(a[2], a[3], a[4].parse().unwrap()),
        "hits" => {
            let mut e = engine();
            e.set_hash(256);
            let mut b = Board::new();
            start(63);
            for l in std::io::BufReader::new(std::fs::File::open(a[2]).unwrap()).lines() {
                b.set_fen(l.unwrap().split(';').next().unwrap());
                e.clear_for_new_game();
                ON.with(|o| o.set(true));
                handle_go(&format!("go nodes {}", a[3]), &mut b, &mut e);
                ON.with(|o| o.set(false));
            }
            report();
        }
        _ => println!("discover play|values|hits"),
    }
}

fn play(book: &str, first: usize, count: usize, out: &str, nodes: u64, deep: u64, every: u64, bits: u32, roots: bool) {
    let text = std::fs::read_to_string(book).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let mut out = BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(out).unwrap());
    let mut e = engine();
    let mut b = Board::new();
    let (mut legal, mut rng) = (Vec::new(), 0u64);
    start(bits);
    for g in first..first + count {
        // Lines far apart in the book: neighbours share their openings.
        let line = lines[(mix(g as u64 + 77) % lines.len() as u64) as usize];
        b.set_fen(line.split(';').next().unwrap());
        e.clear_for_new_game();
        let h = board_hash(&b, &e.zobrist);
        e.position_history.push(h);
        S.with(|s| {
            let s = &mut *s.borrow_mut();
            s.seen.clear();
            s.lines.clear();
        });
        let mut text = String::new();
        let (mut won, mut drawn, mut result) = (0, 0, 0);
        for ply in 0..400 {
            b.generate_legal_moves(false, &mut legal);
            let white = if b.side_to_move == Color::White { 1 } else { -1 };
            if legal.is_empty() {
                result = if b.is_in_check(b.side_to_move) { -white } else { 0 };
                break;
            }
            let h = *e.position_history.last().unwrap();
            let same = e.position_history.iter().rev().take(b.halfmove_clock as usize + 1).filter(|&&x| x == h).count();
            if b.halfmove_clock >= 100 || same >= 3 || b.bb.occ_all().count_ones() < 4 {
                break;
            }
            rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let sample = mix(rng ^ g as u64) % every == 0;
            ON.with(|o| o.set(sample));
            let mv = handle_go(&format!("go nodes {}", if sample { deep } else { nodes }), &mut b, &mut e);
            ON.with(|o| o.set(false));
            S.with(|s| {
                for l in s.borrow_mut().lines.drain(..) {
                    text.push_str(&format!("{g};{ply};{l}\n"));
                }
            });
            let Some(mv) = mv.and_then(|m| parse_uci_move(&mut b, &m)) else { break };
            let score = white * LAST_SEARCH_SCORE.with(|s| s.get());
            if sample && roots {
                text.push_str(&format!("P;{g};{ply};{};{}\n", white * score, datagen::board_to_fen(&b)));
            }
            won = if score.abs() >= 1000 { won + 1 } else { 0 };
            drawn = if ply >= 80 && score.abs() <= 5 { drawn + 1 } else { 0 };
            if won >= 6 || score.abs() > MATE_SCORE - 1000 {
                result = score.signum();
                break;
            }
            if drawn >= 12 {
                break;
            }
            let _ = b.make_move(mv);
            let h = board_hash(&b, &e.zobrist);
            e.position_history.push(h);
        }
        text.push_str(&format!("R;{g};{result}\n"));
        out.write_all(text.as_bytes()).unwrap();
        out.flush().unwrap();
    }
    report();
}

fn values(input: &str, out: &str) {
    let mut out = BufWriter::new(std::fs::File::create(out).unwrap());
    let mut e = engine();
    e.set_hash(1);
    let mut b = Board::new();
    b.attach_nnue(e.active_net());
    for l in std::io::BufReader::new(std::fs::File::open(input).unwrap()).lines() {
        b.set_fen(l.unwrap().split(';').next().unwrap());
        e.tt.clear();
        let q = search::quiescence_value(&mut b, &mut e);
        writeln!(out, "{};{q}", eval::eval_for_side(&b)).unwrap();
    }
}

/// `discover jac <fens> <out> <k>`: per position the slope of the net's output in the accumulator, both sides, in its `k`
/// largest principal directions (f32, side to move's `k`, then the other side's).
fn jac(input: &str, out: &str, k: usize) {
    let e = engine();
    let mut b = Board::new();
    b.attach_nnue(e.active_net());
    let text = std::fs::read_to_string(input).unwrap();
    let fens: Vec<&str> = text.lines().map(|l| l.split(';').next().unwrap()).collect();
    let mut worst = 0f32;
    let mut at = |f: &str| {
        b.set_fen(f);
        let v = eval::eval_for_side(&b);
        let (y, j) = b.nnue.as_ref().unwrap().slope(b.side_to_move, b.bb.occ_all().count_ones());
        worst = worst.max((y / 2. - v as f32).abs());
        j
    };
    let mut m: Vec<Vec<f32>> = vec![];
    for f in fens.iter().step_by(fens.len().div_ceil(6000)) { m.extend(at(f)); }
    let h = m[0].len();
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let total: f32 = m.iter().map(|r| dot(r, r)).sum();
    let mut q: Vec<Vec<f32>> = (0..k).map(|i| (0..h).map(|l| (mix((i * h + l) as u64 + 1) as i64 as f64 / i64::MAX as f64) as f32).collect()).collect();
    for _ in 0..12 {
        let mut n = vec![vec![0f32; h]; k];
        for r in &m { for i in 0..k { let c = dot(r, &q[i]); n[i].iter_mut().zip(r).for_each(|(a, b)| *a += c * b); } }
        for i in 0..k {
            for j in 0..i { let c = dot(&n[i], &n[j]); let o = n[j].clone(); n[i].iter_mut().zip(&o).for_each(|(a, b)| *a -= c * b); }
            let l = dot(&n[i], &n[i]).sqrt();
            n[i].iter_mut().for_each(|a| *a /= l);
        }
        q = n;
    }
    let part: Vec<String> = q.iter().map(|q| format!("{:.1}", 100. * m.iter().map(|r| dot(r, q).powi(2)).sum::<f32>() / total)).collect();
    println!("share of the slope's energy by direction, %: {}", part.join(" "));
    let mut o = BufWriter::new(std::fs::File::create(out).unwrap());
    for f in &fens { for j in at(f) { for q in &q { o.write_all(&dot(&j, q).to_le_bytes()).unwrap(); } } }
    drop(at);
    println!("{} positions; own value against the engine's, largest difference {worst} cp", fens.len());
}

/// `discover leaf <fens> <out>`: the position whose evaluation is the quiescence value, and how many moves away it is:
/// `fen;plies`, or `-;0` where the walk finds none (mates, draws, ties lost to the order of the captures).
fn leaf(input: &str, out: &str) {
    let mut out = BufWriter::new(std::fs::File::create(out).unwrap());
    let mut e = engine();
    e.set_hash(1);
    let mut b = Board::new();
    b.attach_nnue(e.active_net());
    let (mut n, mut lost) = (0, 0);
    for l in std::io::BufReader::new(std::fs::File::open(input).unwrap()).lines() {
        b.set_fen(l.unwrap().split(';').next().unwrap());
        e.tt.clear();
        let mut q = search::quiescence_value(&mut b, &mut e);
        let mut plies = 0;
        let mut found = false;
        'walk: while plies < 30 {
            let check = b.is_in_check(b.side_to_move);
            if !check && search::scale_static_eval(&b, eval::eval_for_side(&b), &e.search_params) == q {
                found = true;
                break;
            }
            let mut moves = vec![];
            b.generate_legal_moves(!check, &mut moves);
            for m in moves {
                let undo = b.make_move(m);
                e.tt.clear();
                if -search::quiescence_value(&mut b, &mut e) == q {
                    q = -q;
                    plies += 1;
                    continue 'walk;
                }
                b.undo_move(m, undo);
            }
            break;
        }
        n += 1;
        lost += !found as u32;
        if found { writeln!(out, "{};{plies}", datagen::board_to_fen(&b)).unwrap(); } else { writeln!(out, "-;0").unwrap(); }
    }
    println!("{n} positions, no leaf for {lost}");
}
