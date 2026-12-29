//! Killing test of docs/self-taught-net-plan-2026-12-29.md, step 1: at a fifth of the positions the static
//! value is moved a fifth of the way (in expected score) to a free 500-node search. Research only, one thread.
use crate::hugebox::HugeBox;
use crate::tt::TransTable;
use crate::{bitboard, Board, Color, EngineState, PieceType};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Anything but 0: the search calls `value` and `dump`.
pub(crate) static ON: AtomicI32 = AtomicI32::new(0);
/// 0 nowhere, 1 the forecast's positions, 2 at random by pawn structure.
static PICK: AtomicI32 = AtomicI32::new(0);
/// Forecast at or above this (millionths) is picked.
static THRESHOLD: AtomicI32 = AtomicI32::new(DEFAULT_THRESHOLD);
/// Pick 2: this many pawn structures in 10,000.
static RANDOM: AtomicI32 = AtomicI32::new(2000);
/// 1: each correction comes from another picked place (control).
static SWAP: AtomicI32 = AtomicI32::new(0);
static NODES: AtomicI32 = AtomicI32::new(500);
/// Percent of the way to the search's answer.
static BLEND: AtomicI32 = AtomicI32::new(20);
/// Print one asked place in this many.
static DUMP: AtomicI32 = AtomicI32::new(0);

pub(crate) fn set(name: &str, v: i32) -> bool {
    match name {
        "aidon" => &ON,
        "aidpick" => &PICK,
        "aidthreshold" => &THRESHOLD,
        "aidrandom" => &RANDOM,
        "aidswap" => &SWAP,
        "aidnodes" => &NODES,
        "aidblend" => &BLEND,
        "aiddump" => &DUMP,
        _ => return false,
    }
    .store(v, Relaxed);
    true
}

pub(crate) const OPTIONS: &str = "option name AidOn type spin default 0 min 0 max 1
option name AidPick type spin default 0 min 0 max 2
option name AidThreshold type spin default 1292400 min -100000000 max 100000000
option name AidRandom type spin default 2000 min 0 max 10000
option name AidSwap type spin default 0 min 0 max 1
option name AidNodes type spin default 500 min 1 max 1000000
option name AidBlend type spin default 20 min 0 max 100
option name AidDump type spin default 0 min 0 max 1000000";

/// One hundredth of a point of value to the expected score, as in the study of the errors.
const K: f64 = 1.0 / 173.0;
fn score(cp: i32) -> f64 {
    1.0 / (1.0 + (-(cp.clamp(-3000, 3000) as f64) * K).exp())
}
/// `se` with its expected score moved by `d`.
fn moved(se: i32, d: f64) -> i32 {
    let v = score(se);
    let a = (v + d).clamp(1e-6, 1.0 - 1e-6);
    se + (((a / (1.0 - a)).ln() - (v / (1.0 - v)).ln()) / K).round() as i32
}

const VALUE: [i32; 6] = [1, 3, 3, 5, 9, 99];

/// What the forecast reads from the board: hanging pieces (theirs, ours), the largest of each, pinned
/// pieces of both sides, material without pawns. A piece hangs if it is attacked and has no defender,
/// or if its cheapest attacker is worth less. Pawns and kings never hang.
pub(crate) fn features(b: &Board) -> [i32; 6] {
    let occ = b.bb.occ_all();
    let mut by = [[0u64; 6]; 2]; // [colour][kind]
    for (sq, p) in b.squares.iter().enumerate() {
        if let Some(p) = p {
            by[(p.color == Color::Black) as usize][bitboard::kind_index(p.kind)] |= 1 << sq;
        }
    }
    let us = (b.side_to_move == Color::Black) as usize;
    let attackers = |c: usize, sq: usize| -> [u64; 6] {
        let (d, o) = (bitboard::bishop_attacks(sq, occ), bitboard::rook_attacks(sq, occ));
        [
            bitboard::pawn_attackers(c, sq) & by[c][0],
            bitboard::knight_attacks(sq) & by[c][1],
            d & by[c][2],
            o & by[c][3],
            (d | o) & by[c][4],
            bitboard::king_attacks(sq) & by[c][5],
        ]
    };
    let mut f = [0i32; 6];
    for c in 0..2 {
        let side = (c == us) as usize;
        let king = by[c][5].trailing_zeros() as usize;
        for kind in 0..5 {
            let mut set = by[c][kind];
            while set != 0 {
                let sq = set.trailing_zeros() as usize;
                set &= set - 1;
                if kind > 0 {
                    f[5] += VALUE[kind];
                    let a = attackers(1 - c, sq);
                    if let Some(cheapest) = a.iter().position(|&x| x != 0) {
                        if VALUE[cheapest] < VALUE[kind] || attackers(c, sq).iter().all(|&x| x == 0) {
                            f[side] += 1;
                            f[2 + side] = f[2 + side].max(VALUE[kind]);
                        }
                    }
                }
                // Pinned: without it a slider behind it, on its line, sees the king.
                let without = occ & !(1u64 << sq);
                let e = &by[1 - c];
                let seen = |occ| {
                    (bitboard::bishop_attacks(king, occ) & (e[2] | e[4])) | (bitboard::rook_attacks(king, occ) & (e[3] | e[4]))
                };
                f[4] += (seen(without) & !seen(occ) != 0) as i32;
            }
        }
    }
    f
}

