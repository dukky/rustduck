//! Wider threat inputs (experimental; the trainer's `--wide`, tools/nnue-trainer/src/wide.rs): what the attack sets of both sides say
//! about the board, as sparse features whose rows are added to the head's z1
//! like the `--threats` rows (docs/net-inputs-1226.md). Everything follows
//! from the pieces' plain attack sets on the current occupancy (no x-rays, no
//! pins), so the engine needs one pass over the pieces for all three blocks:
//!
//! - State: one feature per non-king piece, `(a * 3 + d) * 768 + rel * 384 +
//!   kind * 64 + sq`. `a` = its cheapest attacker (0 none, 1 pawn, 2 minor,
//!   3 rook, 4 queen or king), `d` = its defence (0 none, 1 a pawn, 2 only
//!   others). Not attacked but defended: no feature.
//! - King: for each king two patterns of 8 bits over its neighbour squares
//!   (offset order of `RING`, squares off the board 0): attacked by the enemy;
//!   attacked by the enemy and defended by nothing but the king.
//! - Mobility: one feature per knight, bishop, rook and queen, the number of
//!   squares it attacks that hold no own piece and no enemy pawn hits.
//!
//! `rel` 0 = the side to move's piece, `sq` from its side.

use crate::bitboard::BoardBB;
use crate::nnue::head::{H1, HEAD_Q, Z1_DIV};

/// Rows of the trainer's `<net>.thr` before these (older inputs, zero here).
const BEFORE: usize = 1816;

const STATES: usize = 15 * 768;
const KING: usize = STATES;
const MOB: usize = KING + 2 * 2 * 256;
/// 2 sides, 4 kinds, 0..=31 squares.
const FEATURES: usize = MOB + 2 * 4 * 32;
/// Neighbour squares (file, rank) of a king, seen from the side to move.
const RING: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// The ring pattern of the squares `m` around `k`.
fn ring(m: u64, k: usize) -> usize {
    let (f, r) = ((k % 8) as i32, (k / 8) as i32);
    RING.iter().enumerate().filter(|(_, d)| {
        let (f, r) = (f + d.0, r + d.1);
        (0..8).contains(&f) && (0..8).contains(&r) && m >> (r * 8 + f) & 1 == 1
    }).fold(0, |p, (i, _)| p | 1 << i)
}

/// Calls `f` with every active feature (0-based). `bb[c][kind]`: the board
/// from the side to move (0 = its pieces, moving north).
fn each(bb: &[[u64; 6]; 2], mut f: impl FnMut(usize)) {
    let side = [0, 1].map(|c| bb[c].iter().fold(0, |a, b| a | b));
    let occ = side[0] | side[1];
    let pawns = [pawns_hit(bb[0][0], false), pawns_hit(bb[1][0], true)];
    // Per side: squares hit by pawns, minors, rooks, queens, the king.
    let mut hit = [[0u64; 5]; 2];
    for c in 0..2 {
        hit[c][0] = pawns[c];
        for k in 1..6 {
            let mut x = bb[c][k];
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                let a = crate::rel::attacks(0, k, s, occ);
                hit[c][[0, 1, 1, 2, 3, 4][k]] |= a;
                if k < 5 {
                    f(MOB + c * 128 + (k - 1) * 32 + (a & !side[c] & !pawns[1 - c]).count_ones() as usize);
                }
            }
        }
    }
    for c in 0..2 {
        let (own, e) = (&hit[c], &hit[1 - c]);
        let no_king = own[0] | own[1] | own[2] | own[3];
        let (def, att) = (no_king | own[4], e[0] | e[1] | e[2] | e[3] | e[4]);
        for k in 0..5 {
            let mut x = bb[c][k] & (att | !def);
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                let on = |m: u64| m >> s & 1 == 1;
                x &= x - 1;
                let a = if !on(att) { 0 } else if on(e[0]) { 1 } else if on(e[1]) { 2 } else if on(e[2]) { 3 } else { 4 };
                let d = if on(own[0]) { 1 } else if on(def) { 2 } else { 0 };
                f((a * 3 + d) * 768 + c * 384 + k * 64 + s);
            }
        }
        if bb[c][5] != 0 {
            let k = bb[c][5].trailing_zeros() as usize;
            f(KING + c * 512 + ring(att, k));
            f(KING + c * 512 + 256 + ring(att & !no_king, k));
        }
    }
}


fn pawns_hit(p: u64, down: bool) -> u64 {
    const A: u64 = 0x0101_0101_0101_0101;
    let (l, r) = (p & !A, p & !(A << 7));
    if down { l >> 9 | r >> 7 } else { l << 7 | r << 9 }
}

/// The rows of a `--wide` net, in z1 units (they follow the net in its file).
#[derive(Clone)]
pub(crate) struct Rows(Vec<[i32; H1]>);
/// Their bytes.
pub(crate) const BYTES: usize = (BEFORE + FEATURES) * H1 * 2;

impl Rows {
    pub(crate) fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let (old, new) = b.split_at(BEFORE * H1 * 2);
        if b.len() != BYTES || old.iter().any(|&x| x != 0) {
            return Err("not the rows of a --wide net".into());
        }
        let v = |c: &[u8]| (i16::from_le_bytes([c[0], c[1]]) as f64 / HEAD_Q as f64 * Z1_DIV as f64).round() as i32;
        Ok(Rows(new.chunks_exact(2 * H1).map(|r| std::array::from_fn(|k| v(&r[2 * k..]))).collect()))
    }

    /// The z1 offset of a position.
    pub(crate) fn sum(&self, b: &BoardBB, black: bool) -> [i32; H1] {
        let mut p = b.pieces;
        if black {
            p.swap(0, 1);
            p.iter_mut().flatten().for_each(|x| *x = x.swap_bytes());
        }
        let mut z = [0i32; H1];
        each(&p, |f| {
            for (x, y) in z.iter_mut().zip(&self.0[f]) {
                *x += *y;
            }
        });
        z
    }
}
