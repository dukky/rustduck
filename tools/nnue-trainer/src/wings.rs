//! Pawn structure that changes how the head reads the pieces (`--wings FORMS`, docs/wings-2027-01-01.md).
//!
//! From each view (own first rank at the bottom, own king on files a to d) the pawns of each wing, files counted from the
//! edge, go through one encoder, then through a matrix of the wing's own (the king's wing, the other) into a small layer.
//! What that layer does, any of:
//! - `gate`: `--wings-gates G` (16) scales a view, each for a run of its products (0: one for every product);
//! - `col`: additions to the columns that relations do not feed;
//! - `sum`, `add`: scales of the head's 16 sums, and additions to them, from both views' small layers.
//!
//! `--wings-size N1,N2` (64,32). `--wings-whole`: one encoder of all pawns at once. `--wings-donor FILE`: the pawns of
//! another position with as many on each side, the same for the same structure. `--wings-plant D`: see `planted`; `--wings-told`, `--wings-fast M`: see `Opt`.
//!
//! All weights are multiples of 1/64 within +-127/64 in the forward pass (`q_w1`), activations and scales multiples of
//! 1/64, additions to columns multiples of 1/255; gradients pass the roundings. Exported to `<net>.win`.

use super::{attacks::boards, q_w1, qat, rel, Rec, Rng, Sample, H1, PW_HALF, PW_QX};
use std::sync::OnceLock;

pub const GATE: u8 = 1;
pub const COL: u8 = 2;
pub const SUM: u8 = 4;
pub const ADD: u8 = 8;
const NAMES: [&str; 4] = ["gate", "col", "sum", "add"];

#[derive(Default)]
pub struct Opt {
    forms: u8,
    gates: usize,
    n1: usize,
    n2: usize,
    whole: bool,
    /// By the numbers of White's and Black's pawns.
    donors: Vec<Vec<[u64; 2]>>,
    plant: f32,
    /// `--wings-fast M`: M times the learning rate for these weights: kept as M-ths of their value.
    fast: f32,
    /// `--wings-told`: the encoder is told the sign in `planted`: what the forms can do if it finds it.
    told: bool,
    /// `--wings-facts` (with `--wings-whole`): the encoder reads the pairs of pawns (`near`) and the facts of files too.
    facts: bool,
}
static OPT: OnceLock<Opt> = OnceLock::new();
static OFF: Opt = Opt { forms: 0, gates: 0, n1: 0, n2: 0, whole: false, donors: Vec::new(), plant: 0.0, fast: 1.0, told: false, facts: false };
#[inline(always)]
pub fn opt() -> &'static Opt {
    OPT.get().unwrap_or(&OFF)
}
pub fn fast() -> f32 {
    opt().fast
}
pub fn on() -> bool {
    opt().forms != 0
}
pub fn plant() -> bool {
    opt().plant != 0.0
}

