//! The price of whole lines as inputs (docs/lines-2027-01-01.md): an evaluation finds the patterns on the ranks, files and
//! diagonals that changed and adds their rows, all zero, to the first 64 lanes of the relations' sums. Only in builds with
//! `LINES=1` (`LINES=2`: the numbers of the rows are found and nothing is added; 3: nothing is done, only the room is there); with `LINES_RANDOM` rows of small numbers, for the tests.
//!
//! A line with a slider moving along it has a row, one line of the cache, chosen by the men on it: empty, own or other man, own
//! or other slider along the line, own or other king; only sliders and the first two men on each side of each of them
//! count (`canon`). Files and diagonals are read from the perspective's first rank, ranks from a to h, mirrored with its king. Row 0 is
//! no slider, row 1 a pattern outside the vocabulary (`research/lines/seen.voc`, the order of the trainer's rows).

use super::{Extra, Line, Seen, WORDS};
use crate::bitboard::BoardBB;
use crate::hugemem::HugeBuf;

/// `LINES=4`: as 1, for rows of values to +-63, whose differences fit a byte.
const SMALL: bool = FORM == 4;
const FORM: u8 = match option_env!("LINES") {
    Some(s) => s.as_bytes()[0] - b'0',
    None => 0,
};
pub(crate) const ON: bool = FORM != 0 && super::ON;
pub(crate) const N: usize = 38;

/// The rows of each line, white's in the low half and black's in the high one, 0 for a line without a slider; and which have one.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Kept {
    row: [u32; N * ON as usize],
    on: [u64; ON as usize],
}
impl Kept {
    pub(crate) const NONE: Kept = Kept { row: [0; N * ON as usize], on: [0; ON as usize] };
}
/// Of rows that are kept so, that of perspective `p`.
#[inline(always)]
fn half(rows: u32, p: usize) -> u16 {
    (rows >> (16 * p)) as u16
}

/// The 8 files, the 8 ranks, the 11 rising and the 11 falling diagonals of three squares or more.
#[derive(Clone, Copy)]
struct Shape {
    mask: u64,
    /// `(x & mask) * mult >> shift`: its squares as bits, files and ranks from a1 on, diagonals by file.
    mult: u64,
    shift: u32,
    /// Where the powers of 7 for lines of its length start (`POW`).
    pow: u32,
    /// First number of its patterns.
    base: u32,
    /// By white's king, on files a-d or e-h: bits to shift `POW`'s sums by (32: read backwards) for white's view.
    turn: [u8; 2],
    /// What to add to the number if the kings are on different halves: for ranks, whose numbers then mean another row for black.
    apart: u32,
    len: u8,
    diagonal: bool,
}
const fn bases() -> [[u32; 3]; 9] {
    let (mut t, mut n, mut len) = ([[0; 3]; 9], 0, 3);
    while len <= 8 {
        let mut k = 0;
        while k < 3 {
            if k == 2 || len == 8 {
                t[len as usize][k] = n;
                n += 7u32.pow(len);
            }
            k += 1;
        }
        len += 1;
    }
    t
}
const BASES: [[u32; 3]; 9] = bases();
/// Numbers from here on: ranks between kings on different halves.
const ALL: u32 = BASES[8][2] + 7u32.pow(8);
static SHAPES: [Shape; N] = {
    let mut t = [Shape { mask: 0, mult: 0, shift: 0, pow: 0, base: 0, turn: [0; 2], apart: 0, len: 0, diagonal: false }; N];
    let (mut i, mut f) = (0, 0);
    const A: u64 = 0x0101_0101_0101_0101;
    while f < 8 {
        let (mut mult, mut r) = (0u64, 0);
        while r < 8 {
            mult |= 1 << (56 - 7 * r - f);
            r += 1;
        }
        t[i] = Shape { mask: A << f, mult, shift: 56, pow: 248, base: BASES[8][0], turn: [0, 0], apart: 0, len: 8, diagonal: false };
        t[i + 8] = Shape { mask: 0xFF << (8 * f), mult: 1 << (56 - 8 * f), shift: 56, pow: 248, base: BASES[8][1], turn: [0, 32], apart: ALL - BASES[8][1], len: 8, diagonal: false };
        i += 1;
        f += 1;
    }
    i = 16;
    let mut falling = 0;
    while falling < 2 {
        let mut d = 2;
        while d < 13 {
            let (mut mask, mut len, mut first, mut r) = (0u64, 0, 8, 0);
            while r < 8 {
                let f = if falling == 1 { d - r } else { r + d - 7 };
                if f >= 0 && f < 8 {
                    mask |= 1 << (r * 8 + f);
                    len += 1;
                    if f < first {
                        first = f;
                    }
                }
                r += 1;
            }
            // By file a falling diagonal runs from its high end down.
            let up = if falling == 1 { 32 } else { 0 };
            t[i] = Shape { mask, mult: A, shift: 56 + first as u32, pow: (1 << len) - 8, base: BASES[len][2], turn: [up, up], apart: 0, len: len as u8, diagonal: true };
            i += 1;
            d += 1;
        }
        falling += 1;
    }
    t
};
/// For lines of 3, 4, .. 8 squares in turn (from `2^len - 8` on), by the bits on it: the sum of 7 to the power of each one's
/// place, and above it the same counted from the other end.
static POW: [u64; 504] = {
    let (mut t, mut len) = ([0u64; 504], 3);
    while len <= 8 {
        let mut x = 0;
        while x < 1 << len {
            let mut j = 0;
            while j < len {
                if x >> j & 1 == 1 {
                    t[(1 << len) - 8 + x] += 7u64.pow(j) | 7u64.pow(len - 1 - j) << 32;
                }
                j += 1;
            }
            x += 1;
        }
        len += 1;
    }
    t
};
/// The lines through each square.
static THROUGH: [u64; 65] = {
    let (mut t, mut s) = ([0; 65], 0);
    while s < 64 {
        let mut i = 0;
        while i < N {
            t[s] |= (SHAPES[i].mask >> s & 1) << i;
            i += 1;
        }
        s += 1;
    }
    t
};

