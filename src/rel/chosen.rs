//! Pairs of men that a machine has chosen (docs/pair-engine-2027-01-01.md): any list of them, compiled when a net is loaded.
//!
//! A man is one of 768: colour (0 = the perspective's own) * 384 + kind * 64 + square, as the perspective sees them. An input
//! is two men `a < b` and a class: how many men stand between them on a common line, 0, 1, or 2 for more; 0 off a line. Its
//! id is the trainer's (`tools/nnue-trainer/src/found.rs`): `3 * pair_id(a, b) + class`.
//!
//! An update compares two boards. What a man that left or came brings is read from one block of its own (`Man`). A pair of
//! two men that stayed can only have changed its class if a square between them was filled or emptied (`between_changed`).

use super::{prefetch, sum, Extra, Found, Line, Lists, Seen, COLS, MORE, WORDS};
use crate::bitboard::BoardBB;
use crate::hugemem::HugeBuf;

/// Whether this build knows chosen pairs: the embedded net has some, or the build is for measuring (tests always do).
pub(crate) const ON: bool = super::CHOSEN > 0 || MEASURE || cfg!(test);
/// `PAIR_MEASURE` at build time: lists come from files named in the environment (`pairbench`).
pub(crate) const MEASURE: bool = option_env!("PAIR_MEASURE").is_some();

pub(crate) const MEN: usize = 768;
#[allow(dead_code)]
pub(crate) const IDS: usize = 3 * MEN * (MEN - 1) / 2;

/// The men of one perspective by colour and kind, as `Codes` have them (0 the perspective's own), their squares as it sees
/// them; the places of no kind are empty.
pub(super) type View = [u64; 16];
/// Both perspectives', in builds that know chosen pairs.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub(super) struct Views([[u64; if ON { 16 } else { 0 }]; 2]);
pub(super) const NONE: Views = Views([[0; if ON { 16 } else { 0 }]; 2]);

/// What a man is in pairs with, of one colour: a cache line.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Half {
    /// Partners by kind, in any class.
    with: [u64; 6],
    /// Partners of the kinds before.
    before: [u16; 6],
    /// Where its partners' numbers start (`Chosen::number`).
    first: u32,
}
type Man = [Half; 2];
const _: () = assert!(std::mem::size_of::<Man>() == 128);

/// A pair's number: its first row, and from this bit on which classes have one. Its rows are neighbours.
const CLASSES: u32 = 29;
/// Where in `Side` the lists of rows with a pass of their own meet.
const OWN: usize = 3 * MORE + super::ROOM;

#[derive(Clone)]
pub(crate) struct Chosen {
    men: HugeBuf<Man>,
    /// By man and partner, one more at the end.
    number: HugeBuf<u32>,
    /// Bytes of a row, and lanes it feeds: 64, 128, 256 or `COLS`.
    width: usize,
    /// The rows if they feed fewer columns than the relations; else they are behind theirs in `Rows::w`.
    rows: HugeBuf<Line>,
    /// The byte of the first.
    first: u32,
    /// The pairs across a square that was filled or emptied which the list can tell apart (bits as `near`'s).
    across: u64,
    /// A great part of the pairs on a board are in the list.
    dense: bool,
    /// The list stands for the relations too (measuring).
    pub(crate) alone: bool,
    /// Measuring: 1 only the views, 2 and the men, 3 and their partners' rows, 0 all.
    stop: u8,
    pub(crate) n: usize,
}

const fn lines(s: usize) -> [u64; 4] {
    let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    let mut out = [0; 4];
    // The rank stands as a file (`near`).
    out[0] = 0x0101_0101_0101_0101 & !(1 << (8 * f));
    let mut t = 0;
    while t < 64 {
        let (df, dr) = ((t % 8) as i32 - f, (t / 8) as i32 - r);
        if dr != 0 {
            if df == 0 {
                out[1] |= 1 << t;
            } else if df == dr {
                out[2] |= 1 << t;
            } else if df == -dr {
                out[3] |= 1 << t;
            }
        }
        t += 1;
    }
    out
}
#[repr(C, align(32))]
struct Lines([[u64; 4]; 64]);
/// The rank, the file and the diagonals of a square, without it.
static LINES: Lines = {
    let mut t = [[0; 4]; 64];
    let mut s = 0;
    while s < 64 {
        t[s] = lines(s);
        s += 1;
    }
    Lines(t)
};

/// The two men of pair number `q`.
#[allow(dead_code)]
pub(crate) fn unpair(q: usize) -> (usize, usize) {
    let (mut a, mut left) = (0, q);
    while left >= MEN - 1 - a {
        left -= MEN - 1 - a;
        a += 1;
    }
    (a, a + 1 + left)
}
#[allow(dead_code)]
pub(crate) const fn pair_id(a: usize, b: usize) -> usize {
    a * (2 * MEN - 1 - a) / 2 + b - a - 1
}

