//! Pawn-pair inputs (nets trained with `--pawn-pairs`, docs/pawn-pairs.md): one feature per pair of pawns, of either
//! colour, on the same file or on neighbouring ones, seen from each perspective like its pieces: its own first rank at
//! the bottom, mirrored with its king. The king buckets do not apply. Two sets are known:
//!
//! - `near`, 906 pairs: those that can still matter to each other. Of one colour: on one file, or at most two ranks
//!   apart on neighbouring files. Of both: those that have not passed each other, each ahead of the other.
//! - `files`, 1,488 pairs: all of them.
//!
//! Their rows go to the `H / 2` neurons that the relations do not feed: the second quarter and the fourth. Their sums are
//! kept apart from the accumulators, like those of the relations, and added with them on the way to the activation
//! (`Adds`). They depend on the pawns alone, and few of the pawn structures of a search are new: `Cache` keeps those
//! seen lately, and works a new one out from the last one used by the pairs that went and came.
//!
//! In the file of relation rows (`rel`) they follow those, `H / 2` bytes each. The number of rows tells the set.

use super::hot::{pawn_facts, pawn_row, FILES};
use super::{place, sum, Extra, Found, Line, COLS, EMBEDDED, HEADER, ROWS, WORDS};
use crate::bitboard::BoardBB;
use crate::hugemem::HugeBuf;
use crate::nnue::head::lane;
use crate::nnue::H;

/// Whether this build knows pawn pairs: the embedded net has them (tests always do).
pub(crate) const ON: bool = super::HAS.pairs > 0 || cfg!(test);
/// How far behind the lanes that relations add to (`Extra::at`) those of the pawn pairs are.
pub(super) const RIGHT: usize = if cfg!(target_arch = "x86_64") { COLS } else { COLS / 2 };
/// Neurons of a half of the accumulator that pawn pairs feed: all that relations do not, or only the first of them (nets
/// trained with `--pair-cols`).
pub(crate) const NEURONS: usize = if super::EMBEDDED_NARROW & 7 == 0 { COLS / 2 } else { 32 * (super::EMBEDDED_NARROW & 7) as usize };
/// The embedded net has the facts of files (`hot`) on the free columns behind those of the pairs (trained with `--hot files
/// --hot-side right`). They depend on the pawns alone too, so their rows are in the same sums.
pub(crate) const FACTS: bool = super::EMBEDDED_NARROW & 8 != 0;
const _: () = assert!(!FACTS || super::HAS.files && super::HAS.pairs > 0 && NEURONS < COLS / 2);
// Not fewer: some kernels ask once for 128 lanes (`Adds::step`).
const _: () = assert!(NEURONS == 64 || NEURONS == 128 || NEURONS == COLS / 2);
/// Bytes of a pair's row as kept here.
const WIDTH: usize = 2 * NEURONS;
/// Neurons of a half that the sums hold, and lanes of a sum.
const KEPT_NEURONS: usize = if FACTS { COLS / 2 } else { NEURONS };
const LANES: usize = 2 * KEPT_NEURONS;

/// What the pawn pairs add to one perspective: `Extra` for the lanes they feed.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part(pub(crate) [i16; LANES]);

impl Part {
    pub(crate) const ZERO: Part = Part([0; LANES]);
    pub(crate) const LANES: usize = LANES;

    /// Where the lanes from `o` on, none of them a relation's, lie in here, if they do.
    #[inline(always)]
    pub(super) const fn at(o: usize) -> Option<usize> {
        if cfg!(target_arch = "x86_64") {
            if o >= RIGHT && o < RIGHT + LANES { Some(o - RIGHT) } else { None }
        } else if o % (H / 2) >= RIGHT && o % (H / 2) < RIGHT + KEPT_NEURONS {
            Some(o / (H / 2) * KEPT_NEURONS + o % (H / 2) - RIGHT)
        } else {
            None
        }
    }
}

/// Pawns of both sides, by colour.
pub(crate) type Pawns = [u64; 2];
#[inline(always)]
pub(crate) fn pawns(b: &BoardBB) -> Pawns {
    [0, 1].map(|c| b.pieces[c][crate::PieceType::Pawn as usize])
}
/// A pawn is a number: its square less 8, and 48 more for the other side's.
pub(super) const PAWNS: usize = 96;
/// Pairs that 16 pawns can form.
const MOST: usize = 120;

