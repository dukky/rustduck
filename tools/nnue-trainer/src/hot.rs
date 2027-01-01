//! Hot rows (`--hot SETS`, docs/cheap-inputs-2027-01-01.md): a few hundred rows for facts that bit operations give. No
//! king blocks. Form M (with `--rel full`) adds them to the relations' columns of both perspectives, `--hot-cols N`: to
//! the first N of them only (N / 2 in each half). Form S (`--hot-into s`) adds them to the head's first layer, as the
//! side to move sees the board. Squares and files are seen from a perspective: its first rank at the bottom, its king on
//! files a-d.
//!
//! Sets: `files` 9 facts for each file; `king` what stands open or attacked round each king; `mob` squares reached by
//! each piece; `loose` pieces attacked and not covered, or attacked by a lesser one; `ctrl` who covers each square.
//!
//! `--hot-donor FILE` (records of 32 bytes): the facts come from another position with as many pieces, the same one
//! each time: the control. `--hot-plant D`: adds D times a fixed sum of signs over the `files` facts to the target's
//! logit. `--heads wings|rams`: half of the output buckets by piece count, twice: for kings on the same or different
//! halves, for fewer than two or more blocked pairs of pawns.

use super::{attacks::*, Rec, Sample, MAX_THREATS, WIDE_BASE};
use std::sync::OnceLock;

pub const FILES: usize = 72;
pub const KING: usize = 76;
pub const MOB: usize = 256;
pub const LOOSE: usize = 60;
pub const CTRL: usize = 320;
pub const ROWS: usize = FILES + KING + MOB + LOOSE + CTRL;
const _: () = assert!(ROWS <= super::wide::FEATURES);
const NAMES: [&str; 5] = ["files", "king", "mob", "loose", "ctrl"];
/// Most facts of a position.
pub const MOST: usize = 72 + 14 + 32 + 20 + 192;

#[derive(Default)]
pub struct Opt {
    /// Bits in the order of `NAMES`.
    pub sets: u8,
    pub small: bool,
    pub cols: usize,
    /// On the columns without relations, behind those of `--pair-cols`.
    pub right: bool,
    pub heads: u8,
    pub plant: f32,
    /// By piece count.
    pub donors: Vec<Vec<Rec>>,
}
static OPT: OnceLock<Opt> = OnceLock::new();
static OFF: Opt = Opt { sets: 0, small: false, cols: 0, right: false, heads: 0, plant: 0.0, donors: Vec::new() };
pub fn opt() -> &'static Opt {
    OPT.get().unwrap_or(&OFF)
}

/// Takes the options out of `args` (`val(name)` gives the value that follows a name).
pub fn take(mut val: impl FnMut(&str) -> Option<String>) {
    let mut o = Opt::default();
    for s in val("--hot").iter().flat_map(|s| s.split(',')) {
        o.sets |= 1 << NAMES.iter().position(|n| *n == s).expect("--hot files,king,mob,loose,ctrl");
    }
    o.small = val("--hot-into").is_some_and(|v| match &v[..] {
        "s" => true,
        "m" => false,
        _ => panic!("--hot-into m|s"),
    });
    o.right = val("--hot-side").is_some_and(|v| v == "right");
    o.cols = val("--hot-cols").map_or(0, |v| v.parse().expect("--hot-cols"));
    o.heads = val("--heads").map_or(0, |v| 1 + ["wings", "rams"].iter().position(|n| *n == v).expect("--heads wings|rams") as u8);
    o.plant = val("--hot-plant").map_or(0.0, |v| v.parse().expect("--hot-plant"));
    if let Some(f) = val("--hot-donor") {
        o.donors = vec![Vec::new(); 33];
        for r in std::fs::read(f).expect("--hot-donor").chunks_exact(32) {
            let r: Rec = r.try_into().unwrap();
            o.donors[u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones() as usize].push(r);
        }
        // Counts that the file lacks: from the nearest one below, or the first.
        let first = o.donors.iter().find(|d| !d.is_empty()).expect("--hot-donor: empty").clone();
        for n in 0..33 {
            if o.donors[n].is_empty() {
                o.donors[n] = if n > 0 { o.donors[n - 1].clone() } else { first.clone() };
            }
        }
    }
    let _ = OPT.set(o);
}