/// The boards as each perspective sees them: its own first rank at the bottom, its king on files a-d.
#[inline(always)]
pub(super) fn views(b: &BoardBB, mirror: [bool; 2], out: &mut Views) {
    if !ON {
        return;
    }
    for p in 0..2 {
        let out = out.0[p].as_mut_ptr();
        #[cfg(target_feature = "avx2")]
        // SAFETY: AVX2 is enabled for the whole build; `out` has 16 words, and eight from either colour's on are in `b`.
        unsafe {
            use std::arch::x86_64::*;
            const _: () = assert!(std::mem::size_of::<BoardBB>() == 112 && std::mem::offset_of!(BoardBB, pieces) == 0);
            let from = b as *const BoardBB as *const u64;
            let (one, two) = if p == 1 { (0x0001_0203_0405_0607, 0x0809_0A0B_0C0D_0E0F) } else { (0x0706_0504_0302_0100, 0x0F0E_0D0C_0B0A_0908) };
            let ranks = _mm256_set_epi64x(two, one, two, one);
            let low = _mm256_set1_epi8(15);
            let turned = _mm256_broadcastsi128_si256(_mm_setr_epi8(0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15));
            for i in 0..4 {
                let v = _mm256_loadu_si256(from.add((i / 2 ^ p) * 6 + i % 2 * 4) as *const __m256i);
                let v = if i % 2 == 1 { _mm256_zextsi128_si256(_mm256_castsi256_si128(v)) } else { v };
                let mut v = _mm256_shuffle_epi8(v, ranks);
                if mirror[p] {
                    let up = _mm256_shuffle_epi8(turned, _mm256_and_si256(v, low));
                    let down = _mm256_shuffle_epi8(turned, _mm256_and_si256(_mm256_srli_epi16::<4>(v), low));
                    v = _mm256_or_si256(_mm256_slli_epi16::<4>(up), down);
                }
                _mm256_store_si256(out.add(4 * i) as *mut __m256i, v);
            }
        }
        #[cfg(not(target_feature = "avx2"))]
        for k in 0..16 {
            let mut x = if k % 8 < 6 { b.pieces[k / 8 ^ p][k % 8] } else { 0 };
            if p == 1 {
                x = x.swap_bytes();
            }
            if mirror[p] {
                x = x.swap_bytes().reverse_bits();
            }
            // SAFETY: `out` has 16 words.
            unsafe { *out.add(k) = x };
        }
    }
}

#[inline(always)]
fn view(v: &Views, p: usize) -> &View {
    assert!(ON);
    // SAFETY: each has 16 words then.
    unsafe { &*(v.0[p].as_ptr() as *const View) }
}

/// The men of `v` that `m` is in pairs with, as squares.
#[inline(always)]
fn partners(m: &Man, v: &View) -> u64 {
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; both are 128 bytes and aligned.
    return unsafe {
        use std::arch::x86_64::*;
        let (m, v) = (m as *const Man as *const __m256i, v as *const View as *const __m256i);
        let and = |i: usize| _mm256_and_si256(_mm256_load_si256(m.add(i)), _mm256_load_si256(v.add(i)));
        let all = _mm256_or_si256(_mm256_or_si256(and(0), and(1)), _mm256_or_si256(and(2), and(3)));
        let two = _mm_or_si128(_mm256_castsi256_si128(all), _mm256_extracti128_si256::<1>(all));
        _mm_cvtsi128_si64(_mm_or_si128(two, _mm_unpackhi_epi64(two, two))) as u64
    };
    #[cfg(target_arch = "aarch64")]
    // SAFETY: NEON is baseline; both are 128 bytes.
    return unsafe {
        use std::arch::aarch64::*;
        let (m, v) = (m as *const Man as *const u64, v as *const View as *const u64);
        let and = |i: usize| vandq_u64(vld1q_u64(m.add(2 * i)), vld1q_u64(v.add(2 * i)));
        let all = vorrq_u64(vorrq_u64(vorrq_u64(and(0), and(1)), and(2)), vorrq_u64(vorrq_u64(and(4), and(5)), and(6)));
        vgetq_lane_u64::<0>(all) | vgetq_lane_u64::<1>(all)
    };
    #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
    return (0..16).filter(|k| k % 8 < 6).fold(0, |h, k| h | m[k / 8].with[k % 8] & v[k]);
}

/// By code: the first of the 768 men of this colour and kind.
const MAN: [u16; 16] = {
    let mut t = [0; 16];
    let mut i = 0;
    while i < 16 {
        t[i] = if i % 8 < 6 { ((i / 8) * 384 + i % 8 * 64) as u16 } else { 0 };
        i += 1;
    }
    t
};

/// By the difference of two squares `b > a` counted 16 to a rank: the line they share (`STEPS`), or 0.
static ALONG: [u8; 128] = {
    let mut t = [0; 128];
    let mut i = 1;
    while i < 8 {
        (t[i], t[16 * i], t[17 * i], t[15 * i]) = (1, 2, 3, 4);
        i += 1;
    }
    t
};
/// The squares one, two, ... steps along such a line from a1.
static STEPS: [u64; 8] = [0, !1, 0x0101_0101_0101_0100, 0x8040_2010_0804_0200, 0x0002_0408_1020_4080, 0, 0, 0];