/// Whether pawns `a` < `b` make a pair of the set `near` or, with `all`, `files`.
pub(super) const fn counts(a: usize, b: usize, all: bool) -> bool {
    let (ra, rb) = (a % 48 / 8, b % 48 / 8);
    let files = (a % 8).abs_diff(b % 8);
    if files > 1 || a % 48 == b % 48 {
        return false;
    }
    if a / 48 == b / 48 {
        all || files == 0 || ra.abs_diff(rb) <= 2
    } else {
        // `a` is one of our own, which go up.
        all || rb > ra
    }
}
const fn count(all: bool) -> usize {
    let (mut n, mut a) = (0, 0);
    while a < PAWNS {
        let mut b = a + 1;
        while b < PAWNS {
            n += counts(a, b, all) as usize;
            b += 1;
        }
        a += 1;
    }
    n
}
/// Pairs of the sets `near` and `files`.
pub(super) const PAIRS: [usize; 2] = [count(false), count(true)];

/// The pairs of a set, in the order of the file: ascending by the smaller of the two pawns, then by the other.
pub(super) fn numbered(all: bool) -> Vec<(usize, usize)> {
    (0..PAWNS).flat_map(|a| (a + 1..PAWNS).filter(move |&b| counts(a, b, all)).map(move |b| (a, b))).collect()
}

/// The set of a file with `rows` rows behind those of the relations: 0 `near`, 1 `files`.
pub(super) const fn set_of(rows: usize) -> Option<usize> {
    if rows == PAIRS[0] {
        Some(0)
    } else if rows == PAIRS[1] {
        Some(1)
    } else {
        None
    }
}

/// Where the rows are kept: for the smaller pawn of a pair, 18 places for the other one of its own colour and, if it is one
/// of our own, 33 for the enemy's; most of them empty. Worked out, not looked up: a table of the numbers was hardly ever
/// near, and a new structure waited for it pawn by pawn.
pub(super) const PLACES: usize = 48 * 51 + 48 * 18;
/// The place of two pawns of one colour, `a` and `b` their squares less 8 in either order.
#[inline(always)]
pub(super) const fn place_same(a: usize, b: usize, own: bool) -> usize {
    let (lo, d) = if a < b { (a, b - a + 1) } else { (b, a - b + 1) };
    // Ranks apart and files apart, -1 to 1.
    (if own { lo * 51 } else { 48 * 51 + lo * 18 }) + (d >> 3) * 3 + (d & 7)
}
/// Of one of our own at `a` and an enemy one at `b`.
#[inline(always)]
pub(super) const fn place_cross(a: usize, b: usize) -> usize {
    let d = b + 41 - a;
    a * 51 + 18 + (d >> 3) * 3 + (d & 7)
}
/// Of pair `a` < `b`.
pub(super) const fn place_of(a: usize, b: usize) -> usize {
    if a < 48 && b >= 48 { place_cross(a, b - 48) } else { place_same(a % 48, b % 48, a < 48) }
}

/// The squares with which a pawn of colour `c` on `s` makes pairs: for pawns of its own colour, or of the other (`cross`).
#[inline(always)]
pub(super) const fn partners(s: usize, c: usize, cross: bool, all: bool) -> u64 {
    let (file, r) = (0x0101_0101_0101_0101u64 << (s & 7), s & 56);
    let beside = (file & super::NOT_A) >> 1 | (file & super::NOT_H) << 1;
    if all {
        file | beside
    } else if !cross {
        // At most two ranks apart.
        file | beside & ((0xFF_FFFF_FFFFu128 << r) >> 16) as u64
    } else if c == 0 {
        (file | beside) & (!0 << 8) << r
    } else {
        (file | beside) & !(!0 << r)
    }
}

/// Start loading `N` bytes, on x86 past the L2 cache: these lines are used once or twice, and with a normal hint they
/// pushed out what the next nodes need (1% of the time on a server with 256 KB of L2). A hint.
#[inline(always)]
fn request<const N: usize>(p: *const u8) {
    #[cfg(target_arch = "x86_64")]
    for i in 0..N / 64 {
        // SAFETY: a hint.
        unsafe { std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_NTA }>(p.wrapping_add(64 * i) as *const i8) };
    }
    #[cfg(not(target_arch = "x86_64"))]
    for i in 0..N.div_ceil(128) {
        crate::tt::prefetch_line(unsafe { &*p.wrapping_add(128 * i) });
    }
}

