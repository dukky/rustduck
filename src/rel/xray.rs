//! Inputs through one blocker (nets trained with `--rel full --xray`, docs/xray-inputs.md): one feature per triple
//! (S, B, T) where S is a bishop, rook or queen, B the first piece it meets on a ray and T the next piece behind B. So
//! pins, skewers, discovered attacks and batteries. By S's colour and kind, B's colour and kind, T's colour and kind
//! (kings included, unlike in the relations) and B's square. The rows follow the relation rows in the same file and add
//! to the same columns, or only to the first of them (`NEURONS`); a file without them leaves all of this unused.
//!
//! On all of these columns their rows lie behind the relations' and go through the same pass over the sums. On fewer they
//! have a table and a pass of their own, over the same sums.
//!
//! What a slider reaches once its first blockers are gone is one more lookup from its attack set, which the relations
//! keep, and is kept beside it (`Seen::ext`). Its triples can only differ between two positions if it stands on a
//! changed square, or one of the squares it reached that way changed: otherwise both rays are as they were up to the
//! second piece, and nothing is looked up.

use super::{copy_untouched, in_steps, place, prefetch, sum, Extra, Found, Line, Lists, Rows, Seen, COLS, EMBEDDED_NARROW, HAS, ROOM, STEP, WORDS};
use crate::bitboard::BoardBB;
use crate::hugemem::HugeBuf;
use crate::nnue::head::lane;
use crate::nnue::H;
#[cfg(not(target_feature = "avx2"))]
use crate::bitboard::{bishop_attacks, rook_attacks};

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

/// What the slider on a square reaches once its first blockers are gone; anything for other squares.
pub(super) type Reach = [u64; if ON { 64 } else { 0 }];
pub(super) const NONE: Reach = [0; if ON { 64 } else { 0 }];

/// By code (`Codes`) and perspective: the byte in the rows that a slider, a blocker or a target of this code adds.
const PARTS: [[[u32; 2]; 16]; 3] = {
    let mut t = [[[0; 2]; 16]; 3];
    let mut i = 0;
    while i < 32 {
        let (code, p) = (i / 2, i % 2);
        // Black sees the other colour.
        let (c, k) = ((code >> 3) ^ p, code & 7);
        if k < 6 {
            let width = 64 * WIDTH as u32;
            if k >= 2 && k < 5 {
                t[0][code][p] = (c * 3 + k - 2) as u32 * 144 * width;
            }
            t[1][code][p] = (c * 6 + k) as u32 * 12 * width;
            t[2][code][p] = (c * 6 + k) as u32 * width;
        }
        i += 1;
    }
    t
};

#[inline(always)]
fn attacks(s: usize, code: u8, occ: u64) -> u64 {
    // 1 for bishops, 2 rooks, 3 queens; anything for other codes, which also come here.
    let slides = (code as usize).wrapping_sub(1) & 3;
    #[cfg(target_feature = "avx2")]
    return crate::bitboard::slider_attacks(s, slides, occ);
    #[cfg(not(target_feature = "avx2"))]
    return if slides & 1 != 0 { bishop_attacks(s, occ) } else { 0 } | if slides & 2 != 0 { rook_attacks(s, occ) } else { 0 };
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

/// The lists of the triples if they have a pass of their own, by perspective; first the rows to subtract.
pub(super) struct Narrow {
    row: [[u32; if ON && !JOINED { ROOM } else { 0 }]; 2],
    gone: usize,
    n: usize,
}

impl Narrow {
    pub(super) const EMPTY: Narrow = Narrow { row: [[0; if ON && !JOINED { ROOM } else { 0 }]; 2], gone: 0, n: 0 };

    /// # Safety
    /// `to` is a valid sum, and `diff` filled the lists with rows of `x`.
    #[inline(always)]
    pub(super) unsafe fn apply(&self, x: &Triples, p: usize, to: *mut Extra) {
        let (Triples::Narrow(w), true) = (x, self.n > 0) else { return };
        let (subs, adds) = self.row[p][..self.n].split_at(self.gone);
        // SAFETY: per the caller.
        unsafe { step(w.as_ptr() as *const u8, to, Found { subs, adds }) };
    }
}

/// Notes the sliders of `b` in `s`, before `diff`.
#[inline(always)]
pub(super) fn sliders(b: &BoardBB, s: &mut Seen) {
    s.sliders = (2..5).fold(0, |m, k| m | b.pieces[0][k] | b.pieces[1][k]);
}

/// The triples of `old` that `new` lacks, and the reverse, into the lists that hold the relations' already, or
/// into their own (`JOINED`). `at`: where the two boards differ; `new.att` is filled, `new.ext` is filled here.
#[inline(never)]
pub(super) fn diff(rows: &Rows, x: &Triples, old: &Seen, new: &mut Seen, at: u64, flip: [usize; 2], l: &mut Lists) {
    let ((w, first), steps) = (x.at(rows), in_steps());
    let (row, l_gone, l_n) = if JOINED {
        (l.row.each_mut().map(|r| r.as_mut_ptr()), &mut l.gone, &mut l.n)
    } else {
        (l.through.gone, l.through.n) = (0, 0);
        (l.through.row.each_mut().map(|r| r.as_mut_ptr()), &mut l.through.gone, &mut l.through.n)
    };
    let (olds, news) = (old.sliders, new.sliders);
    // At most eight a slider on either board.
    assert!(ON && *l_gone <= *l_n && *l_n + 8 * (olds.count_ones() + news.count_ones()) as usize <= ROOM);
    // A slider's triples can only have changed if it stands on a changed square or saw one.
    // SAFETY: the builds that come here keep all 64 (`ON`).
    let untouched = unsafe { copy_untouched(&*(&raw const old.ext as *const [u64; 64]), &mut *(&raw mut new.ext as *mut [u64; 64]), at) };
    // Targets that went and that came, by slider. Branches on whether there are any are hard to predict: appended always
    // and counted if so, as the relations' (`differences_plain`).
    let (mut gone, mut came) = (Targets::new(), Targets::new());
    let mut x = (olds | news) & (at | !untouched);
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let on = |board: u64| (board >> s & 1).wrapping_neg();
        let ext = attacks(s, new.codes[s], new.occ & !new.att[s]);
        // The second pieces; of a slider that is not there, none.
        let was = old.ext[s] & !old.att[s] & old.occ & on(olds);
        let is = ext & !new.att[s] & new.occ & on(news);
        new.ext[s] = ext;
        // Triples that stay: nothing changed at the target, the slider or in between.
        let stays = was & is & attacks(s, new.codes[s], at) & !at & on(!at);
        gone.add(was ^ stays, s);
        came.add(is ^ stays, s);
    }
    // SAFETY: there is room in the lists, as asserted.
    unsafe {
        gone.each(|s, t| {
            let rows = numbers(first, old, s, t, flip);
            for p in 0..2 {
                // What goes takes the place of the first relation that came, which moves to the end.
                *row[p].add(*l_n) = *row[p].add(*l_gone);
                *row[p].add(*l_gone) = rows[p];
            }
            *l_gone += 1;
            *l_n += 1;
        });
        came.each(|s, t| {
            let rows = numbers(first, new, s, t, flip);
            for p in 0..2 {
                *row[p].add(*l_n) = rows[p];
                if !JOINED {
                    (0..WIDTH / 64).for_each(|i| crate::tt::prefetch_line(&*w.wrapping_add(rows[p] as usize + 64 * i)));
                } else if steps {
                    prefetch::<0, STEP>(w.wrapping_add(rows[p] as usize));
                } else {
                    prefetch::<0, { COLS / 64 }>(w.wrapping_add(rows[p] as usize));
                }
            }
            *l_n += 1;
        });
    }
}

