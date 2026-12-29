//! Which relations between pieces explain the mistakes of a net? (docs/input-discovery-2026-12-29.md)
//! Input, one position a line: `game;kind;depth;alpha;parent fen|-;fen;truth1;truth2;best1;best2;new;newq;old;oldq`
//! (truths in expected points for the side to move, values in cp). `rustc -C opt-level=3 -C target-cpu=native`.
//!   screen fit DATA [opts]     families alone and on top of the base
//!   screen rows DATA           rows changed by one move, table sizes
//!   screen boost DATA [opts]   trees over single relations, summed: lets data choose the products
use std::collections::HashMap;
use std::sync::Mutex;

pub type Id = u64;
const EMPTY: u8 = 12;
const NOKIND: usize = 7;
pub const NAMES: [&str; 31] = [
    "cal", "pst", "atk", "pawnpair", "pk", "xray", "empty", "kzone", "mobility", "attdef", "offset", "pairsq", "matcol", "last", "state", "fork",
    "converge", "chain", "overload", "passer", "twostep", "atkdef", "atkphase", "sqctl", "push", "blocked", "oppking", "files", "shuffled", "kingpawn", "one",
];

pub struct V {
    b: [u8; 64],
    occ: u64,
    side: [u64; 2],
    att: [u64; 64],
    k: [usize; 2],
    n: [[u8; 64]; 2],     // attackers of a square, by side
    least: [[u8; 64]; 2], // cheapest of them, NOKIND for none
    pawn: [u64; 2],
    stm: bool,
    phase: usize,
}

struct Meta {
    clock: usize,
    castle: [bool; 4], // own K, own Q, opp K, opp Q in white's view
    ep: bool,
    mv: Option<(usize, usize, u8, u8)>, // white's view: from, to, piece, captured
}

pub struct Raw {
    b: [u8; 64], // white's view, 0-5 white
    white: bool,
    castle: [bool; 4],
    ep: bool,
    clock: usize,
}

fn parse(f: &str) -> Raw {
    let p: Vec<&str> = f.split(' ').collect();
    let mut b = [EMPTY; 64];
    for (r, row) in p[0].split('/').enumerate() {
        let mut x = 0;
        for c in row.chars() {
            if let Some(d) = c.to_digit(10) {
                x += d as usize;
            } else {
                let k = "pnbrqk".find(c.to_ascii_lowercase()).unwrap() as u8;
                b[(7 - r) * 8 + x] = k + if c.is_ascii_uppercase() { 0 } else { 6 };
                x += 1;
            }
        }
    }
    let c = p[2];
    Raw { b, white: p[1] == "w", castle: [c.contains('K'), c.contains('Q'), c.contains('k'), c.contains('q')], ep: p[3] != "-", clock: p[4].parse().unwrap_or(0) }
}

fn ray(b: &[u8; 64], s: usize, dx: i32, dy: i32) -> (u64, Option<usize>) {
    let (mut x, mut y, mut m) = ((s % 8) as i32 + dx, (s / 8) as i32 + dy, 0u64);
    while (0..8).contains(&x) && (0..8).contains(&y) {
        let t = (y * 8 + x) as usize;
        m |= 1 << t;
        if b[t] != EMPTY {
            return (m, Some(t));
        }
        x += dx;
        y += dy;
    }
    (m, None)
}
const DIRS: [(i32, i32); 8] = [(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (-1, 0), (0, 1), (0, -1)];
fn dirs(kind: u8) -> &'static [(i32, i32)] {
    match kind {
        2 => &DIRS[..4],
        3 => &DIRS[4..],
        4 => &DIRS,
        _ => &[],
    }
}
fn hop(s: usize, l: &[(i32, i32)]) -> u64 {
    let mut m = 0;
    for (dx, dy) in l {
        let (x, y) = ((s % 8) as i32 + dx, (s / 8) as i32 + dy);
        if (0..8).contains(&x) && (0..8).contains(&y) {
            m |= 1u64 << (y * 8 + x);
        }
    }
    m
}
const KN: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
fn attacks(b: &[u8; 64], s: usize, code: u8) -> u64 {
    match code {
        0 => hop(s, &[(1, 1), (-1, 1)]),
        6 => hop(s, &[(1, -1), (-1, -1)]),
        1 | 7 => hop(s, &KN),
        5 | 11 => hop(s, &DIRS),
        c => dirs(c % 6).iter().fold(0, |m, d| m | ray(b, s, d.0, d.1).0),
    }
}
struct Bits(u64);
impl Iterator for Bits {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        (self.0 != 0).then(|| {
            let i = self.0.trailing_zeros() as usize;
            self.0 &= self.0 - 1;
            i
        })
    }
}

/// The board as colour `c` sees it: own pieces 0-5 move up, own king on files e-h. Also the square map.
fn view(r: &Raw, c: usize) -> (V, usize) {
    let code = |p: u8| if p == EMPTY { EMPTY } else if c == 1 { (p + 6) % 12 } else { p };
    let ks = r.b.iter().position(|&p| p == if c == 0 { 5 } else { 11 }).unwrap();
    let f = (if c == 1 { 56 } else { 0 }) ^ (if ks % 8 < 4 { 7 } else { 0 });
    let mut b = [EMPTY; 64];
    let mut v = V { b, occ: 0, side: [0; 2], att: [0; 64], k: [0; 2], n: [[0; 64]; 2], least: [[NOKIND as u8; 64]; 2], pawn: [0; 2], stm: (c == 0) == r.white, phase: 0 };
    let mut ph = 0;
    for s in 0..64 {
        let p = code(r.b[s]);
        b[s ^ f] = p;
        if p != EMPTY {
            v.occ |= 1 << (s ^ f);
            v.side[p as usize / 6] |= 1 << (s ^ f);
            ph += [0, 1, 1, 2, 4, 0][p as usize % 6];
            if p % 6 == 5 {
                v.k[p as usize / 6] = s ^ f;
            }
            if p % 6 == 0 {
                v.pawn[p as usize / 6] |= 1 << (s ^ f);
            }
        }
    }
    v.b = b;
    v.phase = (ph as usize).min(24) / 3;
    for s in Bits(v.occ) {
        let p = b[s];
        v.att[s] = attacks(&b, s, p);
        let c = p as usize / 6;
        for t in Bits(v.att[s]) {
            v.n[c][t] += 1;
            v.least[c][t] = v.least[c][t].min(p % 6);
        }
    }
    (v, f)
}

