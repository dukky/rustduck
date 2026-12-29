//! Ceiling test (tactical-rank-1229): a free small search replaces the static value at chosen nodes.
use crate::board_hash;
use crate::hugebox::HugeBox;
use crate::search::Search;
use crate::tt::TransTable;
use crate::{Board, EngineState};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

pub(crate) static ON: AtomicI32 = AtomicI32::new(0);
static NODES: AtomicI32 = AtomicI32::new(500);
static TAC: AtomicI32 = AtomicI32::new(0); // permille of tactical nodes
static QUIET: AtomicI32 = AtomicI32::new(0); // permille of quiet nodes
static SWAP: AtomicI32 = AtomicI32::new(0);
static BLEND: AtomicI32 = AtomicI32::new(100);
static QS: AtomicI32 = AtomicI32::new(0);
static STAT: AtomicI32 = AtomicI32::new(0);

pub(crate) fn set(name: &str, v: i32) -> bool {
    match name {
        "aidon" => &ON,
        "aidnodes" => &NODES,
        "aidtac" => &TAC,
        "aidquiet" => &QUIET,
        "aidswap" => &SWAP,
        "aidblend" => &BLEND,
        "aidqs" => &QS,
        "aidstat" => &STAT,
        _ => return false,
    }
    .store(v, Relaxed);
    true
}

pub(crate) const OPTIONS: &str = "option name AidOn type spin default 0 min 0 max 1
option name AidNodes type spin default 500 min 1 max 1000000
option name AidTac type spin default 0 min 0 max 1000
option name AidQuiet type spin default 0 min 0 max 1000
option name AidSwap type spin default 0 min 0 max 1
option name AidBlend type spin default 100 min 0 max 100
option name AidQs type spin default 0 min 0 max 1
option name AidStat type spin default 0 min 0 max 2";

pub(crate) struct Aid {
    engine: HugeBox<EngineState>,
    memo: HashMap<u64, (bool, Option<i32>)>,
    ring: Vec<i32>,
    seen: usize,
    // per kind (quiet, tactical): nodes met, nodes answered, searches, sum |delta|
    n: [[u64; 4]; 2],
    qn: [u64; 2],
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
    Box::new(Aid { engine: h, memo: HashMap::new(), ring: Vec::new(), seen: 0, n: [[0; 4]; 2], qn: [0; 2] })
}

fn small_search(b: &mut Board, e: &mut EngineState) -> Option<i32> {
    let mut moves = Vec::new();
    b.generate_legal_moves(false, &mut moves);
    if moves.is_empty() {
        return Some(0);
    }
    e.tt.clear();
    ON.store(0, Relaxed); // the small search itself is unaided
    let v = crate::search::plain_nodes(b, e, &mut moves, NODES.load(Relaxed) as u64);
    ON.store(1, Relaxed);
    v
}

/// The static value to use at this node (`se` = today's). Not called in check.
#[inline(never)]
pub(crate) fn value(board: &mut Board, e: &mut EngineState, key: u64, se: i32, depth: i32) -> i32 {
    let qs = depth <= 0;
    if (qs && QS.load(Relaxed) == 0) || depth > 5 {
        return se;
    }
    let mut a = e.aid.take().unwrap_or_else(|| make(e));
    if a.memo.len() > 3_000_000 {
        a.memo.clear();
    }
    let ent = a.memo.get(&key).copied();
    let (tac, mut v) = ent.unwrap_or_else(|| (crate::search::has_sound_noisy(board), None));
    let t = tac as usize;
    if qs { a.qn[t] += 1 } else { a.n[t][0] += 1 }
    let permille = if tac { TAC.load(Relaxed) } else { QUIET.load(Relaxed) };
    let mut out = se;
    if (mix(key) % 1000) < permille as u64 {
        if v.is_none() {
            v = small_search(board, &mut a.engine);
            a.n[t][2] += 1;
        }
        if let Some(v) = v {
            let d = v.clamp(-3000, 3000) - se;
            a.n[t][1] += 1;
            a.n[t][3] += d.unsigned_abs().min(1000) as u64;
            if SWAP.load(Relaxed) == 1 {
                let i = (mix(key ^ 0x5555) % 4096) as usize;
                if a.ring.len() == 4096 {
                    out = se + a.ring[i];
                }
                let s = a.seen % 4096;
                if a.ring.len() < 4096 { a.ring.push(d) } else { a.ring[s] = d }
                a.seen += 1;
            } else {
                out = se + d * BLEND.load(Relaxed) / 100;
            }
        }
    }
    if ent.is_none() || ent.unwrap().1 != v {
        a.memo.insert(key, (tac, v));
    }
    e.aid = Some(a);
    out
}

