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
//! men, if both kings are on the same half. Lists hold both or neither (a missing one is added here, its row zero), so
//! one look finds a pair for both sides: the tables are by the men as white sees them, one for each half a king can be on.
//!
//! A row has no number in any table. Each pair belongs to its man of the lower kind, as pawn to queen, and his rows lie in
//! the order of their other men; so a row's place is where his begin, plus the bits before the other man's in his block. His
//! block is near: either he is the man that moved, or he stands on the board and was read not long ago. A pair of one kind
//! belongs to both and has two copies of its rows. Each twin's row follows its pair's.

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

/// A man as white sees him: who he is in pairs with, and where his rows are. Two cache lines.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Man {
    /// By colour and kind of the other man.
    with: [u64; 12],
    /// Twice his pairs with the kinds before, in the order of his own side: first his own colour, then the other.
    before: [u16; 12],
    /// His first row, 1 more for a black man: white's row of a pair of his; black's is the other one of two.
    first: u32,
}
const _: () = assert!(std::mem::size_of::<Man>() == 128);

/// All that an update reads, in one huge page.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Tables {
    /// For perspectives whose king is on files a-d, then for the others: by code without its gaps, and square.
    men: [Man; 2 * MEN],
    /// By half, the owner's colour and the other man's square: the squares before his, in the order of the owner's side.
    before: [[[u64; 64]; 2]; 2],
    /// By code (`Codes`): colour * 6 + kind.
    twelve: [u8; 16],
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

/// The men of `b` that `m` is in pairs with, as squares.
#[inline(always)]
fn partners(m: &Man, b: &BoardBB) -> u64 {
    const _: () = assert!(std::mem::offset_of!(BoardBB, pieces) == 0);
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; both start with twelve words.
    return unsafe {
        use std::arch::x86_64::*;
        let (m, b) = (m as *const Man as *const __m256i, b as *const BoardBB as *const __m256i);
        let and = |i: usize| _mm256_and_si256(_mm256_load_si256(m.add(i)), _mm256_loadu_si256(b.add(i)));
        let all = _mm256_or_si256(_mm256_or_si256(and(0), and(1)), and(2));
        let two = _mm_or_si128(_mm256_castsi256_si128(all), _mm256_extracti128_si256::<1>(all));
        _mm_cvtsi128_si64(_mm_or_si128(two, _mm_unpackhi_epi64(two, two))) as u64
    };
    #[cfg(target_arch = "aarch64")]
    // SAFETY: NEON is baseline; both start with twelve words.
    return unsafe {
        use std::arch::aarch64::*;
        let (m, b) = (m as *const Man as *const u64, b as *const BoardBB as *const u64);
        let and = |i: usize| vandq_u64(vld1q_u64(m.add(2 * i)), vld1q_u64(b.add(2 * i)));
        let all = vorrq_u64(vorrq_u64(vorrq_u64(and(0), and(1)), and(2)), vorrq_u64(vorrq_u64(and(3), and(4)), and(5)));
        vgetq_lane_u64::<0>(all) | vgetq_lane_u64::<1>(all)
    };
    #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
    return (0..12).fold(0, |h, k| h | m.with[k] & b.pieces[k / 6][k % 6]);
}

/// Rows that go and come: all pairs of 64 men on either board, for each perspective.
const ITEMS: usize = 4 * super::MORE;
/// What an update adds and takes, found before the relations are.
pub(super) struct Work {
    /// The byte where white's row starts; black's is the other row of two. Then the signs for white and black, -1, 0 or 1,
    /// 16 bits each.
    items: [u64; ITEMS],
    n: usize,
    /// Whether an item is for one perspective only.
    apart: bool,
}

/// By whether it comes and the perspectives (bits): the signs of an item.
const SIGNS: [[u64; 4]; 2] = [[0, 0xFFFF, 0xFFFF_0000, 0xFFFF_FFFF], [0, 1, 1 << 16, 1 << 16 | 1]];