fn key(level: usize, parts: &[usize]) -> Id {
    let mut k = 0;
    for &p in parts {
        debug_assert!(p < 80);
        k = k * 81 + p as u64 + 1;
    }
    k | (level as u64) << 60
}
fn level(id: Id) -> usize {
    (id >> 60) as usize
}
fn dist(a: usize, b: usize) -> usize {
    (a % 8).abs_diff(b % 8).max((a / 8).abs_diff(b / 8))
}

fn emit(fam: usize, v: &V, m: &Meta, flip: usize, white: bool, o: &mut Vec<Id>) {
    let c = |s: usize| v.b[s] as usize;
    let mut e = |l: usize, p: &[usize]| o.push(key(l, p));
    let defended = |t: usize| (v.n[c(t) / 6][t] > 0) as usize;
    let (dx, dy) = (|a: usize, b: usize| b % 8 + 7 - a % 8, |a: usize, b: usize| b / 8 + 7 - a / 8);
    match NAMES[fam] {
        "pst" => {
            for s in Bits(v.occ) {
                e(0, &[c(s), s]);
                e(1, &[c(s), s, v.k[0]]);
            }
        }
        "atk" => {
            for s in Bits(v.occ) {
                for t in Bits(v.att[s] & v.occ) {
                    if c(t) % 6 != 5 {
                        e(0, &[c(s), c(t)]);
                        e(1, &[c(s), c(t), t]);
                        e(2, &[c(s), c(t), s, t]);
                    }
                }
            }
        }
        "pawnpair" => {
            let p: Vec<usize> = Bits(v.pawn[0] | v.pawn[1]).collect();
            for (i, &s) in p.iter().enumerate() {
                for &t in &p[i + 1..] {
                    if (s % 8).abs_diff(t % 8) <= 1 {
                        e(0, &[c(s), c(t), dx(s, t), dy(s, t)]);
                        e(1, &[c(s), c(t), s, t]);
                    }
                }
            }
        }
        "pk" | "kingpawn" => {
            let p: Vec<usize> = Bits(v.pawn[0] | v.pawn[1] | 1 << v.k[0] | 1 << v.k[1]).collect();
            for (i, &s) in p.iter().enumerate() {
                for &t in &p[i + 1..] {
                    if NAMES[fam] == "pk" || c(s) % 6 == 5 || c(t) % 6 == 5 {
                        e(0, &[c(s), c(t), dx(s, t), dy(s, t)]);
                        e(1, &[c(s), c(t), s, t]);
                    }
                }
            }
        }
        "xray" => {
            for s in Bits(v.occ) {
                for &(x, y) in dirs(c(s) as u8 % 6) {
                    if let (_, Some(f)) = ray(&v.b, s, x, y) {
                        if let (_, Some(g)) = ray(&v.b, f, x, y) {
                            e(0, &[c(s), c(f), c(g)]);
                            e(1, &[c(s), c(f), c(g), g]);
                            e(2, &[c(s), s, c(f), f, c(g), g]);
                        }
                    }
                }
            }
        }
        "empty" => {
            for s in Bits(v.occ) {
                for t in Bits(v.att[s] & !v.occ) {
                    e(0, &[c(s), t]);
                    e(1, &[c(s), s, t]);
                }
            }
        }
        "kzone" => {
            for k in 0..2 {
                let zone = hop(v.k[k], &DIRS) | 1 << v.k[k];
                let mut hit = vec![];
                for s in Bits(v.occ & !(1 << v.k[k])) {
                    for t in Bits(v.att[s]) {
                        if dist(t, v.k[k]) <= 2 {
                            e(0, &[c(s), k, dx(v.k[k], t), dy(v.k[k], t)]);
                        }
                    }
                    let z = (v.att[s] & zone).count_ones() as usize;
                    if z > 0 {
                        hit.push(c(s));
                        e(2, &[c(s), k, z.min(4), v.k[k]]);
                    }
                }
                hit.sort();
                for i in 0..hit.len() {
                    for j in i + 1..hit.len() {
                        e(1, &[hit[i], hit[j], k]);
                    }
                }
            }
        }
        "mobility" => {
            for s in Bits(v.occ) {
                if c(s) % 6 == 0 {
                    continue;
                }
                let us = c(s) / 6;
                let free = v.att[s] & !v.side[us];
                let safe = Bits(free).filter(|&t| v.least[1 - us][t] as usize >= (c(s) % 6).max(1)).count();
                let nopawn = Bits(free).filter(|&t| v.least[1 - us][t] != 0).count();
                e(0, &[c(s), free.count_ones() as usize]);
                e(1, &[c(s), nopawn, 64]);
                e(1, &[c(s), safe, 65]);
                e(2, &[c(s), s, safe.min(5)]);
            }
        }
        "attdef" => {
            for s in Bits(v.occ) {
                let us = c(s) / 6;
                let (a, d) = (v.n[1 - us][s] as usize, v.n[us][s] as usize);
                let (la, ld) = (v.least[1 - us][s] as usize, v.least[us][s] as usize);
                e(0, &[c(s), a.min(3), d.min(3)]);
                e(1, &[c(s), la, ld, a.min(2), d.min(2)]);
                e(2, &[c(s), s, la, (d > 0) as usize]);
            }
        }
        "offset" | "pairsq" => {
            let p: Vec<usize> = Bits(v.occ).collect();
            for (i, &s) in p.iter().enumerate() {
                for &t in &p[i + 1..] {
                    if NAMES[fam] == "offset" {
                        e(0, &[c(s), c(t), dx(s, t), dy(s, t)]);
                    } else {
                        e(0, &[c(s), c(t), s, t]);
                    }
                }
            }
        }
        "matcol" => {
            let mut n = [0; 12];
            for s in Bits(v.occ) {
                n[c(s)] += 1;
            }
            const LIGHT: u64 = 0x55AA_55AA_55AA_55AA;
            for s in Bits(v.occ) {
                if c(s) % 6 == 2 {
                    let m = if LIGHT >> s & 1 != 0 { LIGHT } else { !LIGHT };
                    let us = c(s) / 6;
                    let (a, b) = ((v.pawn[us] & m).count_ones() as usize, (v.pawn[1 - us] & m).count_ones() as usize);
                    e(0, &[us, a, b]);
                    e(0, &[us, a, 9 + n[us * 6]]);
                    let other = Bits(v.occ).any(|t| c(t) == (1 - us) * 6 + 2 && (LIGHT >> t & 1) != (LIGHT >> s & 1));
                    e(0, &[us, other as usize, n[6 * (1 - us) + 2], n[us * 6 + 2], n[4] + n[10] + n[3] + n[9]]);
                }
            }
            for i in 0..12 {
                if i % 6 != 5 {
                    e(1, &[i, n[i]]);
                    for j in i + 1..12 {
                        if j % 6 != 5 {
                            e(2, &[i, n[i], j, n[j]]);
                        }
                    }
                }
            }
        }
        "last" => {
            if let (true, Some((f, t, p, x))) = (v.stm, m.mv) {
                let p = if white { p } else { (p + 6) % 12 } as usize;
                let x = if x == EMPTY { 12 } else { x as usize % 6 };
                e(0, &[p, x]);
                e(1, &[p, t ^ flip]);
                e(2, &[p, f ^ flip, t ^ flip]);
            }
        }
        "state" => {
            let i = if white { 0 } else { 2 };
            let bits = m.castle[i] as usize + 2 * m.castle[i + 1] as usize;
            e(0, &[bits]);
            if bits != 0 {
                e(1, &[bits, v.k[0], v.phase]);
            }
            if v.stm {
                e(0, &[10 + m.ep as usize]);
                e(0, &[20 + (m.clock / 5).min(20)]);
                e(1, &[(m.clock / 10).min(10), 70, v.phase]);
                e(1, &[v.occ.count_ones() as usize, 71]);
            }
        }
        "fork" => {
            for s in Bits(v.occ) {
                let hit: Vec<usize> = Bits(v.att[s] & v.side[1 - c(s) / 6]).collect();
                for (i, &a) in hit.iter().enumerate() {
                    for &b in &hit[i + 1..] {
                        let (a, b) = if c(a) <= c(b) { (a, b) } else { (b, a) };
                        e(0, &[c(s), c(a), c(b)]);
                        e(1, &[c(s), s, c(a), c(b)]);
                        e(2, &[c(s), c(a), defended(a), c(b), defended(b)]);
                    }
                }
            }
        }
        "converge" => {
            for t in Bits(v.occ) {
                let mut l: Vec<usize> = Bits(v.occ).filter(|&s| v.att[s] >> t & 1 != 0).map(|s| c(s)).collect();
                l.sort();
                for i in 0..l.len() {
                    for j in i + 1..l.len() {
                        e(0, &[l[i], l[j], c(t)]);
                        e(1, &[l[i], l[j], c(t), t]);
                    }
                }
            }
        }
        "chain" => {
            for x in Bits(v.occ) {
                for a in Bits(v.att[x] & v.occ) {
                    for t in Bits(v.att[a] & v.occ & !(1 << x)) {
                        e(0, &[c(x), c(a), c(t)]);
                        e(1, &[c(x), c(a), c(t), a]);
                    }
                }
            }
        }
        "overload" => {
            for d in Bits(v.occ) {
                let us = c(d) / 6;
                let l: Vec<usize> = Bits(v.att[d] & v.side[us]).filter(|&t| v.n[1 - us][t] > 0).collect();
                for (i, &a) in l.iter().enumerate() {
                    if v.n[us][a] == 1 {
                        e(1, &[c(d), c(a), v.least[1 - us][a] as usize]);
                    }
                    for &b in &l[i + 1..] {
                        e(0, &[c(d), c(a).min(c(b)), c(a).max(c(b))]);
                    }
                }
            }
        }
        "passer" => {
            for s in Bits(v.pawn[0] | v.pawn[1]) {
                let us = c(s) / 6;
                let r = s / 8;
                let ahead = Bits(v.pawn[1 - us]).any(|t| (t % 8).abs_diff(s % 8) <= 1 && if us == 0 { t / 8 > r } else { t / 8 < r });
                if ahead {
                    continue;
                }
                let stop = if us == 0 { s + 8 } else { s.wrapping_sub(8) };
                let rr = if us == 0 { r } else { 7 - r };
                let ctl = (v.n[us][stop] > 0) as usize + 2 * (v.n[1 - us][stop] > 0) as usize;
                e(0, &[us, rr, c(stop), ctl]);
                e(1, &[us, rr, dist(stop, v.k[us]), dist(stop, v.k[1 - us]), v.phase / 3]);
                e(2, &[us, s, defended(s), (v.n[1 - us][s] > 0) as usize, c(stop) / 6]);
            }
        }
        "twostep" => {
            for s in Bits(v.occ) {
                let us = c(s) / 6;
                if c(s) % 6 == 0 || c(s) % 6 == 5 {
                    continue;
                }
                let mut b = v.b;
                b[s] = EMPTY;
                let (mut soft, mut hard) = (0u64, 0u64);
                for q in Bits(v.att[s] & !v.side[us]) {
                    let l = v.least[1 - us][q] as usize;
                    if l == 0 {
                        continue;
                    }
                    let a = attacks(&b, q, c(s) as u8) & v.side[1 - us] & !v.att[s];
                    soft |= a;
                    if l == NOKIND {
                        hard |= a;
                    }
                }
                for t in Bits(soft) {
                    e(0, &[c(s), c(t)]);
                    e(1, &[c(s), c(t), (hard >> t & 1) as usize, defended(t)]);
                    e(2, &[c(s), s, c(t), t]);
                }
            }
        }
        "atkdef" => {
            for s in Bits(v.occ) {
                for t in Bits(v.att[s] & v.occ) {
                    let (a, us, them) = (c(t), c(s) / 6, c(t) / 6);
                    if a % 6 == 5 {
                        continue;
                    }
                    e(0, &[c(s), a, defended(t), (v.n[1 - us][s] > 0) as usize]);
                    e(1, &[c(s), a, v.least[them][t] as usize, v.least[1 - us][s] as usize, defended(s)]);
                    e(2, &[c(s), a, t, defended(t), (v.n[1 - them][t] > 1) as usize]);
                }
            }
        }
        "atkphase" => {
            for s in Bits(v.occ) {
                for t in Bits(v.att[s] & v.occ) {
                    if c(t) % 6 != 5 {
                        e(0, &[c(s), c(t), v.phase]);
                        e(1, &[c(s), c(t), v.k[0] % 8 / 2, v.k[1] % 8 / 2, 70]);
                        e(2, &[c(s), c(t), v.k[0], 71]);
                        e(2, &[c(s), c(t), v.k[1], 72]);
                    }
                }
            }
        }
        "sqctl" => {
            for s in 0..64 {
                let (a, b) = (v.n[0][s].min(2) as usize, v.n[1][s].min(2) as usize);
                e(0, &[s, a, b]);
                e(1, &[s, c(s), v.least[0][s] as usize, v.least[1][s] as usize]);
            }
        }
        "push" => {
            for s in Bits(v.pawn[0] | v.pawn[1]) {
                let us = c(s) / 6;
                let m = if us == 0 { s + 8 } else { s - 8 };
                if v.b[m] != EMPTY || m / 8 == 0 || m / 8 == 7 {
                    continue;
                }
                let safe = (v.n[1 - us][m] == 0) as usize + 2 * (v.n[us][m] > 0) as usize;
                for t in Bits(attacks(&v.b, m, c(s) as u8) & v.occ) {
                    e(0, &[c(s), c(t), safe]);
                    e(1, &[c(s), c(t), t]);
                }
            }
        }
        // The same row for every position: with a gate, a shift of the net's own constants.
        "one" => e(0, &[0]),
        "blocked" => {
            for s in Bits(v.pawn[0] | v.pawn[1]) {
                let m = if c(s) == 0 { s + 8 } else { s - 8 };
                if v.b[m] != EMPTY {
                    e(0, &[c(s), c(m)]);
                    e(1, &[c(s), c(m), s]);
                }
            }
        }
        "oppking" => {
            e(0, &[v.k[0], v.k[1]]);
            for s in Bits(v.occ) {
                e(1, &[c(s), s, v.k[1]]);
            }
        }
        "files" => {
            for f in 0..8 {
                let m = 0x0101_0101_0101_0101u64 << f;
                let (a, b) = ((v.pawn[0] & m != 0) as usize, (v.pawn[1] & m != 0) as usize);
                let mut h = [0; 2];
                for s in Bits(m & v.occ) {
                    if matches!(c(s) % 6, 3 | 4) {
                        h[c(s) / 6] += 1;
                    }
                }
                let near = |k: usize| (v.k[k] % 8).abs_diff(f).min(2);
                e(0, &[f, a, b, h[0].min(2), h[1].min(2)]);
                e(1, &[a, b, h[0].min(2), h[1].min(2), near(0), near(1)]);
            }
        }
        _ => {}
    }
}

