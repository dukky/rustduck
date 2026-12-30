//! Research only (value-ceiling-1230), never merged: a free small search replaces the value at stand pat and at reverse
//! futility nodes (ceiling test), and a log of those nodes with everything known there (shadow correction tables included).
use crate::board_hash;
use crate::hugebox::HugeBox;
use crate::search::{CorrIdx, Search};
use crate::tt::{Bound, TTEntry, TransTable};
use crate::{Board, EngineState, Move};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

pub(crate) static ON: AtomicI32 = AtomicI32::new(0);
static NODES: AtomicI32 = AtomicI32::new(200);
static BLEND: AtomicI32 = AtomicI32::new(100);
static QS: AtomicI32 = AtomicI32::new(1);
static RFP: AtomicI32 = AtomicI32::new(1);
static NEAR: AtomicI32 = AtomicI32::new(0);
static FAR: AtomicI32 = AtomicI32::new(0);
static KIND: AtomicI32 = AtomicI32::new(0);
static SIDE: AtomicI32 = AtomicI32::new(0);
static SWAP: AtomicI32 = AtomicI32::new(0);
static STAT: AtomicI32 = AtomicI32::new(0);
static DUMP: AtomicI32 = AtomicI32::new(0);

pub(crate) fn set(name: &str, v: i32) -> bool {
    match name {
        "aidon" => &ON,
        "aidnodes" => &NODES,
        "aidblend" => &BLEND,
        "aidqs" => &QS,
        "aidrfp" => &RFP,
        "aidnear" => &NEAR,
        "aidfar" => &FAR,
        "aidkind" => &KIND,
        "aidside" => &SIDE,
        "aidswap" => &SWAP,
        "aidstat" => &STAT,
        "aiddump" => &DUMP,
        _ => return false,
    }
    .store(v, Relaxed);
    true
}

/// Near: only values within so many centipawns of the threshold (Far: only those further away). Kind: 1 quiet nodes only, 2 tactical only.
/// Side: 1 only where today's value cuts and the better one does not, 2 the reverse, 3 both cut, 4 neither. Swap: the difference of another node (control).
pub(crate) const OPTIONS: &str = "option name AidOn type spin default 0 min 0 max 1
option name AidNodes type spin default 200 min 1 max 1000000
option name AidBlend type spin default 100 min 0 max 100
option name AidQs type spin default 1 min 0 max 1
option name AidRfp type spin default 1 min 0 max 1
option name AidNear type spin default 0 min 0 max 10000
option name AidFar type spin default 0 min 0 max 10000
option name AidKind type spin default 0 min 0 max 2
option name AidSide type spin default 0 min 0 max 4
option name AidSwap type spin default 0 min 0 max 1
option name AidStat type spin default 0 min 0 max 1
option name AidDump type spin default 0 min 0 max 100000000";

pub(crate) struct Aid {
    engine: HugeBox<EngineState>,
    memo: HashMap<u64, i32>,
    ring: Vec<i32>,
    seen: usize,
    // quiescence, reverse futility: nodes met, nodes answered, searches, value changed side
    n: [[u64; 4]; 2],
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
    h.clear_thread_tables();
    h.syzygy = None;
    Box::new(Aid { engine: h, memo: HashMap::new(), ring: Vec::new(), seen: 0, n: [[0; 4]; 2] })
}

fn small_search(b: &mut Board, e: &mut EngineState, nodes: u64) -> Option<i32> {
    let mut moves = Vec::new();
    b.generate_legal_moves(false, &mut moves);
    if moves.is_empty() {
        return Some(0);
    }
    e.tt.clear();
    let on = ON.swap(0, Relaxed); // the small search itself is unaided and not logged
    let d = DUMP.swap(0, Relaxed);
    let v = crate::search::plain_nodes(b, e, &mut moves, nodes);
    ON.store(on, Relaxed);
    DUMP.store(d, Relaxed);
    v
}

/// The value to use at this node (`se` = today's; it cuts at `thr`). Not called in check.
#[inline(never)]
pub(crate) fn value(board: &mut Board, e: &mut EngineState, key: u64, se: i32, thr: i32, qs: bool) -> i32 {
    if (if qs { &QS } else { &RFP }).load(Relaxed) == 0 {
        return se;
    }
    let mut a = e.aid.take().unwrap_or_else(|| make(e));
    let out = answer(&mut a, board, key, se, thr, !qs as usize);
    e.aid = Some(a);
    out
}