fn aligned(a: usize, b: usize) -> bool {
    let (df, dr) = ((a % 8).abs_diff(b % 8), (a / 8).abs_diff(b / 8));
    df == 0 || dr == 0 || df == dr
}

/// The squares between two on a common line; none for others. `a < b`.
#[inline(always)]
fn between(a: usize, b: usize) -> u64 {
    let wide = |s: usize| s + (s & 56);
    let line = ALONG[wide(b).wrapping_sub(wide(a)) & 127] as usize & 7;
    STEPS[line] << (a & 63) & !(!0 << (b & 63))
}

/// The nearest two men on either side of a square, by line: up as they are, down upside down.
#[repr(C, align(32))]
struct Near {
    up: [[u64; 4]; 2],
    down: [[u64; 4]; 2],
}

/// Fills `out` for the men `on`, `s` not among them, and returns which pairs across the square there are (`Near::pair`): by
/// line those of the nearest two, then of the nearest above and the second below, then the other way round.
/// A rank is turned into a file first, so that on each line every rank has one square: then bytes in reverse order are the
/// squares in reverse order, and the nearest below is found as the one above.
#[inline(always)]
fn near(s: usize, on: u64, out: &mut Near) -> u64 {
    #[cfg(all(target_feature = "avx2", target_feature = "bmi2"))]
    // SAFETY: the features are enabled for the whole build; `LINES` and `out` are aligned.
    return unsafe {
        use std::arch::x86_64::*;
        let file = _pdep_u64(on >> (s & 56), 0x0101_0101_0101_0101);
        let one = |all: __m256i, first: u64| _mm256_blend_epi32::<0b11>(all, _mm256_castsi128_si256(_mm_cvtsi64_si128(first as i64)));
        let all = _mm256_and_si256(one(_mm256_set1_epi64x(on as i64), file), _mm256_load_si256(LINES.0[s & 63].as_ptr() as *const __m256i));
        let bit = one(_mm256_set1_epi64x(1i64 << s), 1u64 << (8 * (s & 7)));
        let zero = _mm256_setzero_si256();
        let least = |x| _mm256_and_si256(x, _mm256_sub_epi64(zero, x));
        let none = |x| _mm256_movemask_pd(_mm256_castsi256_pd(_mm256_cmpeq_epi64(x, zero))) as u64;
        let down = _mm256_and_si256(all, _mm256_add_epi64(bit, _mm256_set1_epi64x(-1)));
        let up = _mm256_xor_si256(all, down);
        let turn = _mm256_set_epi8(8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7);
        let down = _mm256_shuffle_epi8(down, turn);
        let (u0, d0) = (least(up), least(down));
        let (u1, d1) = (least(_mm256_xor_si256(up, u0)), least(_mm256_xor_si256(down, d0)));
        let to = out as *mut Near as *mut __m256i;
        for (i, v) in [u0, u1, d0, d1].into_iter().enumerate() {
            _mm256_store_si256(to.add(i), v);
        }
        let (nu, nd) = (none(u0), none(d0));
        !(nu | nd | (nu | none(d1)) << 4 | (none(u1) | nd) << 8) & 0xFFF
    };
    #[cfg(not(all(target_feature = "avx2", target_feature = "bmi2")))]
    return {
        let mut is = 0;
        for i in 0..4 {
            let on = on & if i == 0 { 0xFF << (s & 56) } else { LINES.0[s & 63][i] };
            let least = |x: u64| x & x.wrapping_neg();
            let (up, down) = (on & !0 << s, (on & !(!0 << s)).reverse_bits());
            let (u0, d0) = (least(up), least(down));
            let (u1, d1) = (least(up ^ u0), least(down ^ d0));
            (out.up[0][i], out.up[1][i], out.down[0][i], out.down[1][i]) = (u0, u1, d0, d1);
            let (u, d) = (u0 != 0, d0 != 0);
            is |= ((u & d) as u64 | ((u & (d1 != 0)) as u64) << 4 | (((u1 != 0) & d) as u64) << 8) << i;
        }
        is
    };
}

impl Near {
    /// The squares of pair `e` (bit `e` of what `near` returned for `s`), the lower first.
    #[inline(always)]
    fn pair(&self, s: usize, e: usize) -> (usize, usize) {
        let at = |x: u64| x.trailing_zeros() as usize & 63;
        let (up, down) = (at(self.up[e >> 3 & 1][e & 3]), at(self.down[e >> 2 & 1][e & 3]));
        if cfg!(all(target_feature = "avx2", target_feature = "bmi2")) {
            let down = down ^ 56;
            let on_rank = e & 3 == 0;
            (if on_rank { (s & 56) + (down >> 3) } else { down }, if on_rank { (s & 56) + (up >> 3) } else { up })
        } else {
            (63 - down, up)
        }
    }
}