/// One family's rows: for every position the ids of the side to move, then the other side's.
struct Fam {
    off: Vec<u32>, // 2 a position, and the end
    ids: Vec<u32>,
    n: usize,
}

struct Pos {
    line: usize,
    game: u32, // its opening group: folds and intervals never split one
    fin: bool, // set aside
    alpha: f32,
    quiet: u8, // 0 q-search node, 1 depth 1-3, 2 deeper
    capture: bool,
    truth: [f32; 2],
    val: [[f32; 2]; 2], // new, old: static, after quiescence (cp)
    raw: Raw,
    meta: Meta,
}

/// `set`: "dev" (default; the set-aside games are dropped unread) or "final".
fn read(path: &str, a: &[String]) -> Vec<Pos> {
    let max: usize = opt(a, "max", "100000000").parse().unwrap();
    let groups: HashMap<u32, (u32, bool)> = std::fs::read_to_string(opt(a, "games", "d/games.txt")).unwrap().lines().map(|l| {
        let w: Vec<&str> = l.split(';').collect();
        (w[0].parse().unwrap(), (w[1].parse().unwrap(), w[2] == "1"))
    }).collect();
    let fin = opt(a, "set", "dev") == "final";
    let mut out = vec![];
    let mut dev = std::collections::HashSet::new();
    for (line, l) in std::fs::read_to_string(path).unwrap().lines().take(max).enumerate() {
        let w: Vec<&str> = l.split(';').collect();
        let g = groups[&w[0].parse().unwrap()];
        let place: String = w[5].split(' ').take(4).collect();
        if !g.1 { if fin { dev.insert(place); } } else if !fin { continue; }
        // Only positions whose quiescence value is the static one for both nets: the value then belongs to this position,
        // and not to the end of a line of captures with other relations.
        if opt(a, "quiet", "0") == "1" && (w[10] != w[11] || w[12] != w[13]) { continue; }
        let raw = parse(w[5]);
        let mut mv = None;
        if w[4] != "-" {
            let p = parse(w[4]);
            let us = if p.white { 0 } else { 1 };
            // The square left (king first: castling) and the square reached.
            let from = (0..64).filter(|&s| p.b[s] != raw.b[s] && p.b[s] != EMPTY && p.b[s] / 6 == us).max_by_key(|&s| p.b[s] % 6 == 5);
            let to = (0..64).filter(|&s| p.b[s] != raw.b[s] && raw.b[s] != EMPTY && raw.b[s] / 6 == us).max_by_key(|&s| raw.b[s] % 6 == 5);
            if let (Some(f), Some(t)) = (from, to) {
                mv = Some((f, t, p.b[f], p.b[t]));
            }
        }
        let f = |i: usize| w[i].parse::<f32>().unwrap();
        let best = w[8];
        let b = best.as_bytes();
        let sq = (b[2] - b'a') as usize + 8 * (b[3] - b'1') as usize;
        out.push(Pos {
            line,
            game: g.0,
            fin: g.1,
            alpha: f(3),
            quiet: if w[1] == "q" { 0 } else if w[2].parse::<i32>().unwrap() <= 3 { 1 } else { 2 },
            capture: raw.b[sq] != EMPTY || best.len() > 4,
            truth: [f(6), f(7)],
            val: [[f(10), f(11)], [f(12), f(13)]],
            meta: Meta { clock: raw.clock, castle: raw.castle, ep: raw.ep, mv },
            raw,
        });
    }
    // A set-aside position that also occurs in a development game is not unseen.
    if fin {
        let text = std::fs::read_to_string(path).unwrap();
        let mut keep = text.lines().take(max).map(|l| !dev.contains(&l.split(';').nth(5).unwrap().split(' ').take(4).collect::<String>()));
        out.retain(|p: &Pos| keep.next().unwrap() || !p.fin);
    }
    out
}

