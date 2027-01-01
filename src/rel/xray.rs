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
pub(crate) const NEURONS: usize = if EMBEDDED_NARROW >> 4 & 7 == 0 { COLS / 2 } else { 32 * (EMBEDDED_NARROW >> 4 & 7) as usize };
/// Only the triples that say most (`KEPT`; the trainer's `--xray-lean`): the rows of the others are zero.
pub(super) const LEAN: bool = EMBEDDED_NARROW & 1 << 7 != 0;
/// By the codes of a slider and a blocker: for which targets, by code, a triple is kept. All whose target is the other
/// side's; of the slider's own, batteries: behind a bishop, rook or queen of that side.
const KEPT: [[u16; 16]; 16] = {
    let mut t = [[0; 16]; 16];
    let mut i = 0;
    while i < 1 << 12 {
        let (s, b, c) = (i >> 8, i >> 4 & 15, i & 15);
        if !LEAN || (s ^ c) & 8 != 0 || (s ^ b) & 8 == 0 && b & 7 >= 2 && b & 7 <= 4 {
            t[s][b] |= 1 << c;
        }
        i += 1;
    }
    t
};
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

/// By square: it and the squares north, north-east, north-west and east of it, so those of higher numbers; then the same
/// from the square where the board turned by 180 degrees has it, so those of the other four rays, turned.
#[repr(align(64))]
struct Rays([u64; 8]);
static RAYS: [Rays; 64] = {
    let mut t = [const { Rays([0; 8]) }; 64];
    let mut i = 0;
    while i < 512 {
        let (s, d) = (i / 8, i % 8);
        let s = if d < 4 { s } else { 63 - s };
        let (df, dr) = [(0, 1), (1, 1), (-1, 1), (1, 0)][d % 4];
        let (mut f, mut r) = ((s % 8) as i32, (s / 8) as i32);
        while f >= 0 && f < 8 && r < 8 {
            t[i / 8].0[d] |= 1 << (8 * r + f);
            (f, r) = (f + df, r + dr);
        }
        i += 1;
    }
    t
};
/// By code: the rays a piece slides on, and the same in the order in which the AVX2 code of `Boards::rays` gives them.
const SLIDES: [[u8; 16]; 2] = {
    let mut t = [[0; 16]; 2];
    let mut i = 0;
    while i < 8 {
        let d = PLACE[i] as usize;
        let own = matches!(d % 4, 1 | 2);
        let mut c = 0;
        while c < 16 {
            let k = c % 8;
            if k == 4 || k == 2 && own || k == 3 && !own {
                t[0][c] |= 1 << d;
                t[1][c] |= 1 << i;
            }
            c += 1;
        }
        i += 1;
    }
    t
};
/// That order.
const PLACE: [u8; 8] = [0, 1, 4, 5, 2, 3, 6, 7];

/// The pieces of two positions and the squares where they differ, for each of the rays of `RAYS`: as they are, or turned.
#[repr(C, align(64))]
struct Boards([[u64; 8]; 3]);

