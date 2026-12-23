//! `headfit`: how much would another rule for choosing the output head be
//! worth? The feature transformer of a trained pairwise net stays frozen;
//! for every routing rule ("arm") the heads (linear output, W1, W2, W3) are
//! refitted on training data and scored on held-out sets. All arms see the
//! same batches and share the frozen features, and all start from one shared
//! head, so an arm differs from the piece-count control only in its rule.
//!
//! An arm is `name=spec`. `spec`: `count8` (the shipped rule), `one`,
//! `rand:K` (a hash of the position: same capacity, no information) or a
//! list of nested splits `key:K,key:K...`, each splitting its parent group
//! into K equal shares by the key's quantiles (`key!:K` = by value,
//! `min(key, K-1)`). Keys are listed in `Mat::key`. Quantiles come from
//! training positions, never from a loss.

use crate::{decode, load_net, read_recs, sigmoid, wdl_skip_prob, KingLayout, Rec, Rng, Shape, CLIP, H1, H2, PW_W1Q};
use std::path::PathBuf;

const QF: f32 = 1.0 / 127.001953125; // 1 / PW_QX

/// Material of a position: counts by side (0 = side to move) and kind (p n b r q).
#[derive(Clone, Copy, Default, Debug)]
pub struct Mat {
    pub n: [[u8; 5]; 2],
    pub hash: u64,
}

impl Mat {
    pub fn of(r: &Rec) -> Mat {
        let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
        let mut m = Mat::default();
        for i in 0..occ.count_ones() as usize {
            let nib = r[8 + i / 2] >> (4 * (i & 1)) & 15;
            if nib & 7 < 5 {
                m.n[((nib >> 3) ^ (r[27] & 1)) as usize & 1][(nib & 7) as usize] += 1;
            }
        }
        let mut h = Rng::new(occ ^ u64::from_le_bytes(r[8..16].try_into().unwrap()).rotate_left(17));
        m.hash = h.next_u64();
        m
    }
    fn npm(&self, s: usize) -> i32 {
        let n = &self.n[s];
        3 * (n[1] + n[2]) as i32 + 5 * n[3] as i32 + 9 * n[4] as i32
    }
    pub fn count(&self) -> i32 {
        2 + self.n.iter().flatten().map(|&x| x as i32).sum::<i32>()
    }
    fn key(&self, k: &str) -> i32 {
        let t = |i: usize| (self.n[0][i] + self.n[1][i]) as i32;
        match k {
            "count" => self.count(),
            "npm" => self.npm(0) + self.npm(1),
            "npmown" => self.npm(0),
            "npmopp" => self.npm(1),
            "pawns" => t(0),
            "minors" => t(1) + t(2),
            "rooks" => t(3),
            "queens" => t(4),
            "anyq" => (t(4) > 0) as i32,
            "imb" => (self.npm(0) != self.npm(1)) as i32,
            "diff" => self.npm(0) + self.n[0][0] as i32 - self.npm(1) - self.n[1][0] as i32,
            // The pair of per-side bands, order ignored, thin pairs merged: 8 groups.
            "bands" => {
                let (a, b) = (crate::side_band(self.npm(0) as usize), crate::side_band(self.npm(1) as usize));
                match (a.min(b), a.max(b)) {
                    (0, 0) => 0,
                    (0, 1) => 1,
                    (1, 1) => 2,
                    (0, _) | (1, 3) => 3,
                    (1, _) => 4,
                    (2, 2) => 5,
                    (2, _) => 6,
                    _ => 7,
                }
            }
            _ => panic!("unknown key {k}"),
        }
    }
}

pub(crate) enum Route {
    One,
    Count8,
    Rand(usize),
    Tree(Vec<(String, bool, usize)>, Vec<Vec<Vec<i32>>>),
}

