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

use super::{in_steps, prefetch, Lists, Rows, Seen, COLS, HAS, ROOM, STEP};
use crate::bitboard::{BoardBB, BETWEEN};
#[cfg(not(target_feature = "avx2"))]
use crate::bitboard::{bishop_attacks, rook_attacks};

/// Whether this build knows them: the embedded net has them (tests always do).
pub(super) const ON: bool = HAS.xray || cfg!(test);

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

const KEPT: usize = if ON { 64 } else { 0 };
/// What a position evaluated keeps for these inputs.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Ext {
    /// Bishops, rooks and queens.
    sliders: u64,
    /// What the slider on a square reaches once its first blockers are gone; anything for other squares.
    reach: [u64; KEPT],
}
pub(super) const NONE: Ext = Ext { sliders: 0, reach: [0; KEPT] };

/// By code (`Codes`) and perspective: the byte in the rows that a slider, a blocker or a target of this code adds.
const PARTS: [[[u32; 2]; 16]; 3] = {
    let mut t = [[[0; 2]; 16]; 3];
    let mut i = 0;
    while i < 32 {
        let (code, p) = (i / 2, i % 2);
        // Black sees the other colour.
        let (c, k) = ((code >> 3) ^ p, code & 7);
        if k < 6 {
            let width = 64 * COLS as u32;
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
    // 1 for bishops, 2 rooks, 3 queens.
    let slides = (code & 7) as usize - 1;
    #[cfg(target_feature = "avx2")]
    return crate::bitboard::slider_attacks(s, slides, occ);
    #[cfg(not(target_feature = "avx2"))]
    return if slides & 1 != 0 { bishop_attacks(s, occ) } else { 0 } | if slides & 2 != 0 { rook_attacks(s, occ) } else { 0 };
}

/// Notes the sliders of `b` in `s`, before `diff`.
#[inline(always)]
pub(super) fn sliders(b: &BoardBB, s: &mut Seen) {
    s.ext.sliders = (2..5).fold(0, |m, k| m | b.pieces[0][k] | b.pieces[1][k]);
}

/// The triples of `old` that `new` lacks, and the reverse, into the lists that hold the relations' already; `first`: the
/// number of these rows' first. `at`: where the two boards differ; `new.att` is filled, `new.ext` is filled here.
#[inline(never)]
pub(super) fn diff(rows: &Rows, first: usize, old: &Seen, new: &mut Seen, at: u64, flip: [usize; 2], l: &mut Lists) {
    let (first, w, steps) = ((first * COLS) as u32, rows.w.as_ptr() as *const u8, in_steps());
    let (olds, news) = (old.ext.sliders, new.ext.sliders);
    // At most eight a slider on either board.
    assert!(l.gone <= l.n && l.n + 8 * (olds.count_ones() + news.count_ones()) as usize <= ROOM);
    let mut x = olds | news;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let bit = 1u64 << s;
        let (was, is) = (olds & bit != 0, news & bit != 0);
        let same = was && is && at & bit == 0;
        let ext_old = if was { old.ext.reach[s] } else { 0 };
        if same && ext_old & at == 0 {
            new.ext.reach[s] = ext_old;
            continue;
        }
        let ext_new = if is { attacks(s, new.codes[s], new.occ & !new.att[s]) } else { 0 };
        new.ext.reach[s] = ext_new;
        // Targets: the second pieces. Nothing is read of a set whose slider is not there.
        let mut gone = if was { ext_old & !old.att[s] & old.occ } else { 0 };
        let mut came = if is { ext_new & !new.att[s] & new.occ } else { 0 };
        if same {
            // Triples that stay: a target in both, and nothing changed there or in between.
            let mut both = gone & came & !at;
            while both != 0 {
                let t = both.trailing_zeros() as usize;
                let stays = ((BETWEEN[s][t] & at == 0) as u64) << t;
                both &= both - 1;
                gone ^= stays;
                came ^= stays;
            }
        }
        // The rows of a triple, one for each side, and that it makes the lists one longer.
        let mut put = |seen: &Seen, t: usize, add: bool| {
            let b = (BETWEEN[s][t] & seen.occ).trailing_zeros() as usize & 63;
            let (slider, blocker, target) = (&PARTS[0][seen.codes[s] as usize & 15], &PARTS[1][seen.codes[b] as usize & 15], &PARTS[2][seen.codes[t] as usize & 15]);
            for p in 0..2 {
                let row = first + slider[p] + blocker[p] + target[p] + ((b ^ flip[p]) * COLS) as u32;
                // SAFETY: there is room, as asserted.
                unsafe {
                    let list = l.row.get_unchecked_mut(p);
                    if add {
                        *list.get_unchecked_mut(l.n) = row;
                        if steps {
                            prefetch::<0, STEP>(w.wrapping_add(row as usize));
                        } else {
                            prefetch::<0, { COLS / 64 }>(w.wrapping_add(row as usize));
                        }
                    } else {
                        // What goes takes the place of the first that came, which moves to the end.
                        *list.get_unchecked_mut(l.n) = *list.get_unchecked(l.gone);
                        *list.get_unchecked_mut(l.gone) = row;
                    }
                }
            }
            l.gone += !add as usize;
            l.n += 1;
        };
        while gone != 0 {
            put(old, gone.trailing_zeros() as usize, false);
            gone &= gone - 1;
        }
        while came != 0 {
            put(new, came.trailing_zeros() as usize, true);
            came &= came - 1;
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
                            assert_eq!(part(0, s) + part(1, x) + part(2, t) + b * COLS, i * COLS);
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