/// Takes the options out of the arguments (`val(name)` gives the value that follows a name).
pub fn take(mut val: impl FnMut(&str) -> Option<String>, whole: bool, told: bool, facts: bool) {
    assert!(!facts || whole, "--wings-facts needs --wings-whole");
    let mut o = Opt { whole, told, facts, ..Opt::default() };
    o.fast = val("--wings-fast").map_or(1.0, |v| v.parse().expect("--wings-fast"));
    for s in val("--wings").iter().flat_map(|s| s.split(',')) {
        o.forms |= 1 << NAMES.iter().position(|n| *n == s).expect("--wings gate,col,sum,add");
    }
    o.gates = val("--wings-gates").map_or(16, |v| v.parse().expect("--wings-gates"));
    let size = val("--wings-size").unwrap_or("64,32".into());
    let (a, b) = size.split_once(',').expect("--wings-size N1,N2");
    (o.n1, o.n2) = (a.parse().unwrap(), b.parse().unwrap());
    assert!(o.n1 % 16 == 0 && o.n2 % 16 == 0 && o.n1 > 0 && o.n2 > 0);
    o.plant = val("--wings-plant").map_or(0.0, |v| v.parse().expect("--wings-plant"));
    if let Some(f) = val("--wings-donor") {
        o.donors = vec![Vec::new(); 81];
        for r in std::fs::read(f).expect("--wings-donor").chunks_exact(32) {
            let p = boards(r.try_into().unwrap()).map(|b| b[0]);
            o.donors[count(p)].push(p);
        }
        for d in &mut o.donors {
            d.sort();
            d.dedup();
        }
    }
    let _ = OPT.set(o);
}
fn count(p: [u64; 2]) -> usize {
    p[0].count_ones().min(8) as usize * 9 + p[1].count_ones().min(8) as usize
}
/// The pawns read: those of the position or of its donor.
fn source(p: [u64; 2]) -> [u64; 2] {
    match opt().donors.get(count(p)) {
        Some(d) if !d.is_empty() => {
            let h = (p[0] ^ p[1].rotate_left(23)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            d[((h ^ h >> 32).wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 33) as usize % d.len()]
        }
        _ => p,
    }
}

/// Own and enemy pawns as view `p` (0 = the side to move) sees them, its king on files a to d.
fn seen(r: &Rec, bb: &[[u64; 6]; 2], pawns: [u64; 2], p: usize) -> [u64; 2] {
    let black = ((r[27] == 1) != (p == 1)) as usize;
    let right = bb[black][5] & 0xF0F0_F0F0_F0F0_F0F0 != 0;
    [pawns[black], pawns[1 - black]].map(|mut b| {
        if black == 1 {
            b = b.swap_bytes();
        }
        if right {
            b = b.reverse_bits().swap_bytes();
        }
        b
    })
}
/// Calls `f(wing, index)` for each pawn: wing 0 is the king's; 48 indices: the enemy's 24 on, by rank, file from the edge.
fn each(o: [u64; 2], mut f: impl FnMut(usize, usize)) {
    for c in 0..2 {
        let mut b = o[c] & 0x00FF_FFFF_FFFF_FF00;
        while b != 0 {
            let s = b.trailing_zeros() as usize;
            b &= b - 1;
            let (file, rank) = (s % 8, s / 8 - 1);
            f(file / 4, c * 24 + rank * 4 + if file < 4 { file } else { 7 - file });
        }
    }
}

/// A blocked pair on view `p`'s king's wing XOR three or more own pawns there.
fn sign(r: &Rec, bb: &[[u64; 6]; 2], p: usize) -> bool {
    let [o, e] = seen(r, bb, [bb[0][0], bb[1][0]], p).map(|b| b & 0x0F0F_0F0F_0F0F_0F0F);
    (o << 8 & e != 0) != (o.count_ones() >= 3)
}

/// Pairs of pawns of the set `near` (`pairs.rs`), numbered alike, apart from that code.
const NEAR: usize = 906;
/// Calls `f` with every pair of pawns and, from `NEAR` on, every fact of files of a view.
fn facts(o: [u64; 2], mut f: impl FnMut(usize)) {
    static NUMBER: OnceLock<Vec<u16>> = OnceLock::new();
    let number = NUMBER.get_or_init(|| {
        let (mut t, mut n) = (vec![u16::MAX; 96 * 96], 0);
        for a in 0..96usize {
            for b in a + 1..96 {
                let ((ra, rb), files) = ((a % 48 / 8, b % 48 / 8), (a % 8).abs_diff(b % 8));
                let same = a / 48 == b / 48;
                if files <= 1 && a % 48 != b % 48 && (if same { files == 0 || ra.abs_diff(rb) <= 2 } else { rb > ra }) {
                    t[a * 96 + b] = n;
                    n += 1;
                }
            }
        }
        assert_eq!(n as usize, NEAR);
        t
    });
    let (mut men, mut n) = ([0usize; 16], 0);
    for c in 0..2 {
        let mut b = o[c] & 0x00FF_FFFF_FFFF_FF00;
        while b != 0 && n < 16 {
            men[n] = b.trailing_zeros() as usize - 8 + 48 * c;
            b &= b - 1;
            n += 1;
        }
    }
    for i in 0..n {
        for j in i + 1..n {
            let x = number[men[i] * 96 + men[j]];
            if x != u16::MAX {
                f(x as usize);
            }
        }
    }
    for (i, m) in super::hot::file_facts(o[0], o[1]).into_iter().enumerate() {
        (0..8).filter(|k| m >> k & 1 == 1).for_each(|k| f(NEAR + i * 8 + k));
    }
}

#[cfg(test)]
pub fn pairs_of(r: &Rec, v: usize) -> Vec<usize> {
    let (bb, mut out) = (boards(r), vec![]);
    facts(seen(r, &bb, [bb[0][0], bb[1][0]], v), |f| if f < NEAR { out.push(f) });
    out
}

/// What `--wings-plant D` adds to the logit of the target: D x (F(mover) - F(other)); F = own knights less own bishops,
/// with the sign of (a blocked pair on the own king's wing) XOR (three or more own pawns there).
pub fn planted(r: &Rec) -> f32 {
    let bb = boards(r);
    let f = |p: usize| {
        let c = ((r[27] == 1) != (p == 1)) as usize;
        let u = bb[c][1].count_ones() as f32 - bb[c][2].count_ones() as f32;
        if sign(r, &bb, p) { u } else { -u }
    };
    opt().plant * (f(0) - f(1))
}

/// Sizes and places of everything, for `h` columns.
#[derive(Clone, Copy)]
pub struct Plan {
    h: usize,
    nf: usize,
    /// Encoders a view: 2 (wings) or 1 (`--wings-whole`).
    nh: usize,
    n1: usize,
    n2: usize,
    /// Scales a view (0: none), columns a half that `col` adds to, all outputs a view, outputs from both views.
    gates: usize,
    free: usize,
    no: usize,
    ns: usize,
    forms: u8,
}
pub fn plan(h: usize) -> Plan {
    let o = opt();
    let gates = if o.forms & GATE == 0 { 0 } else if o.gates == 0 { h / 2 } else { o.gates };
    let free = if o.forms & COL == 0 { 0 } else { h / 2 - rel::width(h) / 2 };
    assert!(gates == 0 || (h / 2) % gates == 0, "--wings-gates must divide H / 2");
    assert!(o.forms & COL == 0 || free > 0, "--wings col needs columns without relations");
    let (nh, nf) = if o.whole { (1, 96) } else { (2, 48) };
    let nf = nf + o.told as usize + if o.facts { NEAR + super::hot::FILES } else { 0 };
    Plan { h, nf, nh, n1: o.n1, n2: o.n2, gates, free, no: gates + 2 * free, ns: if o.forms & (SUM | ADD) != 0 { 2 * H1 } else { 0 }, forms: o.forms }
}
/// Pawns a view keeps.
const MEN: usize = 17 + 120 + 72;
impl Plan {
    // Parameters: E [nf][n1], its bias, R [nh n1][n2], its bias, O [n2][no], S [2 n2][ns].
    fn be(&self) -> usize { self.nf * self.n1 }
    fn r(&self) -> usize { self.be() + self.n1 }
    fn br(&self) -> usize { self.r() + self.nh * self.n1 * self.n2 }
    fn o(&self) -> usize { self.br() + self.n2 }
    fn s(&self) -> usize { self.o() + self.n2 * self.no }
    pub fn len(&self) -> usize { self.s() + 2 * self.n2 * self.ns }
    /// The places of E, its bias, R, its bias, O and S.
    #[cfg(test)]
    pub fn blocks(&self) -> [std::ops::Range<usize>; 6] {
        [0..self.be(), self.be()..self.r(), self.r()..self.br(), self.br()..self.o(), self.o()..self.s(), self.s()..self.len()]
    }
    /// The head's inputs (0 to 127) in integers: `w` the weights in 64ths, `acc` the sums in 255ths before additions.
    #[cfg(test)]
    pub fn in_integers(&self, w: &[i32], s: &Sample, acc: &[i32]) -> Vec<i32> {
        let (bb, half) = (boards(&s.rec), self.h / 2);
        let pawns = source([bb[0][0], bb[1][0]]);
        let mut x = vec![];
        for v in 0..2 {
            let mut a = vec![0i32; self.nh * self.n1];
            for (i, a) in a.iter_mut().enumerate() {
                *a = w[self.be() + i % self.n1];
            }
            let mut put = |wing: usize, f: usize| {
                let (e, f) = if self.nh == 2 { (wing, f) } else { (0, wing * 48 + f) };
                (0..self.n1).for_each(|k| a[e * self.n1 + k] += w[f * self.n1 + k]);
            };
            each(seen(&s.rec, &bb, pawns, v), &mut put);
            if opt().facts {
                facts(seen(&s.rec, &bb, pawns, v), |f| put(0, 96 + f));
            }
            let m: Vec<i32> = (0..self.n2).map(|k| {
                let t: i32 = a.iter().enumerate().map(|(j, a)| a.clamp(&0, &64) * w[self.r() + j * self.n2 + k]).sum();
                ((w[self.br() + k] * 64 + t + 32) >> 6).clamp(0, 64)
            }).collect();
            let out: Vec<i32> = (0..self.no).map(|k| m.iter().enumerate().map(|(j, m)| m * w[self.o() + j * self.no + k]).sum()).collect();
            let mut acc = acc[v * self.h..(v + 1) * self.h].to_vec();
            for k in 0..2 * self.free {
                acc[self.col(k)] += (out[self.gates + k] * 255 + 2048) >> 12;
            }
            for j in 0..half {
                let g = if self.gates == 0 { 64 } else { ((4096 + out[j * self.gates / half] + 32) >> 6).clamp(0, 127) };
                x.push(((acc[j].clamp(0, 255) * g * acc[j + half].clamp(0, 255) + (1 << 14)) >> 15).min(127));
            }
        }
        x
    }
    // Scratch of a sample: the gated inputs x [H], the products p [H], their scales [H], pawns [1 + 2 MEN + 2], the sums before their scales
    // [H1], scales and additions [2 H1], their gradients [2 H1]; then for each view a1, m, out and the gradients of each.
    fn men(&self) -> usize { 3 * self.h }
    fn sums(&self) -> usize { self.men() + 3 + 2 * MEN }
    fn sc(&self) -> usize { self.sums() + H1 }
    fn dsc(&self) -> usize { self.sc() + 2 * H1 }
    fn view(&self, v: usize) -> usize { self.dsc() + 2 * H1 + v * 2 * (self.nh * self.n1 + self.n2 + self.no) }
    fn a1(&self, v: usize) -> usize { self.view(v) }
    fn m(&self, v: usize) -> usize { self.a1(v) + self.nh * self.n1 }
    fn out(&self, v: usize) -> usize { self.m(v) + self.n2 }
    fn da1(&self, v: usize) -> usize { self.out(v) + self.no }
    fn dm(&self, v: usize) -> usize { self.da1(v) + self.nh * self.n1 }
    fn dout(&self, v: usize) -> usize { self.dm(v) + self.n2 }
    pub fn scratch(&self) -> usize { self.view(2) }
    /// Accumulator column of addition `k`.
    #[inline(always)]
    fn col(&self, k: usize) -> usize {
        let half = self.h / 2;
        k / self.free * half + half - self.free + k % self.free
    }
}

/// To a multiple of 1/64, halves up (`(x + 32) >> 6` of an integer in units of 1/4096).
#[inline(always)]
fn r64(x: f32) -> f32 {
    if qat() { (x * 64.0 + 0.5).floor() * (1.0 / 64.0) } else { x }
}
const TOP: f32 = 127.0 / 64.0;

pub(crate) fn init(h: usize, p: &mut [f32], rng: &Rng) {
    // A generator of its own, so that the rest of the net starts as it does without this.
    let mut rng = Rng(rng.0 ^ 0x5157_494E_4753_0001);
    let l = plan(h);
    p.fill(0.0);
    for x in &mut p[..l.be()] {
        *x = rng.uniform(if opt().facts { 0.25 } else { 0.45 });
    }
    p[l.be()..l.r()].fill(0.5);
    let a = 1.0 / ((l.nh * l.n1) as f32 / 2.0).sqrt();
    for x in &mut p[l.r()..l.br()] {
        *x = rng.uniform(a);
    }
    p[l.br()..l.o()].fill(0.25);
    for x in p {
        *x /= opt().fast;
    }
}

/// The weights as the forward pass reads them.
pub fn quantised(w: &[f32]) -> Vec<f32> {
    w.iter().map(|&x| q_w1(x * opt().fast)).collect()
}

#[inline(always)]
fn axpy(y: &mut [f32], a: f32, x: &[f32]) {
    for (y, x) in y.iter_mut().zip(x) {
        *y += a * *x;
    }
}
#[inline(always)]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut l = [0.0f32; 16];
    for (a, b) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for k in 0..16 {
            l[k] += a[k] * b[k];
        }
    }
    let mut s: f32 = l.iter().sum();
    let n = a.len() / 16 * 16;
    for (a, b) in a[n..].iter().zip(&b[n..]) {
        s += a * b;
    }
    s
}

