//! Diagnostic: a direct refit of the last layers of a finished net.
//!
//! Everything up to the first head layer is frozen. Per output bucket the
//! prediction's derivatives by the linear output, its bias and the two small
//! head layers give one Gauss-Newton least-squares problem (squared error in
//! win probability, the trainer's loss), solved by conjugate gradients with a
//! penalty that pulls towards the shipped weights.
//!
//! - `refit gram`: Gram matrices and right-hand sides of long games and of
//!   ordinary training positions;
//! - `refit solve`: corrections for a grid of settings;
//! - `refit score`: their losses on a held-out set, against the shipped net;
//! - `refit export`: one correction rounded to the net file;
//! - `refit cmp`: net files against the first one, on any set.
use super::*;
use crate::outfit::{all_w1t, dequantize_scaled, pack, unpack};
use std::io::{Read as _, Write as _};

const B: usize = 1024;

/// Per-bucket parameters: linear output, bias, W3, b2, W2, b1.
struct Lay {
    h2: usize,
    w3: usize,
    b2: usize,
    w2: usize,
    b1: usize,
    m: usize,
}

fn lay(sh: Shape) -> Lay {
    let h2 = 2 * sh.h;
    let w3 = h2 + 1;
    let b2 = w3 + H2;
    let w2 = b2 + H2;
    let b1 = w2 + H1 * H2;
    Lay { h2, w3, b2, w2, b1, m: b1 + H1 }
}

/// Where parameter `i` of bucket `b` sits in the net.
fn at(sh: Shape, b: usize, i: usize) -> usize {
    let l = lay(sh);
    let [_, b1, w2, b2, w3, _] = head_offs(sh, b);
    if i < l.h2 {
        sh.out_w() + b * l.h2 + i
    } else if i == l.h2 {
        sh.out_b() + b
    } else if i < l.b2 {
        w3 + i - l.w3
    } else if i < l.w2 {
        b2 + i - l.b2
    } else if i < l.b1 {
        w2 + i - l.w2
    } else {
        b1 + i - l.b1
    }
}

struct Args(Vec<(String, String)>);
impl Args {
    fn new(a: &[String]) -> Self {
        assert!(a.len() % 2 == 0, "options take one value each");
        Self(a.chunks_exact(2).map(|c| (c[0].trim_start_matches("--").to_string(), c[1].clone())).collect())
    }
    fn all(&self, k: &str) -> Vec<&str> {
        self.0.iter().filter(|x| x.0 == k).map(|x| x.1.as_str()).collect()
    }
    fn get(&self, k: &str) -> &str {
        self.all(k).pop().unwrap_or_else(|| panic!("--{k} is missing"))
    }
}

fn opening(r: &Rec) -> u32 {
    u32::from_le_bytes(r[28..32].try_into().unwrap())
}

/// 0-6 fit, 7 choose, 8-9 test: by opening, so both games of a pair and any
/// repeat of the opening in another match fall in one set.
fn part(r: &Rec) -> &'static str {
    match (opening(r) ^ opening(r) >> 15).wrapping_mul(0x9E37_79B1) >> 8 {
        x if x % 10 < 7 => "fit",
        x if x % 10 == 7 => "choose",
        _ => "test",
    }
}

/// `x.txt[:part]` (engine `extractlong`), or `x.bin[:a-b]` records a..b.
fn load(spec: &str) -> Vec<Rec> {
    let (path, sel) = spec.split_once(':').unwrap_or((spec, ""));
    if path.ends_with(".txt") {
        let f = BufReader::new(File::open(path).unwrap());
        let mut v = Vec::new();
        for l in f.lines() {
            let l = l.unwrap();
            let (id, rest) = l.split_once(" | ").unwrap();
            let mut r = encode(rest).unwrap();
            // The engine prints half net units (src/eval.rs, NNUE_EVAL_DIV);
            // training scores are in net units.
            let net = 2 * i16::from_le_bytes([r[24], r[25]]);
            r[24..26].copy_from_slice(&net.to_le_bytes());
            r[28..32].copy_from_slice(&id.parse::<u32>().unwrap().to_le_bytes());
            if sel.is_empty() || part(&r) == sel {
                v.push(r);
            }
        }
        v
    } else {
        let mut v = read_recs(Path::new(path));
        if let Some((a, b)) = sel.split_once('-') {
            let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse().unwrap());
            v = v[a.min(v.len())..b.min(v.len())].to_vec();
        }
        v
    }
}

