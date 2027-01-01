//! Prices of the hot rows (docs/cheap-inputs-2027-01-01.md): an evaluation works out the facts, finds what changed and
//! adds the rows, all zero, so the search is the same. Chosen when built: `HOT_SETS` (1 files, 2 king, 4 mob, 8 loose,
//! 16 ctrl, added up) and `HOT_FORM` (1 M: 512 columns, 2 L: 64, 3 S: the first small layer, 4: the facts alone).
//! Without them nothing of this is built in. The facts are those of `tools/nnue-trainer/src/hot.rs`.

use super::{changed, place, Extra, Found, Line, Rows, Seen, COLS, NOT_A, NOT_H, WORDS};
use crate::bitboard::{bishop_attacks, king_attacks, knight_attacks, rook_attacks, BoardBB};
use crate::hugemem::HugeBuf;

const fn number(s: Option<&str>) -> u32 {
    match s {
        Some(s) => (s.as_bytes()[0] - b'0') as u32 * if s.len() > 1 { 10 } else { 1 } + if s.len() > 1 { (s.as_bytes()[1] - b'0') as u32 } else { 0 },
        None => 0,
    }
}
/// The embedded net has the rows for the facts of files, on the relations' columns (else `pairs` has them).
pub(crate) const HAVE: bool = super::HAS.files && !super::pairs::FACTS;
/// Their number in the net's file.
pub(super) const TAIL: usize = if HAVE { FILES } else { 0 };
pub(crate) const SETS: u32 = if HAVE { 1 } else { number(option_env!("HOT_SETS")) };
pub(crate) const FORM: u32 = if HAVE { 5 } else { number(option_env!("HOT_FORM")) };
pub(crate) const ON: bool = SETS != 0 && super::ON;
/// Form 5: as M, but the rows lie behind the relations' and go through the same pass over the sums. Not for `mob`.
pub(crate) const JOINED: bool = ON && FORM == 5;

pub(super) const FILES: usize = 72;
const KING: usize = 76;
const MOB: usize = 256;
const LOOSE: usize = 60;
pub(crate) const ROWS: usize = FILES + KING + MOB + LOOSE + 320;
/// Words of facts: two of files, two of kings, one of loose pieces, five of squares.
const WORDS_OF: [usize; 10] = [1, 1, 2, 2, 8, 16, 16, 16, 16, 16];
/// Words that are kept: the facts of files alone take two, which fit where `Seen` has room anyway.
const N: usize = if !ON { 0 } else if SETS == 1 { 2 } else { 10 };
const MOB_N: usize = if ON && SETS & 4 != 0 { 64 } else { 0 };

/// What holds in a position, as white sees it; `mob` by square, 255 for none.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Facts {
    mob: [u8; MOB_N],
    bits: [u64; N],
}
impl Facts {
    pub(crate) const EMPTY: Facts = Facts { mob: [255; MOB_N], bits: [0; N] };
}

/// Row of each bit, by perspective and mirroring.
static ROW: [[[u16; 64 * 10]; 2]; 2] = {
    let mut t = [[[0u16; 640]; 2]; 2];
    let (mut p, mut m) = (0, 0);
    while p < 2 {
        let mut b = 0;
        while b < 640 {
            let (w, i) = (b / 64, b % 64);
            let file = |x: usize| if m == 1 { x ^ 7 } else { x };
            let _ = file;
            let f = if m == 1 { i ^ 7 } else { i };
            t[p][m][b] = match w {
                // Facts of files in pairs own, enemy, and the blocked ones.
                0 => (((i / 8) ^ p) * 8 + f % 8) as u16,
                1 => if i < 8 { (64 + f % 8) as u16 } else { 0 },
                2 | 3 => if i < 38 { (FILES + ((w - 2) ^ p) * 38 + i) as u16 } else { 0 },
                4 => if i < 60 { (FILES + KING + MOB + ((i / 30) ^ p) * 30 + i % 30) as u16 } else { 0 },
                _ => {
                    let set = if w < 7 { (w - 5) ^ p } else if w < 9 { 2 + ((w - 7) ^ p) } else { 4 };
                    (FILES + KING + MOB + LOOSE + set * 64 + if p == 1 { f ^ 56 } else { f }) as u16
                }
            };
            b += 1;
        }
        m += 1;
        if m == 2 {
            m = 0;
            p += 1;
        }
    }
    t
};