#[cfg(test)]
/// A number's pattern with the men left out that no slider on it sees or sees through one man.
fn canon(key: u32) -> u32 {
    let mut found = None;
    for len in 3..9usize {
        for k in 0..3 {
            if (k == 2 || len == 8) && key >= BASES[len][k] && key < BASES[len][k] + 7u32.pow(len as u32) {
                found = Some((len, BASES[len][k]));
            }
        }
    }
    let (len, base) = found.unwrap();
    let mut d = [0u32; 8];
    let mut x = key - base;
    for d in &mut d[..len] {
        *d = x % 7;
        x /= 7;
    }
    let mut keep = [false; 8];
    for j in (0..len).filter(|&j| d[j] == 3 || d[j] == 4) {
        keep[j] = true;
        (j + 1..len).filter(|&i| d[i] > 0).take(2).for_each(|i| keep[i] = true);
        (0..j).rev().filter(|&i| d[i] > 0).take(2).for_each(|i| keep[i] = true);
    }
    base + (0..len).rev().fold(0, |x, j| x * 7 + if keep[j] { d[j] } else { 0 })
}

/// Lanes the rows feed, and bytes of a row: 64, or `LINES_W` (128, 192, .. 512).
const W: usize = match option_env!("LINES_W") {
    Some(s) => {
        let (b, mut i, mut n) = (s.as_bytes(), 0, 0);
        while i < b.len() {
            n = n * 10 + (b[i] - b'0') as usize;
            i += 1;
        }
        n
    }
    None => 64,
};
const _: () = assert!(W % 64 == 0 && W > 0 && W <= 512);

