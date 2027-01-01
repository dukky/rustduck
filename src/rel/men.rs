//! Facts of pieces (nets trained with `--hot files,king,mob,loose --hot-side right`, docs/cheap-inputs-2027-01-01.md):
//! 392 rows behind the 72 facts of files, on the same free columns (`pairs::FACTS`).
//!
//! - 76 of the kings, 38 each: how many squares round it the enemy attacks (0 to 8); how many of these no other man of its
//!   side covers; half the squares a queen on its place would reach among pawns only (up to 15); a safe check by a
//!   knight, bishop, rook or queen.
//! - 256 of mobility: for each knight, bishop, rook and queen the squares it attacks, without its own side's men and those
//!   that enemy pawns attack; by side, kind and number, at most three of a kind with the same number.
//! - 60 of loose pieces: by side and kind how many (1, 2, 3 or more) are attacked and not covered, or attacked by a
//!   lesser man.
//!
//! None of them names a square, so a king that crosses the middle changes nothing. They come from the attack sets that the
//! relations hold. A position's facts are bits; the rows of those that went and came turn the sums of the position it
//! is worked out from into its own.

use super::pairs::{self, Part};
use super::{hot, place, sum, Extra, Found, Line, Seen, COLS, NOT_A, NOT_H, WORDS};
use crate::bitboard::{bishop_attacks, king_attacks, knight_attacks, rook_attacks, BoardBB};
use crate::hugemem::HugeBuf;
use crate::nnue::head::lane;
use crate::nnue::H;

/// Rows in the net's file.
pub(super) const ROWS: usize = KING + MOB + LOOSE;
const KING: usize = 76;
const MOB: usize = 256;
const LOOSE: usize = 60;
/// Whether the embedded net has them.
pub(crate) const ON: bool = super::HAS.pieces;
const _: () = assert!(!ON || pairs::FACTS, "net/rel.bin: facts of pieces go with the facts of files behind narrow pawn pairs");

/// Two words of kings, one of loose pieces, and three times four of mobility: bit `n` of half `g & 1` of word `g / 2`, `g` a
/// side and kind, says in the first four that at least one such piece reaches `n` squares, then at least two, three.
const N: usize = 15;
const PLANES: usize = 3;
/// For prices only: which sets are worked out (`MEN_SETS`: 1 kings, 2 mobility, 4 loose pieces, added up; all without it); the values are right only with rows of zeros.
const SETS: u8 = match option_env!("MEN_SETS") { Some(s) => s.as_bytes()[0] - b'0', None => 7 };
pub(super) type Bits = [u64; if ON { N } else { 0 }];
pub(super) const NONE: Bits = [0; if ON { N } else { 0 }];
/// The sums of a ply.
pub(super) type Sums = [Part; if ON { 2 } else { 0 }];
pub(super) const ZERO: Sums = [Part::ZERO; if ON { 2 } else { 0 }];

/// The row of bit `i` of word `w` for perspective `p`.
const fn row_of(p: usize, w: usize, i: usize) -> usize {
    match w {
        0 | 1 => if i < KING / 2 { (w ^ p) * (KING / 2) + i } else { usize::MAX },
        2 => if i < LOOSE { KING + MOB + (i / 30 ^ p) * 30 + i % 30 } else { usize::MAX },
        _ => KING + ((w - 3) % 4 / 2 ^ p) * 128 + (w - 3) % 2 * 64 + i,
    }
}
/// The bytes the rows start at.
static ROW: [[u32; 64 * N]; 2] = {
    let mut t = [[0; 64 * N]; 2];
    let mut b = 0;
    while b < 64 * N {
        let r = row_of(0, b / 64, b % 64);
        if r < ROWS {
            t[0][b] = (r * COLS) as u32;
            t[1][b] = (row_of(1, b / 64, b % 64) * COLS) as u32;
        }
        b += 1;
    }
    t
};