/// The squares strictly between two on a common rank, file or diagonal. Worked out: a table of 32 KB read at random is dear
/// on a virtual server.
#[inline(always)]
fn between(a: usize, b: usize) -> u64 {
    // By 1 for a common file, 2 for a common rank, and 3 for the diagonal with files and ranks falling together: the step,
    // and the squares of such steps from a1 on.
    const LINES: [(u32, u64); 4] = [(7, 0x0102_0408_1020_4081 | 1), (8, 0x0101_0101_0101_0101), (1, !0), (9, 0x8040_2010_0804_0201)];
    let (low, high) = (a.min(b) as u32 & 63, a.max(b) as u32 & 63);
    let (file, rank) = ((low ^ high) & 7 == 0, (low ^ high) < 8);
    let (step, line) = LINES[if file { 1 } else if rank { 2 } else { (((low & 7) < (high & 7)) as usize) * 3 }];
    // The step that would leave the board is none: the squares below `high` are none then.
    (line << step).wrapping_shl(low) & !(!0 << high)
}

/// Where the rows start, for both sides, of the triple of the slider on `s` and the target on `t`.
#[inline(always)]
fn numbers(first: u32, seen: &Seen, s: usize, t: usize, flip: [usize; 2]) -> [u32; 2] {
    let b = (between(s, t) & seen.occ).trailing_zeros() as usize & 63;
    let part = |k: usize, s: usize| &PARTS[k][seen.codes[s & 63] as usize & 15];
    let (slider, blocker, target) = (part(0, s), part(1, b), part(2, t));
    [0, 1].map(|p| first + slider[p] + blocker[p] + target[p] + ((b ^ flip[p]) * WIDTH) as u32)
}

/// Sets of targets, none empty, each with its slider's square.
struct Targets {
    of: [std::mem::MaybeUninit<(u64, usize)>; 65],
    n: usize,
}

impl Targets {
    #[inline(always)]
    fn new() -> Self {
        Targets { of: [const { std::mem::MaybeUninit::uninit() }; 65], n: 0 }
    }

    #[inline(always)]
    fn add(&mut self, targets: u64, s: usize) {
        // SAFETY: `diff` adds at most one entry for each of 64 squares.
        unsafe { self.of.get_unchecked_mut(self.n) }.write((targets, s));
        self.n += (targets != 0) as usize;
    }

    /// `f(slider, target)` for all.
    #[inline(always)]
    fn each(&mut self, mut f: impl FnMut(usize, usize)) {
        // SAFETY: the first `n` entries were written, and entry `n`, at most the 65th, is written here.
        unsafe {
            self.of.get_unchecked_mut(self.n).write((0, 0));
            let mut e = self.of.as_ptr() as *const (u64, usize);
            let mut left = (*e).0;
            while left != 0 {
                f((*e).1, left.trailing_zeros() as usize);
                left &= left - 1;
                // On to the next slider, without a branch.
                e = e.add((left == 0) as usize);
                left |= (*e).0 & ((left == 0) as u64).wrapping_neg();
            }
        }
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
    fn between_is_that_of_the_table() {
        for a in 0..64usize {
            for b in (0..64usize).filter(|&b| b != a) {
                let (f, r) = ((a % 8).abs_diff(b % 8), (a / 8).abs_diff(b / 8));
                if f == 0 || r == 0 || f == r {
                    assert_eq!(between(a, b), crate::bitboard::BETWEEN[a][b], "{a} {b}");
                }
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
                            let part = |k: usize, c: usize| PARTS[k][c ^ 8 * p][p] as usize;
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