/// Everything up to the head's inputs: `w` quantised weights, `acc` the 2H sums, to which `col` adds.
#[inline]
pub fn forward(l: &Plan, w: &[f32], s: &Sample, acc: &mut [f32], ws: &mut [f32]) {
    let bb = boards(&s.rec);
    let pawns = source([bb[0][0], bb[1][0]]);
    let h = l.h;
    for v in 0..2 {
        let (men, a1) = (l.men(), l.a1(v));
        for e in 0..l.nh {
            ws[a1 + e * l.n1..a1 + (e + 1) * l.n1].copy_from_slice(&w[l.be()..l.r()]);
        }
        let mut n = 0;
        let mut put = |wing: usize, f: usize| {
            let (e, f) = if l.nh == 2 { (wing, f) } else { (0, wing * 48 + f) };
            if n < MEN {
                ws[men + 1 + v * MEN + n] = (e * l.nf + f) as f32;
                axpy(&mut ws[a1 + e * l.n1..a1 + (e + 1) * l.n1], 1.0, &w[f * l.n1..(f + 1) * l.n1]);
                n += 1;
            }
        };
        each(seen(&s.rec, &bb, pawns, v), &mut put);
        if opt().facts {
            facts(seen(&s.rec, &bb, pawns, v), |f| put(0, 96 + f));
        }
        if opt().told && sign(&s.rec, &bb, v) {
            put(0, l.nf - 1);
        }
        ws[men + 1 + 2 * MEN + v] = n as f32;
        // The sums themselves stay in `a1`, for the slopes.
        let (head, rest) = ws.split_at_mut(l.m(v));
        let a = &head[a1..];
        let (m, rest) = rest.split_at_mut(l.n2);
        m.copy_from_slice(&w[l.br()..l.o()]);
        for (j, &x) in a.iter().enumerate() {
            if x > 0.0 {
                axpy(m, x.min(1.0), &w[l.r() + j * l.n2..l.r() + (j + 1) * l.n2]);
            }
        }
        let out = &mut rest[..l.no];
        out.fill(0.0);
        for (j, x) in m.iter_mut().enumerate() {
            *x = r64(*x);
            if *x > 0.0 && l.no > 0 {
                axpy(out, x.min(1.0), &w[l.o() + j * l.no..l.o() + (j + 1) * l.no]);
            }
        }
        for g in &mut out[..l.gates] {
            *g = r64(1.0 + *g);
        }
        for k in 0..2 * l.free {
            let x = out[l.gates + k];
            acc[v * h + l.col(k)] += if qat() { (x * 255.0 + 0.5).floor() / 255.0 } else { x };
        }
    }
    if l.ns > 0 {
        let sc = l.sc();
        ws[sc..sc + 2 * H1].fill(0.0);
        for v in 0..2 {
            for j in 0..l.n2 {
                let x = ws[l.m(v) + j].min(1.0);
                if x > 0.0 {
                    let at = l.s() + (v * l.n2 + j) * l.ns;
                    axpy(&mut ws[sc..sc + 2 * H1], x, &w[at..at + l.ns]);
                }
            }
        }
        for k in 0..H1 {
            ws[sc + k] = if l.forms & SUM != 0 { r64(1.0 + ws[sc + k]) } else { 1.0 };
            if l.forms & ADD == 0 {
                ws[sc + H1 + k] = 0.0;
            }
        }
    }
    let half = h / 2;
    let fine = qat();
    // Exact halves up, as `PW_HALF`; with scales the steps are of 1/32768, not of 1/512.
    let up = if l.gates > 0 { 0.5 + 1.0 / 65536.0 } else { PW_HALF };
    for v in 0..2 {
        let (head, rest) = ws.split_at_mut(l.men());
        let (x, head) = head.split_at_mut(h);
        let (p, g) = head.split_at_mut(h);
        let (x, p, g) = (&mut x[v * half..][..half], &mut p[v * half..][..half], &mut g[v * half..][..half]);
        if l.gates == 0 {
            g.fill(1.0);
        }
        for k in 0..l.gates {
            let run = half / l.gates;
            g[k * run..(k + 1) * run].fill(rest[l.out(v) - l.men() + k].clamp(0.0, TOP));
        }
        let (a, b) = acc[v * h..(v + 1) * h].split_at(half);
        for j in 0..half {
            p[j] = a[j].clamp(0.0, 1.0) * b[j].clamp(0.0, 1.0);
        }
        if fine {
            for j in 0..half {
                x[j] = (p[j] * g[j] * PW_QX + up).floor().min(127.0) / PW_QX;
            }
        } else {
            for j in 0..half {
                x[j] = (p[j] * g[j]).min(1.0);
            }
        }
    }
}
/// dLoss/dp of product `i` from dLoss/dx.
#[inline(always)]
pub fn through(l: &Plan, ws: &[f32], i: usize, e: f32) -> f32 {
    if l.gates == 0 {
        return e;
    }
    let g = ws[2 * l.h + i];
    if ws[l.h + i] * g < 1.0 { e * g } else { 0.0 }
}