/// Works out `s.men` from the board and `s.att`.
#[inline(always)]
pub(super) fn facts(b: &BoardBB, s: &mut Seen) {
    if !ON {
        return;
    }
    let p = &b.pieces;
    let pawn = [(p[0][0] << 7) & NOT_H | (p[0][0] << 9) & NOT_A, (p[1][0] >> 9) & NOT_H | (p[1][0] >> 7) & NOT_A];
    let (occ, pawns) = (b.occ[0] | b.occ[1], p[0][0] | p[1][0]);
    let king = [0, 1].map(|c| p[c][5].trailing_zeros() as usize & 63);
    // Squares attacked, by side and kind.
    let mut hit = [[0u64; 6]; 2];
    let mut counts = [[0u32; PLANES]; 8];
    for c in 0..2 {
        let free = !b.occ[c] & !pawn[1 - c];
        (hit[c][0], hit[c][5]) = (pawn[c], king_attacks(king[c]));
        for k in 1..5 {
            let (mut x, mut all, mut planes) = (p[c][k], 0, [0u32; PLANES]);
            while x != 0 {
                let a = s.att[x.trailing_zeros() as usize];
                x &= x - 1;
                all |= a;
                if SETS & 2 == 0 {
                    continue;
                }
                let n = 1u32 << (a & free).count_ones();
                planes[2] |= planes[1] & n;
                planes[1] |= planes[0] & n;
                planes[0] |= n;
            }
            (hit[c][k], counts[c * 4 + k - 1]) = (all, planes);
        }
    }
    let men = [0, 1].map(|c| hit[c][1] | hit[c][2] | hit[c][3] | hit[c][4]);
    let all = [0, 1].map(|c| men[c] | hit[c][0] | hit[c][5]);
    let mut loose = 0u64;
    for c in 0..2 {
        let (k, foe) = (king[c], &hit[1 - c]);
        if SETS & 1 != 0 {
        let ring = hit[c][5] & all[1 - c];
        let weak = ring & !men[c] & !hit[c][0];
        let open = (bishop_attacks(k, pawns) | rook_attacks(k, pawns)).count_ones() / 2;
        let (d, r) = (bishop_attacks(k, occ), rook_attacks(k, occ));
        // Squares from which the enemy gives check, that he reaches and we do not cover.
        let safe = !all[c] & !b.occ[1 - c];
        let checks = [knight_attacks(k) & foe[1], d & foe[2], r & foe[3], (d | r) & foe[4]];
        let checks = checks.iter().enumerate().fold(0, |w, (i, m)| w | ((m & safe != 0) as u64) << i);
        s.men[c] = 1 << ring.count_ones() | 1 << (9 + weak.count_ones()) | 1 << (18 + open.min(15)) | checks << 34;
        }
        if SETS & 4 == 0 {
            continue;
        }
        let (bare, minor) = (all[1 - c] & !all[c], foe[0] | foe[1] | foe[2]);
        for (k, lesser) in [0, foe[0], foe[0], minor, minor | foe[3]].into_iter().enumerate() {
            for (i, m) in [bare, lesser].into_iter().enumerate() {
                let n = (p[c][k] & m).count_ones().min(3);
                loose |= (1u64 << n >> 1) << (((c * 5 + k) * 2 + i) * 3);
            }
        }
    }
    s.men[2] = loose;
    for plane in 0..PLANES {
        for w in 0..4 {
            s.men[3 + 4 * plane + w] = counts[2 * w][plane] as u64 | (counts[2 * w + 1][plane] as u64) << 32;
        }
    }
}

/// The rows, `COLS` bytes each, for the lanes of a `Part` in order, each at its `place`.
#[derive(Clone)]
pub(crate) struct Table(HugeBuf<Line>);

impl Table {
    /// `b`: the file's rows. `slot(q)`: the place of the file's pair `q` of neurons in the engine's order.
    pub(super) fn from_bytes(b: &[u8], slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        assert_eq!(b.len(), ROWS * COLS);
        let to: Vec<usize> = (0..COLS).map(|j| {
            let l = lane(j / (COLS / 2) * (H / 2) + slot(COLS / 2 + j % (COLS / 2)));
            Part::at(l).map(place).ok_or("the neuron order takes a free column out of its half's second")
        }).collect::<Result<_, _>>()?;
        // SAFETY: all-zero is valid.
        let mut w = unsafe { crate::nnue::head::hot_table::<Line>(ROWS * COLS / 64) };
        for (row, src) in w.chunks_exact_mut(COLS / 64).zip(b.chunks_exact(COLS)) {
            for (j, (&x, &p)) in src.iter().zip(&to).enumerate() {
                if x as i8 == i8::MIN || x != 0 && j % (COLS / 2) < pairs::NEURONS {
                    return Err("facts of pieces: a value beyond -127 to 127, or in a column of the pawn pairs".into());
                }
                row[p / 64].0[p % 64] = x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
            }
        }
        Ok(Table(w))
    }