/// What an update looks at: worked out first, so that it is on its way from memory while the relations are found. All in
/// whole words, read as they were written: a load of what several stores have just written waits for all of them to leave
/// the store queue.
pub(super) struct Work {
    /// Men that left or came, for each perspective: first the men not to count him with, then his partners, as squares; and
    /// his place in the table | his square << 16 | the perspective << 24 | 1 << 32 if he came.
    men: [[u64; 2]; 4 * 64 + 1],
    n: usize,
    /// Two men that stayed, whose class changed, for each perspective: the half of the first man's block | the other man's
    /// kind << 16 | his square << 24 | the perspective << 32 | the classes << 40 and << 48.
    moved: [u64; 2 * 12 * 64 + 2],
    m: usize,
}
impl Work {
    pub(super) const EMPTY: Work = Work { men: [[0; 2]; 4 * 64 + 1], n: 0, moved: [0; 2 * 12 * 64 + 2], m: 0 };
}

/// Where rows are written, by perspective and whether they come. What goes grows downwards, to lower places.
struct Out {
    to: [[*mut u32; 2]; 2],
    w: *const u8,
    first: u32,
    shift: u32,
}

impl Out {
    /// Notes the row that a pair of number `x` has in `class`, if it has one and `on`. Without branches, which would be hard
    /// to predict: written always, and counted if so. Starts to load `LOAD` lines of it if it comes: what goes came not
    /// long ago.
    ///
    /// # Safety
    /// There is room.
    #[inline(always)]
    unsafe fn put<const LOAD: usize>(&mut self, p: usize, came: usize, x: u32, class: u32, on: bool) {
        let classes = x >> CLASSES;
        let row = (x & !(!0 << CLASSES)) + (classes & !(!0 << class)).count_ones();
        let is = (on as u32 & classes >> class & 1) as isize;
        let byte = self.first.wrapping_add(row << self.shift);
        let to = &mut self.to[p & 1][came & 1];
        // SAFETY: per the caller.
        unsafe {
            **to = byte;
            *to = to.offset(if came == 1 { is } else { -is });
        }
        if LOAD != 0 {
            // Else a line that is near anyway.
            let load = is as usize & came == 1;
            prefetch::<0, LOAD>(if load { self.w.wrapping_add(byte as usize) } else { *to as *const u8 });
        }
    }
}

impl Chosen {
    /// `ids` in rising order; `first`: the byte of the first row in the relations' table, if the rows are there.
    pub(crate) fn new(ids: &[u32], width: usize, first: u32) -> Result<Self, String> {
        if !matches!(width, 64 | 128 | 256 | 512) || width > COLS {
            return Err(format!("chosen pairs: rows of {width} columns"));
        }
        if !ids.windows(2).all(|w| w[0] < w[1]) || ids.last().is_some_and(|&x| x as usize >= IDS) || (ids.len() + 1) * width + first as usize > u32::MAX as usize {
            return Err("chosen pairs: numbers that are no pairs, or not in rising order".into());
        }
        // (man, partner, number)
        let mut v: Vec<(u16, u16, u32)> = Vec::with_capacity(2 * ids.len());
        let (mut a, mut start, mut across) = (0, 0, 0);
        let mut i = 0;
        while i < ids.len() {
            let q = ids[i] as usize / 3;
            let (row, mut classes) = (i as u32, 0);
            while i < ids.len() && ids[i] as usize / 3 == q {
                classes |= 1 << (ids[i] % 3);
                i += 1;
            }
            while q - start >= MEN - 1 - a {
                start += MEN - 1 - a;
                a += 1;
            }
            let b = a + 1 + q - start;
            // Nothing between tells from one: a toggle between the nearest two. One from two: also one more man between.
            if classes & 6 != 0 {
                across |= 0xFFF;
            } else if aligned(a % 64, b % 64) {
                across |= 0xF;
            }
            v.push((a as u16, b as u16, row | classes << CLASSES));
            v.push((b as u16, a as u16, row | classes << CLASSES));
        }
        v.sort_unstable();
        // SAFETY (all): all-zero is valid.
        let mut men = unsafe { crate::nnue::head::hot_table::<Man>(MEN) };
        let mut number = unsafe { crate::nnue::head::hot_table::<u32>(v.len() + 1) };
        for (i, &(a, b, x)) in v.iter().enumerate() {
            men[a as usize][b as usize / 384].with[b as usize / 64 % 6] |= 1 << (b % 64);
            number[i] = x;
        }
        let mut n = 0;
        for half in men.iter_mut().take(MEN).flatten() {
            half.first = n;
            let mut before = 0;
            for k in 0..6 {
                half.before[k] = before;
                before += half.with[k].count_ones() as u16;
            }
            n += before as u32;
        }
        let rows = unsafe { if width == COLS { HugeBuf::<Line>::zeroed(0) } else { crate::nnue::head::hot_table::<Line>(ids.len() * width / 64) } };
        let mut c = Chosen { men, number, width, rows, first, across, dense: ids.len() > 40_000, alone: false, stop: 0, n: ids.len() };
        if width != COLS {
            c.fill(|_, _| 0);
        }
        Ok(c)
    }

