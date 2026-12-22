//! Pawn-structure inputs (`--pawns`): facts about the pawns alone, as sparse
//! features whose rows are added to the head's z1 like the threat rows
//! (docs/archive/pawn-inputs-2026-12-22.md). They depend on nothing but the
//! two pawn sets and the side to move, so the engine can cache their sum.
//!
//! Per pawn, `kind * 128 + rel * 64 + sq` (rel 0 = the side to move's pawns,
//! sq from its side): see `KINDS`. Then 3 x 8 file features: no own pawn, no
//! enemy pawn, no pawn at all.

use super::{Rec, Sample, MAX_THREATS, PAWN_BASE};

/// passed: no enemy pawn ahead on its own or a neighbouring file; isolated: no
/// friend on a neighbouring file; doubled: a friend elsewhere on its file;
/// backward: friends on neighbouring files, all of them ahead, and the square
/// in front attacked by an enemy pawn; phalanx: a friend beside it; protected:
/// a friend defends it; passed pair: passed, with a passed friend on a
/// neighbouring file; rammed: an enemy pawn directly in front.
pub const KINDS: usize = 8;
pub const FEATURES: usize = KINDS * 128 + 24;
const A: u64 = 0x0101_0101_0101_0101;

const fn beside(b: u64) -> u64 {
    (b & !A) >> 1 | (b & !(A << 7)) << 1
}
const fn fill(b: u64) -> u64 {
    let b = b | b << 8 | b >> 8;
    let b = b | b << 16 | b >> 16;
    b | b << 32 | b >> 32
}
/// Every square ahead (north) of `b`, exclusive.
const fn north(b: u64) -> u64 {
    let b = b << 8;
    let b = b | b << 8;
    let b = b | b << 16;
    b | b << 32
}

/// The kinds' sets for pawns `p` moving north against `e`.
fn sets(p: u64, e: u64) -> [u64; KINDS] {
    let (s, es) = (p.swap_bytes(), e.swap_bytes());
    let espan = north(es).swap_bytes(); // squares ahead of enemy pawns
    let passed = p & !(espan | beside(espan));
    let near = beside(fill(p));
    let isolated = p & !near;
    let doubled = p & (north(p) | north(s).swap_bytes());
    // Neighbours level with or behind the pawn.
    let support = beside(p | north(p));
    let backward = p & near & !support & (beside(e) >> 8) >> 8;
    let protected = p & beside(p << 8);
    [passed, isolated, doubled, backward, p & beside(p), protected, passed & beside(fill(passed)), p & e >> 8]
}

/// Calls `f` with every active feature of pawns `w`, `b` (0-based).
pub fn each(w: u64, b: u64, stm_black: bool, mut f: impl FnMut(usize)) {
    let (own, opp) = if stm_black { (b.swap_bytes(), w.swap_bytes()) } else { (w, b) };
    let (so, se) = (sets(own, opp), sets(opp.swap_bytes(), own.swap_bytes()));
    for k in 0..KINDS {
        for (rel, mut x) in [(0, so[k]), (1, se[k].swap_bytes())] {
            while x != 0 {
                f(k * 128 + rel * 64 + x.trailing_zeros() as usize);
                x &= x - 1;
            }
        }
    }
    let (fo, fe) = (!fill(own) as u8, !fill(opp) as u8);
    for (k, m) in [fo, fe, fo & fe].into_iter().enumerate() {
        for i in 0..8 {
            if m >> i & 1 == 1 {
                f(KINDS * 128 + k * 8 + i);
            }
        }
    }
}

/// White and black pawns of a record.
pub fn pawns(r: &Rec) -> (u64, u64) {
    let (mut o, mut n, mut p) = (u64::from_le_bytes(r[..8].try_into().unwrap()), 0, [0u64; 2]);
    while o != 0 && n < 32 {
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        if nib & 7 == 0 {
            p[(nib >> 3) as usize] |= o & o.wrapping_neg();
        }
        o &= o - 1;
        n += 1;
    }
    (p[0], p[1])
}

fn mirror_files(b: u64) -> u64 {
    b.reverse_bits().swap_bytes()
}

