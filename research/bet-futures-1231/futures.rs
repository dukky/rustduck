//! Paired futures (research, never merged): two plausible moves of a root, what
//! happens to every piece after each, and what searches of several sizes say.
//!
//! `futures <out> <games> <threads> <seed> <first_game> <roots a game> <deep|cheap> [fens]`
//!
//! writes `<out>.rec` (one `REC`-byte record a child, two children a root, A
//! first), `<out>.x` (what the net's head reads of each child, 1,024 bytes)
//! and, for `deep`, `<out>.fen`. The layout of a record is `rec.py`'s dtype.

use super::*;
use crate::bitboard::{bishop_attacks, rook_attacks, BETWEEN};
use crate::datagen::{board_to_fen, insufficient_material, next_rand, push_history, random_opening, splitmix64, threefold, OPENING_PROBE_NODES};
use crate::search::{research_quiet, research_see, LAST_SEARCH_SCORE, QUIET_SEARCH};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Nodes: a game's move; choosing the two moves (each); each of the four
/// searches along a line; the same total in one search; the deep value; the
/// one search of a cheap pair's child and what extends its line.
const GAME: u64 = 1_000;
const PICK: u64 = 2_000;
const STEP: u64 = 10_000;
const LONG: u64 = 40_000;
const DEEP: u64 = 100_000;
const CHEAP: u64 = 5_000;
const EXTEND: u64 = 1_000;
/// A pair is kept if the second move's score is at most this much below the first, and the first is no wider than that.
const GAP: i32 = 150;
const WIDE: i32 = 700;

const REC: usize = 64 + 64 + 128 + 128;

struct Lab {
    small: crate::hugebox::HugeBox<EngineState>,
    big: crate::hugebox::HugeBox<EngineState>,
    /// Only quiescence and the net's own value: it never learns from a search, so it needs no clearing.
    still: crate::hugebox::HugeBox<EngineState>,
    /// The net's tables of the last board, used again.
    spare: Option<Box<crate::nnue::NnueState>>,
}

/// A fresh search: (score of the side to move, best move). No legal move: mated or 0.
fn fresh(e: &mut EngineState, b: &mut Board, nodes: u64, but: Option<Move>, clear: bool) -> (i32, Option<Move>) {
    let mut moves = Vec::new();
    b.generate_legal_moves(false, &mut moves);
    if moves.is_empty() {
        return (if b.is_in_check(b.side_to_move) { -MATE_SCORE } else { 0 }, None);
    }
    if clear {
        e.clear_for_new_game();
    }
    e.position_history.clear();
    push_history(b, e);
    let mut cmd = format!("go nodes {nodes}");
    if let Some(no) = but {
        cmd.push_str(" searchmoves");
        moves.iter().filter(|&&m| m != no).for_each(|&m| {
            cmd.push(' ');
            cmd.push_str(&move_to_uci(m));
        });
    }
    let mv = handle_go(&cmd, b, e).and_then(|u| parse_uci_move(b, &u));
    (LAST_SEARCH_SCORE.with(|s| s.get()), mv)
}

/// The pieces a child started with, followed by identity.
#[derive(Clone)]
struct Track {
    /// Which piece stands on a square now (its square in the child), or 64.
    who: [u8; 64],
}

struct Facts {
    guards: [u64; 64], // by square in the child: identities of own pieces that attack the piece
    line: u64,         // identities of sliders on a line to the enemy king with at most one piece between
    passed: u64,       // identities of passed pawns
    alive: u64,
}

fn aimed(b: &Board, s: usize, p: Piece) -> bool {
    let Some(k) = b.king_square(p.color.opposite()) else { return false };
    let k = k as usize;
    let on = match p.kind {
        PieceType::Bishop => bishop_attacks(k, 0) >> s & 1 != 0,
        PieceType::Rook => rook_attacks(k, 0) >> s & 1 != 0,
        PieceType::Queen => (bishop_attacks(k, 0) | rook_attacks(k, 0)) >> s & 1 != 0,
        _ => false,
    };
    on && (BETWEEN[s][k] & b.bb.occ_all() & !(1u64 << s | 1u64 << k)).count_ones() <= 1
}

