//! Rows that a machine has found (docs/discover-inputs-2027-01-01.md): facts about a board that know nothing of chess but
//! pieces, squares and what stands between two squares. Seen from a perspective: its first rank at the bottom, its king
//! on files a-d (`hot::seen`).
//!
//! Man: own or enemy, kind, square: 0..768. Fact ids (u32):
//! - pair of men (a < b) split by the men between them on a common line (0: none or no line; 1: one; 2: more): `3 * pair + class`
//! - man and empty square, attacked by own men only, by theirs only, by both, by nobody: `CTRL + (a * 64 + s) * 4 + state`
//! - triple: a parent fact of a list and a third man, or a third empty square: `TRI + parent * 832 + c`
//!
//! `--found FILE` (ids as little-endian u32; a file `<FILE>.par` has the parents of triples): these rows join the relation
//! rows, behind the hot ones. `--rel-mute`: no relation rows, so that found rows can stand alone.

use super::attacks::{attacks, pawn_attacks};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

pub const MEN: usize = 768;
pub const PAIRS: usize = MEN * (MEN - 1) / 2;
pub const CTRL: usize = 3 * PAIRS;
pub const TRI: usize = CTRL + MEN * 64 * 4;
pub const THIRD: usize = MEN + 64;
pub const PARENTS: usize = 4096;
pub const SPACE: usize = TRI + PARENTS * THIRD;
/// Most found facts of a position for one perspective.
pub const MOST: usize = 320;

#[derive(Default)]
pub struct Found {
    /// Fact id -> row + 1.
    row: Vec<u32>,
    pub n: usize,
    pub kinds: u8,
    pub parents: Vec<u32>,
}
static FOUND: OnceLock<Found> = OnceLock::new();
static MUTE: AtomicBool = AtomicBool::new(false);
pub fn get() -> Option<&'static Found> {
    FOUND.get()
}
pub fn mute() -> bool {
    MUTE.load(Relaxed)
}
pub fn read_ids(path: &str) -> Vec<u32> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}")).chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}
pub fn take(file: Option<String>, mute: bool) {
    MUTE.store(mute, Relaxed);
    if let Some(p) = file {
        let ids = read_ids(&p);
        let mut f = Found { row: vec![0; SPACE], n: ids.len(), ..Default::default() };
        for (i, &x) in ids.iter().enumerate() {
            assert!(f.row[x as usize] == 0, "--found: id {x} twice");
            f.row[x as usize] = i as u32 + 1;
            f.kinds |= kind(x as usize);
        }
        if f.kinds & 4 != 0 {
            f.parents = read_ids(&format!("{p}.par"));
        }
        let _ = FOUND.set(f);
    }
}
/// 1 pairs, 2 control, 4 triples.
pub fn kind(id: usize) -> u8 {
    if id < CTRL { 1 } else if id < TRI { 2 } else { 4 }
}
/// Rows, with one that stays zero at the end.
pub fn rows() -> usize {
    get().map_or(0, |f| f.n + 1)
}

/// Strictly between two squares of a line, or nothing.
const BETWEEN: [[u64; 64]; 64] = {
    let mut t = [[0u64; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            let (df, dr) = ((b % 8) as i32 - (a % 8) as i32, (b / 8) as i32 - (a / 8) as i32);
            if a != b && (df == 0 || dr == 0 || df == dr || df == -dr) {
                let step = 8 * dr.signum() + df.signum();
                let mut s = a as i32 + step;
                while s != b as i32 {
                    t[a][b] |= 1 << s;
                    s += step;
                }
            }
            b += 1;
        }
        a += 1;
    }
    t
};
#[inline(always)]
pub fn pair_id(a: usize, b: usize) -> usize {
    a * (2 * MEN - 1 - a) / 2 + b - a - 1
}
/// The two men of a pair.
pub fn unpair(id: usize) -> (usize, usize) {
    let (mut a, mut left) = (0, id);
    while left >= MEN - 1 - a {
        left -= MEN - 1 - a;
        a += 1;
    }
    (a, a + 1 + left)
}

