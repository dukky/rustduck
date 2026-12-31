//! Pawn-pair inputs (`--pawn-pairs SET`, with `--rel full`;
//! docs/pawn-pairs.md): one feature per pair of pawns, of either colour, on the
//! same file or on neighbouring ones. Colours and squares are seen from the
//! perspective, flipped and mirrored like its piece features; the king buckets
//! do not apply. SET:
//!
//! - `near`, 906 pairs: those that can still matter to each other. Of one
//!   colour: on one file, or at most two ranks apart on neighbouring files. Of
//!   both: those that have not passed each other, each ahead of the other.
//! - `files`, 1,488 pairs: all of them.
//!
//! Their rows go to the columns that the relations do not feed, or with
//! `--pawn-pairs-all` to all.
//!
//! A pawn is a number: its square less 8 for an own pawn, 48 more for one of
//! the other side. The pairs (a, b), a < b, of a set are numbered in ascending
//! order of a, then b. The engine's `rel::pairs` does the same.

use super::{attacks::boards, Sample};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

const PAWNS: usize = 96;
/// A pair that does not count.
const NONE: u16 = u16::MAX;
/// 0 = off, 1 = `near`, 2 = `files`.
static SET: AtomicU32 = AtomicU32::new(0);
/// `--pawn-pairs-all`.
static ALL: AtomicBool = AtomicBool::new(false);

pub fn set(set: u32, all: bool) {
    SET.store(set, Relaxed);
    ALL.store(all, Relaxed);
}
pub fn on() -> bool {
    SET.load(Relaxed) > 0
}
/// Whether the rows go to all columns.
pub fn all() -> bool {
    ALL.load(Relaxed)
}

/// Whether pawns `a` < `b` make a pair.
fn counts(a: usize, b: usize, files: bool) -> bool {
    if a % 48 == b % 48 || (a % 8).abs_diff(b % 8) > 1 {
        return false;
    }
    let (ra, rb) = (a % 48 / 8, b % 48 / 8);
    match (a < 48, b < 48) {
        _ if files => true,
        // An own pawn and an enemy one, which must be ahead.
        (true, false) => ra < rb,
        _ => a % 8 == b % 8 || ra.abs_diff(rb) <= 2,
    }
}

/// Row of each pair (both orders), and how many there are.
fn number(files: bool) -> (Vec<[u16; PAWNS]>, usize) {
    let (mut t, mut n) = (vec![[NONE; PAWNS]; PAWNS], 0);
    for a in 0..PAWNS {
        for b in (a + 1..PAWNS).filter(|&b| counts(a, b, files)) {
            (t[a][b], t[b][a]) = (n as u16, n as u16);
            n += 1;
        }
    }
    (t, n)
}
fn table() -> &'static (Vec<[u16; PAWNS]>, usize) {
    static T: OnceLock<(Vec<[u16; PAWNS]>, usize)> = OnceLock::new();
    T.get_or_init(|| number(SET.load(Relaxed) == 2))
}

/// Pairs there are rows for.
pub fn rows() -> usize {
    if on() { table().1 } else { 0 }
}

/// Calls `f(number of the pair, [row for the side to move, for the opponent])`
/// for every pair of `s`; `flip` = the square flip of each perspective.
/// Returns how many there are.
pub fn each(s: &Sample, flip: [usize; 2], mut f: impl FnMut(usize, [usize; 2])) -> usize {
    let bb = boards(&s.rec);
    let stm = (s.rec[27] == 1) as usize;
    let mut own = [[0usize; 2]; 16];
    let mut n = 0;
    for c in 0..2 {
        let mut x = bb[c][0];
        while x != 0 && n < own.len() {
            let sq = x.trailing_zeros() as usize;
            x &= x - 1;
            own[n] = [0, 1].map(|p| (sq ^ flip[p]) - 8 + if c == stm ^ p { 0 } else { 48 });
            n += 1;
        }
    }
    let (t, mut k) = (&table().0, 0);
    for i in 1..n {
        for j in 0..i {
            let r = [0, 1].map(|p| t[own[i][p]][own[j][p]]);
            if r[0] != NONE {
                f(k, r.map(|x| x as usize));
                k += 1;
            }
        }
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        for (files, want) in [(false, 906), (true, 1488)] {
            let (t, n) = number(files);
            assert_eq!(n, want);
            let mut seen = vec![0; n];
            for a in 0..PAWNS {
                assert_eq!(t[a][a], NONE);
                for b in 0..PAWNS {
                    assert_eq!(t[a][b], t[b][a]);
                    if t[a][b] != NONE {
                        seen[t[a][b] as usize] += 1;
                    }
                }
            }
            assert!(seen.iter().all(|&x| x == 2));
        }
    }
}