/// Rows to subtract and to add, as the bytes they start at.
struct Lists {
    /// By side; first those to subtract.
    row: [[[u32; MOST]; 2]; 2],
    n: [usize; 2],
    /// The same of the facts of files.
    fact: [[[u32; FILES]; 2]; 2],
    facts: [usize; 2],
}
impl Lists {
    const EMPTY: Lists = Lists { row: [[[0; MOST]; 2]; 2], n: [0; 2], fact: [[[0; FILES]; 2]; 2], facts: [0; 2] };
}

#[derive(Clone)]
pub(crate) struct Pairs {
    /// The rows by `place_of`, `WIDTH` bytes each, for the lanes of a `Part` in order, each at its `place`.
    w: HugeBuf<Line>,
    /// Whether the set is `files`.
    files: bool,
    /// Rows of the facts of files, `COLS` bytes each, zero on the pairs' columns (`FACTS`).
    facts: HugeBuf<Line>,
}

impl Pairs {
    /// `b`: the file's bytes behind the rows before, `pairs` rows of pairs and perhaps the facts of files. `slot(q)`: the place of the file's pair `q` of neurons in the
    /// engine's order.
    pub(super) fn from_bytes(b: &[u8], pairs: usize, slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        let (b, facts) = b.split_at(pairs * COLS);
        let files = set_of(b.len() / COLS).ok_or("pawn pairs: not as many rows as any set has")? == 1;
        let pairs = numbered(files);
        assert_eq!(pairs.len() * COLS, b.len());
        if b.iter().chain(facts).any(|&x| x as i8 == i8::MIN) {
            return Err("pawn pairs: a value beyond -127 to 127".into());
        }
        // Where each byte of a file's row goes: the second quarter of the neurons, then the fourth. None: nowhere.
        let mut to = [None; COLS];
        for (j, to) in to.iter_mut().enumerate() {
            let l = lane(j / (COLS / 2) * (H / 2) + slot(COLS / 2 + j % (COLS / 2)));
            if Extra::at(l).is_some() {
                return Err("the neuron order takes a column of the pawn pairs out of its half's second".into());
            }
            *to = Part::at(l);
        }
        if super::slow::ON {
            super::slow::load(&to);
        }
        // SAFETY: all-zero is valid.
        let mut kept = unsafe { HugeBuf::<Line>::zeroed(if FACTS { FILES * COLS / 64 } else { 0 }) };
        kept.iter_mut().for_each(|l| (0..64).for_each(|i| l.0[i] = if WORDS && i % 2 == 0 { 0x80 } else { 0 }));
        for (to_row, src) in kept.chunks_exact_mut(COLS / 64).zip(facts.chunks_exact(COLS)) {
            for (j, (&x, to)) in src.iter().zip(&to).enumerate() {
                let p = place(to.unwrap());
                if x != 0 && j % (COLS / 2) < NEURONS {
                    return Err("facts of files: a value in a column of the pawn pairs".into());
                }
                to_row[p / 64].0[p % 64] = x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
            }
        }
        // Of the pairs' rows only the lanes they feed.
        let to = to.map(|l| match l {
            Some(l) if l / KEPT_NEURONS * KEPT_NEURONS + NEURONS > l && !cfg!(target_arch = "x86_64") => Some(place(l / KEPT_NEURONS * NEURONS + l % KEPT_NEURONS)),
            Some(l) if l < WIDTH && cfg!(target_arch = "x86_64") => Some(place(l)),
            _ => None,
        });
        // SAFETY: all-zero is valid.
        let mut w = unsafe { crate::nnue::head::hot_table::<Line>(PLACES * WIDTH / 64) };
        // SAFETY: as many bytes were allocated.
        let bytes = unsafe { std::slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u8, PLACES * WIDTH) };
        for (src, &(x, y)) in b.chunks_exact(COLS).zip(&pairs) {
            let dst = &mut bytes[place_of(x, y) * WIDTH..][..WIDTH];
            for (&x, &p) in src.iter().zip(&to) {
                match p {
                    Some(p) => dst[p] = x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 },
                    None if x == 0 => (),
                    None => return Err("pawn pairs: a value in a column that the header says is unused".into()),
                }
            }
        }
        Ok(Pairs { w, files, facts: kept })
    }

    /// The pairs that go and come when the pawns `before` become those of `after`, into `l`, their rows on the way from
    /// memory; each side's squares mirrored by its `flips` (0 or 7).
    fn find(&self, before: &Pawns, after: &Pawns, flips: [u8; 2], l: &mut Lists) {
        let turn = [flips[0] as usize, flips[1] as usize ^ 56];
        let w = self.w.as_ptr() as *const u8;
        let mut now = *before;
        let list = &mut l.row;
        // A pair counts for both sides or for neither, so it is looked for once.
        let mut pairs = |now: &Pawns, c: usize, s: usize, list_of: usize, mut n: usize| {
            let me = [0, 1].map(|side| (s ^ turn[side]) - 8);
            for (d, pawns) in now.iter().enumerate() {
                let mut m = pawns & partners(s, c, c != d, self.files);
                while m != 0 {
                    let t = m.trailing_zeros() as usize;
                    m &= m - 1;
                    for side in 0..2 {
                        let (a, b) = (me[side], (t ^ turn[side]) - 8);
                        let at = WIDTH * if c == d { place_same(a, b, c == side) } else if c == side { place_cross(a, b) } else { place_cross(b, a) };
                        request::<WIDTH>(w.wrapping_add(at));
                        list[side][list_of][n] = at as u32;
                    }
                    n += 1;
                }
            }
            n
        };
        let (mut gone, mut came) = (0, 0);
        for c in 0..2 {
            let mut m = before[c] & !after[c];
            while m != 0 {
                now[c] ^= m & m.wrapping_neg();
                gone = pairs(&now, c, m.trailing_zeros() as usize, 0, gone);
                m &= m - 1;
            }
        }
        for c in 0..2 {
            let mut m = after[c] & !before[c];
            while m != 0 {
                came = pairs(&now, c, m.trailing_zeros() as usize, 1, came);
                now[c] |= m & m.wrapping_neg();
                m &= m - 1;
            }
        }
        l.n = [gone, came];
        if FACTS {
            let (was, is) = (pawn_facts(before[0], before[1]), pawn_facts(after[0], after[1]));
            let none = *before == [0; 2];
            l.facts = [0; 2];
            for w in 0..2 {
                // An entry made from nothing has no rows at all, not even those of files without pawns.
                let was = if none { 0 } else { was[w] };
                for (of, mut x) in [(0, was & !is[w]), (1, is[w] & !was)] {
                    while x != 0 {
                        let i = x.trailing_zeros() as usize;
                        x &= x - 1;
                        for side in 0..2 {
                            l.fact[side][of][l.facts[of]] = (pawn_row(side, flips[side] != 0, w, i) * COLS) as u32;
                        }
                        l.facts[of] += 1;
                    }
                }
            }
        }
    }

    /// `dst = src` with the changes of `l`, for both sides.
    ///
    /// # Safety
    /// Both must be valid; they may be the same. `find` filled `l`.
    unsafe fn add(&self, src: *const [Part; 2], dst: *mut [Part; 2], l: &Lists) {
        for (side, [subs, adds]) in l.row.iter().enumerate() {
            // SAFETY: per the caller, whose `find` wrote as many of each; rows of `WIDTH` bytes.
            unsafe {
                let found = Found { subs: &subs[..l.n[0]], adds: &adds[..l.n[1]] };
                let (w, src, dst) = (self.w.as_ptr() as *const u8, (src as *const i16).add(side * LANES), (dst as *mut i16).add(side * LANES));
                if !FACTS {
                    sum::<WIDTH>(w, src, dst, found);
                    continue;
                }
                let [subs, adds] = &l.fact[side];
                sum::<COLS>(self.facts.as_ptr() as *const u8, src, dst, Found { subs: &subs[..l.facts[0]], adds: &adds[..l.facts[1]] });
                if cfg!(target_arch = "x86_64") {
                    sum::<WIDTH>(w, dst, dst, found);
                } else {
                    // The two halves are apart.
                    sum::<NEURONS>(w, dst, dst, found);
                    sum::<NEURONS>(w.add(NEURONS), dst.add(KEPT_NEURONS), dst.add(KEPT_NEURONS), found);
                }
            }
        }
    }

    /// The numbers of the pairs of `b`, from the tables that updates use.
    #[cfg(test)]
    pub(crate) fn rows_of(&self, b: &crate::Board, persp: usize, flip: u8) -> Vec<usize> {
        let turn = flip as usize ^ if persp == 1 { 56 } else { 0 };
        let p = pawns(&b.bb);
        let on: Vec<(usize, usize)> = (0..128).filter(|x| p[x / 64] >> (x % 64) & 1 == 1).map(|x| (x / 64, x % 64)).collect();
        let code = |(c, s): (usize, usize)| (s ^ turn) - 8 + if c == persp { 0 } else { 48 };
        let all = numbered(self.files);
        let mut v = Vec::new();
        for (i, &x) in on.iter().enumerate() {
            for &y in on[..i].iter().filter(|y| partners(x.1, x.0, x.0 != y.0, self.files) >> y.1 & 1 == 1) {
                let (x, y) = (code(x), code(y));
                v.push(all.iter().position(|p| *p == (x.min(y), x.max(y))).unwrap());
            }
        }
        v
    }
}