impl Route {
    pub fn parse(spec: &str, mats: &[Mat]) -> (Route, usize) {
        match spec {
            "one" => return (Route::One, 1),
            "count8" => return (Route::Count8, 8),
            _ => {}
        }
        if let Some(k) = spec.strip_prefix("rand:") {
            let k = k.parse().unwrap();
            return (Route::Rand(k), k);
        }
        let splits: Vec<(String, bool, usize)> = spec
            .split(',')
            .map(|s| {
                let (k, n) = s.split_once(':').unwrap();
                (k.trim_end_matches('!').to_string(), k.ends_with('!'), n.parse().unwrap())
            })
            .collect();
        // edges[level][group] = the K-1 lower edges of the group's children.
        let mut edges = Vec::new();
        let mut grp = vec![0usize; mats.len()];
        let mut groups = 1;
        for (key, by_value, k) in &splits {
            let mut vals = vec![Vec::new(); groups];
            for (m, &g) in mats.iter().zip(&grp) {
                vals[g].push(m.key(key));
            }
            let lv: Vec<Vec<i32>> = vals
                .iter_mut()
                .map(|v| {
                    if *by_value {
                        return (1..*k as i32).collect();
                    }
                    v.sort_unstable();
                    // Edge nearest the quantile: the value there or the next one up.
                    (1..*k)
                        .map(|i| {
                            if v.is_empty() {
                                return 0;
                            }
                            let q = v.len() * i / k;
                            let x = v[q.min(v.len() - 1)];
                            let lo = v.partition_point(|&y| y < x);
                            let hi = v.partition_point(|&y| y <= x);
                            if q - lo <= hi - q { x } else { x + 1 }
                        })
                        .collect()
                })
                .collect();
            for (m, g) in mats.iter().zip(grp.iter_mut()) {
                *g = *g * k + child(&lv[*g], m.key(key));
            }
            edges.push(lv);
            groups *= k;
        }
        (Route::Tree(splits, edges), groups)
    }
    #[inline]
    pub fn head(&self, m: &Mat) -> usize {
        match self {
            Route::One => 0,
            Route::Count8 => crate::out_bucket(m.count() as usize, 8),
            Route::Rand(k) => (m.hash % *k as u64) as usize,
            Route::Tree(s, e) => {
                let mut g = 0;
                for ((key, _, k), lv) in s.iter().zip(e) {
                    g = g * k + child(&lv[g], m.key(key));
                }
                g
            }
        }
    }
}

fn child(edges: &[i32], x: i32) -> usize {
    edges.iter().filter(|&&e| x >= e).count()
}

/// Per head, flat: W1 transposed [H][H1], b1, W2 [H2][H1], b2, W3, b3, linear out [2H], bias.
#[derive(Clone, Copy)]
pub(crate) struct Off {
    pub h: usize,
    b1: usize,
    w2: usize,
    b2: usize,
    w3: usize,
    b3: usize,
    pub ow: usize,
    pub ob: usize,
    pub len: usize,
}

impl Off {
    pub fn new(h: usize) -> Off {
        let b1 = h * H1;
        let w2 = b1 + H1;
        let b2 = w2 + H2 * H1;
        let w3 = b2 + H2;
        let b3 = w3 + H2;
        let ow = b3 + 1;
        let ob = ow + 2 * h;
        Off { h, b1, w2, b2, w3, b3, ow, ob, len: ob + 1 }
    }
    /// Head `b` of a pairwise net.
    pub fn import(&self, p: &[f32], sh: Shape, b: usize) -> Vec<f32> {
        let [w1, b1, ..] = crate::head_offs(sh, b);
        let mut v = vec![0.0; self.len];
        for k in 0..H1 {
            for i in 0..self.h {
                v[i * H1 + k] = p[w1 + k * self.h + i];
            }
        }
        v[self.b1..self.ow].copy_from_slice(&p[b1..b1 + self.ow - self.b1]);
        v[self.ow..self.ob].copy_from_slice(&p[sh.out_w() + b * 2 * self.h..sh.out_w() + (b + 1) * 2 * self.h]);
        v[self.ob] = p[sh.out_b() + b];
        v
    }
}

/// Frozen features of a position: SCReLU of both accumulators, and the
/// nonzero pairwise inputs.
pub(crate) struct Feat {
    pub sq: Vec<f32>,
    pub idx: Vec<u16>,
    pub val: Vec<f32>,
}

struct Ft {
    w: Vec<i16>,
    b: Vec<i16>,
    acc: Vec<i16>,
    h: usize,
    kl: KingLayout,
}