    /// Writes rows of fewer columns than the relations'; `value(row, c)`: of lane `c` of those they feed.
    pub(super) fn fill(&mut self, value: impl Fn(usize, usize) -> i8) {
        for (r, to) in self.rows.chunks_exact_mut(self.width / 64).enumerate() {
            write_row(to, |c| value(r, c));
        }
    }

    /// The number of the pair of a man, `half` of whose block it is, and another of kind `k` on `t` as the perspective sees
    /// him, and whether the pair has any rows.
    #[inline(always)]
    fn of(&self, half: &Half, k: usize, t: usize) -> (u32, bool) {
        debug_assert!(k < 6);
        // SAFETY: a man's code ends in his kind, below 6. No half has more partners than numbers from its first on, and
        // there is one more number at the end.
        unsafe {
            let with = *half.with.get_unchecked(k);
            let nth = (with & !(!0 << (t & 63))).count_ones();
            let x = *self.number.as_ptr().add((half.first + *half.before.get_unchecked(k) as u32 + nth) as usize);
            (x, with >> (t & 63) & 1 == 1)
        }
    }

    /// What `diff` needs to know of the two boards, into `work`, its lines of the tables on their way from memory. `at`: where
    /// the boards differ.
    #[inline(always)]
    pub(super) fn prepare(&self, old: &Seen, new: &Seen, at: u64, flip: [usize; 2], work: &mut Work) {
        let men = self.men.as_ptr();
        let man = |code: usize, s: usize, p: usize| MAN[(code ^ 8 * p) & 15] as usize + ((s ^ flip[p]) & 63);
        let mut n = 0;
        for (came, board) in [old, new].into_iter().enumerate() {
            let mut done = [0u64; 2];
            let mut x = board.occ & at;
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                for p in 0..2 {
                    let m = man(board.codes[s] as usize, s, p);
                    prefetch::<0, 2>(men.wrapping_add(m) as *const u8);
                    // Without the men dealt with before: a pair of two counts once.
                    done[p] |= 1 << ((s ^ flip[p]) & 63);
                    // SAFETY: two for each of at most 64 men on either board.
                    let to = unsafe { work.men.get_unchecked_mut(n) };
                    to[0] = done[p];
                    to[1] = (m | s << 16 | p << 24 | came << 32) as u64;
                    n += 1;
                }
            }
        }
        work.n = n;
        // Pairs of men that stayed, with a square between them that was filled or emptied.
        let (toggled, stay) = (old.occ ^ new.occ, old.occ & new.occ & !at);
        let (mut x, mut n) = (if MEASURE && self.stop != 0 { 0 } else { toggled }, 0);
        while x != 0 {
            let mut around = [const { std::mem::MaybeUninit::<Near>::uninit() }; 4];
            let (mut pairs, mut squares) = (0u64, [0u8; 4]);
            for i in 0..4 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                squares[i] = s as u8;
                // SAFETY: `near` only writes, and all of it.
                pairs |= (near(s, stay, unsafe { &mut *around[i].as_mut_ptr() }) & self.across) << (16 * i);
                if x == 0 {
                    break;
                }
            }
            while pairs != 0 {
                let e = pairs.trailing_zeros() as usize;
                pairs &= pairs - 1;
                let s = squares[e >> 4 & 3] as usize;
                // SAFETY: written above, as it has a pair.
                let (a, b) = unsafe { around[e >> 4 & 3].assume_init_ref() }.pair(s, e & 15);
                let between = between(a, b);
                let class = |board: &Seen| (between & board.occ).count_ones().min(2) as usize;
                let (was, is) = (class(old), class(new));
                // At the first such square only.
                let on = (was != is) & ((between & toggled).trailing_zeros() as usize == s);
                let (ka, kb) = (new.codes[a & 63] as usize, new.codes[b & 63] as usize);
                for p in 0..2 {
                    let half = 2 * man(ka, a, p) + (kb >> 3 ^ p) % 2;
                    prefetch::<0, 1>((men as *const Half).wrapping_add(half) as *const u8);
                    // SAFETY: twelve pairs at each of at most 64 squares.
                    unsafe { *work.moved.get_unchecked_mut(n + p) = (half | (kb & 7) << 16 | ((b ^ flip[p]) & 63) << 24 | p << 32 | was << 40 | is << 48) as u64 };
                }
                n += 2 * on as usize;
            }
        }
        work.m = n;
    }

    /// Writes to the lists of `l` the rows that went and came from `old` to `new`, whose views are known, for the
    /// perspectives `want`, after `prepare` for these two. After the relations' (`Side`).
    #[inline(always)]
    pub(super) fn diff(&self, w: *const u8, old: &Seen, new: &Seen, want: [bool; 2], flip: [usize; 2], l: &mut Lists) {
        if MEASURE && self.stop == 1 {
            l.more = [0; 2];
            return;
        }
        match (self.width, self.dense) {
            (64, false) => self.find::<1, false>(w, old, new, want, flip, l),
            (64, true) => self.find::<1, true>(w, old, new, want, flip, l),
            (128, false) => self.find::<2, false>(w, old, new, want, flip, l),
            (128, true) => self.find::<2, true>(w, old, new, want, flip, l),
            (256, false) => self.find::<4, false>(w, old, new, want, flip, l),
            (256, true) => self.find::<4, true>(w, old, new, want, flip, l),
            (_, false) => self.find::<8, false>(w, old, new, want, flip, l),
            (_, true) => self.find::<8, true>(w, old, new, want, flip, l),
        }
    }

    /// `LOAD`: lines of a row. `DENSE`: many of the pairs on the board are in the list, so whether one is is hard to predict.
    #[inline(never)]
    fn find<const LOAD: usize, const DENSE: bool>(&self, w: *const u8, old: &Seen, new: &Seen, want: [bool; 2], flip: [usize; 2], l: &mut Lists) {
        let joined = LOAD * 64 == COLS;
        // Both lists grow away from the relations': what goes downwards from the first, what comes upwards from the last.
        let (gone, n) = if joined { (MORE, MORE + l.n) } else { (OWN, OWN) };
        let start = [0, 1].map(|p| {
            let row = &raw mut l.row[p] as *mut u32;
            // SAFETY: the lists have room for all pairs of 64 men on either side (`MORE`).
            unsafe { [row.add(gone).sub(1), row.add(n)] }
        });
        let w = if joined { w } else { self.rows.as_ptr() as *const u8 };
        let mut out = Out { to: start, w, first: self.first, shift: (64 * LOAD as u32).trailing_zeros() };
        let (boards, work) = ([old, new], &mut l.work);
        let byte = |x: u64, at: u32| (x >> at) as usize & 255;
        // SAFETY: `prepare` wrote the first `n` men and `m` pairs, all places in the table; the entry behind the men with
        // partners is written here. There is room in the lists.
        unsafe {
            let men = work.men.as_mut_ptr();
            let mut n = 0;
            for i in 0..work.n {
                let [not, who] = [(*men.add(i))[0], (*men.add(i))[1]];
                let p = byte(who, 24) & 1;
                let m = self.men.get_unchecked(who as usize & 0xFFFF);
                let with = partners(m, view(&boards.get_unchecked(byte(who, 32) & 1).views, p)) & !not & (want[p] as u64).wrapping_neg();
                (*men.add(n))[0] = with;
                (*men.add(n))[1] = who;
                n += (with != 0) as usize;
            }
            if MEASURE && self.stop == 2 {
                n = 0;
            }
            (*men.add(n))[0] = 0;
            let mut e = men as *const [u64; 2];
            let mut left = (*e)[0];
            while left != 0 {
                let who = (*e)[1];
                let (s, p, came) = (byte(who, 16), byte(who, 24) & 1, byte(who, 32) & 1);
                let board = *boards.get_unchecked(came);
                let t = left.trailing_zeros() as usize;
                let u = (t ^ flip[p]) & 63;
                let class = (between(s.min(u), s.max(u)) & board.occ).count_ones().min(2);
                let code = board.codes[u] as usize ^ 8 * p;
                let (x, _) = self.of(&self.men.get_unchecked(who as usize & 0xFFFF)[code >> 3 & 1], code & 7, t);
                out.put::<LOAD>(p, came, x, class, true);
                left &= left - 1;
                // On to the next man, without a branch.
                e = e.add((left == 0) as usize);
                left |= (*e)[0] & ((left == 0) as u64).wrapping_neg();
            }
            for i in 0..work.m {
                let m = *work.moved.get_unchecked(i);
                let (half, p) = (&*(self.men.as_ptr() as *const Half).add(m as usize & 0xFFFF), byte(m, 32) & 1);
                let (x, has) = self.of(half, byte(m, 16), byte(m, 24));
                let on = has & want[p];
                if !DENSE && !on {
                    continue;
                }
                out.put::<0>(p, 0, x, byte(m, 40) as u32, on);
                out.put::<LOAD>(p, 1, x, byte(m, 48) as u32, on);
            }
        }
        if crate::pairbench::COUNTING {
            // SAFETY: one thread.
            unsafe { crate::pairbench::COUNT[0] += 1 };
        }
        for p in 0..2 {
            // SAFETY: both stem from the same array.
            l.more[p] = unsafe { start[p][0].offset_from(out.to[p][0]) as u64 | (out.to[p][1].offset_from(start[p][1]) as u64) << 32 };
            if crate::pairbench::COUNTING {
                // SAFETY: one thread.
                unsafe { crate::pairbench::COUNT[1] += (l.more[p] >> 32) + (l.more[p] & 0xFFFF) };
            }
        }
    }

    /// Whether the rows go through the relations' pass.
    #[inline(always)]
    pub(super) fn joined(&self) -> bool {
        self.width == COLS
    }

    /// The pass over the first lanes of `to` if the rows feed fewer columns than the relations'.
    ///
    /// # Safety
    /// `to` is a valid sum, and `diff` filled the lists.
    #[inline(always)]
    pub(super) unsafe fn apply(&self, l: &Lists, p: usize, to: *mut Extra) {
        let [gone, came] = [l.more[p] as u32 as usize, (l.more[p] >> 32) as usize];
        if gone + came == 0 {
            return;
        }
        let row = &raw const l.row[p] as *const u32;
        let (w, to) = (self.rows.as_ptr() as *const u8, to as *mut i16);
        // SAFETY: per the caller; the lanes lie in the sum.
        unsafe {
            let middle = row.add(OWN);
            let l = Found { subs: std::slice::from_raw_parts(middle.sub(gone), gone), adds: std::slice::from_raw_parts(middle, came) };
            match self.width {
                64 => narrow::<64, 32>(w, to, l),
                128 => narrow::<128, 64>(w, to, l),
                _ => narrow::<256, 128>(w, to, l),
            }
        }
    }

    /// The bytes of the rows of `b` by the definition, for perspective `p`, and where its rows are.
    #[cfg(test)]
    pub(super) fn by_walking(&self, b: &crate::Board, p: usize) -> Vec<usize> {
        let mut out = Vec::new();
        for id in ids(b, p) {
            let (a, c) = unpair(id / 3);
            let m = &self.men[a];
            let (x, on) = self.of(&m[c / 384], c / 64 % 6, c % 64);
            if on && x >> CLASSES >> (id % 3) & 1 == 1 {
                let row = (x & !(!0 << CLASSES)) + (x >> CLASSES & !(!0 << (id % 3))).count_ones();
                out.push(self.first as usize + row as usize * self.width);
            }
        }
        out
    }

    #[cfg(test)]
    pub(super) fn add_by_walking(&self, w: *const u8, b: &crate::Board, p: usize, out: &mut Extra) {
        for at in self.by_walking(b, p) {
            let one = [at as u32];
            let l = Found { subs: &[], adds: &one };
            let to = out.0.as_mut_ptr();
            // SAFETY: a row of the table, and a valid sum.
            unsafe {
                match self.width {
                    COLS => super::sum_plain::<COLS>(w, to, to, l),
                    _ => {
                        let w = self.rows.as_ptr() as *const u8;
                        match self.width {
                            64 => narrow::<64, 32>(w, to, l),
                            128 => narrow::<128, 64>(w, to, l),
                            _ => narrow::<256, 128>(w, to, l),
                        }
                    }
                }
            }
        }
    }
}

