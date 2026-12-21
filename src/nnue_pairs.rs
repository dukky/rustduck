//! Relational piece-pair term (ideas program, 21 Dec 2026; research).
//!
//! A scalar added to the net's output: for every unordered pair of pieces,
//! a weight looked up by the two pieces' kinds (own/their x 6, side-to-move
//! relative), their rank offset and |file offset| (left-right symmetric),
//! summed over all pairs and scaled per output bucket:
//! `eval += s_b * sum_{i<j} R[kind_i, kind_j, dr, |df|]`.
//! The weights are shared across absolute squares (translation invariant),
//! which a piece-square feature transformer cannot express directly.
//!
//! Incremental: each NNUE stack slot keeps the pair sum of both
//! perspectives; `delta` updates it from the move's feature delta by
//! visiting the unchanged pieces once per changed piece.

use crate::{Board, Color, Piece};

/// Ordered entries: `[(ka * 12 + kb) * 120 + (dr + 7) * 8 + |df|]`, kinds
/// White-relative (`colour * 6 + kind`); each entry holds the weight from
/// White's view and from Black's (kinds colour-swapped, ranks flipped).
pub(crate) const ENTRIES: usize = 144 * 120;
/// Weight units: 1/16 cp. Bucket scale: Q8 (256 = 1).
pub(crate) const W_SHIFT: i32 = 4;
pub(crate) const S_SHIFT: i32 = 8;

/// Trainer layout (`nnue-trainer pairprobe`, `rel_index`): distinct-kind
/// pairs (66) x dr -7..7 x |df|, then same-kind pairs (12) x |dr| x |df|.
pub(crate) const REL_N: usize = 66 * 120 + 12 * 64;

pub(crate) fn rel_index(a: usize, sa: usize, b: usize, sb: usize) -> usize {
    let dr = (sb >> 3) as i32 - (sa >> 3) as i32;
    let df = ((sb & 7) as i32 - (sa & 7) as i32).unsigned_abs() as usize;
    if a == b {
        return 66 * 120 + a * 64 + dr.unsigned_abs() as usize * 8 + df;
    }
    let (lo, hi, dr) = if a < b { (a, b, dr) } else { (b, a, -dr) };
    let p = lo * (23 - lo) / 2 + (hi - lo - 1);
    p * 120 + (dr + 7) as usize * 8 + df
}

#[derive(Clone)]
pub(crate) struct PairTable {
    /// `[white view, black view]` per ordered entry.
    e: Vec<[i16; 2]>,
    /// Per output bucket, Q8.
    pub(crate) scale: [i32; 8],
}

/// Only pairs within this Chebyshev distance count (0 = every pair).
pub(crate) const RADIUS: usize = 2;

/// `NEAR[s]`: squares within `RADIUS` of s (s excluded); all squares when 0.
static NEAR: [u64; 64] = {
    let mut t = [0u64; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            let dr = (b / 8) as i32 - (a / 8) as i32;
            let df = (b % 8) as i32 - (a % 8) as i32;
            let d = if dr.abs() > df.abs() { dr.abs() } else { df.abs() };
            if b != a && (RADIUS == 0 || d as usize <= RADIUS) {
                t[a] |= 1u64 << b;
            }
            b += 1;
        }
        a += 1;
    }
    t
};

/// `REL[sa][sb] = (rank(sb) - rank(sa) + 7) * 8 + |file(sb) - file(sa)|`.
static REL: [[u8; 64]; 64] = {
    let mut t = [[0u8; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            let dr = (b / 8) as i32 - (a / 8) as i32;
            let df = (b % 8) as i32 - (a % 8) as i32;
            let df = if df < 0 { -df } else { df };
            t[a][b] = ((dr + 7) * 8 + df) as u8;
            b += 1;
        }
        a += 1;
    }
    t
};

impl PairTable {
    pub(crate) fn zero() -> Self {
        Self { e: vec![[0; 2]; ENTRIES], scale: [0; 8] }
    }

    /// From trainer weights `r` (REL_N, units 1/16 cp) and bucket scales (Q8).
    pub(crate) fn from_rel(r: &[i16], scale: [i32; 8]) -> Self {
        assert_eq!(r.len(), REL_N);
        let mut e = vec![[0i16; 2]; ENTRIES];
        let sw = |k: usize| if k < 6 { k + 6 } else { k - 6 };
        for ka in 0..12 {
            for kb in 0..12 {
                for dr in -7i32..=7 {
                    for df in 0..8usize {
                        let ra = if dr < 0 { -dr } else { 0 } as usize;
                        let (sa, sb) = (ra * 8, (ra as i32 + dr) as usize * 8 + df);
                        if sa == sb {
                            continue;
                        }
                        let i = (ka * 12 + kb) * 120 + (dr + 7) as usize * 8 + df;
                        e[i] = [r[rel_index(ka, sa, kb, sb)], r[rel_index(sw(ka), sa ^ 56, sw(kb), sb ^ 56)]];
                    }
                }
            }
        }
        Self { e, scale }
    }