fn threads() -> usize {
    std::env::var("T").ok().and_then(|t| t.parse().ok()).unwrap_or(4)
}

fn build(pos: &[Pos], fam: usize, min: u32) -> Fam {
    let t = threads();
    let step = pos.len().div_ceil(t);
    let src = if NAMES[fam] == "shuffled" { 2 } else { fam };
    let parts: Vec<(Vec<u32>, Vec<Id>)> = std::thread::scope(|s| {
        let h: Vec<_> = (0..t)
            .map(|i| {
                s.spawn(move || {
                    let (mut len, mut ids) = (vec![], vec![]);
                    for j in (i * step).min(pos.len())..((i + 1) * step).min(pos.len()) {
                        // The control: another game's position.
                        let p = &pos[if src != fam { (j + pos.len() / 2 + 7) % pos.len() } else { j }];
                        for side in 0..2 {
                            let c = if p.raw.white { side } else { 1 - side };
                            let (v, f) = view(&p.raw, c);
                            let a = ids.len();
                            emit(src, &v, &p.meta, f, c == 0, &mut ids);
                            len.push((ids.len() - a) as u32);
                        }
                    }
                    (len, ids)
                })
            })
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut count: HashMap<Id, u32> = HashMap::new();
    for (_, ids) in &parts {
        for &i in ids {
            *count.entry(i).or_default() += 1;
        }
    }
    let mut n = 0;
    for c in count.values_mut() {
        *c = if *c >= min { n += 1; n - 1 } else { u32::MAX };
    }
    let mut f = Fam { off: vec![0], ids: vec![], n: n as usize };
    for (len, ids) in &parts {
        let mut at = 0;
        for &l in len {
            f.ids.extend(ids[at..at + l as usize].iter().map(|i| count[i]).filter(|&i| i != u32::MAX));
            at += l as usize;
            f.off.push(f.ids.len() as u32);
        }
    }
    f
}

/// One-hot of the net's own value by phase: any recalibration of the net is free.
fn calibration(pos: &[Pos], val: &[f32]) -> Fam {
    let mut s: Vec<f32> = val.iter().zip(pos).filter(|(_, p)| !p.fin).map(|(v, _)| *v).collect();
    s.sort_by(|a, b| a.total_cmp(b));
    let edges: Vec<f32> = (1..50).map(|i| s[i * s.len() / 50]).collect();
    let mut f = Fam { off: vec![0], ids: vec![], n: 450 };
    for (p, x) in pos.iter().zip(val) {
        let (v, _) = view(&p.raw, 0);
        f.ids.push((edges.partition_point(|e| e < x) * 9 + v.phase) as u32);
        f.off.push(f.ids.len() as u32);
        f.off.push(f.ids.len() as u32);
    }
    f
}

struct Block<'a> {
    f: &'a Fam,
    lam: f32,
    gate: Option<&'a Gate>,
}

/// What a row's weights are multiplied with at a position: 1 for the side to move and -1 for the other side, then the
/// net's slope in `k - 1` directions of its accumulator. So a relation may count for more in one position than another.
struct Gate {
    k: usize,
    c: Vec<f32>, // 2 * k a position
}
impl Gate {
    fn read(path: &str, k: usize, pos: &[Pos], shuffle: bool) -> Self {
        let raw = std::fs::read(path).unwrap();
        let file: usize = path.rsplit('.').next().unwrap().parse().expect("name the file *.K");
        let at = |i: usize| f32::from_le_bytes(raw[4 * i..4 * i + 4].try_into().unwrap());
        let mut c = vec![];
        for j in 0..pos.len() {
            let l = pos[if shuffle { (j + pos.len() / 2 + 7) % pos.len() } else { j }].line;
            for side in 0..2 {
                c.push(if side == 0 { 1. } else { -1. });
                c.extend((0..k).map(|d| at((2 * l + side) * file + d)));
            }
        }
        let k = k + 1;
        let e: f64 = c.chunks(k).map(|r| r[1..].iter().map(|x| (x * x) as f64).sum::<f64>()).sum::<f64>() / (c.len() / k) as f64;
        let f = (1. / e.sqrt()) as f32;
        c.chunks_mut(k).for_each(|r| r[1..].iter_mut().for_each(|x| *x *= f));
        Gate { k, c }
    }
}

/// Ridge by conjugate gradients on the rows of `train`. Per feature two weights: the part that changes sign
/// with the side, and (penalised 4 times as much) the part that does not. Returns predictions for all rows.
fn fit(bl: &[Block], y: &[f32], train: &[bool], iters: usize) -> Vec<f32> {
    let n = y.len();
    let mut base = vec![0usize];
    for b in bl {
        base.push(base.last().unwrap() + b.gate.map_or(2, |g| g.k) * b.f.n);
    }
    let dim = *base.last().unwrap();
    let t = threads();
    let step = n.div_ceil(t);
    let base = &base;
    // out[i] = X w
    let forward = |w: &[f32]| -> Vec<f32> {
        let mut out = vec![0f32; n];
        std::thread::scope(|s| {
            for (c, o) in out.chunks_mut(step).enumerate() {
                s.spawn(move || {
                    for (i, o) in o.iter_mut().enumerate() {
                        let r = c * step + i;
                        let mut a = 0.;
                        for (k, b) in bl.iter().enumerate() {
                            let w = &w[base[k]..base[k + 1]];
                            if let Some(g) = b.gate {
                                let mut sum = [0f32; 260];
                                for s in 0..2 {
                                    sum[..g.k].fill(0.);
                                    for &id in &b.f.ids[b.f.off[2 * r + s] as usize..b.f.off[2 * r + s + 1] as usize] {
                                        sum[..g.k].iter_mut().zip(&w[id as usize * g.k..][..g.k]).for_each(|(a, b)| *a += b);
                                    }
                                    a += sum[..g.k].iter().zip(&g.c[(2 * r + s) * g.k..][..g.k]).map(|(a, b)| a * b).sum::<f32>();
                                }
                                continue;
                            }
                            for &id in &b.f.ids[b.f.off[2 * r] as usize..b.f.off[2 * r + 1] as usize] {
                                a += w[2 * id as usize] + w[2 * id as usize + 1];
                            }
                            for &id in &b.f.ids[b.f.off[2 * r + 1] as usize..b.f.off[2 * r + 2] as usize] {
                                a += w[2 * id as usize + 1] - w[2 * id as usize];
                            }
                        }
                        *o = a;
                    }
                });
            }
        });
        out
    };
    let backward = |e: &[f32]| -> Vec<f32> {
        let sum = Mutex::new(vec![0f32; dim]);
        std::thread::scope(|s| {
            for c in 0..t {
                let sum = &sum;
                s.spawn(move || {
                    let mut g = vec![0f32; dim];
                    for r in (c * step).min(n)..((c + 1) * step).min(n) {
                        if !train[r] {
                            continue;
                        }
                        let e = e[r];
                        for (k, b) in bl.iter().enumerate() {
                            let g = &mut g[base[k]..base[k + 1]];
                            if let Some(t) = b.gate {
                                for s in 0..2 {
                                    let c = &t.c[(2 * r + s) * t.k..][..t.k];
                                    for &id in &b.f.ids[b.f.off[2 * r + s] as usize..b.f.off[2 * r + s + 1] as usize] {
                                        g[id as usize * t.k..][..t.k].iter_mut().zip(c).for_each(|(a, b)| *a += e * b);
                                    }
                                }
                                continue;
                            }
                            for &id in &b.f.ids[b.f.off[2 * r] as usize..b.f.off[2 * r + 1] as usize] {
                                g[2 * id as usize] += e;
                                g[2 * id as usize + 1] += e;
                            }
                            for &id in &b.f.ids[b.f.off[2 * r + 1] as usize..b.f.off[2 * r + 2] as usize] {
                                g[2 * id as usize] -= e;
                                g[2 * id as usize + 1] += e;
                            }
                        }
                    }
                    for (a, b) in sum.lock().unwrap().iter_mut().zip(&g) {
                        *a += b;
                    }
                });
            }
        });
        sum.into_inner().unwrap()
    };
    let mut lam = vec![0f32; dim];
    let mut diag = vec![0f32; dim];
    for (k, b) in bl.iter().enumerate() {
        if let Some(t) = b.gate {
            lam[base[k]..base[k + 1]].fill(b.lam);
            for r in (0..n).filter(|&r| train[r]) {
                for s in 0..2 {
                    let c = &t.c[(2 * r + s) * t.k..][..t.k];
                    for &id in &b.f.ids[b.f.off[2 * r + s] as usize..b.f.off[2 * r + s + 1] as usize] {
                        diag[base[k] + id as usize * t.k..][..t.k].iter_mut().zip(c).for_each(|(a, b)| *a += b * b);
                    }
                }
            }
            continue;
        }
        for i in 0..b.f.n {
            lam[base[k] + 2 * i] = b.lam;
            lam[base[k] + 2 * i + 1] = 4. * b.lam;
        }
        for r in (0..n).filter(|&r| train[r]) {
            for &id in &b.f.ids[b.f.off[2 * r] as usize..b.f.off[2 * r + 2] as usize] {
                diag[base[k] + 2 * id as usize] += 1.;
                diag[base[k] + 2 * id as usize + 1] += 1.;
            }
        }
    }
    let pre: Vec<f32> = diag.iter().zip(&lam).map(|(d, l)| 1. / (d + l)).collect();
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| *a as f64 * *b as f64).sum::<f64>();
    let mut w = vec![0f32; dim];
    let mut r = backward(y);
    let mut z: Vec<f32> = r.iter().zip(&pre).map(|(a, b)| a * b).collect();
    let mut p = z.clone();
    let mut rz = dot(&r, &z);
    let start = rz;
    for _ in 0..iters {
        let xp = forward(&p);
        let mut ap = backward(&xp);
        for i in 0..dim {
            ap[i] += lam[i] * p[i];
        }
        let a = (rz / dot(&p, &ap)) as f32;
        for i in 0..dim {
            w[i] += a * p[i];
            r[i] -= a * ap[i];
            z[i] = r[i] * pre[i];
        }
        let new = dot(&r, &z);
        if new < start * 1e-6 {
            break;
        }
        let b = (new / rz) as f32;
        rz = new;
        for i in 0..dim {
            p[i] = z[i] + b * p[i];
        }
    }
    forward(&w)
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
fn fold_of(g: u32, folds: usize) -> usize {
    (mix(g as u64 ^ 0x1229) % folds as u64) as usize
}

fn sig(x: f32, s: f32) -> f32 {
    1. / (1. + (-x / s).exp())
}
/// Scale at which cp values predict the truth best.
fn scale(val: &[f32], truth: &[f32]) -> f32 {
    let err = |s: f32| val.iter().zip(truth).step_by(5).map(|(v, t)| (sig(*v, s) - t).powi(2) as f64).sum::<f64>();
    (0..60).map(|i| 40. * 1.05f32.powi(i)).min_by(|a, b| err(*a).total_cmp(&err(*b))).unwrap()
}

/// Held-out predictions over all folds.
fn cross(bl: &[Block], y: &[f32], pos: &[Pos], folds: usize, only: usize, iters: usize) -> Vec<f32> {
    let mut out = vec![0f32; y.len()];
    for k in 0..only {
        let last = pos.iter().any(|p| p.fin);
        if last && k > 0 { break; }
        let train: Vec<bool> = pos.iter().map(|p| if last { !p.fin } else { fold_of(p.game, folds) != k }).collect();
        let p = fit(bl, y, &train, iters);
        for i in (0..y.len()).filter(|&i| !train[i]) {
            out[i] = p[i];
        }
    }
    out
}

/// Share of `base`'s loss that `new` removes, with a 95% half width by group.
fn saved(pos: &[Pos], keep: impl Fn(usize) -> bool, loss: impl Fn(usize) -> (f64, f64)) -> (f64, f64) {
    let mut g: HashMap<u32, (f64, f64)> = HashMap::new();
    for i in (0..pos.len()).filter(|&i| keep(i)) {
        let e = g.entry(pos[i].game).or_default();
        let (a, b) = loss(i);
        e.0 += a;
        e.1 += a - b;
    }
    let (a, d) = g.values().fold((0., 0.), |s, x| (s.0 + x.0, s.1 + x.1));
    let r = d / a;
    let v: f64 = g.values().map(|x| (x.1 - r * x.0).powi(2)).sum();
    (100. * r, 196. * v.sqrt() / a)
}
fn gain(y: &[f32], base: &[f32], new: &[f32], pos: &[Pos], keep: impl Fn(usize) -> bool) -> (f64, f64) {
    saved(pos, keep, |i| ((y[i] - base[i]).powi(2) as f64, (y[i] - new[i]).powi(2) as f64))
}

fn opt<'a>(a: &'a [String], name: &str, d: &'a str) -> &'a str {
    a.iter().find_map(|x| x.strip_prefix(name)?.strip_prefix('=')).unwrap_or(d)
}

fn blocks<'a>(cal: &'a Fam, base: &'a [(Fam, f32)], gate: Option<&'a Gate>, extra: Option<(&'a Fam, f32)>) -> Vec<Block<'a>> {
    let mut b = vec![Block { f: cal, lam: 10., gate: None }];
    b.extend(base.iter().map(|(f, l)| Block { f, lam: *l, gate }));
    b.extend(extra.map(|(f, lam)| Block { f, lam, gate }));
    b
}

fn cmd_fit(a: &[String]) {
    let pos = read(&a[0], a);
    let fin = pos.iter().any(|p| p.fin);
    let folds: usize = opt(a, "folds", "5").parse().unwrap();
    let only: usize = opt(a, "only", "5").parse().unwrap();
    let iters: usize = opt(a, "iters", "40").parse().unwrap();
    let net: usize = opt(a, "net", "0").parse().unwrap();
    let after: usize = opt(a, "q", "1").parse().unwrap();
    let grid: Vec<f32> = opt(a, "grid", "100,300,1000,3000,10000,40000").split(',').map(|x| x.parse().unwrap()).collect();
    let id = |n: &str| NAMES.iter().position(|x| *x == n).unwrap_or_else(|| panic!("no family {n}"));
    let list = |n: &str, d: &str| -> Vec<(usize, Option<f32>)> {
        opt(a, n, d).split(',').filter(|s| !s.is_empty()).map(|s| { let mut p = s.split(':'); (id(p.next().unwrap()), p.next().map(|l| l.parse().unwrap())) }).collect()
    };
    let all = NAMES[1..].join(",");
    let base = list("base", "");
    let fams = list("fams", &all);
    // Which judge is learnt from and which is measured against: 0, 1 or mean.
    let by = |n: &str| { let j = opt(a, n, "mean").to_string(); move |p: &Pos| match j.as_str() { "0" => p.truth[0], "1" => p.truth[1], _ => (p.truth[0] + p.truth[1]) / 2. } };
    let (learn, test) = (by("learn"), by("test"));
    let truth: Vec<f32> = pos.iter().map(learn).collect();
    let truth_t: Vec<f32> = pos.iter().map(test).collect();
    let val: Vec<f32> = pos.iter().map(|p| p.val[net][after]).collect();
    let dv: Vec<usize> = (0..pos.len()).filter(|&i| !pos[i].fin).collect();
    let s = scale(&dv.iter().map(|&i| val[i]).collect::<Vec<_>>(), &dv.iter().map(|&i| truth[i]).collect::<Vec<_>>());
    let mut y: Vec<f32> = val.iter().zip(&truth).map(|(v, t)| t - sig(*v, s)).collect();
    // What the new net changed against the old one: no judge, no noise. Shows which relations can describe it at all.
    if opt(a, "target", "truth") == "diff" {
        let so = scale(&dv.iter().map(|&i| pos[i].val[1 - net][after]).collect::<Vec<_>>(), &dv.iter().map(|&i| truth[i]).collect::<Vec<_>>());
        for i in 0..pos.len() { y[i] = sig(pos[i].val[1 - net][after], so) - sig(val[i], s); }
        println!("# target: the other net's value minus this one's");
    }
    let mse = |f: &dyn Fn(usize) -> f32| (0..pos.len()).map(|i| (f(i) as f64).powi(2)).sum::<f64>() / pos.len() as f64;
    println!("# {} positions, net {net} (0 new, 1 old), {}; scale {s:.0}; mse {:.6}; judges' half difference squared {:.6}", pos.len(),
        ["static", "after quiescence"][after], mse(&|i| y[i]), mse(&|i| (pos[i].truth[0] - pos[i].truth[1]) / 2.));
    let plant: f32 = opt(a, "plant", "0").parse().unwrap();
    if plant > 0. {
        // Own rook a knight's leap from an enemy piece of any kind: no family is named after it.
        let x: Vec<f32> = pos.iter().map(|p| {
            [0, 1].iter().map(|&s| {
                let (v, _) = view(&p.raw, if p.raw.white { s } else { 1 - s });
                let n: u32 = Bits(v.side[0]).filter(|&q| v.b[q] == 3).map(|q| (hop(q, &KN) & v.side[1]).count_ones()).sum();
                if s == 0 { n as f32 } else { -(n as f32) }
            }).sum()
        }).collect();
        let k = (plant as f64 / 100. * mse(&|i| y[i]) / mse(&|i| x[i])).sqrt() as f32;
        y.iter_mut().zip(&x).for_each(|(y, x)| *y += k * x);
        println!("# planted {plant}% of the variance, {k:.4} a relation");
    }
    let shift: Vec<f32> = (0..pos.len()).map(|i| y[i] - truth[i]).collect(); // -value, + planted
    let yt: Vec<f32> = (0..pos.len()).map(|i| truth_t[i] + shift[i]).collect();
    let cal = calibration(&pos, &val);
    let gate = (!opt(a, "gate", "").is_empty()).then(|| Gate::read(opt(a, "gate", ""), opt(a, "k", "16").parse().unwrap(), &pos, opt(a, "wronggate", "0") == "1"));
    if let Some(g) = &gate { println!("# gated by the net's slope in {} directions{}", g.k - 1, if opt(a, "wronggate", "0") == "1" { " OF ANOTHER POSITION" } else { "" }); }
    let zero = cross(&[Block { f: &cal, lam: 10., gate: None }], &y, &pos, folds, only, iters);
    // Fold 0 picks each lambda, so it never counts.
    let seen = |i: usize| if fin { pos[i].fin } else { (1..only).contains(&fold_of(pos[i].game, folds)) };
    let k = (0..pos.len()).filter(|&i| seen(i)).count();
    println!("# measured on {k} positions; after calibration mse {:.6}", (0..pos.len()).filter(|&i| seen(i)).map(|i| ((yt[i] - zero[i]) as f64).powi(2)).sum::<f64>() / k as f64);
    // The node's bound in expected points, the value being `value + correction`: what a wrong side of it costs.
    let bound = |i: usize| pos[i].alpha.abs() < 2000.;
    let near = |i: usize| bound(i) && (pos[i].val[net][after] - pos[i].alpha).abs() < 60.;
    let cost = |i: usize, c: f32| { let (b, t) = (sig(pos[i].alpha, s), yt[i] + sig(val[i], s)); if (sig(val[i], s) + c > b) != (t > b) { (t - b).abs() as f64 } else { 0. } };
    let bf: Vec<(Fam, f32)> = base.iter().map(|&(f, l)| (build(&pos, f, 3), l.expect("base needs name:lambda"))).collect();
    let b0 = if bf.is_empty() { zero.clone() } else { cross(&blocks(&cal, &bf, gate.as_ref(), None), &y, &pos, folds, only, iters) };
    if !bf.is_empty() {
        let g = gain(&yt, &zero, &b0, &pos, seen);
        println!("base {}: {:.2} ±{:.2}% of the calibrated variance", opt(a, "base", ""), g.0, g.1);
    }
    if opt(a, "dump", "") == "base" {
        let t: String = y.iter().zip(&b0).map(|(y, b)| format!("{}\n", y - b)).collect();
        std::fs::write(opt(a, "to", "dump.txt"), t).unwrap();
    }
    println!("family    lambda  features  ids/pos | removes % (of what the base leaves) | q-node  d1-3  d4+ | best is capture / not | value within 60 of the bound | cost of wrong sides");
    for (f, l) in fams {
        let x = build(&pos, f, 3);
        assert!(!fin || l.is_some(), "the set-aside games take frozen lambdas");
        let lam = l.unwrap_or_else(|| {
            // One fold picks lambda.
            let score = |l: f32| {
                let p = cross(&blocks(&cal, &bf, gate.as_ref(), Some((&x, l))), &y, &pos, folds, 1, iters);
                gain(&y, &b0, &p, &pos, |i| fold_of(pos[i].game, folds) == 0).0
            };
            grid.iter().map(|&l| (l, score(l))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
        });
        let p = cross(&blocks(&cal, &bf, gate.as_ref(), Some((&x, lam))), &y, &pos, folds, only, iters);
        let g = gain(&yt, &b0, &p, &pos, seen);
        let nb = gain(&yt, &b0, &p, &pos, |i| seen(i) && near(i));
        let co = saved(&pos, |i| seen(i) && bound(i), |i| (cost(i, b0[i]), cost(i, p[i])));
        let by: Vec<f64> = (0..5).map(|k| gain(&yt, &b0, &p, &pos, |i| seen(i) && match k { 0..=2 => pos[i].quiet == k, 3 => pos[i].capture, _ => !pos[i].capture }).0).collect();
        println!("{:9} {lam:6} {:9} {:8.0} | {:6.2} ±{:.2} | {:5.2} {:5.2} {:5.2} | {:5.2} {:5.2} | {:5.2} ±{:.2} | {:5.2} ±{:.2}", NAMES[f], x.n, x.ids.len() as f64 / pos.len() as f64, g.0, g.1, by[0], by[1], by[2], by[3], by[4], nb.0, nb.1, co.0, co.1);
    }
}

/// Rows that differ between the parent and the position, for one fixed colour's view, by level.
fn cmd_rows(a: &[String]) {
    println!("family      level: active rows a view / rows changed a move (both views, no king crossing) / distinct rows seen");
    let text = std::fs::read_to_string(&a[0]).unwrap();
    let pairs: Vec<(Raw, Raw)> = text.lines().filter_map(|l| { let w: Vec<&str> = l.split(';').collect(); (w[4] != "-").then(|| (parse(w[4]), parse(w[5]))) }).take(60000).collect();
    for f in 1..NAMES.len() {
        if ["shuffled", "last", "state"].contains(&NAMES[f]) { continue; }
        let (mut act, mut chg, mut n) = ([0usize; 4], [0usize; 4], 0usize);
        let mut seen: HashMap<Id, ()> = HashMap::new();
        for (p, q) in &pairs {
            for c in 0..2 {
                let ((v, fa), (w, fb)) = (view(p, c), view(q, c));
                if fa != fb { continue; }
                n += 1;
                let m = Meta { clock: 0, castle: [false; 4], ep: false, mv: None };
                let (mut x, mut y) = (vec![], vec![]);
                emit(f, &v, &m, fa, c == 0, &mut x);
                emit(f, &w, &m, fb, c == 0, &mut y);
                let mut d: HashMap<Id, i32> = HashMap::new();
                for &i in &x { *d.entry(i).or_default() -= 1; seen.insert(i, ()); }
                for &i in &y { *d.entry(i).or_default() += 1; act[level(i)] += 1; seen.insert(i, ()); }
                for (i, k) in d { chg[level(i)] += k.unsigned_abs() as usize; }
            }
        }
        let mut s = format!("{:10}", NAMES[f]);
        for l in 0..3 {
            if act[l] > 0 {
                let cnt = seen.keys().filter(|&&i| level(i) == l).count();
                s += &format!(" L{l}: {:.1} / {:.1} / {}  ", act[l] as f64 / n as f64, 2. * chg[l] as f64 / n as f64, cnt);
            }
        }
        println!("{s}");
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "fit" => cmd_fit(&a[1..]),
        "rows" => cmd_rows(&a[1..]),
        "boost" => boost::run(&a[1..]),
        _ => eprintln!("fit | rows | boost"),
    }
}

mod boost;
