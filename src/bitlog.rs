//! Research only (bet-bitboards-1231), never merged: a log of decisions inside the search with their truth, found by a private engine state.
//! Record: kind u8, side to move u8, items u8, 0 | root u32 | 12 boards u64 | previous move u16, clock u16 | 24 i16 | items x 12 i16.
use super::*;
use crate::hugebox::HugeBox;
use std::cell::{Cell, RefCell};
use std::io::Write;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static LOG: RefCell<Option<Box<Log>>> = const { RefCell::new(None) };
    /// The next position comes from the dense sample of quiet nodes just under beta.
    pub(super) static DENSE: Cell<bool> = const { Cell::new(false) };
    /// How the last finished node ended: 0 move loop, 1 reverse futility, 2 null move, 3 razoring, 4 hash.
    pub(super) static EXIT: Cell<u8> = const { Cell::new(0) };
}
struct Log { out: std::io::BufWriter<std::fs::File>, eng: HugeBox<EngineState>, root: u32, cost: u64 }
fn spent() -> u64 { LOG.with_borrow(|l| l.as_ref().unwrap().cost) }

pub(super) fn on() -> bool { ON.get() }
fn mix(k: u64) -> u64 { let x = (k ^ (k >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15); x ^ (x >> 29) }
pub(super) fn pick(key: u64, salt: u64, one_in: u64) -> bool { ON.get() && mix(key ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93)) % one_in == 0 }
fn c(x: i32) -> i16 { x.clamp(-32000, 32000) as i16 }

/// `bitlog FILE FIRST_ROOT`; every `ucinewgame` afterwards is the next root.
pub(crate) fn open(args: &str, e: &EngineState) {
    let (p, r) = args.trim().split_once(' ').unwrap();
    let mut h = HugeBox::new(e.helper_clone());
    h.hash_mb = 2;
    h.tt = crate::tt::TransTable::new(2);
    h.syzygy = None;
    h.clear_thread_tables();
    let out = std::io::BufWriter::with_capacity(1 << 20, std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap());
    LOG.set(Some(Box::new(Log { out, eng: h, root: r.parse::<u32>().unwrap().wrapping_sub(1), cost: 0 })));
    ON.set(true);
}
pub(crate) fn new_root() {
    LOG.with_borrow_mut(|l| if let Some(l) = l { l.root = l.root.wrapping_add(1); l.eng.tt.clear(); l.eng.clear_thread_tables(); l.out.flush().unwrap() })
}
pub(crate) fn report() { LOG.with_borrow(|l| if let Some(l) = l { println!("info string bitlog root {} helper nodes {}", l.root, l.cost) }) }

fn write(kind: u8, b: &Board, prev: Option<Move>, x: &[i32], items: &[[i16; 12]]) {
    LOG.with_borrow_mut(|l| {
        let l = l.as_mut().unwrap();
        let mut v: Vec<u8> = vec![kind, color_index(b.side_to_move) as u8, items.len() as u8, 0];
        v.extend(l.root.to_le_bytes());
        for p in b.bb.pieces.iter().flatten() { v.extend(p.to_le_bytes()) }
        v.extend(prev.map_or(0, |m| m.raw()).to_le_bytes());
        v.extend((b.halfmove_clock as u16).to_le_bytes());
        for i in 0..24 { v.extend(c(x.get(i).copied().unwrap_or(0)).to_le_bytes()) }
        for i in items { for y in i { v.extend(y.to_le_bytes()) } }
        l.out.write_all(&v).unwrap();
    })
}

fn with<R>(f: impl FnOnce(&mut EngineState) -> (R, u64)) -> R {
    let mut l = LOG.take().unwrap();
    ON.set(false);
    let (r, n) = f(&mut l.eng);
    l.cost += n;
    ON.set(true);
    LOG.set(Some(l));
    r
}

