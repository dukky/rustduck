//! Relation inputs (`--rel full|kinds`): which piece attacks or defends which
//! piece, as sparse features of each perspective's accumulator
//! (docs/net-inputs-1226.md). One feature per pair (A, V) of pieces where A's
//! plain attack set on the current occupancy holds V's square and V is no
//! king. Squares are seen from the perspective (flipped and mirrored like its
//! piece features); the king buckets do not apply.
//!
//! - `full`: A's colour, kind and square, V's colour, kind and square. A
//!   (from, to) pair exists only where a piece of A's kind can go on an empty
//!   board, so rows = 2 colours x 3,752 pairs x 10 victims = 75,040.
//! - `kinds`: the same without A's square: 12 attackers x 10 victims x 64
//!   = 7,680 rows; two like attackers of one piece count twice.
//!
//! The rows are `width` wide (`--rel-width`, all H columns by default): the
//! first `width / 2` columns of each half of the accumulator, so whole
//! products of the pairwise layer. They are stored after the head's extra
//! rows, train in float like the piece rows and are exported to `<net>.rel`
//! as i16 at QA. `--rel-clip c` keeps them within +-c of these units.
//!
//! `--xray` (with `--rel full`, off by default) puts `XRAY` more rows behind
//! them for the triples (S, B, T): a bishop, rook or queen S, the first piece B
//! on one of its rays and the next piece T behind B (docs/xray-inputs.md).
//! Kings count as B and as T. A row is S's colour and kind, B's, T's and B's
//! square: 2 x 3 x 12 x 12 x 64 = 55,296. `--xray-cols N`: only on the first N
//! of the relations' columns in each half.
//!
//! `--pawn-pairs` (with `--rel full --rel-width H/2`) puts
//! the rows of the pawn pairs behind these (`pairs.rs`), on the
//! columns that relations do not feed (right). So everything that handles rows
//! here and in the CUDA trainer sees rows of one width, and only the columns of
//! these differ.