fn answer(a: &mut Aid, board: &mut Board, key: u64, se: i32, thr: i32, w: usize) -> i32 {
    a.n[w][0] += 1;
    let (near, far, kind, dist) = (NEAR.load(Relaxed), FAR.load(Relaxed), KIND.load(Relaxed), (se - thr).abs());
    if near != 0 && dist > near || far != 0 && dist <= far {
        return se;
    }
    if kind != 0 && crate::search::has_sound_noisy(board) != (kind == 2) {
        return se;
    }
    let v = match a.memo.get(&key) {
        Some(&v) => v,
        None => {
            if a.memo.len() > 4_000_000 {
                a.memo.clear();
            }
            let Some(v) = small_search(board, &mut a.engine, NODES.load(Relaxed) as u64) else { return se };
            a.n[w][2] += 1;
            a.memo.insert(key, v);
            v
        }
    };
    let mut d = v.clamp(-3000, 3000) - se;
    if SWAP.load(Relaxed) == 1 {
        let i = (mix(key ^ 0x5555) % 4096) as usize;
        let o = if a.ring.len() == 4096 { a.ring[i] } else { 0 };
        let s = a.seen % 4096;
        if a.ring.len() < 4096 { a.ring.push(d) } else { a.ring[s] = d }
        a.seen += 1;
        d = o;
    }
    let out = se + d * BLEND.load(Relaxed) / 100;
    match SIDE.load(Relaxed) {
        1 if !(se >= thr && out < thr) => return se,
        2 if !(se < thr && out >= thr) => return se,
        3 if !(se >= thr && out >= thr) => return se, // cut either way: only the score handed back
        4 if !(se < thr && out < thr) => return se,
        _ => {}
    }
    a.n[w][1] += 1;
    a.n[w][3] += ((se >= thr) != (out >= thr)) as u64;
    out
}

pub(crate) fn report(e: &EngineState) {
    if STAT.load(Relaxed) == 1 {
        if let Some(a) = &e.aid {
            println!("info string aid met answered searched flipped: qs {:?} rfp {:?}", a.n[0], a.n[1]);
        }
    }
}

// ---- the log ----

pub(crate) fn dumping() -> bool {
    DUMP.load(Relaxed) != 0
}

const PLY: usize = 256;
const NONE: i32 = 99_999;
const TABLES: usize = 16;
const BITS: u32 = 20;
struct Log {
    out: std::io::BufWriter<std::fs::File>,
    /// [table][stm][slot], learnt as the engine's own tables are, never used by the search
    t: Vec<i16>,
    mv: [u16; PLY],     // piece and square of the move that led to each ply
    ce: [i32; PLY],     // corrected value; NONE in check
    se: [i32; PLY],     // and tightened by the hash bound
    d: [i32; PLY],      // depth of that hash entry
    sib: [(i32, i32); PLY], // residual and depth of the last finished node at this ply under the same parent
    unc: [(i32, i32); PLY], // the same whatever its parent
}
thread_local!(static LOG: RefCell<Option<Box<Log>>> = const { RefCell::new(None) });

fn with(f: impl FnOnce(&mut Log)) {
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let l = l.get_or_insert_with(|| {
            let p = crate::env_var("DUMP").expect("RUSTDUCK_DUMP");
            Box::new(Log {
                out: std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap()),
                t: vec![0; TABLES * 2 << BITS],
                mv: [0; PLY], ce: [NONE; PLY], se: [NONE; PLY], d: [-1; PLY], sib: [(0, 0); PLY], unc: [(0, 0); PLY],
            })
        });
        f(l)
    })
}

/// A new game (every root here): forget everything learnt.
pub(crate) fn forget() {
    if dumping() {
        with(|l| {
            l.t.fill(0);
            l.sib = [(0, 0); PLY];
            l.unc = [(0, 0); PLY];
            writeln!(l.out, "#").unwrap(); // the end of a root
            l.out.flush().unwrap();
        })
    }
}

fn moved(board: &Board, mv: Option<Move>) -> u16 {
    mv.and_then(|m| board.squares[m.to() as usize].map(|p| (crate::tt::piece_index(p) * 64 + m.to() as usize) as u16 + 1)).unwrap_or(0)
}

/// Pieces of the side to move / of the other attacked by a lesser piece.
fn hanging(board: &Board) -> (u64, u64) {
    let f = |us: crate::Color| {
        let m = crate::search::threat_maps_of(board, us.opposite());
        let p = &board.bb.pieces[crate::color_index(us)];
        ((p[1] | p[2]) & m.pawn) | (p[3] & m.minor) | (p[4] & m.rook)
    };
    (f(board.side_to_move), f(board.side_to_move.opposite()))
}