struct Eval<'a> {
    p: &'a [f32],
    sh: Shape,
    w1t: Vec<Vec<f32>>,
    acc: Vec<f32>,
    scr: [f32; HS],
}

impl<'a> Eval<'a> {
    fn new(p: &'a [f32], sh: Shape) -> Self {
        Self { p, sh, w1t: all_w1t(p, sh), acc: vec![0.0; 2 * sh.h], scr: [0.0; HS] }
    }
    /// The output; leaves the squared clipped accumulator in `acc`, z in `scr`.
    fn run(&mut self, s: &Sample) -> f32 {
        let (p, sh, h) = (self.p, self.sh, self.sh.h);
        for side in 0..2 {
            let a = &mut self.acc[side * h..(side + 1) * h];
            a.copy_from_slice(&p[sh.ft_b()..sh.ft_b() + h]);
            for &f in &s.f[side][..s.n] {
                for (x, w) in a.iter_mut().zip(&p[f as usize * h..(f as usize + 1) * h]) {
                    *x += *w;
                }
            }
        }
        let head = head_fwd_acc(p, sh, s.bucket, &self.acc, Some(&self.w1t[s.bucket]), &mut self.scr);
        for x in &mut self.acc {
            let c = x.clamp(0.0, 1.0);
            *x = c * c;
        }
        p[sh.out_b() + s.bucket] + dot(&self.acc, &p[sh.out_w() + s.bucket * 2 * h..][..2 * h]) + head
    }
    /// d output / d parameters of the bucket.
    fn jac(&self, b: usize, x: &mut [f32]) {
        let l = lay(self.sh);
        let [_, _, w2, _, w3, _] = head_offs(self.sh, b);
        x[..l.h2].copy_from_slice(&self.acc);
        x[l.h2] = 1.0;
        x[l.b1..].fill(0.0);
        for m in 0..H2 {
            let z = self.scr[H1 + m];
            x[l.w3 + m] = sq01(z);
            let d = self.p[w3 + m] * dsq01(z);
            x[l.b2 + m] = d;
            for k in 0..H1 {
                x[l.w2 + m * H1 + k] = d * sq01(self.scr[k]);
                x[l.b1 + k] += d * self.p[w2 + m * H1 + k] * dsq01(self.scr[k]);
            }
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut l = [0.0f32; 32];
    let (ac, bc) = (a.chunks_exact(32), b.chunks_exact(32));
    let rest: f32 = ac.remainder().iter().zip(bc.remainder()).map(|(x, y)| x * y).sum();
    for (x, y) in ac.zip(bc) {
        for i in 0..32 {
            l[i] += x[i] * y[i];
        }
    }
    l.iter().sum::<f32>() + rest
}

/// (win probability of the score, result) from the side to move.
fn targets(r: &Rec) -> [f32; 2] {
    let s = i16::from_le_bytes([r[24], r[25]]) as f32;
    let (s, w) = if r[27] == 1 { (-s, 1.0 - r[26] as f32 / 2.0) } else { (s, r[26] as f32 / 2.0) };
    [sigmoid(s / SCALE), w]
}

/// `net.bin` or `net.bin+tail.f32`: the refitted parameters (linear output,
/// biases, small head layers) then come from the trainer's float weights
/// (a checkpoint's from the feature biases on).
fn load_shipped(path: &str) -> (Vec<u8>, [u8; 8], Vec<f32>, Shape, &'static KingLayout) {
    if let Some((net, tail)) = path.split_once('+') {
        let (plain, shifts, mut p, sh, kl) = load_shipped(net);
        let t: Vec<f32> = std::fs::read(tail).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(t.len(), sh.len() - sh.ft_b());
        for b in 0..8 {
            for i in (0..lay(sh).m).map(|i| at(sh, b, i)).chain([head_offs(sh, b)[5]]) {
                let d = (p[i] - t[i - sh.ft_b()]).abs();
                if d > 0.05 {
                    println!("parameter {i} (bucket {b}): shipped {} float {}", p[i], t[i - sh.ft_b()]);
                }
                p[i] = t[i - sh.ft_b()];
            }
        }
        return (plain, shifts, p, sh, kl);
    }
    let kl = KingLayout::by_name("kb16m-s4");
    let bytes = std::fs::read(path).unwrap();
    let (_, sh) = load_net(Path::new(path), 8, kl.kb());
    let (plain, shifts) = unpack(&bytes, sh).expect("a compact net");
    let p = dequantize_scaled(&plain, sh, &shifts);
    (plain, shifts, p, sh, kl)
}

const RHS: usize = 4; // score, result, residuals of another position, targets of another position

/// `--net N --data SPEC --out PREFIX [--cap positions per bucket] [--add 1]`
/// (`--add`: on top of the sums already in PREFIX).
fn gram(a: &Args) {
    let (_, _, p, sh, kl) = load_shipped(a.get("net"));
    let l = lay(sh);
    let m = l.m;
    let mut recs = load(a.get("data"));
    shuffle(&mut recs, &mut Rng::new(5));
    let cap: usize = a.all("cap").pop().map_or(usize::MAX, |c| c.parse().unwrap());
    let mut ev = Eval::new(&p, sh);
    // `--rhs-only 1`: the same positions with other targets; keeps the Gram matrix.
    let only = !a.all("rhs-only").is_empty();
    for b in a.all("buckets").pop().unwrap_or("0,1,2,3,4,5,6,7").split(',').map(|b| b.parse::<usize>().unwrap()) {
        let t0 = std::time::Instant::now();
        let mine: Vec<&Rec> = recs.iter().filter(|r| out_bucket(u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones() as usize, 8) == b).take(cap).collect();
        let mut g = vec![0.0f32; m * m];
        let mut rhs = vec![0.0f64; RHS * m];
        let mut x = vec![0.0f32; m * B];
        let mut j = vec![0.0f32; m];
        let mut before = [([0.0f32; 2], [0.0f32; 2]); B];
        let mut have = false;
        let mut n = 0usize;
        for blk in mine.chunks_exact(B) {
            let mut now = before;
            let mut res = [[0.0f32; B]; RHS];
            for (i, r) in blk.iter().enumerate() {
                let s = decode(r, 0.5, 8, false, kl);
                let pr = sigmoid(ev.run(&s));
                let w = pr * (1.0 - pr);
                ev.jac(b, &mut j);
                for (c, v) in j.iter().enumerate() {
                    x[c * B + i] = w * v;
                }
                let t = targets(r);
                now[i] = ([t[0] - pr, t[1] - pr], t);
                res[0][i] = t[0] - pr;
                res[1][i] = t[1] - pr;
                // Mean of score and result, taken from an unrelated position.
                res[2][i] = 0.5 * (before[i].0[0] + before[i].0[1]);
                res[3][i] = 0.5 * (before[i].1[0] + before[i].1[1]) - pr;
            }
            for c in 0..m {
                let xc = &x[c * B..(c + 1) * B];
                for (q, r) in res.iter().enumerate() {
                    if q < 2 || have {
                        rhs[q * m + c] += dot(xc, r) as f64;
                    }
                }
            }
            before = now;
            have = true;
            n += B;
            if !only {
                syrk(&x, m, &mut g);
            }
        }
        for i in 0..m {
            for k in 0..i {
                g[i * m + k] = g[k * m + i];
            }
        }
        let nf = n.max(1) as f32;
        g.iter_mut().for_each(|v| *v /= nf);
        rhs.iter_mut().for_each(|v| *v /= nf as f64);
        if only {
            let (n0, old) = floats(&format!("{}.{b}", a.get("out")));
            assert_eq!(n0, n as u64);
            g.copy_from_slice(&old[RHS * m..]);
        }
        if !a.all("add").is_empty() {
            let (n0, old) = floats(&format!("{}.{b}", a.get("out")));
            let f = n0 as f64 / (n0 as f64 + n as f64);
            rhs.iter_mut().zip(&old).for_each(|(v, o)| *v += f * (*o as f64 - *v));
            g.iter_mut().zip(&old[RHS * m..]).for_each(|(v, o)| *v += f as f32 * (*o - *v));
            n += n0 as usize;
        }
        let mut f = BufWriter::new(File::create(format!("{}.{b}", a.get("out"))).unwrap());
        f.write_all(&(n as u64).to_le_bytes()).unwrap();
        rhs.iter().for_each(|v| f.write_all(&(*v as f32).to_le_bytes()).unwrap());
        g.iter().for_each(|v| f.write_all(&v.to_le_bytes()).unwrap());
        println!("bucket {b}: {n} of {} positions, {:.0}s", mine.len(), t0.elapsed().as_secs_f64());
    }
}

/// g += x' x (upper triangle and a little below); x is column major, B rows.
fn syrk(x: &[f32], m: usize, g: &mut [f32]) {
    const T: usize = 16;
    let col = |i: usize| -> &[f32; B] { x[i * B..(i + 1) * B].try_into().unwrap() };
    let zero: Vec<bool> = (0..m).map(|i| col(i).iter().all(|&v| v == 0.0)).collect();
    for i0 in (0..m).step_by(T) {
        let i1 = (i0 + T).min(m);
        for j in i0..m {
            if zero[j] {
                continue;
            }
            let xj = col(j);
            let mut i = i0;
            while i + 4 <= i1 {
                let d = dot4([col(i), col(i + 1), col(i + 2), col(i + 3)], xj);
                for (q, d) in d.iter().enumerate() {
                    g[(i + q) * m + j] += d;
                }
                i += 4;
            }
            while i < i1 {
                g[i * m + j] += dot(col(i), xj);
                i += 1;
            }
        }
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2", target_feature = "fma"))]
fn dot4(a: [&[f32; B]; 4], b: &[f32; B]) -> [f32; 4] {
    use std::arch::x86_64::*;
    // SAFETY: the features are compiled in; every load is inside a B-element array.
    unsafe {
        let mut l = [[_mm256_setzero_ps(); 2]; 4];
        for r in (0..B).step_by(16) {
            let (y0, y1) = (_mm256_loadu_ps(b.as_ptr().add(r)), _mm256_loadu_ps(b.as_ptr().add(r + 8)));
            for q in 0..4 {
                l[q][0] = _mm256_fmadd_ps(_mm256_loadu_ps(a[q].as_ptr().add(r)), y0, l[q][0]);
                l[q][1] = _mm256_fmadd_ps(_mm256_loadu_ps(a[q].as_ptr().add(r + 8)), y1, l[q][1]);
            }
        }
        std::array::from_fn(|q| {
            let v: [f32; 8] = std::mem::transmute(_mm256_add_ps(l[q][0], l[q][1]));
            v.iter().sum()
        })
    }
}

#[cfg(not(all(target_arch = "x86_64", target_feature = "avx2", target_feature = "fma")))]
fn dot4(a: [&[f32; B]; 4], b: &[f32; B]) -> [f32; 4] {
    a.map(|a| dot(a, b))
}

fn floats(path: &str) -> (u64, Vec<f32>) {
    let mut b = Vec::new();
    File::open(path).unwrap_or_else(|e| panic!("{path}: {e}")).read_to_end(&mut b).unwrap();
    let n = u64::from_le_bytes(b[..8].try_into().unwrap());
    (n, b[8..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
}

#[derive(Clone)]
struct Cand {
    name: String,
    /// Correction per bucket.
    d: Vec<Vec<f32>>,
}

const FAMILIES: [&str; 3] = ["lin", "head", "all"];

/// Conjugate gradients, Jacobi preconditioned, on the parameters `on`:
/// (G + diag(pen)) d = r.
fn cg(g: &[f32], m: usize, pen: &[f32], r0: &[f32], on: std::ops::Range<usize>) -> (Vec<f32>, usize) {
    let mut d = vec![0.0f32; m];
    let mut r: Vec<f32> = (0..m).map(|i| if on.contains(&i) { r0[i] } else { 0.0 }).collect();
    let pre: Vec<f32> = (0..m).map(|i| 1.0 / (g[i * m + i] + pen[i]).max(1e-20)).collect();
    let mut z: Vec<f32> = r.iter().zip(&pre).map(|(a, b)| a * b).collect();
    let mut q = z.clone();
    let mut rz = dot(&r, &z) as f64;
    let stop = rz * 1e-6;
    let mut its = 0;
    while its < 300 && rz > stop && rz > 0.0 {
        let mut gq = vec![0.0f32; m];
        for i in on.clone() {
            gq[i] = dot(&g[i * m + on.start..i * m + on.end], &q[on.clone()]) + pen[i] * q[i];
        }
        let al = (rz / dot(&q, &gq) as f64) as f32;
        for i in on.clone() {
            d[i] += al * q[i];
            r[i] -= al * gq[i];
            z[i] = r[i] * pre[i];
        }
        let new = dot(&r, &z) as f64;
        let be = (new / rz) as f32;
        for i in on.clone() {
            q[i] = z[i] + be * q[i];
        }
        rz = new;
        its += 1;
    }
    (d, its)
}

/// `--net N --long PREFIX --ord PREFIX --out FILE --mu 0,0.3,1,inf --ridge 0.01,... --mix 0,0.5,1`
fn solve(a: &Args) {
    let (_, _, p, sh, _) = load_shipped(a.get("net"));
    let l = lay(sh);
    let m = l.m;
    let nums = |k: &str| -> Vec<f32> { a.get(k).split(',').map(|x| x.parse().unwrap()).collect() };
    let (mus, ridges, mixes) = (nums("mu"), nums("ridge"), nums("mix"));
    let fams: Vec<&str> = a.all("family").pop().map_or(FAMILIES.to_vec(), |f| f.split(',').collect());
    let mut cands: Vec<Cand> = Vec::new();
    for b in 0..8 {
        let t0 = std::time::Instant::now();
        let mut k = 0;
        let mut put = |name: String, d: Vec<f32>| {
            if b == 0 {
                cands.push(Cand { name: name.clone(), d: Vec::new() });
            }
            assert_eq!(cands[k].name, name);
            cands[k].d.push(d);
            k += 1;
        };
        let (nl, gl) = floats(&format!("{}.{b}", a.get("long")));
        let (no, go) = floats(&format!("{}.{b}", a.get("ord")));
        let split = |g: &[f32], q: usize| g[q * m..(q + 1) * m].to_vec();
        let mut its = 0;
        for &mu in &mus {
            // The data's weight in the mean problem: long 1, ordinary mu
            // ("inf": ordinary positions alone).
            let (cl, co) = if mu.is_infinite() { (0.0, 1.0) } else { (1.0, mu) };
            let g: Vec<f32> = gl[RHS * m..].iter().zip(&go[RHS * m..]).map(|(x, y)| cl * x + co * y).collect();
            // Sampling noise of the mean problem falls with the positions used.
            let neff = (cl + co).powi(2) / (cl * cl / nl as f32 + co * co / no as f32);
            let r = |q: usize| -> Vec<f32> { split(&gl, q).iter().zip(split(&go, q)).map(|(x, y)| cl * x + co * y).collect() };
            let rs = [r(0), r(1)];
            let mix = |f: &[Vec<f32>; 2], w: f32| -> Vec<f32> { f[0].iter().zip(&f[1]).map(|(x, y)| (1.0 - w) * x + w * y).collect() };
            // Offset alone, scale and offset.
            let mut u = vec![0.0f32; m];
            for i in (0..l.h2 + 1).chain(l.w3..l.b2) {
                u[i] = p[at(sh, b, i)];
            }
            u[l.h2] += p[head_offs(sh, b)[5]];
            let gu: Vec<f64> = (0..m).map(|i| dot(&g[i * m..(i + 1) * m], &u) as f64).collect();
            let uu: f64 = gu.iter().zip(&u).map(|(x, y)| x * *y as f64).sum();
            for &w in &mixes {
                let r = mix(&rs, w);
                let (g11, g12, g22) = (uu, gu[l.h2], g[l.h2 * m + l.h2] as f64);
                let (r1, r2) = (dot(&r, &u) as f64, r[l.h2] as f64);
                let mut d = vec![0.0; m];
                d[l.h2] = (r2 / g22) as f32;
                put(format!("offset mu{mu} mix{w}"), d);
                let det = g11 * g22 - g12 * g12;
                let (s, o) = ((r1 * g22 - r2 * g12) / det, (r2 * g11 - r1 * g12) / det);
                let mut d: Vec<f32> = u.iter().map(|x| x * s as f32).collect();
                d[l.h2] += o as f32;
                println!("bucket {b} mu{mu} mix{w}: scale {:.4} offset {:.2} cp", 1.0 + s, o * 400.0);
                put(format!("scale+offset mu{mu} mix{w}"), d);
            }
            for fam in &fams {
                let on = match *fam {
                    "lin" => 0..l.w3,
                    "head" => l.h2..m,
                    _ => 0..m,
                };
                for &lam in &ridges {
                    let pen: Vec<f32> = (0..m).map(|i| lam * 1e4 / neff * (g[i * m + i] + 1e-7)).collect();
                    let s: [Vec<f32>; 2] = std::array::from_fn(|q| {
                        let (d, i) = cg(&g, m, &pen, &rs[q], on.clone());
                        its += i;
                        d
                    });
                    for &w in &mixes {
                        put(format!("{fam} mu{mu} ridge{lam} mix{w}"), mix(&s, w));
                    }
                    if mu == 0.0 {
                        for (q, n) in [(2, "shuffled-residuals"), (3, "shuffled-targets")] {
                            put(format!("{n} {fam} ridge{lam}"), cg(&g, m, &pen, &split(&gl, q), on.clone()).0);
                        }
                    }
                }
            }
        }
        println!("bucket {b}: long {nl} ordinary {no}, {its} iterations, {:.0}s", t0.elapsed().as_secs_f64());
    }
    let mut f = BufWriter::new(File::create(a.get("out")).unwrap());
    for c in &cands {
        writeln!(f, "{}", c.name).unwrap();
        c.d.iter().flatten().for_each(|v| f.write_all(&v.to_le_bytes()).unwrap());
    }
}

fn read_cands(path: &str, m: usize) -> Vec<Cand> {
    let mut f = BufReader::new(File::open(path).unwrap());
    let mut v = Vec::new();
    loop {
        let mut name = String::new();
        if f.read_line(&mut name).unwrap() == 0 {
            return v;
        }
        let mut b = vec![0u8; 8 * m * 4];
        f.read_exact(&mut b).unwrap();
        let all: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        v.push(Cand { name: name.trim().to_string(), d: all.chunks(m).map(|c| c.to_vec()).collect() });
    }
}

/// Sums per opening of n, and per candidate of the change of the loss
/// against scores, results and their mean target.
struct Tally {
    by: std::collections::HashMap<u32, usize>,
    n: Vec<f64>,
    d: Vec<f64>, // opening x candidate x 3
    base: [f64; 3],
    k: usize,
}

impl Tally {
    fn new(k: usize) -> Self {
        Self { by: Default::default(), n: Vec::new(), d: Vec::new(), base: [0.0; 3], k }
    }
    fn add(&mut self, id: u32, r: &Rec, p0: f32, ps: &[f32]) {
        let next = self.n.len();
        let o = *self.by.entry(id).or_insert(next);
        if o == next {
            self.n.push(0.0);
            self.d.resize(self.d.len() + 3 * self.k, 0.0);
        }
        self.n[o] += 1.0;
        let t = targets(r);
        let t = [t[0], t[1], 0.5 * (t[0] + t[1])];
        for q in 0..3 {
            self.base[q] += ((p0 - t[q]) as f64).powi(2);
        }
        for (c, &p) in ps.iter().enumerate() {
            for q in 0..3 {
                self.d[(o * self.k + c) * 3 + q] += (p - p0) as f64 * (p + p0 - 2.0 * t[q]) as f64;
            }
        }
    }
    /// Change and standard error clustered by opening, in 1e-6.
    fn line(&self, c: usize) -> String {
        let n: f64 = self.n.iter().sum();
        let g = self.n.len() as f64;
        let mut s = String::new();
        for q in 0..3 {
            let at = |o: usize| self.d[(o * self.k + c) * 3 + q];
            let mean = (0..self.n.len()).map(at).sum::<f64>() / n;
            let var = (0..self.n.len()).map(|o| (at(o) - mean * self.n[o]).powi(2)).sum::<f64>() * g / (g - 1.0);
            s += &format!(" {:+8.1} +-{:<6.1}", mean * 1e6, var.sqrt() / n * 1e6);
        }
        s
    }
    fn head(&self) -> String {
        let n: f64 = self.n.iter().sum();
        format!("{n} positions, {} openings, base loss score {:.6} result {:.6} mean target {:.6}", self.n.len(), self.base[0] / n, self.base[1] / n, self.base[2] / n)
    }
}

/// `--net N --cands FILE --data SPEC...`
fn score(a: &Args) {
    let (_, _, p, sh, kl) = load_shipped(a.get("net"));
    let l = lay(sh);
    let c = read_cands(a.get("cands"), l.m);
    let k = c.len();
    // Row major candidates per bucket: linear part and bias apart from the head.
    for spec in a.all("data") {
        let recs = load(spec);
        let mut ev = Eval::new(&p, sh);
        let mut t = Tally::new(k);
        let mut tb: Vec<Tally> = (0..8).map(|_| Tally::new(k)).collect();
        let mut out = vec![0.0f32; k];
        for (i, r) in recs.iter().enumerate() {
            let s = decode(r, 0.5, 8, false, kl);
            let b = s.bucket;
            let o0 = ev.run(&s);
            let [_, b1, w2, b2, w3, _] = head_offs(sh, b);
            let head = |d: Option<&[f32]>| -> f32 {
                let v = |i: usize, j: usize| p[i] + d.map_or(0.0, |d| d[j]);
                let mut z = [0.0f32; H1];
                for (q, z) in z.iter_mut().enumerate() {
                    *z = sq01(ev.scr[q] + v(b1 + q, l.b1 + q) - p[b1 + q]);
                }
                (0..H2)
                    .map(|q| {
                        let mut y = p[b2 + q] + dot(&z, &p[w2 + q * H1..][..H1]);
                        if let Some(d) = d {
                            y += d[l.b2 + q] + dot(&z, &d[l.w2 + q * H1..][..H1]);
                        }
                        sq01(y) * v(w3 + q, l.w3 + q)
                    })
                    .sum()
            };
            let h0 = head(None);
            for (o, c) in out.iter_mut().zip(&c) {
                let d = &c.d[b];
                let still = d[l.w3..].iter().all(|&x| x == 0.0);
                *o = sigmoid(o0 + d[l.h2] + dot(&ev.acc, &d[..l.h2]) + if still { 0.0 } else { head(Some(d)) - h0 });
            }
            let id = if spec.contains(".txt") { opening(r) } else { (i / 64) as u32 };
            t.add(id, r, sigmoid(o0), &out);
            tb[b].add(id, r, sigmoid(o0), &out);
        }
        println!("== {spec}: {}\n{:<44} change x 1e-6 +- s.e.: scores, results, mean target", t.head(), "");
        for (i, c) in c.iter().enumerate() {
            println!("{:<44}{}", c.name, t.line(i));
            if a.all("by-bucket").iter().any(|x| **x == c.name) {
                (0..8).for_each(|b| println!("    bucket {b} n {:<32}{}", tb[b].n.iter().sum::<f64>(), tb[b].line(i)));
            }
        }
    }
}

/// `--net N --cands FILE --name CANDIDATE [--half x] --long PREFIX --ord PREFIX --mu M --kicks K --out net.bin`:
/// plain rounding goes to `<out>.plain`, integers fitted to the correction to `<out>`.
fn export(a: &Args) {
    let (plain0, shifts, p, sh, _) = load_shipped(a.get("net"));
    let l = lay(sh);
    let c = read_cands(a.get("cands"), l.m).into_iter().find(|c| c.name == a.get("name")).expect("no such candidate");
    let mu: f32 = a.get("mu").parse().unwrap();
    let mut files = [plain0.clone(), plain0];
    for b in 0..8 {
        let d = &c.d[b];
        let u = 1.0 / (64 << shifts[b]) as f64;
        let set = |f: &mut Vec<u8>, i: usize, v: f64| {
            let v = v.round();
            assert!(v.abs() < 32768.0);
            f[2 * i..2 * i + 2].copy_from_slice(&(v as i16).to_le_bytes());
        };
        for f in &mut files {
            for i in l.w3..l.m {
                let w = at(sh, b, i);
                set(f, w, (p[w] + d[i]) as f64 * HEAD_Q as f64);
            }
        }
        let w: Vec<f32> = (0..l.h2).map(|i| p[at(sh, b, i)] + d[i]).collect();
        let bias = (p[at(sh, b, l.h2)] + d[l.h2]) as f64;
        for (i, w) in w.iter().enumerate() {
            set(&mut files[1], at(sh, b, i), (*w as f64 / u).clamp(-127.0, 127.0));
        }
        set(&mut files[1], at(sh, b, l.h2), bias * (QA * QB) as f64);
        if d[..l.h2].iter().all(|&x| x == 0.0) {
            set(&mut files[0], at(sh, b, l.h2), bias * (QA * QB) as f64);
            continue;
        }
        let (_, gl) = floats(&format!("{}.{b}", a.get("long")));
        let (_, go) = floats(&format!("{}.{b}", a.get("ord")));
        let m = l.w3;
        let mut g = vec![0.0f64; m * m];
        for i in 0..m {
            for j in 0..m {
                let q = RHS * l.m + i * l.m + j;
                g[i * m + j] = (gl[q] + mu * go[q]) as f64;
            }
            g[i * m + i] += 1e-7;
        }
        drop((gl, go));
        let f = crate::outfit::fit_integers(&g, m, &w, u, a.get("kicks").parse().unwrap(), b as u64 + 1);
        for (i, k) in f.k.iter().enumerate() {
            set(&mut files[0], at(sh, b, i), *k as f64);
        }
        set(&mut files[0], at(sh, b, l.h2), (bias + f.bias) * (QA * QB) as f64);
        println!("bucket {b}: sq prediction error rounding {:.3e} -> descent {:.3e} -> kicks {:.3e}, largest change {:.4}", f.obj[0], f.obj[1], f.obj[2], d[..l.h2].iter().fold(0.0f32, |a, x| a.max(x.abs())));
    }
    for (f, x) in files.iter().zip(["", ".plain"]) {
        std::fs::write(format!("{}{x}", a.get("out")), pack(f, sh, &shifts)).unwrap();
    }
}

/// `--net BASE --with NET... --data SPEC...`: file against file.
fn cmp(a: &Args) {
    let (_, _, p, sh, kl) = load_shipped(a.get("net"));
    let names = a.all("with");
    let others: Vec<Vec<f32>> = names.iter().map(|n| load_shipped(n).2).collect();
    for spec in a.all("data") {
        let recs = load(spec);
        let mut ev = Eval::new(&p, sh);
        let mut es: Vec<Eval> = others.iter().map(|q| Eval::new(q, sh)).collect();
        let mut t = Tally::new(es.len());
        let mut tb: Vec<Tally> = (0..8).map(|_| Tally::new(es.len())).collect();
        let mut out = vec![0.0f32; es.len()];
        for (i, r) in recs.iter().enumerate() {
            let s = decode(r, 0.5, 8, false, kl);
            let p0 = sigmoid(ev.run(&s));
            out.iter_mut().zip(&mut es).for_each(|(o, e)| *o = sigmoid(e.run(&s)));
            let id = if spec.contains(".txt") { opening(r) } else { (i / 64) as u32 };
            t.add(id, r, p0, &out);
            tb[s.bucket].add(id, r, p0, &out);
        }
        println!("== {spec}: {}", t.head());
        for (i, n) in names.iter().enumerate() {
            println!("{n:<44}{}", t.line(i));
            (0..8).for_each(|b| println!("    bucket {b} n {:<32}{}", tb[b].n.iter().sum::<f64>(), tb[b].line(i)));
        }
    }
}

pub fn cmd(args: &[String]) {
    let (what, rest) = args.split_first().expect("refit gram|solve|score|export|cmp");
    let a = Args::new(rest);
    match what.as_str() {
        "gram" => gram(&a),
        "solve" => solve(&a),
        "score" => score(&a),
        "export" => export(&a),
        "cmp" => cmp(&a),
        _ => panic!("unknown step {what}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The derivatives are those of the net's output.
    #[test]
    fn jacobian_matches_finite_differences() {
        let sh = Shape { h: 32, buckets: 8, kb: KingLayout::by_name("kb16m-s4").kb(), hd: 2 };
        let mut rng = Rng::new(3);
        let mut p = init_params(sh, &mut rng);
        for x in &mut p[sh.ft_b()..sh.out_w()] {
            *x = 0.4;
        }
        let r = encode("r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 1 | 10 | 0.5").unwrap();
        let s = decode(&r, 0.5, 8, false, KingLayout::by_name("kb16m-s4"));
        let l = lay(sh);
        let mut x = vec![0.0; l.m];
        let base = {
            let mut e = Eval::new(&p, sh);
            let o = e.run(&s);
            e.jac(s.bucket, &mut x);
            o
        };
        assert!(x[l.b1..].iter().any(|v| *v != 0.0));
        for i in (0..64).chain(l.h2..l.m) {
            let w = at(sh, s.bucket, i);
            let old = p[w];
            let mut o = [0.0f32; 2];
            for (o, e) in o.iter_mut().zip([1e-2, -1e-2]) {
                p[w] = old + e;
                *o = Eval::new(&p, sh).run(&s);
            }
            p[w] = old;
            let fd = (o[0] - o[1]) / 2e-2;
            assert!((fd - x[i]).abs() < 2e-3 * (1.0 + x[i].abs()), "{i}: {fd} {} at {base}", x[i]);
        }
    }

    #[test]
    fn syrk_and_cg() {
        let m = 37;
        let mut rng = Rng::new(1);
        let x: Vec<f32> = (0..m * B).map(|_| rng.below(1000) as f32 / 1000.0 - 0.4).collect();
        let mut g = vec![0.0; m * m];
        syrk(&x, m, &mut g);
        for i in 0..m {
            for j in 0..i {
                g[i * m + j] = g[j * m + i];
            }
        }
        let e: f32 = (0..B).map(|r| x[3 * B + r] * x[30 * B + r]).sum();
        assert!((g[3 * m + 30] - e).abs() < 1e-3 && (g[30 * m + 3] - e).abs() < 1e-3);
        let r: Vec<f32> = (0..m).map(|i| i as f32 - 9.0).collect();
        let (d, _) = cg(&g, m, &vec![0.5; m], &r, 0..m);
        for i in 0..m {
            let y = dot(&g[i * m..(i + 1) * m], &d) + 0.5 * d[i];
            assert!((y - r[i]).abs() < 0.05, "{i}: {y} {}", r[i]);
        }
    }
}