/// Frozen forecast of the damage left after quiescence: research/self-taught-1229/picker.md.
const DEFAULT_THRESHOLD: i32 = 1_292_400;
#[rustfmt::skip]
const WEIGHTS: [f64; 14] = [1.2663572, -0.076142786, 0.12880021, 0.096535013, 0.10896965, 0.20385111, -0.0059719272, 0.73484548, -0.18304041, -0.33991902, -1.7229934, 1.3882466, 0.057687879, -6.0799309];

/// Expected damage in hundredths of a point, from the position and the net's own value of it.
pub(crate) fn forecast(b: &Board, raw: i32) -> f64 {
    let f = features(b);
    let v = score(raw);
    let u = v * (1.0 - v);
    let flag = |x: bool| x as u8 as f64;
    let (h0, h1) = (flag(f[0] > 0), flag(f[1] > 0));
    let x = [
        1.0, f[0] as f64, f[1] as f64, f[2] as f64, f[3] as f64, f[4] as f64, f[5] as f64,
        h0, h1, h0 * h1, v, u, u * f[5] as f64, u * h0,
    ];
    x.iter().zip(WEIGHTS).map(|(a, w)| a * w).sum()
}

#[derive(Clone, Copy)]
struct Entry {
    picked: bool,
    searched: bool,
    answer: Option<i32>,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Counts {
    asked: u64,
    picked: u64,
    corrected: u64,
    searches: u64,
    distinct: u64,
    distinct_picked: u64,
    moved_cp: u64,
}

pub(crate) struct Aid {
    engine: HugeBox<EngineState>,
    memo: HashMap<u64, Entry>,
    ring: Vec<(u64, f64)>,
    at: usize,
    n: Counts,
}

fn mix(k: u64) -> u64 {
    let x = (k ^ (k >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^ (x >> 29)
}

#[inline(never)]
fn make(e: &EngineState) -> Box<Aid> {
    let mut h = HugeBox::new(e.helper_clone());
    h.hash_mb = 1;
    h.tt = TransTable::with_bytes(64 * 1024);
    h.syzygy = None;
    h.position_history.clear();
    Box::new(Aid { engine: h, memo: HashMap::new(), ring: Vec::new(), at: 0, n: Counts::default() })
}

/// The answer of a fresh search of `nodes` nodes. It depends on the position alone: empty tables, no
/// history of the game, move clock at 0. (The eval cache stays: it only repeats exact values.)
fn small_search(b: &mut Board, e: &mut EngineState, nodes: u64) -> Option<i32> {
    let clock = std::mem::replace(&mut b.halfmove_clock, 0);
    let mut moves = Vec::new();
    b.generate_legal_moves(false, &mut moves);
    let v = if moves.is_empty() {
        Some(0)
    } else {
        e.tt.clear();
        e.clear_search_tables();
        let on = ON.swap(0, Relaxed); // the small search itself is unaided
        let v = crate::search::plain_nodes(b, e, &mut moves, nodes);
        ON.store(on, Relaxed);
        v
    };
    b.halfmove_clock = clock;
    v
}

fn picks(b: &Board, raw: i32) -> bool {
    match PICK.load(Relaxed) {
        1 => forecast(b, raw) * 1e6 >= THRESHOLD.load(Relaxed) as f64,
        2 => {
            let mut p = [0u64; 2];
            for (sq, x) in b.squares.iter().enumerate() {
                if let Some(x) = x {
                    if x.kind == PieceType::Pawn {
                        p[(x.color == Color::Black) as usize] |= 1 << sq;
                    }
                }
            }
            (mix(mix(p[0]) ^ p[1].rotate_left(17)) >> 16) % 10_000 < RANDOM.load(Relaxed) as u64
        }
        _ => false,
    }
}

/// The static value to use at this node. `raw` is the net's own value, `se` today's (corrected, with the hash bound). Never in check.
#[inline(never)]
pub(crate) fn value(board: &mut Board, e: &mut EngineState, key: u64, raw: i32, se: i32) -> i32 {
    if PICK.load(Relaxed) == 0 {
        return se;
    }
    let mut a = e.aid.take().unwrap_or_else(|| make(e));
    if a.memo.len() > 3_000_000 {
        a.memo.clear();
    }
    a.n.asked += 1;
    let mut ent = match a.memo.get(&key) {
        Some(x) => *x,
        None => {
            let picked = picks(board, raw);
            a.n.distinct += 1;
            a.n.distinct_picked += picked as u64;
            Entry { picked, searched: false, answer: None }
        }
    };
    let mut out = se;
    if ent.picked {
        a.n.picked += 1;
        if !ent.searched {
            ent.answer = small_search(board, &mut a.engine, NODES.load(Relaxed) as u64);
            ent.searched = true;
            a.n.searches += 1;
            let n = DUMP.load(Relaxed) as u64;
            if n != 0 && (mix(key) >> 8) % n == 0 {
                println!("A {} {}", ent.answer.map_or("nan".into(), |v| v.to_string()), crate::tune::board_to_fen(board));
            }
        }
        if let Some(v) = ent.answer {
            let mut d = BLEND.load(Relaxed) as f64 / 100.0 * (score(v) - score(se));
            if SWAP.load(Relaxed) == 1 {
                // The correction of another place among the last 1,024; the first of a game has none.
                let own = (key, d);
                let start = (mix(key ^ 0x5555) % a.ring.len().max(1) as u64) as usize;
                let len = a.ring.len();
                d = (0..len).map(|i| a.ring[(start + i) % len]).find(|x| x.0 != key).map_or(0.0, |x| x.1);
                if len < 1024 {
                    a.ring.push(own);
                } else {
                    let i = a.at % 1024;
                    a.ring[i] = own;
                    a.at += 1;
                }
            }
            out = moved(se, d);
            a.n.corrected += 1;
            a.n.moved_cp += (out - se).unsigned_abs() as u64;
        }
    }
    a.memo.insert(key, ent);
    e.aid = Some(a);
    out
}

/// AidDump N: one asked place in N by position hash: "D kind depth beta raw static fen".
#[inline(never)]
pub(crate) fn dump(kind: char, board: &Board, key: u64, raw: i32, se: i32, depth: i32, beta: i32) {
    let n = DUMP.load(Relaxed) as u64;
    if n != 0 && (mix(key) >> 8) % n == 0 {
        println!("D {kind} {depth} {beta} {raw} {se} {}", crate::tune::board_to_fen(board));
    }
}

/// `places FILE A,B`: per line "beta static fen" prints
/// "L raw forecast features(6) quiescence-with-that-static A-node-value B-node-value".
pub(crate) fn places(args: &str, board: &mut Board, engine: &mut EngineState) {
    let (path, nodes) = args.split_once(' ').expect("places FILE NODES,NODES");
    let nodes: Vec<u64> = nodes.split(',').map(|x| x.parse().unwrap()).collect();
    let mut a = make(engine);
    let at = |x: Option<i32>| x.map_or("nan".to_string(), |v| v.to_string());
    for l in std::fs::read_to_string(path).unwrap().lines() {
        let mut p = l.splitn(3, ' ');
        let (beta, se): (i32, i32) = (p.next().unwrap().parse().unwrap(), p.next().unwrap().parse().unwrap());
        crate::uci::handle_position(&format!("position fen {}", p.next().unwrap()), board, engine);
        board.attach_nnue(engine.active_net());
        let key = crate::board_hash(board, &engine.zobrist);
        let raw = a.engine.eval_cache.eval(board, key);
        a.engine.tt.clear();
        a.engine.clear_search_tables();
        let q = crate::search::qvalue(board, &mut a.engine, key, beta, se);
        let f = features(board);
        print!("L {raw} {:.6} {} {} {} {} {} {} {q}", forecast(board, raw), f[0], f[1], f[2], f[3], f[4], f[5]);
        for &n in &nodes {
            print!(" {}", at(small_search(board, &mut a.engine, n)));
        }
        println!();
    }
}

/// After each `go`: the counts of this search, one line, to the file named by RUSTDUCK_AIDLOG.
pub(crate) fn report(e: &mut EngineState) {
    use std::io::Write;
    let Some(a) = e.aid.as_mut() else { return };
    let n = std::mem::take(&mut a.n);
    if let Some(path) = std::env::var_os("RUSTDUCK_AIDLOG") {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let l = format!("{} {} {} {} {} {} {} {}\n", e.last_search_nodes, n.asked, n.picked, n.corrected, n.searches, n.distinct, n.distinct_picked, n.moved_cp);
            let _ = f.write_all(l.as_bytes());
        }
    }
}