impl Boards {
    /// # Safety
    /// As `rays`.
    #[inline(always)]
    unsafe fn new<const F512: bool>(old: u64, new: u64, at: u64) -> Self {
        #[cfg(target_arch = "x86_64")]
        if F512 {
            // Not by halves: loads of the whole would wait for both stores.
            // SAFETY: per the caller; the array holds three vectors.
            return unsafe {
                use std::arch::x86_64::*;
                let order = _mm512_broadcast_i32x4(_mm_setr_epi8(7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8));
                let mut b = std::mem::MaybeUninit::<Boards>::uninit();
                for (i, x) in [old, new, at].into_iter().enumerate() {
                    let x = _mm512_set1_epi64(x as i64);
                    let t = _mm512_gf2p8affine_epi64_epi8::<0>(_mm512_shuffle_epi8(x, order), _mm512_set1_epi64(0x8040_2010_0804_0201u64 as i64));
                    _mm512_store_si512((b.as_mut_ptr() as *mut __m512i).add(i), _mm512_mask_mov_epi64(t, 0x0F, x));
                }
                b.assume_init()
            };
        }
        #[cfg(target_feature = "avx2")]
        // SAFETY: AVX2 is enabled for the whole build; the array holds six vectors.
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
            let mut b = std::mem::MaybeUninit::<Boards>::uninit();
            let to = b.as_mut_ptr() as *mut __m256i;
            for (i, x) in [all, turned].into_iter().enumerate() {
                _mm256_store_si256(to.add(i), _mm256_permute4x64_epi64::<0>(x));
                _mm256_store_si256(to.add(2 + i), _mm256_permute4x64_epi64::<0b01_01_01_01>(x));
                _mm256_store_si256(to.add(4 + i), _mm256_permute4x64_epi64::<0b10_10_10_10>(x));
            }
            b.assume_init()
        };
        #[cfg(not(target_feature = "avx2"))]
        return Boards([old, new, at].map(|x| {
            let t = x.reverse_bits();
            [x, x, x, x, t, t, t, t]
        }));
    }

    /// The rays from `s` with at least two pieces and a changed square up to the second of them, `s` included, on the old
    /// board and on the new one; anything for a board without a piece on `s`.
    ///
    /// The pieces less the lowest bit, twice, are those from the second one behind the slider on. Of the lowest bit `1 << t` of
    /// these, the squares below it are the number `2^t - 1`, and -1 if there is none; of the lowest changed square `a` on the
    /// ray, half as many, and the greatest number if there is none. So one comparison says both: there is a second piece, and
    /// `a` is not behind it. `F512`: with AVX-512, which the caller checked.
    ///
    /// # Safety
    /// The CPU has what `F512` says; `s` is a square.
    #[inline(always)]
    unsafe fn rays<const F512: bool>(&self, s: usize) -> [u8; 2] {
        #[cfg(target_feature = "avx2")]
        // SAFETY: AVX2 is enabled for the whole build, AVX-512F per the caller; all loads are of aligned arrays.
        return unsafe {
            use std::arch::x86_64::*;
            let from = RAYS.get_unchecked(s).0.as_ptr();
            if F512 {
                let (ones, from) = (_mm512_set1_epi64(-1), _mm512_load_si512(from as *const __m512i));
                let board = |b: usize| _mm512_load_si512(self.0[b].as_ptr() as *const __m512i);
                let less = |x| _mm512_and_si512(x, _mm512_add_epi64(x, ones));
                let below = |x| _mm512_andnot_si512(x, _mm512_add_epi64(x, ones));
                let first = _mm512_srli_epi64::<1>(below(_mm512_and_si512(from, board(2))));
                let beyond = less(from);
                [0, 1].map(|b| _mm512_cmpgt_epi64_mask(below(less(_mm512_and_si512(beyond, board(b)))), first))
            } else {
                let ones = _mm256_set1_epi64x(-1);
                let from = [0, 1].map(|h| _mm256_load_si256(from.add(4 * h) as *const __m256i));
                let board = |b: usize, h: usize| _mm256_load_si256(self.0[b].as_ptr().add(4 * h) as *const __m256i);
                let less = |x| _mm256_and_si256(x, _mm256_add_epi64(x, ones));
                let below = |x| _mm256_andnot_si256(x, _mm256_add_epi64(x, ones));
                let first = [0, 1].map(|h| _mm256_srli_epi64::<1>(below(_mm256_and_si256(from[h], board(2, h)))));
                let beyond = from.map(less);
                [0, 1].map(|b| {
                    let [x, y] = [0, 1].map(|h| _mm256_castsi256_ps(_mm256_cmpgt_epi64(below(less(_mm256_and_si256(beyond[h], board(b, h)))), first[h])));
                    _mm256_movemask_ps(_mm256_shuffle_ps::<0b10_00_10_00>(x, y)) as u8
                })
            }
        };
        #[cfg(target_arch = "aarch64")]
        // SAFETY: NEON is baseline; all loads are of arrays of eight.
        return unsafe {
            use std::arch::aarch64::*;
            let (ones, from) = (vdupq_n_u64(!0), RAYS.get_unchecked(s).0.as_ptr());
            let weights = vld1q_u16([1, 2, 4, 8, 16, 32, 64, 128].as_ptr());
            let less = |x| vandq_u64(x, vaddq_u64(x, ones));
            let below = |x| vbicq_u64(vaddq_u64(x, ones), x);
            let board = |b: usize, i: usize| vdupq_n_u64(self.0[b][4 * (i / 2)]);
            let from = [0, 1, 2, 3].map(|i| vld1q_u64(from.add(2 * i)));
            let first = [0, 1, 2, 3].map(|i| vreinterpretq_s64_u64(vshrq_n_u64::<1>(below(vandq_u64(from[i], board(2, i))))));
            let beyond = from.map(less);
            [0, 1].map(|b| {
                let x = [0, 1, 2, 3].map(|i| vreinterpretq_u32_u64(vcgtq_s64(vreinterpretq_s64_u64(below(less(vandq_u64(beyond[i], board(b, i))))), first[i])));
                let x = vuzp1q_u16(vreinterpretq_u16_u32(vuzp1q_u32(x[0], x[1])), vreinterpretq_u16_u32(vuzp1q_u32(x[2], x[3])));
                vaddvq_u16(vandq_u16(x, weights)) as u8
            })
        };
        #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
        return [0, 1].map(|b| {
            (0..8).fold(0, |m, d| {
                let line = RAYS[s].0[d];
                let on = line & self.0[b][d];
                let less = |x: u64| x & x.wrapping_sub(1);
                let behind = less(less(on));
                let changed = line & self.0[2][d] & (behind ^ behind.wrapping_sub(1)) != 0;
                m | ((behind != 0 && changed) as u8) << d
            })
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

/// What slides on diagonals in `b`, and on files and ranks.
#[inline(always)]
pub(super) fn sliders(b: &BoardBB) -> [u64; 2] {
    let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
    [both(2) | both(4), both(3) | both(4)]
}

/// The triples of `old` that `new` lacks, and the reverse, to both ends of the lists that hold the relations', or
/// into their own (`JOINED`). `now`: `new.sliders`. `at`: where the two boards differ.
#[inline(always)]
pub(super) fn diff(rows: &Rows, x: &Triples, old: &Seen, new: &Seen, now: [u64; 2], at: u64, flip: [usize; 2], l: &mut Lists) {
    let (w, first) = x.at(rows);
    // The sliders in line with a changed square, three in five.
    let here = [0, 1].map(|i| old.sliders[i] | now[i]);
    let (mut all, mut y) = ((here[0] | here[1]) & at, at);
    while y != 0 {
        let to = crate::bitboard::lines(y.trailing_zeros() as usize);
        all |= to[0] & here[0] | to[1] & here[1];
        y &= y - 1;
    }
    let (first, turn) = (first as u64 * BOTH, flip[0] as u64 | (flip[1] as u64) << 32);
    #[cfg(target_arch = "x86_64")]
    if super::fast::enabled() {
        // SAFETY: the CPU features were checked.
        let n = l.n;
        unsafe { diff512(w, first, turn, old, new, all, at, l) };
        if JOINED {
            return l.listed(rows, n);
        }
        for row in &l.through.row {
            row[LIST..LIST + l.through.n].iter().for_each(|&at| (0..WIDTH / 64).for_each(|i| crate::tt::prefetch_line(unsafe { &*w.wrapping_add(at as usize + 64 * i) })));
        }
        return;
    }
    if in_steps() {
        diff_plain::<STEP>(w, first, turn, old, new, all, at, l);
    } else {
        diff_plain::<{ COLS / 64 }>(w, first, turn, old, new, all, at, l);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512cd,avx512vbmi,avx512vbmi2,gfni,bmi1,bmi2,popcnt,lzcnt")]
#[inline(never)]
unsafe fn diff512(w: *const u8, first: u64, turn: u64, old: &Seen, new: &Seen, all: u64, at: u64, l: &mut Lists) {
    // SAFETY: per the caller.
    unsafe { work::<true, { COLS / 64 }>(w, first, turn, old, new, all, at, l) };
}

#[inline(never)]
fn diff_plain<const LINES: usize>(w: *const u8, first: u64, turn: u64, old: &Seen, new: &Seen, all: u64, at: u64, l: &mut Lists) {
    // SAFETY: the build's own features are enough.
    unsafe { work::<false, LINES>(w, first, turn, old, new, all, at, l) };
}

/// `LINES`: how many of a whole row that comes are requested.
///
/// # Safety
/// The CPU has what `F512` says.
#[inline(always)]
unsafe fn work<const F512: bool, const LINES: usize>(w: *const u8, first: u64, turn: u64, old: &Seen, new: &Seen, all: u64, at: u64, l: &mut Lists) {
    // At most eight a slider on either board, and one place more is written to.
    const { assert!(!ON || AHEAD == LIST) };
    assert!(ON && l.n <= ROOM - LIST - 8);
    let base = if JOINED { l.n } else { 0 };
    // SAFETY: at most `LIST` rows are written on either side of these places, and there is room for as many.
    let to: [*mut u32; 2] = unsafe { if JOINED { l.row.each_mut().map(|r| r.as_mut_ptr().add(AHEAD)) } else { l.through.row.each_mut().map(|r| r.as_mut_ptr().add(LIST)) } };
    // SAFETY: per the caller.
    let boards = unsafe { Boards::new::<F512>(old.occ, new.occ, at) };
    let slides = &SLIDES[(cfg!(target_feature = "avx2") && !F512) as usize];
    let (mut gone, mut came) = (0, 0);
    let mut x = all;
    while x != 0 {
        // Of eight sliders: which of their rays had and have triples that changed.
        let (mut was, mut is, mut of, mut n) = (0u64, 0u64, [0u8; 8], 0);
        #[cfg(target_arch = "x86_64")]
        let all = x;
        while x != 0 && n < 64 {
            let s = x.trailing_zeros() as usize;
            x &= x - 1;
            // SAFETY: per the caller; codes are below 16, and 0 where there is no piece.
            unsafe {
                let [gone, came] = boards.rays::<F512>(s);
                let mine = |seen: &Seen| *slides.get_unchecked(seen.code(s));
                was |= ((gone & mine(old)) as u64) << n;
                is |= ((came & mine(new)) as u64) << n;
                if !F512 {
                    *of.get_unchecked_mut(n / 8) = s as u8;
                }
            }
            n += 8;
            // Not unrolled: the code of a turn is mostly read from the second cache, as so much runs between two calls.
            #[cfg(target_arch = "x86_64")]
            // SAFETY: no instruction.
            unsafe { std::arch::asm!("/* {0} */", inout(reg) n, options(pure, nomem, nostack, preserves_flags)) };
        }
        #[cfg(target_arch = "x86_64")]
        if F512 {
            // SAFETY: as above.
            let listed = unsafe { numbers512(&boards, old, new, was, is, all, [first, turn], to.map(|t| [t.sub(gone), t.add(base + came)])) };
            (gone, came) = (gone + listed[0], came + listed[1]);
            continue;
        }
        // One loop for what went and what came, mostly on the same rays: both worked out and written, and what there was counted.
        let mut u = was | is;
        while u != 0 {
            let i = u.trailing_zeros() as usize;
            u &= u - 1;
            // SAFETY: as above; for a ray without a triple `number` gives some row.
            unsafe {
                let ((off, off_counts), (on, on_counts)) = (number(old, &boards.0[0], &of, i, first, turn), number(new, &boards.0[1], &of, i, first, turn));
                for p in 0..2 {
                    let row = (on >> (32 * p)) as u32;
                    *to[p].sub(gone + 1) = (off >> (32 * p)) as u32;
                    *to[p].add(base + came) = row;
                    let row = w.wrapping_add(row as usize);
                    if JOINED {
                        prefetch::<0, LINES>(row);
                    } else {
                        (0..WIDTH / 64).for_each(|i| crate::tt::prefetch_line(&*row.wrapping_add(64 * i)));
                    }
                }
                (gone, came) = (gone + (was >> i & off_counts) as usize, came + (is >> i & on_counts) as usize);
            }
        }
    }
    if JOINED {
        (l.ahead, l.n) = (gone, l.n + came);
    } else {
        (l.through.gone, l.through.n) = (gone, came);
    }
}

/// By code: what `PARTS` count, for a blocker or a target and, from 16 on, for a slider.
#[repr(align(64))]
struct Counts([u8; 64]);
static COUNTS: Counts = {
    let mut t = [0; 64];
    let mut c = 0;
    while c < 16 {
        t[c] = (c / 8 * 6 + c % 8) as u8;
        t[16 + c] = (c / 8 * 3 + c % 8).wrapping_sub(2) as u8 & 7;
        c += 1;
    }
    Counts(t)
};

/// `number` of all triples `was` and `is` of the first eight sliders `all`, eight at a time, and the rows of those that are
/// `KEPT` to the places `to`: by perspective where those that went end and where those that came start. Returns how many.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512cd,avx512vbmi,avx512vbmi2,gfni,bmi1,bmi2,popcnt,lzcnt")]
#[inline]
#[allow(clippy::too_many_arguments)]
unsafe fn numbers512(boards: &Boards, old: &Seen, new: &Seen, mut was: u64, mut is: u64, all: u64, [first, turn]: [u64; 2], to: [[*mut u32; 2]; 2]) -> [usize; 2] {
    use std::arch::x86_64::*;
    // SAFETY: the features are enabled; squares and rays index the tables; only as many entries as there are are written.
    unsafe {
        let set = |x: u64| _mm512_set1_epi64(x as i64);
        let load = |p: *const u8| _mm512_loadu_si512(p as *const __m512i);
        let squares = load(super::fast::SQ.0.as_ptr());
        let of = _mm512_cvtepu8_epi64(_mm512_castsi512_si128(_mm512_maskz_compress_epi8(all, squares)));
        let mut n = [0; 2];
        loop {
            // The next bits, those that went first.
            let (g, c) = (was.count_ones().min(8), is.count_ones());
            let went = _bzhi_u32(0xFF, g) as u8;
            let come = (_bzhi_u32(0xFF, c) << g) as u8;
            let i = _mm_mask_expand_epi8(
                _mm512_castsi512_si128(_mm512_maskz_compress_epi8(was, squares)),
                come as u16,
                _mm512_castsi512_si128(_mm512_maskz_compress_epi8(is, squares)),
            );
            let i = _mm512_cvtepu8_epi64(i);
            let d = _mm512_and_si512(i, set(7));
            let s = _mm512_permutexvar_epi64(_mm512_srli_epi64::<3>(i), of);
            let ray = _mm512_i64gather_epi64::<8>(_mm512_add_epi64(_mm512_slli_epi64::<3>(s), d), RAYS.as_ptr() as *const _);
            let board = |b: usize| _mm512_load_si512(boards.0[b].as_ptr() as *const __m512i);
            let occ = _mm512_mask_permutexvar_epi64(_mm512_permutexvar_epi64(d, board(1)), went, d, board(0));
            let less = |x| _mm512_and_si512(x, _mm512_add_epi64(x, set(!0)));
            // The square of the lowest bit, turned back.
            let up = _mm512_cmplt_epi64_mask(d, set(4));
            let square = |x| {
                let z = _mm512_lzcnt_epi64(_mm512_and_si512(x, _mm512_sub_epi64(_mm512_setzero_si512(), x)));
                _mm512_mask_xor_epi64(z, up, z, set(63))
            };
            let blocker = less(_mm512_and_si512(ray, occ));
            let (b, t) = (square(blocker), square(less(blocker)));
            // The codes of the three in the bytes of a lane; then for both sides, black's with the other colours.
            let three = _mm512_or_si512(_mm512_or_si512(s, _mm512_slli_epi64::<8>(b)), _mm512_slli_epi64::<16>(t));
            let code = _mm512_mask_permutexvar_epi8(_mm512_permutexvar_epi8(three, load(new.codes.as_ptr())), bytes(went), three, load(old.codes.as_ptr()));
            let code = _mm512_cvtepi64_epi32(code);
            let both = |x: __m256i, black: i32| _mm512_inserti64x4::<1>(_mm512_castsi256_si512(x), _mm256_xor_si256(x, _mm256_set1_epi32(black)));
            // Byte 3 becomes the blocker's square.
            let counts = _mm512_maskz_permutexvar_epi8(0x7777_7777_7777_7777, _mm512_add_epi8(both(code, 0x08_0808), _mm512_set1_epi32(16)), _mm512_load_si512(COUNTS.0.as_ptr() as *const __m512i));
            let b = both(_mm256_xor_si256(_mm512_cvtepi64_epi32(b), _mm256_set1_epi32(turn as u32 as i32)), (turn ^ turn >> 32) as u32 as i32);
            let counts = _mm512_or_si512(counts, _mm512_slli_epi32::<24>(b));
            // ((slider * 12 + blocker) * 12 + target) * 64 + square, by pairs.
            let pairs = _mm512_maddubs_epi16(counts, _mm512_set1_epi32(i32::from_le_bytes([12, 1, 64, 1])));
            let row = _mm512_madd_epi16(pairs, _mm512_set1_epi32(1 << 16 | 12 * 64));
            let row = _mm512_add_epi32(_mm512_slli_epi32::<{ WIDTH.trailing_zeros() }>(row), _mm512_set1_epi32(first as u32 as i32));
            let kept = if LEAN {
                // The target's colour is not the slider's, or the blocker's is and it slides.
                let eight = _mm256_set1_epi32(8);
                let (b, t) = (_mm256_srli_epi32::<8>(code), _mm256_srli_epi32::<16>(code));
                let kind = _mm256_and_si256(_mm256_sub_epi32(b, _mm256_set1_epi32(2)), _mm256_set1_epi32(7));
                let battery = _mm256_mask_cmplt_epu32_mask(_mm256_testn_epi32_mask(_mm256_xor_si256(code, b), eight), kind, _mm256_set1_epi32(3));
                _mm256_test_epi32_mask(_mm256_xor_si256(code, t), eight) | battery
            } else {
                0xFF
            };
            let marks = [went & kept, come & kept];
            let now = marks.map(|m| m.count_ones() as usize);
            n[0] += now[0];
            for (p, row) in [_mm512_castsi512_si256(row), _mm512_extracti64x4_epi64::<1>(row)].into_iter().enumerate() {
                // Those that went end where the ones before them start.
                for (k, to) in [to[p][0].wrapping_sub(n[0]), to[p][1].wrapping_add(n[1])].into_iter().enumerate() {
                    _mm256_mask_storeu_epi32(to as *mut i32, _bzhi_u32(0xFF, now[k] as u32) as u8, _mm256_maskz_compress_epi32(marks[k], row));
                }
            }
            n[1] += now[1];
            if g + c <= 8 && was.count_ones() <= 8 {
                return n;
            }
            crate::cold_path();
            (0..g).for_each(|_| was &= was - 1);
            (0..c.min(8 - g)).for_each(|_| is &= is - 1);
            if was | is == 0 {
                return n;
            }
        }
    }
}

/// Eight bytes of ones for each bit.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bytes(m: u8) -> u64 {
    // Only the low three bytes of a lane are looked at.
    // SAFETY: only called with BMI2 (`numbers512`).
    unsafe { std::arch::x86_64::_pdep_u64(m as u64, 0x0101_0101_0101_0101) * 0xFF }
}

/// One in both halves.
const BOTH: u64 = 1 << 32 | 1;

/// Whether it is `KEPT` (0 or 1), and where the rows start, for both sides, of a triple of the board `occ` (`Boards`): bit `i` of the rays of the sliders `of`.
///
/// # Safety
/// `of` holds squares. Where there is no triple, it is the number of some row.
#[inline(always)]
unsafe fn number(seen: &Seen, occ: &[u64; 8], of: &[u8; 8], i: usize, first: u64, turn: u64) -> (u64, u64) {
    // SAFETY: `i` is below 64; a ray with two pieces has both on the board, and codes are masked.
    unsafe {
        let (s, d) = (*of.get_unchecked(i / 8) as usize, i % 8);
        let d = if cfg!(target_feature = "avx2") { *PLACE.get_unchecked(d) as usize } else { d };
        let back = (d >> 2) * 63;
        let less = |x: u64| x & x.wrapping_sub(1);
        // Without the slider.
        let on = less(RAYS.get_unchecked(s).0.get_unchecked(d) & occ.get_unchecked(d));
        let (b, t) = (on.trailing_zeros() as usize & 63 ^ back, less(on).trailing_zeros() as usize & 63 ^ back);
        let part = |k: usize, s: usize| *PARTS[k].get_unchecked(seen.code(s));
        // No half overflows: the table is smaller than 4 GB.
        let row = first + part(0, s) + part(1, b) + part(2, t) + (b as u64 * BOTH ^ turn) * WIDTH as u64;
        let kept = if LEAN { (KEPT.get_unchecked(seen.code(s)).get_unchecked(seen.code(b)) >> seen.code(t) & 1) as u64 } else { 1 };
        (row, kept)
    }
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
                let code = |s: usize| at(s).map(|(c, k)| c * 8 + k).unwrap();
                if KEPT[c * 8 + k][code(x)] >> code(t) & 1 == 0 {
                    continue;
                }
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
                // Of a net with fewer of them (`LEAN`) those it has.
                let code = |x: usize| x / 6 * 8 + x % 6;
                let kept = |r: &usize| KEPT[code(r / 64 / 144 / 3 * 6 + r / 64 / 144 % 3 + 2)][code(r / 64 / 12 % 12)] >> code(r / 64 % 12) & 1 == 1;
                let want: Vec<usize> = want.split_whitespace().map(|x| x.parse().unwrap()).filter(kept).collect();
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
