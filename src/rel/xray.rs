//! Inputs through one blocker (nets trained with `--rel full --xray`, docs/xray-inputs.md): one feature per triple
//! (S, B, T) where S is a bishop, rook or queen, B the first piece it meets on a ray and T the next piece behind B. So
//! pins, skewers, discovered attacks and batteries. By S's colour and kind, B's colour and kind, T's colour and kind
//! (kings included, unlike in the relations) and B's square. The rows follow the relation rows in the same file and add
//! to the same columns, or only to the first of them (`NEURONS`); a file without them leaves all of this unused.
//!
//! On all of these columns their rows lie behind the relations' and go through the same pass over the sums. On fewer they
//! have a table and a pass of their own, over the same sums.
//!
//! Nothing about them is kept with a position but where its sliders stand. A triple is the first two pieces on a ray, and
//! differs between two positions only if a square changed on that ray up to the second piece (or its slider did). For all
//! rays of a slider at once that is a few operations on the two boards and the squares that changed (`Boards::rays`), so
//! every slider is asked. Rays that run down are looked at from the other end, on boards turned by 180 degrees: then the
//! next piece is the lowest bit on all of them.

use super::{in_steps, place, prefetch, sum, Extra, Found, Line, Lists, Rows, Seen, AHEAD, COLS, EMBEDDED_NARROW, HAS, LIST, ROOM, STEP, WORDS};
use crate::bitboard::BoardBB;
use crate::hugemem::HugeBuf;
use crate::nnue::head::lane;
use crate::nnue::H;

/// Whether this build knows them: the embedded net has them (tests always do).
pub(super) const ON: bool = HAS.xray || cfg!(test);

/// Neurons of a half of the accumulator that the triples feed: all that relations do, or only the first of them (nets
/// trained with `--xray-cols`).
pub(crate) const NEURONS: usize = if EMBEDDED_NARROW >> 4 == 0 { COLS / 2 } else { 32 * (EMBEDDED_NARROW >> 4) as usize };
const _: () = assert!(NEURONS == 64 || NEURONS == 128 || NEURONS == COLS / 2);
/// Bytes of a row, and lanes.
const WIDTH: usize = 2 * NEURONS;
/// Whether the rows are among the relations' (`Rows::w`), and their lists.
pub(super) const JOINED: bool = WIDTH == COLS;

/// 2 colours x 3 kinds of slider, 12 blockers, 12 targets, 64 squares of the blocker.
pub(crate) const ROWS: usize = 2 * 3 * 12 * 12 * 64;

/// The row among these (the file's order). `slider`, `blocker`, `target`: colour (0 = the perspective's own) * 8 + kind;
/// `b`: the blocker's square, seen from the perspective.
#[cfg(test)]
pub(crate) fn index(slider: usize, blocker: usize, target: usize, b: usize) -> usize {
    let twelve = |c: usize| (c >> 3 & 1) * 6 + (c & 7);
    let s = (slider >> 3 & 1) * 3 + (slider & 7) - 2;
    ((s * 12 + twelve(blocker)) * 12 + twelve(target)) * 64 + b
}

/// By code (`Codes`): the byte in the rows that a slider, a blocker or a target of this code adds, for white's rows in the
/// low half and for black's in the high one.
const PARTS: [[u64; 16]; 3] = {
    let mut t = [[0; 16]; 3];
    let mut i = 0;
    while i < 32 {
        let (code, p) = (i / 2, i % 2);
        // Black sees the other colour.
        let (c, k) = ((code >> 3) ^ p, code & 7);
        if k < 6 {
            let width = (64 * WIDTH as u64) << (32 * p);
            if k >= 2 && k < 5 {
                t[0][code] += (c * 3 + k - 2) as u64 * 144 * width;
            }
            t[1][code] += (c * 6 + k) as u64 * 12 * width;
            t[2][code] += (c * 6 + k) as u64 * width;
        }
        i += 1;
    }
    t
};