/// Rows behind the relations' (form M).
pub fn rows() -> usize {
    own() + super::found::rows()
}
fn own() -> usize {
    if opt().sets != 0 && !opt().small { ROWS } else { 0 }
}
/// Of the `half` relation columns in each half, how many the rows feed.
pub fn cols(half: usize) -> usize {
    if opt().cols == 0 { half } else { (opt().cols / 2).min(half) }
}

/// The boards `[own, enemy][kind]` as perspective `p` (0 = the side to move) sees them, its king on files a-d.
pub fn seen(r: &Rec, p: usize) -> [[u64; 6]; 2] {
    let mut bb = boards(r);
    let black = (r[27] == 1) != (p == 1);
    if black {
        bb.swap(0, 1);
    }
    let right = bb[0][5] & 0xF0F0_F0F0_F0F0_F0F0 != 0;
    for b in bb.iter_mut().flatten() {
        if black {
            *b = b.swap_bytes();
        }
        if right {
            *b = b.reverse_bits().swap_bytes();
        }
    }
    bb
}

const A: u64 = 0x0101_0101_0101_0101;
const H: u64 = A << 7;
fn up(mut x: u64) -> u64 {
    x |= x << 8;
    x |= x << 16;
    x | x << 32
}
fn down(mut x: u64) -> u64 {
    x |= x >> 8;
    x |= x >> 16;
    x | x >> 32
}
fn wide(x: u64) -> u64 {
    x | (x & !A) >> 1 | (x & !H) << 1
}
/// Bit f: some bit of `x` on file f.
fn files(x: u64) -> u64 {
    down(x) & 0xFF
}

/// The nine facts for each file, as bits: passed, isolated, doubled, no pawn, for own and enemy pawns; a blocked pair.
pub fn file_facts(o: u64, e: u64) -> [u64; 9] {
    let (fo, fe) = (files(o), files(e));
    let near = |f: u64| (f << 1 | f >> 1) & 0xFF;
    [
        files(o & !wide(down(e >> 8))),
        files(e & !wide(up(o << 8))),
        fo & !near(fo),
        fe & !near(fe),
        files(o & up(o << 8)),
        files(e & up(e << 8)),
        !fo & 0xFF,
        !fe & 0xFF,
        files(o << 8 & e),
    ]
}

fn bits(mut x: u64, mut f: impl FnMut(usize)) {
    while x != 0 {
        f(x.trailing_zeros() as usize);
        x &= x - 1;
    }
}