/// Appends the features of `r` to `s.t`; `structure` off: one per pawn.
pub(crate) fn push(r: &Rec, mirror: bool, structure: bool, s: &mut Sample) {
    let (mut w, mut b) = pawns(r);
    if mirror {
        (w, b) = (mirror_files(w), mirror_files(b));
    }
    let black = r[27] == 1;
    let mut add = |f: usize| {
        if s.nt < MAX_THREATS {
            s.t[s.nt] = (PAWN_BASE + f) as u16;
            s.nt += 1;
        }
    };
    if structure {
        return each(w, b, black, add);
    }
    let (own, opp) = if black { (b.swap_bytes(), w.swap_bytes()) } else { (w, b) };
    for (rel, mut x) in [(0, own), (1, opp)] {
        while x != 0 {
            add(rel * 64 + x.trailing_zeros() as usize);
            x &= x - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sets, square by square from their definitions.
    fn slow(p: u64, e: u64) -> [u64; KINDS] {
        let has = |b: u64, f: i32, r: i32| (0..8).contains(&f) && (0..8).contains(&r) && b >> (r * 8 + f) & 1 == 1;
        let mut o = [0u64; KINDS];
        let ps: Vec<(i32, i32)> = (0..64).filter(|i| p >> i & 1 == 1).map(|i| (i % 8, i / 8)).collect();
        let passed = |f: i32, r: i32| !(r + 1..8).any(|x| (-1..=1).any(|d| has(e, f + d, x)));
        for &(f, r) in &ps {
            let near: Vec<_> = ps.iter().filter(|q| (q.0 - f).abs() == 1).collect();
            let on = [
                passed(f, r),
                near.is_empty(),
                ps.iter().any(|q| q.0 == f && q.1 != r),
                !near.is_empty() && near.iter().all(|q| q.1 > r) && (has(e, f - 1, r + 2) || has(e, f + 1, r + 2)),
                near.iter().any(|q| q.1 == r),
                near.iter().any(|q| q.1 == r - 1),
                passed(f, r) && near.iter().any(|q| passed(q.0, q.1)),
                has(e, f, r + 1),
            ];
            for k in 0..KINDS {
                o[k] |= (on[k] as u64) << (r * 8 + f);
            }
        }
        o
    }

    #[test]
    fn sets_match_definitions_and_colours_are_symmetric() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut most = 0;
        for _ in 0..20_000 {
            let w = rnd() & rnd() & rnd() & 0x00FF_FFFF_FFFF_FF00;
            let b = rnd() & rnd() & rnd() & 0x00FF_FFFF_FFFF_FF00 & !w;
            assert_eq!(sets(w, b), slow(w, b), "{w:#x} {b:#x}");
            let list = |w, b, s| {
                let mut v = vec![];
                each(w, b, s, |f| v.push(f));
                v
            };
            // The same position with colours swapped gives the same features.
            assert_eq!(list(w, b, false), list(b.swap_bytes(), w.swap_bytes(), true));
            assert!(list(w, b, true).iter().all(|&f| f < FEATURES));
            if w.count_ones() <= 8 && b.count_ones() <= 8 {
                most = most.max(list(w, b, true).len());
            }
        }
        assert!(most + 16 <= MAX_THREATS, "{most}");
    }

    #[test]
    fn known_position() {
        // White: a5 passed; d4 rammed by d5, protected by c3; c3 backward (d5 hits c4). Black: d5.
        let mut v = vec![];
        each(1 << 32 | 1 << 27 | 1 << 18, 1 << 35, false, |f| v.push(f));
        let k = |k: usize, rel: usize, sq: usize| k * 128 + rel * 64 + sq;
        let t = KINDS * 128;
        let mut want = vec![k(0, 0, 32), k(1, 0, 32), k(1, 1, 35), k(3, 0, 18), k(5, 0, 27), k(7, 0, 27), k(7, 1, 35)];
        want.extend([1, 4, 5, 6, 7].map(|f| t + f));
        want.extend([0, 1, 2, 4, 5, 6, 7].map(|f| t + 8 + f));
        want.extend([1, 4, 5, 6, 7].map(|f| t + 16 + f));
        assert_eq!(v, want);
    }
}
