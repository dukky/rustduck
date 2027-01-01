//! Wider threat inputs (`--wide`): what the attack sets of both sides say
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

use super::{attacks::*, Rec, Sample, MAX_THREATS, WIDE_BASE};

const STATES: usize = 15 * 768;
const KING: usize = STATES;
const MOB: usize = KING + 2 * 2 * 256;
/// 2 sides, 4 kinds, 0..=31 squares.
pub const FEATURES: usize = MOB + 2 * 4 * 32;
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
pub fn each(bb: &[[u64; 6]; 2], mut f: impl FnMut(usize)) {
    let side = [0, 1].map(|c| bb[c].iter().fold(0, |a, b| a | b));
    let occ = side[0] | side[1];
    let pawns = [pawn_attacks(bb[0][0], false), pawn_attacks(bb[1][0], true)];
    // Per side: squares hit by pawns, minors, rooks, queens, the king.
    let mut hit = [[0u64; 5]; 2];
    for c in 0..2 {
        hit[c][0] = pawns[c];
        for k in 1..6 {
            let mut x = bb[c][k];
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                let a = attacks(k, s, occ);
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

/// Appends the features of `r` to `s.t`.
pub(crate) fn push(r: &Rec, mirror: bool, s: &mut Sample) {
    let mut bb = boards(r);
    let black = r[27] == 1;
    if black {
        bb.swap(0, 1);
    }
    for b in bb.iter_mut().flatten() {
        if black {
            *b = b.swap_bytes();
        }
        if mirror {
            *b = b.reverse_bits().swap_bytes();
        }
    }
    each(&bb, |f| {
        if s.nt < MAX_THREATS {
            s.t[s.nt] = (WIDE_BASE + f) as u16;
            s.nt += 1;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_position() {
        // White to move: Ke1, Nf3 (attacked by the g4 pawn, defended by g2),
        // Pg2; Black: Ke8, Pg4 (attacked by nothing), Ra8.
        let sq = |f: usize, r: usize| r * 8 + f;
        let mut bb = [[0u64; 6]; 2];
        bb[0][5] = 1 << sq(4, 0);
        bb[0][1] = 1 << sq(5, 2);
        bb[0][0] = 1 << sq(6, 1);
        bb[1][5] = 1 << sq(4, 7);
        bb[1][0] = 1 << sq(6, 3);
        bb[1][3] = 1 << sq(0, 7);
        let mut v = vec![];
        each(&bb, |f| v.push(f));
        let state = |a: usize, d: usize, c: usize, k: usize, s: usize| (a * 3 + d) * 768 + c * 384 + k * 64 + s;
        let want = vec![
            MOB + 7, // Nf3: not e1 (own king)
            MOB + 128 + 2 * 32 + 10, // Ra8: a1-a7, b8 c8 d8
            state(0, 0, 0, 0, sq(6, 1)),
            state(1, 1, 0, 1, sq(5, 2)),
            KING,
            KING + 256,
            state(0, 0, 1, 0, sq(6, 3)),
            state(0, 0, 1, 3, sq(0, 7)),
            KING + 512,
            KING + 768,
        ];
        assert_eq!(v, want);
    }

    /// Against a square-by-square version on random boards.
    #[test]
    fn matches_a_slow_version() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 20) % n
        };
        for _ in 0..3000 {
            let mut at: [Option<(usize, usize)>; 64] = [None; 64];
            for c in 0..2 {
                loop {
                    let s = rnd(64) as usize;
                    if at[s].is_none() {
                        at[s] = Some((c, 5));
                        break;
                    }
                }
            }
            for _ in 0..rnd(28) {
                let s = rnd(64) as usize;
                let k = rnd(5) as usize;
                if at[s].is_none() && (k > 0 || (8..56).contains(&s)) {
                    at[s] = Some((rnd(2) as usize, k));
                }
            }
            let mut bb = [[0u64; 6]; 2];
            for s in 0..64 {
                if let Some((c, k)) = at[s] {
                    bb[c][k] |= 1 << s;
                }
            }
            // Does the piece on s attack t? By walking.
            let hits = |s: usize, t: usize| -> bool {
                let Some((c, k)) = at[s] else { return false };
                let (df, dr) = ((t % 8) as i32 - (s % 8) as i32, (t / 8) as i32 - (s / 8) as i32);
                let (af, ar) = (df.abs(), dr.abs());
                match k {
                    0 => af == 1 && dr == if c == 0 { 1 } else { -1 },
                    1 => af * ar == 2,
                    5 => af.max(ar) == 1,
                    _ => {
                        let ok = (k != 3 && af == ar) || (k != 2 && (af == 0 || ar == 0));
                        s != t && ok && (1..af.max(ar)).all(|i| at[(s as i32 + i * (df.signum() + 8 * dr.signum())) as usize].is_none())
                    }
                }
            };
            let class = |k: usize| [1, 2, 2, 3, 4, 4][k];
            let by = |t: usize, c: usize| -> Vec<usize> { (0..64).filter(|&s| at[s].is_some_and(|p| p.0 == c) && hits(s, t)).map(|s| at[s].unwrap().1).collect() };
            let mut want = vec![];
            for s in 0..64 {
                let Some((c, k)) = at[s] else { continue };
                if k == 5 {
                    let (mut p, mut q) = (0, 0);
                    for (i, d) in RING.iter().enumerate() {
                        let (f, r) = ((s % 8) as i32 + d.0, (s / 8) as i32 + d.1);
                        if (0..8).contains(&f) && (0..8).contains(&r) {
                            let t = (r * 8 + f) as usize;
                            if !by(t, 1 - c).is_empty() {
                                p |= 1 << i;
                                if by(t, c).iter().all(|&k| k == 5) {
                                    q |= 1 << i;
                                }
                            }
                        }
                    }
                    want.extend([KING + c * 512 + p, KING + c * 512 + 256 + q]);
                    continue;
                }
                let a = by(s, 1 - c).into_iter().map(class).min().unwrap_or(0);
                let own = by(s, c);
                let d = if own.contains(&0) { 1 } else if own.is_empty() { 0 } else { 2 };
                if a > 0 || d == 0 {
                    want.push((a * 3 + d) * 768 + c * 384 + k * 64 + s);
                }
                if k > 0 {
                    let n = (0..64).filter(|&t| hits(s, t) && at[t].is_none_or(|p| p.0 != c) && !by(t, 1 - c).contains(&0)).count();
                    want.push(MOB + c * 128 + (k - 1) * 32 + n);
                }
            }
            let mut v = vec![];
            each(&bb, |f| v.push(f));
            v.sort();
            want.sort();
            assert_eq!(v, want);
            assert!(v.len() <= 64 && v.iter().all(|&f| f < FEATURES));
        }
    }
}