/// The facts of files of a board with the pawns `o` and `e`, as white sees them, and the row of bit `b` of word `w` for
/// perspective `p`, its king on files e-h or not.
#[inline(always)]
pub(super) fn pawn_facts(o: u64, e: u64) -> [u64; 2] {
    let near = |f: u64| (f << 1 | f >> 1) & 0xFF;
    let (a, z) = (up(o << 8), down(e >> 8));
    let (fo, fe) = (files(o), files(e));
    let all = [files(o & !wide(z)), files(e & !wide(a)), fo & !near(fo), fe & !near(fe), files(o & a), files(e & up(e << 8)), !fo & 0xFF, !fe & 0xFF];
    [all.iter().rev().fold(0, |x, y| x << 8 | y), files(o << 8 & e)]
}
#[inline(always)]
pub(super) fn pawn_row(p: usize, mirror: bool, w: usize, b: usize) -> usize {
    ROW[p][mirror as usize][w * 64 + b] as usize
}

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
    x | (x & NOT_A) >> 1 | (x & NOT_H) << 1
}
fn files(x: u64) -> u64 {
    down(x) & 0xFF
}

/// The facts of a board; `att`: its attack sets by square.
#[inline(always)]
pub(super) fn facts(b: &BoardBB, s: &mut Seen) {
    let (f, att) = (&mut s.hot, &s.att);
    let p = &b.pieces;
    let (o, e) = (p[0][0], p[1][0]);
    if SETS & 1 != 0 {
        f.bits[..2].copy_from_slice(&pawn_facts(o, e));
    }
    if SETS & !1 == 0 {
        return;
    }
    let pawn = [(o << 7) & NOT_H | (o << 9) & NOT_A, (e >> 9) & NOT_H | (e >> 7) & NOT_A];
    let occ = b.occ[0] | b.occ[1];
    let mut hit = [[0u64; 6]; 2];
    if SETS & 4 != 0 {
        f.mob = [255; MOB_N];
    }
    for c in 0..2 {
        hit[c][0] = pawn[c];
        let free = !b.occ[c] & !pawn[1 - c];
        for k in 1..5 {
            let mut x = p[c][k];
            while x != 0 {
                let q = x.trailing_zeros() as usize;
                x &= x - 1;
                let a = att[q];
                hit[c][k] |= a;
                if SETS & 4 != 0 {
                    f.mob[q] = (a & free).count_ones() as u8;
                }
            }
        }
        hit[c][5] = king_attacks(p[c][5].trailing_zeros() as usize & 63);
    }
    let men = [0, 1].map(|c| hit[c][1] | hit[c][2] | hit[c][3] | hit[c][4]);
    let all = [0, 1].map(|c| men[c] | hit[c][0] | hit[c][5]);
    if SETS & 2 != 0 {
        for c in 0..2 {
            let (k, foe) = (p[c][5].trailing_zeros() as usize & 63, &hit[1 - c]);
            let ring = hit[c][5] & all[1 - c];
            let near = o | e;
            let open = (bishop_attacks(k, near) | rook_attacks(k, near)).count_ones() / 2;
            let (d, r) = (bishop_attacks(k, occ), rook_attacks(k, occ));
            let safe = !all[c] & !b.occ[1 - c];
            let mut w = 1u64 << ring.count_ones() | 1 << (9 + (ring & !men[c] & !hit[c][0]).count_ones()) | 1 << (18 + open.min(15));
            for (i, from) in [knight_attacks(k), d, r, d | r].into_iter().enumerate() {
                w |= ((from & safe & foe[i + 1] != 0) as u64) << (34 + i);
            }
            f.bits[2 + c] = w;
        }
    }
    if SETS & 8 != 0 {
        let mut w = 0u64;
        for c in 0..2 {
            let (foe, bare) = (&hit[1 - c], all[1 - c] & !all[c]);
            let (minor, rook) = (foe[0] | foe[1] | foe[2], foe[0] | foe[1] | foe[2] | foe[3]);
            for (k, lesser) in [0, foe[0], foe[0], minor, rook].into_iter().enumerate() {
                for (i, m) in [bare, lesser].into_iter().enumerate() {
                    let n = (p[c][k] & m).count_ones().min(3);
                    w |= (1u64 << n >> 1) << (((c * 5 + k) * 2 + i) * 3);
                }
            }
        }
        f.bits[4] = w;
    }
    if SETS & 16 != 0 {
        f.bits[5..].copy_from_slice(&[pawn[0], pawn[1], men[0] & !men[1], men[1] & !men[0], men[0] & men[1]]);
    }
}