impl Chosen {
    /// `ids` in rising order; `first`: the byte of the first row in the relations' table, if the rows are there.
    pub(crate) fn new(ids: &[u32], width: usize, first: u32) -> Result<Self, String> {
        if !matches!(width, 64 | 128 | 256 | 512) || width > COLS {
            return Err(format!("chosen pairs: rows of {width} columns"));
        }
        if !ids.windows(2).all(|w| w[0] < w[1]) || ids.iter().any(|&x| x % 3 != 0 || x as usize / 3 >= PAIRS) {
            return Err("chosen pairs: numbers that are no pairs, or not in rising order".into());
        }
        // With twins. By the owner, one of our own, and the other man, both as his side sees them, its king on files a-d.
        let twin = |m: usize| (m ^ 56) + 384 - m / 384 * 768;
        let mut pairs: Vec<(u16, u16)> = Vec::with_capacity(2 * ids.len());
        for &id in ids {
            let (a, b) = unpair(id as usize / 3);
            for (a, b) in [(a, b), (b, a)] {
                if a / 64 % 6 <= b / 64 % 6 {
                    let (a, b) = if a < 384 { (a, b) } else { (twin(a), twin(b)) };
                    pairs.push((a as u16, b as u16));
                }
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        let n = 2 * pairs.len();
        if (n + 2) * width + first as usize > u32::MAX as usize {
            return Err("chosen pairs: too many".into());
        }
        let row = |a: usize, b: usize| ids.binary_search(&(3 * pair_id(a, b) as u32)).ok().map(|i| i as u32);
        let from = pairs.iter().flat_map(|&(a, b)| [row(a as usize, b as usize), row(twin(a as usize), twin(b as usize))]).collect();
        // SAFETY: all-zero is valid.
        let mut tables = unsafe { crate::nnue::head::hot_table::<Tables>(1) };
        let t = &mut tables[0];
        t.twelve = std::array::from_fn(|c| if c % 8 < 6 { (c / 8 * 6 + c % 8) as u8 } else { 0 });
        for half in 0..2 {
            // A man as white sees him from one as his colour's side with its king on files a-d does, and the reverse.
            let white = |m: usize, black: bool| if black { twin(m ^ 7 * half) } else { m ^ 7 * half };
            for black in [false, true] {
                for s in 0..64 {
                    let order = |s: usize| white(s, black) % 64;
                    t.before[half][black as usize][s] = (0..64).filter(|&u| order(u) < order(s)).fold(0, |m, u| m | 1 << u);
                }
            }
            for &(a, b) in &pairs {
                for black in [false, true] {
                    let (x, y) = (white(a as usize, black), white(b as usize, black));
                    t.men[half * MEN + x].with[y / 64] |= 1 << (y % 64);
                    t.men[half * MEN + y].with[x / 64] |= 1 << (x % 64);
                }
            }
            for a in 0..384 {
                let start = pairs.partition_point(|p| (p.0 as usize) < a);
                for black in [false, true] {
                    let man = &mut t.men[half * MEN + white(a, black)];
                    man.first = (2 * start + black as usize) as u32;
                    for k in 0..12 {
                        // Kinds below his own are not his, and none asks for their places.
                        let at = pairs.partition_point(|p| (p.0 as usize, p.1 as usize) < (a, k * 64)) - start;
                        man.before[if black { (k + 6) % 12 } else { k }] = 2 * at as u16;
                    }
                }
            }
        }
        // SAFETY: all-zero is valid.
        let rows = unsafe { if width == COLS { HugeBuf::<Line>::zeroed(0) } else { crate::nnue::head::hot_table::<Line>(n * width / 64) } };
        Ok(Chosen { tables, width, rows, first, alone: false, stop: 0, n, from })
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

    /// White's row of the pair of a man `m`, one of the `half` (0 or 768) a king is on, and another one, `n`, both as white
    /// sees them (colour * 6 + kind, square). Black's is the other one of two.
    #[inline(always)]
    fn row(t: &Tables, half: usize, m: (usize, usize), n: (usize, usize)) -> u32 {
        // `k % 6` without a division.
        let kind = |k: usize| if k >= 6 { k - 6 } else { k };
        let (owner, other) = if kind(n.0) < kind(m.0) { (n, m) } else { (m, n) };
        debug_assert!(owner.0 < 12 && other.0 < 12);
        // SAFETY: kinds are below 12 and squares below 64.
        unsafe {
            let man = t.men.get_unchecked(half + owner.0 * 64 + owner.1);
            let first = t.before.get_unchecked((half != 0) as usize).get_unchecked((owner.0 >= 6) as usize).get_unchecked(other.1);
            let nth = (man.with.get_unchecked(other.0) & first).count_ones();
            man.first + *man.before.get_unchecked(other.0) as u32 + 2 * nth
        }
    }

    /// What goes and comes from `old` to `new`, whose board is `b`, for the perspectives `want`, into `work`, on its way from
    /// memory. `at`: where the boards differ; `mirror`: whose king is on files e-h; `w`: the relations' table.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&self, w: *const u8, b: &BoardBB, old: &Seen, new: &Seen, at: u64, want: [bool; 2], mirror: [bool; 2], work: &mut Work) {
        let w = if self.joined() { w } else { self.rows.as_ptr() as *const u8 };
        if MEASURE && self.stop == 1 {
            work.n = 0;
            return;
        }
        if self.width == 64 {
            self.find::<1>(w, b, old, new, at, want, mirror, work)
        } else {
            self.find::<2>(w, b, old, new, at, want, mirror, work)
        }
    }

    /// `LOAD`: lines of each row to request.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn find<const LOAD: usize>(&self, w: *const u8, b: &BoardBB, old: &Seen, new: &Seen, at: u64, want: [bool; 2], mirror: [bool; 2], work: &mut Work) {
        let t = self.tables();
        let shift = self.width.trailing_zeros();
        let all = want[0] as usize | (want[1] as usize) << 1;
        // One look for both sides if their kings are on the same half, else one for each.
        let apart = (mirror[0] != mirror[1]) & (all == 3);
        work.apart = apart || all != 3;
        let items = work.items.as_mut_ptr();
        let mut n = 0;
        // Notes the row of a pair.
        // SAFETY: one for each pair of 64 men on either board, for either perspective.
        let mut put = |row: u32, signs: u64| unsafe {
            let byte = self.first.wrapping_add(row << shift);
            *items.add(n) = byte as u64 | signs << 32;
            n += 1;
            let row = w.wrapping_add((byte & !(1 << shift)) as usize);
            prefetch::<0, LOAD>(row);
            prefetch::<0, LOAD>(row.wrapping_add(64 * LOAD));
        };
        let man = |codes: &super::Codes, s: usize| (t.twelve[codes[s & 63] as usize & 15] as usize, s & 63);
        let (left, came) = (old.occ & at, new.occ & at);
        for i in 0..1 + apart as usize {
            let (half, sides) = (if mirror[if apart { i } else { (all == 2) as usize }] { MEN } else { 0 }, if apart { 1 << i } else { all });
            // The men that stayed and, for each that came, those that came before him: so a pair of two counts once.
            let mut with_new = b.occ[0] | b.occ[1];
            with_new &= !at;
            for (codes, mut men, signs) in [(&old.codes, left, SIGNS[0][sides]), (&new.codes, came, SIGNS[1][sides])] {
                while men != 0 {
                    let m = man(codes, men.trailing_zeros() as usize);
                    men &= men - 1;
                    // SAFETY: a kind below 12 and a square.
                    let block = unsafe { t.men.get_unchecked(half + m.0 * 64 + m.1) };
                    let mut with = partners(block, b) & with_new;
                    while with != 0 {
                        let s = with.trailing_zeros() as usize;
                        with &= with - 1;
                        put(Self::row(t, half, m, man(&new.codes, s)), signs);
                    }
                    // Of the men that left or came with him, those still to come: seldom any, and not on both boards.
                    let mut others = men;
                    while others != 0 {
                        let o = man(codes, others.trailing_zeros() as usize);
                        others &= others - 1;
                        if block.with[o.0] >> o.1 & 1 == 1 {
                            put(Self::row(t, half, m, o), signs);
                        }
                    }
                }
            }
        }
        work.n = n;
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
                let byte = x as u32 ^ (p * COLS) as u32;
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
            let (a, c) = (white(a), white(c));
            let two = [(a, c), (c, a)];
            let on = two.map(|(a, c)| t.men[half * MEN + a].with[c / 64] >> (c % 64) & 1 == 1);
            assert_eq!(on[0], on[1]);
            if on[0] {
                let rows = two.map(|(a, c)| Self::row(t, half * MEN, (a / 64, a % 64), (c / 64, c % 64)) as usize ^ p);
                // Two copies for a pair of one kind.
                assert!(rows[0] == rows[1] || self.from[rows[0]] == self.from[rows[1]] && a / 64 % 6 == c / 64 % 6);
                out.push(rows[0]);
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