/// 3 to the power of each bit's place, added up.
static POW3: [u16; 256] = {
    let (mut t, mut x) = ([0; 256], 0);
    while x < 256 {
        let mut j = 0;
        while j < 8 {
            if x >> j & 1 == 1 {
                t[x] += 3u16.pow(j);
            }
            j += 1;
        }
        x += 1;
    }
    t
};
/// By the men on a line and, among them, the sliders (`POW3` of both added up): the men that count.
static KEEP: [u8; 6561] = {
    let (mut t, mut men) = ([0; 6561], 0);
    while men < 256 {
        let mut sl = 0;
        while sl < 256 {
            if sl & !men == 0 {
                let (mut keep, mut j) = (sl, 0);
                while j < 8 {
                    if sl >> j & 1 == 1 {
                        let (mut n, mut i) = (0, j + 1);
                        while i < 8 && n < 2 {
                            keep |= men & 1 << i;
                            n += men >> i & 1;
                            i += 1;
                        }
                        (n, i) = (0, j);
                        while i > 0 && n < 2 {
                            i -= 1;
                            keep |= men & 1 << i;
                            n += men >> i & 1;
                        }
                    }
                    j += 1;
                }
                t[POW3[men] as usize + POW3[sl] as usize] = keep as u8;
            }
            sl += 1;
        }
        men += 1;
    }
    t
};

/// Both rows of a line from its number in white's view: a number and its rows + 1 for each of the commonest, one place each, 128 KB, then open addressing.
const FRONT: u32 = 14;
const BACK: u32 = 17;

#[derive(Clone)]
pub(crate) struct Table {
    w: HugeBuf<Line>,
    t: HugeBuf<Lists>,
}
/// All that `find` reads, side by side in a huge page: each of these tables is small, but on a virtual server the way to a page that was
/// not used lately costs as much as a few dozen instructions.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Lists {
    shapes: [Shape; N],
    through: [u64; 65],
    pow3: [u16; 256],
    pow: [u64; 504],
    masks: Masks,
    /// What `find` puts above a line's bits: 0 for files, 4 for ranks, 8 and its length less 3 for diagonals; and for ranks the
    /// bits of the kings' halves that count.
    class: [u8; N],
    rank: [u8; N],
    keep: [u8; 6561],
    /// The number in the high half, both rows in the low one; 0: none.
    front: [u64; 1 << FRONT],
    back: [u64; 1 << BACK],
}
/// Bits of `find`'s description of a line: four times eight squares and its class.
const WHAT: u32 = 36;
/// An odd number: multiplied with it, descriptions are shuffled without loss, so place and rest say exactly which one it is.
const SPREAD: u64 = 0xB_58A7_1C4D;
/// Places for descriptions met lately, each with both rows: 32 KB.
const MEMO: u32 = 12;

/// The bits of `x` that are in `mask`, moved together.
#[inline(always)]
fn bits_of(x: u64, mask: u64) -> u64 {
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    // SAFETY: BMI2 is enabled for the whole build.
    return unsafe { std::arch::x86_64::_pext_u64(x, mask) };
    #[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
    {
        let (mut out, mut m, mut i) = (0, mask, 0);
        while m != 0 {
            out |= (x >> m.trailing_zeros() & 1) << i;
            m &= m - 1;
            i += 1;
        }
        out
    }
}

#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct Masks([u64; 40]);
#[inline(always)]
fn scatter(key: u32) -> u32 {
    key.wrapping_mul(0x9E37_79B1)
}

/// The digits of a pattern, from its first square on; and its length and kind (ranks also as they are numbered from `ALL` on, as 3).
fn digits(key: u32) -> (Vec<u32>, usize) {
    if key >= ALL {
        return (digits(key - ALL + BASES[8][1]).0, 3);
    }
    for len in 3..9usize {
        for k in (0..3).filter(|&k| k == 2 || len == 8) {
            if (BASES[len][k]..BASES[len][k] + 7u32.pow(len as u32)).contains(&key) {
                let x = key - BASES[len][k];
                return ((0..len as u32).map(|j| x / 7u32.pow(j) % 7).collect(), k);
            }
        }
    }
    unreachable!()
}
fn number(d: &[u32], kind: usize) -> u32 {
    d.iter().rev().fold(0, |x, d| x * 7 + d) + if kind == 3 { ALL } else { BASES[d.len()][kind] }
}
/// White's number of a line to black's, and back: colours exchanged, and read from the other end unless it is a rank and both kings are on one half.
fn other_side(key: u32) -> u32 {
    let (mut d, kind) = digits(key);
    d.iter_mut().filter(|d| **d > 0).for_each(|d| *d = (*d - 1 ^ 1) + 1);
    if kind != 1 {
        d.reverse();
    }
    number(&d, kind)
}

