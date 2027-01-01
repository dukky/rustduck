//! Planted targets that need linked relations (`--plant SET:SIZE[,SET:SIZE]`, docs/dynamic-layers-study-2027-01-01.md): SIZE times
//! f(own men) - f(enemy men), as the side to move sees it, is added to the target's logit; with `--plant-only` it is the whole target.
//! - `chain`: for every man but the king that an enemy attacks, how many other men but the king it defends. Two relations that share a man.
//! - `kchain`: the same, counting only defended men at most two squares from their own king: two relations and a third man.
//! - `signed`: for every man but the king: (attackers that are pawns, knights or bishops, less the others) times (men it defends at most
//!   three files from their own king, less the others). The signs leave little for anything that sees one relation at a time. But the king
//!   stands on files a-d as a side sees it, so the second sign is nearly the file of the defended man: two relations, hardly a third fact.
//! - `open`: as `signed`, the second sign plus for defended men with another own pawn on their file, minus without: a fact that neither
//!   relation holds.

use super::{attacks::*, Rec, KING_ATT};
use std::sync::OnceLock;

static OPT: OnceLock<([f32; 4], bool)> = OnceLock::new();
fn opt() -> ([f32; 4], bool) {
    *OPT.get().unwrap_or(&([0.0; 4], false))
}
pub fn take(rest: &mut Vec<String>) {
    let plant = rest.iter().position(|a| a == "--plant").map(|i| rest.drain(i..i + 2).nth(1).unwrap());
    let only = rest.iter().position(|a| a == "--plant-only").map(|i| rest.remove(i)).is_some();
    assert!(plant.is_some() || !only, "--plant-only goes with --plant");
    let mut s = [0.0; 4];
    for x in plant.iter().flat_map(|p| p.split(',')) {
        let (n, z) = x.split_once(':').expect("--plant SET:SIZE");
        s[["chain", "kchain", "signed", "open"].iter().position(|k| *k == n).expect("--plant chain|kchain|signed|open")] = z.parse().expect("--plant");
    }
    let _ = OPT.set((s, only));
}
pub fn on() -> bool {
    opt().0 != [0.0; 4]
}
pub fn only() -> bool {
    opt().1
}
/// f(own) - f(enemy) of the sets.
pub fn count(r: &Rec) -> [i32; 4] {
    let bb = super::hot::seen(r, 0);
    let side = [0, 1].map(|c: usize| bb[c].iter().fold(0u64, |a, b| a | b));
    let occ = side[0] | side[1];
    let each = |mut x: u64, f: &mut dyn FnMut(usize)| {
        while x != 0 {
            f(x.trailing_zeros() as usize);
            x &= x - 1;
        }
    };
    let hits = |c: usize, k: usize, s: usize| if k == 0 { pawn_attacks(1 << s, c == 1) } else { attacks(k, s, occ) };
    let mut out = [0; 4];
    for c in 0..2 {
        let (mut hit, mut by) = (0, [0i32; 64]);
        for k in 0..6 {
            each(bb[1 - c][k], &mut |s| {
                let t = hits(1 - c, k, s);
                hit |= t;
                each(t, &mut |t| by[t] += if k < 3 { 1 } else { -1 });
            });
        }
        let king = bb[c][5].trailing_zeros() as usize % 8;
        let wing = (0..8).filter(|f: &usize| f.abs_diff(king) <= 3).fold(0u64, |m, f| m | 0x0101_0101_0101_0101 << f);
        let mut near = bb[c][5];
        for _ in 0..2 {
            each(near, &mut |s| near |= KING_ATT[s]);
        }
        for k in 0..5 {
            each(bb[c][k] & hit, &mut |s| {
                let v = hits(c, k, s) & side[c] & !bb[c][5];
                // Men with another own pawn on their file.
                let files = |p: u64| (0..8).map(|f| 0x0101_0101_0101_0101u64 << f).filter(|f| p & f != 0).fold(0, |m, f| m | f);
                let mut with = 0;
                each(v, &mut |t| with |= files(bb[c][0] & !(1 << t)) & 1 << t);
                let n = |v: u64| v.count_ones() as i32 * if c == 0 { 1 } else { -1 };
                for (o, x) in out.iter_mut().zip([n(v), n(v & near), by[s] * (n(v & wing) - n(v & !wing)), by[s] * (n(with) - n(v & !with))]) {
                    *o += x;
                }
            });
        }
    }
    out
}
/// Pairs of records with the same men on both sides, as many attacks, defences and attacked men of each side, and plants of different
/// size: how many there are, and how many of them the net's outputs put in the right order (equal ones count half). `ot`: output, target.
/// Counts of anything in the key cannot tell the two apart; who of the attacked men defends others does.
pub fn pairs(recs: &[Rec], ot: &[(f32, f32)]) -> (usize, f64) {
    let mut by = std::collections::HashMap::<[u8; 18], usize>::new();
    let (mut n, mut right) = (0, 0.0);
    for (i, r) in recs.iter().enumerate() {
        let bb = super::hot::seen(r, 0);
        let side = [0, 1].map(|c: usize| bb[c].iter().fold(0u64, |a, b| a | b));
        let mut key = [0u8; 18];
        for c in 0..2 {
            let mut hit = 0;
            for k in 0..6 {
                key[c * 9 + k] = bb[c][k].count_ones() as u8;
                let mut x = bb[c][k];
                while x != 0 {
                    let s = x.trailing_zeros() as usize;
                    x &= x - 1;
                    let t = if k == 0 { pawn_attacks(1 << s, c == 1) } else { attacks(k, s, side[0] | side[1]) };
                    let (a, d) = (t & side[1 - c] & !bb[1 - c][5], t & side[c] & !bb[c][5]);
                    hit |= a;
                    key[c * 9 + 6] += a.count_ones() as u8;
                    key[c * 9 + 7] += d.count_ones() as u8;
                }
            }
            key[c * 9 + 8] = hit.count_ones() as u8;
        }
        match by.entry(key) {
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(i);
            }
            std::collections::hash_map::Entry::Occupied(e) => {
                let j = *e.get();
                if planted(&recs[j]) != planted(r) {
                    e.remove();
                    n += 1;
                    right += match ((ot[i].0 - ot[j].0) * (planted(r) - planted(&recs[j]))).partial_cmp(&0.0) {
                        Some(std::cmp::Ordering::Greater) => 1.0,
                        Some(std::cmp::Ordering::Equal) => 0.5,
                        _ => 0.0,
                    };
                }
            }
        }
    }
    (n, right)
}
/// What is added to the target's logit, from the side to move.
pub fn planted(r: &Rec) -> f32 {
    let (s, n) = (opt().0, count(r));
    s.iter().zip(n).map(|(s, n)| s * n as f32).sum()
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts() {
        let n = |f: &str| super::count(&crate::encode(&format!("{f} | 0 | 0.5")).unwrap());
        // The knight on d4, attacked by the rook, defends b5 and f5; the king on g1 is near neither.
        assert_eq!(n("3r3k/8/8/1P3P2/3N4/8/8/6K1 w - - 0 1"), [2, 0, 0, 2]);
        assert_eq!(n("3r3k/8/8/1P3P2/3N4/8/8/6K1 b - - 0 1"), [-2, 0, 0, -2]);
        // Another pawn on the f-file.
        assert_eq!(n("3r3k/8/8/1P3P2/3N4/8/5P2/6K1 w - - 0 1"), [2, 0, 0, 0]);
        // A bishop attacks, and both men are near the king; then one of them.
        assert_eq!(n("7k/8/5b2/1P3P2/3N4/8/8/4K3 w - - 0 1"), [2, 0, 2, -2]);
        assert_eq!(n("7k/8/5b2/1P3P2/3N4/8/8/6K1 w - - 0 1"), [2, 0, 0, -2]);
        assert_eq!(n("3r3k/8/8/5P2/3N4/8/8/6K1 w - - 0 1"), [1, 0, -1, 1]);
        // The king on g4: f5 is near it. Without the rook nothing is attacked.
        assert_eq!(n("3r3k/8/8/1P3P2/3N2K1/8/8/8 w - - 0 1"), [2, 1, 0, 2]);
        assert_eq!(n("7k/8/8/1P3P2/3N2K1/8/8/8 w - - 0 1"), [0, 0, 0, 0]);
        // Black's pawn e6, attacked by the rook, defends d5; White's rook defends nothing.
        assert_eq!(n("7k/8/4p3/3p4/8/8/8/K3R3 w - - 0 1"), [-1, 0, -1, -1]);
    }
}