fn is_passed(b: &Board, s: usize, p: Piece) -> bool {
    if p.kind != PieceType::Pawn {
        return false;
    }
    let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    let mut foes = b.bb.pieces[color_index(p.color.opposite())][0];
    while foes != 0 {
        let e = foes.trailing_zeros() as i32;
        foes &= foes - 1;
        let ahead = if p.color == Color::White { e / 8 > r } else { e / 8 < r };
        if (e % 8 - f).abs() <= 1 && ahead {
            return false;
        }
    }
    true
}

impl Track {
    fn new(b: &Board) -> Self {
        let mut who = [64; 64];
        (0..64).filter(|&s| b.squares[s].is_some()).for_each(|s| who[s] = s as u8);
        Self { who }
    }

    /// Before the move is made on `b`.
    fn follow(&mut self, b: &Board, mv: Move) {
        let (from, to) = (mv.from() as usize, mv.to() as usize);
        if mv.is_en_passant() {
            self.who[from / 8 * 8 + to % 8] = 64;
        }
        if mv.is_castle() {
            let (rf, rt) = if to > from { (from / 8 * 8 + 7, to - 1) } else { (from / 8 * 8, to + 1) };
            debug_assert!(b.squares[rf].is_some_and(|p| p.kind == PieceType::Rook));
            self.who[rt] = self.who[rf];
            self.who[rf] = 64;
        }
        self.who[to] = self.who[from];
        self.who[from] = 64;
    }

    fn facts(&self, b: &Board) -> Facts {
        let mut f = Facts { guards: [0; 64], line: 0, passed: 0, alive: 0 };
        let occ = b.bb.occ_all();
        for s in 0..64 {
            let Some(p) = b.squares[s] else { continue };
            let id = self.who[s] as usize;
            assert!(id < 64, "a piece nobody follows");
            f.alive |= 1 << id;
            if aimed(b, s, p) {
                f.line |= 1 << id;
            }
            if is_passed(b, s, p) {
                f.passed |= 1 << id;
            }
            let mut hit = piece_attacks(s as u8, p, occ);
            while hit != 0 {
                let t = hit.trailing_zeros() as usize;
                hit &= hit - 1;
                if b.squares[t].is_some_and(|q| q.color == p.color) {
                    f.guards[self.who[t] as usize] |= 1 << id;
                }
            }
        }
        f
    }
}

/// Five bits a piece: captured, lost a guard, gained a guard, newly in line with the enemy king, newly passed.
fn changes(was: &Facts, is: &Facts) -> [u16; 64] {
    let mut out = [0; 64];
    for (id, out) in out.iter_mut().enumerate() {
        let one = 1u64 << id;
        if was.alive & one == 0 {
            continue;
        }
        if is.alive & one == 0 {
            *out = 1;
            continue;
        }
        *out = u16::from(was.guards[id] & !is.guards[id] != 0) << 1
            | u16::from(is.guards[id] & !was.guards[id] != 0) << 2
            | u16::from(is.line & !was.line & one != 0) << 3
            | u16::from(is.passed & !was.passed & one != 0) << 4;
    }
    out
}

/// Ten facts of the present a piece: attacked, guarded, attacked twice, guarded twice, attacked by a lesser piece,
/// attacked and not guarded, in line with the enemy king, passed, no square to go, attacked by a pawn.
fn present(b: &Board, f: &Facts) -> [u16; 64] {
    let occ = b.bb.occ_all();
    let mut by = [[0u8; 6]; 64];
    for s in 0..64 {
        let Some(p) = b.squares[s] else { continue };
        let mut hit = piece_attacks(s as u8, p, occ);
        while hit != 0 {
            let t = hit.trailing_zeros() as usize;
            hit &= hit - 1;
            if b.squares[t].is_some_and(|q| q.color != p.color) {
                by[t][p.kind as usize] += 1;
            }
        }
    }
    std::array::from_fn(|s| {
        let Some(p) = b.squares[s] else { return 0 };
        let (att, def) = (by[s].iter().sum::<u8>(), f.guards[s].count_ones());
        let less = (0..p.kind as usize).any(|k| by[s][k] > 0);
        let own = b.bb.pieces[color_index(p.color)].iter().fold(0, |a, x| a | x);
        let stuck = p.kind != PieceType::Pawn && piece_attacks(s as u8, p, occ) & !own == 0;
        [att > 0, def > 0, att > 1, def > 1, less, att > 0 && def == 0, f.line >> s & 1 != 0, f.passed >> s & 1 != 0, stuck, by[s][0] > 0]
            .iter()
            .enumerate()
            .fold(0, |a, (i, &x)| a | u16::from(x) << i)
    })
}