use super::{attacks::*, batch::{par_units, Pool}, hot, lines, pairs, Sample, CLIP, QA};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Relations and triples kept per perspective (more only in positions nobody
/// reaches).
pub const MOST: usize = 192;
/// With the 120 pairs that 16 pawns can form.
pub const MAX: usize = MOST + 120 + hot::MOST + lines::MOST;
/// `--xray`.
static XRAYS: AtomicBool = AtomicBool::new(false);
/// 0 off, 1 kinds, 2 full; and the width (0 = H).
static MODE: AtomicU32 = AtomicU32::new(0);
static WIDTH: AtomicU32 = AtomicU32::new(0);
/// `--rel-clip c` in weight units (`c / QA`), as f32 bits; `CLIP` = off.
static BOX: AtomicU32 = AtomicU32::new(CLIP.to_bits());

/// `--rel-drop sliders`: no relations of bishops, rooks and queens as attackers (`--rel-drop leapers`: only those). The rows
/// stay in the file, zero. `all`: none at all, only the rows behind them.
static DROP: AtomicU32 = AtomicU32::new(0);
pub fn set_drop(what: &str) {
    DROP.store(1 + ["sliders", "leapers", "all"].iter().position(|x| *x == what).expect("--rel-drop sliders|leapers|all") as u32, Relaxed);
}
/// `rel-traffic FILE`: rows of a side that go or come with a move, by the kind of the attacker.
pub(crate) fn cmd_traffic(a: &[String]) {
    let (mut by, mut on, mut moves, mut n) = ([0u64; 6], [0u64; 6], 0u64, 0u64);
    let kind = |f: u32| (0..6).rev().find(|&k| BASE.0[k][0] as usize <= f as usize / 10 % PAIRS).unwrap();
    let mut was: Option<(Vec<u32>, u64)> = None;
    super::packed::for_each_record(&a[0], |r| {
        let mut x = Rels::NONE;
        fill(&super::decode(r, 0.5, 8, false, super::KingLayout::by_name("kb8m")), &mut x);
        // White's view.
        let mut v = x.f[(r[27] == 1) as usize][..x.n].to_vec();
        v.sort_unstable();
        let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
        v.iter().for_each(|&f| on[kind(f)] += 1);
        n += 1;
        if let Some((o, before)) = &was {
            if (before ^ occ).count_ones() <= 4 && occ.count_ones() <= before.count_ones() && before.count_ones() - occ.count_ones() <= 1 {
                moves += 1;
                let mut c = std::collections::HashMap::new();
                o.iter().for_each(|&f| *c.entry(f).or_insert(0i32) -= 1);
                v.iter().for_each(|&f| *c.entry(f).or_insert(0i32) += 1);
                c.into_iter().for_each(|(f, d)| by[kind(f)] += d.unsigned_abs() as u64);
            }
        }
        was = Some((v, occ));
    });
    println!("{moves} moves; pawn, knight, bishop, rook, queen, king: changed a move {:.2?}, in a position {:.2?}", by.map(|x| x as f64 / moves as f64), on.map(|x| x as f64 / n as f64));
}
pub fn mode() -> u32 {
    MODE.load(Relaxed)
}
pub fn set(mode: u32, width: usize) {
    MODE.store(mode, Relaxed);
    WIDTH.store(width as u32, Relaxed);
}
/// The box of the relation rows, which every AdamW step clamps to.
pub fn clip() -> f32 {
    f32::from_bits(BOX.load(Relaxed))
}
/// `--rel-clip c`: exported rows within `+-c` (127 = they fit an i8).
pub fn set_clip(c: u32) {
    assert!(c > 0 && c as f32 <= CLIP * QA, "--rel-clip must be in 1..={}", (CLIP * QA) as u32);
    BOX.store((c as f32 / QA).to_bits(), Relaxed);
}
/// Columns of a row in a net of `h`: `0..w/2` and `h/2..h/2 + w/2`.
pub fn width(h: usize) -> usize {
    match WIDTH.load(Relaxed) as usize {
        0 => h,
        w => w.min(h),
    }
}

/// Squares a piece reaches on an empty board; kind 0 = a pawn moving north
/// (its attacks), 6 = one moving south.
const fn reach(kind: usize, s: usize) -> u64 {
    let (mut m, mut t) = (0u64, 0);
    let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    while t < 64 {
        let (df, dr) = ((t % 8) as i32 - f, (t / 8) as i32 - r);
        let (af, ar) = (df.abs(), dr.abs());
        let diag = af == ar && af > 0;
        let line = (af == 0) != (ar == 0);
        let on = match kind {
            0 => af == 1 && dr == 1 && r > 0 && r < 7,
            6 => af == 1 && dr == -1 && r > 0 && r < 7,
            1 => af * ar == 2,
            2 => diag,
            3 => line,
            4 => diag || line,
            _ => (diag || line) && af <= 1 && ar <= 1,
        };
        if on {
            m |= 1 << t;
        }
        t += 1;
    }
    m
}
const REACH: [[u64; 64]; 7] = {
    let mut t = [[0u64; 64]; 7];
    let mut k = 0;
    while k < 7 {
        let mut s = 0;
        while s < 64 {
            t[k][s] = reach(k, s);
            s += 1;
        }
        k += 1;
    }
    t
};
/// Pairs before `(kind, from)`; own pieces use kinds 0..=5, the other side's
/// 6 (pawns south), 1..=5, `PAIRS` further on.
const BASE: ([[u32; 64]; 7], u32) = {
    let mut t = [[0u32; 64]; 7];
    let mut n = 0;
    let mut k = 0;
    while k < 6 {
        let mut s = 0;
        while s < 64 {
            t[k][s] = n;
            n += REACH[k][s].count_ones();
            s += 1;
        }
        k += 1;
    }
    let mut s = 0;
    let mut p = 0;
    while s < 64 {
        t[6][s] = p;
        p += REACH[6][s].count_ones();
        s += 1;
    }
    (t, n)
};
pub const PAIRS: usize = BASE.1 as usize;
pub const FULL: usize = 2 * PAIRS * 10;
pub const KINDS: usize = 12 * 10 * 64;

pub const XRAY: usize = 2 * 3 * 12 * 12 * 64;
pub fn set_xray(on: bool) {
    XRAYS.store(on, Relaxed);
}
/// `--xray-cols N`: the triples feed only the first N of the columns of each half that relations feed (0: all).
static XRAY_COLS: AtomicU32 = AtomicU32::new(0);
pub fn set_xray_cols(n: usize) {
    XRAY_COLS.store(n as u32, Relaxed);
}
/// Of the `half` relation columns in each half, how many the triples feed.
pub fn xray_cols(half: usize) -> usize {
    match XRAY_COLS.load(Relaxed) as usize {
        0 => half,
        n => n.min(half),
    }
}
pub fn xray() -> bool {
    XRAYS.load(Relaxed)
}

pub fn rows() -> usize {
    match mode() {
        0 => 0,
        1 => KINDS,
        _ => line_base() + lines::rows(),
    }
}
/// First of the rows of the pawn pairs, behind the relations' and those through a blocker.
pub fn pair_base() -> usize {
    FULL + if xray() { XRAY } else { 0 }
}
/// First of the hot rows (`hot.rs`), which follow all others.
pub fn hot_base() -> usize {
    pair_base() + pairs::rows()
}
/// First of the rows of whole lines (`lines.rs`), which follow all others.
pub fn line_base() -> usize {
    hot_base() + hot::rows()
}
/// Which of the `half` columns in each half row `f` feeds. The others start at zero and get no gradient.
pub fn fed(f: usize, half: usize) -> std::ops::Range<usize> {
    if f < FULL {
        0..half
    } else if f < pair_base() {
        0..xray_cols(half)
    } else if f < hot_base() {
        0..pairs::cols(half)
    } else if f >= line_base() {
        let past = if pairs::on() { pairs::cols(half) % half } else { 0 };
        past..past + lines::cols(half - past)
    } else if hot::opt().right {
        // Behind the columns of the pairs, if there are pairs.
        let past = if pairs::on() { pairs::cols(half) % half } else { 0 };
        past..past + hot::cols(half - past)
    } else {
        0..hot::cols(half)
    }
}
/// Whether row `f` lies on the right columns.
#[inline(always)]
pub fn right(f: usize) -> bool {
    f >= pair_base() && f < hot_base() || hot::opt().right && f >= hot_base() || f >= line_base()
}

/// The triple's row among those behind the relation rows: slider, blocker and
/// target as (colour, kind), colour 0 = the perspective's own; the blocker's
/// square from its side. The engine's `rel::xray::index`.
#[inline(always)]
pub fn xray_index(slider: (usize, usize), blocker: (usize, usize), target: (usize, usize), b: usize) -> usize {
    let s = slider.0 * 3 + slider.1 - 2;
    ((s * 12 + blocker.0 * 6 + blocker.1) * 12 + target.0 * 6 + target.1) * 64 + b
}

/// Feature of attacker `(ca, ka, a)` on victim `(cv, kv, v)`; colours 0 = the
/// perspective's own, squares from its side.
#[inline(always)]
pub fn index(full: bool, ca: usize, ka: usize, a: usize, cv: usize, kv: usize, v: usize) -> usize {
    if !full {
        return ((ca * 6 + ka) * 10 + cv * 5 + kv) * 64 + v;
    }
    let k = if ca == 1 && ka == 0 { 6 } else { ka };
    let pair = BASE.0[k][a] as usize + (REACH[k][a] & ((1u64 << v) - 1)).count_ones() as usize;
    (ca * PAIRS + pair) * 10 + cv * 5 + kv
}

/// Both perspectives' relations of a record, 0 = the side to move; the rows
/// from `cut` on are those on the right columns.
#[derive(Clone, Copy)]
pub struct Rels {
    pub f: [[u32; MAX]; 2],
    pub n: usize,
    pub cut: usize,
    /// The first triple through a blocker.
    pub tri: usize,
    /// The first hot row: on the left columns (before `cut`), and on the right ones (`--hot-side right`, at the end).
    pub hot: usize,
    pub hot2: usize,
    /// The first row of a whole line (right columns).
    pub line: usize,
}
impl Rels {
    pub const NONE: Rels = Rels { f: [[0; MAX]; 2], n: 0, tri: 0, cut: 0, hot: 0, hot2: 0, line: 0 };
}

/// The relations of sample `s` (its record, mirrored if it says so), into `out`.
pub fn fill(s: &Sample, out: &mut Rels) {
    (out.n, out.tri) = (0, 0);
    if mode() != 0 {
        relations(s, out);
    }
    out.hot = out.n;
    if hot::rows() > 0 && !hot::opt().right {
        let at = out.n;
        let [a, b] = &mut out.f;
        out.n += hot::fill(&s.rec, hot_base(), &mut [&mut a[at..], &mut b[at..]]);
    }
    out.cut = out.n;
    if pairs::on() {
        let (at, base) = (out.n, pair_base());
        out.n += pairs::each(s, flips(s), |k, r| {
            for p in 0..2 {
                out.f[p][at + k] = (base + r[p]) as u32;
            }
        });
    }
    out.hot2 = out.n;
    if hot::rows() > 0 && hot::opt().right {
        let at = out.n;
        let [a, b] = &mut out.f;
        out.n += hot::fill(&s.rec, hot_base(), &mut [&mut a[at..], &mut b[at..]]);
    }
    out.line = out.n;
    if lines::rows() > 0 {
        let at = out.n;
        let [a, b] = &mut out.f;
        out.n += lines::fill(s, line_base(), &mut [&mut a[at..], &mut b[at..]]);
    }
}

/// Square flip of each perspective: its own flips on top of `mirror`.
pub(crate) fn flips(s: &Sample) -> [usize; 2] {
    let stm = (s.rec[27] == 1) as usize;
    let files = if s.mirror { 7 } else { 0 };
    [0, 1].map(|p| (if stm ^ p == 1 { 56 } else { 0 }) ^ files ^ s.kflip[p] as usize)
}

fn relations(s: &Sample, out: &mut Rels) {
    let r = &s.rec;
    let full = mode() == 2;
    let bb = boards(r);
    let stm = (r[27] == 1) as usize;
    let side = [0, 1].map(|c: usize| bb[c].iter().fold(0, |a, b| a | b));
    let occ = side[0] | side[1];
    let mut kind = [0u8; 64];
    for b in &bb {
        for (k, &m) in b.iter().enumerate() {
            let mut x = m;
            while x != 0 {
                kind[x.trailing_zeros() as usize] = k as u8;
                x &= x - 1;
            }
        }
    }
    let flip = flips(s);
    let victims = occ & !(bb[0][5] | bb[1][5]);
    let drop = DROP.load(Relaxed);
    for c in 0..2 {
        for k in 0..6 {
            if drop == 3 || drop > 0 && (2..5).contains(&k) == (drop == 1) {
                continue;
            }
            let mut x = bb[c][k];
            while x != 0 {
                let a = x.trailing_zeros() as usize;
                x &= x - 1;
                let mut t = victims & if k == 0 { pawn_attacks(1 << a, c == 1) } else { attacks(k, a, occ) };
                while t != 0 && out.n < MOST {
                    let v = t.trailing_zeros() as usize;
                    t &= t - 1;
                    let cv = (side[1] >> v & 1) as usize;
                    for (p, persp) in [stm, 1 - stm].into_iter().enumerate() {
                        out.f[p][out.n] = index(full, (c != persp) as usize, k, a ^ flip[p], (cv != persp) as usize, kind[v] as usize, v ^ flip[p]) as u32;
                    }
                    out.n += 1;
                }
            }
        }
    }
    out.tri = out.n;
    if !(full && xray()) {
        return;
    }
    for c in 0..2 {
        for k in 2..5 {
            let mut x = bb[c][k];
            while x != 0 {
                let a = x.trailing_zeros() as usize;
                x &= x - 1;
                // What the slider reaches once the first piece on each ray is gone.
                let near = attacks(k, a, occ);
                let mut t = attacks(k, a, occ & !near) & !near & occ;
                while t != 0 && out.n < MOST {
                    let v = t.trailing_zeros() as usize;
                    t &= t - 1;
                    // The blocker: the one piece that both see.
                    let between = attacks(k, a, occ) & attacks(k, v, occ) & occ & line(a, v);
                    let b = between.trailing_zeros() as usize;
                    let of = |s: usize, p: usize| (((side[1] >> s & 1) as usize != p) as usize, kind[s] as usize);
                    for (p, persp) in [stm, 1 - stm].into_iter().enumerate() {
                        let me = ((c != persp) as usize, k);
                        out.f[p][out.n] = (FULL + xray_index(me, of(b, persp), of(v, persp), b ^ flip[p])) as u32;
                    }
                    out.n += 1;
                }
            }
        }
    }
}

/// The squares strictly between two squares on a common rank, file or diagonal.
fn line(a: usize, b: usize) -> u64 {
    let (df, dr) = ((b % 8) as i32 - (a % 8) as i32, (b / 8) as i32 - (a / 8) as i32);
    let step = 8 * dr.signum() + df.signum();
    let mut m = 0;
    let mut s = a as i32 + step;
    while s != b as i32 {
        m |= 1u64 << s;
        s += step;
    }
    m
}

/// acc (2H) += the rows of `r`; `w` = the row block.
#[inline]
pub fn add(w: &[f32], h: usize, r: &Rels, acc: &mut [f32]) {
    let wd = width(h);
    for side in 0..2 {
        let (lo, hi) = acc[side * h..(side + 1) * h].split_at_mut(h / 2);
        for (i, &f) in r.f[side][..r.n].iter().enumerate() {
            let row = &w[f as usize * wd..(f as usize + 1) * wd];
            let c = if i < r.cut { 0 } else { wd / 2 };
            for (d, src) in [(&mut lo[c..c + wd / 2], &row[..wd / 2]), (&mut hi[c..c + wd / 2], &row[wd / 2..])] {
                for (x, y) in d.iter_mut().zip(src) {
                    *x += *y;
                }
            }
        }
    }
}

/// Row gradients of accumulator columns `c0..c0 + n` (one side of a half):
/// g[row] += dacc.
///
/// # Safety
/// `g` = the block's gradient, `dacc` the sample's 2H values.
#[inline]
pub unsafe fn back(g: *mut f32, h: usize, r: &Rels, dacc: *const f32, c0: usize, n: usize) {
    let wd = width(h);
    let q = c0 % (h / 2);
    // The left rows and their first column of a half, then the right ones.
    let hot = fed(hot_base(), wd / 2);
    let line = fed(line_base(), wd / 2);
    for (of, first, cols) in [(0..r.tri, 0, wd / 2), (r.tri..r.hot, 0, xray_cols(wd / 2)), (r.hot..r.cut, hot.start, hot.len()), (r.cut..r.hot2, wd / 2, pairs::cols(wd / 2)), (r.hot2..r.line, wd / 2 + hot.start, hot.len()), (r.line..r.n, wd / 2 + line.start, line.len())] {
        let (a, e) = (q.max(first), (q + n).min(first + cols));
        if a >= e || of.is_empty() {
            continue;
        }
        let at = a - if first >= wd / 2 { wd / 2 } else { 0 } + if c0 >= h / 2 { wd / 2 } else { 0 };
        for side in 0..2 {
            let d = std::slice::from_raw_parts(dacc.add(side * h + c0 + a - q), e - a);
            for &f in &r.f[side][of.clone()] {
                let o = std::slice::from_raw_parts_mut(g.add(f as usize * wd + at), e - a);
                for (x, y) in o.iter_mut().zip(d) {
                    *x += *y;
                }
            }
        }
    }
}

/// Pairs per gradient segment (the CUDA trainer's `rel_backward`).
pub const RSEG: usize = 256;
/// Added to the length of a segment of a right row.
pub const RIGHT: u32 = 1 << 31;

/// What the CUDA kernels read of a batch. `off` / `list`: per sample its rows,
/// first the side to move's, then the opponent's. `pairs`: the (sample, side)
/// pairs sorted by row, in sample order within a row; `segs` cuts them up
/// (start, length), `rows` lists the rows that occur (row, first segment) and
/// one entry past the end. `cut`: per sample `Rels::cut`.
pub struct Plan<'a> {
    pub off: &'a mut [u32],
    pub cut: &'a mut [u32],
    pub list: &'a mut [u32],
    pub pairs: &'a mut [u32],
    pub segs: &'a mut [[u32; 2]],
    pub rows: &'a mut [[u32; 2]],
}

