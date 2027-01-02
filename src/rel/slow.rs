//! All pairs of men as inputs (docs/net-pairs-2027-01-01.md), the slow form: summed from nothing at every evaluation, some 470
//! rows. For games at fixed nodes only, to learn what such inputs could be worth; an engine for play is branch
//! `pair-engine-0101`. What a row stands for and its number are the trainer's (`tools/nnue-trainer/src/allpairs.rs`).
//!
//! The rows follow the relation rows in the net's one file (`make EVALFILE=`; `research/net-pairs/join.py` writes it):
//! `RDAP`, columns of each half (u16), the first of them (u16), rows (u32), the relation rows' checksum (u32), if it is
//! not all rows their ids (u32 each), then a byte a weight. Such a build plays the net it was built with and no other.

use super::pairs::Part;
use super::{COLS, EMBEDDED};
use crate::bitboard::BoardBB;
use crate::hugemem::HugeBuf;
use std::cell::UnsafeCell;
use std::sync::OnceLock;

const MEN: usize = 768;
const IDS: usize = 3 * MEN * (MEN - 1) / 2;
const NONE: u32 = u32::MAX;
const AFTER: &[u8] = super::AFTER;
pub(crate) const ON: bool = !AFTER.is_empty();
const fn int(b: &[u8], at: usize) -> usize {
    b[at] as usize | (b[at + 1] as usize) << 8 | (b[at + 2] as usize) << 16 | (b[at + 3] as usize) << 24
}
/// Columns of each half, the first of them, rows.
const C: usize = if ON { int(AFTER, 4) & 0xFFFF } else { 8 };
const AT: usize = if ON { int(AFTER, 4) >> 16 } else { COLS / 2 };
const N: usize = if ON { int(AFTER, 8) } else { 0 };
const LIST: usize = if N == IDS { 0 } else { 4 * N };
const _: () = assert!(!ON || AFTER[0] == b'R' && AFTER[1] == b'D' && AFTER[2] == b'A' && AFTER[3] == b'P' && AFTER.len() == 16 + LIST + N * 2 * C, "all pairs: not their rows, or cut short");
const _: () = assert!(!ON || int(AFTER, 12) == int(EMBEDDED, 12), "all pairs: of another net");
const _: () = assert!(!ON || AT >= COLS / 2 && AT + C <= COLS && super::pairs::FACTS, "all pairs: on columns that this form does not add to");
/// The checksum of the only rows that go with these.
pub(super) const SUM: u32 = if ON { int(AFTER, 12) as u32 } else { 0 };

pub(super) struct Table {
    w: HugeBuf<[i8; 2 * C]>,
    /// Id -> row, if not all ids have one.
    row: Vec<u32>,
    /// Lane of `Part` that each column adds to.
    to: [usize; 2 * C],
}
static TABLE: OnceLock<Table> = OnceLock::new();

/// `to(j)`: the lane of `Part` of column `j` of a relation row's other half (`pairs::Pairs::from_bytes`).
pub(super) fn load(to: &[Option<usize>; COLS]) {
    TABLE.get_or_init(|| {
        let (ids, rows) = AFTER[16..].split_at(LIST);
        // SAFETY: all-zero is valid.
        let mut w: HugeBuf<[i8; 2 * C]> = unsafe { crate::nnue::head::hot_table(N) };
        for (w, b) in w.iter_mut().zip(rows.chunks_exact(2 * C)) {
            w.iter_mut().zip(b).for_each(|(w, b)| *w = *b as i8);
        }
        let mut row = Vec::new();
        if LIST > 0 {
            row = vec![NONE; IDS];
            ids.chunks_exact(4).enumerate().for_each(|(i, b)| row[int(b, 0)] = i as u32);
        }
        Table { w, row, to: std::array::from_fn(|j| to[j / C * (COLS / 2) + AT - COLS / 2 + j % C].unwrap()) }
    });
}