struct Row {
    rec: Vec<u8>,
    x: Vec<u8>,
    fen: String,
}

#[allow(clippy::too_many_arguments)]
fn child(lab: &mut Lab, root: &Board, mv: Move, pick: i32, deep: bool, game: u32, ply: u16, which: u8, notes: &mut [AtomicU64; 4]) -> Row {
    let mut b = root.clone();
    let captured = b.squares[mv.to() as usize].map_or(if mv.is_en_passant() { 1 } else { 0 }, |p| p.kind as u8 + 1);
    let see = research_see(root, mv);
    let _ = b.make_move(mv);
    let start = b.clone();
    let mut moves = Vec::new();
    b.generate_legal_moves(false, &mut moves);
    let replies = moves.len();
    let in_check = b.is_in_check(b.side_to_move);
    let worst = moves.iter().filter(|m| b.squares[m.to() as usize].is_some()).map(|&m| research_see(&b, m)).max().unwrap_or(0).max(0);

    b.nnue = lab.spare.take();
    b.attach_nnue(lab.still.active_net());
    let (x, eval) = b.nnue.as_ref().expect("a net").research_input(&b);
    assert_eq!(eval, b.nnue.as_ref().expect("a net").evaluate_board(&b));
    let quiet = if replies == 0 { if in_check { -MATE_SCORE } else { 0 } } else { research_quiet(&mut b, &mut lab.still) };

    // The line: four plies.
    let mut track = Track::new(&start);
    let first = track.facts(&start);
    let mut line = [0u16; 4];
    let mut score = [0i32; 4];
    let mut ev = [[0u16; 64]; 2];
    let mut plies = 0;
    let mut known: Vec<Move> = Vec::new();
    if !deep {
        // One search, and its own line out of the hash table.
        let (s, m) = fresh(&mut lab.small, &mut b, CHEAP, None, true);
        score = [s; 4];
        let mut c = start.clone();
        let mut next = m;
        while let Some(m) = next {
            known.push(m);
            let _ = c.make_move(m);
            if known.len() == 4 {
                break;
            }
            let e = &lab.small;
            next = e.tt.probe(board_hash(&c, &e.zobrist)).and_then(|t| t.best).filter(|&m| {
                c.generate_legal_moves(false, &mut moves);
                moves.contains(&m)
            });
        }
        notes[0].fetch_add(known.len() as u64, Ordering::Relaxed);
        notes[1].fetch_add(1, Ordering::Relaxed);
    }
    for p in 0..4 {
        let mv = if deep {
            let (s, m) = fresh(&mut lab.small, &mut b, STEP, None, true);
            score[p] = if p % 2 == 0 { s } else { -s };
            m
        } else {
            known.get(p).copied().or_else(|| fresh(&mut lab.small, &mut b, EXTEND, None, false).1)
        };
        let Some(mv) = mv else {
            // Over: later scores are the last one's.
            for q in p + 1..4 {
                score[q] = score[p];
            }
            break;
        };
        line[p] = mv.raw();
        track.follow(&b, mv);
        let _ = b.make_move(mv);
        plies = p + 1;
        if p == 1 || p == 3 {
            ev[p / 2] = changes(&first, &track.facts(&b));
        }
    }
    // A line that ended early: what had changed by then.
    if plies < 4 {
        let e = changes(&first, &track.facts(&b));
        if plies < 2 {
            ev[0] = e;
        }
        ev[1] = e;
    }
    let after = {
        b.attach_nnue(lab.still.active_net());
        b.generate_legal_moves(false, &mut moves);
        let q = if moves.is_empty() { if b.is_in_check(b.side_to_move) { -MATE_SCORE } else { 0 } } else { research_quiet(&mut b, &mut lab.still) };
        if plies % 2 == 0 { q } else { -q }
    };
    let used = b.nnue.take();
    let mut b = start.clone();
    b.nnue = used;
    let (long, far) = if deep {
        (fresh(&mut lab.small, &mut b, LONG, None, true).0, fresh(&mut lab.big, &mut b, DEEP, None, true).0)
    } else {
        (0, 0)
    };

    lab.spare = b.nnue.take();

    // The record, seen by the side to move of the child.
    let flip = if start.side_to_move == Color::White { 0 } else { 56 };
    let mut r = Vec::with_capacity(REC);
    r.extend_from_slice(&board_hash(&start, &lab.small.zobrist).to_le_bytes());
    r.extend_from_slice(&game.to_le_bytes());
    r.extend_from_slice(&ply.to_le_bytes());
    let gives = u8::from(in_check);
    r.extend_from_slice(&[which, gives, captured, replies.min(255) as u8, plies as u8, mv.promotion().map_or(0, |k| k as u8 + 1)]);
    let sq = |s: u8| s ^ flip as u8;
    r.extend_from_slice(&[sq(mv.from()), sq(mv.to())]);
    let cut = |v: i32| (v.clamp(-MATE_SCORE, MATE_SCORE) as i16).to_le_bytes();
    // `pick` is the mover's score.
    for v in [-pick, eval, quiet, see, worst, score[0], score[1], score[2], score[3], after, long, far] {
        r.extend_from_slice(&cut(v));
    }
    line.iter().for_each(|m| r.extend_from_slice(&m.to_le_bytes()));
    r.extend_from_slice(&cut(0)); // the game's result, filled in at its end
    r.extend_from_slice(&start.halfmove_clock.min(255).to_le_bytes()[..2]);
    r.push(start.castling);
    r.resize(64, 0);
    for s in 0..64 {
        r.push(start.squares[s ^ flip].map_or(0, |p| p.kind as u8 + if p.color == start.side_to_move { 1 } else { 7 }));
    }
    for s in 0..64 {
        r.extend_from_slice(&(ev[0][s ^ flip] | ev[1][s ^ flip] << 5).to_le_bytes());
    }
    let now = present(&start, &first);
    for s in 0..64 {
        r.extend_from_slice(&now[s ^ flip].to_le_bytes());
    }
    assert_eq!(r.len(), REC);
    Row { rec: r, x, fen: if deep { format!("{}\t{}\t{}\n", board_to_fen(root), move_to_uci(mv), board_to_fen(&start)) } else { String::new() } }
}