    /// Pair sums of a whole position, both views.
    pub(crate) fn full(&self, board: &Board) -> [i32; 2] {
        let mut list = [(0usize, 0usize); 32];
        let mut n = 0;
        for c in 0..2 {
            for k in 0..6 {
                let mut bb = board.bb.pieces[c][k];
                while bb != 0 {
                    list[n] = (c * 6 + k, bb.trailing_zeros() as usize);
                    bb &= bb - 1;
                    n += 1;
                }
            }
        }
        let mut s = [0i32; 2];
        for i in 0..n {
            for j in i + 1..n {
                if NEAR[list[i].1] >> list[j].1 & 1 == 0 {
                    continue;
                }
                let w = self.e[(list[i].0 * 12 + list[j].0) * 120 + REL[list[i].1][list[j].1] as usize];
                s[0] += w[0] as i32;
                s[1] += w[1] as i32;
            }
        }
        s
    }

    #[inline(always)]
    fn pair(&self, a: (usize, usize), b: (usize, usize)) -> [i16; 2] {
        self.e[(a.0 * 12 + b.0) * 120 + REL[a.1][b.1] as usize]
    }

    /// Change of the pair sums for a move that removes `sub` and adds `add`
    /// (pre-move board).
    #[inline]
    pub(crate) fn delta(&self, board: &Board, sub: &[(u8, Option<Piece>)], add: &[(u8, Option<Piece>)]) -> [i32; 2] {
        let kw = |p: Piece| p.color as usize * 6 + p.kind as usize;
        let mut ch = [(0usize, 0usize, 0i32); 4];
        let mut nch = 0;
        let mut subm = 0u64;
        for &(sq, p) in sub {
            subm |= 1u64 << sq;
            ch[nch] = (kw(p.unwrap()), sq as usize, -1);
            nch += 1;
        }
        for &(sq, p) in add {
            ch[nch] = (kw(p.unwrap()), sq as usize, 1);
            nch += 1;
        }
        let (mut w, mut b) = (0i32, 0i32);
        if RADIUS > 0 {
            let occ = board.bb.occ_all() & !subm;
            for &(kc, sc, sign) in &ch[..nch] {
                let mut bb = occ & NEAR[sc];
                while bb != 0 {
                    let su = bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    let ku = kw(board.squares[su].unwrap());
                    let e = self.e[(kc * 12 + ku) * 120 + REL[sc][su] as usize];
                    w += sign * e[0] as i32;
                    b += sign * e[1] as i32;
                }
            }
        } else {
            for c in 0..2 {
                for k in 0..6 {
                    let mut bb = board.bb.pieces[c][k] & !subm;
                    let ku = c * 6 + k;
                    while bb != 0 {
                        let su = bb.trailing_zeros() as usize;
                        bb &= bb - 1;
                        for &(kc, sc, sign) in &ch[..nch] {
                            let e = self.e[(kc * 12 + ku) * 120 + REL[sc][su] as usize];
                            w += sign * e[0] as i32;
                            b += sign * e[1] as i32;
                        }
                    }
                }
            }
        }
        // Pairs inside the removed set existed; pairs inside the added set are new.
        for (set, sign) in [(sub, -1i32), (add, 1)] {
            if set.len() == 2 && NEAR[set[0].0 as usize] >> set[1].0 & 1 != 0 {
                let e = self.pair(
                    (kw(set[0].1.unwrap()), set[0].0 as usize),
                    (kw(set[1].1.unwrap()), set[1].0 as usize),
                );
                w += sign * e[0] as i32;
                b += sign * e[1] as i32;
            }
        }
        [w, b]
    }

    /// The eval contribution in cp for side to move `stm` and output bucket `bucket`.
    #[inline(always)]
    pub(crate) fn eval(&self, sums: [i32; 2], stm: Color, bucket: usize) -> i32 {
        ((sums[stm as usize] as i64 * self.scale[bucket] as i64) >> (W_SHIFT + S_SHIFT)) as i32
    }
}

/// The table every net gets at load: none, unless `RUSTDUCK_PAIRS=1`
/// (cost probe: a zero table, identical evals, full update cost).
pub(crate) fn default_table() -> Option<Box<PairTable>> {
    if std::env::var("RUSTDUCK_PAIRS").map_or(true, |v| v != "1") {
        return None;
    }
    Some(Box::new(PairTable::zero()))
}