/// What an evaluation changes: both sides' rows out and in, and how many.
pub(super) struct List {
    /// What was worked out lately: the rest of a description, its rows.
    seen: HugeBuf<u64>,
    of: [[u32; 2]; N + 4],
    n: usize,
}

impl Table {
    pub(crate) fn new() -> Self {
        // The commonest first; row i + 2 is that of pattern i.
        let keys: Vec<u32> = include_bytes!("../../research/lines/seen.voc").chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let row: std::collections::HashMap<u32, u32> = keys.iter().enumerate().map(|(i, &k)| (k, i as u32 + 2)).collect();
        // SAFETY (both): all-zero is valid.
        let (w, mut all) = unsafe { (crate::nnue::head::hot_table::<Line>((keys.len() + 2) * W / 64), crate::nnue::head::hot_table::<Lists>(1)) };
        let t = &mut all[0];
        (t.shapes, t.through, t.pow3, t.pow, t.keep) = (SHAPES, THROUGH, POW3, POW, KEEP);
        t.class = std::array::from_fn(|i| if i < 8 { 0 } else if i < 16 { 4 } else { 5 + SHAPES[i].len });
        t.rank = std::array::from_fn(|i| if (8..16).contains(&i) { 3 } else { 0 });
        t.masks = Masks(std::array::from_fn(|i| if i < N { SHAPES[i].mask } else { 0 }));
        let mut done = std::collections::HashSet::new();
        for &k in &keys {
            // What white sees so, what black does, and the same for ranks between kings on different halves.
            let rank = (BASES[8][1]..BASES[8][1] + 7u32.pow(8)).contains(&k);
            for k in [Some(k), rank.then(|| k - BASES[8][1] + ALL)].into_iter().flatten() {
                for k in [k, other_side(k)] {
                    if done.insert(k) {
                        let of = |k: u32| row.get(&if k >= ALL { k - ALL + BASES[8][1] } else { k }).copied().unwrap_or(1);
                        let e = (k as u64) << 32 | (of(other_side(k)) << 16 | of(k)) as u64;
                        let h = scatter(k);
                        let front = &mut t.front[(h >> (32 - FRONT)) as usize];
                        if *front == 0 && h >> (32 - FRONT) != 0 {
                            *front = e;
                            continue;
                        }
                        let mut at = (h >> (32 - BACK)) as usize;
                        while t.back[at] != 0 {
                            at = (at + 1) & ((1 << BACK) - 1);
                        }
                        t.back[at] = e;
                    }
                }
            }
        }
        assert!(done.len() < 3 << (BACK - 2));
        let rows = (keys.len() + 2) * W / 64;
        let mut w = w;
        super::hot::zero(&mut w[..rows]);
        if option_env!("LINES_RANDOM").is_some() {
            let mut x = 1;
            for (i, l) in w[..rows].iter_mut().enumerate() {
                l.0 = std::array::from_fn(|p| if i < W / 64 { 0 } else { (crate::tt::splitmix64(&mut x) % 19) as u8 ^ 0xF8 } ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 });
            }
        }
        Table { w, t: all }
    }
    #[inline(always)]
    fn lists(&self) -> &Lists {
        // SAFETY: made with at least one.
        unsafe { self.t.get_unchecked(0) }
    }

    /// Both rows of a line, from the bits that `find` takes from it.
    #[inline(never)]
    fn worked_out(&self, what: u64) -> u32 {
        if what == 0 {
            return 0;
        }
        let t = self.lists();
        let class = (what >> 32) as usize;
        // Files, ranks by the kings' halves, diagonals by length: a line of that kind.
        let (i, turn) = if class == 0 { (0, 0) } else if class >= 8 { (t.class.iter().position(|&c| c as usize == class).unwrap(), 0) } else { (8, class & 3) };
        let (s, mirror) = (&t.shapes[i], [turn & 1, turn >> 1]);
        let [men, white, sl, king] = [0, 8, 16, 24].map(|n| (what >> n & 255) as usize);
        let keep = t.keep[(t.pow3[men] + t.pow3[sl]) as usize] as usize;
        let pow = |x: usize| t.pow[s.pow as usize + x];
        // White's men 1, others 2, sliders 2 more, kings 4 more.
        let sum = pow(men & keep) + pow(men & !white & keep) + 2 * pow(sl) + 4 * pow(king & keep);
        let number = (sum >> if i == 8 && mirror[0] == 1 { 32 } else { 0 }) as u32 + s.base + if i == 8 && mirror[0] != mirror[1] { s.apart } else { 0 };
        self.rows(number)
    }

    /// Both rows of a line from white's number.
    #[inline(always)]
    fn rows(&self, key: u32) -> u32 {
        let h = scatter(key);
        let e = self.lists().front[(h >> (32 - FRONT)) as usize];
        if (e >> 32) as u32 == key { e as u32 } else { self.behind(key, h) }
    }
    #[inline(always)]
    fn behind(&self, key: u32, h: u32) -> u32 {
        let mut at = (h >> (32 - BACK)) as usize;
        loop {
            // SAFETY: below the table's `1 << BACK` places.
            let e = unsafe { *self.lists().back.get_unchecked(at) };
            if (e >> 32) as u32 == key {
                return e as u32;
            }
            if e == 0 {
                return 1 << 16 | 1;
            }
            at = (at + 1) & ((1 << BACK) - 1);
        }
    }

    /// Fills `new.lines` from `old`'s and the squares `at` on which the two boards differ, and `list` with the rows that go and come.
    #[inline(never)]
    pub(super) fn find(&self, b: &BoardBB, old: &Seen, at: u64, new: &mut Seen, list: &mut List) {
        if FORM == 3 {
            return;
        }
        let t = self.lists();
        // Four squares without a branch: 64, for none, has no lines.
        let mut touched = 0u64;
        let mut x = at;
        for _ in 0..4 {
            touched |= t.through[x.trailing_zeros() as usize];
            x &= x.wrapping_sub(1);
        }
        while x != 0 {
            touched |= t.through[x.trailing_zeros() as usize];
            x &= x - 1;
        }
        if old.mirror != new.mirror {
            touched = (1 << N) - 1;
        }
        let p = &b.pieces;
        let queens = p[0][4] | p[1][4];
        let sliders = [p[0][3] | p[1][3] | queens, p[0][2] | p[1][2] | queens];
        let kings = p[0][5] | p[1][5];
        let men = b.occ[0] | b.occ[1];
        let is = with_slider(&t.masks, sliders);
        new.lines = old.lines;
        new.lines.on.iter_mut().for_each(|x| *x = is);
        let turn = new.mirror[0] as u64 | (new.mirror[1] as u64) << 1;
        let mut n = 0;
        let mut x = touched & (is | old.lines.on.iter().fold(0, |a, x| a | x));
        while x != 0 {
            let i = x.trailing_zeros() as usize;
            x &= x - 1;
            // Its squares from the lowest on, as bits: all men, white's, sliders along it, kings; above them what kind of line it is.
            let mask = t.masks.0[i];
            let on = |x: u64| bits_of(x, mask);
            let what = on(men) | on(b.occ[0]) << 8 | on(sliders[(i >= 16) as usize]) << 16 | on(kings) << 24 | (t.class[i] as u64 | turn & t.rank[i] as u64) << 32;
            // A line without a slider: number 0, which has no rows and finds place 0 as it was made.
            let what = what & (is >> i & 1).wrapping_neg();
            let h = what.wrapping_mul(SPREAD) & ((1 << WHAT) - 1);
            let seen = &mut list.seen[(h >> (WHAT - MEMO)) as usize];
            if *seen >> 32 != h & ((1 << (WHAT - MEMO)) - 1) {
                *seen = (h & ((1 << (WHAT - MEMO)) - 1)) << 32 | self.worked_out(what) as u64;
            }
            let rows = *seen as u32;
            let kept = &mut new.lines.row[i];
            list.of[n] = [*kept, rows];
            *kept = rows;
            for p in 0..2 {
                super::prefetch::<0, { W / 64 }>((self.w.as_ptr() as *const u8).wrapping_add(half(rows, p) as usize * W));
            }
            n += 1;
        }
        list.n = n;
    }

    /// Takes the sums of perspective `p` from the position that `find` started from to the new one.
    ///
    /// # Safety
    /// `sum` is valid and nobody else's.
    #[inline(always)]
    pub(super) unsafe fn step(&self, list: &mut List, p: usize, sum: *mut Extra) {
        // In fours, so that the loop's end is more often foreseen: filled up with the row of nothing for itself.
        if FORM == 3 {
            return;
        }
        let n = list.n;
        list.of[n..n + 4].fill([0; 2]);
        let of = &list.of[..n.next_multiple_of(4)];
        if FORM == 2 {
            std::hint::black_box(&of);
            return;
        }
        // SAFETY: rows are below the table's length, the sums have `W` lanes.
        unsafe { add(self.w.as_ptr() as *const u8, of, p, sum as *mut i16) }
    }

    /// `step` for both sides, in one walk over the rows.
    ///
    /// # Safety
    /// As `step`.
    #[inline(always)]
    pub(super) unsafe fn both(&self, list: &mut List, sum: *mut [Extra; 2]) {
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        if FORM == 1 || SMALL {
            let n = list.n;
            list.of[n..n + 4].fill([0; 2]);
            let of = &list.of[..n.next_multiple_of(4)];
            // SAFETY: rows are below the table's length, the sums have `W` lanes; AVX2 is enabled for the whole build.
            (0..W).step_by(64).for_each(|lane| unsafe {
                use std::arch::x86_64::*;
                let w = (self.w.as_ptr() as *const u8).add(lane);
                let zero = _mm256_setzero_si256();
                let (mut all, mut hi, low) = ([zero; 4], [zero; 4], _mm256_set1_epi16(128));
                for four in of.chunks_exact(4) {
                    for &[out, into] in four {
                        for q in 0..4 {
                            let l = |r: u32| _mm256_load_si256(w.add(W * half(r, q / 2) as usize + 32 * (q % 2)) as *const __m256i);
                            let (o, i) = (l(out), l(into));
                            if SMALL {
                                // In bytes: the low one of each word 128 too large, which makes it a plain number.
                                let d = _mm256_xor_si256(_mm256_sub_epi8(i, o), low);
                                all[q] = _mm256_add_epi16(all[q], d);
                                hi[q] = _mm256_add_epi16(hi[q], _mm256_srai_epi16::<8>(d));
                                continue;
                            }
                            all[q] = _mm256_add_epi16(all[q], _mm256_sub_epi16(i, o));
                            hi[q] = _mm256_add_epi16(hi[q], _mm256_sub_epi16(_mm256_srai_epi16::<8>(i), _mm256_srai_epi16::<8>(o)));
                        }
                    }
                }
                if SMALL {
                    let more = _mm256_set1_epi16((128 * of.len()) as i16);
                    all.iter_mut().for_each(|a| *a = _mm256_sub_epi16(*a, more));
                }
                for q in 0..4 {
                    for (k, v) in [_mm256_sub_epi16(all[q], _mm256_slli_epi16::<8>(hi[q])), hi[q]].into_iter().enumerate() {
                        let at = (&raw mut (*sum)[q / 2] as *mut i16).add(lane + 16 * (q % 2) + 32 * k) as *mut __m256i;
                        _mm256_store_si256(at, _mm256_add_epi16(v, _mm256_load_si256(at)));
                    }
                }
            });
            return;
        }
        for p in 0..2 {
            // SAFETY: per the caller.
            unsafe { self.step(list, p, &raw mut (*sum)[p]) };
        }
    }

    /// The same from any other position.
    ///
    /// # Safety
    /// As `step`.
    #[cold]
    #[inline(never)]
    pub(super) unsafe fn from(&self, old: &Seen, new: &Seen, p: usize, sum: *mut Extra) {
        let list: Vec<[u32; 2]> = (0..N).map(|i| [old.lines.row[i], new.lines.row[i]]).filter(|x| half(x[0] ^ x[1], p) != 0).collect();
        // SAFETY: as in `step`.
        unsafe { add(self.w.as_ptr() as *const u8, &list, p, sum as *mut i16) }
    }
}
impl List {
    pub(super) fn new() -> List {
        // SAFETY: all-zero is valid.
        let mut seen = unsafe { if ON { crate::nnue::head::hot_table::<u64>(1 << MEMO) } else { HugeBuf::zeroed(0) } };
        // Place 0 holds description 0, which has no rows; the others nothing, as no rest has so many bits.
        seen.iter_mut().skip(1).for_each(|x| *x = !0);
        List { seen, of: [[0; 2]; N + 4], n: 0 }
    }
}