impl Ft {
    fn new(p: &[f32], sh: Shape, kl: &KingLayout) -> Ft {
        let q = |x: &f32| (x * 255.0).round() as i16;
        Ft {
            w: p[..sh.ft_b()].iter().map(q).collect(),
            b: p[sh.ft_b()..sh.out_w()].iter().map(q).collect(),
            acc: vec![0; sh.h],
            h: sh.h,
            kl: *kl,
        }
    }
    /// Fills `f`; returns the training target.
    fn features(&mut self, r: &Rec, lambda: f32, f: &mut Feat) -> f32 {
        let s = decode(r, lambda, 8, false, &self.kl);
        let h = self.h;
        f.idx.clear();
        f.val.clear();
        for side in 0..2 {
            self.acc.copy_from_slice(&self.b);
            for &x in &s.f[side][..s.n] {
                let row = &self.w[x as usize * h..(x as usize + 1) * h];
                for (a, w) in self.acc.iter_mut().zip(row) {
                    *a = a.wrapping_add(*w);
                }
            }
            for (o, a) in f.sq[side * h..(side + 1) * h].iter_mut().zip(self.acc.iter_mut()) {
                *a = (*a).clamp(0, 255);
                let c = *a as i32;
                *o = (c * c) as f32 * (1.0 / 65025.0);
            }
            let (lo, hi) = self.acc.split_at(h / 2);
            for (i, (a, b)) in lo.iter().zip(hi).enumerate() {
                let x = (*a as i32 * *b as i32 + 256) >> 9;
                if x != 0 {
                    f.idx.push((side * h / 2 + i) as u16);
                    f.val.push(x as f32 * QF);
                }
            }
        }
        s.target
    }
}

struct Arm {
    name: String,
    route: Route,
    k: usize,
    p: Vec<f32>,
    /// `p` with W1 as the engine uses it (rounded to 1/64).
    q: Vec<f32>,
    g: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    loss: f64,
}

#[inline(always)]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut l = [0.0f32; 16];
    for (x, y) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for j in 0..16 {
            l[j] += x[j] * y[j];
        }
    }
    l.iter().sum()
}

/// Output of the head `w`; z1, z2 left in `z`.
#[inline]
pub(crate) fn head_fwd(o: &Off, w: &[f32], f: &Feat, z: &mut [f32; H1 + H2]) -> f32 {
    let mut z1: [f32; H1] = w[o.b1..o.b1 + H1].try_into().unwrap();
    for (&i, &x) in f.idx.iter().zip(&f.val) {
        let row: &[f32; H1] = w[i as usize * H1..(i as usize + 1) * H1].try_into().unwrap();
        for k in 0..H1 {
            z1[k] += x * row[k];
        }
    }
    let a1 = z1.map(crate::sq01);
    z[..H1].copy_from_slice(&z1);
    let mut out = w[o.b3] + w[o.ob] + dot(&f.sq, &w[o.ow..o.ob]);
    for m in 0..H2 {
        let zz = w[o.b2 + m] + dot(&a1, &w[o.w2 + m * H1..o.w2 + (m + 1) * H1]);
        z[H1 + m] = zz;
        out += crate::sq01(zz) * w[o.w3 + m];
    }
    out
}

/// Adds the head's gradients to `gr`; returns dLoss/dz1.
#[inline]
pub(crate) fn head_bwd(o: &Off, w: &[f32], f: &Feat, z: &[f32; H1 + H2], g: f32, gr: &mut [f32]) -> [f32; H1] {
    let mut d1 = [0.0f32; H1];
    let mut a1 = [0.0f32; H1];
    for k in 0..H1 {
        a1[k] = crate::sq01(z[k]);
    }
    for m in 0..H2 {
        let zz = z[H1 + m];
        let d = g * w[o.w3 + m] * crate::dsq01(zz);
        gr[o.w3 + m] += g * crate::sq01(zz);
        if d != 0.0 {
            gr[o.b2 + m] += d;
            for k in 0..H1 {
                d1[k] += d * w[o.w2 + m * H1 + k];
                gr[o.w2 + m * H1 + k] += d * a1[k];
            }
        }
    }
    for k in 0..H1 {
        d1[k] *= crate::dsq01(z[k]);
        gr[o.b1 + k] += d1[k];
    }
    gr[o.b3] += g;
    gr[o.ob] += g;
    for (&i, &x) in f.idx.iter().zip(&f.val) {
        let row: &mut [f32; H1] = (&mut gr[i as usize * H1..(i as usize + 1) * H1]).try_into().unwrap();
        for k in 0..H1 {
            row[k] += x * d1[k];
        }
    }
    for (a, b) in gr[o.ow..o.ob].iter_mut().zip(&f.sq) {
        *a += g * b;
    }
    d1
}