#[derive(Clone, Copy)]
struct Out(*mut u32);
// SAFETY: `plan`'s units write disjoint places.
unsafe impl Send for Out {}
unsafe impl Sync for Out {}
impl Out {
    fn at(self, i: usize) -> *mut u32 {
        self.0.wrapping_add(i)
    }
}

/// Fills `o` for a batch: a counting sort in `CH` runs of samples, whose number
/// does not show in the result. `hist` is scratch. Returns (incidences, segments, rows).
pub fn plan(pool: &Pool, rels: &[Rels], o: Plan, hist: &mut Vec<u32>) -> (usize, usize, usize) {
    const CH: usize = 8;
    let (n, nf) = (rels.len(), self::rows());
    hist.resize(CH * nf, 0);
    o.off[0] = 0;
    for (i, r) in rels.iter().enumerate() {
        o.off[i + 1] = o.off[i] + r.n as u32;
        o.cut[i] = r.cut as u32;
    }
    let total = 2 * o.off[n] as usize;
    assert!(total <= o.list.len() && total <= o.pairs.len(), "--rel: {total} relations in a batch");
    let run = |c: usize| c * n / CH..(c + 1) * n / CH;
    let (off, h, list, pairs) = (&o.off[..], Out(hist.as_mut_ptr()), Out(o.list.as_mut_ptr()), Out(o.pairs.as_mut_ptr()));
    par_units(pool, CH, &|c| {
        // SAFETY: a unit has its own counts and its samples' part of `list`; every row is below `nf`.
        let h = unsafe { std::slice::from_raw_parts_mut(h.at(c * nf), nf) };
        h.fill(0);
        for i in run(c) {
            let r = &rels[i];
            for side in 0..2 {
                let to = unsafe { std::slice::from_raw_parts_mut(list.at(2 * off[i] as usize + side * r.n), r.n) };
                to.copy_from_slice(&r.f[side][..r.n]);
                for &f in to.iter() {
                    h[f as usize] += 1;
                }
            }
        }
    });
    let (mut ns, mut nr, mut at) = (0, 0, 0u32);
    for f in 0..nf {
        let a = at;
        for c in 0..CH {
            at += std::mem::replace(&mut hist[c * nf + f], at);
        }
        if at > a {
            o.rows[nr] = [f as u32, ns as u32];
            nr += 1;
            let right = if right(f) { RIGHT } else { 0 };
            for s in (a..at).step_by(RSEG) {
                o.segs[ns] = [s, (at - s).min(RSEG as u32) | right];
                ns += 1;
            }
        }
    }
    o.rows[nr] = [0, ns as u32];
    let h = Out(hist.as_mut_ptr());
    par_units(pool, CH, &|c| {
        // SAFETY: as above; the counts gave every unit its own places in each row's run.
        let h = unsafe { std::slice::from_raw_parts_mut(h.at(c * nf), nf) };
        for i in run(c) {
            for side in 0..2 {
                for &f in &rels[i].f[side][..rels[i].n] {
                    let a = &mut h[f as usize];
                    unsafe { *pairs.at(*a as usize) = (2 * i + side) as u32 };
                    *a += 1;
                }
            }
        }
    });
    (total, ns, nr)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `REL_SPEED=<records> cargo test --release -- --ignored rel::tests::plan_speed --nocapture`: host milliseconds a
    /// batch of 16,384 for `fill` and `plan`, by threads.
    #[test]
    #[ignore = "a measurement"]
    fn plan_speed() {
        let Some(path) = std::env::var_os("REL_SPEED") else { return };
        set(2, 512);
        // PAIRS: 1 near, 2 files.
        pairs::set(std::env::var("PAIRS").map_or(0, |v| v.parse().unwrap()));
        let recs = crate::read_recs(std::path::Path::new(&path));
        let kl = crate::KingLayout::by_name("kb64-a");
        const B: usize = 16384;
        let n = (recs.len() / B).min(40);
        for threads in [1, 2, 3] {
            let (mut rels, mut hist) = (vec![Rels::NONE; B], Vec::new());
            let (mut off, mut cut, mut list, mut pairs) = (vec![0; B + 1], vec![0; B], vec![0; 256 * B], vec![0; 256 * B]);
            let (mut segs, mut rows) = (vec![[0; 2]; 100_000], vec![[0; 2]; rows() + 1]);
            let mut ms = [0.0f64; 2];
            Pool::with(threads, |pool| {
                for b in recs.chunks_exact(B).take(n) {
                    let t = std::time::Instant::now();
                    let out = Out(rels.as_mut_ptr() as *mut u32);
                    par_units(pool, B / 512, &|u| {
                        for i in u * 512..(u + 1) * 512 {
                            // SAFETY: every unit writes its own samples.
                            fill(&crate::decode(&b[i], 0.0, 8, false, kl), unsafe { &mut *(out.at(0) as *mut Rels).add(i) });
                        }
                    });
                    ms[0] += t.elapsed().as_secs_f64() * 1e3;
                    let t = std::time::Instant::now();
                    plan(pool, &rels, Plan { off: &mut off, cut: &mut cut, list: &mut list, pairs: &mut pairs, segs: &mut segs, rows: &mut rows }, &mut hist);
                    ms[1] += t.elapsed().as_secs_f64() * 1e3;
                }
            });
            let mean = |f: fn(&Rels) -> usize| rels.iter().map(f).sum::<usize>() as f64 / B as f64;
            println!("threads {threads}: fill {:.2} plan {:.2} ms; last batch: {:.1} rows a side, {:.1} of them right", ms[0] / n as f64, ms[1] / n as f64, mean(|r| r.n), mean(|r| r.n - r.cut));
        }
    }

    /// `--rel` is process-wide: called by lib.rs `relations_child`.
    pub fn plan_matches_a_sort(rels: &[Rels]) {
        let (n, nf) = (rels.len(), rows());
        let mut want: Vec<(u32, u32)> = Vec::new();
        for (i, r) in rels.iter().enumerate() {
            for side in 0..2 {
                want.extend(r.f[side][..r.n].iter().map(|&f| (f, (2 * i + side) as u32)));
            }
        }
        want.sort();
        for threads in [1, 3] {
            let (mut off, mut cut, mut list, mut pairs) = (vec![0; n + 1], vec![0; n], vec![0; want.len()], vec![0; want.len()]);
            let (mut segs, mut rows, mut hist) = (vec![[0; 2]; want.len()], vec![[0; 2]; nf + 1], vec![7; 5]);
            for _ in 0..2 {
                let o = Plan { off: &mut off, cut: &mut cut, list: &mut list, pairs: &mut pairs, segs: &mut segs, rows: &mut rows };
                let (total, ns, nr) = Pool::with(threads, |p| plan(p, rels, o, &mut hist));
                assert_eq!(total, want.len());
                let mut got = Vec::new();
                for k in 0..nr {
                    let e = rows[k + 1][1];
                    assert!(rows[k][1] < e && (k + 1 < nr || e as usize == ns));
                    for s in &segs[rows[k][1] as usize..e as usize] {
                        let len = s[1] & !RIGHT;
                        assert!(len > 0 && len as usize <= RSEG && s[0] as usize == got.len());
                        assert_eq!(s[1] != len, right(rows[k][0] as usize));
                        got.extend(pairs[s[0] as usize..(s[0] + len) as usize].iter().map(|&p| (rows[k][0], p)));
                    }
                }
                assert_eq!(got, want);
                for (i, r) in rels.iter().enumerate() {
                    assert!(cut[i] as usize == r.cut && r.f.iter().all(|f| (0..r.n).all(|k| right(f[k] as usize) == (k >= r.cut))));
                    let l = &list[2 * off[i] as usize..2 * off[i + 1] as usize];
                    assert!(l[..r.n] == r.f[0][..r.n] && l[r.n..] == r.f[1][..r.n]);
                }
            }
        }
    }

    #[test]
    fn rows_are_distinct_and_dense() {
        assert_eq!((PAIRS, FULL), (3752, 75040));
        for full in [false, true] {
            let mut seen = vec![0u32; if full { FULL } else { KINDS }];
            for ca in 0..2 {
                for ka in 0..6 {
                    for a in 0..64 {
                        let m = REACH[if ca == 1 && ka == 0 { 6 } else { ka }][a];
                        for v in (0..64).filter(|v| m >> v & 1 == 1) {
                            for x in 0..10 {
                                seen[index(full, ca, ka, a, x / 5, x % 5, v)] += 1;
                            }
                        }
                    }
                }
            }
            if full {
                assert!(seen.iter().all(|&n| n == 1));
            }
        }
    }
}