/// Which lines have a slider along them.
#[inline(always)]
fn with_slider(masks: &Masks, sliders: [u64; 2]) -> u64 {
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; ten vectors are the 40 masks.
    unsafe {
        use std::arch::x86_64::*;
        let s = [_mm256_set1_epi64x(sliders[0] as i64), _mm256_set1_epi64x(sliders[1] as i64)];
        let zero = _mm256_setzero_si256();
        // Dwords of all ones for the lines without, in pairs of vectors.
        let two = |i: usize| {
            let one = |i: usize| _mm256_castsi256_ps(_mm256_cmpeq_epi64(_mm256_and_si256(_mm256_load_si256(masks.0.as_ptr().add(4 * i) as *const __m256i), s[(i >= 4) as usize]), zero));
            // 0 1 4 5 | 2 3 6 7.
            _mm256_castps_si256(_mm256_shuffle_ps::<0b10_00_10_00>(one(i), one(i + 1)))
        };
        let eight = |v: __m256i| _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_permute4x64_epi64::<0b11_01_10_00>(v))) as u32 as u64;
        let none = eight(two(0)) | eight(two(2)) << 8 | eight(two(4)) << 16 | eight(two(6)) << 24 | eight(two(8)) << 32;
        !none & ((1 << N) - 1)
    }
    #[cfg(not(target_feature = "avx2"))]
    (0..N).fold(0, |m, i| m | ((masks.0[i] & sliders[(i >= 16) as usize] != 0) as u64) << i)
}

