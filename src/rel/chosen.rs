//! Pairs of men that a machine has chosen (docs/pair-engine-2027-01-01.md): any list of them, compiled when a net is loaded.
//!
//! A man is one of 768: colour (0 = the perspective's own) * 384 + kind * 64 + square, as the perspective sees them. An input
//! is two men `a < b` and a class: how many men stand between them on a common line, 0, 1, or 2 for more; 0 off a line. Its
//! id is the trainer's (`tools/nnue-trainer/src/found.rs`): `3 * pair_id(a, b) + class`.
//!
//! An update compares two boards. What a man that left or came brings is read from one block of its own (`Man`). A pair of
//! two men that stayed can only have changed its class if a square between them was filled or emptied (`near`).
//!
//! The twin of a pair has the colours swapped and the board turned upside down: what the other side sees of the same two
//! men, if both kings are on the same half. Lists hold both or neither (a missing one is added here, its row zero), so
//! one look finds a pair for both sides: the tables are by the men as white sees them, one for each half a king can be on.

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

/// The men by code (`Codes`); the places of no kind are empty.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub(super) struct Boards([u64; if ON { 16 } else { 0 }]);
pub(super) const NONE: Boards = Boards([0; if ON { 16 } else { 0 }]);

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

/// A pair's number: its first row for white, and from this bit on which classes have one. Rows of a pair and its twin take
/// turns, so black's row is the other one of two, `row ^ 1`.
const CLASSES: u32 = 29;
/// Where in `Side` the lists of rows with a pass of their own meet.
const OWN: usize = 3 * MORE + super::ROOM;

/// The small tables that an update reads, together in one huge page with the men and, behind them, their partners' numbers:
/// on virtual servers small pages read at random cost more than their instructions.
#[repr(C, align(64))]
struct Tables {
    /// For perspectives whose king is on files a-d, then for the others: by code without its gaps, and square.
    men: [Man; 2 * MEN],
    lines: Lines,
    along: [u8; 128],
    steps: [u64; 8],
    man: [u16; 16],
    /// By code, the codes of the other man: kinds with any pair whose class the list asks for.
    lined: [u16; 16],
}

