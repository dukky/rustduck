//! Choice of combinations, ridge readout and small layer.
use crate::{board::*, Row};
use std::io::{Read, Write};
/// The AND of literals (+64 if negated) and at most one transformed mask (step, +64 if negated).
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Combo { l: Vec<u8>, sub: Option<(u8, Box<Combo>)> }
pub const BASE: usize = 6;
const C: usize = 2 * REG;
impl Combo { fn len(&self) -> usize { self.l.len() + self.sub.is_some() as usize } fn depth(&self) -> usize { 1 + self.sub.as_ref().map_or(0, |s| s.1.depth()) } }

/// Wild literals: `XF`, `YF` stand for the knight's, bishop's, rook's and queen's reach in turn.
const XF: u8 = 60;
const YF: u8 = 61;
fn lname(l: u8) -> &'static str { match l { XF => "XF", YF => "YF", l => NAMES[l as usize] } }
/// A family's four combinations; others as they are.
pub fn expand(cs: &[Combo]) -> Vec<Combo> {
    fn put(c: &Combo, k: u8) -> Combo { Combo { l: c.l.iter().map(|&l| match l & 63 { XF => l & 64 | k, YF => l & 64 | (9 + k), _ => l }).collect(), sub: c.sub.as_ref().map(|(s, c)| (*s, Box::new(put(c, k)))) } }
    cs.iter().flat_map(|c| if wild(c) { (1..5).map(|k| put(c, k)).collect() } else { vec![c.clone()] }).collect()
}
fn wild(c: &Combo) -> bool { c.l.iter().any(|l| l & 63 >= XF) || c.sub.as_ref().is_some_and(|s| wild(&s.1)) }
pub fn name(c: &Combo) -> String {
    let no = |l: u8| if l & 64 != 0 { "!" } else { "" };
    let mut w: Vec<String> = c.l.iter().map(|&l| format!("{}{}", no(l), lname(l & 63))).collect();
    if let Some((s, c)) = &c.sub { w.push(format!("{}{}[ {} ]", no(*s), STEPS[*s as usize & 63], name(c))) }
    w.join(" ")
}
pub fn parse(s: &str) -> Combo { read_(&mut s.split_whitespace()) }
fn read_<'a>(it: &mut dyn Iterator<Item = &'a str>) -> Combo {
    let mut c = Combo::default();
    while let Some(w) = it.next() {
        if w == "]" { break }
        let (n, w) = match w.strip_prefix('!') { Some(w) => (64, w), None => (0, w) };
        if let Some(s) = w.strip_suffix('[') { c.sub = Some((n | STEPS.iter().position(|&x| x == s).unwrap() as u8, Box::new(read_(it)))) }
        else { c.l.push(n | NAMES.iter().position(|&x| x == w).unwrap_or_else(|| panic!("{w}")) as u8) }
    }
    c
}

#[derive(Clone)]
pub struct Lits { l: [[u64; ALL]; 2], r: [[u64; REG]; 2] }
pub fn lits(p: &Pos, broken: bool) -> Lits {
    let ((la, ra), (lb, rb)) = (literals(p, 0), literals(p, 1));
    let mut o = Lits { l: [la, lb], r: [ra, rb] };
    if broken { let mut s = hash(p); for x in 0..2 { for i in 0..ALL { o.l[x][i] = scatter(o.l[x][i], &o.r[x], &mut s) } } }
    o
}
#[inline(always)]
pub fn counts(c: &Combo, o: &Lits) -> [u8; C] {
    let mut out = [0; C];
    for x in 0..2 {
        let m = mask(c, &o.l[x]);
        for r in 0..REG { out[x * REG + r] = (m & o.r[x][r]).count_ones() as u8 }
    }
    out
}
#[inline]
fn mask(c: &Combo, o: &[u64; ALL]) -> u64 {
    let mut m = !0u64;
    for &l in &c.l { let v = o[l as usize & 63]; m &= if l & 64 != 0 { !v } else { v } }
    if let Some((s, c)) = &c.sub { let v = step(s & 63, mask(c, o)); m &= if s & 64 != 0 { !v } else { v } }
    m
}
pub fn sg(x: f32) -> f32 { 1.0 / (1.0 + (-x).exp()) }
fn men(p: &Pos) -> (f32, f32) {
    let n = |k: usize| (p.bb[0][k].count_ones() + p.bb[1][k].count_ones()) as f32;
    ((n(1) * 3.0 + n(2) * 3.0 + n(3) * 5.0 + n(4) * 9.0) / 62.0, (n(0) + n(1) + n(2) + n(3) + n(4) + 2.0) / 32.0)
}
fn base(p: &Pos, v: f32) -> ([f32; BASE], f32) { let (f, n) = men(p); let v = v.clamp(-1500.0, 1500.0) / 200.0; ([1.0, f, n, v, v * f, v * n], f) }