/// Where the result sits in a record.
const RESULT: usize = 8 + 4 + 2 + 6 + 2 + 24 + 8;

pub(crate) fn handle(cmd: &str) {
    let t: Vec<String> = cmd.split_whitespace().map(str::to_string).collect();
    let n = |i: usize| t[i].parse::<u64>().expect("a number");
    let (out, games, threads, seed, first, roots, deep) = (t[1].clone(), n(2), n(3), n(4), n(5), n(6), t[7] == "deep");
    let file = |e: &str| std::fs::OpenOptions::new().create(true).append(true).open(format!("{out}.{e}")).expect("output");
    let files = Arc::new(Mutex::new((file("rec"), file("x"), file("fen"))));
    let next = Arc::new(AtomicU64::new(first));
    let counts: Arc<[AtomicU64; 4]> = Arc::default(); // seen, kept, plies, games
    let begun = Instant::now();
    let net = EngineState::new().active_net();
    let hands: Vec<_> = (0..threads)
        .map(|_| {
            let (files, next, counts, net) = (files.clone(), next.clone(), counts.clone(), net.clone());
            thread::Builder::new()
                .stack_size(64 << 20)
                .spawn(move || {
                    QUIET_SEARCH.with(|q| q.set(true));
                    let make = |mb| {
                        let mut e = crate::hugebox::HugeBox::new(EngineState::new());
                        e.set_hash(mb);
                        e.nnue_net = net.clone();
                        e.own_book = false;
                        e.threads = 1;
                        e
                    };
                    let mut lab = Lab { small: make(2), big: make(16), still: make(1), spare: None };
                    let (mut player, mut probe) = (make(4), make(1));
                    let mut notes: [AtomicU64; 4] = Default::default();
                    loop {
                        let g = next.fetch_add(1, Ordering::Relaxed);
                        if g >= first + games {
                            break;
                        }
                        let rows = game(g, seed, roots, deep, &mut player, &mut probe, &mut lab, &counts, &mut notes);
                        let mut f = files.lock().unwrap();
                        let join = |f: &dyn Fn(&Row) -> &[u8]| rows.iter().flat_map(f).copied().collect::<Vec<u8>>();
                        f.0.write_all(&join(&|r| &r.rec)).unwrap();
                        f.1.write_all(&join(&|r| &r.x)).unwrap();
                        f.2.write_all(&join(&|r| r.fen.as_bytes())).unwrap();
                        drop(f);
                        let done = counts[3].fetch_add(1, Ordering::Relaxed) + 1;
                        if done % (games / 50).max(1) == 0 {
                            let c = |i: usize| counts[i].load(Ordering::Relaxed);
                            eprintln!("{done} games, {} roots seen, {} kept, {:.0} s, line from hash {:.2} plies", c(0), c(1), begun.elapsed().as_secs_f64(),
                                notes[0].load(Ordering::Relaxed) as f64 / notes[1].load(Ordering::Relaxed).max(1) as f64);
                        }
                    }
                })
                .expect("thread")
        })
        .collect();
    hands.into_iter().for_each(|h| h.join().expect("worker"));
    let c = |i: usize| counts[i].load(Ordering::Relaxed);
    eprintln!("done: {} games, {} roots seen, {} kept, {:.0} s", c(3), c(0), c(1), begun.elapsed().as_secs_f64());
}