/// (tactical, best move of a small search is a capture or promotion, that search's score).
fn kind(board: &mut Board, a: &mut Aid) -> (bool, bool, i32) {
    let tac = crate::search::has_sound_noisy(board);
    let mut m = Vec::new();
    board.generate_legal_moves(false, &mut m);
    if m.is_empty() {
        return (tac, false, 0);
    }
    a.engine.tt.clear();
    ON.store(0, Relaxed);
    let v = crate::search::plain_nodes(board, &mut a.engine, &mut m, NODES.load(Relaxed) as u64);
    ON.store(1, Relaxed);
    let b = m[0]; // the last finished iteration's best move
    (tac, b.is_en_passant() || b.promotion().is_some() || board.squares[b.to() as usize].is_some(), v.unwrap_or(0))
}

/// Census (AidStat 2): one static value in 256, by position hash: "C depth pieces static static-beta tactical noisy-best search-score".
#[inline(never)]
pub(crate) fn census(board: &mut Board, e: &mut EngineState, key: u64, se: i32, depth: i32, beta: i32) {
    if STAT.load(Relaxed) != 2 || mix(key) % 256 != 0 {
        return;
    }
    let mut a = e.aid.take().unwrap_or_else(|| make(e));
    let (t, n, v) = kind(board, &mut a);
    println!("C {depth} {} {se} {} {} {} {v}", board.bb.occ_all().count_ones(), se - beta, t as u8, n as u8);
    e.aid = Some(a);
}

/// `censusf FILE`: the same for positions given as FEN, one a line: "F pieces static tactical noisy-best search-score".
pub(crate) fn censusf(path: &str, board: &mut Board, engine: &mut EngineState) {
    let mut a = make(engine);
    for l in std::fs::read_to_string(path).unwrap().lines() {
        crate::uci::handle_position(&format!("position fen {l}"), board, engine);
        board.attach_nnue(engine.active_net());
        if board.is_in_check(board.side_to_move) {
            println!("F check");
            continue;
        }
        let key = board_hash(board, &engine.zobrist);
        let se = engine.eval_cache.eval(board, key);
        let (t, n, v) = kind(board, &mut a);
        println!("F {} {se} {} {} {v}", board.bb.occ_all().count_ones(), t as u8, n as u8);
    }
}

pub(crate) fn report(e: &EngineState) {
    if STAT.load(Relaxed) == 1 {
        if let Some(a) = &e.aid {
            println!("info string aid quiet {:?} tactical {:?} qs {:?}", a.n[0], a.n[1], a.qn);
        }
    }
}

/// `childq FILE`: per line "id|position args|m:v ..." prints "id move:q" with q the quiescence
/// value of the position after the move, from the mover's side.
pub(crate) fn childq(path: &str, board: &mut Board, engine: &mut EngineState) {
    use std::io::Write;
    let text = std::fs::read_to_string(path).unwrap();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for l in text.lines() {
        let mut p = l.split('|');
        let (id, pos, mvs) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap());
        crate::uci::handle_position(&format!("position {pos}"), board, engine);
        board.attach_nnue(engine.active_net());
        let _ = write!(out, "{id}");
        for m in mvs.split_whitespace() {
            let m = m.split(':').next().unwrap();
            let mv = crate::movegen::parse_uci_move(board, m).unwrap();
            let undo = board.make_move(mv);
            engine.tt.clear();
            let key = board_hash(board, &engine.zobrist);
            let q = crate::search::qvalue(board, engine, key);
            board.undo_move(mv, undo);
            let _ = write!(out, " {m}:{}", -q);
        }
        let _ = writeln!(out);
    }
    let _ = Search::new(None);
}