/// A private null-window search of the present node; None if it needs more than `cap` nodes.
#[allow(clippy::too_many_arguments)]
fn ask(b: &mut Board, depth: i32, alpha: i32, ply: usize, rep: &mut Vec<u64>, key: u64, prev: Option<Move>, null: bool, cut: bool, cap: u64) -> Option<i32> {
    with(|e| {
        let mut s = Search::new(None);
        s.node_limit = cap;
        let v = negamax(b, depth, alpha, alpha + 1, ply, &mut s, e, rep, key, prev, null, None, cut);
        ((!s.stop).then_some(v), s.nodes)
    })
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn quiets(b: &mut Board, depth: i32, alpha: i32, ply: usize, se: i32, search: &Search, e: &mut EngineState, rep: &mut Vec<u64>, key: u64, prev: Option<Move>, cut: bool, improving: bool, tt: Option<Move>, idx: usize, maps: &ThreatMaps, threats: u64, killers: &[Option<Move>; 2], counter: Option<Move>, tt_pv: bool) {
    let mut moves = Vec::new();
    b.generate_legal_moves(false, &mut moves);
    moves.retain(|&m| !is_tactical_move(b, m) && Some(m) != tt);
    let bonus = e.search_params.threat_escape_bonus;
    let hung = threatened_pieces(b, maps, bonus);
    let (side, slot) = (b.side_to_move, pawn_slot(b));
    let ci = CheckInfo::new(b);
    let mut items = Vec::new();
    for &m in moves.iter().take(120) {
        let (h, ch, ph) = (history_score(&e.history, side, threats, m), continuation_history_score(e, b, prev, m), pawn_history_score(e, b, slot, m));
        let k = if Some(m) == killers[0] { 3 } else if Some(m) == counter { 2 } else if Some(m) == killers[1] { 1 } else { 0 };
        let (esc, see, chk) = (threat_escape_bonus(b, maps, hung, m, bonus), see(b, m), ci.gives_check(b, m));
        let u = b.make_move(m);
        let ck = child_hash(key, b, m, u, &e.zobrist);
        rep.push(ck);
        let child = if chk { se } else { -e.eval_cache.eval(b, ck) };
        let c0 = spent();
        let v = ask(b, depth - 1, -alpha - 1, ply + 1, rep, ck, Some(m), true, false, 40_000).map(|v| -v);
        let cost = ((spent() - c0).max(1) as f64).ln() * 1000.0;
        let far = match v { Some(v) if v > alpha => ask(b, depth - 1, -alpha - 50, ply + 1, rep, ck, Some(m), true, false, 40_000).map_or(2, |v| (-v >= alpha + 50) as i32), Some(_) => 0, None => 2 };
        rep.pop();
        b.undo_move(m, u);
        items.push([m.raw() as i16, c(h), c(ch), c(ph), k, chk as i16, c(see), (esc != 0) as i16, c(child - alpha), v.map_or(2, |v| (v > alpha) as i16), far as i16, cost as i16]);
    }
    let p2 = if ply >= 2 { search.static_evals[ply - 2] } else { NO_EVAL };
    write(b'M', b, prev, &[depth, alpha, se, cut as i32, improving as i32, idx as i32, ply as i32, tt.is_some() as i32, p2, bonus, tt_pv as i32, b.en_passant.map_or(64, |s| s as i32)], &items);
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn value(b: &mut Board, depth: i32, alpha: i32, beta: i32, thr: i32, ply: usize, se: i32, ce: i32, raw: i32, search: &Search, prev: Option<Move>, improving: bool, tt: Option<crate::tt::TTEntry>) {
    let mut m = Vec::new();
    b.generate_legal_moves(true, &mut m);
    let noisy = m.iter().any(|&m| see_ge(b, m, 0));
    b.generate_legal_moves(false, &mut m);
    if m.is_empty() { return }
    let key_moves = &mut m;
    let (q, t) = with(|e| {
        let key = board_hash(b, &e.zobrist);
        let mut s = Search::new(None);
        let q = quiescence(b, -INF, INF, &mut s, e, &mut vec![key], key, 0, None, None);
        let (t, _, n) = plain(b, e, key_moves, 2000);
        ((q, t), s.nodes + n)
    });
    let hand = { let mut c = b.clone(); c.attach_nnue(None); crate::eval::eval_for_side(&c) };
    let up = |k: usize| if ply >= k { search.static_evals[ply - k] } else { NO_EVAL };
    write(b'V', b, prev, &[depth, alpha, beta, thr, se, ce, raw, up(1), up(2), improving as i32, q, t, noisy as i32, tt.map_or(-1, |e| e.depth as i32), ply as i32, hand, DENSE.replace(false) as i32], &[]);
}

pub(super) fn noisy(b: &mut Board) -> bool { let mut m = Vec::new(); b.generate_legal_moves(true, &mut m); m.iter().any(|&m| see_ge(b, m, 0)) }

/// Deepest finished iteration within `nodes` nodes.
fn plain(b: &mut Board, e: &mut EngineState, moves: &mut Vec<Move>, nodes: u64) -> (i32, Option<Move>, u64) {
    let key = board_hash(b, &e.zobrist);
    let mut s = Search::new(None);
    s.node_limit = nodes;
    let mut rep = vec![key];
    let mut last = (0, None);
    for d in 1..60 {
        let (score, mv, done) = search_root(b, d, -INF, INF, key, &mut s, e, moves, &mut rep);
        if !done { break }
        last = (score, mv);
        if let Some(i) = mv.and_then(|m| moves.iter().position(|x| *x == m)) { moves[..=i].rotate_right(1) }
    }
    (last.0, last.1, s.nodes)
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn verdict(b: &mut Board, depth: i32, alpha: i32, ply: usize, search: &Search, rep: &mut Vec<u64>, key: u64, prev: Option<Move>, cut: bool, got: i32, exit: u8) {
    let se = search.static_evals[ply];
    let null = exit != 2;
    let Some(t) = ask(b, depth + if null { 2 } else { 0 }, alpha, ply, rep, key, prev, null, cut, 100_000) else { return };
    let up = |k: usize| if ply >= k { search.static_evals[ply - k] } else { NO_EVAL };
    write(b'N', b, prev, &[depth, alpha, got, exit as i32, se, up(1), up(2), cut as i32, t, ply as i32], &[]);
}

/// Captures made at one quiescence node.
pub(super) fn captures(b: &Board, prev: Option<Move>, se: i32, alpha: i32, beta: i32, ply: usize, items: &[[i16; 12]]) {
    if !items.is_empty() { write(b'C', b, prev, &[0, alpha, beta, se, ply as i32], items) }
}
pub(super) fn item(e: &EngineState, b: &Board, m: Move, alpha: i32, score: i32) -> [i16; 12] {
    [m.raw() as i16, c(capture_history_score(e, b.side_to_move, b, m)), c(see(b, m)), c(alpha), c(score), (score > alpha) as i16, 0, 0, 0, 0, 0, 0]
}

/// `policyf FENS NODES`: every position's legal moves and the one a search of NODES nodes likes best.
pub(crate) fn policyf(args: &str, b: &mut Board, engine: &mut EngineState) {
    let (f, n) = args.trim().split_once(' ').unwrap();
    for l in std::fs::read_to_string(f).unwrap().lines() {
        new_root();
        crate::uci::handle_position(&format!("position fen {l}"), b, engine);
        b.attach_nnue(engine.active_net());
        let mut m = Vec::new();
        b.generate_legal_moves(false, &mut m);
        if m.len() < 2 || m.len() > 120 { continue }
        let all = m.clone();
        let (s, best) = with(|e| { let (s, mv, n) = plain(b, e, &mut m, n.parse().unwrap()); ((s, mv), n) });
        let ci = CheckInfo::new(b);
        let items: Vec<_> = all.iter().map(|&m| [m.raw() as i16, 0, 0, 0, 0, ci.gives_check(b, m) as i16, c(see(b, m)), is_tactical_move(b, m) as i16, 0, (Some(m) == best) as i16, 0, 0]).collect();
        write(b'P', b, None, &[0, 0, s], &items);
    }
    new_root();
    println!("policyf done");
}