/// The head's sums: `z` = `b1` and what the inputs give, now scaled and added to.
#[inline(always)]
pub fn mix(l: &Plan, ws: &mut [f32], b1: &[f32], z: &mut [f32; H1]) {
    if l.ns == 0 {
        return;
    }
    for k in 0..H1 {
        let s = z[k] - b1[k];
        ws[l.sums() + k] = s;
        z[k] = b1[k] + s * ws[l.sc() + k].clamp(0.0, TOP) + ws[l.sc() + H1 + k];
    }
}
/// dLoss/d(sum before its scale) from dLoss/dz.
#[inline(always)]
pub fn before(l: &Plan, ws: &[f32], dz: &[f32]) -> [f32; H1] {
    std::array::from_fn(|k| if l.ns == 0 { dz[k] } else { dz[k] * ws[l.sc() + k].clamp(0.0, TOP) })
}

/// All gradients inside. `dz`: dLoss/dz of the sums; `ex(i)`: dLoss/dx of input `i`; `dacc`: dLoss/dacc.
#[inline]
pub fn backward(l: &Plan, w: &[f32], ws: &mut [f32], dz: &[f32], ex: impl Fn(usize) -> f32, dacc: &[f32]) {
    let inside = |x: f32, top: f32| x > 0.0 && x < top;
    if l.ns > 0 {
        for k in 0..H1 {
            let g = ws[l.sc() + k];
            ws[l.dsc() + k] = if l.forms & SUM != 0 && inside(g, TOP) { dz[k] * ws[l.sums() + k] } else { 0.0 };
            ws[l.dsc() + H1 + k] = if l.forms & ADD != 0 { dz[k] } else { 0.0 };
        }
    }
    let half = l.h / 2;
    for v in 0..2 {
        let (out, dout) = (l.out(v), l.dout(v));
        ws[dout..dout + l.gates].fill(0.0);
        if l.gates > 0 {
            let run = half / l.gates;
            for g in 0..l.gates {
                let s = ws[out + g];
                if inside(s, TOP) {
                    let mut d = 0.0;
                    for i in v * half + g * run..v * half + (g + 1) * run {
                        let p = ws[l.h + i];
                        d += if p * s < 1.0 { ex(i) * p } else { 0.0 };
                    }
                    ws[dout + g] = d;
                }
            }
        }
        for k in 0..2 * l.free {
            ws[dout + l.gates + k] = dacc[v * l.h + l.col(k)];
        }
        for j in 0..l.n2 {
            let mut d = 0.0;
            if inside(ws[l.m(v) + j], 1.0) {
                if l.no > 0 {
                    d += dot(&w[l.o() + j * l.no..l.o() + (j + 1) * l.no], &ws[dout..dout + l.no]);
                }
                if l.ns > 0 {
                    let at = l.s() + (v * l.n2 + j) * l.ns;
                    d += dot(&w[at..at + l.ns], &ws[l.dsc()..l.dsc() + l.ns]);
                }
            }
            ws[l.dm(v) + j] = d;
        }
        for j in 0..l.nh * l.n1 {
            ws[l.da1(v) + j] = if inside(ws[l.a1(v) + j], 1.0) {
                dot(&w[l.r() + j * l.n2..l.r() + (j + 1) * l.n2], &ws[l.dm(v)..l.dm(v) + l.n2])
            } else {
                0.0
            };
        }
    }
}