/// Rows of zeros as the kernels read them.
/// (`HOT_RANDOM`: of small numbers, for the tests that compare updated sums with fresh ones.)
pub(super) fn zero(w: &mut [Line]) {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for line in w {
        for p in 0..64 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let v = if option_env!("HOT_RANDOM").is_some() { (x >> 40) as u8 % 9 } else { 0 };
            line.0[p] = v ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
        }
    }
}

/// Puts the rows of what changed into the relations' lists, both sides at once: a fact holds for both or for neither, so
/// the lists stay equally long.
#[inline(always)]
pub(super) fn join(old: &Seen, new: &Seen, l: &mut super::Lists) {
    // Three evaluations in four change no fact.
    if new.hot.bits == old.hot.bits {
        return;
    }
    let base = super::first_hot() as u32;
    let map = [0, 1].map(|p| &ROW[p][new.mirror[p] as usize]);
    assert!(l.gone <= l.n && l.n <= super::ROOM - super::LIST - 32);
    for w in 0..N {
        if SETS as usize & WORDS_OF[w] == 0 {
            continue;
        }
        let is = new.hot.bits[w];
        let mut x = is ^ old.hot.bits[w];
        while x != 0 {
            let i = x.trailing_zeros() as usize;
            x &= x - 1;
            let came = is >> i & 1 == 1;
            for p in 0..2 {
                let (r, row) = (&mut l.row[p], (base + map[p][w * 64 + i] as u32) * COLS as u32);
                if came {
                    r[super::AHEAD + l.n] = row;
                } else {
                    // What goes takes the place of the first that came, which moves to the end.
                    r[super::AHEAD + l.n] = r[super::AHEAD + l.gone];
                    r[super::AHEAD + l.gone] = row;
                }
            }
            l.gone += !came as usize;
            l.n += 1;
        }
    }
}

/// The rows, zero, in each form's storage.
#[derive(Clone)]
pub(crate) struct Table {
    m: Rows,
    l: HugeBuf<Line>,
}
impl Table {
    pub(crate) fn zero() -> Self {
        // SAFETY: all-zero is valid.
        let (mut w, l) = unsafe { (crate::nnue::head::hot_table::<Line>(ROWS * COLS / 64), crate::nnue::head::hot_table::<Line>(ROWS)) };
        zero(&mut w[..ROWS * COLS / 64]);
        let _ = place(0);
        Table { m: Rows { w, hot: None, xray: None, pairs: None, direct: None }, l }
    }