/// Writes a row as the kernels read it.
pub(super) fn write_row(to: &mut [Line], value: impl Fn(usize) -> i8) {
    for c in 0..to.len() * 64 {
        let p = super::place(c);
        to[p / 64].0[p % 64] = value(c) as u8 ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
    }
}

/// `C` lanes: on x86 the first, elsewhere the first `HALF` of both halves.
///
/// # Safety
/// As `sum`.
#[inline(always)]
unsafe fn narrow<const C: usize, const HALF: usize>(w: *const u8, to: *mut i16, l: Found) {
    // SAFETY: per the caller.
    unsafe {
        if cfg!(target_arch = "x86_64") || C == COLS {
            sum::<C>(w, to, to, l);
        } else {
            sum::<HALF>(w, to, to, l);
            sum::<HALF>(w.add(HALF), to.add(COLS / 2), to.add(COLS / 2), l);
        }
    }
}

/// A list for a build that measures, or a test: its ids, its width and what it stands for.
pub(super) struct Listed {
    pub(super) ids: Vec<u32>,
    pub(super) width: usize,
    alone: bool,
    stop: u8,
    /// Rows by a rule in place of zeros (tests): the most a value can be.
    most: i64,
}

/// The lists named in `PAIR_LISTS`, `file:width[:alone][:random]` with commas between; "none" for no pairs.
pub(super) fn measured() -> Vec<Listed> {
    #[cfg(test)]
    if let Some(l) = tests::LISTED.take() {
        return vec![l];
    }
    let Some(names) = MEASURE.then(|| crate::env_var("PAIR_LISTS").ok()).flatten() else { return Vec::new() };
    names
        .split(',')
        .map(|one| {
            let mut part = one.split(':');
            let file = std::fs::read(part.next().unwrap()).unwrap_or_else(|e| panic!("{one}: {e}"));
            let width = part.next().and_then(|w| w.parse().ok()).unwrap_or(COLS);
            let more: Vec<&str> = part.collect();
            let ids = file.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
            Listed { ids, width, alone: more.contains(&"alone"), stop: (1..4).find(|i| more.contains(&&*format!("stop{i}"))).unwrap_or(0), most: if more.contains(&"random") { 9 } else { 0 } }
        })
        .collect()
}