#[derive(Clone)]
pub(crate) struct Chosen {
    /// `Tables`, and by man and partner their pairs' numbers, one more at the end.
    tables: HugeBuf<Line>,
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
    /// 3, or 0 if a pair counts whatever stands between the two: then every id is one of class 0.
    classed: u32,
    /// Whether a move's men are requested when it is made.
    soon: bool,
    /// The list stands for the relations too (measuring).
    pub(crate) alone: bool,
    /// Measuring: 1 only the views, 2 and the men, 3 and their partners' rows, 0 all.
    stop: u8,
    /// Rows, with those of twins that the list lacks; and which row of the file each is.
    pub(crate) n: usize,
    from: Vec<Option<u32>>,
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

#[inline(always)]
pub(super) fn boards(b: &BoardBB, out: &mut Boards) {
    if !ON {
        return;
    }
    // A word at a time: a vector of words of which a move has just written one waits for it to leave the store queue.
    let to = &mut out.0;
    let p = &b.pieces;
    let word = |x: &u64| {
        // SAFETY: a plain read, not to be joined with its neighbours.
        unsafe { std::ptr::read_volatile(x) }
    };
    (to[0], to[1], to[2], to[3], to[4], to[5]) = (word(&p[0][0]), word(&p[0][1]), word(&p[0][2]), word(&p[0][3]), word(&p[0][4]), word(&p[0][5]));
    (to[8], to[9], to[10], to[11], to[12], to[13]) = (word(&p[1][0]), word(&p[1][1]), word(&p[1][2]), word(&p[1][3]), word(&p[1][4]), word(&p[1][5]));
}

/// The men of `v` that `m` is in pairs with, as squares.
#[inline(always)]
fn partners(m: &Man, v: &Boards) -> u64 {
    assert!(ON);
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; both are 128 bytes and aligned.
    return unsafe {
        use std::arch::x86_64::*;
        let (m, v) = (m as *const Man as *const __m256i, v as *const Boards as *const __m256i);
        let and = |i: usize| _mm256_and_si256(_mm256_load_si256(m.add(i)), _mm256_load_si256(v.add(i)));
        let all = _mm256_or_si256(_mm256_or_si256(and(0), and(1)), _mm256_or_si256(and(2), and(3)));
        let two = _mm_or_si128(_mm256_castsi256_si128(all), _mm256_extracti128_si256::<1>(all));
        _mm_cvtsi128_si64(_mm_or_si128(two, _mm_unpackhi_epi64(two, two))) as u64
    };
    #[cfg(target_arch = "aarch64")]
    // SAFETY: NEON is baseline; both are 128 bytes.
    return unsafe {
        use std::arch::aarch64::*;
        let (m, v) = (m as *const Man as *const u64, v as *const Boards as *const u64);
        let and = |i: usize| vandq_u64(vld1q_u64(m.add(2 * i)), vld1q_u64(v.add(2 * i)));
        let all = vorrq_u64(vorrq_u64(vorrq_u64(and(0), and(1)), and(2)), vorrq_u64(vorrq_u64(and(4), and(5)), and(6)));
        vgetq_lane_u64::<0>(all) | vgetq_lane_u64::<1>(all)
    };
    #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
    return (0..16).filter(|k| k % 8 < 6).fold(0, |h, k| h | m[k / 8].with[k % 8] & v.0[k]);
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
fn between(tables: &Tables, a: usize, b: usize) -> u64 {
    let wide = |s: usize| s + (s & 56);
    let line = tables.along[wide(b).wrapping_sub(wide(a)) & 127] as usize & 7;
    tables.steps[line] << (a & 63) & !(!0 << (b & 63))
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
fn near(lines: &Lines, s: usize, on: u64, out: &mut Near) -> u64 {
    #[cfg(all(target_feature = "avx2", target_feature = "bmi2"))]
    // SAFETY: the features are enabled for the whole build; `LINES` and `out` are aligned.
    return unsafe {
        use std::arch::x86_64::*;
        let file = _pdep_u64(on >> (s & 56), 0x0101_0101_0101_0101);
        let one = |all: __m256i, first: u64| _mm256_blend_epi32::<0b11>(all, _mm256_castsi128_si256(_mm_cvtsi64_si128(first as i64)));
        let all = _mm256_and_si256(one(_mm256_set1_epi64x(on as i64), file), _mm256_load_si256(lines.0[s & 63].as_ptr() as *const __m256i));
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
            let on = on & if i == 0 { 0xFF << (s & 56) } else { lines.0[s & 63][i] };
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
    /// Men that left or came, for both perspectives or for each: their partners there, as squares; the place in the table |
    /// the square << 16 | the perspectives << 24 | 1 << 32 if he came.
    men: [[u64; 2]; 4 * 64 + 1],
    /// Their pairs: the place of the number | the perspectives << 32 | 1 << 40 if it came | the class << 48.
    hits: [u64; 4 * super::MORE + 1],
    n: usize,
    /// Two men that stayed, whose class changed, the same way: the half of the first man's block | the other man's kind <<
    /// 16 | his square << 24 | the perspectives << 32 | the classes << 40 and << 48.
    moved: [u64; 2 * 12 * 64 + 2],
    m: usize,
}
impl Work {
    pub(super) const EMPTY: Work = Work { men: [[0; 2]; 4 * 64 + 1], hits: [0; 4 * super::MORE + 1], n: 0, moved: [0; 2 * 12 * 64 + 2], m: 0 };
}

/// Where rows are written, by perspective: those that come, upwards, and those that go, downwards.
struct Out {
    came: [*mut u32; 2],
    gone: [*mut u32; 2],
    w: *const u8,
    first: u32,
    shift: u32,
}

impl Out {
    /// Notes the rows that a pair of number `x` has in `class`, if it has any, for the perspectives `to` (bits). Without
    /// branches, which would be hard to predict: written always, and counted if so. Starts to load `LOAD` lines of those
    /// that come: what goes came not long ago.
    ///
    /// # Safety
    /// There is room.
    #[inline(always)]
    unsafe fn put<const LOAD: usize>(&mut self, to: usize, came: usize, x: u32, class: u32) {
        let classes = x >> CLASSES;
        let row = (x & !(!0 << CLASSES)) + 2 * (classes & !(!0 << class)).count_ones();
        let to = to & (classes >> class & 1).wrapping_neg() as usize;
        for p in 0..2 {
            let byte = self.first.wrapping_add((row ^ p as u32) << self.shift);
            let is = to >> p & 1;
            let (up, down) = (is & came, is & !came);
            // SAFETY: per the caller.
            unsafe {
                *self.came[p] = byte;
                *self.gone[p] = byte;
                self.came[p] = self.came[p].add(up);
                self.gone[p] = self.gone[p].sub(down);
            }
            if LOAD != 0 {
                // Else a line that is near anyway.
                prefetch::<0, LOAD>(if up != 0 { self.w.wrapping_add(byte as usize) } else { self.came[p] as *const u8 });
            }
        }
    }
}

impl Chosen {
    /// `ids` in rising order; `first`: the byte of the first row in the relations' table, if the rows are there.
    pub(crate) fn new(ids: &[u32], width: usize, first: u32, plain: bool) -> Result<Self, String> {
        if !matches!(width, 64 | 128 | 256 | 512) || width > COLS {
            return Err(format!("chosen pairs: rows of {width} columns"));
        }
        if !ids.windows(2).all(|w| w[0] < w[1]) || ids.last().is_some_and(|&x| x as usize >= IDS) || (ids.len() + 1) * width + first as usize > u32::MAX as usize {
            return Err("chosen pairs: numbers that are no pairs, or not in rising order".into());
        }
        if plain && ids.iter().any(|x| x % 3 != 0) {
            return Err("chosen pairs: a class in a list without".into());
        }
        // With the twins that are missing: a pair by its men, as the other side sees it.
        let twin = |q: usize| {
            let (a, b) = unpair(q);
            let (a, b) = ((a ^ 56) + 384, (b ^ 56) + 384);
            let (a, b) = (a % MEN, b % MEN);
            pair_id(a.min(b), a.max(b))
        };
        // By pair: its classes, here or as a twin, and its first row.
        let mut pair = vec![(0u32, u32::MAX); IDS / 3];
        let mut last = (usize::MAX, 0);
        for &id in ids {
            let (q, class) = (id as usize / 3, 1 << (id % 3));
            if last.0 != q {
                last = (q, twin(q));
            }
            pair[q].0 |= class;
            pair[last.1].0 |= class;
        }
        let (mut n, mut from) = (0u32, Vec::new());
        for q in 0..pair.len() {
            let (classes, row) = pair[q];
            if classes == 0 || row != u32::MAX {
                continue;
            }
            let other = twin(q);
            (pair[other].1, pair[q].1) = (n + 1, n);
            for class in (0..3).filter(|c| classes >> c & 1 == 1) {
                from.extend([q, other].map(|q| ids.binary_search(&((3 * q + class) as u32)).ok().map(|i| i as u32)));
                n += 2;
            }
        }
        if (n as usize + 1) * width + first as usize > u32::MAX as usize || n >> CLASSES != 0 {
            return Err("chosen pairs: too many".into());
        }
        // (half of the board and man, partner, number)
        let mut v: Vec<(u16, u16, u32)> = Vec::with_capacity(4 * n as usize);
        let (mut across, mut lined) = (0, [0u16; 16]);
        for (q, &(classes, row)) in pair.iter().enumerate().filter(|p| p.1 .0 != 0) {
            let (a, b) = unpair(q);
            // Nothing between tells from one: a toggle between the nearest two. One from two: also one more man between.
            if aligned(a % 64, b % 64) && !plain {
                across |= if classes & 6 != 0 { 0xFFF } else { 0xF };
                let code = |m: usize| m / 384 * 8 + m / 64 % 6;
                lined[code(a)] |= 1 << code(b);
                lined[code(b)] |= 1 << code(a);
            }
            let x = row | classes << CLASSES;
            for half in 0..2 {
                let (a, b) = (a ^ 7 * half, b ^ 7 * half);
                v.push(((half * MEN + a) as u16, b as u16, x));
                v.push(((half * MEN + b) as u16, a as u16, x));
            }
        }
        v.sort_unstable();
        // SAFETY (all): all-zero is valid.
        let mut buf = unsafe { crate::nnue::head::hot_table::<Line>((std::mem::size_of::<Tables>() + 4 * (v.len() + 1)).div_ceil(64)) };
        // SAFETY: the buffer is that long, and aligned; all-zero is valid.
        let (tables, number) = unsafe {
            let t = buf.as_mut_ptr() as *mut Tables;
            (&mut *t, std::slice::from_raw_parts_mut(t.add(1) as *mut u32, v.len() + 1))
        };
        (tables.lines, tables.along, tables.steps, tables.man, tables.lined) = (Lines(LINES.0), ALONG, STEPS, MAN, lined);
        let men = &mut tables.men;
        for (i, &(a, b, x)) in v.iter().enumerate() {
            men[a as usize][b as usize / 384].with[b as usize / 64 % 6] |= 1 << (b % 64);
            number[i] = x;
        }
        let mut k = 0;
        for half in men.iter_mut().flatten() {
            half.first = k;
            let mut before = 0;
            for k in 0..6 {
                half.before[k] = before;
                before += half.with[k].count_ones() as u16;
            }
            k += before as u32;
        }
        let n = n as usize;
        let rows = unsafe { if width == COLS { HugeBuf::<Line>::zeroed(0) } else { crate::nnue::head::hot_table::<Line>(n * width / 64) } };
        let mut c = Chosen { tables: buf, width, rows, first, across, dense: n > 40_000, classed: if plain { 0 } else { 3 }, soon: false, alone: false, stop: 0, n, from };
        if width != COLS {
            c.fill(&mut [], |_, _| 0);
        }
        Ok(c)
    }

    /// Writes the rows; `value(row, c)`: lane `c` of those that a row of the file feeds. `w`: the relations' table, if they
    /// belong there.
    pub(super) fn fill(&mut self, w: &mut [Line], value: impl Fn(usize, usize) -> i8) {
        let to = if self.width == COLS { &mut w[self.first as usize / 64..] } else { &mut self.rows[..] };
        for (r, to) in to.chunks_exact_mut(self.width / 64).take(self.n).enumerate() {
            write_row(to, |c| self.from[r].map_or(0, |r| value(r as usize, c)));
        }
    }

    #[inline(always)]
    fn tables(&self) -> &Tables {
        // SAFETY: `new` made it so.
        unsafe { &*(self.tables.as_ptr() as *const Tables) }
    }
    #[inline(always)]
    fn numbers(&self) -> *const u32 {
        // SAFETY: as above.
        unsafe { (self.tables.as_ptr() as *const Tables).add(1) as *const u32 }
    }

    /// The place of the number of the pair of a man, `half` of whose block it is, and another of kind `k` on `t`, and whether
    /// the pair has any rows.
    #[inline(always)]
    fn place(half: &Half, k: usize, t: usize) -> (usize, bool) {
        debug_assert!(k < 6);
        // SAFETY: a man's code ends in his kind, below 6.
        unsafe {
            let with = *half.with.get_unchecked(k);
            let nth = (with & !(!0 << (t & 63))).count_ones();
            ((half.first + *half.before.get_unchecked(k) as u32 + nth) as usize, with >> (t & 63) & 1 == 1)
        }
    }
    #[cfg(test)]
    fn of(&self, half: &Half, k: usize, t: usize) -> (u32, bool) {
        let (at, on) = Self::place(half, k, t);
        (unsafe { *self.numbers().add(at) }, on)
    }

    /// Starts to load what `prepare` will read if the next position is the one after this move of the man `code`, taking
    /// `taken`; `mirror` as there, before the move. A hint.
    #[inline(always)]
    pub(crate) fn soon(&self, code: usize, from: usize, to: usize, taken: Option<usize>, mirror: [bool; 2]) {
        if !self.soon {
            return;
        }
        for p in 0..1 + (mirror[0] != mirror[1]) as usize {
            let men = self.tables().men.as_ptr().wrapping_add(mirror[p] as usize * MEN);
            let man = |code: usize, s: usize| prefetch::<0, 2>(men.wrapping_add(self.tables().man[code & 15] as usize + s) as *const u8);
            man(code, from);
            man(code, to);
            man(taken.unwrap_or(code), to);
        }
    }

    /// What `diff` needs to know of the two boards for the perspectives `want`, into `work`, its lines of the tables on their
    /// way from memory. `at`: where the boards differ; `mirror`: whose king is on files e-h.
    #[inline(always)]
    pub(super) fn prepare(&self, old: &Seen, new: &Seen, at: u64, want: [bool; 2], mirror: [bool; 2], work: &mut Work) {
        if MEASURE && self.stop == 1 {
            return;
        }
        let tb = self.tables();
        let men = tb.men.as_ptr();
        let all = want[0] as usize | (want[1] as usize) << 1;
        // One look for both sides if their kings are on the same half, else one for each.
        let apart = (mirror[0] != mirror[1] && all == 3) as usize;
        let halves = [mirror[if all == 2 { 1 } else { 0 }] as usize * MEN, mirror[1] as usize * MEN];
        let sides = [if apart == 1 { 1 } else { all }, 2];
        let boards = [old, new];
        let mut n = 0;
        for (came, board) in boards.into_iter().enumerate() {
            let mut done = 0u64;
            let mut x = board.occ & at;
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                // Without the men dealt with before: a pair of two counts once.
                done |= 1 << s;
                let man = tb.man[board.codes[s] as usize & 15] as usize + s;
                for i in 0..1 + apart {
                    let m = halves[i] + man;
                    // SAFETY: a place in the table; two for each of at most 64 men on either board.
                    unsafe {
                        let with = partners(&*men.add(m), &board.boards) & !done;
                        *work.men.get_unchecked_mut(n) = [with, (m | s << 16 | sides[i] << 24 | came << 32) as u64];
                        n += (with != 0) as usize;
                    }
                }
            }
        }
        // SAFETY: the entry behind those with partners is written here; a place in `hits` for each pair of 64 men on either
        // board, for either perspective.
        unsafe {
            work.men.get_unchecked_mut(n)[0] = 0;
            let mut e = work.men.as_ptr();
            let (mut left, mut n) = ((*e)[0], 0);
            while left != 0 {
                let who = (*e)[1];
                let byte = |at: u32| (who >> at) as usize & 255;
                let (s, came) = (byte(16), byte(32) & 1);
                let board = *boards.get_unchecked(came);
                let t = left.trailing_zeros() as usize;
                let class = (between(tb, s.min(t), s.max(t)) & board.occ).count_ones().min(2) & self.classed;
                let code = board.codes[t] as usize;
                let (at, _) = Self::place(&(*men.add(who as usize & 0xFFFF))[code >> 3 & 1], code & 7, t);
                prefetch::<0, 1>(self.numbers().wrapping_add(at) as *const u8);
                *work.hits.get_unchecked_mut(n) = at as u64 | (byte(24) as u64) << 32 | (came as u64) << 40 | (class as u64) << 48;
                n += 1;
                left &= left - 1;
                // On to the next man, without a branch.
                e = e.add((left == 0) as usize);
                left |= (*e)[0] & ((left == 0) as u64).wrapping_neg();
            }
            work.n = n;
        }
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
                pairs |= (near(&tb.lines, s, stay, unsafe { &mut *around[i].as_mut_ptr() }) & self.across) << (16 * i);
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
                let between = between(tb, a, b);
                let class = |board: &Seen| (between & board.occ).count_ones().min(2) as usize;
                let (was, is) = (class(old), class(new));
                let (ka, kb) = (new.codes[a & 63] as usize & 15, new.codes[b & 63] as usize & 15);
                // At the first such square only.
                let on = (was != is) & ((between & toggled).trailing_zeros() as usize == s) & (tb.lined[ka] >> kb & 1 == 1);
                let man = tb.man[ka] as usize + a;
                for i in 0..1 + apart {
                    let half = 2 * (halves[i] + man) + (kb >> 3);
                    let line = (men as *const Half).wrapping_add(half);
                    prefetch::<0, 1>(if on { line as *const u8 } else { &raw const *work as *const u8 });
                    // SAFETY: twelve pairs at each of at most 64 squares, for two perspectives.
                    unsafe { *work.moved.get_unchecked_mut(n) = (half | (kb & 7) << 16 | b << 24 | sides[i] << 32 | was << 40 | is << 48) as u64 };
                    n += on as usize;
                }
            }
        }
        work.m = n;
    }

    /// Writes to the lists of `l` the rows that went and came from `old` to `new`, after `prepare` for these two. After the
    /// relations' (`Side`).
    #[inline(always)]
    pub(super) fn diff(&self, w: *const u8, l: &mut Lists) {
        if MEASURE && matches!(self.stop, 1 | 2) {
            l.more = [0; 2];
            return;
        }
        match (self.width, self.dense) {
            (64, false) => self.find::<1, false>(w, l),
            (64, true) => self.find::<1, true>(w, l),
            (128, false) => self.find::<2, false>(w, l),
            (128, true) => self.find::<2, true>(w, l),
            (256, false) => self.find::<4, false>(w, l),
            (256, true) => self.find::<4, true>(w, l),
            (_, false) => self.find::<8, false>(w, l),
            (_, true) => self.find::<8, true>(w, l),
        }
    }

    /// `LOAD`: lines of a row. `DENSE`: many of the pairs on the board are in the list, so whether one is is hard to predict.
    #[inline(never)]
    fn find<const LOAD: usize, const DENSE: bool>(&self, w: *const u8, l: &mut Lists) {
        let joined = LOAD * 64 == COLS;
        // Both lists grow away from the relations': what goes downwards from the first, what comes upwards from the last.
        let (gone, n) = if joined { (MORE, MORE + l.n) } else { (OWN, OWN) };
        let row = [0, 1].map(|p| &raw mut l.row[p] as *mut u32);
        // SAFETY: the lists have room for all pairs of 64 men on either side (`MORE`).
        let (start_gone, start_came) = unsafe { (row.map(|r| r.add(gone).sub(1)), row.map(|r| r.add(n))) };
        let w = if joined { w } else { self.rows.as_ptr() as *const u8 };
        let mut out = Out { came: start_came, gone: start_gone, w, first: self.first, shift: (64 * LOAD as u32).trailing_zeros() };
        let work = &mut l.work;
        let byte = |x: u64, at: u32| (x >> at) as usize & 255;
        // SAFETY: `prepare` wrote the first `n` hits and `m` pairs, all places in the tables; there is one number more than pairs.
        // There is room in the lists.
        unsafe {
            let number = self.numbers();
            for i in 0..work.n {
                let h = *work.hits.get_unchecked(i);
                out.put::<LOAD>(byte(h, 32), byte(h, 40) & 1, *number.add(h as u32 as usize), byte(h, 48) as u32);
            }
            for i in 0..work.m {
                let m = *work.moved.get_unchecked(i);
                let (at, has) = Self::place(&*(self.tables().men.as_ptr() as *const Half).add(m as usize & 0xFFFF), byte(m, 16), byte(m, 24));
                if !DENSE && !has {
                    continue;
                }
                let (to, x) = (byte(m, 32) & (has as usize).wrapping_neg(), *number.add(at));
                out.put::<0>(to, 0, x, byte(m, 40) as u32);
                out.put::<LOAD>(to, 1, x, byte(m, 48) as u32);
            }
        }
        if crate::pairbench::COUNTING {
            // SAFETY: one thread.
            unsafe {
                crate::pairbench::COUNT[0] += 1;
                crate::pairbench::COUNT[2] += l.work.n as u64;
                crate::pairbench::COUNT[3] += l.work.m as u64;
            }
        }
        for p in 0..2 {
            // SAFETY: both stem from the same array.
            l.more[p] = unsafe { start_gone[p].offset_from(out.gone[p]) as u64 | (out.came[p].offset_from(start_came[p]) as u64) << 32 };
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

    /// The rows of `b` by the definition, for perspective `p`, found in the tables with each of the two men as the first;
    /// `both`: with those of twins that the list lacks.
    #[cfg(test)]
    pub(super) fn by_walking(&self, b: &crate::Board, p: usize) -> Vec<usize> {
        let king = b.bb.pieces[p][5].trailing_zeros() as usize;
        let half = (king % 8 >= 4) as usize;
        let mut out = Vec::new();
        for id in ids(b, p) {
            let id = if self.classed == 0 { id / 3 * 3 } else { id };
            let (a, c) = unpair(id / 3);
            // As white sees them.
            let white = |m: usize| (if p == 1 { (m ^ 56) + 384 } else { m }) % MEN ^ 7 * half;
            let rows = [(a, c), (c, a)].map(|(a, c)| {
                let (a, c) = (white(a), white(c));
                let (x, on) = self.of(&self.tables().men[half * MEN + a][c / 384], c / 64 % 6, c % 64);
                let classes = x >> CLASSES;
                (on && classes >> (id % 3) & 1 == 1).then(|| ((x & !(!0 << CLASSES)) + 2 * (classes & !(!0 << (id % 3))).count_ones()) ^ p as u32)
            });
            assert_eq!(rows[0], rows[1]);
            out.extend(rows[0].map(|r| r as usize));
        }
        out
    }

    #[cfg(test)]
    pub(super) fn add_by_walking(&self, w: *const u8, b: &crate::Board, p: usize, out: &mut Extra) {
        for at in self.by_walking(b, p) {
            let one = [self.first + (at * self.width) as u32];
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
    plain: bool,
    soon: bool,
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
            Listed { ids: if more.contains(&"plain") { plain(ids) } else { ids }, width, plain: more.contains(&"plain"), soon: more.contains(&"soon"), alone: more.contains(&"alone"), stop: (1..6).find(|i| more.contains(&&*format!("stop{i}"))).unwrap_or(0), most: if more.contains(&"random") { 9 } else { 0 } }
        })
        .collect()
}

/// The pairs of a list, whatever their classes.
fn plain(ids: Vec<u32>) -> Vec<u32> {
    let mut v: Vec<u32> = ids.into_iter().map(|x| x / 3 * 3).collect();
    v.dedup();
    v
}

/// Compiles the lists; rows of `COLS` go into the relations' table `w` from row `first` on.
pub(super) fn compile(lists: Vec<Listed>, w: &mut [Line], mut first: usize) -> Result<Vec<Chosen>, String> {
    let mut out = Vec::new();
    for l in lists {
        let joined = l.width == COLS;
        let mut c = Chosen::new(&l.ids, l.width, if joined { (first * COLS) as u32 } else { 0 }, l.plain)?;
        (c.alone, c.stop, c.soon) = (l.alone, l.stop, l.soon);
        c.fill(w, |r, i| example(r, i, l.most));
        if joined {
            first += c.n;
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
        for (n, width) in [(1_000, 64), (20_000, 128), (200_000, 256), (200_000, COLS), (20_000, COLS), (IDS, 64), (1, 64), (20_001, 64), (20_002, 128), (200_001, 256)] {
            let (ids, most) = (if n == IDS { (0..IDS as u32).collect() } else if n == 20_002 { plain(some(n, 7)) } else if n % 1000 == 1 && n > 1 { some(n, n as u64).into_iter().filter(|x| x % 3 == 0).collect() } else { some(n, n as u64) }, if n == IDS { 3 } else { 100 });
            LISTED.set(Some(Listed { ids, width, alone: false, stop: 0, plain: n == 20_002, soon: false, most }));
            super::super::tests::updates(super::super::ROWS + super::super::hot::TAIL);
            assert!(LISTED.take().is_none());
        }
    }

    /// For comparing with the trainer (research/pair-engine/rows.rs): positions of random games and their rows.
    #[test]
    #[ignore = "a tool: PAIR_IDS names the list"]
    fn agreement() {
        let ids: Vec<u32> = std::fs::read(std::env::var("PAIR_IDS").unwrap()).unwrap().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let c = Chosen::new(&ids, 64, 0, false).unwrap();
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
                let mut v: Vec<usize> = c.by_walking(&b, p).iter().filter_map(|&x| c.from[x].map(|x| x as usize)).collect();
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