/// By square: the squares north, north-east, north-west and east of it, so those of higher numbers.
#[repr(align(32))]
struct Rays([u64; 4]);
static RAYS: [Rays; 64] = {
    let mut t = [const { Rays([0; 4]) }; 64];
    let mut i = 0;
    while i < 256 {
        let (s, d) = (i / 4, i % 4);
        let (df, dr) = [(0, 1), (1, 1), (-1, 1), (1, 0)][d];
        let (mut f, mut r) = ((s % 8) as i32 + df, (s / 8) as i32 + dr);
        while f >= 0 && f < 8 && r < 8 {
            t[s].0[d] |= 1 << (8 * r + f);
            (f, r) = (f + df, r + dr);
        }
        i += 1;
    }
    t
};
/// Which of the rays of `RAYS`, and whether those of the turned board, a bit of `Boards::rays` stands for: the order in which vectors give them.
const RAY: [(usize, bool); 8] = if cfg!(target_feature = "avx2") {
    [(0, false), (1, false), (0, true), (1, true), (2, false), (3, false), (2, true), (3, true)]
} else {
    [(0, false), (1, false), (2, false), (3, false), (0, true), (1, true), (2, true), (3, true)]
};
#[inline(always)]
fn ray(i: usize) -> (usize, bool) {
    let r = if cfg!(target_feature = "avx2") { (i & 1 | i >> 1 & 2, i & 2 != 0) } else { (i & 3, i & 4 != 0) };
    debug_assert!(r == RAY[i]);
    r
}
/// By code: the bits of the rays a piece slides on.
const SLIDES: [u8; 16] = {
    let mut t = [0; 16];
    let mut i = 0;
    while i < 8 {
        let bit = 1 << i;
        let own = if matches!(RAY[i].0, 1 | 2) { bit } else { 0 };
        t[2] |= own;
        t[3] |= bit ^ own;
        t[4] |= bit;
        i += 1;
    }
    (t[10], t[11], t[12]) = (t[2], t[3], t[4]);
    t
};

/// The pieces of two positions and the squares where they differ, and all three turned by 180 degrees.
struct Boards {
    /// Of the old position and the new one, each also turned.
    occ: [[u64; 2]; 2],
    #[cfg(target_feature = "avx2")]
    v: [[std::arch::x86_64::__m256i; 2]; 3],
    #[cfg(not(target_feature = "avx2"))]
    at: [u64; 2],
}

impl Boards {
    #[inline(always)]
    fn new(old: u64, new: u64, at: u64) -> Self {
        #[cfg(target_feature = "avx2")]
        // SAFETY: AVX2 is enabled for the whole build.
        return unsafe {
            use std::arch::x86_64::*;
            let all = _mm256_set_epi64x(0, at as i64, new as i64, old as i64);
            // The bytes in reverse order, and then the bits of each, by halves.
            let order = _mm256_setr_epi8(7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8);
            let bits = _mm256_setr_epi8(0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15, 0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15);
            let low = _mm256_set1_epi8(15);
            let t = _mm256_shuffle_epi8(all, order);
            let (lo, hi) = (_mm256_shuffle_epi8(bits, _mm256_and_si256(t, low)), _mm256_shuffle_epi8(bits, _mm256_and_si256(_mm256_srli_epi16::<4>(t), low)));
            let turned = _mm256_or_si256(_mm256_slli_epi16::<4>(lo), hi);
            let v = [
                [_mm256_permute4x64_epi64::<0>(all), _mm256_permute4x64_epi64::<0>(turned)],
                [_mm256_permute4x64_epi64::<0b01_01_01_01>(all), _mm256_permute4x64_epi64::<0b01_01_01_01>(turned)],
                [_mm256_permute4x64_epi64::<0b10_10_10_10>(all), _mm256_permute4x64_epi64::<0b10_10_10_10>(turned)],
            ];
            let x = _mm256_castsi256_si128(turned);
            Boards { occ: [[old, _mm_cvtsi128_si64(x) as u64], [new, _mm_extract_epi64::<1>(x) as u64]], v }
        };
        #[cfg(not(target_feature = "avx2"))]
        return Boards { occ: [[old, old.reverse_bits()], [new, new.reverse_bits()]], at: [at, at.reverse_bits()] };
    }