/// A pawn structure and the mirroring of the two sides. All zeros: no pawns.
#[derive(Clone, Copy, PartialEq)]
#[repr(C, align(32))]
struct Key {
    pawns: Pawns,
    flips: [u8; 2],
}
/// Structures kept: 8 MB. In the bench positions 10% of the evaluations meet a new one, 13% with 1,024.
const KEPT: usize = 4096;
/// How many of the structures used last are looked at for a start: the best of 16 is 5.9 rows away on average, the last
/// one 8.2.
const RECENT: usize = 16;
const GONE: usize = usize::MAX;

/// The sums of the pawn structures seen lately.
pub(crate) struct Cache {
    /// By entry, its structure: apart from the sums, so that looking for one reads a few lines that stay near. In a huge page,
    /// like all tables that are read at random: on virtual servers the small ones cost time.
    keys: HugeBuf<Key>,
    /// The sums of its pairs, by side. Both are empty for a net without pawn pairs.
    sums: HugeBuf<[Part; 2]>,
    /// The structures used last, each change in the place of the oldest, and their entries (`GONE` once they hold others).
    recent: [(Key, usize); RECENT],
    next: usize,
    /// The rows that make the sums of the last structure asked for from those of entry `from` (none: from nothing), if
    /// it was a new one: `sums` adds them.
    lists: Box<Lists>,
    from: Option<usize>,
    open: bool,
}