    /// `to`, the sums of `new`, from `from`, those of `old`, for both sides.
    ///
    /// # Safety
    /// Both are valid; they may be the same.
    #[inline(always)]
    pub(super) unsafe fn step(&self, old: &Bits, new: &Bits, from: *const Sums, to: *mut Sums) {
        const MOST: usize = 2 * (4 + 4 + 20) + 2 * 32;
        // By side, those to subtract and those to add.
        let mut list = [[[0u32; MOST]; 2]; 2];
        let mut n = [0usize; 2];
        for (w, (&a, &b)) in old.iter().zip(new).enumerate() {
            let mut x = a ^ b;
            while x != 0 {
                let i = x.trailing_zeros() as usize;
                x &= x - 1;
                let came = (b >> i & 1) as usize;
                for side in 0..2 {
                    list[side][came][n[came]] = ROW[side][w * 64 + i];
                }
                n[came] += 1;
            }
        }
        for side in 0..2 {
            let [subs, adds] = &list[side];
            // SAFETY: per the caller; rows of `COLS` bytes, as many lanes as a `Part` has with facts.
            unsafe { sum::<COLS>(self.0.as_ptr() as *const u8, (from as *const Part).add(side) as *const i16, (to as *mut Part).add(side) as *mut i16, Found { subs: &subs[..n[0]], adds: &adds[..n[1]] }) };
        }
    }
}

/// `a + b`, for both sides: what the free columns get.
#[inline(always)]
pub(super) fn both(a: [*const Part; 2], b: &Sums, to: &mut Sums) {
    for side in 0..b.len() {
        // SAFETY: the pawns' sums, which stay as they are during an evaluation (`pairs::Cache::sums`).
        let a = unsafe { &*a[side] };
        for ((t, x), y) in to[side].0.iter_mut().zip(&a.0).zip(&b[side].0) {
            *t = x.wrapping_add(*y);
        }
    }
}

/// Both sides' sums from nothing, with the facts worked out piece by piece and square by square.
#[cfg(test)]
pub(crate) fn from_scratch(rows: &Table, b: &crate::Board) -> Sums {
    let mut out = ZERO;
    for (p, out) in out.iter_mut().enumerate() {
        for r in rows_of(b, p) {
            let src = *out;
            // SAFETY: two valid sums.
            unsafe { super::sum_plain::<COLS>(rows.0.as_ptr() as *const u8, src.0.as_ptr(), out.0.as_mut_ptr(), Found { subs: &[], adds: &[(r * COLS) as u32] }) };
        }
    }
    out
}

/// No more than this can the facts of pieces add to a column, `w(r)` the value of row `r` there: of each group that excludes
/// itself the largest, and for mobility the largest of the side for each of its 15 men.
#[cfg(test)]
pub(crate) fn most(w: impl Fn(usize) -> i32) -> i32 {
    let top = |r: std::ops::Range<usize>| r.map(&w).max().unwrap();
    (0..2).map(|c| {
        let (k, m, l) = (c * 38, KING + c * 128, KING + MOB + c * 30);
        top(k..k + 9) + top(k + 9..k + 18) + top(k + 18..k + 34) + (k + 34..k + 38).map(|r| w(r).max(0)).sum::<i32>()
            + 15 * top(m..m + 128).max(0) + (0..10).map(|i| top(l + 3 * i..l + 3 * i + 3).max(0)).sum::<i32>()
    }).sum()
}

/// `pawns` with the facts of pieces of `b`, if the net has them.
#[cfg(test)]
pub(crate) fn with(mut pawns: [Part; 2], rows: &super::Rows, b: &crate::Board) -> [Part; 2] {
    if let Some(t) = &rows.men {
        for (x, y) in pawns.iter_mut().zip(&from_scratch(t, b)) {
            x.0.iter_mut().zip(&y.0).for_each(|(x, y)| *x = x.wrapping_add(*y));
        }
    }
    pawns
}