    /// The rays from `s` with at least two pieces and a changed square up to the second of them, on the old board and on
    /// the new one; and those with two pieces, whatever changed.
    #[inline(always)]
    fn rays(&self, s: usize) -> [(u8, u8); 2] {
        let from = [&RAYS[s & 63], &RAYS[s & 63 ^ 63]];
        #[cfg(target_feature = "avx2")]
        // SAFETY: AVX2 is enabled for the whole build; the rays of a square are 32 aligned bytes.
        return unsafe {
            use std::arch::x86_64::*;
            let (ones, zero) = (_mm256_set1_epi64x(-1), _mm256_setzero_si256());
            let from = from.map(|r| _mm256_load_si256(r.0.as_ptr() as *const __m256i));
            let at = [_mm256_and_si256(self.v[2][0], from[0]), _mm256_and_si256(self.v[2][1], from[1])];
            let bits = |x: [__m256i; 2]| !_mm256_movemask_ps(_mm256_shuffle_ps::<0b10_00_10_00>(_mm256_castsi256_ps(x[0]), _mm256_castsi256_ps(x[1]))) as u8;
            [0, 1].map(|b| {
                // The pieces without the first; what lies up to the second.
                let behind = [0, 1].map(|h| {
                    let on = _mm256_and_si256(self.v[b][h], from[h]);
                    _mm256_and_si256(on, _mm256_add_epi64(on, ones))
                });
                let changed = [0, 1].map(|h| _mm256_and_si256(at[h], _mm256_xor_si256(behind[h], _mm256_add_epi64(behind[h], ones))));
                let two = bits(behind.map(|x| _mm256_cmpeq_epi64(x, zero)));
                (two & bits(changed.map(|x| _mm256_cmpeq_epi64(x, zero))), two)
            })
        };
        #[cfg(target_arch = "aarch64")]
        // SAFETY: NEON is baseline.
        return unsafe {
            use std::arch::aarch64::*;
            let ones = vdupq_n_u64(!0);
            let load = |i: usize| vld1q_u64(from[i / 2].0.as_ptr().add(i % 2 * 2));
            let weights = vld1q_u16([1, 2, 4, 8, 16, 32, 64, 128].as_ptr());
            let bits = |x: [uint64x2_t; 4]| vaddvq_u16(vandq_u16(vuzp1q_u16(vreinterpretq_u16_u32(vuzp1q_u32(vreinterpretq_u32_u64(x[0]), vreinterpretq_u32_u64(x[1]))), vreinterpretq_u16_u32(vuzp1q_u32(vreinterpretq_u32_u64(x[2]), vreinterpretq_u32_u64(x[3])))), weights)) as u8;
            [0, 1].map(|b| {
                let behind = [0, 1, 2, 3].map(|i| {
                    let on = vandq_u64(vdupq_n_u64(self.occ[b][i / 2]), load(i));
                    vandq_u64(on, vaddq_u64(on, ones))
                });
                let changed = [0, 1, 2, 3].map(|i| vtstq_u64(vandq_u64(vdupq_n_u64(self.at[i / 2]), load(i)), veorq_u64(behind[i], vaddq_u64(behind[i], ones))));
                let two = bits(behind.map(|x| vtstq_u64(x, x)));
                (two & bits(changed), two)
            })
        };
        #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
        return [0, 1].map(|b| {
            let (mut changed, mut two) = (0, 0);
            for i in 0..8 {
                let (d, turned) = ray(i);
                let (line, h) = (from[turned as usize].0[d], turned as usize);
                let on = line & self.occ[b][h];
                let behind = on & on.wrapping_sub(1);
                two |= ((behind != 0) as u8) << i;
                changed |= ((line & self.at[h] & (behind ^ behind.wrapping_sub(1)) != 0) as u8) << i;
            }
            (changed & two, two)
        });
    }
}

/// Where a net's rows are.
#[derive(Clone)]
pub(super) enum Triples {
    /// In `Rows::w` from this row on.
    Joined(usize),
    /// In a table of their own: for the first neurons of both halves, each byte at its `place`.
    Narrow(HugeBuf<Line>),
}