impl Clone for Cache {
    /// Empty: it fills up again soon.
    fn clone(&self) -> Self {
        Cache::new(!self.keys.is_empty())
    }
}

impl Cache {
    pub(crate) fn new(used: bool) -> Self {
        // With facts of files a structure without pawns has rows too, so an unused entry must not look like one.
        let (n, none) = (if used { KEPT } else { 0 }, Key { pawns: [0; 2], flips: [if FACTS { 255 } else { 0 }; 2] });
        // SAFETY: all-zero is valid, and right for a structure without pawns.
        let mut keys: HugeBuf<Key> = unsafe { if used { crate::nnue::head::hot_table(n) } else { HugeBuf::zeroed(0) } };
        if FACTS {
            keys.fill(none);
        }
        // SAFETY: as above.
        Cache { keys, sums: unsafe { HugeBuf::zeroed(n) }, recent: [(none, 0); RECENT], next: 0, lists: Box::new(Lists::EMPTY), from: None, open: false }
    }

    /// Starts to load both sides' sums for the pawns `p`, the squares of each side mirrored by its `flips` (0 or 7), or
    /// what makes them if they are new. `sums` gives them; the relations are found between the two, while this is on its
    /// way from memory.
    #[inline(always)]
    pub(crate) fn request(&mut self, rows: &Pairs, p: &Pawns, flips: [u8; 2]) {
        let key = Key { pawns: *p, flips };
        if self.recent[self.next].0 != key {
            self.other(rows, key);
        }
    }

    /// The sums last requested. They stay as they are until the next request.
    #[inline(always)]
    pub(crate) fn sums(&mut self, rows: &Pairs) -> [*const Part; 2] {
        if self.open {
            self.add(rows);
        }
        let sums = &self.sums[self.recent[self.next].1] as *const [Part; 2] as *const Part;
        [sums, sums.wrapping_add(1)]
    }

    #[inline(never)]
    fn add(&mut self, rows: &Pairs) {
        crate::cold_path();
        const NONE: [Part; 2] = [Part::ZERO; 2];
        self.open = false;
        let to = &mut self.sums[self.recent[self.next].1] as *mut [Part; 2];
        // SAFETY: both are entries of the table, or the one read is the constant; they may be the same.
        unsafe { rows.add(self.from.map_or(&NONE as *const _, |i| (self.sums.as_ptr()).add(i)), to, &self.lists) };
    }

    /// Makes `key`, which is not that of the last call, the structure used last.
    #[inline(never)]
    fn other(&mut self, rows: &Pairs, key: Key) {
        let p = &key.pawns;
        let hash = p[0].wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ p[1].wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(29);
        let hash = hash.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        let at = ((hash >> 48) as usize ^ (key.flips[0] as usize & 1 | key.flips[1] as usize & 2) << 10) % KEPT;
        // Finding the relations comes first, long enough to hide these loads.
        let sums = &self.sums[at] as *const _ as *const u8;
        // Both sides', of two bytes a lane.
        for i in 0..4 {
            request::<LANES>(sums.wrapping_add(i * LANES));
        }
        if self.keys[at] != key {
            self.work_out(rows, key, at);
        }
        self.next = (self.next + 1) % RECENT;
        self.recent[self.next] = (key, at);
    }