/// Compiles the lists; rows of `COLS` go into the relations' table `w` from row `first` on.
pub(super) fn compile(lists: Vec<Listed>, w: &mut [Line], mut first: usize) -> Result<Vec<Chosen>, String> {
    let mut out = Vec::new();
    for l in lists {
        let joined = l.width == COLS;
        let mut c = Chosen::new(&l.ids, l.width, if joined { (first * COLS) as u32 } else { 0 })?;
        (c.alone, c.stop) = (l.alone, l.stop);
        if joined {
            for (r, to) in w[first * COLS / 64..].chunks_exact_mut(COLS / 64).take(c.n).enumerate() {
                write_row(to, |i| example(r, i, l.most));
            }
            first += c.n;
        } else if l.most > 0 {
            c.fill(|r, i| example(r, i, l.most));
        }
        out.push(c);
    }
    Ok(out)
}

/// A value in `-most..=most` that looks random.
pub(super) fn example(r: usize, c: usize, most: i64) -> i8 {
    if most == 0 {
        return 0;
    }
    let mut x = (r * COLS + c + 1) as u64;
    ((crate::tt::splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i8
}

/// The definition: the ids of the pairs of a board for perspective `p`, looked for man by man.
#[allow(dead_code)]
pub(crate) fn ids(b: &crate::Board, p: usize) -> Vec<usize> {
    let king = (0..64).find(|&s| b.squares[s].is_some_and(|x| x.color as usize == p && x.kind == crate::PieceType::King)).unwrap();
    let flip = if p == 1 { 56 } else { 0 } ^ if king & 7 >= 4 { 7 } else { 0 };
    let men: Vec<(usize, usize)> =
        (0..64).filter_map(|s| b.squares[s].map(|x| (((x.color as usize != p) as usize * 6 + x.kind as usize) * 64 + (s ^ flip), s))).collect();
    let mut out = Vec::new();
    for &(a, s) in &men {
        for &(c, t) in men.iter().filter(|m| m.0 > a) {
            let (df, dr) = ((t % 8) as i32 - (s % 8) as i32, (t / 8) as i32 - (s / 8) as i32);
            let mut class = 0;
            if df == 0 || dr == 0 || df.abs() == dr.abs() {
                let (mut f, mut r) = ((s % 8) as i32 + df.signum(), (s / 8) as i32 + dr.signum());
                while (r * 8 + f) as usize != t {
                    class += b.squares[(r * 8 + f) as usize].is_some() as usize;
                    (f, r) = (f + df.signum(), r + dr.signum());
                }
            }
            out.push(3 * pair_id(a, c) + class.min(2));
        }
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::tt::splitmix64;
    use std::cell::Cell;

    std::thread_local! {
        /// What the next `Rows` made in this thread have.
        pub(crate) static LISTED: Cell<Option<Listed>> = const { Cell::new(None) };
    }

    pub(crate) fn some(n: usize, seed: u64) -> Vec<u32> {
        let (mut x, mut s) = (seed, std::collections::BTreeSet::new());
        while s.len() < n {
            s.insert((splitmix64(&mut x) % IDS as u64) as u32);
        }
        s.into_iter().collect()
    }

    /// Updates from any board to any board give the sums of the definition, with lists of all sizes and widths.
    #[test]
    fn updates_match_the_definition() {
        for (n, width) in [(1_000, 64), (20_000, 128), (200_000, 256), (200_000, COLS), (20_000, COLS), (IDS, 64), (1, 64), (20_001, 64), (200_001, 256)] {
            let (ids, most) = (if n == IDS { (0..IDS as u32).collect() } else if n % 1000 == 1 && n > 1 { some(n, n as u64).into_iter().filter(|x| x % 3 == 0).collect() } else { some(n, n as u64) }, if n == IDS { 3 } else { 100 });
            LISTED.set(Some(Listed { ids, width, alone: false, stop: 0, most }));
            super::super::tests::updates(super::super::ROWS + super::super::hot::TAIL);
            assert!(LISTED.take().is_none());
        }
    }

    /// For comparing with the trainer (research/pair-engine/rows.rs): positions of random games and their rows.
    #[test]
    #[ignore = "a tool: PAIR_IDS names the list"]
    fn agreement() {
        let ids: Vec<u32> = std::fs::read(std::env::var("PAIR_IDS").unwrap()).unwrap().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let c = Chosen::new(&ids, 64, 0).unwrap();
        let (mut seed, mut moves) = (5, Vec::new());
        for fen in crate::uci::BENCH_FENS.iter().cycle().take(2000) {
            let mut b = crate::Board::new();
            b.set_fen(fen);
            for _ in 0..splitmix64(&mut seed) % 30 {
                b.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                b.make_move(moves[(splitmix64(&mut seed) >> 1) as usize % moves.len()]);
            }
            let rows = [0, 1].map(|p| {
                let mut v: Vec<usize> = c.by_walking(&b, p).iter().map(|x| x / 64).collect();
                v.sort_unstable();
                v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")
            });
            println!("ROWS {} | {} | {}", crate::tune::board_to_fen(&b), rows[0], rows[1]);
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(pair_id(766, 767), IDS / 3 - 1);
        for (a, b) in [(0, 1), (0, 767), (5, 700), (383, 384), (766, 767)] {
            assert_eq!(unpair(pair_id(a, b)), (a, b));
        }
    }
}