impl Triples {
    /// `b`: the file's rows, `COLS` bytes each. `slot(q)`: the place of the file's pair `q` of neurons in the engine's order.
    pub(super) fn narrow(b: &[u8], slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        assert_eq!(b.len(), ROWS * COLS);
        let mut to = [None; COLS];
        for (j, to) in to.iter_mut().enumerate() {
            // On x86 the first neurons of both halves are the first lanes; elsewhere the two halves are apart.
            *to = match Extra::at(lane(j / (COLS / 2) * (H / 2) + slot(j % (COLS / 2)))) {
                Some(c) if cfg!(target_arch = "x86_64") => (c < WIDTH).then(|| place(c)),
                Some(c) => (c % (COLS / 2) < NEURONS).then(|| place(c / (COLS / 2) * NEURONS + c % (COLS / 2))),
                None => return Err("the neuron order takes a relation column out of its half's first".into()),
            };
        }
        // SAFETY: all-zero is valid.
        let mut w = unsafe { crate::nnue::head::hot_table::<Line>(ROWS * WIDTH / 64) };
        for (to_row, src) in w.chunks_exact_mut(WIDTH / 64).zip(b.chunks_exact(COLS)) {
            for (&x, &p) in src.iter().zip(&to) {
                match p {
                    _ if x as i8 == i8::MIN => return Err("inputs through a blocker: a value beyond -127 to 127".into()),
                    Some(p) => to_row[p / 64].0[p % 64] = x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 },
                    None if x == 0 => (),
                    None => return Err("inputs through a blocker: a value in a column that the header says is unused".into()),
                }
            }
        }
        Ok(Triples::Narrow(w))
    }

    /// Where the rows start, and the byte of the first.
    #[inline(always)]
    fn at(&self, rows: &Rows) -> (*const u8, u32) {
        match self {
            Triples::Joined(first) => (rows.w.as_ptr() as *const u8, (first * COLS) as u32),
            Triples::Narrow(w) => (w.as_ptr() as *const u8, 0),
        }
    }

    /// Adds the rows of `b` by the definition to the sums of perspective `p`.
    #[cfg(test)]
    pub(super) fn add_by_walking(&self, rows: &Rows, b: &crate::Board, p: usize, out: &mut Extra) {
        let (w, first) = self.at(rows);
        for i in by_walking(b, p) {
            let of = [first + (i * WIDTH) as u32];
            // SAFETY: a row of the table, and a valid sum.
            unsafe { step(w, out, Found { subs: &[], adds: &of }) };
        }
    }
}

/// Takes `l`, rows of `WIDTH` bytes at `w`, from and to the lanes they feed.
///
/// # Safety
/// As `sum`.
#[inline(always)]
unsafe fn step(w: *const u8, to: *mut Extra, l: Found) {
    let to = to as *mut i16;
    // SAFETY: per the caller; the lanes lie in the sum.
    unsafe {
        if cfg!(target_arch = "x86_64") || JOINED {
            sum::<WIDTH>(w, to, to, l);
        } else {
            sum::<NEURONS>(w, to, to, l);
            sum::<NEURONS>(w.add(NEURONS), to.add(COLS / 2), to.add(COLS / 2), l);
        }
    }
}

/// The lists of the triples if they have a pass of their own, by perspective: up to place `LIST` the rows to subtract, then
/// those to add.
pub(super) struct Narrow {
    row: [[u32; if ON && !JOINED { 2 * LIST } else { 0 }]; 2],
    gone: usize,
    n: usize,
}

impl Narrow {
    pub(super) const EMPTY: Narrow = Narrow { row: [[0; if ON && !JOINED { 2 * LIST } else { 0 }]; 2], gone: 0, n: 0 };

    /// # Safety
    /// `to` is a valid sum, and `diff` filled the lists with rows of `x`.
    #[inline(always)]
    pub(super) unsafe fn apply(&self, x: &Triples, p: usize, to: *mut Extra) {
        let (Triples::Narrow(w), true) = (x, self.gone + self.n > 0) else { return };
        let (subs, adds) = self.row[p][LIST - self.gone..LIST + self.n].split_at(self.gone);
        // SAFETY: per the caller.
        unsafe { step(w.as_ptr() as *const u8, to, Found { subs, adds }) };
    }
}

/// Notes the sliders of `b` in `s`, before `diff`.
#[inline(always)]
pub(super) fn sliders(b: &BoardBB, s: &mut Seen) {
    s.sliders = (2..5).fold(0, |m, k| m | b.pieces[0][k] | b.pieces[1][k]);
}