/// Calls `f` with every fact that holds.
pub fn each(sets: u8, bb: &[[u64; 6]; 2], mut f: impl FnMut(usize)) {
    if sets & 1 != 0 {
        for (i, m) in file_facts(bb[0][0], bb[1][0]).into_iter().enumerate() {
            bits(m, |s| f(i * 8 + s));
        }
    }
    if sets & !1 == 0 {
        return;
    }
    let side = [0, 1].map(|c| bb[c].iter().fold(0, |a, b| a | b));
    let occ = side[0] | side[1];
    // Squares covered, by side and kind.
    let mut hit = [[0u64; 6]; 2];
    for c in 0..2 {
        hit[c][0] = pawn_attacks(bb[c][0], c == 1);
    }
    for c in 0..2 {
        for k in 1..6 {
            bits(bb[c][k], |s| {
                let a = attacks(k, s, occ);
                hit[c][k] |= a;
                if sets & 4 != 0 && k < 5 {
                    f(FILES + KING + c * 128 + (k - 1) * 32 + (a & !side[c] & !hit[1 - c][0]).count_ones() as usize);
                }
            });
        }
    }
    let men = [0, 1].map(|c| hit[c][1] | hit[c][2] | hit[c][3] | hit[c][4]);
    let all = [0, 1].map(|c| men[c] | hit[c][0] | hit[c][5]);
    for c in 0..2 {
        let (own, foe) = (&hit[c], &hit[1 - c]);
        if sets & 2 != 0 && bb[c][5] != 0 {
            let k = bb[c][5].trailing_zeros() as usize;
            let at = FILES + c * (KING / 2);
            let ring = attacks(5, k, 0);
            f(at + (ring & all[1 - c]).count_ones() as usize);
            f(at + 9 + (ring & all[1 - c] & !men[c] & !own[0]).count_ones() as usize);
            f(at + 18 + (attacks(4, k, bb[0][0] | bb[1][0]).count_ones() as usize / 2).min(15));
            // Squares from which the enemy gives check, that he reaches and we do not cover.
            let safe = !all[c] & !side[1 - c];
            let (d, o) = (attacks(2, k, occ), attacks(3, k, occ));
            for (i, from) in [attacks(1, k, 0), d, o, d | o].into_iter().enumerate() {
                if from & safe & foe[i + 1] != 0 {
                    f(at + 34 + i);
                }
            }
        }
        if sets & 8 != 0 {
            for k in 0..5 {
                let lesser = [0, foe[0], foe[0], foe[0] | foe[1] | foe[2], foe[0] | foe[1] | foe[2] | foe[3]][k];
                for (i, m) in [all[1 - c] & !all[c], lesser].into_iter().enumerate() {
                    let n = (bb[c][k] & m).count_ones().min(3) as usize;
                    if n > 0 {
                        f(FILES + KING + MOB + ((c * 5 + k) * 2 + i) * 3 + n - 1);
                    }
                }
            }
        }
    }
    if sets & 16 != 0 {
        for (i, m) in [hit[0][0], hit[1][0], men[0] & !men[1], men[1] & !men[0], men[0] & men[1]].into_iter().enumerate() {
            bits(m, |s| f(FILES + KING + MOB + LOOSE + i * 64 + s));
        }
    }
}

/// `--twin FILE --twin-for hot|rel|xray|pairs`: the facts of that family come from a position of the file with the same
/// material and king blocks as the side to move sees them, else the same material, else as many men; one that shares most of
/// its men's squares is refused, so that no position of the same game stands in.
pub struct Twin {
    pub of: u8,
    recs: Vec<Rec>,
    by: [std::collections::HashMap<u64, Vec<u32>>; 3],
}
static TWIN: OnceLock<Twin> = OnceLock::new();
/// How often each of the three matches was used, and how often none was found.
pub static TWINS: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];
fn twin_keys(r: &Rec) -> [u64; 3] {
    let (a, b) = (seen(r, 0), seen(r, 1));
    let men = a.iter().flatten().fold(0u64, |k, b| k * 11 + b.count_ones() as u64);
    // Four ranks' zones by two halves of files a-d for each king.
    let zone = |b: u64| {
        let s = b.trailing_zeros() as u64 & 63;
        (s / 8).min(3) * 2 + (s % 8) / 2
    };
    let mix = |x: u64| (x ^ x >> 31).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    [mix(men) ^ mix(1 + zone(a[0][5]) * 8 + zone(b[0][5])).rotate_left(23), mix(men), a.iter().flatten().map(|b| b.count_ones() as u64).sum()]
}
pub fn take_twin(file: &str, of: &str) {
    let recs: Vec<Rec> = std::fs::read(file).expect("--twin").chunks_exact(32).map(|r| r.try_into().unwrap()).collect();
    let mut by: [std::collections::HashMap<u64, Vec<u32>>; 3] = Default::default();
    for (i, r) in recs.iter().enumerate() {
        for (m, k) in by.iter_mut().zip(twin_keys(r)) {
            m.entry(k).or_default().push(i as u32);
        }
    }
    let of = 1 + ["hot", "rel", "xray", "pairs"].iter().position(|x| *x == of).expect("--twin-for hot|rel|xray|pairs") as u8;
    let _ = TWIN.set(Twin { of, recs, by });
}
/// The record that facts of family `of` (1 hot, 2 relations, 3 through one man, 4 pawn pairs) come from.
pub fn twin(r: &Rec, of: u8) -> &Rec {
    let Some(t) = TWIN.get().filter(|t| t.of == of) else { return r };
    let set = |r: &Rec| seen(r, 0);
    let me = set(r);
    let n = me.iter().flatten().map(|b| b.count_ones()).sum::<u32>();
    let occ = u64::from_le_bytes(r[..8].try_into().unwrap()) ^ u64::from_le_bytes(r[8..16].try_into().unwrap()).rotate_left(23);
    let h = (occ ^ occ >> 32).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    for (l, k) in twin_keys(r).into_iter().enumerate() {
        let Some(v) = t.by[l].get(&k) else { continue };
        for j in 0..6u64 {
            let d = &t.recs[v[((h ^ h >> 29).wrapping_add(j * 0x9E37_79B9) % v.len() as u64) as usize] as usize];
            let same: u32 = me.iter().flatten().zip(set(d).iter().flatten()).map(|(a, b)| (a & b).count_ones()).sum();
            // In the opening most men stand where they stood; later, more than two thirds means the same game.
            if same * 3 <= n * 2 || n >= 28 && same + 4 <= n {
                TWINS[l].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return d;
            }
        }
    }
    TWINS[3].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    &t.recs[h as usize % t.recs.len()]
}

