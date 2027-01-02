//! Facts of pieces (nets trained with `--hot files,king,mob,loose --hot-side right --piece-cols 32`, docs/piece-facts.md):
//! 392 rows behind the 72 facts of files, on the 32 free columns of each half next to those of the pawn pairs.
//!
//! - 76 of the kings, 38 each: how many squares round it the enemy attacks (0 to 8); how many of these no other man of its
//!   side covers; half the squares a queen on its place would reach among pawns only (up to 15); a safe check by a
//!   knight, bishop, rook or queen.
//! - 256 of mobility: for each knight, bishop, rook and queen the squares it attacks, without its own side's men and those
//!   that enemy pawns attack; by side, kind and number.
//! - 60 of loose pieces: by side and kind how many (1, 2, 3 or more) are attacked and not covered, or attacked by a
//!   lesser man.
//!
//! None of them names a square. They are added afresh at each evaluation, from the attack sets that the relations hold:
//! nothing is kept from ply to ply, and nothing is looked for. Facts that go together have one entry for all their
//! combinations, and an entry holds what both sides add, so there are as many entries as pieces and ten more, whatever
//! the facts are, and no branch depends on them.

use super::pairs::{self, Part};
use super::{hot, Seen, COLS, NOT_A, NOT_H};
use crate::bitboard::{king_attacks, knight_attacks, lines_apart, BoardBB};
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
/// The mark in the header's byte of column numbers.
pub(super) const MARK: u8 = 16;
const _: () = assert!(!ON || pairs::FACTS && pairs::NEURONS == 64 && super::EMBEDDED_NARROW & MARK != 0, "net/rel.bin: facts of pieces go with facts of files behind pawn pairs on 64 columns, and on 32 themselves");

/// For prices only (`MEN_PART`, with rows of zeros): 1 the pawns' lanes copied alone, 2 also the facts of mobility and the sets
/// attacked, 3 also those of kings, 4 also of loose pieces, each worked out but not added; 5 all but the sharing with
/// `State::maps`; without it all.
const PART: u8 = match option_env!("MEN_PART") { Some(s) => s.as_bytes()[0] - b'0', None => 9 };
pub(super) const SHARE: bool = PART > 5;

/// Neurons of a half that they feed, behind the pairs', and lanes of a sum.
pub(crate) const NEURONS: usize = 32;
const LANES: usize = 2 * NEURONS;
/// Lanes of a `Block`: on x86 the kernels take 128 at a time, so the pawns' next 64 come along.
const STEP: usize = if cfg!(target_arch = "x86_64") { 128 } else { LANES };
/// The pawns' sums and those of the facts of pieces on the lanes of one perspective that these feed.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub(crate) struct Block([i16; if ON { STEP } else { 0 }]);
impl Block {
    pub(crate) const ZERO: Block = Block([0; if ON { STEP } else { 0 }]);

    #[cfg(test)]
    pub(crate) fn of(part: &Part) -> Block {
        let mut b = Block::ZERO;
        if ON {
            part.0.iter().enumerate().for_each(|(l, x)| if let Some(i) = in_block(l) { b.0[i] = *x });
        }
        b
    }
}

/// Where lane `l` of a `Part` is in a `Block`, if it is there.
#[inline(always)]
pub(crate) const fn in_block(l: usize) -> Option<usize> {
    const FROM: usize = pairs::NEURONS;
    if cfg!(target_arch = "x86_64") {
        if l >= 2 * FROM && l < 2 * FROM + STEP { Some(l - 2 * FROM) } else { None }
    } else if l % (COLS / 2) >= FROM && l % (COLS / 2) < FROM + NEURONS {
        Some(l / (COLS / 2) * NEURONS + l % (COLS / 2) - FROM)
    } else {
        None
    }
}

/// What one entry adds: to white's sums, then to black's.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Entry([[i16; LANES]; 2]);