/// Strictly between two squares of a line, or nothing.
static BETWEEN: [[u64; 64]; 64] = {
    let mut t = [[0u64; 64]; 64];
    let mut i = 0;
    while i < 64 * 64 {
        let (a, b) = (i / 64, i % 64);
        let (df, dr) = ((b % 8) as i32 - (a % 8) as i32, (b / 8) as i32 - (a / 8) as i32);
        if a != b && (df == 0 || dr == 0 || df == dr || df == -dr) {
            let step = 8 * dr.signum() + df.signum();
            let mut s = a as i32 + step;
            while s != b as i32 {
                t[a][b] |= 1 << s;
                s += step;
            }
        }
        i += 1;
    }
    t
};

/// `more` with the pairs of `b` added, both sides' by colour. `flips`: nonzero for a side whose king is on files e-h.
/// The result stays as it is until this thread's next call.
pub(crate) fn add(b: &BoardBB, flips: [u8; 2], more: [*const Part; 2]) -> [*const Part; 2] {
    thread_local! {
        static OUT: UnsafeCell<[Part; 2]> = const { UnsafeCell::new([Part::ZERO; 2]) };
    }
    let t = TABLE.get().expect("all pairs: no net loaded");
    let occ = b.occ_all();
    OUT.with(|out| {
        // SAFETY: this thread's own; nobody keeps a reference between calls.
        let out = unsafe { &mut *out.get() };
        for p in 0..2 {
            let turn = if p == 1 { 56 } else { 0 } ^ if flips[p] != 0 { 7 } else { 0 };
            // Men as this side sees them, by rising number, and where they stand.
            let (mut men, mut n) = ([(0usize, 0usize); 32], 0);
            for c in 0..2 {
                for k in 0..6 {
                    let (mut x, first) = (b.pieces[c ^ p][k], n);
                    while x != 0 {
                        let s = x.trailing_zeros() as usize;
                        x &= x - 1;
                        men[n] = (c * 384 + k * 64 + (s ^ turn), s);
                        n += 1;
                    }
                    men[first..n].sort_unstable();
                }
            }
            let (mut rows, mut m) = ([0u32; 496], 0);
            for i in 0..n {
                let (a, s) = men[i];
                for &(e, f) in &men[i + 1..n] {
                    if a % 384 < 64 && e % 384 < 64 {
                        continue;
                    }
                    let id = 3 * (a * (2 * MEN - 1 - a) / 2 + e - a - 1) + (BETWEEN[s][f] & occ).count_ones().min(2) as usize;
                    let r = if LIST > 0 { t.row[id] } else { id as u32 };
                    if r != NONE {
                        rows[m] = r;
                        m += 1;
                    }
                }
            }
            let mut sum = [0i16; 2 * C];
            for (i, &r) in rows[..m].iter().enumerate() {
                if i + 12 < m {
                    super::prefetch::<0, { (2 * C).div_ceil(64) }>(&t.w[rows[i + 12] as usize] as *const _ as *const u8);
                }
                for (x, y) in sum.iter_mut().zip(&t.w[r as usize]) {
                    *x += *y as i16;
                }
            }
            // SAFETY: the caller's sums are valid for now.
            out[p] = unsafe { *more[p] };
            for (x, &l) in sum.iter().zip(&t.to) {
                // Sums beyond 16 bits stop at the end of them, far beyond what the activation still tells apart.
                out[p].0[l] = out[p].0[l].saturating_add(*x);
            }
        }
        [&out[0] as *const Part, &out[1]]
    })
}