impl Arm {
    fn new(name: &str, route: Route, k: usize, start: &[f32], o: &Off) -> Arm {
        let p: Vec<f32> = (0..k).flat_map(|_| start.iter().copied()).collect();
        let n = p.len();
        let mut a = Arm { name: name.into(), route, k, q: p.clone(), p, g: vec![0.0; n], m: vec![0.0; n], v: vec![0.0; n], loss: 0.0 };
        a.requant(o);
        a
    }
    fn requant(&mut self, o: &Off) {
        for (q, p) in self.q.chunks_mut(o.len).zip(self.p.chunks(o.len)) {
            for (x, y) in q[..o.b1].iter_mut().zip(p) {
                *x = (y * PW_W1Q).round().clamp(-127.0, 127.0) * (1.0 / PW_W1Q);
            }
            q[o.b1..].copy_from_slice(&p[o.b1..]);
        }
    }
    fn sample(&mut self, o: &Off, m: &Mat, f: &Feat, target: f32) {
        let b = self.route.head(m) * o.len;
        let w = &self.q[b..b + o.len];
        let mut z = [0.0; H1 + H2];
        let pred = sigmoid(head_fwd(o, w, f, &mut z));
        let e = pred - target;
        self.loss += (e * e) as f64;
        head_bwd(o, w, f, &z, 2.0 * e * pred * (1.0 - pred), &mut self.g[b..b + o.len]);
    }
    fn adam(&mut self, step: i32, lr: f32, inv: f32, o: &Off) {
        let (c1, c2) = (1.0 - 0.9f32.powi(step), 1.0 - 0.999f32.powi(step));
        for (((p, g), m), v) in self.p.iter_mut().zip(&mut self.g).zip(&mut self.m).zip(&mut self.v) {
            let x = *g * inv;
            *g = 0.0;
            *m = 0.9 * *m + 0.1 * x;
            *v = 0.999 * *v + 0.001 * x * x;
            *p = (*p - lr * (*m / c1) / ((*v / c2).sqrt() + 1e-8)).clamp(-CLIP, CLIP);
        }
        self.requant(o);
    }
}

/// Mean and standard error of block means (blocks of `B` neighbouring
/// positions: a set stored game by game keeps games together).
pub(crate) fn block_stats(d: &[f32]) -> (f64, f64) {
    const B: usize = 1000;
    let ms: Vec<f64> = d.chunks_exact(B).map(|c| c.iter().map(|&x| x as f64).sum::<f64>() / B as f64).collect();
    let n = ms.len() as f64;
    let mean = ms.iter().sum::<f64>() / n;
    let var = ms.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, (var / n).sqrt())
}