/// Adds one sample's gradient to `g` (the block's), rows `r` of each matrix with `r % parts == part`; part 0 the biases.
#[inline]
pub fn grads(l: &Plan, ws: &[f32], g: &mut [f32], part: usize, parts: usize) {
    for v in 0..2 {
        let n = ws[l.men() + 1 + 2 * MEN + v] as usize;
        let (a1, da1, m, dm, dout) = (l.a1(v), l.da1(v), l.m(v), l.dm(v), l.dout(v));
        for &x in &ws[l.men() + 1 + v * MEN..][..n] {
            let (e, f) = (x as usize / l.nf, x as usize % l.nf);
            if f % parts == part {
                axpy(&mut g[f * l.n1..(f + 1) * l.n1], 1.0, &ws[da1 + e * l.n1..da1 + (e + 1) * l.n1]);
            }
        }
        if part == 0 {
            for e in 0..l.nh {
                axpy(&mut g[l.be()..l.r()], 1.0, &ws[da1 + e * l.n1..da1 + (e + 1) * l.n1]);
            }
            axpy(&mut g[l.br()..l.o()], 1.0, &ws[dm..dm + l.n2]);
        }
        for j in (part..l.nh * l.n1).step_by(parts) {
            let x = ws[a1 + j];
            if x > 0.0 {
                axpy(&mut g[l.r() + j * l.n2..l.r() + (j + 1) * l.n2], x.min(1.0), &ws[dm..dm + l.n2]);
            }
        }
        for j in (part..l.n2).step_by(parts) {
            let x = ws[m + j].min(1.0);
            if x > 0.0 {
                axpy(&mut g[l.o() + j * l.no..l.o() + (j + 1) * l.no], x, &ws[dout..dout + l.no]);
                let at = l.s() + (v * l.n2 + j) * l.ns;
                axpy(&mut g[at..at + l.ns], x, &ws[l.dsc()..l.dsc() + l.ns]);
            }
        }
    }
}

