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