/// The triples of `old` that `new` lacks, and the reverse, to both ends of the lists that hold the relations', or
/// into their own (`JOINED`). `at`: where the two boards differ.
#[inline(never)]
pub(super) fn diff(rows: &Rows, x: &Triples, old: &Seen, new: &Seen, at: u64, flip: [usize; 2], l: &mut Lists) {
    let ((w, first), steps) = (x.at(rows), in_steps());
    let (olds, news) = (old.sliders, new.sliders);
    // At most eight a slider on either board.
    const { assert!(!ON || AHEAD == LIST) };
    assert!(ON && (l.gone <= l.n) && l.n + LIST <= ROOM);
    // SAFETY: the places behind the lists' middle; at most `LIST` rows are written on either side of it, in an array with room for as many.
    let to: [*mut u32; 2] = unsafe { if JOINED { l.row.each_mut().map(|r| r.as_mut_ptr().add(AHEAD)) } else { l.through.row.each_mut().map(|r| r.as_mut_ptr().add(LIST)) } };
    let base = if JOINED { l.n } else { 0 };
    let boards = Boards::new(old.occ, new.occ, at);
    let (first, turn) = (first as u64 * BOTH, flip[0] as u64 | (flip[1] as u64) << 32);
    let (mut gone, mut came) = (0, 0);
    let mut x = olds | news;
    while x != 0 {
        // Of eight sliders: which of their rays had and have triples that changed.
        let (mut was, mut is, mut of, mut n) = (0u64, 0u64, [0u8; 8], 0);
        while x != 0 && n < 64 {
            let s = x.trailing_zeros() as usize & 63;
            x &= x - 1;
            let on = |board: u64| (board >> s & 1).wrapping_neg() as u8;
            let moved = on(at);
            let [(gone, before), (came, after)] = boards.rays(s);
            was |= ((gone | before & moved) & SLIDES[old.codes[s] as usize & 15] & on(olds)) as u64 * (1 << n);
            is |= ((came | after & moved) & SLIDES[new.codes[s] as usize & 15] & on(news)) as u64 * (1 << n);
            of[n / 8] = s as u8;
            n += 8;
        }
        while was != 0 {
            let i = was.trailing_zeros() as usize;
            was &= was - 1;
            let row = numbers(old, &boards.occ[0], of[i / 8] as usize, i % 8, first, turn);
            gone += 1;
            // SAFETY: as above.
            unsafe { (0..2).for_each(|p| *to[p].sub(gone) = (row >> (32 * p)) as u32) };
        }
        while is != 0 {
            let i = is.trailing_zeros() as usize;
            is &= is - 1;
            let row = numbers(new, &boards.occ[1], of[i / 8] as usize, i % 8, first, turn);
            for p in 0..2 {
                let row = (row >> (32 * p)) as u32;
                // SAFETY: as above.
                unsafe { *to[p].add(base + came) = row };
                let row = w.wrapping_add(row as usize);
                if !JOINED {
                    (0..WIDTH / 64).for_each(|i| crate::tt::prefetch_line(unsafe { &*row.wrapping_add(64 * i) }));
                } else if steps {
                    prefetch::<0, STEP>(row);
                } else {
                    prefetch::<0, { COLS / 64 }>(row);
                }
            }
            came += 1;
        }
    }
    if JOINED {
        (l.ahead, l.n) = (gone, l.n + came);
    } else {
        (l.through.gone, l.through.n) = (gone, came);
    }
}

/// One in both halves.
const BOTH: u64 = 1 << 32 | 1;

/// Where the rows start, for both sides, of the triple of the slider on `s` along ray `i` (`RAY`), which has one. `occ`: the
/// board, also turned.
#[inline(always)]
fn numbers(seen: &Seen, occ: &[u64; 2], s: usize, i: usize, first: u64, turn: u64) -> u64 {
    let (d, turned) = ray(i);
    let back = if turned { 63 } else { 0 };
    let on = RAYS[(s ^ back) & 63].0[d] & occ[turned as usize];
    let (b, t) = (on.trailing_zeros() as usize ^ back, (on & on.wrapping_sub(1)).trailing_zeros() as usize ^ back);
    let part = |k: usize, s: usize| PARTS[k][seen.codes[s & 63] as usize & 15];
    // No half overflows: the table is smaller than 4 GB.
    first + part(0, s) + part(1, b) + part(2, t) + (b as u64 * BOTH ^ turn) * WIDTH as u64
}