    /// Takes the sums of perspective `p`, which stand for `old`, to `new`.
    ///
    /// # Safety
    /// `sum` is valid and nobody else's.
    #[inline(always)]
    pub(crate) unsafe fn step(&self, old: &Seen, new: &Seen, p: usize, sum: *mut Extra) {
        if JOINED {
            return;
        }
        if FORM == 3 {
            if p == 0 {
                self.small(new);
            }
            return;
        }
        if FORM == 4 {
            std::hint::black_box(&new.hot.bits);
            return;
        }
        // No branch for each word: most changes are none. Both lists grow in one array of their own, never cleared.
        let (mut na, mut ns) = (0, 0);
        let mut diff = [0u64; N];
        let mut any = 0;
        for w in 0..N {
            if SETS as usize & WORDS_OF[w] != 0 {
                diff[w] = new.hot.bits[w] ^ old.hot.bits[w];
                any |= diff[w];
            }
        }
        let mob = if SETS & 4 != 0 { mob_changed(old, new) } else { 0 };
        if any | mob == 0 {
            return;
        }
        let mut adds: [std::mem::MaybeUninit<u32>; 400] = [const { std::mem::MaybeUninit::uninit() }; 400];
        let mut subs: [std::mem::MaybeUninit<u32>; 400] = [const { std::mem::MaybeUninit::uninit() }; 400];
        let unit = if FORM == 1 { COLS } else { 64 } as u32;
        let map = &ROW[p][new.mirror[p] as usize];
        for w in 0..N {
            let (mut x, is) = (diff[w], new.hot.bits[w]);
            while x != 0 {
                let i = x.trailing_zeros() as usize;
                x &= x - 1;
                let (row, came) = (map[w * 64 + i] as u32 * unit, (is >> i & 1) as usize);
                adds[na].write(row);
                subs[ns].write(row);
                na += came;
                ns += 1 - came;
            }
        }
        let mut x = mob;
        while x != 0 {
            let s = x.trailing_zeros() as usize;
            x &= x - 1;
            let row = |code: u8, m: u8| {
                let (c, k) = ((code >> 3) as usize & 1 ^ p, (code & 7) as usize);
                (FILES + KING + c * 128 + (k.max(1) - 1 & 3) * 32 + (m & 31) as usize) as u32 * unit
            };
            adds[na].write(row(new.codes[s], new.hot.mob[s]));
            na += (new.hot.mob[s] != 255) as usize;
            subs[ns].write(row(old.codes[s], old.hot.mob[s]));
            ns += (old.hot.mob[s] != 255) as usize;
        }
        // SAFETY: the first `na` and `ns` were written.
        let (adds, subs) = unsafe { (std::slice::from_raw_parts(adds.as_ptr() as *const u32, na), std::slice::from_raw_parts(subs.as_ptr() as *const u32, ns)) };
        if option_env!("HOT_COUNT").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
            static C: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
            C[1].fetch_add((na + ns) as u64, Relaxed);
            C[2].fetch_add((na + ns > 0) as u64, Relaxed);
            let n = C[0].fetch_add(1, Relaxed) + 1;
            if n % (1 << 19) == 0 {
                eprintln!("hot {SETS}: rows changed an evaluation and side {:.2}, some changed {:.3}", C[1].load(Relaxed) as f64 / n as f64, C[2].load(Relaxed) as f64 / n as f64);
            }
        }
        if na + ns == 0 {
            return;
        }
        if FORM == 1 {
            // SAFETY: per the caller; the rows are in the table.
            unsafe { self.m.sum(sum, sum, Found { subs, adds }) };
        } else {
            // SAFETY: per the caller.
            let to: &mut [i16; 64] = (unsafe { &mut (&mut (*sum).0)[..64] }).try_into().unwrap();
            let mut v = *to;
            for &r in adds {
                let row = &self.l[r as usize / 64].0;
                for i in 0..64 {
                    v[i] = v[i].wrapping_add(row[i] as i8 as i16);
                }
            }
            for &r in subs {
                let row = &self.l[r as usize / 64].0;
                for i in 0..64 {
                    v[i] = v[i].wrapping_sub(row[i] as i8 as i16);
                }
            }
            *to = v;
        }
    }

    /// Form S: the sum of 16 bytes for each fact, thrown away.
    #[inline(always)]
    fn small(&self, new: &Seen) {
        let mut v = [0i16; 16];
        let map = &ROW[0][new.mirror[0] as usize];
        let mut add = |r: usize| {
            let row: &[u8; 16] = self.l[r / 4].0[r % 4 * 16..][..16].try_into().unwrap();
            for i in 0..16 {
                v[i] = v[i].wrapping_add(row[i] as i8 as i16);
            }
        };
        for w in 0..N {
            if SETS as usize & WORDS_OF[w] != 0 {
                let mut x = new.hot.bits[w];
                while x != 0 {
                    add(map[w * 64 + x.trailing_zeros() as usize] as usize);
                    x &= x - 1;
                }
            }
        }
        if SETS & 4 != 0 {
            let mut x = new.occ;
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                if new.hot.mob[s] != 255 {
                    add(FILES + KING + (new.codes[s] as usize >> 3) * 128 + ((new.codes[s] as usize & 7) - 1 & 3) * 32 + (new.hot.mob[s] & 31) as usize);
                }
            }
        }
        std::hint::black_box(v);
    }
}