/// One position ready for fitting: target less today's expectation, and what a unit of the readout changes.
pub struct Set { pub p: Vec<Pos>, pub v: Vec<f32>, pub t: Vec<f32>, pub k: Vec<f32>, pub b: Vec<f32> }
pub fn single(i: u8) -> Combo { Combo { l: vec![i], sub: None } }
impl Set {
    fn yg(&self, i: usize) -> (f32, f32) { let q = sg(self.k[i] * (self.v[i] + self.b[i])); (self.t[i] - q, self.k[i] * q * (1.0 - q)) }
}
/// Row of the design matrix, times `g`.
fn design(p: &Pos, v: f32, g: f32, cs: &[Combo], broken: bool, x: &mut [f32]) {
    let (b, f) = base(p, v); for (x, b) in x.iter_mut().zip(b) { *x = b * g }
    if cs.is_empty() { return }
    let o = lits(p, broken);
    for (c, x) in cs.iter().zip(x[BASE..].chunks_exact_mut(2 * C)) { let n = counts(c, &o); for j in 0..C { let z = n[j] as f32 * 0.25 * g; x[j] = z; x[C + j] = z * f } }
}
/// `g += xT x` for the upper triangle; `n` columns, the last of them the target.
fn syrk(x: &[f32], n: usize, g: &mut [f64], tmp: &mut [f32]) {
    tmp.fill(0.0);
    for b in x.chunks(8 * n) {
        if b.len() < 8 * n { for r in b.chunks_exact(n) { for i in 0..n { let a = r[i]; for j in i..n { tmp[i * n + j] += a * r[j] } } } continue }
        for i in 0..n {
            let a: [f32; 8] = std::array::from_fn(|q| b[q * n + i]);
            if a == [0.0; 8] { continue }
            let (r0, r1, r2, r3) = (&b[i..n], &b[n + i..2 * n], &b[2 * n + i..3 * n], &b[3 * n + i..4 * n]);
            let (r4, r5, r6, r7) = (&b[4 * n + i..5 * n], &b[5 * n + i..6 * n], &b[6 * n + i..7 * n], &b[7 * n + i..8 * n]);
            let t = &mut tmp[i * n + i..i * n + n]; let m = t.len();
            let (r0, r1, r2, r3, r4, r5, r6, r7) = (&r0[..m], &r1[..m], &r2[..m], &r3[..m], &r4[..m], &r5[..m], &r6[..m], &r7[..m]);
            for j in 0..m { t[j] += a[0] * r0[j] + a[1] * r1[j] + a[2] * r2[j] + a[3] * r3[j] + a[4] * r4[j] + a[5] * r5[j] + a[6] * r6[j] + a[7] * r7[j] }
        }
    }
    for (g, t) in g.iter_mut().zip(tmp.iter()) { *g += *t as f64 }
}
/// Solves for the first `n - 1` columns; returns weights and how much of the target's square they take.
fn solve(g: &[f64], n: usize, ridge: f64) -> (Vec<f32>, f64) {
    let m = n - 1; let mut l = vec![0f64; m * m];
    for i in 0..m {
        for j in 0..=i {
            let mut s = g[j * n + i]; if i == j { s = s * (1.0 + if i < BASE { 1e-7 } else { ridge }) + 1e-9 }
            let (a, b) = (&l[i * m..i * m + j], &l[j * m..j * m + j]); s -= a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
            l[i * m + j] = if i == j { s.max(1e-12).sqrt() } else { s / l[j * m + j] };
        }
    }
    let mut w = vec![0f64; m];
    for i in 0..m { let s: f64 = (0..i).map(|j| l[i * m + j] * w[j]).sum(); w[i] = (g[i * n + m] - s) / l[i * m + i] }
    let took = w.iter().map(|x| x * x).sum();
    for i in (0..m).rev() { let s: f64 = (i + 1..m).map(|j| l[j * m + i] * w[j]).sum(); w[i] = (w[i] - s) / l[i * m + i] }
    (w.iter().map(|&x| x as f32).collect(), took)
}
fn threads() -> usize { std::env::var("T").map_or(1, |t| t.parse().unwrap()) }
fn gram(s: &Set, cs: &[Combo], broken: bool, y: Option<&[f32]>, to: usize) -> Vec<f64> {
    let n = BASE + 2 * C * cs.len() + 1; let t = threads(); let next = std::sync::atomic::AtomicUsize::new(0);
    let parts: Vec<Vec<f64>> = std::thread::scope(|sc| (0..t).map(|_| sc.spawn(|| {
        let (mut g, mut tmp) = (vec![0f64; n * n], vec![0f32; n * n]); const B: usize = 8192; let mut x = vec![0f32; B * n];
        loop {
            let a = next.fetch_add(B, std::sync::atomic::Ordering::Relaxed); if a >= to { return g }
            let e = (a + B).min(to);
            for (i, r) in (a..e).zip(x.chunks_exact_mut(n)) { let (d, w) = s.yg(i); design(&s.p[i], s.v[i], w, cs, broken, r); r[n - 1] = y.map_or(d, |y| y[i]) }
            syrk(&x[..(e - a) * n], n, &mut g, &mut tmp);
        }
    })).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
    let mut g = vec![0f64; n * n]; for p in parts { for (a, b) in g.iter_mut().zip(p) { *a += b } } g
}
fn apply(w: &[f32], p: &Pos, v: f32, cs: &[Combo], broken: bool, x: &mut Vec<f32>) -> f32 { x.resize(w.len(), 0.0); design(p, v, 1.0, cs, broken, x); x.iter().zip(w).map(|(a, b)| a * b).sum() }

/// Chooses `n` combinations one after the other by what they take of what is left.
pub fn choose(s: &Set, n: usize, broken: bool, seed: u64, deep: usize, fam: bool) -> Vec<Combo> {
    let m = s.p.len().min(400_000); let few = 130_000.min(m);
    let l: Vec<Lits> = s.p[..m].iter().map(|p| lits(p, broken)).collect();
    let yg: Vec<(f32, f32)> = (0..m).map(|i| s.yg(i)).collect();
    let b: Vec<([f32; BASE], f32)> = (0..m).map(|i| base(&s.p[i], s.v[i])).collect();
    let mut rng = mix(seed); let mut out: Vec<Combo> = vec![];
    let mut y: Vec<f32> = yg.iter().map(|x| x.0).collect();
    let mut round = 0;
    loop {
        { // what is left after all chosen so far
            let all_ = expand(&out);
            let g = gram(s, &all_, broken, None, m); let (w, took) = solve(&g, BASE + 2 * C * all_.len() + 1, 1e-3); let mut x = vec![];
            let all: f64 = yg.iter().map(|x| (x.0 as f64).powi(2)).sum();
            for i in 0..m { y[i] = yg[i].0 - yg[i].1 * apply(&w, &s.p[i], s.v[i], &all_, broken, &mut x) }
            println!("  {} taken {:.4}% of the label's rest{}", out.len(), 100.0 * took / all, out.last().map_or(String::new(), |c| "  ".to_string() + &name(c)));
        }
        if out.len() >= n { break }
        let gain = |c: &Combo, a: usize, e: usize| -> f64 {
            let e4 = expand(std::slice::from_ref(c)); #[allow(non_snake_case)] let N = BASE + 2 * C * e4.len() + 1; let (mut g, mut tmp) = (vec![0f64; N * N], vec![0f32; N * N]); let mut x = vec![0f32; 1024 * N];
            let mut any = 0u64;
            for i0 in (a..e).step_by(1024) {
                let i1 = (i0 + 1024).min(e);
                for (i, r) in (i0..i1).zip(x.chunks_exact_mut(N)) {
                    let w = yg[i].1;
                    for j in 0..BASE { r[j] = b[i].0[j] * w }
                    for (c, r) in e4.iter().zip(r[BASE..].chunks_exact_mut(2 * C)) { let k = counts(c, &l[i]); for j in 0..C { let z = k[j] as f32 * 0.25 * w; any += (k[j] > 0) as u64; r[j] = z; r[C + j] = z * b[i].1 } }
                    r[N - 1] = y[i];
                }
                syrk(&x[..(i1 - i0) * N], N, &mut g, &mut tmp);
            }
            if any < (e - a) as u64 / 50 { 0.0 } else { solve(&g, N, 1e-3).1 }
        };
        let many = |c: &[Combo], a: usize, e: usize| -> Vec<(f64, Combo)> {
            let next = std::sync::atomic::AtomicUsize::new(0);
            let mut r: Vec<(f64, Combo)> = std::thread::scope(|sc| (0..threads()).map(|_| sc.spawn(|| { let mut o = vec![]; loop { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if i >= c.len() { return o } o.push((gain(&c[i], a, e), c[i].clone())) } })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect());
            r.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))); r
        };
        let a = (mix(seed ^ round as u64) as usize) % (m - few + 1);
        let c: Vec<Combo> = (0..1600).map(|_| loop { let c = random(&mut rng, deep, fam); if !fam || wild(&c) { break c } }).collect();
        let mut top = many(&c, a, a + few);
        for _ in 0..2 { // changes of the best and of those already chosen
            let from: Vec<Combo> = top.iter().take(24).map(|x| x.1.clone()).chain(out.iter().cloned()).collect();
            let c: Vec<Combo> = (0..500).map(|i| loop { let c = change(&from[i % from.len()], &mut rng, deep, fam); if !fam || wild(&c) { break c } }).collect();
            top.extend(many(&c, a, a + few)); top.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))); top.dedup_by(|a, b| a.1 == b.1);
        }
        let c: Vec<Combo> = top.into_iter().map(|x| x.1).filter(|c| !out.contains(c)).take(40).collect();
        let take = 1 + (out.len() >= 24) as usize; out.extend(many(&c, 0, m).into_iter().take(take).map(|x| x.1)); round += 1;
        let _ = std::io::stdout().flush();
    }
    out
}
fn lit(rng: &mut u64, fam: bool) -> u8 { *rng = mix(*rng); (if fam && *rng >> 40 & 7 < 2 { if *rng >> 45 & 7 < 5 { XF } else { YF } } else { (*rng % LITS as u64) as u8 }) | if *rng >> 32 & 7 < 3 { 64 } else { 0 } }
fn tidy(mut c: Combo) -> Combo { c.l.sort_by_key(|l| l & 63); c.l.dedup_by_key(|l| *l & 63); c }
fn ok(c: &Combo) -> bool { c.len() > 1 && (c.l.iter().any(|l| l & 64 == 0) || c.sub.as_ref().is_some_and(|s| s.0 & 64 == 0)) }
/// `deep`: the number of layers allowed.
pub fn random(rng: &mut u64, deep: usize, fam: bool) -> Combo {
    loop {
        *rng = mix(*rng); let sub = deep > 1 && *rng >> 50 & 3 > 0; let n = (if sub { 1 } else { 2 }) + (*rng >> 20) % 3;
        let l = (0..n).map(|_| lit(rng, fam)).collect();
        let sub = if sub { *rng = mix(*rng); let s = (*rng % 5) as u8 | if *rng >> 9 & 3 == 0 { 64 } else { 0 }; Some((s, Box::new(inner(rng, deep - 1, fam)))) } else { None };
        let c = tidy(Combo { l, sub }); if ok(&c) { return c }
    }
}
/// A mask to be stepped from may be a single literal.
fn inner(rng: &mut u64, deep: usize, fam: bool) -> Combo { *rng = mix(*rng); if *rng & 3 == 0 { Combo { l: vec![lit(rng, fam) & 63], sub: None } } else { random(rng, deep, fam) } }
fn change(c: &Combo, rng: &mut u64, deep: usize, fam: bool) -> Combo {
    loop {
        let mut d = c.clone(); *rng = mix(*rng); let r = *rng >> 8; let at = if d.l.is_empty() { 0 } else { r as usize % d.l.len() };
        match *rng % 8 {
            0 if d.l.len() < 4 => d.l.push(lit(rng, fam)), 1 if d.l.len() > 1 => { d.l.remove(at); } 2 if !d.l.is_empty() => d.l[at] ^= 64,
            3 | 4 if deep > 1 => match &mut d.sub {
                None => d.sub = Some(((r % 5) as u8, Box::new(inner(rng, deep - 1, fam)))),
                Some(s) => match r % 5 { 0 => d.sub = None, 1 => s.0 ^= 64, 2 => s.0 = s.0 & 64 | (r >> 9) as u8 % 5, _ => s.1 = Box::new(change(&s.1, rng, deep - 1, fam)) } },
            5 if deep > 1 && d.depth() < deep => d = Combo { l: vec![lit(rng, fam)], sub: Some(((r % 5) as u8, Box::new(d))) }, // one more layer round it
            _ if !d.l.is_empty() => d.l[at] = lit(rng, fam), _ => {} }
        let d = tidy(d); if ok(&d) && d.depth() <= deep && d != *c { return d }
    }
}
/// 32 hidden units on the counts, added to the ridge readout `w`.
struct Net { mean: Vec<f32>, sd: Vec<f32>, a: Vec<f32>, o: Vec<f32>, n: usize }
const HID: usize = 32;
impl Net {
    fn input(&self, p: &Pos, v: f32, cs: &[Combo], broken: bool, w: &[f32], full: &mut Vec<f32>, x: &mut [f32]) -> f32 {
        let e = apply(w, p, v, cs, broken, full); x[..BASE].copy_from_slice(&full[..BASE]);
        for (i, c) in full[BASE..].chunks_exact(2 * C).enumerate() { x[BASE + i * C..][..C].copy_from_slice(&c[..C]) }
        for (x, (m, s)) in x.iter_mut().zip(self.mean.iter().zip(&self.sd)) { *x = (*x - m) * s } x[0] = 1.0; e
    }
    fn forward(&self, x: &[f32], h: &mut [f32; HID]) -> f32 { let mut o = 0.0; for (j, h) in h.iter_mut().enumerate() { *h = dot(&self.a[j * self.n..][..self.n], x).max(0.0); o += *h * self.o[j] } o * 100.0 }
    fn train(s: &Set, cs: &[Combo], broken: bool, w: &[f32], seed: u64) -> Net {
        let n = BASE + C * cs.len(); let mut rng = mix(seed); let mut u = || { rng = mix(rng); (rng >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0 };
        let mut t = Net { mean: vec![0.0; n], sd: vec![1.0; n], a: (0..n * HID).map(|_| 0.0).collect(), o: vec![0.0; HID], n };
        let (mut full, mut x) = (vec![], vec![0f32; n]); let (mut m1, mut m2) = (vec![0f64; n], vec![0f64; n]); let few = 100_000.min(s.p.len());
        for i in 0..few { t.input(&s.p[i], s.v[i], cs, broken, w, &mut full, &mut x); for j in 0..n { m1[j] += x[j] as f64; m2[j] += (x[j] as f64).powi(2) } }
        for j in 0..n { let m = m1[j] / few as f64; t.mean[j] = m as f32; t.sd[j] = (1.0 / (m2[j] / few as f64 - m * m).max(1e-3).sqrt()) as f32 }
        let a0 = 1.0 / (n as f32).sqrt(); for a in &mut t.a { *a = u() * a0 }
        let len = n * HID + HID; let (mut m, mut v2) = (vec![0f32; len], vec![0f32; len]); const B: usize = 4096; const EP: usize = 6;
        let steps = s.p.len() / B * EP; let mut step = 0; let th = threads();
        for _ in 0..EP { for b0 in (0..s.p.len() / B).map(|i| i * B) {
            let parts: Vec<Vec<f32>> = std::thread::scope(|sc| (0..th).map(|q| { let t = &t; sc.spawn(move || {
                let mut g = vec![0f32; len]; let (mut full, mut x, mut h) = (vec![], vec![0f32; n], [0f32; HID]);
                for i in b0 + B * q / th..b0 + B * (q + 1) / th {
                    let e = t.input(&s.p[i], s.v[i], cs, broken, w, &mut full, &mut x) + t.forward(&x, &mut h);
                    let q = sg(s.k[i] * (s.v[i] + s.b[i] + e)); let d = (q - s.t[i]) * q * (1.0 - q) * s.k[i] * 100.0 * 100.0;
                    for j in 0..HID { if h[j] > 0.0 { g[n * HID + j] += d * h[j]; let d = d * t.o[j]; for (g, x) in g[j * n..][..n].iter_mut().zip(&x) { *g += d * x } } }
                } g }) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
            step += 1; let lr = 1.5e-3 * (1.0 - step as f32 / steps as f32).max(0.02); let (c1, c2) = (1.0 - 0.9f32.powi(step as i32), 1.0 - 0.999f32.powi(step as i32));
            let mut g = vec![0f32; len]; for p in parts { for (a, b) in g.iter_mut().zip(p) { *a += b / B as f32 } }
            for i in 0..len { m[i] = 0.9 * m[i] + 0.1 * g[i]; v2[i] = 0.999 * v2[i] + 0.001 * g[i] * g[i]; let d = lr * (m[i] / c1 / ((v2[i] / c2).sqrt() + 1e-8)); let w = if i < n * HID { &mut t.a[i] } else { &mut t.o[i - n * HID] }; *w -= d + lr * 1e-3 * *w }
        } }
        t
    }
}
/// For question 2: a plain piece-square net, both perspectives, `h` columns each, squared clipped units, one row of output weights for each of 8 piece counts.
struct Pst { h: usize, a: Vec<f32>, o: Vec<f32> }
impl Pst {
    fn feats(p: &Pos, s: usize, out: &mut Vec<usize>) { out.clear(); let me = p.stm as usize ^ s; for c in 0..2 { for k in 0..6 { let mut x = p.bb[c ^ me][k]; while x != 0 { let q = x.trailing_zeros() as usize ^ if me == 1 { 56 } else { 0 }; x &= x - 1; out.push(c * 384 + k * 64 + q) } } } }
    fn bucket(p: &Pos) -> usize { ((p.bb.iter().flatten().map(|b| b.count_ones()).sum::<u32>() as usize - 1) / 4).min(7) }
    fn forward(&self, p: &Pos, f: &mut [Vec<usize>; 2], acc: &mut [f32]) -> f32 {
        let h = self.h; let mut o = 0.0; let w = &self.o[Self::bucket(p) * 2 * h..][..2 * h];
        for s in 0..2 { Self::feats(p, s, &mut f[s]); let a = &mut acc[s * h..][..h]; a.copy_from_slice(&self.a[768 * h..]); for &i in &f[s] { for (a, w) in a.iter_mut().zip(&self.a[i * h..][..h]) { *a += w } } for (a, w) in a.iter().zip(&w[s * h..]) { let c = a.clamp(0.0, 1.0); o += c * c * w } }
        o * 100.0
    }
    fn train(s: &Set, w: &[f32], h: usize, seed: u64) -> Pst {
        let mut rng = mix(seed); let mut u = || { rng = mix(rng); (rng >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0 };
        let mut t = Pst { h, a: (0..769 * h).map(|_| u() * 0.1).collect(), o: vec![0.0; 16 * h] }; for b in &mut t.a[768 * h..] { *b = 0.4 }
        for b in &mut t.o { *b = 0.0 } let na = t.a.len(); let len = na + t.o.len(); let (mut m, mut v2) = (vec![0f32; len], vec![0f32; len]);
        const B: usize = 4096; const EP: usize = 6; let steps = s.p.len() / B * EP; let mut step = 0; let th = threads();
        for _ in 0..EP { for b0 in (0..s.p.len() / B).map(|i| i * B) {
            let parts: Vec<Vec<f32>> = std::thread::scope(|sc| (0..th).map(|q| { let t = &t; sc.spawn(move || {
                let mut g = vec![0f32; len]; let (mut f, mut acc, mut x) = ([vec![], vec![]], vec![0f32; 2 * h], vec![]);
                for i in b0 + B * q / th..b0 + B * (q + 1) / th {
                    let e = apply(w, &s.p[i], s.v[i], &[], false, &mut x) + t.forward(&s.p[i], &mut f, &mut acc); let q = sg(s.k[i] * (s.v[i] + s.b[i] + e)); let d = (q - s.t[i]) * q * (1.0 - q) * s.k[i] * 1e4; let ob = Self::bucket(&s.p[i]) * 2 * h;
                    for side in 0..2 { let a = &mut acc[side * h..][..h]; for (j, a) in a.iter_mut().enumerate() { let c = a.clamp(0.0, 1.0); g[na + ob + side * h + j] += d * c * c; *a = if *a > 0.0 && *a < 1.0 { d * 2.0 * c * t.o[ob + side * h + j] } else { 0.0 } } for &i in f[side].iter().chain([&768]) { for (g, a) in g[i * h..][..h].iter_mut().zip(a.iter()) { *g += a } } }
                } g }) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
            step += 1; let lr = 1.5e-3 * (1.0 - step as f32 / steps as f32).max(0.02); let (c1, c2) = (1.0 - 0.9f32.powi(step as i32), 1.0 - 0.999f32.powi(step as i32));
            let mut g = vec![0f32; len]; for p in parts { for (a, b) in g.iter_mut().zip(p) { *a += b / B as f32 } }
            for i in 0..len { m[i] = 0.9 * m[i] + 0.1 * g[i]; v2[i] = 0.999 * v2[i] + 0.001 * g[i] * g[i]; let d = lr * (m[i] / c1 / ((v2[i] / c2).sqrt() + 1e-8)); let w = if i < na { &mut t.a[i] } else { &mut t.o[i - na] }; *w -= d + lr * 1e-3 * *w }
        } } t
    }
}
pub fn dot(a: &[f32], b: &[f32]) -> f32 { let mut s = [0f32; 16]; let (ca, cb) = (a.chunks_exact(16), b.chunks_exact(16)); let r: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum(); for (x, y) in ca.zip(cb) { for i in 0..16 { s[i] += x[i] * y[i] } } s.iter().sum::<f32>() + r }

fn best_k(v: &[f32], t: &[f32]) -> f32 { let f = |k: f32| v.iter().zip(t).map(|(v, t)| ((sg(k * v) - t) as f64).powi(2)).sum::<f64>(); let (mut a, mut b) = (5e-4f32, 2e-2f32); for _ in 0..30 { let (x, y) = (b - 0.618 * (b - a), a + 0.618 * (b - a)); if f(x) < f(y) { b = y } else { a = x } } (a + b) / 2.0 }
fn values(f: &str) -> Vec<f32> { std::fs::read_to_string(f).unwrap_or_else(|_| panic!("{f}")).lines().map(|l| l.trim().parse().unwrap()).collect() }
/// `run DIR NET ARM...` with DIR/s.pos, DIR/s.NET (values), DIR/J.tsv, N.tsv (truth, tab, fen) and J.NET, N.NET. Env: PLANT=share, MIX=1, T=threads, OUT=prefix.
pub fn run(a: &[String]) {
    let (d, net) = (&a[0], &a[1]); let env = |k: &str| std::env::var(k).ok(); let pre = env("OUT").unwrap_or_default();
    let mut raw = vec![]; std::fs::File::open(format!("{d}/s.pos")).unwrap().read_to_end(&mut raw).unwrap();
    let rows: Vec<Row> = raw.chunks_exact(112).map(|r| { let mut p = Pos::default(); for i in 0..12 { p.bb[i / 6][i % 6] = u64::from_le_bytes(r[8 * i..8 * i + 8].try_into().unwrap()) } p.stm = r[101]; Row { p, score: i16::from_le_bytes([r[96], r[97]]), res: r[98], src: r[99], part: r[100], game: u64::from_le_bytes(r[104..112].try_into().unwrap()) as u32 } }).collect(); drop(raw);
    let v = values(&format!("{d}/s.{net}")); assert_eq!(v.len(), rows.len());
    let read = |n: &str| -> (Vec<f32>, Vec<Pos>, Vec<f32>) { let (t, p) = std::fs::read_to_string(format!("{d}/{n}.tsv")).unwrap().lines().map(|l| { let (t, f) = l.split_once('\t').unwrap(); (t.parse::<f32>().unwrap(), from_fen(f)) }).unzip(); let v = values(&format!("{d}/{n}.{net}")); (t, p, v) };
    let judged = [read("J"), read("N")];
    // The planted knowledge: rooks of ours that reach the open rays of their king where no pawn and no minor piece of theirs guards.
    let hidden = parse("XR !YP !Ymin Rays"); let c = |p: &Pos| { let k = counts(&hidden, &lits(p, false)); k[..REG].iter().map(|&x| x as f32).sum::<f32>() - k[REG..].iter().map(|&x| x as f32).sum::<f32>() };
    let lg = |t: f32| { let t = t.clamp(1e-4, 1.0 - 1e-4); (t / (1.0 - t)).ln() };
    let (jt, jp, jv) = &judged[0]; let kj = best_k(jv, jt); let mut amp = 0f32;
    if let Some(share) = env("PLANT") {
        let share: f64 = share.parse().unwrap(); let mse = jv.iter().zip(jt).map(|(v, t)| ((sg(kj * v) - t) as f64).powi(2)).sum::<f64>(); let cj: Vec<f32> = jp.iter().map(|p| c(p)).collect();
        let (mut lo, mut hi) = (0f32, 100f32); for _ in 0..40 { amp = (lo + hi) / 2.0; let e = cj.iter().zip(jt).map(|(c, t)| ((sg(lg(*t) + kj * amp * c) - t) as f64).powi(2)).sum::<f64>(); if e < share * mse { lo = amp } else { hi = amp } }
        for ((t, p, _), n) in judged.iter().zip(["J", "N"]) { let mut f = std::fs::File::create(format!("{d}/{pre}truth.{n}")).unwrap(); for (t, p) in t.iter().zip(p) { writeln!(f, "{}", sg(lg(*t) + kj * amp * c(p))).unwrap() } }
        println!("planted: {} engine units a square, {share} of today's error on J", amp);
    }
    let mix_label = env("MIX").is_some();
    let raw_t = |r: &Row, k: f32| { let t = sg(k * r.score as f32 + if amp > 0.0 { kj * amp * c(&r.p) } else { 0.0 }); if mix_label { 0.5 * t + 0.25 * r.res as f32 } else { t } };
    // Labels: sigmoid(score * a), a by source from the games' results; so is the scale k of today's values, from the labels.
    let (mut k, mut la) = ([0f32; 2], [0f32; 2]);
    for s in 0..2 { let i: Vec<&Row> = rows.iter().filter(|r| r.src == s as u8 && r.part == 0).step_by(4).collect(); la[s] = best_k(&i.iter().map(|r| r.score as f32).collect::<Vec<_>>(), &i.iter().map(|r| r.res as f32 / 2.0).collect::<Vec<_>>()) }
    for s in 0..2 { let i: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].src == s as u8 && rows[i].part == 0).step_by(4).collect(); k[s] = best_k(&i.iter().map(|&i| v[i]).collect::<Vec<_>>(), &i.iter().map(|&i| raw_t(&rows[i], la[rows[i].src as usize])).collect::<Vec<_>>()) }
    println!("{} rows; scale own 1/{:.0}, lc0 1/{:.0}, judged 1/{:.0}; labels 1/{:.0}, 1/{:.0}", rows.len(), 1.0 / k[0], 1.0 / k[1], 1.0 / kj, 1.0 / la[0], 1.0 / la[1]);
    let mut ix: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].part == 0 && rows[i].src == 1).collect(); ix.sort_by_key(|&i| mix(i as u64));
    let mut fitset = Set { b: vec![0.0; ix.len()], p: ix.iter().map(|&i| rows[i].p).collect(), v: ix.iter().map(|&i| v[i]).collect(), t: ix.iter().map(|&i| raw_t(&rows[i], la[rows[i].src as usize])).collect(), k: ix.iter().map(|&i| k[rows[i].src as usize]).collect() };
    let held: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].part > 0).collect();
    { let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{d}/{pre}held.txt")).unwrap()); for &i in &held { let r = &rows[i]; writeln!(f, "{} {} {} {} {} {}", r.part, r.src, r.game, v[i], raw_t(r, la[r.src as usize]), tactical(&r.p).1 as u8).unwrap() } }
    println!("fit {} held {}", ix.len(), held.len());
    let hand = std::fs::read_to_string("fixed.txt").unwrap().lines().filter(|l| !l.starts_with('#')).map(parse).collect::<Vec<_>>();
    // The base readout first (its small layer, on value, phase and number of men); every arm is fitted to what it leaves and added to it.
    let bw = { let g = gram(&fitset, &[], false, None, fitset.p.len()); solve(&g, BASE + 1, 1e-7).0 }; let bn = Net::train(&fitset, &[], false, &bw, 1);
    let off = |p: &Pos, v: f32| -> f32 { let (mut f, mut x, mut h) = (vec![], [0f32; BASE], [0f32; HID]); let e = bn.input(p, v, &[], false, &bw, &mut f, &mut x); e + bn.forward(&x, &mut h) };
    let b: Vec<f32> = fitset.p.iter().zip(&fitset.v).map(|(p, v)| off(p, *v)).collect(); fitset.b = b;
    for arm in &a[2..] {
        let t0 = std::time::Instant::now(); let (kind, seed) = arm.split_once(':').map_or((arm.as_str(), 1), |(k, s)| (k, s.parse::<u64>().unwrap())); let broken = kind.starts_with("broken");
        let cs: Vec<Combo> = match kind {
            "base" | "pst" => vec![], "prefix" => std::fs::read_to_string(format!("{d}/{pre}deep.combos")).unwrap().lines().take(seed as usize).map(parse).collect(), "mob" => (0..9).filter(|&i| i != 6).map(|i| Combo { l: vec![i], sub: None }).collect(), "fixed" => hand.clone(),
            "rand" => { let mut r = mix(seed * 1000); let mut o: Vec<Combo> = vec![]; while o.len() < 24 { let c = random(&mut r, 3, false); let n: u32 = (0..2000).map(|i| counts(&c, &lits(&fitset.p[i], false)).iter().map(|&x| x as u32).sum::<u32>()).sum(); if n > 400 { o.push(c) } } o }
            "rel" => { let x = ["XP", "XN", "XB", "XR", "XQ", "XK"]; x.iter().flat_map(|a| ["Ypn", "Yn", "Yb", "Yr", "Yq", "Xp", "Xn", "Xb", "Xr", "Xq"].iter().map(move |b| parse(&format!("{a} {b}")))).collect() }
            "learn" | "deep" | "broken" => choose(&fitset, env("SIZE").map_or(24, |s| s.parse().unwrap()), broken, seed, if kind == "learn" { 1 } else { 3 }, false),
            "wide" | "brokenwide" => expand(&choose(&fitset, env("SIZE").map_or(6, |s| s.parse().unwrap()), broken, seed, 3, true)),
            // The chosen combinations of `deep` read back, with squares scattered: the same masks, only the coincidence gone.
            "read" => std::fs::read_to_string(format!("{d}/{}.combos", ["", "deep", "learn", "wide", "broken", "brokenwide"][seed as usize])).unwrap().lines().map(parse).collect(),
            "brokenread" => std::fs::read_to_string(format!("{d}/{pre}deep:{seed}.combos")).unwrap().lines().map(parse).collect(),
            _ => panic!("{arm}") };
        std::fs::write(format!("{d}/{pre}{arm}.combos"), cs.iter().map(|c| name(c) + "\n").collect::<String>()).unwrap();
        let g = gram(&fitset, &cs, broken, None, fitset.p.len()); let n = BASE + 2 * C * cs.len() + 1;
        // The ridge is chosen on `tune`.
        let tune: Vec<usize> = held.iter().copied().filter(|&i| rows[i].part == 1 && rows[i].src == 1).collect(); let (mut best, mut w) = (f64::MAX, vec![]);
        for r in [1e-5, 1e-3, 1e-2, 1e-1, 1.0, 10.0, 100.0] { let x = solve(&g, n, r).0; let mut b = vec![]; let e = tune.iter().step_by(2).map(|&i| { let q = &rows[i]; let k = k[q.src as usize]; ((sg(k * (v[i] + off(&q.p, v[i]) + apply(&x, &q.p, v[i], &cs, broken, &mut b))) - raw_t(q, la[q.src as usize])) as f64).powi(2) }).sum::<f64>(); if e < best { (best, w) = (e, x) } }
        if kind == "base" { w.fill(0.0) } let t1 = t0.elapsed().as_secs(); let pst = (kind == "pst").then(|| Pst::train(&fitset, &w, seed as usize, 1)); let mut net = Net::train(&fitset, &cs, broken, &w, seed); if kind == "base" { net.o.fill(0.0) }
        let out = |f: &str, it: &mut dyn Iterator<Item = (Pos, f32)>| { let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{d}/{pre}{arm}.{f}")).unwrap()); let (mut b, mut x, mut h) = (vec![], vec![0f32; net.n], [0f32; HID]); let (mut pf, mut pa) = ([vec![], vec![]], vec![0f32; 2 * seed.min(1024) as usize]); for (p, v) in it { let e = net.input(&p, v, &cs, broken, &w, &mut b, &mut x); let m = pst.as_ref().map_or_else(|| net.forward(&x, &mut h), |t| t.forward(&p, &mut pf, &mut pa)); let e = e + off(&p, v); writeln!(f, "{:.2} {:.2}", e, e + m).unwrap() } };
        for (j, n) in judged.iter().zip(["J", "N"]) { out(n, &mut j.1.iter().copied().zip(j.2.iter().copied())) }
        out("T", &mut held.iter().map(|&i| (rows[i].p, v[i])));
        println!("{arm}: {} combinations, {t1} + {} s", cs.len(), t0.elapsed().as_secs() - t1); let _ = std::io::stdout().flush();
    }
}