pub fn cmd_headfit(args: &[String]) {
    let (mut net, mut data, mut vals, mut arms) = (None, Vec::new(), Vec::new(), Vec::new());
    let mut kl = &crate::LAYOUTS[0];
    let (mut warm, mut samples, mut lr, mut seed, mut batch, mut stride) = (4_000_000u64, 40_000_000u64, 5e-4f32, 1u64, 16384usize, 4u64);
    let (mut lr_end, mut val_n, mut buffer) = (1e-6f32, usize::MAX, 1usize << 22);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = it.next().unwrap_or_else(|| panic!("missing value for {a}")).clone();
        match a.as_str() {
            "--net" => net = Some(PathBuf::from(v)),
            "--data" => data.push(PathBuf::from(v)),
            "--val" => vals.push(PathBuf::from(v)),
            "--arm" => arms.push(v),
            "--king-buckets" => kl = KingLayout::by_name(&v),
            "--warm" => warm = v.parse().unwrap(),
            "--samples" => samples = v.parse().unwrap(),
            "--lr" => lr = v.parse().unwrap(),
            "--lr-end" => lr_end = v.parse().unwrap(),
            "--seed" => seed = v.parse().unwrap(),
            "--batch" => batch = v.parse().unwrap(),
            "--stride" => stride = v.parse().unwrap(),
            "--buffer" => buffer = v.parse().unwrap(),
            "--val-n" => val_n = v.parse().unwrap(),
            _ => panic!("unknown option {a}"),
        }
    }
    let (p, sh) = load_net(&net.expect("--net"), 8, kl.kb());
    assert!(sh.hd == 2, "headfit needs a pairwise net");
    let o = Off::new(sh.h);
    let mut ft = Ft::new(&p, sh, kl);
    let mut feat = Feat { sq: vec![0.0; 2 * sh.h], idx: Vec::with_capacity(sh.h), val: Vec::with_capacity(sh.h) };
    let shipped: Vec<f32> = (0..8).flat_map(|b| o.import(&p, sh, b)).collect();
    drop(p);
    let mut stream = crate::stream::Stream::with_stride(crate::stream::open_sources(&data), buffer, 0, seed, stride);
    let mut skip = Rng::new(seed ^ 0x5EED);
    let mut tmp = Vec::new();
    let mut next = |out: &mut Vec<Rec>| {
        out.clear();
        while out.len() < batch {
            stream.batch(&mut tmp, batch - out.len());
            out.extend(tmp.iter().filter(|r| (skip.next_u64() >> 40) as f32 / (1u64 << 24) as f32 >= wdl_skip_prob(r, 4.0)));
        }
    };
    let mut recs = Vec::new();
    // Quantiles from the first 0.5M training positions.
    let mut mats = Vec::new();
    while mats.len() < 500_000 {
        next(&mut recs);
        mats.extend(recs.iter().map(Mat::of));
    }
    // One shared head first, from the shipped head of 14-17 pieces.
    let mut shared = Arm::new("shared", Route::One, 1, &shipped[3 * o.len..4 * o.len], &o);
    let t0 = std::time::Instant::now();
    let run = |arms: &mut Vec<Arm>, total: u64, lr0: f32, next: &mut dyn FnMut(&mut Vec<Rec>), ft: &mut Ft, feat: &mut Feat, recs: &mut Vec<Rec>| {
        let steps = total.div_ceil(batch as u64);
        for s in 0..steps {
            next(recs);
            for r in recs.iter() {
                let t = ft.features(r, 0.5, feat);
                let m = Mat::of(r);
                for a in arms.iter_mut() {
                    a.sample(&o, &m, feat, t);
                }
            }
            let lr = lr_end + 0.5 * (lr0 - lr_end) * (1.0 + (std::f64::consts::PI * s as f64 / steps as f64).cos() as f32);
            for a in arms.iter_mut() {
                a.adam(s as i32 + 1, lr, 1.0 / batch as f32, &o);
            }
            if (s + 1) % (steps / 10).max(1) == 0 {
                let n = ((steps / 10).max(1) * batch as u64) as f64;
                let l: Vec<String> = arms.iter_mut().map(|a| format!("{} {:.6}", a.name, std::mem::take(&mut a.loss) / n)).collect();
                println!("{:.0}s {}/{steps} lr {lr:.1e} train: {}", t0.elapsed().as_secs_f64(), s + 1, l.join(", "));
            }
        }
    };
    let mut v = vec![shared];
    run(&mut v, warm, lr, &mut next, &mut ft, &mut feat, &mut recs);
    shared = v.pop().unwrap();
    let mut v: Vec<Arm> = arms
        .iter()
        .map(|a| {
            let (name, spec) = a.split_once('=').unwrap();
            let (route, k) = Route::parse(spec, &mats);
            let mut share = vec![0usize; k];
            for m in &mats {
                share[route.head(m)] += 1;
            }
            let sh: Vec<String> = share.iter().map(|s| format!("{:.1}", 100.0 * *s as f64 / mats.len() as f64)).collect();
            println!("arm {name} = {spec}: {k} heads, shares % {}", sh.join(" "));
            if let Route::Tree(_, e) = &route {
                println!("  edges {e:?}");
            }
            let mut a = Arm::new(name, route, k, &shared.p, &o);
            if name.ends_with("-jit") {
                // The noise floor: the same rule from a slightly different start.
                let mut r = Rng::new(seed ^ 0x717);
                a.p.iter_mut().for_each(|x| *x += r.uniform(2e-3));
                a.requant(&o);
            }
            a
        })
        .collect();
    run(&mut v, samples, lr, &mut next, &mut ft, &mut feat, &mut recs);
    // The untouched shipped heads, as a check of this forward pass.
    v.push(Arm::new("shipped", Route::Count8, 8, &shared.p, &o));
    let last = v.last_mut().unwrap();
    last.p.copy_from_slice(&shipped);
    last.requant(&o);
    v.push(shared);
    let ctl = v.iter().position(|a| a.name == "count8").expect("an arm named count8 is the control");
    for path in &vals {
        let mut rs = read_recs(path);
        rs.truncate(val_n);
        let mut err = vec![vec![0.0f32; rs.len()]; v.len()];
        let mut z = [0.0; H1 + H2];
        for (i, r) in rs.iter().enumerate() {
            let t = ft.features(r, 0.5, &mut feat);
            let m = Mat::of(r);
            for (a, e) in v.iter().zip(&mut err) {
                let b = a.route.head(&m) * o.len;
                e[i] = (sigmoid(head_fwd(&o, &a.q[b..b + o.len], &feat, &mut z)) - t).powi(2);
            }
        }
        println!("val {} ({} positions); gain over count8 x1e-6, +- one standard error (blocks of 1000)", path.display(), rs.len());
        for (a, e) in v.iter().zip(&err) {
            let (l, _) = block_stats(e);
            let d: Vec<f32> = err[ctl].iter().zip(e).map(|(c, x)| c - x).collect();
            let (g, se) = block_stats(&d);
            println!("  {:<16} {:>2} heads loss {l:.6} gain {:+7.1} +- {:.1}", a.name, a.k, g * 1e6, se * 1e6);
        }
    }
    println!("done in {:.0}s", t0.elapsed().as_secs_f64());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_matches_the_trainer_forward_and_finite_differences() {
        let sh = Shape { h: 32, buckets: 8, kb: 1, hd: 2 };
        let p = crate::init_params(sh, &mut Rng::new(3));
        let p = crate::dequantize(&crate::quantize(&p, sh), sh);
        let o = Off::new(32);
        let r = crate::encode("r1bqk2r/pp3ppp/2n1pn2/3p4/1b1P4/2NB1N2/PP3PPP/R1BQK2R b KQkq - 0 1 | 30 | 0.5").unwrap();
        let mut ft = Ft::new(&p, sh, crate::NO_BUCKETS);
        let mut f = Feat { sq: vec![0.0; 64], idx: vec![], val: vec![] };
        ft.features(&r, 0.5, &mut f);
        let s = decode(&r, 0.5, 8, false, crate::NO_BUCKETS);
        let mut acc = vec![0.0; 64];
        let want = crate::forward(&p, sh, &s, &mut acc);
        let w = o.import(&p, sh, s.bucket);
        let mut z = [0.0; H1 + H2];
        let got = head_fwd(&o, &w, &f, &mut z);
        assert!((want - got).abs() < 1e-4, "{want} vs {got}");
        assert!(!f.idx.is_empty());
        let mut g = vec![0.0; o.len];
        head_bwd(&o, &w, &f, &z, 1.0, &mut g);
        for i in [f.idx[0] as usize * H1 + 2, o.b1 + 1, o.w2 + 5, o.b2 + 3, o.w3 + 4, o.b3, o.ow + 7, o.ob] {
            let mut zz = z;
            let mut e = |d: f32| {
                let mut x = w.clone();
                x[i] += d;
                head_fwd(&o, &x, &f, &mut zz)
            };
            let num = (e(1e-2) - e(-1e-2)) / 2e-2;
            assert!((num - g[i]).abs() < 2e-2 * (1.0 + num.abs()), "param {i}: {num} vs {}", g[i]);
        }
    }

    #[test]
    fn material_is_seen_from_the_side_to_move() {
        let m = |s: &str| Mat::of(&crate::encode(&format!("{s} | 0 | 0.5")).unwrap());
        let (w, b) = (m("4k3/8/8/8/8/8/PP6/Q3K3 w - - 0 1"), m("4k3/8/8/8/8/8/PP6/Q3K3 b - - 0 1"));
        assert_eq!(w.n, [[2, 0, 0, 0, 1], [0; 5]]);
        assert_eq!(b.n, [[0; 5], [2, 0, 0, 0, 1]]);
        assert_eq!((w.count(), w.key("npmown"), b.key("npmown"), b.key("npmopp")), (5, 9, 0, 9));
    }
}