    /// Lists what makes entry `at` from the most similar of the structures used last, if it has fewer pawns elsewhere than
    /// there are pawns.
    #[cold]
    #[inline(never)]
    fn work_out(&mut self, rows: &Pairs, key: Key, at: usize) {
        let p = &key.pawns;
        let changes = |old: &Pawns| (old[0] ^ p[0]).count_ones() + (old[1] ^ p[1]).count_ones();
        let (mut from, mut before, mut least) = (None, [0; 2], changes(&[0; 2]));
        for (old, i) in &self.recent {
            let n = changes(&old.pawns);
            if n < least && old.flips == key.flips && *i != GONE {
                (from, before, least) = (Some(*i), old.pawns, n);
            }
        }
        // Entry `at` is about to hold another.
        for (_, i) in &mut self.recent {
            if *i == at {
                *i = GONE;
            }
        }
        rows.find(&before, p, key.flips, &mut self.lists);
        (self.from, self.open, self.keys[at]) = (from, true, key);
    }
}

/// Both perspectives' sums for `b`, not from updates.
#[cfg(test)]
pub(crate) fn from_scratch(rows: Option<&Pairs>, b: &crate::Board) -> [Part; 2] {
    let mut out = [Part::ZERO; 2];
    if let Some(rows) = rows {
        let flips = [0, 1].map(|p| if b.bb.pieces[p][5].trailing_zeros() & 7 >= 4 { 7 } else { 0 });
        let mut l = Lists::EMPTY;
        rows.find(&[0; 2], &pawns(&b.bb), flips, &mut l);
        // SAFETY: two valid pairs of sums.
        unsafe { rows.add(&[Part::ZERO; 2], &mut out, &l) };
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{check, random_file, seal};
    use super::super::Adds;
    use super::*;
    use crate::nnue::Network;
    use crate::tt::splitmix64;
    use crate::{Board, Color};
    use std::sync::Arc;

    /// Rows by a definition of its own: a list of all pawns, own first, a2 to h7, and of its pairs in order.
    fn listed(files: bool) -> Vec<[(bool, i32, i32); 2]> {
        let pawns: Vec<_> = [true, false].into_iter().flat_map(|own| (1..7).flat_map(move |r| (0..8).map(move |f| (own, r as i32, f as i32)))).collect();
        let mut v = Vec::new();
        for (i, a) in pawns.iter().enumerate() {
            v.extend(pawns[i + 1..].iter().filter(|b| {
                let (up, side) = (b.1 - a.1, (b.2 - a.2).abs());
                let same = a.0 == b.0;
                side <= 1 && (up, side) != (0, 0) && (files || same && (side == 0 || up.abs() < 3) || !same && up > 0)
            }).map(|b| [*a, *b]));
        }
        v
    }

    /// For each pawn (its code in `rel`, colour * 8, and square): by square, the pairs it can make there.
    pub(crate) fn by_pawn(rows: usize) -> Vec<(usize, usize, Vec<Vec<usize>>)> {
        let all = listed(set_of(rows).unwrap() == 1);
        let mut out = Vec::new();
        for (own, a) in [true, false].into_iter().flat_map(|own| (8..56).map(move |a| (own, a))) {
            let me = (own, a as i32 / 8, a as i32 % 8);
            let mut near = vec![Vec::new(); 64];
            for (r, p) in all.iter().enumerate().filter(|(_, p)| p.contains(&me)) {
                let other = if p[0] == me { p[1] } else { p[0] };
                near[(other.1 * 8 + other.2) as usize].push(r);
            }
            near.retain(|v| !v.is_empty());
            out.push((if own { 0 } else { 8 }, a, near));
        }
        out
    }

    /// The rows of `board` by looking at every pair.
    pub(crate) fn defined(board: &Board, persp: Color, files: bool) -> Vec<usize> {
        let mirror = board.king_square(persp).unwrap() % 8 >= 4;
        let mut on = Vec::new();
        for s in 0..64u8 {
            if let Some(p) = board.squares[s as usize].filter(|p| p.kind == crate::PieceType::Pawn) {
                let (r, f) = ((s / 8) as i32, (s % 8) as i32);
                on.push((p.color == persp, if persp == Color::White { r } else { 7 - r }, if mirror { 7 - f } else { f }));
            }
        }
        listed(files).iter().enumerate().filter(|(_, [a, b])| on.contains(a) && on.contains(b)).map(|(i, _)| i).collect()
    }

    /// The embedded net with pseudo-random rows for relations (up to 9), with `through` also for triples through one blocker,
    /// and for pawn pairs (up to `most`), as one file.
    pub(crate) fn net_file(files: bool, most: i64, through: bool) -> Vec<u8> {
        let net = crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0;
        let mut rows = random_file(net, 9, through);
        let before = (rows.len() - HEADER) / COLS;
        let mut x = 77;
        rows.extend((0..PAIRS[files as usize] * COLS).map(|i| if i % (COLS / 2) < NEURONS { ((splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i8 as u8 } else { 0 }));
        rows[5] |= crate::rel::EMBEDDED_NARROW & 15;
        let more = if FACTS { FILES } else { 0 };
        rows.extend((0..more * COLS).map(|i| if i % (COLS / 2) < NEURONS { 0 } else { ((splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i8 as u8 }));
        rows[8..12].copy_from_slice(&((before + PAIRS[files as usize] + more) as u32).to_le_bytes());
        seal(&mut rows, net);
        [net, &rows].concat()
    }

    /// For comparing with the trainer (scripts/diag/pawn-pairs/agree.py): 2,000 positions from random games that start
    /// at the bench positions, and this engine's evaluations.
    #[test]
    #[ignore = "a tool: PAIRS_NET names the file"]
    fn agreement() {
        let net = Arc::new(Network::from_bytes(&std::fs::read(std::env::var("PAIRS_NET").unwrap()).unwrap()).unwrap());
        let (mut seed, mut left, mut moves) = (3, 2000, Vec::new());
        for fen in crate::uci::BENCH_FENS.iter().cycle() {
            let mut b = Board::new();
            b.set_fen(fen);
            b.attach_nnue(Some(net.clone()));
            for _ in 0..splitmix64(&mut seed) % 30 {
                b.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                b.make_move(moves[(splitmix64(&mut seed) >> 1) as usize % moves.len()]);
            }
            println!("EVAL {} | {}", crate::tune::board_to_fen(&b), b.nnue.as_ref().unwrap().evaluate_board(&b));
            left -= 1;
            if left == 0 {
                break;
            }
        }
    }

    #[test]
    fn numbers() {
        assert_eq!((PAIRS, set_of(0), set_of(906), set_of(1488)), ([906, 1488], None, Some(0), Some(1)));
        for files in [false, true] {
            assert_eq!(listed(files).len(), PAIRS[files as usize]);
        }
    }

    /// The arithmetic that updates use against `counts`, and no two pairs in one place.
    #[test]
    fn places_and_partners() {
        for all in [false, true] {
            let mut seen = vec![false; PLACES];
            for (a, b) in numbered(all) {
                assert!(!std::mem::replace(&mut seen[place_of(a, b)], true), "{a} {b}");
            }
            for s in 8..56usize {
                for t in (8..56usize).filter(|&t| t != s) {
                    for c in 0..2 {
                        assert_eq!(partners(s, c, false, all) >> t & 1 == 1, counts(s.min(t) - 8, s.max(t) - 8, all), "{s} {t}");
                        // As White sees them: its pawn is the smaller number.
                        let (white, black) = if c == 0 { (s, t) } else { (t, s) };
                        assert_eq!(partners(s, c, true, all) >> t & 1 == 1, counts(white - 8, black - 8 + 48, all), "{s} {t} {c}");
                    }
                }
            }
        }
    }

    #[test]
    fn fixture() {
        for line in include_str!("../../scripts/diag/pawn-pairs/fixture.txt").lines() {
            let parts: Vec<&str> = line.split('|').collect();
            let mut board = Board::new();
            board.set_fen(parts[0]);
            for (part, persp) in [(1, board.side_to_move), (2, board.side_to_move.opposite())] {
                for files in [false, true] {
                    let want: Vec<usize> = parts[part + 2 * files as usize].split_whitespace().map(|x| x.parse().unwrap()).collect();
                    assert_eq!(defined(&board, persp, files), want, "{line}");
                }
            }
        }
    }

    /// The sums the cache gives over random games against those by the definition, and evaluations against fresh ones.
    #[test]
    fn updates_match_the_definition() {
        if super::super::hot::HAVE {
            return; // No file holds both kinds of rows yet.
        }
        for files in [false, true] {
            // Rows of up to 127 for the sums; with small ones the evaluations stay below their limit.
            for most in [127, 3] {
                // Both sets with rows through a blocker and without.
                games(files, most, files == (most == 3));
            }
        }
    }

    fn games(files: bool, most: i64, through: bool) {
        let file = net_file(files, most, through);
        let count = PAIRS[files as usize];
        let net = Arc::new(Network::from_bytes(&file).unwrap());
        let pairs = net.pairs().expect("pawn pairs");
        // The pairs' rows, and behind them those of the facts of files, if this build has them.
        let rows = &file[file.len() - (count + if FACTS { FILES } else { 0 }) * COLS..];
        // Weights of row `r` by lane: those of the file at the neurons that relations do not feed, else 0.
        let weights = |r: usize| {
            let mut v = [0i16; H];
            for n in (0..H).filter(|n| n % (H / 2) >= H / 4) {
                v[lane(n)] = rows[r * COLS + n / (H / 2) * (H / 4) + n % (H / 4)] as i8 as i16;
            }
            v
        };
        let mut seed = 5;
        let mut random = |n: usize| (splitmix64(&mut seed) >> 1) as usize % n;
        // En passant, promotions, castling, pairs, kings that crossed the middle.
        let mut seen = [0usize; 5];
        let mut moves = Vec::new();
        for game in 0..36 {
            let mut board = Board::new();
            board.set_fen(
                [
                    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                    "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1",
                    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                    "4k3/2p1p1p1/8/1P1P1P2/1p1p1p2/8/2P1P1P1/4K3 w - - 0 1",
                    "3k4/pp5p/8/8/8/8/PP5P/4K3 w - - 0 1",
                    "3k4/7p/8/8/8/8/P7/R3K3 w - - 0 1",
                ][game % 6],
            );
            board.attach_nnue(Some(net.clone()));
            let mut undo = Vec::new();
            for ply in 0..150 {
                board.generate_legal_moves(false, &mut moves);
                if !undo.is_empty() && (moves.is_empty() || random(6) == 0) {
                    let (mv, u) = undo.pop().unwrap();
                    board.undo_move(mv, u);
                } else if moves.is_empty() {
                    break;
                } else {
                    let mut mv = moves[random(moves.len())];
                    if random(2) == 0 {
                        mv = moves.iter().copied().find(|m| m.is_en_passant() || m.is_castle()).unwrap_or(mv);
                    }
                    let king = board.squares[mv.from() as usize].unwrap().kind == crate::PieceType::King;
                    for (n, is) in [mv.is_en_passant(), mv.promotion().is_some(), mv.is_castle(), king && (mv.from() % 8 >= 4) != (mv.to() % 8 >= 4)].into_iter().enumerate() {
                        seen[n] += is as usize;
                    }
                    let u = board.make_move(mv);
                    undo.push((mv, u));
                }
                match random(4) {
                    // Not evaluated: later updates go over several plies.
                    0 | 1 => continue,
                    2 => {
                        check(&net, &board);
                    }
                    _ => {}
                }
                let mut want = [[0i16; H]; 2];
                for (want, persp) in want.iter_mut().zip([Color::White, Color::Black]) {
                    let facts = if FACTS { super::super::tests::files_by_walking(&board, persp as usize) } else { Vec::new() };
                    for r in defined(&board, persp, files).into_iter().chain(facts.into_iter().map(|r| count + r)) {
                        seen[4] += 1;
                        want.iter_mut().zip(weights(r)).for_each(|(v, x)| *v = v.wrapping_add(x));
                    }
                }
                let flips = [Color::White, Color::Black].map(|c| if board.king_square(c).unwrap() % 8 >= 4 { 7 } else { 0 });
                let now = pawns(&board.bb);
                let state = board.nnue.as_ref().unwrap();
                state.evaluate_board(&board);
                let got = {
                    let mut cache = state.pairs.borrow_mut();
                    cache.request(pairs, &now, flips);
                    cache.sums(pairs)
                };
                let fresh = from_scratch(Some(pairs), &board);
                for p in 0..2 {
                    // SAFETY: entries of the table, not changed since.
                    let got = unsafe { &*got[p] };
                    let all = Adds::of(&Extra::ZERO, got).plus(&[0; H]);
                    assert!(all == want[p] && fresh[p].0 == got.0, "files {files}, game {game}, ply {ply}, side {p}");
                }
                check(&net, &board);
            }
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }
}
