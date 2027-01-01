//! Research only (thresholds-0101), never merged: collects, while `datagen` plays its games, positions at which stand pat or
//! reverse futility really asked the net, each with the threshold it was held against, and labels them by a search of its own.
//!
//! `RUSTDUCK_THR=FILE,RATE,NODES[,NODES2,EVERY]` with one datagen thread: one asked position in RATE (by a hash of the position, so before anything
//! is known about it), labelled with NODES nodes; one in EVERY of these also with NODES2. A record (48 bytes): the trainer's 32 (score = the label, White's view, net units),
//! game u32, static i16, value the decision read less the static one's fading (the correction) i16, threshold i16, second label i16 (i16::MIN: none), kind u8 (0 stand pat, else depth), noisy u8, clock u8, ply u8.
use crate::hugebox::HugeBox;
use crate::tt::{Bound, TTEntry, TransTable};
use crate::{Board, Color, EngineState};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::io::Write;

const DIV: i32 = crate::eval::NNUE_EVAL_DIV;
/// Noisy positions (a sound capture is there) are kept one time in so many.
const NOISY: u64 = 6;

struct Pick {
    fen: String,
    raw: i32,
    corr: i32,
    thr: i32,
    kind: u8,
    noisy: u8,
    ply: u8,
    key: u64,
}

struct Thr {
    out: std::io::BufWriter<std::fs::File>,
    rate: u64,
    nodes: [u64; 2],
    every: u64,
    game: u32,
    seen: HashSet<u64>,
    picks: Vec<Pick>,
    engine: HugeBox<EngineState>,
    board: Board,
    n: u64,
}

thread_local! {
    pub(crate) static ON: Cell<bool> = const { Cell::new(false) };
    static T: RefCell<Option<Box<Thr>>> = const { RefCell::new(None) };
}

fn mix(k: u64) -> u64 {
    let x = (k ^ (k >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^ (x >> 29)
}

pub(crate) fn start(e: &EngineState) {
    let Ok(s) = crate::env_var("THR") else { return };
    let f: Vec<&str> = s.split(',').collect();
    let n = |i: usize, d: u64| f.get(i).map_or(d, |x: &&str| x.parse().unwrap());
    let mut h = HugeBox::new(e.helper_clone());
    h.hash_mb = 1;
    h.tt = TransTable::with_bytes(128 * 1024);
    h.clear_thread_tables();
    h.syzygy = None;
    let out = std::io::BufWriter::new(std::fs::File::create(f[0]).unwrap());
    T.with(|t| *t.borrow_mut() = Some(Box::new(Thr { out, rate: n(1, 1000), nodes: [n(2, 1000), n(3, 0)], every: n(4, 1), game: 0, seen: HashSet::new(), picks: Vec::new(), engine: h, board: Board::new(), n: 0 })));
}

pub(crate) fn game(g: u64) {
    T.with(|t| {
        if let Some(t) = t.borrow_mut().as_mut() {
            t.game = g as u32;
            t.seen.clear();
            t.engine.clear_thread_tables();
            t.out.flush().unwrap();
        }
    })
}

/// Collect from now on (true: a game's search) or not (an opening probe).
pub(crate) fn listen(on: bool) {
    ON.with(|o| o.set(on && T.with(|t| t.borrow().is_some())));
}

/// A place where the value `ce` (static, faded, corrected) is asked whether it reaches `thr`, before the answer is used.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn ask(board: &mut Board, key: u64, kind: i32, ply: usize, raw: i32, ce: i32, faded: i32, thr: i32, beta: i32, tt: Option<TTEntry>, tt_score: i32) {
    T.with(|t| {
        let mut t = t.borrow_mut();
        let t = t.as_mut().unwrap();
        let h = mix(key ^ 0x7154_1e5b);
        if h % t.rate != 0 || beta.abs() > 1200 || raw.abs() > 1500 {
            return;
        }
        // A bound in the hash table that settles the answer whatever the net says: not the net's decision.
        if let Some(e) = tt {
            let settled = match e.bound { Bound::Exact => true, Bound::Lower => tt_score >= thr, Bound::Upper => tt_score < thr };
            if settled {
                return;
            }
        }
        if !t.seen.insert(key) {
            return;
        }
        let noisy = crate::search::has_sound_noisy(board);
        if noisy && (h / t.rate) % NOISY != 0 {
            return;
        }
        t.picks.push(Pick { fen: crate::tune::board_to_fen(board), raw, corr: ce - faded, thr, kind: kind as u8, noisy: noisy as u8, ply: ply.min(255) as u8, key: h });
    })
}

fn rec(b: &Board, white_score: i32) -> [u8; 32] {
    let mut r = [0u8; 32];
    let (mut occ, mut n) = (0u64, 0);
    for (s, p) in b.squares.iter().enumerate() {
        let Some(p) = p else { continue };
        occ |= 1 << s;
        let nib = p.kind as u8 | (p.color as u8) << 3;
        r[8 + n / 2] |= nib << (4 * (n & 1));
        n += 1;
    }
    r[..8].copy_from_slice(&occ.to_le_bytes());
    r[24..26].copy_from_slice(&(white_score as i16).to_le_bytes());
    r[26] = 1;
    r[27] = (b.side_to_move == Color::Black) as u8;
    r
}

/// Labels what the last search left.
pub(crate) fn label() {
    T.with(|t| {
        let mut t = t.borrow_mut();
        let Some(t) = t.as_mut() else { return };
        let div = t.engine.search_params.rule50_div;
        for p in std::mem::take(&mut t.picks) {
            crate::uci::handle_position(&format!("position fen {}", p.fen), &mut t.board, &mut t.engine);
            t.board.attach_nnue(t.engine.active_net());
            let clock = (t.board.halfmove_clock as i32).min(100);
            let mut v = [i32::MIN; 2];
            for i in 0..2 {
                if t.nodes[i] == 0 || i == 1 && (p.key / t.rate / NOISY) % t.every != 0 {
                    continue;
                }
                let mut moves = Vec::new();
                t.board.generate_legal_moves(false, &mut moves);
                t.engine.tt.clear();
                v[i] = if moves.is_empty() { 0 } else { crate::search::plain_nodes(&mut t.board, &mut t.engine, &mut moves, t.nodes[i]).unwrap_or(i32::MIN) };
            }
            if v[0] == i32::MIN || v[0].abs() > 5000 {
                continue;
            }
            // Everything in net units with the fading of the fifty-move count taken out.
            let up = |x: i32| (x * DIV * div / (div - clock)).clamp(-32000, 32000);
            let s = up(v[0]);
            let r = rec(&t.board, if t.board.side_to_move == Color::White { s } else { -s });
            t.out.write_all(&r).unwrap();
            t.out.write_all(&t.game.to_le_bytes()).unwrap();
            let second = if v[1] == i32::MIN || v[1].abs() > 5000 { i16::MIN as i32 } else { up(v[1]) };
            for x in [p.raw * DIV, up(p.corr), up(p.thr), second] {
                t.out.write_all(&(x as i16).to_le_bytes()).unwrap();
            }
            t.out.write_all(&[p.kind, p.noisy, clock as u8, p.ply]).unwrap();
            t.n += 1;
        }
    })
}