#[allow(clippy::too_many_arguments)]
fn game(g: u64, seed: u64, roots: u64, deep: bool, e: &mut EngineState, probe: &mut EngineState, lab: &mut Lab, counts: &[AtomicU64; 4], notes: &mut [AtomicU64; 4]) -> Vec<Row> {
    let mut rng = splitmix64(splitmix64(seed) ^ g);
    let mut b = Board::new();
    let start = random_opening(&mut b, e, probe, &format!("go nodes {OPENING_PROBE_NODES}"), 8, &mut rng);
    let mut moves = Vec::new();
    // First the game, then the roots, drawn evenly from its turns.
    let mut turns: Vec<Board> = Vec::new();
    let (mut won, mut flat, mut result) = (0, 0, 0);
    for ply in start..300 {
        b.generate_legal_moves(false, &mut moves);
        let white = b.side_to_move == Color::White;
        if moves.is_empty() {
            result = if !b.is_in_check(b.side_to_move) { 0 } else if white { -1 } else { 1 };
            break;
        }
        if b.halfmove_clock >= 100 || threefold(e, b.halfmove_clock) || insufficient_material(&b) {
            break;
        }
        let Some(mv) = handle_go(&format!("go nodes {GAME}"), &mut b, e).and_then(|u| parse_uci_move(&mut b, &u)) else { break };
        let s = LAST_SEARCH_SCORE.with(|s| s.get()) * if white { 1 } else { -1 };
        won = if s.abs() < 1000 { 0 } else if won * s > 0 { won + s.signum() } else { s.signum() };
        if won.abs() >= 4 || s.abs() > MATE_SCORE - 1000 {
            result = s.signum();
            break;
        }
        flat = if ply >= 80 && s.abs() <= 10 { flat + 1 } else { 0 };
        if flat >= 10 {
            break;
        }
        if moves.len() > 1 && s.abs() <= WIDE {
            let mut t = b.clone();
            t.nnue = None;
            turns.push(t);
        }
        let _ = b.make_move(mv);
        push_history(&b, e);
    }
    for i in 0..turns.len().min(roots as usize) {
        let j = i + (next_rand(&mut rng) % (turns.len() - i) as u64) as usize;
        turns.swap(i, j);
    }
    turns.truncate(roots as usize);
    let mut rows = Vec::new();
    for mut t in turns {
        counts[0].fetch_add(1, Ordering::Relaxed);
        t.nnue = lab.spare.take();
        let (sa, Some(a)) = fresh(&mut lab.small, &mut t, PICK, None, true) else { continue };
        let (sb, Some(c)) = fresh(&mut lab.small, &mut t, PICK, Some(a), true) else { continue };
        if sa.abs() > WIDE || sb < sa - GAP {
            continue;
        }
        counts[1].fetch_add(1, Ordering::Relaxed);
        lab.spare = t.nnue.take();
        let ply = (t.fullmove_number * 2 + u32::from(t.side_to_move == Color::Black)) as u16;
        for (which, (mv, s)) in [(a, sa), (c, sb)].into_iter().enumerate() {
            let mut r = child(lab, &t, mv, s, deep, g as u32, ply, which as u8, notes);
            // The result, for the child's side to move.
            let v = result * if t.side_to_move == Color::White { -1 } else { 1 };
            r.rec[RESULT..RESULT + 2].copy_from_slice(&(v as i16).to_le_bytes());
            rows.push(r);
        }
    }
    rows
}
