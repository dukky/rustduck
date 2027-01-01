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

/// The men of one perspective by colour and kind (12), their squares as it sees them.
pub(super) type View = [u64; 12];
/// Both perspectives', in builds that know chosen pairs.
pub(super) type Views = [[u64; if ON { 12 } else { 0 }]; 2];
pub(super) const NONE: Views = [[0; if ON { 12 } else { 0 }]; 2];

/// What a man is in pairs with.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Man {
    /// Partners by colour and kind, in any class.
    with: View,
    /// Partners of the kinds before.
    before: [u16; 12],
    /// Where its partners' numbers start (`Chosen::number`).
    first: u32,
}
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
    /// The list stands for the relations too (measuring).
    pub(crate) alone: bool,
    pub(crate) n: usize,
}

const fn lines(s: usize) -> [u64; 4] {
    let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    let mut out = [0; 4];
    let mut t = 0;
    while t < 64 {
        let (df, dr) = ((t % 8) as i32 - f, (t / 8) as i32 - r);
        if t as usize != s {
            if dr == 0 {
                out[0] |= 1 << t;
            } else if df == 0 {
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
/// The rank, the file and the diagonals of a square, without it.
static LINES: [[u64; 4]; 64] = {
    let mut t = [[0; 4]; 64];
    let mut s = 0;
    while s < 64 {
        t[s] = lines(s);
        s += 1;
    }
    t
};

/// The two men of pair number `q`.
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
        for k in 0..12 {
            let mut x = b.pieces[k / 6 ^ p][k % 6];
            if p == 1 {
                x = x.swap_bytes();
            }
            out[p][k] = x;
        }
        if mirror[p] {
            for x in out[p].iter_mut() {
                let y = *x;
                let y = (y >> 1 & 0x5555_5555_5555_5555) | (y & 0x5555_5555_5555_5555) << 1;
                let y = (y >> 2 & 0x3333_3333_3333_3333) | (y & 0x3333_3333_3333_3333) << 2;
                *x = (y >> 4 & 0x0F0F_0F0F_0F0F_0F0F) | (y & 0x0F0F_0F0F_0F0F_0F0F) << 4;
            }
        }
    }
}

/// What a queen on `s` reaches.
#[inline(always)]
fn queen(s: usize, occ: u64) -> u64 {
    #[cfg(target_feature = "avx2")]
    return crate::bitboard::slider_attacks(s, 3, occ);
    #[cfg(not(target_feature = "avx2"))]
    return crate::bitboard::bishop_attacks(s, occ) | crate::bitboard::rook_attacks(s, occ);
}

/// Colour (0 or 8) plus kind as one of 12.
#[inline(always)]
fn twelve(code: usize) -> usize {
    code - (code >> 3) * 2
}

/// A pair of men that stayed, whose class changed: their squares, the classes.
type Moved = (u8, u8, u8, u8);

/// The pairs of men on the squares `stay` with another class on the board `new` than on `old`.
#[inline(always)]
fn between_changed(old: u64, new: u64, stay: u64, out: &mut [std::mem::MaybeUninit<Moved>; 12 * 64]) -> usize {
    let (toggled, mut n) = (old ^ new, 0);
    let mut x = toggled;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        for line in LINES[s] {
            let on = line & stay;
            let (up, down) = (on & !0 << s, on & !(!0 << s));
            if up == 0 || down == 0 {
                continue;
            }
            let ups = [up, up & (up - 1)];
            let d = 1u64 << (63 - down.leading_zeros());
            let downs = [down, down ^ d];
            for (i, j) in [(0, 0), (0, 1), (1, 0)] {
                if ups[i] == 0 || downs[j] == 0 {
                    continue;
                }
                let (a, b) = (63 - downs[j].leading_zeros() as usize, ups[i].trailing_zeros() as usize);
                let between = (line | 1 << s) & (!0 << a << 1) & !(!0 << b);
                let class = |occ: u64| (between & occ).count_ones().min(2) as u8;
                let (c, e) = (class(old), class(new));
                // At the first such square only.
                if c != e && (between & toggled).trailing_zeros() as usize == s {
                    out[n].write((a as u8, b as u8, c, e));
                    n += 1;
                }
            }
        }
    }
    n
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
        let (mut a, mut start) = (0, 0);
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
            v.push((a as u16, b as u16, row | classes << CLASSES));
            v.push((b as u16, a as u16, row | classes << CLASSES));
        }
        v.sort_unstable();
        // SAFETY (all): all-zero is valid.
        let mut men = unsafe { crate::nnue::head::hot_table::<Man>(MEN) };
        let mut number = unsafe { crate::nnue::head::hot_table::<u32>(v.len() + 1) };
        for (i, &(a, b, x)) in v.iter().enumerate() {
            men[a as usize].with[b as usize / 64] |= 1 << (b % 64);
            number[i] = x;
        }
        let mut n = 0;
        for m in men.iter_mut().take(MEN) {
            m.first = n;
            let mut before = 0;
            for k in 0..12 {
                m.before[k] = before;
                before += m.with[k].count_ones() as u16;
            }
            n += before as u32;
        }
        let rows = unsafe { HugeBuf::<Line>::zeroed(if width == COLS { 0 } else { ids.len() * width / 64 }) };
        let mut c = Chosen { men, number, width, rows, first, alone: false, n: ids.len() };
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

    /// The place of the partner on `t`, a man of colour and kind `k`, of man `m`, and whether the pair has any rows.
    #[inline(always)]
    fn of(&self, m: &Man, k: usize, t: usize) -> (u32, bool) {
        let with = m.with[k];
        // SAFETY: no man has more partners than numbers, and there is one more at the end.
        let x = unsafe { *self.number.as_ptr().add(m.first as usize + m.before[k] as usize + (with & !(!0 << t)).count_ones() as usize) };
        (x, with >> t & 1 == 1)
    }

    /// Writes to the lists of `l` the rows that went and came from `old` to `new`, whose views are known, for the
    /// perspectives `want`; `at`: where the boards differ. After the relations' (`Side`).
    #[inline(always)]
    pub(super) fn diff(&self, w: *const u8, old: &Seen, new: &Seen, at: u64, want: [bool; 2], flip: [usize; 2], l: &mut Lists) {
        let (w, shift) = if self.width == COLS { (w, COLS.trailing_zeros()) } else { (self.rows.as_ptr() as *const u8, self.width.trailing_zeros()) };
        // Both lists grow away from the relations': what goes downwards from the first, what comes upwards from the last.
        let (gone, n) = if self.width == COLS { (MORE, MORE + l.n) } else { (OWN, OWN) };
        let mut to = [0, 1].map(|p| {
            let row = &raw mut l.row[p] as *mut u32;
            // SAFETY: the lists have room for all pairs of 64 men on either side (`MORE`).
            unsafe { [row.add(gone).sub(1), row.add(n)] }
        });
        let start = to;
        let first = self.first;
        let mut put = |p: usize, came: bool, x: u32, class: u32, on: bool| {
            let classes = x >> CLASSES;
            let row = (x & !(!0 << CLASSES)) + (classes & !(!0 << class)).count_ones();
            let is = (on as u32 & classes >> class & 1) as usize;
            let byte = first.wrapping_add(row << shift);
            // SAFETY: as above.
            unsafe {
                *to[p][came as usize] = byte;
                to[p][came as usize] = if came { to[p][1].add(is) } else { to[p][0].sub(is) };
            }
            if came && is != 0 {
                let r = w.wrapping_add(byte as usize);
                match self.width {
                    64 => prefetch::<0, 1>(r),
                    128 => prefetch::<0, 2>(r),
                    256 => prefetch::<0, 4>(r),
                    _ => prefetch::<0, { COLS / 64 }>(r),
                }
            }
        };
        for (s_is, came) in [(old, false), (new, true)] {
            let mut done = [0u64; 2];
            let mut x = s_is.occ & at;
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                let near = queen(s, s_is.occ);
                let far = queen(s, s_is.occ & !near);
                let line = LINES[s][0] | LINES[s][1] | LINES[s][2] | LINES[s][3];
                let (some, more) = (line & !near, line & !far);
                let code = s_is.codes[s] as usize & 15;
                for p in 0..2 {
                    if !want[p] {
                        continue;
                    }
                    let m = &self.men[twelve(code ^ 8 * p) * 64 + (s ^ flip[p])];
                    let view: &View = as_view(&s_is.views[p]);
                    let mut h = (0..12).fold(0, |h, k| h | m.with[k] & view[k]) & !done[p];
                    done[p] |= 1 << (s ^ flip[p]);
                    while h != 0 {
                        let t = h.trailing_zeros() as usize;
                        h &= h - 1;
                        let u = t ^ flip[p];
                        let (x, _) = self.of(m, twelve((s_is.codes[u & 63] as usize & 15) ^ 8 * p), t);
                        put(p, came, x, (some >> u & 1) as u32 + (more >> u & 1) as u32, true);
                    }
                }
            }
        }
        let mut moved = [const { std::mem::MaybeUninit::uninit() }; 12 * 64];
        let n = between_changed(old.occ, new.occ, old.occ & new.occ & !at, &mut moved);
        for m in &moved[..n] {
            // SAFETY: the first `n` were written.
            let (a, b, c, e) = unsafe { m.assume_init() };
            let (ka, kb) = (new.codes[a as usize & 63] as usize & 15, new.codes[b as usize & 63] as usize & 15);
            for p in 0..2 {
                if !want[p] {
                    continue;
                }
                let m = &self.men[twelve(ka ^ 8 * p) * 64 + (a as usize ^ flip[p])];
                let (x, on) = self.of(m, twelve(kb ^ 8 * p), b as usize ^ flip[p]);
                put(p, false, x, c as u32, on);
                put(p, true, x, e as u32, on);
            }
        }
        if crate::pairbench::COUNTING {
            // SAFETY: one thread.
            unsafe { crate::pairbench::COUNT[0] += 1 };
            unsafe { crate::pairbench::COUNT[2] += n as u64 };
        }
        for p in 0..2 {
            // SAFETY: both stem from the same array.
            l.more[p] = unsafe { [start[p][0].offset_from(to[p][0]) as usize, to[p][1].offset_from(start[p][1]) as usize] };
            if crate::pairbench::COUNTING {
                // SAFETY: one thread.
                unsafe { crate::pairbench::COUNT[1] += (l.more[p][0] + l.more[p][1]) as u64 };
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
        let [gone, came] = l.more[p];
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
            let (x, on) = self.of(m, c / 64, c % 64);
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

#[inline(always)]
fn as_view(v: &[u64; if ON { 12 } else { 0 }]) -> &View {
    assert!(ON);
    // SAFETY: 12 long then.
    unsafe { &*(v.as_ptr() as *const View) }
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
            Listed { ids, width, alone: more.contains(&"alone"), most: if more.contains(&"random") { 9 } else { 0 } }
        })
        .collect()
}

/// Compiles the lists; rows of `COLS` go into the relations' table `w` from row `first` on.
pub(super) fn compile(lists: Vec<Listed>, w: &mut [Line], mut first: usize) -> Result<Vec<Chosen>, String> {
    let mut out = Vec::new();
    for l in lists {
        let joined = l.width == COLS;
        let mut c = Chosen::new(&l.ids, l.width, if joined { (first * COLS) as u32 } else { 0 })?;
        c.alone = l.alone;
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
        for (n, width) in [(1_000, 64), (20_000, 128), (200_000, 256), (200_000, COLS), (20_000, COLS), (IDS, 64), (1, 64)] {
            let (ids, most) = (if n == IDS { (0..IDS as u32).collect() } else { some(n, n as u64) }, if n == IDS { 3 } else { 100 });
            LISTED.set(Some(Listed { ids, width, alone: false, most }));
            super::super::tests::updates(super::super::ROWS + super::super::hot::TAIL);
            assert!(LISTED.take().is_none());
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
