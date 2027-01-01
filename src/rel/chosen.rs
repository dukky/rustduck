//! Pairs of men that a machine has chosen (docs/pair-engine-2027-01-01.md): any list of them, compiled when a net is loaded.
//!
//! A man is one of 768: colour (0 = the perspective's own) * 384 + kind * 64 + square, as the perspective sees them. An input
//! is two men `a < b` on the board, whatever stands between them. Its id is the trainer's (`tools/nnue-trainer/src/found.rs`
//! with `--ap-flat`): `3 * pair_id(a, b)`.
//!
//! An update compares two boards. What a man that left or came brings is read from a block of his own (`Man`). Pairs of men
//! that stayed are as they were.
//!
//! The twin of a pair has the colours swapped and the board turned upside down: what the other side sees of the same two
//! men, if both kings are on the same half. So one look finds a pair for both sides: the tables are by the men as white sees
//! them, one for each half a king can be on. A list should hold twins together; a side without one has a row of zeros.
//!
//! A row has no number in any table. Of a pair one man is the owner, and the rows of his pairs lie in the order of their
//! other men; so a row's place is where his begin, plus the bits before the other man's in his block. His block is near:
//! either he is the man that moved, or he stands on the board and was read not long ago. White's row and black's lie side by
//! side. This needs four copies of each row, for both colours and both halves, of which a search mostly uses two.

use super::{prefetch, Extra, Found, Line, Lists, Seen, COLS, MORE, WORDS};
use crate::bitboard::BoardBB;
use crate::hugemem::HugeBuf;

/// Whether this build knows chosen pairs: the embedded net has some, or the build is for measuring (tests always do).
pub(crate) const ON: bool = super::CHOSEN > 0 || MEASURE || cfg!(test);
/// `PAIR_MEASURE` at build time: lists come from files named in the environment (`pairbench`).
pub(crate) const MEASURE: bool = option_env!("PAIR_MEASURE").is_some();

pub(crate) const MEN: usize = 768;
#[allow(dead_code)]
pub(crate) const PAIRS: usize = MEN * (MEN - 1) / 2;

/// A man as white sees him: who he is in pairs with, and where the rows are that he owns. Two cache lines.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Man {
    /// By colour and kind of the other man.
    with: [u64; 12],
    /// His pairs with the kinds before; for his own kind less the men of it below him, who own their pairs with him.
    before: [i16; 12],
    /// Number of his first pair.
    first: u32,
}
const _: () = assert!(std::mem::size_of::<Man>() == 128);

/// A man's place: his code (`Codes`) * 64 + square. Of two men the lower one owns the pair.
const PLACES: usize = 16 * 64;
/// All that an update reads, in one huge page: for perspectives whose king is on files a-d, then for the others, the men by
/// place.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Tables {
    men: [[Man; PLACES]; 2],
}

#[derive(Clone)]
pub(crate) struct Chosen {
    /// One.
    tables: HugeBuf<Tables>,
    /// Bytes of a row, and lanes it feeds: 64, 128, 256 or `COLS`.
    width: usize,
    /// The rows if they feed fewer columns than the relations; else they are behind theirs in `Rows::w`.
    rows: HugeBuf<Line>,
    /// The byte of the first.
    first: u32,
    /// The list stands for the relations too (measuring).
    pub(crate) alone: bool,
    /// Measuring: 1 nothing is looked up.
    stop: u8,
    /// Rows, and which row of the file each is.
    pub(crate) n: usize,
    from: Vec<Option<u32>>,
    #[cfg(test)]
    ids: Vec<u32>,
}

/// The two men of pair number `q`.
pub(crate) fn unpair(q: usize) -> (usize, usize) {
    let (mut a, mut left) = (0, q);
    while left >= MEN - 1 - a {
        left -= MEN - 1 - a;
        a += 1;
    }
    (a, a + 1 + left)
}
/// The number of a pair, in either order.
pub(crate) const fn pair_id(a: usize, b: usize) -> usize {
    let (a, b) = if a < b { (a, b) } else { (b, a) };
    a * (2 * MEN - 1 - a) / 2 + b - a - 1
}

/// The men of a board in registers.
#[cfg(target_feature = "avx2")]
#[derive(Clone, Copy)]
struct Men([std::arch::x86_64::__m256i; 3]);
#[cfg(not(target_feature = "avx2"))]
#[derive(Clone, Copy)]
struct Men([u64; 12]);