/// The definition: the rows of the triples of `b` for perspective `p`, found by walking the rays.
#[cfg(test)]
pub(super) fn by_walking(b: &crate::Board, p: usize) -> Vec<usize> {
    let at = |s: usize| b.squares[s].map(|x| (x.color as usize, x.kind as usize));
    let king = b.bb.pieces[p][5].trailing_zeros() as usize;
    let flip = if p == 1 { 56 } else { 0 } ^ if king & 7 >= 4 { 7 } else { 0 };
    let mut out = Vec::new();
    for s in 0..64 {
        let Some((c, k)) = at(s) else { continue };
        let ways: &[(i32, i32)] = match k {
            2 => &[(1, 1), (1, -1), (-1, 1), (-1, -1)],
            3 => &[(1, 0), (0, 1), (-1, 0), (0, -1)],
            4 => &[(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (0, 1), (-1, 0), (0, -1)],
            _ => &[],
        };
        for (df, dr) in ways {
            let mut met = Vec::new();
            let (mut f, mut r) = ((s % 8) as i32 + df, (s / 8) as i32 + dr);
            while (0..8).contains(&f) && (0..8).contains(&r) && met.len() < 2 {
                let v = (8 * r + f) as usize;
                if at(v).is_some() {
                    met.push(v);
                }
                (f, r) = (f + df, r + dr);
            }
            if let [x, t] = met[..] {
                let own = |(c, k): (usize, usize)| (c != p) as usize * 8 + k;
                out.push(index(own((c, k)), own(at(x).unwrap()), own(at(t).unwrap()), x ^ flip));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The positions and rows that the trainer's test reads too (tools/nnue-trainer/src/rel.rs): per line a FEN, then the
    /// rows of the side to move and of the other side, in order.
    const FIXTURE: &str = include_str!("../../scripts/diag/xray/fixture.txt");

    #[test]
    fn rows_are_those_of_the_fixture() {
        for line in FIXTURE.lines() {
            let parts: Vec<&str> = line.split('|').collect();
            let mut b = crate::Board::new();
            b.set_fen(parts[0]);
            for (side, want) in parts[1..].iter().enumerate() {
                let mut got = by_walking(&b, b.side_to_move as usize ^ side);
                got.sort();
                let want: Vec<usize> = want.split_whitespace().map(|x| x.parse().unwrap()).collect();
                assert_eq!(got, want, "{line}");
            }
        }
    }

    #[test]
    fn rows_are_all_different_and_in_range() {
        let codes = [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13];
        let mut seen = std::collections::HashSet::new();
        for s in [2, 3, 4, 10, 11, 12] {
            for x in codes {
                for t in codes {
                    for b in 0..64 {
                        let i = index(s, x, t, b);
                        assert!(i < ROWS && seen.insert(i));
                        // What `diff` adds up, from both sides.
                        for p in 0..2 {
                            let part = |k: usize, c: usize| (PARTS[k][c ^ 8 * p] >> (32 * p)) as u32 as usize;
                            assert_eq!(part(0, s) + part(1, x) + part(2, t) + b * WIDTH, i * WIDTH);
                        }
                    }
                }
            }
        }
        assert_eq!(seen.len(), ROWS);
    }
}

#[cfg(test)]
mod agreement {
    use crate::nnue::{Active, Network, NnueState};
    use std::sync::Arc;

    /// For comparing with the trainer's `fen-eval` (scripts/diag/xray/agree.py): prints this engine's evaluations.
    #[test]
    #[ignore = "a tool: XRAY_NET and XRAY_FENS name the files"]
    fn evaluations() {
        let file = |name: &str| std::fs::read(std::env::var(name).unwrap()).unwrap();
        let net = Arc::new(Network::from_bytes(&file("XRAY_NET")).unwrap());
        for fen in String::from_utf8(file("XRAY_FENS")).unwrap().lines() {
            let mut b = crate::Board::new();
            b.set_fen(fen);
            println!("EVAL {fen} | {}", NnueState::<Active>::new(net.clone(), &b).evaluate_board(&b));
        }
    }
}
