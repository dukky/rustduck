//! Inputs through one blocker (nets trained with `--rel full --xray`, docs/xray-inputs.md): one feature per triple
//! (S, B, T) where S is a bishop, rook or queen, B the first piece it meets on a ray and T the next piece behind B. So
//! pins, skewers, discovered attacks and batteries. By S's colour and kind, B's colour and kind, T's colour and kind
//! (kings included, unlike in the relations) and B's square. The rows follow the relation rows in the same file and add
//! to the same columns; a file without them leaves all of this unused.
//!
//! What a slider reaches once its first blockers are gone is one more lookup from its attack set, which the relations
//! keep, and is kept beside it (`Seen::ext`). Its triples can only differ between two positions if it stands on a
//! changed square, or one of the squares it reached that way changed: otherwise both rays are as they were up to the
//! second piece, and nothing is looked up.

use super::{Lists, Rows, Seen, COLS, LIST};
use crate::bitboard::BETWEEN;
#[cfg(not(target_feature = "avx2"))]
use crate::bitboard::{bishop_attacks, rook_attacks};

/// 2 colours x 3 kinds of slider, 12 blockers, 12 targets, 64 squares of the blocker.
pub(crate) const ROWS: usize = 2 * 3 * 12 * 12 * 64;

/// The row among these (the file's order). `slider`, `blocker`, `target`: colour (0 = the perspective's own) * 8 + kind;
/// `b`: the blocker's square, seen from the perspective.
#[inline(always)]
pub(crate) fn index(slider: usize, blocker: usize, target: usize, b: usize) -> usize {
    let twelve = |c: usize| (c >> 3 & 1) * 6 + (c & 7);
    let s = (slider >> 3 & 1) * 3 + (slider & 7) - 2;
    ((s * 12 + twelve(blocker)) * 12 + twelve(target)) * 64 + b
}

/// Sliders that one position can hold, and so twice the triples: a slider has at most eight.
const MOST: usize = 8 * 64;

/// What `diff` collects: the bytes the rows start at, per perspective.
struct Out {
    subs: [[u32; MOST]; 2],
    adds: [[u32; MOST]; 2],
    nsubs: usize,
    nadds: usize,
}

#[inline(always)]
fn attacks(s: usize, code: u8, occ: u64) -> u64 {
    // 1 for bishops, 2 rooks, 3 queens.
    let slides = (code & 7) as usize - 1;
    #[cfg(target_feature = "avx2")]
    return crate::bitboard::slider_attacks(s, slides, occ);
    #[cfg(not(target_feature = "avx2"))]
    return if slides & 1 != 0 { bishop_attacks(s, occ) } else { 0 } | if slides & 2 != 0 { rook_attacks(s, occ) } else { 0 };
}

/// What the slider on `s` of `p` reaches once the first piece on each ray is gone: a superset of its attacks.
#[inline(always)]
fn through(p: &Seen, s: usize) -> u64 {
    // SAFETY of the index: squares are below 64.
    attacks(s, p.codes[s], p.occ & !p.att[s])
}

/// The triples of `old` that `new` lacks, subtracted, and the reverse, added, after those of the relations in `l`.
/// `at`: where the two boards differ; `new.att` is filled.
#[inline(never)]
pub(super) fn diff(rows: &Rows, old: &Seen, new: &mut Seen, at: u64, flip: [usize; 2], l: &mut Lists) {
    let Some(base) = rows.xray else { return };
    let mut out = std::mem::MaybeUninit::<Out>::uninit();
    // SAFETY: the counts are zeroed here; the arrays are only read below them.
    let out = unsafe {
        let p = out.as_mut_ptr();
        (&raw mut (*p).nsubs).write(0);
        (&raw mut (*p).nadds).write(0);
        p
    };
    let row = |p: usize, slider: u8, blocker: u8, target: u8, b: usize| {
        // `flip[1]` turns the board: black sees the other colour.
        let own = |c: u8| (c as usize & 15) ^ (p * 8);
        ((base + index(own(slider), own(blocker), own(target), b ^ flip[p])) * COLS) as u32
    };
    let mut x = old.sliders | new.sliders;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let bit = 1u64 << s;
        let (was, is) = (old.sliders & bit != 0, new.sliders & bit != 0);
        let same = was && is && at & bit == 0;
        let ext_old = if was { old.ext[s] } else { 0 };
        if same && ext_old & at == 0 {
            new.ext[s] = ext_old;
            continue;
        }
        let ext_new = if is { through(new, s) } else { 0 };
        new.ext[s] = ext_new;
        let mut gone = ext_old & !old.att[s] & old.occ;
        let mut came = ext_new & !new.att[s] & new.occ;
        if same {
            // Triples that stay: the same squares for blocker and target, neither changed.
            let mut both = gone & came & !at;
            while both != 0 {
                let t = both.trailing_zeros() as usize;
                both &= both - 1;
                let b = BETWEEN[s][t] & old.occ;
                if b == BETWEEN[s][t] & new.occ && b & at == 0 {
                    gone &= !(1 << t);
                    came &= !(1 << t);
                }
            }
        }
        for (seen, mut left, add) in [(old, gone, false), (&*new, came, true)] {
            while left != 0 {
                let t = left.trailing_zeros() as usize;
                left &= left - 1;
                let b = (BETWEEN[s][t] & seen.occ).trailing_zeros() as usize & 63;
                for p in 0..2 {
                    let at = row(p, seen.codes[s], seen.codes[b], seen.codes[t], b);
                    // SAFETY: at most eight triples a slider and 64 sliders, so both counts stay below `MOST`.
                    unsafe {
                        let of = if add { &raw mut (*out).adds } else { &raw mut (*out).subs };
                        let n = if add { (*out).nadds } else { (*out).nsubs };
                        (of as *mut u32).add(p * MOST + n).write(at);
                    }
                }
                // SAFETY: as above.
                unsafe {
                    if add {
                        (*out).nadds += 1;
                    } else {
                        (*out).nsubs += 1;
                    }
                }
            }
        }
    }
    // SAFETY: the first `nsubs` and `nadds` of each perspective were written.
    unsafe {
        let (subs, adds) = ((*out).nsubs, (*out).nadds);
        assert!(l.n + subs + adds <= 2 * LIST);
        let w = rows.w.as_ptr() as *const u8;
        for p in 0..2 {
            let list = &mut l.row[p];
            let s = std::slice::from_raw_parts((&raw const (*out).subs[p]) as *const u32, subs);
            let a = std::slice::from_raw_parts((&raw const (*out).adds[p]) as *const u32, adds);
            list.copy_within(l.gone..l.n, l.gone + subs);
            list[l.gone..l.gone + subs].copy_from_slice(s);
            list[l.n + subs..l.n + subs + adds].copy_from_slice(a);
            a.iter().for_each(|&at| super::prefetch(w.wrapping_add(at as usize)));
        }
        l.gone += subs;
        l.n += subs + adds;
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
    fn rows_are_all_different_and_in_range() {
        let codes = [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13];
        let mut seen = std::collections::HashSet::new();
        for s in [2, 3, 4, 10, 11, 12] {
            for x in codes {
                for t in codes {
                    for b in 0..64 {
                        let i = index(s, x, t, b);
                        assert!(i < ROWS && seen.insert(i));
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