/// `sum += in - out` for each pair of rows, `W` lanes. Both rows of a pair are kept alike (`WORDS`), so what is added to their bytes drops out.
#[inline(always)]
unsafe fn add(w: *const u8, list: &[[u32; 2]], p: usize, sum: *mut i16) {
    for o in (0..W).step_by(64) {
        // SAFETY: per the caller.
        unsafe { add_64(w.add(o), list, p, sum.add(o)) };
    }
}
#[inline(always)]
unsafe fn add_64(w: *const u8, list: &[[u32; 2]], p: usize, sum: *mut i16) {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    // SAFETY: per the caller.
    unsafe {
        use std::arch::x86_64::*;
        let zero = _mm256_setzero_si256();
        let (mut all, mut hi) = ([zero; 2], [zero; 2]);
        for &[out, into] in list {
            for q in 0..2 {
                let l = |r: u32| _mm256_load_si256(w.add(W * half(r, p) as usize + 32 * q) as *const __m256i);
                let (o, i) = (l(out), l(into));
                all[q] = _mm256_add_epi16(all[q], _mm256_sub_epi16(i, o));
                hi[q] = _mm256_add_epi16(hi[q], _mm256_sub_epi16(_mm256_srai_epi16::<8>(i), _mm256_srai_epi16::<8>(o)));
            }
        }
        for q in 0..2 {
            for (k, v) in [_mm256_sub_epi16(all[q], _mm256_slli_epi16::<8>(hi[q])), hi[q]].into_iter().enumerate() {
                let at = sum.add(16 * q + 32 * k) as *mut __m256i;
                _mm256_store_si256(at, _mm256_add_epi16(v, _mm256_load_si256(at)));
            }
        }
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: per the caller.
    unsafe {
        use std::arch::aarch64::*;
        let mut v: [int16x8_t; 8] = std::array::from_fn(|q| vld1q_s16(sum.add(8 * q)));
        for &[out, into] in list {
            for q in 0..4 {
                let l = |r: u32| vld1q_s8(w.add(W * half(r, p) as usize + 16 * q) as *const i8);
                let (o, i) = (l(out), l(into));
                v[2 * q] = vaddq_s16(v[2 * q], vsubl_s8(vget_low_s8(i), vget_low_s8(o)));
                v[2 * q + 1] = vaddq_s16(v[2 * q + 1], vsubl_high_s8(i, o));
            }
        }
        for (q, v) in v.into_iter().enumerate() {
            vst1q_s16(sum.add(8 * q), v);
        }
    }
    #[cfg(not(any(target_arch = "aarch64", all(target_arch = "x86_64", target_feature = "avx2"))))]
    // SAFETY: per the caller.
    unsafe {
        for &[out, into] in list {
            for c in 0..64 {
                let l = |r: u32| *w.add(W * half(r, p) as usize + c) as i8 as i16;
                *sum.add(c) += l(into) - l(out);
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::Board;

    /// The rows of a board's lines for perspective `p`, by walking over its squares as `p` sees them.
    pub(crate) fn by_walking(t: &Table, b: &Board, p: usize) -> Vec<u16> {
        let king = b.bb.pieces[p][5].trailing_zeros() as usize;
        let flip = if p == 1 { 56 } else { 0 } ^ if king & 7 >= 4 { 7 } else { 0 };
        let mut out = Vec::new();
        for (kind, dirs) in [(0, &[(0i32, 1i32)][..]), (1, &[(1, 0)]), (2, &[(1, 1), (-1, 1)])] {
            for &(df, dr) in dirs {
                for start in 0..64i32 {
                    let (f, r) = (start % 8, start / 8);
                    let on = |f: i32, r: i32| (0..8).contains(&f) && (0..8).contains(&r);
                    if on(f - df, r - dr) {
                        continue;
                    }
                    let mut d = Vec::new();
                    let (mut g, mut q) = (f, r);
                    while on(g, q) {
                        d.push(b.squares[(q * 8 + g) as usize ^ flip].map_or(0, |x| {
                            let (other, k) = ((x.color as usize != p) as u32, x.kind as usize);
                            other + if k == 4 || k == if kind == 2 { 2 } else { 3 } { 3 } else if k == 5 { 5 } else { 1 }
                        }));
                        (g, q) = (g + df, q + dr);
                    }
                    if d.len() >= 3 && d.iter().any(|&x| x == 3 || x == 4) {
                        let key = BASES[d.len()][kind] + d.iter().rev().fold(0, |x, d| x * 7 + d);
                        out.push(half(t.rows(canon(key)), 0));
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// What `step` adds to sums of zero for these rows.
    pub(crate) fn sum_of(t: &Table, rows: &[u16]) -> Vec<i16> {
        let mut v = vec![0i16; W];
        for &r in rows {
            for c in 0..W {
                let p = super::super::place(c);
                v[c] += (t.w[r as usize * W / 64 + p / 64].0[p % 64] ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 }) as i8 as i16;
            }
        }
        v
    }

    #[test]
    fn numbers_and_tables() {
        if !ON {
            return;
        }
        let t = Table::new();
        let words = |b: &[u8]| b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>();
        let seen = words(include_bytes!("../../research/lines/seen.voc"));
        let rows: std::collections::HashSet<u16> = seen.iter().map(|&k| half(t.rows(k), 0)).collect();
        assert!(rows.len() == seen.len() && !rows.contains(&0) && !rows.contains(&1));
        let known: std::collections::HashSet<u32> = seen.into_iter().collect();
        let plain = |k: u32| if k >= ALL { k - ALL + BASES[8][1] } else { k };
        for k in 0..ALL + 7u32.pow(8) {
            let rows = t.rows(k);
            assert!(k == 0 || (half(rows, 0) > 1) == known.contains(&plain(k)));
            if k == 0 {
                assert_eq!(rows, 0);
            } else if rows != 1 << 16 | 1 {
                assert_eq!(t.rows(other_side(k)), rows.rotate_left(16));
                assert_eq!(half(rows, 0), half(t.rows(plain(k)), 0));
            }
        }
        eprintln!("{} in front, {} behind", t.lists().front.iter().filter(|e| **e != 0).count(), t.lists().back.iter().filter(|e| **e != 0).count());
        let most = ALL;
        let mut x = 5;
        for _ in 0..100_000 {
            let k = (crate::tt::splitmix64(&mut x) % most as u64) as u32;
            assert_eq!(canon(canon(k)), canon(k));
        }
    }
}