/// The record that the facts of `r` are taken from.
pub fn source(r: &Rec) -> &Rec {
    if TWIN.get().is_some() {
        return twin(r, 1);
    }
    let d = &opt().donors;
    if d.is_empty() {
        return r;
    }
    let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
    let men = u64::from_le_bytes(r[8..16].try_into().unwrap()) ^ u64::from_le_bytes(r[16..24].try_into().unwrap()).rotate_left(29);
    let d = &d[occ.count_ones() as usize];
    let h = (occ ^ men.rotate_left(17)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    &d[((h ^ h >> 32).wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 33) as usize % d.len()]
}

/// Form M: the rows of both perspectives, `base` on. Returns how many: facts can differ in number between the two, and
/// the shorter list is filled with `pad`, a row that stays zero.
pub fn fill(r: &Rec, base: usize, out: &mut [&mut [u32]; 2]) -> usize {
    let r = source(r);
    let mut n = [0; 2];
    let bb = [seen(r, 0), seen(r, 1)];
    for p in 0..2 {
        each(if own() > 0 { opt().sets } else { 0 }, &bb[p], |x| {
            out[p][n[p]] = (base + x) as u32;
            n[p] += 1;
        });
    }
    assert!(n[0] == n[1], "a fact holds for one side only");
    let at = n[0];
    let [a, b] = out;
    at + super::found::fill(&bb, base + own(), &mut [&mut a[at..], &mut b[at..]])
}

/// Form S: appends to `s.t`.
pub fn push(r: &Rec, s: &mut Sample) {
    let o = opt();
    if o.sets == 0 || !o.small {
        return;
    }
    each(o.sets, &seen(source(r), 0), |f| {
        if s.nt < MAX_THREATS {
            s.t[s.nt] = (WIDE_BASE + f) as u16;
            s.nt += 1;
        }
    });
}

/// The second set of heads?
pub fn second(r: &Rec) -> bool {
    let bb = seen(r, 0);
    match opt().heads {
        1 => bb[1][5] & 0xF0F0_F0F0_F0F0_F0F0 != 0,
        2 => (bb[0][0] << 8 & bb[1][0]).count_ones() >= 2,
        _ => false,
    }
}

/// What `--hot-plant` adds to the logit of the side to move's target. Odd under a change of sides.
pub fn planted(r: &Rec) -> f32 {
    let sum = |p: usize| {
        let bb = seen(r, p);
        let mut t = 0;
        for (i, m) in file_facts(bb[0][0], bb[1][0]).into_iter().enumerate() {
            bits(m, |s| t += if ((i * 8 + s) as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 63 == 1 { 1 } else { -1 });
        }
        t as f32
    };
    opt().plant * (sum(0) - sum(1))
}

/// `holdout <out.bin> <held.rfp> <train.rfp>...`: the records of `held` whose position is in none of the other files, and
/// that occur once, as 32-byte records.
pub(crate) fn cmd_holdout(args: &[String]) {
    use std::collections::HashMap;
    let key = |r: &Rec| -> [u8; 25] { std::array::from_fn(|i| if i < 24 { r[i] } else { r[27] }) };
    let mut m: HashMap<[u8; 25], bool> = HashMap::new();
    crate::packed::for_each_record(&args[1], |r| {
        m.entry(key(r)).and_modify(|x| *x = false).or_insert(true);
    });
    for t in &args[2..] {
        crate::packed::for_each_record(t, |r| {
            if let Some(x) = m.get_mut(&key(r)) {
                *x = false;
            }
        });
    }
    let (mut out, mut n) = (Vec::new(), 0);
    crate::packed::for_each_record(&args[1], |r| {
        n += 1;
        if m[&key(r)] {
            out.extend_from_slice(r);
        }
    });
    println!("holdout: {} of {n} kept", out.len() / 32);
    std::fs::write(&args[0], out).unwrap();
}

/// `rights <file>...` (game order): how often a king and a rook stand at home although one of them has moved before in this
/// game, so that the board does not show that the right to castle is gone. A right is taken to exist where both stand at
/// home in a game's first record.
pub(crate) fn cmd_rights(args: &[String]) {
    for path in args {
        let (mut prev, mut right) = (None::<Rec>, [false; 4]);
        let (mut all, mut games, mut home, mut lost, mut home_any, mut lost_any) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        // By men on the board: 32 to 29, 28 to 25, 24 to 17, fewer. All positions, and those with a right lost unseen.
        let mut by = [[0u64; 2]; 4];
        // Lost for the first record's sake: king or rook away from home there, back later.
        let (mut away, mut early) = ([false; 4], 0u64);
        crate::packed::for_each_record(path, |r| {
            let bb = boards(r);
            let at = [0, 1, 2, 3].map(|i| {
                let (c, k) = (i / 2, 4 + 56 * (i / 2));
                bb[c][5] >> k & 1 == 1 && bb[c][3] >> (if i % 2 == 0 { k + 3 } else { k - 4 }) & 1 == 1
            });
            if prev.is_none_or(|p| crate::packed::starts_game(&p, r)) {
                right = [true; 4];
                away = at.map(|a| !a);
                games += 1;
            }
            let (mut h, mut l) = (0, 0);
            for i in 0..4 {
                right[i] &= at[i];
                h += at[i] as u64;
                l += (at[i] && !right[i]) as u64;
            }
            all += 1;
            home += h;
            lost += l;
            home_any += (h > 0) as u64;
            lost_any += (l > 0) as u64;
            let later = (0..4).any(|i| at[i] && !right[i] && !away[i]);
            early += (l > 0 && !later) as u64;
            let b = match bb.iter().flatten().map(|b| b.count_ones()).sum::<u32>() { 29.. => 0, 25.. => 1, 17.. => 2, _ => 3 };
            by[b][0] += 1;
            by[b][1] += (l > 0) as u64;
            prev = Some(*r);
        });
        println!("{path}: {all} positions, {games} games; at home {home} ({home_any} positions), of these the right lost {lost} ({lost_any} positions, {:.3}%)", 100.0 * lost_any as f64 / all as f64);
        println!("  of them already away from home in the game's first record: {early} ({:.3}% of all positions)", 100.0 * early as f64 / all as f64);
        for (name, [n, l]) in ["29-32", "25-28", "17-24", "2-16"].into_iter().zip(by) {
            println!("  {name} men: {n} positions, lost unseen {l} ({:.3}% of these, {:.3}% of all)", 100.0 * l as f64 / n.max(1) as f64, 100.0 * l as f64 / all as f64);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(fen: &str) -> Rec {
        crate::encode(&format!("{fen} | 0 | 0.5")).unwrap()
    }
    fn facts(sets: u8, fen: &str, p: usize) -> Vec<usize> {
        let mut v = vec![];
        each(sets, &seen(&rec(fen), p), |f| v.push(f));
        v.sort();
        v
    }

    /// Facts of files against a walk over the squares, and the two sides against each other.
    #[test]
    fn files_by_walking() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..20_000 {
            let mut r = || {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x
            };
            let o = r() & r() & r() & 0x00FF_FFFF_FFFF_FF00;
            let e = r() & r() & r() & 0x00FF_FFFF_FFFF_FF00 & !o;
            let has = |b: u64, f: i32, r: i32| (0..8).contains(&f) && (0..8).contains(&r) && b >> (r * 8 + f) & 1 == 1;
            let got = file_facts(o, e);
            for f in 0..8i32 {
                let n = |b: u64, f: i32| (0..8).filter(|&r| has(b, f, r)).count();
                let free = |b: u64, foe: u64, d: i32| (0..8).any(|r| has(b, f, r) && !(0..8).any(|q| (q - r) * d > 0 && (-1..2).any(|g| has(foe, f + g, q))));
                let want = [
                    free(o, e, 1), free(e, o, -1),
                    n(o, f) > 0 && n(o, f - 1) + n(o, f + 1) == 0, n(e, f) > 0 && n(e, f - 1) + n(e, f + 1) == 0,
                    n(o, f) > 1, n(e, f) > 1, n(o, f) == 0, n(e, f) == 0,
                    (0..7).any(|r| has(o, f, r) && has(e, f, r + 1)),
                ];
                for i in 0..9 {
                    assert_eq!(got[i] >> f & 1 == 1, want[i], "fact {i} file {f} {o:x} {e:x}");
                }
            }
        }
    }

    #[test]
    fn known_position_and_symmetry() {
        // White: Kg1, Qd1, Pf2 g2 h2 a4; Black: Kg8, Rd8, Nf4, Pf7 g7 h7 a5.
        let (a, b) = ("3r2k1/5ppp/8/p7/P4n2/8/5PPP/3Q2K1 w - - 0 1", "3q2k1/5ppp/8/p4N2/P7/8/5PPP/3R2K1 b - - 0 1");
        for sets in [1, 2, 4, 8, 16, 31] {
            for p in 0..2 {
                assert_eq!(facts(sets, a, p), facts(sets, b, p), "colours swapped, sets {sets}");
                assert_eq!(facts(sets, a, p).len(), facts(sets, a, 1 - p).len());
            }
        }
        // Seen with the king on file b (g mirrored): pawns on files a, b, c and h.
        let v = facts(1, a, 0);
        let want: Vec<usize> = [(2, 7), (3, 7), (6, 3), (6, 4), (6, 5), (6, 6), (7, 3), (7, 4), (7, 5), (7, 6), (8, 7)].map(|(i, f)| i * 8 + f).to_vec();
        assert_eq!(v, want);
        // Loose: the queen is attacked by a rook and covered by nothing: both facts. The rook the same with "not
        // covered" only; the knight is not attacked.
        let at = |c: usize, k: usize, i: usize| FILES + KING + MOB + ((c * 5 + k) * 2 + i) * 3;
        let l = facts(8, a, 0);
        assert!(l.contains(&at(0, 4, 0)) && l.contains(&at(0, 4, 1)) && l.contains(&at(1, 3, 0)) && !l.contains(&at(1, 3, 1)), "{l:?}");
        // g2 is hit by the knight and covered by the king alone; so are e2, h3 covered by a pawn.
        let k = facts(2, a, 0);
        assert!(k.iter().all(|&f| (FILES..FILES + KING).contains(&f)) && k.len() >= 6, "{k:?}");
    }
}