/// The same of a piece's mobility, one row for each side, in bytes: of 32 lanes, lane `j` is the low byte of word `j`, plus
/// 128, lane `16 + j` the high byte (as `super::WORDS`; elsewhere than on x86 the lanes in order). 32 entries for each code
/// of a piece (`Codes`), by the number of squares.
#[repr(C, align(128))]
#[derive(Clone, Copy)]
struct Reach([[u8; LANES]; 2]);
const BYTES: bool = cfg!(target_feature = "avx2");
const fn byte_of(lane: usize) -> usize {
    if BYTES { lane / 32 * 32 + lane % 16 * 2 + lane % 32 / 16 } else { lane }
}

// The entries: the first is empty, and stands for all loose pieces that are none, so that these stay one entry's lines. Then
// by side for the king's squares attacked and uncovered, for its open lines and checks, and by side and kind for its loose
// pieces.
const KINGS: usize = 1;
const OPEN: usize = KINGS + 2 * 81;
const LOST: usize = OPEN + 2 * 256;
/// For each side: 16 of pawns, then knights and bishops together, rooks and queens together.
const PAIR: usize = 16 + 2 * 256;
const ENTRIES: usize = LOST + 2 * PAIR;

#[derive(Clone)]
pub(crate) struct Table {
    e: HugeBuf<Entry>,
    reach: HugeBuf<Reach>,
    /// The file's rows by lane of a `Part`.
    #[cfg(test)]
    raw: Vec<[i16; COLS]>,
}