/// What `wings-look` gathers: mean and square of every activation and output, for each place of a view, with T of `planted`.
#[derive(Default)]
pub struct Look {
    n: f64,
    parts: Vec<(&'static str, Vec<[f64; 4]>)>,
    t: [f64; 2],
}
impl Look {
    pub fn add(&mut self, l: &Plan, ws: &[f32], r: &Rec) {
        for v in 0..2 {
            let bb = boards(r);
            let t = if sign(r, &bb, v) { 1.0 } else { -1.0 };
            self.n += 1.0;
            self.t[0] += t;
            self.t[1] += 1.0;
            let of = [("encoder", l.a1(v), l.nh * l.n1, 1.0), ("mix", l.m(v), l.n2, 1.0), ("gate", l.out(v), l.gates, TOP), ("col", l.out(v) + l.gates, 2 * l.free, 99.0), ("sums", l.sc(), if v == 0 { l.ns } else { 0 }, 99.0)];
            self.parts.resize(5, ("", vec![]));
            for (p, (name, at, n, top)) in self.parts.iter_mut().zip(of) {
                p.0 = name;
                if p.1.len() < n {
                    p.1.resize(n, [0.0; 4]);
                }
                for (q, x) in p.1.iter_mut().zip(&ws[at..at + n]) {
                    let x = (if top > 9.0 { *x } else { x.clamp(0.0, top) }) as f64;
                    *q = [q[0] + x, q[1] + x * x, q[2] + x * t, q[3] + 1.0];
                }
            }
        }
    }
    /// For each layer: units that move, and the means over units of mean, spread between positions, and |correlation| with T.
    pub fn print(&self) {
        let mt = self.t[0] / self.t[1];
        println!("T = +1 in {:.1}%", 50.0 * (1.0 + mt));
        for (name, q) in self.parts.iter().filter(|p| !p.1.is_empty()) {
            let s: Vec<[f64; 3]> = q.iter().map(|q| {
                let (m, sd) = (q[0] / q[3], (q[1] / q[3] - (q[0] / q[3]).powi(2)).max(0.0).sqrt());
                [m, sd, if sd > 0.0 { (q[2] / q[3] - m * mt) / sd / (1.0 - mt * mt).sqrt() } else { 0.0 }]
            }).collect();
            let n = s.len() as f64;
            let mean = |f: &dyn Fn(&[f64; 3]) -> f64| s.iter().map(f).sum::<f64>() / n;
            println!("{name}: {} units, {} move; mean {:.3}, spread {:.3} (most {:.3}), |correlation with T| {:.3} (most {:.3})", s.len(), s.iter().filter(|x| x[1] > 1e-3).count(), mean(&|x| x[0]), mean(&|x| x[1]),
                s.iter().map(|x| x[1]).fold(0.0, f64::max), mean(&|x| x[2].abs()), s.iter().map(|x| x[2].abs()).fold(0.0, f64::max));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(fen: &str, p: usize) -> Vec<(usize, usize)> {
        let r = crate::encode(&format!("{fen} | 0 | 0.5")).unwrap();
        let bb = boards(&r);
        let mut v = vec![];
        each(seen(&r, &bb, [bb[0][0], bb[1][0]], p), |w, f| v.push((w, f)));
        v.sort();
        v
    }

    #[test]
    fn pawns_by_hand() {
        // White: Kb1, pawns a2, h3, e4. Black: Kg8, pawns d5, h7.
        let fen = "6k1/7p/8/3p4/4P3/7P/P7/1K6 w - - 0 1";
        // White's view, not mirrored: a2 edge file 0 rank 0; h3 file 0 rank 1; e4 file 3 rank 2; d5 file 3 rank 3; h7 file 0 rank 5.
        assert_eq!(list(fen, 0), [(0, 0), (0, 24 + 15), (1, 4), (1, 11), (1, 24 + 20)]);
        // Black's, mirrored (king on g): own h7 on the king's wing, rank 0; own d5 on the other, rank 2; a2 rank 5 there; h3 rank 4; e4 rank 3.
        assert_eq!(list(fen, 1), [(0, 0), (0, 24 + 15), (0, 24 + 16), (1, 11), (1, 24 + 20)]);
        // Both wings alike: the same numbers.
        let v = list("6k1/8/8/p6p/8/2P2P2/P6P/6K1 w - - 0 1", 0);
        let wing = |w| v.iter().filter(|x| x.0 == w).map(|x| x.1).collect::<Vec<_>>();
        assert_eq!(wing(0), wing(1));
        assert_eq!(wing(0).len(), 3);
        assert_eq!(count([0xFF00, 0x0007_0000_0000_0000]), 75);
    }
}