/// By colour and kind: all ones in its word.
#[repr(C, align(32))]
struct Words([[u64; 12]; 12]);
static WORD: Words = {
    let mut t = [[0; 12]; 12];
    let mut k = 0;
    while k < 12 {
        t[k][k] = !0;
        k += 1;
    }
    Words(t)
};

impl Men {
    #[inline(always)]
    fn of(b: &BoardBB) -> Self {
        const _: () = assert!(std::mem::offset_of!(BoardBB, pieces) == 0);
        #[cfg(target_feature = "avx2")]
        // SAFETY: AVX2 is enabled for the whole build; a board starts with twelve words.
        return Men([0, 1, 2].map(|i| unsafe { std::arch::x86_64::_mm256_loadu_si256((b as *const BoardBB as *const std::arch::x86_64::__m256i).add(i)) }));
        #[cfg(not(target_feature = "avx2"))]
        return Men(std::array::from_fn(|k| b.pieces[k / 6][k % 6]));
    }

    /// With the man of colour and kind `k` on `s`, or without him if he was there.
    #[inline(always)]
    fn turn(&mut self, k: usize, s: usize) {
        #[cfg(target_feature = "avx2")]
        // SAFETY: as above; `k` is below 12, and the table aligned.
        unsafe {
            use std::arch::x86_64::*;
            let (bit, word) = (_mm256_set1_epi64x(1i64 << s), WORD.0.get_unchecked(k).as_ptr() as *const __m256i);
            for i in 0..3 {
                self.0[i] = _mm256_xor_si256(self.0[i], _mm256_and_si256(bit, _mm256_load_si256(word.add(i))));
            }
        }
        #[cfg(not(target_feature = "avx2"))]
        {
            let _ = &WORD;
            self.0[k % 12] ^= 1 << s;
        }
    }

    /// Those that `m` is in pairs with, as squares.
    #[inline(always)]
    fn partners(&self, m: &Man) -> u64 {
        #[cfg(target_feature = "avx2")]
        // SAFETY: AVX2 is enabled for the whole build; a man is aligned and starts with twelve words.
        return unsafe {
            use std::arch::x86_64::*;
            let m = m as *const Man as *const __m256i;
            let and = |i: usize| _mm256_and_si256(_mm256_load_si256(m.add(i)), self.0[i]);
            let all = _mm256_or_si256(_mm256_or_si256(and(0), and(1)), and(2));
            let two = _mm_or_si128(_mm256_castsi256_si128(all), _mm256_extracti128_si256::<1>(all));
            _mm_cvtsi128_si64(_mm_or_si128(two, _mm_unpackhi_epi64(two, two))) as u64
        };
        #[cfg(not(target_feature = "avx2"))]
        return (0..12).fold(0, |h, k| h | m.with[k] & self.0[k]);
    }
}

/// Rows that go and come: all pairs of 64 men on either board, for each perspective.
const ITEMS: usize = 4 * super::MORE;
/// What an update adds and takes, found before the relations are.
pub(super) struct Work {
    /// The byte where white's row starts; black's is the next one. Then the signs for white and black, -1, 0 or 1, 16 bits
    /// each.
    items: [u64; ITEMS],
    /// While they are found: men that left or came, their partners, as squares; and his place, 1 << 16 if he came,
    /// and the signs.
    men: [[u64; 2]; 4 * 64 + 2],
    n: usize,
    /// Whether an item is for one perspective only.
    apart: bool,
}

/// By whether it comes and the perspectives (bits): the signs of an item.
const SIGNS: [[u64; 4]; 2] = [[0, 0xFFFF, 0xFFFF_0000, 0xFFFF_FFFF], [0, 1, 1 << 16, 1 << 16 | 1]];

/// The squares of men of colour and kind `k` with whom the man at place `a` owns the pair.
fn owned(a: usize, k: usize) -> u64 {
    match (a / 64).cmp(&(k / 6 * 8 + k % 6)) {
        std::cmp::Ordering::Less => !0,
        std::cmp::Ordering::Equal => !0 << (a % 64) << 1,
        std::cmp::Ordering::Greater => 0,
    }
}