impl Table {
    /// `b`: the file's rows. `slot(q)`: the place of the file's pair `q` of neurons in the engine's order.
    pub(super) fn from_bytes(b: &[u8], slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        assert_eq!(b.len(), ROWS * COLS);
        let mut raw = vec![[0i16; COLS]; ROWS];
        for (j, x) in (0..COLS).map(|j| (j, lane(j / (COLS / 2) * (H / 2) + slot(COLS / 2 + j % (COLS / 2))))) {
            let l = Part::at(x).ok_or("the neuron order takes a free column out of its half's second")?;
            for (raw, src) in raw.iter_mut().zip(b.chunks_exact(COLS)) {
                raw[l] = src[j] as i8 as i16;
                if src[j] as i8 == i8::MIN || src[j] != 0 && !(pairs::NEURONS..pairs::NEURONS + NEURONS).contains(&(j % (COLS / 2))) {
                    return Err("facts of pieces: a value beyond -127 to 127, or in a column that they do not feed".into());
                }
                if src[j] != 0 && in_block(l).is_none_or(|i| i >= LANES) {
                    return Err("the neuron order takes a column of the facts of pieces out of its place".into());
                }
            }
        }
        // SAFETY: all-zero is valid.
        let mut e = unsafe { crate::nnue::head::hot_table::<Entry>(ENTRIES) };
        // SAFETY: as above.
        let mut reach = unsafe { crate::nnue::head::hot_table::<Reach>(16 * 32) };
        for (i, to) in reach[..16 * 32].iter_mut().enumerate() {
            let (c, k, n) = (i / 256, i / 32 % 8, i % 32);
            for (p, to) in to.0.iter_mut().enumerate() {
                for l in 0..LANES {
                    let x = if (1..5).contains(&k) { let row = &raw[KING + (c ^ p) * (MOB / 2) + (k - 1) * 32 + n]; (0..COLS).find(|&f| in_block(f) == Some(l)).map_or(0, |f| row[f]) } else { 0 };
                    to[byte_of(l)] = x as u8 ^ if BYTES && byte_of(l) % 2 == 0 { 0x80 } else { 0 };
                }
            }
        }
        // Entry `i`: the sum of some facts of side `c`, by their numbers as an own man's.
        let mut put = |i: usize, c: usize, facts: &[usize]| {
            for (p, to) in e[i].0.iter_mut().enumerate() {
                for &f in facts {
                    let other = if f < KING { KING / 2 } else { LOOSE / 2 };
                    let row = &raw[f + (c ^ p) * other];
                    (0..COLS).filter_map(|l| in_block(l).filter(|&i| i < LANES).map(|i| (l, i))).for_each(|(l, i)| to[i] += row[l]);
                }
            }
        };
        for c in 0..2 {
            for (ring, weak) in (0..9).flat_map(|r| (0..9).map(move |w| (r, w))) {
                put(KINGS + c * 81 + ring * 9 + weak, c, &[ring, 9 + weak]);
            }
            for (open, checks) in (0..16).flat_map(|o| (0..16).map(move |k| (o, k))) {
                let on: Vec<usize> = std::iter::once(18 + open).chain((0..4).filter(|i| checks >> i & 1 == 1).map(|i| 34 + i)).collect();
                put(OPEN + c * 256 + open * 16 + checks, c, &on);
            }
            // `x`: two bits for how many are bare, two for how many are hit, of kind `k`.
            let lost = |k: usize, x: usize| [(0, x / 4), (1, x % 4)].into_iter().filter(|x| x.1 > 0).map(move |(i, n)| KING + MOB + (k * 2 + i) * 3 + n - 1);
            (0..16).for_each(|x| put(LOST + c * PAIR + x, c, &lost(0, x).collect::<Vec<_>>()));
            for (i, k) in [(0, 1), (1, 3)] {
                (0..256).for_each(|x| put(LOST + c * PAIR + 16 + i * 256 + x, c, &lost(k, x / 16).chain(lost(k + 1, x % 16)).collect::<Vec<_>>()));
            }
        }
        Ok(Table { e, reach, #[cfg(test)] raw })
    }

    /// The blocks of both sides for the board `b`, whose attack sets and codes are in `s`: the pawns' sums `pawns` and all
    /// facts of pieces. `hit`: the squares attacked, by code of the attacker, pawns and kings included.
    #[inline(always)]
    pub(super) fn blocks(&self, b: &BoardBB, s: &Seen, pawns: [*const Part; 2], out: &mut [Block; 2], hit: &mut [u64; 16]) {
        if !ON {
            return;
        }
        let p = &b.pieces;
        let pawn = [(p[0][0] << 7) & NOT_H | (p[0][0] << 9) & NOT_A, (p[1][0] >> 9) & NOT_H | (p[1][0] >> 7) & NOT_A];
        let king = [0, 1].map(|c| p[c][5].trailing_zeros() as usize & 63);
        let free = [!b.occ[0] & !pawn[1], !b.occ[1] & !pawn[0]];
        *hit = [0; 16];
        if PART == 1 {
            // SAFETY: as below.
            return unsafe { Sum::zero().with(pawns, out) };
        }
        let (e, reach) = (self.e.as_ptr(), self.reach.as_ptr());
        // Mobility, in a loop of its own, so that its sums stay in registers.
        let mut moves = Moves::zero();
        let mut x = s.victims & !(p[0][0] | p[1][0]);
        while x != 0 {
            let q = x.trailing_zeros() as usize;
            x &= x - 1;
            let (code, a) = (s.codes[q] as usize & 15, s.att[q]);
            hit[code] |= a;
            // SAFETY: an entry of the table; a set has at most 27 squares.
            let one = unsafe { reach.add(code * 32 + (a & free[code >> 3]).count_ones() as usize) };
            if PART < 5 {
                std::hint::black_box(one);
            } else {
                // SAFETY: as above.
                moves.add(unsafe { &*one });
            }
        }
        for c in 0..2 {
            (hit[c * 8], hit[c * 8 + 5]) = (pawn[c], king_attacks(king[c]));
        }
        // Then which entries the others are, and their sum at the end.
        let mut list = [0usize; 10];
        if PART > 2 {
            let men = [0, 8].map(|c| hit[c + 1] | hit[c + 2] | hit[c + 3] | hit[c + 4]);
            let all = [0, 1].map(|c| men[c] | pawn[c] | hit[c * 8 + 5]);
            for c in 0..2 {
                let (k, foe) = (king[c], (1 - c) * 8);
                let ring = hit[c * 8 + 5] & all[1 - c];
                let weak = ring & !men[c] & !pawn[c];
                let (d, r) = lines_apart(k, p[0][0] | p[1][0]);
                let open = ((d | r).count_ones() as usize / 2).min(15);
                // Squares from which the enemy gives check, that he reaches and we do not cover.
                let (d, r) = lines_apart(k, b.occ[0] | b.occ[1]);
                let safe = !all[c] & !b.occ[1 - c];
                let on = |m: u64| (m & safe != 0) as usize;
                let checks = on(knight_attacks(k) & hit[foe + 1]) | on(d & hit[foe + 2]) << 1 | on(r & hit[foe + 3]) << 2 | on((d | r) & hit[foe + 4]) << 3;
                list[c * 5] = KINGS + c * 81 + ring.count_ones() as usize * 9 + weak.count_ones() as usize;
                list[c * 5 + 1] = OPEN + c * 256 + open * 16 + checks;
                if PART == 3 {
                    continue;
                }
                let bare = all[1 - c] & !all[c];
                let minor = pawn[1 - c] | hit[foe + 1] | hit[foe + 2];
                let n = |k: usize, m: u64| (p[c][k] & m).count_ones().min(3) as usize;
                let two = |k: usize, lesser: u64| n(k, bare) * 4 + n(k, lesser);
                let at = |from: usize, x: usize| if x == 0 { 0 } else { LOST + c * PAIR + from + x };
                list[c * 5 + 2] = at(0, n(0, bare) * 4);
                list[c * 5 + 3] = at(16, two(1, pawn[1 - c]) * 16 + two(2, pawn[1 - c]));
                list[c * 5 + 4] = at(16 + 256, two(3, minor) * 16 + two(4, minor | hit[foe + 3]));
            }
        }
        let mut sum = moves.sum();
        if PART < 5 {
            std::hint::black_box(&list);
        } else {
            for i in list {
                // SAFETY: entries of the table, by the numbers above.
                sum.add(unsafe { &*e.add(i) });
            }
        }
        // SAFETY: the pawns' sums, which stay as they are during an evaluation (`pairs::Cache::sums`).
        unsafe { sum.with(pawns, out) };
    }
}

/// The pawns' sums alone.
#[cold]
pub(super) fn alone(pawns: [*const Part; 2], out: &mut [Block; 2]) {
    // SAFETY: the pawns' sums, which stay as they are during an evaluation (`pairs::Cache::sums`).
    unsafe { Sum::zero().with(pawns, out) }
}

/// Both sides' sums of mobility, in registers: of bytes, as `super::sum256` has them.
#[cfg(target_feature = "avx2")]
struct Moves {
    all: [std::arch::x86_64::__m256i; 4],
    hi: [std::arch::x86_64::__m256i; 4],
    n: i16,
}
#[cfg(target_feature = "avx2")]
impl Moves {
    #[inline(always)]
    fn zero() -> Self {
        // SAFETY: AVX2 is enabled for the whole build.
        let z = unsafe { [std::arch::x86_64::_mm256_setzero_si256(); 4] };
        Moves { all: z, hi: z, n: 0 }
    }
    #[inline(always)]
    fn add(&mut self, r: &Reach) {
        use std::arch::x86_64::*;
        for i in 0..4 {
            // SAFETY: AVX2 as above; four aligned vectors.
            unsafe {
                let v = _mm256_load_si256((r as *const Reach as *const __m256i).add(i));
                self.all[i] = _mm256_add_epi16(self.all[i], v);
                self.hi[i] = _mm256_add_epi16(self.hi[i], _mm256_srai_epi16::<8>(v));
            }
        }
        self.n += 128;
    }
    #[inline(always)]
    fn sum(self) -> Sum {
        use std::arch::x86_64::*;
        let mut s = Sum::zero();
        for i in 0..4 {
            // SAFETY: AVX2 as above.
            unsafe {
                s.0[2 * i] = _mm256_sub_epi16(_mm256_sub_epi16(self.all[i], _mm256_slli_epi16::<8>(self.hi[i])), _mm256_set1_epi16(self.n));
                s.0[2 * i + 1] = self.hi[i];
            }
        }
        s
    }
}
#[cfg(not(target_feature = "avx2"))]
struct Moves(Sum);
#[cfg(not(target_feature = "avx2"))]
impl Moves {
    #[inline(always)]
    fn zero() -> Self {
        Moves(Sum::zero())
    }
    #[inline(always)]
    fn add(&mut self, r: &Reach) {
        for (a, b) in self.0.0.0.as_flattened_mut().iter_mut().zip(r.0.as_flattened()) {
            *a = a.wrapping_add(*b as i8 as i16);
        }
    }
    #[inline(always)]
    fn sum(self) -> Sum {
        self.0
    }
}

/// Both sides' sums of entries, in registers.
#[cfg(target_feature = "avx2")]
#[derive(Clone, Copy)]
struct Sum([std::arch::x86_64::__m256i; 8]);
#[cfg(target_feature = "avx2")]
impl Sum {
    #[inline(always)]
    fn zero() -> Self {
        // SAFETY: AVX2 is enabled for the whole build.
        Sum(unsafe { [std::arch::x86_64::_mm256_setzero_si256(); 8] })
    }
    #[inline(always)]
    fn add(&mut self, e: &Entry) {
        use std::arch::x86_64::*;
        let p = e as *const Entry as *const __m256i;
        for (i, v) in self.0.iter_mut().enumerate() {
            // SAFETY: AVX2 as above; an entry is eight aligned vectors.
            *v = unsafe { _mm256_add_epi16(*v, _mm256_load_si256(p.add(i))) };
        }
    }
    /// # Safety
    /// `pawns` are valid.
    #[inline(always)]
    unsafe fn with(self, pawns: [*const Part; 2], out: &mut [Block; 2]) {
        use std::arch::x86_64::*;
        for side in 0..2 {
            let (from, to) = ((pawns[side] as *const i16).wrapping_add(2 * pairs::NEURONS) as *const __m256i, out[side].0.as_mut_ptr() as *mut __m256i);
            for i in 0..STEP / 16 {
                // SAFETY: both are aligned to 64 bytes and as long.
                unsafe {
                    let v = _mm256_load_si256(from.add(i));
                    _mm256_store_si256(to.add(i), if i < 4 { _mm256_add_epi16(v, self.0[side * 4 + i]) } else { v });
                }
            }
        }
    }
}
#[cfg(not(target_feature = "avx2"))]
#[derive(Clone, Copy)]
struct Sum(Entry);
#[cfg(not(target_feature = "avx2"))]
impl Sum {
    #[inline(always)]
    fn zero() -> Self {
        Sum(Entry([[0; LANES]; 2]))
    }
    #[inline(always)]
    fn add(&mut self, e: &Entry) {
        for (a, b) in self.0.0.as_flattened_mut().iter_mut().zip(e.0.as_flattened()) {
            *a = a.wrapping_add(*b);
        }
    }
    /// # Safety
    /// `pawns` are valid.
    #[inline(always)]
    unsafe fn with(self, pawns: [*const Part; 2], out: &mut [Block; 2]) {
        for side in 0..2 {
            // SAFETY: per the caller.
            let from = unsafe { &(*pawns[side]).0 };
            for l in (0..from.len()).step_by(16) {
                let Some(i) = in_block(l) else { continue };
                for j in 0..16 {
                    out[side].0[i + j] = from[l + j].wrapping_add(if i < LANES { self.0.0[side][i + j] } else { 0 });
                }
            }
        }
    }
}

/// `pawns` with the facts of pieces of `b`, if the net has them, worked out piece by piece and square by square.
#[cfg(test)]
pub(crate) fn with(mut pawns: [Part; 2], rows: &super::Rows, b: &crate::Board) -> [Part; 2] {
    if let Some(t) = &rows.men {
        for (p, x) in pawns.iter_mut().enumerate() {
            for r in rows_of(b, p) {
                x.0.iter_mut().zip(&t.raw[r]).for_each(|(x, y)| *x = x.wrapping_add(*y));
            }
        }
    }
    pawns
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
            v.push(KING + side * 128 + (k - 1) * 32 + n);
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