fn slots(board: &Board, key: u64, m1: u16, m2: u16) -> [usize; TABLES] {
    let p = &board.bb.pieces;
    let us = crate::color_index(board.side_to_move);
    let h = |salt: u64, bs: &[u64]| {
        let mut x = salt.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        for &b in bs {
            x = (x ^ b ^ (b >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            x ^= x >> 32;
        }
        x.wrapping_mul(0xA24B_AED4_963E_E407)
    };
    let np = |c: usize| h(7 + (c != us) as u64, &p[c][1..6]);
    let pawn = h(1, &[p[0][0], p[1][0]]);
    let (own, opp) = (np(us), np(1 - us));
    let (a, b) = hanging(board);
    let mut mat = [0u64; 12];
    for c in 0..2 {
        for k in 0..6 {
            mat[c * 6 + k] = p[c][k].count_ones() as u64;
        }
    }
    let k = [
        pawn, own, opp,
        h(2, &[m2 as u64]), h(3, &[m1 as u64, m2 as u64]), h(4, &[a, b]), h(5, &mat), h(6, &[p[0][0], p[1][0], p[0][5], p[1][5]]),
        mix(key), pawn, own, opp, h(9, &[m1 as u64]), pawn, own, opp,
    ];
    let mut s = [0; TABLES];
    for i in 0..TABLES {
        s[i] = ((i * 2 + us) << BITS) + (k[i] >> (64 - BITS)) as usize;
    }
    s
}

/// Called at every node outside check that has a value, before any decision (and in check with NONE).
pub(crate) fn enter(board: &Board, ply: usize, prev: Option<Move>, ce: i32, se: i32, tt: Option<TTEntry>) {
    with(|l| {
        l.mv[ply] = moved(board, prev);
        l.ce[ply] = ce;
        l.se[ply] = se;
        l.d[ply] = tt.map_or(-1, |e| e.depth as i32);
        l.sib[ply + 1] = (0, 0);
    })
}

/// A finished node: `main` = the engine's own tables learn from it too; `qs` = it was a quiescence node.
#[allow(clippy::too_many_arguments)]
pub(crate) fn learn(board: &Board, key: u64, ply: usize, depth: i32, best: i32, ce: i32, bound: Bound, quiet: bool, qs: bool) {
    if best.abs() > 20_000 || matches!(bound, Bound::Lower if best <= ce) || matches!(bound, Bound::Upper if best >= ce) {
        return;
    }
    with(|l| {
        let r = best - ce;
        l.sib[ply] = (r, depth + 1);
        l.unc[ply] = (r, depth + 1);
        let s = slots(board, key, l.mv[ply], if ply > 0 { l.mv[ply - 1] } else { 0 });
        let b = (r * depth.max(1) / 5).clamp(-276, 276);
        for i in 0..TABLES {
            let on = match i { 0..=8 => quiet && !qs, 9..=12 => !qs, _ => qs };
            if on {
                let e = &mut l.t[s[i]];
                let v = *e as i32;
                *e = (v + b - v * b.abs() / 1105).clamp(-1105, 1105) as i16;
            }
        }
    })
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn dump(board: &mut Board, e: &EngineState, key: u64, kind: char, depth: i32, ply: usize, alpha: i32, beta: i32, thr: i32, raw: Option<i32>, ce: i32, se: i32, tt: Option<TTEntry>, idx: Option<CorrIdx>, improving: bool) {
    if mix(key ^ 0x77) % DUMP.load(Relaxed) as u64 != 0 {
        return;
    }
    let noisy = crate::search::has_sound_noisy(board) as u8;
    let (a, b) = hanging(board);
    let own = e.corr.entries(&idx.unwrap());
    let fen = crate::tune::board_to_fen(board);
    with(|l| {
        let (tb, td, ts) = tt.map_or((0, -1, 0), |t| (match t.bound { Bound::Lower => 1, Bound::Upper => 2, Bound::Exact => 3 }, t.depth as i32, t.score));
        let _ = write!(l.out, "{kind} {depth} {ply} {alpha} {beta} {thr} {} {ce} {se} {tb} {td} {ts} {} {} {} {noisy} {} {}", raw.unwrap(), board.halfmove_clock, board.bb.occ_all().count_ones(), improving as u8, a.count_ones(), b.count_ones());
        for x in own {
            let _ = write!(l.out, " {x}");
        }
        let s = slots(board, key, l.mv[ply], if ply > 0 { l.mv[ply - 1] } else { 0 });
        for i in s {
            let _ = write!(l.out, " {}", l.t[i]);
        }
        for q in 1..=4 {
            let (c, s, d) = if ply >= q { (l.ce[ply - q], l.se[ply - q], l.d[ply - q]) } else { (NONE, NONE, -1) };
            let _ = write!(l.out, " {c} {s} {d}");
        }
        let _ = writeln!(l.out, " {} {} {} {} {} | {fen}", l.sib[ply].0, l.sib[ply].1, l.unc[ply].0, l.unc[ply].1, (l.mv[ply] == 0) as u8);
    })
}

/// `labelf FILE NODES`: for each FEN a line "L static quiescence search": plain value of the net, quiescence value with empty tables, score of a search of NODES nodes.
pub(crate) fn labelf(args: &str, board: &mut Board, engine: &mut EngineState) {
    let (path, n) = args.split_once(' ').unwrap();
    let n = n.trim().parse().unwrap();
    let mut a = make(engine);
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for l in std::fs::read_to_string(path).unwrap().lines() {
        crate::uci::handle_position(&format!("position fen {l}"), board, engine);
        board.attach_nnue(engine.active_net());
        let key = board_hash(board, &engine.zobrist);
        let raw = engine.eval_cache.eval(board, key);
        a.engine.clear_thread_tables();
        a.engine.tt.clear();
        let q = crate::search::qvalue(board, &mut a.engine, key);
        a.engine.clear_thread_tables();
        let v = small_search(board, &mut a.engine, n);
        let _ = writeln!(out, "L {raw} {q} {}", v.map_or("nan".into(), |v| v.to_string()));
    }
    let _ = Search::new(None);
}