#[inline(always)]
fn mob_changed(old: &Seen, new: &Seen) -> u64 {
    let _ = changed;
    let mut m = 0;
    for r in 0..8 {
        let g = |s: &Seen| {
            let at = r * 8;
            (u64::from_le_bytes(s.hot.mob[at..at + 8].try_into().unwrap()), u64::from_le_bytes(s.codes[at..at + 8].try_into().unwrap()))
        };
        let ((a, ca), (b, cb)) = (g(old), g(new));
        // A byte counts if the number differs, or the piece where there is one.
        let d = (a ^ b) | (ca ^ cb) & !(a & b & 0x8080_8080_8080_8080).wrapping_shr(7).wrapping_mul(255);
        let d = (d | (d & 0x7F7F_7F7F_7F7F_7F7F) + 0x7F7F_7F7F_7F7F_7F7F) & 0x8080_8080_8080_8080;
        m |= (d >> 7).wrapping_mul(0x0102_0408_1020_4080) >> 56 << (r * 8);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// For comparing with the trainer (research/cheap-inputs/agree.sh): 2,000 positions from random games that start at the
    /// bench positions, and the embedded net's evaluations.
    #[test]
    #[ignore = "a tool"]
    fn agreement() {
        use crate::{tt::splitmix64, Board};
        let net = std::sync::Arc::new(crate::nnue::Network::embedded_as_file());
        let (mut seed, mut left, mut moves) = (3, 2000, Vec::new());
        for fen in crate::uci::BENCH_FENS.iter().cycle() {
            let mut b = Board::new();
            b.set_fen(fen);
            b.attach_nnue(Some(net.clone()));
            for _ in 0..splitmix64(&mut seed) % 30 {
                b.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                b.make_move(moves[(splitmix64(&mut seed) >> 1) as usize % moves.len()]);
            }
            println!("EVAL {} | {}", crate::tune::board_to_fen(&b), b.nnue.as_ref().unwrap().evaluate_board(&b));
            left -= 1;
            if left == 0 {
                break;
            }
        }
    }

    #[test]
    fn mobility_changes() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut r = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 30) % n
        };
        if !ON || SETS & 4 == 0 {
            return;
        }
        for _ in 0..20_000 {
            let (mut a, mut b) = (Seen::EMPTY, Seen::EMPTY);
            for s in 0..64 {
                let mut one = |z: &mut Seen| {
                    z.codes[s] = r(13) as u8;
                    z.hot.mob[s] = if r(2) == 0 { 255 } else { r(28) as u8 };
                };
                one(&mut a);
                one(&mut b);
                if r(4) > 0 {
                    (b.codes[s], b.hot.mob[s]) = (a.codes[s], a.hot.mob[s]);
                }
            }
            let must = (0..64).filter(|&s| {
                let (m, n) = (a.hot.mob[s], b.hot.mob[s]);
                m != n || m != 255 && a.codes[s] != b.codes[s]
            }).fold(0u64, |m, s| m | 1 << s);
            let got = mob_changed(&a, &b);
            assert_eq!(got & must, must);
            assert!((got & !must).count_ones() <= 64);
        }
    }

    /// The table of rows sends each bit to one row, and both sides' views use the same rows.
    #[test]
    fn rows_are_apart() {
        for p in 0..2 {
            for m in 0..2 {
                let valid = |b: &usize| match b / 64 { 1 => b % 64 < 8, 2 | 3 => b % 64 < 38, 4 => b % 64 < 60, _ => true };
                let mut v: Vec<u16> = (0..640).filter(valid).map(|b| ROW[p][m][b]).collect();
                v.sort();
                let want: Vec<u16> = (0..ROWS as u16).filter(|r| !(FILES + KING..FILES + KING + MOB).contains(&(*r as usize))).collect();
                assert_eq!(v, want);
            }
        }
    }
}
