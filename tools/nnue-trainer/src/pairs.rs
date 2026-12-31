//! Pawn-pair inputs (`--pawn-pairs R`, with `--rel full`; docs/pawn-pairs.md):
//! one feature per pair of pawns, of either colour, whose files are at most `R`
//! apart. Colours and squares are seen from the perspective, flipped and
//! mirrored like its piece features; the king buckets do not apply.
//!
//! A pawn is a number: its square less 8 for an own pawn, 48 more for one of
//! the other side. The pairs (a, b), a < b, that count are numbered in
//! ascending order of a, then b. The engine's `rel::pairs` does the same.

use super::{attacks::boards, Sample};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

const PAWNS: usize = 96;
/// A pair that does not count.
const NONE: u16 = u16::MAX;
/// `R`; 0 = off.
static REACH: AtomicU32 = AtomicU32::new(0);

pub fn set(reach: u32) {
    assert!(reach <= 7, "--pawn-pairs: a file distance of 1 to 7");
    REACH.store(reach, Relaxed);
}
pub fn on() -> bool {
    REACH.load(Relaxed) > 0
}

/// Whether pawns `a` and `b` can stand together and their files are near enough.
fn counts(a: usize, b: usize, reach: usize) -> bool {
    a % 48 != b % 48 && (a % 8).abs_diff(b % 8) <= reach
}

/// Row of each pair (both orders), and how many there are.
fn number(reach: usize) -> (Vec<[u16; PAWNS]>, usize) {
    let (mut t, mut n) = (vec![[NONE; PAWNS]; PAWNS], 0);
    for a in 0..PAWNS {
        for b in (a + 1..PAWNS).filter(|&b| counts(a, b, reach)) {
            (t[a][b], t[b][a]) = (n as u16, n as u16);
            n += 1;
        }
    }
    (t, n)
}
fn table() -> &'static (Vec<[u16; PAWNS]>, usize) {
    static T: OnceLock<(Vec<[u16; PAWNS]>, usize)> = OnceLock::new();
    T.get_or_init(|| number(REACH.load(Relaxed) as usize))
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
        for (reach, want) in [(1, 1488), (2, 2352), (7, 4512)] {
            let (t, n) = number(reach);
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