/// The men of a board in rising order.
#[inline]
pub fn men(bb: &[[u64; 6]; 2], out: &mut [u16; 32]) -> usize {
    let mut n = 0;
    for c in 0..2 {
        for k in 0..6 {
            let mut x = bb[c][k];
            while x != 0 && n < 32 {
                out[n] = (c * 384 + k * 64 + x.trailing_zeros() as usize) as u16;
                x &= x - 1;
                n += 1;
            }
        }
    }
    n
}
/// `[own only, theirs only, both, nobody]` of the empty squares.
pub fn control(bb: &[[u64; 6]; 2]) -> [u64; 4] {
    let occ = bb.iter().flatten().fold(0, |a, b| a | b);
    let hit = [0, 1].map(|c: usize| {
        let mut h = pawn_attacks(bb[c][0], c == 1);
        for k in 1..6 {
            let mut x = bb[c][k];
            while x != 0 {
                h |= attacks(k, x.trailing_zeros() as usize, occ);
                x &= x - 1;
            }
        }
        h & !occ
    });
    [hit[0] & !hit[1], hit[1] & !hit[0], hit[0] & hit[1], !(hit[0] | hit[1] | occ)]
}

/// Calls `f(first man, id)` for the facts of `bb` of the `kinds` asked for, those whose first man has `first % of == part`.
/// For triples `parents`: pair id -> number of the parent + 1.
#[inline(always)]
pub fn each(bb: &[[u64; 6]; 2], kinds: u8, parents: &[u32], of: usize, part: usize, mut f: impl FnMut(usize)) {
    let mut m = [0u16; 32];
    let n = men(bb, &mut m);
    let occ = bb.iter().flatten().fold(0, |a, b| a | b);
    let ctl = if kinds & 2 != 0 { control(bb) } else { [0; 4] };
    for i in 0..n {
        let a = m[i] as usize;
        if a % of != part {
            continue;
        }
        if kinds & 5 != 0 {
            for &b in &m[i + 1..n] {
                let b = b as usize;
                let id = 3 * pair_id(a, b) + (BETWEEN[a & 63][b & 63] & occ).count_ones().min(2) as usize;
                if kinds & 1 != 0 {
                    f(id);
                }
                if kinds & 4 != 0 && parents[id] != 0 {
                    let base = TRI + (parents[id] as usize - 1) * THIRD;
                    for &c in &m[..n] {
                        if c as usize != a && c as usize != b {
                            f(base + c as usize);
                        }
                    }
                    let mut e = !occ;
                    while e != 0 {
                        f(base + MEN + e.trailing_zeros() as usize);
                        e &= e - 1;
                    }
                }
            }
        }
        for (s, mut x) in ctl.into_iter().enumerate() {
            while x != 0 {
                f(CTRL + (a * 64 + x.trailing_zeros() as usize) * 4 + s);
                x &= x - 1;
            }
        }
    }
}
/// Pair id -> number of the parent + 1, for `each`.
pub fn parent_table(ids: &[u32]) -> Vec<u32> {
    let mut t = vec![0; CTRL];
    for (i, &x) in ids.iter().enumerate() {
        t[x as usize] = i as u32 + 1;
    }
    t
}

/// The found rows of both perspectives from `base` on, the shorter list filled with the row that stays zero.
pub fn fill(bb: &[[[u64; 6]; 2]; 2], base: usize, out: &mut [&mut [u32]; 2]) -> usize {
    let Some(f) = get() else { return 0 };
    static PAR: OnceLock<Vec<u32>> = OnceLock::new();
    let par = PAR.get_or_init(|| parent_table(&f.parents));
    let mut n = [0; 2];
    for p in 0..2 {
        each(&bb[p], f.kinds, par, 1, 0, |id| {
            let r = f.row[id];
            if r != 0 && n[p] < MOST {
                out[p][n[p]] = (base as u32) + r - 1;
                n[p] += 1;
            }
        });
    }
    let m = n[0].max(n[1]);
    for p in 0..2 {
        out[p][n[p]..m].fill((base + f.n) as u32);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        assert_eq!(pair_id(0, 1), 0);
        assert_eq!(pair_id(766, 767), PAIRS - 1);
        for (a, b) in [(0, 1), (0, 767), (5, 700), (383, 384), (766, 767)] {
            assert_eq!(unpair(pair_id(a, b)), (a, b));
        }
        assert_eq!(BETWEEN[0][63].count_ones(), 6);
        assert_eq!(BETWEEN[0][2], 2);
        assert_eq!(BETWEEN[0][10], 0);
    }
}