/// The rows of `b` for perspective `p`, by the words of this module's head.
#[cfg(test)]
pub(crate) fn rows_of(b: &crate::Board, p: usize) -> Vec<usize> {
    let at = |s: usize| b.squares[s].map(|x| (x.color as usize, x.kind as usize));
    let step = |s: usize, df: i32, dr: i32| {
        let (f, r) = ((s % 8) as i32 + df, (s / 8) as i32 + dr);
        ((0..8).contains(&f) && (0..8).contains(&r)).then_some((r * 8 + f) as usize)
    };
    const KNIGHT: [(i32, i32); 8] = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];
    const DIAG: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    const LINE: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    // What a man of side `c` and kind `k` attacks from `s`, stopped by what `stops` says.
    let reach = |c: usize, k: usize, s: usize, stops: &dyn Fn(usize) -> bool| -> Vec<usize> {
        let (dirs, far): (Vec<(i32, i32)>, bool) = match k {
            0 => (if c == 0 { vec![(-1, 1), (1, 1)] } else { vec![(-1, -1), (1, -1)] }, false),
            1 => (KNIGHT.to_vec(), false),
            2 => (DIAG.to_vec(), true),
            3 => (LINE.to_vec(), true),
            _ => ([DIAG, LINE].concat(), k == 4),
        };
        let mut v = Vec::new();
        for (df, dr) in dirs {
            let mut t = step(s, df, dr);
            while let Some(x) = t {
                v.push(x);
                t = if far && !stops(x) { step(x, df, dr) } else { None };
            }
        }
        v
    };
    let any = |x: usize| at(x).is_some();
    // By square: the (side, kind) of each man that attacks it.
    let mut by = vec![Vec::new(); 64];
    for s in 0..64 {
        if let Some((c, k)) = at(s) {
            reach(c, k, s, &any).into_iter().for_each(|t| by[t].push((c, k)));
        }
    }
    let on = |t: usize, c: usize, kinds: &[usize]| by[t].iter().any(|x| x.0 == c && kinds.contains(&x.1));
    const ALL: [usize; 6] = [0, 1, 2, 3, 4, 5];
    let mut v = Vec::new();
    for s in 0..64 {
        let Some((c, k)) = at(s) else { continue };
        let side = c ^ p;
        if k == 5 {
            let ring: Vec<usize> = reach(c, 5, s, &any).into_iter().filter(|&t| on(t, 1 - c, &ALL)).collect();
            let weak = ring.iter().filter(|&&t| !on(t, c, &[0, 1, 2, 3, 4])).count();
            let open = reach(c, 4, s, &|t| at(t).is_some_and(|x| x.1 == 0)).len() / 2;
            v.extend([ring.len(), 9 + weak, 18 + open.min(15)].map(|x| side * 38 + x));
            for from in 1..5 {
                if reach(c, from, s, &any).into_iter().any(|t| on(t, 1 - c, &[from]) && !on(t, c, &ALL) && at(t).is_none_or(|x| x.0 == c)) {
                    v.push(side * 38 + 33 + from);
                }
            }
        } else if k > 0 {
            let n = reach(c, k, s, &any).into_iter().filter(|&t| at(t).is_none_or(|x| x.0 != c) && !on(t, 1 - c, &[0])).count();
            let row = KING + side * 128 + (k - 1) * 32 + n;
            if v.iter().filter(|x| **x == row).count() < 3 {
                v.push(row);
            }
        }
    }
    for c in 0..2 {
        for k in 0..5 {
            let lesser: &[usize] = [&[][..], &[0], &[0], &[0, 1, 2], &[0, 1, 2, 3]][k];
            let mine: Vec<usize> = (0..64).filter(|&s| at(s) == Some((c, k))).collect();
            let bare = mine.iter().filter(|&&s| on(s, 1 - c, &ALL) && !on(s, c, &ALL)).count();
            let hit = mine.iter().filter(|&&s| on(s, 1 - c, lesser)).count();
            for (i, n) in [bare, hit].into_iter().enumerate() {
                if n > 0 {
                    v.push(KING + MOB + (((c ^ p) * 5 + k) * 2 + i) * 3 + n.min(3) - 1);
                }
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each bit has its row, each row of kings and loose pieces one bit, each of mobility three; both sides use all.
    #[test]
    fn rows_are_apart() {
        for p in 0..2 {
            let mut times = vec![0; ROWS];
            (0..64 * N).map(|b| row_of(p, b / 64, b % 64)).filter(|r| *r < ROWS).for_each(|r| times[r] += 1);
            for (r, n) in times.into_iter().enumerate() {
                assert_eq!(n, if (KING..KING + MOB).contains(&r) { PLANES } else { 1 }, "{r}");
            }
        }
        let _ = (hot::FILES, std::mem::size_of::<Extra>());
    }
}