impl Chosen {
    /// `ids` in rising order; `first`: the byte of the first row in the relations' table, if the rows are there.
    pub(crate) fn new(ids: &[u32], width: usize, first: u32) -> Result<Self, String> {
        if !matches!(width, 64 | 128 | 256 | 512) || width > COLS {
            return Err(format!("chosen pairs: rows of {width} columns"));
        }
        if !ids.windows(2).all(|w| w[0] < w[1]) || ids.iter().any(|&x| x % 3 != 0 || x as usize / 3 >= PAIRS) {
            return Err("chosen pairs: numbers that are no pairs, or not in rising order".into());
        }
        // A man by number as white or black sees him, its king on files a-d or not, and his place; either way round.
        let place = |m: usize, half: usize, black: bool| {
            let (c, s) = (m / 64, m % 64 ^ 7 * half);
            let (c, s) = if black { ((c + 6) % 12, s ^ 56) } else { (c, s) };
            (c / 6 * 8 + c % 6) * 64 + s
        };
        // (half, owner, other), and the rows of the file for white and black.
        let mut pairs: Vec<(u32, [u32; 2])> = Vec::with_capacity(4 * ids.len());
        for (i, &id) in ids.iter().enumerate() {
            let (a, b) = unpair(id as usize / 3);
            for (half, black) in [(0, false), (0, true), (1, false), (1, true)] {
                let (a, b) = (place(a, half, black), place(b, half, black));
                let mut rows = [u32::MAX; 2];
                rows[black as usize] = i as u32;
                pairs.push(((half * PLACES * PLACES + a.min(b) * PLACES + a.max(b)) as u32, rows));
            }
        }
        pairs.sort_unstable();
        pairs.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.1 = [a.1[0].min(b.1[0]), a.1[1].min(b.1[1])];
            }
            same
        });
        let n = 2 * pairs.len();
        if (n + 2) * width + first as usize > u32::MAX as usize {
            return Err("chosen pairs: too many".into());
        }
        let from = pairs.iter().flat_map(|p| p.1.map(|r| (r != u32::MAX).then_some(r))).collect();
        // SAFETY: all-zero is valid.
        let mut tables = unsafe { crate::nnue::head::hot_table::<Tables>(1) };
        for (i, &(x, _)) in pairs.iter().enumerate() {
            let x = x as usize;
            let (a, b) = (x / PLACES % PLACES, x % PLACES);
            let men = &mut tables[0].men[x / PLACES / PLACES];
            let twelve = |place: usize| place / 512 * 6 + place / 64 % 8;
            let man = &mut men[a];
            if man.with.iter().enumerate().all(|(k, w)| w & owned(a, k) == 0) {
                man.first = i as u32;
            }
            (twelve(b) + 1..12).for_each(|k| man.before[k] += 1);
            man.with[twelve(b)] |= 1 << (b % 64);
            men[b].with[twelve(a)] |= 1 << (a % 64);
        }
        for men in &mut tables[0].men {
            for (a, man) in men.iter_mut().enumerate().filter(|m| m.0 / 64 % 8 < 6) {
                let own = a / 512 * 6 + a / 64 % 8;
                man.before[own] -= (man.with[own] & !(!0 << (a % 64))).count_ones() as i16;
            }
        }
        // SAFETY: all-zero is valid.
        let rows = unsafe { if width == COLS { HugeBuf::<Line>::zeroed(0) } else { crate::nnue::head::hot_table::<Line>(n * width / 64) } };
        Ok(Chosen { tables, width, rows, first, alone: false, stop: 0, n, from, #[cfg(test)] ids: ids.to_vec() })
    }

    /// Writes the rows; `value(row, c)`: lane `c` of those that a row of the file feeds. `w`: the relations' table, if they
    /// belong there.
    pub(super) fn fill(&mut self, w: &mut [Line], value: impl Fn(usize, usize) -> i8) {
        let to = if self.width == COLS { &mut w[self.first as usize / 64..] } else { &mut self.rows[..] };
        for (r, to) in to.chunks_exact_mut(self.width / 64).take(self.n).enumerate() {
            let value = |c| self.from[r].map_or(0, |r| value(r as usize, c));
            if self.width == COLS {
                write_row(to, value);
            } else {
                (0..self.width).for_each(|c| to[c / 64].0[c % 64] = value(c) as u8);
            }
        }
    }

    #[inline(always)]
    fn tables(&self) -> &Tables {
        &self.tables[0]
    }

    /// The number of the pair of the men at places `a` and `b`, which they have. `men`: those of the half a king is on.
    ///
    /// # Safety
    /// Both are places of men.
    #[inline(always)]
    unsafe fn number(men: *const Man, a: usize, b: usize) -> u32 {
        let (owner, other) = (a.min(b), a.max(b));
        // SAFETY: per the caller.
        unsafe {
            let man = &*men.add(owner);
            let k = (other >> 6) - 2 * (other >> 9);
            let with = *man.with.get_unchecked(k);
            man.first.wrapping_add_signed(*man.before.get_unchecked(k) as i32) + (with & !(!0 << (other & 63))).count_ones()
        }
    }

    /// What goes and comes from `old` to `new`, whose board is `b`, for the perspectives `want`, into `work`, on its way from
    /// memory. `at`: where the boards differ; `mirror`: whose king is on files e-h; `w`: the relations' table.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&self, w: *const u8, b: &BoardBB, old: &Seen, new: &Seen, at: u64, want: [bool; 2], mirror: [bool; 2], work: &mut Work) {
        work.n = 0;
        if MEASURE && self.stop == 1 {
            return;
        }
        let w = if self.joined() { w.wrapping_add(self.first as usize) } else { self.rows.as_ptr() as *const u8 };
        let all = want[0] as usize | (want[1] as usize) << 1;
        // One look for both sides if their kings are on the same half, else one for each.
        let apart = (mirror[0] != mirror[1]) & (all == 3);
        work.apart = apart || all != 3;
        let men = [0, 1].map(|p| self.tables().men[mirror[p] as usize].as_ptr());
        let load = if self.width == 64 { Self::find::<1> } else { Self::find::<2> };
        let pair = self.width.trailing_zeros() + 1;
        if !apart {
            load(men[(all == 2) as usize], w, pair, b, [old, new], at, all, work);
        } else {
            crate::cold_path();
            load(men[0], w, pair, b, [old, new], at, 1, work);
            load(men[1], w, pair, b, [old, new], at, 2, work);
        }
    }

    /// `prepare` for the perspectives `sides` (bits), behind what `work` holds. `LOAD`: lines of each row to request. `pair`:
    /// the logarithm of the bytes of two rows.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn find<const LOAD: usize>(men: *const Man, w: *const u8, pair: u32, b: &BoardBB, seen: [&Seen; 2], at: u64, sides: usize, work: &mut Work) {
        // The board goes back from the new one: without those that came, one after the other, then with those that left. So a
        // pair of two that both came or both left counts once, when the later one comes or the earlier one leaves.
        let mut board = Men::of(b);
        let place = |codes: &super::Codes, s: usize| (codes[s & 63] as usize & 15) << 6 | s & 63;
        let mut n = 0;
        let mut m = work.n;
        // SAFETY (all): two entries for each of at most 64 men on either board and one behind them; an item for each pair of
        // theirs, for either perspective; codes of men are below 14.
        unsafe {
            let (found, items) = (work.men.as_mut_ptr(), work.items.as_mut_ptr());
            for came in [1, 0] {
                let now = seen[came];
                let mut left = now.occ & at;
                let signs = SIGNS[came][sides & 3] << 32 | (came as u64) << 16;
                while left != 0 {
                    let s = left.trailing_zeros() as usize;
                    let a = place(&now.codes, s);
                    let k = (a >> 6) - 2 * (a >> 9);
                    left &= left - 1;
                    if came == 1 {
                        board.turn(k, s);
                    }
                    let with = board.partners(&*men.add(a));
                    if came == 0 {
                        board.turn(k, s);
                    }
                    *found.add(n) = [with, a as u64 | signs];
                    n += (with != 0) as usize;
                }
            }
            (*found.add(n))[0] = 0;
            let mut e = found as *const [u64; 2];
            let mut with = (*e)[0];
            while with != 0 {
                let who = (*e)[1];
                let s = with.trailing_zeros() as usize;
                let now = *seen.get_unchecked((who >> 16) as usize & 1);
                let byte = (Self::number(men, who as usize & 0xFFFF, place(&now.codes, s)) as u64) << pair;
                *items.add(m) = byte | who >> 32 << 32;
                m += 1;
                prefetch::<0, LOAD>(w.wrapping_add(byte as usize));
                prefetch::<0, LOAD>(w.wrapping_add(byte as usize + 64 * LOAD));
                with &= with - 1;
                // On to the next man. Not a branch: when is hard to predict.
                let next = e.add(1);
                e = std::hint::select_unpredictable(with == 0, next, e);
                with = std::hint::select_unpredictable(with == 0, (*next)[0], with);
            }
        }
        work.n = m;
    }

    /// Whether the rows go through the relations' pass.
    #[inline(always)]
    pub(super) fn joined(&self) -> bool {
        self.width == COLS
    }

    /// Writes the rows that `prepare` found to the lists of `l`, around the relations' (`Side`), if they go through the same
    /// pass.
    #[inline(always)]
    pub(super) fn join(&self, l: &mut Lists) {
        if crate::pairbench::COUNTING {
            // SAFETY: one thread.
            unsafe {
                crate::pairbench::COUNT[0] += 1;
                crate::pairbench::COUNT[1] += l.work.items[..l.work.n].iter().map(|x| (x >> 32 & 1) + (x >> 48 & 1)).sum::<u64>();
            }
        }
        if !self.joined() {
            return;
        }
        let (gone, came) = (MORE, MORE + l.n);
        for p in 0..2 {
            let row = &raw mut l.row[p] as *mut u32;
            let mut n = [0, 0];
            for &x in &l.work.items[..l.work.n] {
                let sign = (x >> (32 + 16 * p)) as i16;
                let byte = (self.first + x as u32) ^ (p * COLS) as u32;
                // SAFETY: the lists have room for all pairs of 64 men on either side (`MORE`).
                unsafe {
                    *row.add(gone.wrapping_sub(1 + n[0])) = byte;
                    *row.add(came + n[1]) = byte;
                }
                n[0] += (sign < 0) as usize;
                n[1] += (sign > 0) as usize;
            }
            l.more[p] = n[0] as u64 | (n[1] as u64) << 32;
        }
    }

    /// Adds the rows that `prepare` found to the sums `to` of both perspectives, if they feed fewer columns than the
    /// relations'.
    ///
    /// # Safety
    /// `to` are valid sums, those of perspectives that `prepare` was not asked for too, which stay as they are.
    #[inline(always)]
    pub(super) unsafe fn add(&self, work: &Work, to: [*mut Extra; 2]) {
        // SAFETY: per the caller; the rows are in the table.
        unsafe {
            match self.width {
                COLS => (),
                64 => self.add_rows::<64, 32>(work, to),
                128 => self.add_rows::<128, 64>(work, to),
                _ => self.add_rows::<256, 128>(work, to),
            }
        }
    }

    /// Row by row: they are few. No lists, no second pass.
    #[inline(always)]
    unsafe fn add_rows<const C: usize, const HALF: usize>(&self, work: &Work, to: [*mut Extra; 2]) {
        let w = self.rows.as_ptr() as *const u8;
        for &x in &work.items[..work.n.min(ITEMS)] {
            for p in 0..2 {
                let sign = (x >> (32 + 16 * p)) as i16;
                if work.apart && sign == 0 {
                    continue;
                }
                // SAFETY: a row of the table, and the lanes lie in the sum.
                unsafe {
                    let row = &*(w.add((x as u32 ^ (p * C) as u32) as usize) as *const [i8; C]);
                    let to = to[p] as *mut i16;
                    if cfg!(target_arch = "x86_64") || C == COLS {
                        add_row(&mut *(to as *mut [i16; C]), row, sign);
                    } else {
                        let (a, b) = row.split_at(HALF);
                        add_row(&mut *(to as *mut [i16; HALF]), a.try_into().unwrap(), sign);
                        add_row(&mut *(to.add(COLS / 2) as *mut [i16; HALF]), b.try_into().unwrap(), sign);
                    }
                }
            }
        }
    }

    /// The rows of `b` by the definition, for perspective `p`, found in the tables with each of the two men as the first.
    #[cfg(test)]
    pub(super) fn by_walking(&self, b: &crate::Board, p: usize) -> Vec<usize> {
        let king = b.bb.pieces[p][5].trailing_zeros() as usize;
        let (half, t) = ((king % 8 >= 4) as usize, self.tables());
        let mut out = Vec::new();
        for id in ids(b, p) {
            let (a, c) = unpair(id / 3);
            // As white sees them.
            let white = |m: usize| (if p == 1 { (m ^ 56) + 384 } else { m }) % MEN ^ 7 * half;
            let place = |m: usize| (m / 384 * 8 + m / 64 % 6) * 64 + m % 64;
            let (a, c) = (white(a), white(c));
            let on = [(a, c), (c, a)].map(|(a, c)| t.men[half][place(a)].with[c / 64] >> (c % 64) & 1 == 1);
            assert_eq!(on[0], on[1]);
            if on[0] {
                // SAFETY: places of men.
                out.push(2 * unsafe { Self::number(t.men[half].as_ptr(), place(a), place(c)) } as usize + p);
                // The row of this very pair, not only the same one each time.
                assert_eq!(self.from[out[out.len() - 1]], self.ids.binary_search(&(id as u32)).ok().map(|i| i as u32));
            } else {
                assert!(self.ids.binary_search(&(id as u32)).is_err());
            }
        }
        out
    }

    #[cfg(test)]
    pub(super) fn add_by_walking(&self, w: *const u8, b: &crate::Board, p: usize, out: &mut Extra) {
        for at in self.by_walking(b, p) {
            if self.joined() {
                let one = [self.first + (at * COLS) as u32];
                let to = out.0.as_mut_ptr();
                // SAFETY: a row of the table, and a valid sum.
                unsafe { super::sum_plain::<COLS>(w, to, to, Found { subs: &[], adds: &one }) };
                continue;
            }
            for c in 0..self.width {
                let lane = if cfg!(target_arch = "x86_64") || c < self.width / 2 { c } else { COLS / 2 + c - self.width / 2 };
                let row = at * self.width + c;
                out.0[lane] = out.0[lane].wrapping_add(self.rows[row / 64].0[row % 64] as i8 as i16);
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

/// `to += sign * row`.
#[inline(always)]
fn add_row<const N: usize>(to: &mut [i16; N], row: &[i8; N], sign: i16) {
    for (to, &x) in to.iter_mut().zip(row) {
        *to = to.wrapping_add(sign.wrapping_mul(x as i16));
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

/// The lists named in `PAIR_LISTS`, `file:width[:alone][:random][:stop1]` with commas between; "none" for no pairs.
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
            Listed { ids: plain(ids), width, alone: more.contains(&"alone"), stop: (1..6).find(|i| more.contains(&&*format!("stop{i}"))).unwrap_or(0), most: if more.contains(&"random") { 9 } else { 0 } }
        })
        .collect()
}

/// The pairs of a list that has classes too.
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
        let mut c = Chosen::new(&l.ids, l.width, if joined { (first * COLS) as u32 } else { 0 })?;
        (c.alone, c.stop) = (l.alone, l.stop);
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
            let _ = (s, t);
            out.push(3 * pair_id(a, c));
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
            s.insert((splitmix64(&mut x) % PAIRS as u64) as u32 * 3);
        }
        s.into_iter().collect()
    }

    /// Updates from any board to any board give the sums of the definition, with lists of all sizes and widths.
    #[test]
    fn updates_match_the_definition() {
        for (n, width) in [(1_000, 64), (20_000, 128), (150_000, 256), (150_000, COLS), (20_000, COLS), (PAIRS, 64), (1, 64)] {
            let (ids, most) = (if n == PAIRS { (0..PAIRS as u32).map(|x| 3 * x).collect() } else { some(n, n as u64) }, if n == PAIRS { 20 } else { 100 });
            LISTED.set(Some(Listed { ids, width, alone: false, stop: 0, most }));
            super::super::tests::updates(super::super::ROWS + super::super::hot::TAIL);
            eprintln!("{n} {width} ok");
            assert!(LISTED.take().is_none());
        }
    }

    /// For comparing with the trainer (research/pair-engine/rows.rs): positions of random games and their rows.
    #[test]
    #[ignore = "a tool: PAIR_IDS names the list"]
    fn agreement() {
        let ids: Vec<u32> = std::fs::read(std::env::var("PAIR_IDS").unwrap()).unwrap().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let c = Chosen::new(&plain(ids), 64, 0).unwrap();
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
        assert_eq!(pair_id(766, 767), PAIRS - 1);
        for (a, b) in [(0, 1), (0, 767), (5, 700), (383, 384), (766, 767)] {
            assert_eq!(unpair(pair_id(a, b)), (a, b));
        }
    }
}