/// Builds with `AP_COUNT` set: how often each pair of men (whatever stands between them, pawn with pawn left out) is active,
/// comes and goes in the updates of a search (evaluations, and plies related early for those above them). A side starts from the last position known below or the last one on this
/// ply, whichever has fewer changes, if its king stands on the same half there; else it is a rebuild. Every 200,000
/// evaluations the file named in the variable `AP_COUNT_FILE` gets: evaluations and rebuilds (u64), then for each pair its
/// changes and its active cases (u32 each), then the same for each attack relation in the order of the file of rows (`file_row`).
pub(crate) const COUNT: bool = option_env!("AP_COUNT").is_some();
pub(crate) struct Counted {
    plies: Vec<[(bool, u8, Vec<u32>); 2]>,
    changed: Vec<u32>,
    active: Vec<u32>,
    evals: u64,
    rebuilt: u64,
}
pub(crate) fn count(b: &BoardBB, flips: [u8; 2], top: usize, known: Option<usize>) {
    static C: std::sync::Mutex<Option<Counted>> = std::sync::Mutex::new(None);
    let mut c = C.lock().unwrap();
    let c = c.get_or_insert_with(|| Counted { plies: Vec::new(), changed: vec![0; IDS / 3 + super::ROWS], active: vec![0; IDS / 3 + super::ROWS], evals: 0, rebuilt: 0 });
    while c.plies.len() <= top {
        c.plies.push(Default::default());
    }
    for p in 0..2 {
        let turn = if p == 1 { 56 } else { 0 } ^ if flips[p] != 0 { 7 } else { 0 };
        let mut men = Vec::with_capacity(32);
        for k in 0..12 {
            let mut x = b.pieces[k / 6 ^ p][k % 6];
            while x != 0 {
                men.push(k * 64 + (x.trailing_zeros() as usize ^ turn));
                x &= x - 1;
            }
        }
        men.sort_unstable();
        let mut now = Vec::with_capacity(496);
        for i in 0..men.len() {
            for j in i + 1..men.len() {
                let (a, e) = (men[i], men[j]);
                if a % 384 >= 64 || e % 384 >= 64 {
                    now.push((a * (2 * MEN - 1 - a) / 2 + e - a - 1) as u32);
                }
            }
        }
        let occ = men.iter().fold(0u64, |o, m| o | 1 << (m & 63));
        let pairs = now.len();
        for &a in &men {
            let (c, k, x, y) = (a / 384, a % 384 / 64, a as i32 % 8, a as i32 % 64 / 8);
            for &v in men.iter().filter(|v| *v % 384 / 64 < 5 && **v != a) {
                let (dx, dy) = (v as i32 % 8 - x, v as i32 % 64 / 8 - y);
                let (ax, ay) = (dx.abs(), dy.abs());
                let hit = match k {
                    0 => ax == 1 && dy == if c == 0 { 1 } else { -1 },
                    1 => ax * ay == 2,
                    2 => ax == ay,
                    3 => ax * ay == 0,
                    4 => ax == ay || ax * ay == 0,
                    _ => ax.max(ay) == 1,
                };
                if hit && BETWEEN[a & 63][v & 63] & occ == 0 {
                    now.push((IDS / 3 + super::file_row(c * 8 + k, a & 63, v / 384 * 8 + v % 384 / 64, v & 63)) as u32);
                }
            }
        }
        now[pairs..].sort_unstable();
        // The pairs are in rising order already: the first man decides, then the second.
        let diff = |old: &[u32]| {
            let (mut i, mut j, mut d) = (0, 0, Vec::new());
            while i < old.len() || j < now.len() {
                match (old.get(i), now.get(j)) {
                    (Some(x), Some(y)) if x == y => (i, j) = (i + 1, j + 1),
                    (Some(x), y) if y.is_none_or(|y| x < y) => { d.push(*x); i += 1 }
                    (_, Some(y)) => { d.push(*y); j += 1 }
                    _ => unreachable!(),
                }
            }
            d
        };
        let from = [known, Some(top)].into_iter().flatten().filter(|&k| c.plies[k][p].0 && c.plies[k][p].1 == flips[p]).map(|k| diff(&c.plies[k][p].2)).min_by_key(|d| d.len());
        match from {
            Some(d) => d.iter().for_each(|&x| c.changed[x as usize] += 1),
            None => c.rebuilt += 1,
        }
        now.iter().for_each(|&x| c.active[x as usize] += 1);
        c.plies[top][p] = (true, flips[p], now);
    }
    c.evals += 1;
    if c.evals % 200_000 == 0 {
        if let Ok(f) = std::env::var("AP_COUNT_FILE") {
            let mut o: Vec<u8> = [c.evals, c.rebuilt].iter().flat_map(|x| x.to_le_bytes()).collect();
            o.extend(c.changed.iter().zip(&c.active).flat_map(|(a, b)| [*a, *b]).flat_map(|x| x.to_le_bytes()));
            std::fs::write(f, o).unwrap();
        }
    }
}
