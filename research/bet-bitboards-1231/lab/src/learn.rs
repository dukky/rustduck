//! Trees, three-input gates and the numbers, for logistic, softmax-in-a-group and squared loss.
#[derive(Clone, Copy, PartialEq)]
pub enum Loss { Logit, Soft, Sq }
pub fn mix(mut z: u64) -> u64 { z = z.wrapping_add(0x9E37_79B9_7F4A_7C15); z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB); z ^ z >> 31 }
pub struct Rng(pub u64);
impl Rng { pub fn n(&mut self, k: usize) -> usize { self.0 = mix(self.0); (self.0 % k as u64) as usize } pub fn f(&mut self) -> f64 { self.0 = mix(self.0); (self.0 >> 11) as f64 / (1u64 << 53) as f64 } }
pub fn sig(x: f64) -> f64 { 1.0 / (1.0 + (-x).exp()) }

/// Targets, groups (a group = a node, consecutive rows) and part (0 fit, 1 tune, 2 test) of each row; `root` for the intervals.
pub struct Y { pub loss: Loss, pub t: Vec<f32>, pub grp: Vec<u32>, pub part: Vec<u8>, pub root: Vec<u32> }
impl Y {
    pub fn n(&self) -> usize { self.t.len() }
    /// Gradient (target less prediction), curvature and loss of every row.
    pub fn grad(&self, s: &[f32]) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let n = self.n(); let (mut g, mut h, mut l) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]);
        match self.loss {
            Loss::Sq => for i in 0..n { let e = self.t[i] - s[i]; g[i] = e; h[i] = 1.0; l[i] = e * e },
            Loss::Logit => for i in 0..n { let p = sig(s[i] as f64).clamp(1e-7, 1.0 - 1e-7) as f32; g[i] = self.t[i] - p; h[i] = p * (1.0 - p); l[i] = -(self.t[i] * p.ln() + (1.0 - self.t[i]) * (1.0 - p).ln()) },
            Loss::Soft => { let mut a = 0; while a < n {
                let mut b = a + 1; while b < n && self.grp[b] == self.grp[a] { b += 1 }
                let m = s[a..b].iter().cloned().fold(f32::MIN, f32::max); let z: f32 = s[a..b].iter().map(|v| (v - m).exp()).sum();
                for i in a..b { let p = (s[i] - m).exp() / z; g[i] = self.t[i] - p; h[i] = p * (1.0 - p); l[i] = -self.t[i] * p.max(1e-9).ln() }
                a = b } }
        }
        (g, h, l)
    }
    pub fn mean(&self, s: &[f32], part: u8) -> f64 {
        let l = self.grad(s).2; let (mut a, mut c) = (0.0, 0.0);
        for i in 0..self.n() { if self.part[i] == part { a += l[i] as f64; c += if self.loss == Loss::Soft { self.t[i] as f64 } else { 1.0 } } }
        a / c
    }
    /// Share of the loss of `a` that `b` takes off on the test part, with a 95% interval by root.
    pub fn gain(&self, a: &[f32], b: &[f32]) -> (f64, f64, f64) {
        let (la, lb) = (self.grad(a).2, self.grad(b).2);
        let mut m: std::collections::BTreeMap<u32, (f64, f64)> = Default::default();
        for i in 0..self.n() { if self.part[i] == 2 { let e = m.entry(self.root[i]).or_default(); e.0 += la[i] as f64; e.1 += (la[i] - lb[i]) as f64 } }
        ratio(&m.values().cloned().collect::<Vec<_>>())
    }
}
/// Sum of the second over the sum of the first, with a 95% bootstrap interval, in percent.
pub fn ratio(v: &[(f64, f64)]) -> (f64, f64, f64) {
    let f = |it: &mut dyn Iterator<Item = (f64, f64)>| { let (a, b) = it.fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1)); 100.0 * b / a };
    let mut r = Rng(5); let mut z: Vec<f64> = (0..1000).map(|_| f(&mut (0..v.len()).map(|_| v[r.n(v.len())]))).collect();
    z.sort_by(f64::total_cmp); (f(&mut v.iter().cloned()), z[25], z[974])
}

/// Columns of bytes for the trees.
pub struct Cols { pub c: Vec<Vec<u8>>, pub name: Vec<String> }
impl Cols {
    pub fn new() -> Self { Cols { c: vec![], name: vec![] } }
    pub fn bits(&mut self, name: &str, v: Vec<u8>) { self.c.push(v); self.name.push(name.into()) }
    /// Numbers cut into at most 64 bins at their quantiles.
    pub fn num(&mut self, name: &str, v: Vec<f32>) {
        let mut s: Vec<f32> = v.iter().step_by((v.len() / 20000).max(1)).cloned().collect(); s.sort_by(f32::total_cmp);
        let mut cuts: Vec<f32> = (1..64).map(|i| s[i * s.len() / 64]).collect(); cuts.dedup();
        self.bits(name, v.iter().map(|x| cuts.partition_point(|c| c < x) as u8).collect());
    }
}
pub const T: usize = 8;
pub fn threads() -> usize { std::env::var("LAB_T").ok().and_then(|v| v.parse().ok()).unwrap_or(T) }
/// Work out f(i) for i < n on the threads.
pub fn par<R: Send + Default + Clone>(n: usize, f: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let ch = (n / (threads() * 32)).max(1); let at = std::sync::atomic::AtomicUsize::new(0); let mut out = vec![R::default(); n];
    let parts: Vec<Vec<(usize, R)>> = std::thread::scope(|s| { let hs: Vec<_> = (0..threads()).map(|_| s.spawn(|| { let mut v = vec![]; loop { let a = at.fetch_add(ch, std::sync::atomic::Ordering::Relaxed); if a >= n { break v } for i in a..(a + ch).min(n) { v.push((i, f(i))) } } })).collect(); hs.into_iter().map(|h| h.join().unwrap()).collect() });
    for p in parts { for (i, r) in p { out[i] = r } }
    out
}
/// Boosted trees of depth 5, learning rate 0.1, stopped on the tune part. Adds to `s0`; returns the scores of all rows and the columns' share of the gain.
pub fn trees(y: &Y, x: &Cols, s0: &[f32], rounds: usize) -> (Vec<f32>, Vec<f64>) {
    let n = y.n(); let mut s = s0.to_vec(); let mut best = (y.mean(&s, 1), s.clone()); let mut bad = 0; let mut r = Rng(9); let mut imp = vec![0.0; x.c.len()];
    for _ in 0..rounds {
        let (g, h, _) = y.grad(&s);
        let rows: Vec<u32> = (0..n as u32).filter(|&i| y.part[i as usize] == 0 && r.n(2) == 0).collect();
        let mut node = vec![0u8; n]; // node number in the present layer
        let mut splits: Vec<Vec<Option<(usize, u8)>>> = vec![]; let mut leaf = vec![[0f64; 2]; 1];
        let use_c: Vec<usize> = (0..x.c.len()).filter(|_| x.c.len() < 40 || r.n(2) == 0).collect();
        for d in 0..5 {
            let k = 1usize << d;
            let res: Vec<Vec<(f64, u8)>> = par(use_c.len(), |ci| {
                let c = &x.c[use_c[ci]]; let mut hist = vec![[0f64; 2]; k * 64];
                for &i in &rows { let i = i as usize; let e = &mut hist[node[i] as usize * 64 + c[i] as usize]; e[0] += g[i] as f64; e[1] += h[i] as f64 }
                (0..k).map(|q| { let hh = &hist[q * 64..q * 64 + 64]; let t = hh.iter().fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]); let mut a = [0.0; 2]; let mut b = (0.0, 0u8);
                    let sc = |v: [f64; 2]| v[0] * v[0] / (v[1] + 5.0);
                    for i in 0..63 { a = [a[0] + hh[i][0], a[1] + hh[i][1]]; if a[1] < 5.0 || t[1] - a[1] < 5.0 { continue } let v = sc(a) + sc([t[0] - a[0], t[1] - a[1]]) - sc(t); if v > b.0 { b = (v, i as u8) } } b }).collect()
            });
            let mut sp = vec![None; k];
            for q in 0..k { let mut b = (1e-3, 0u8, 0); for (ci, v) in res.iter().enumerate() { if v[q].0 > b.0 { b = (v[q].0, v[q].1, use_c[ci]); } } if b.0 > 1e-3 { sp[q] = Some((b.2, b.1)); imp[b.2] += b.0 } }
            for i in 0..n { let q = node[i] as usize; node[i] = (2 * q + sp[q].map_or(0, |(c, t)| (x.c[c][i] > t) as usize)) as u8 }
            splits.push(sp); leaf = vec![[0.0; 2]; 2 * k];
        }
        for &i in &rows { let i = i as usize; let e = &mut leaf[node[i] as usize]; e[0] += g[i] as f64; e[1] += h[i] as f64 }
        let w: Vec<f32> = leaf.iter().map(|v| (0.1 * v[0] / (v[1] + 5.0)) as f32).collect();
        for i in 0..n { s[i] += w[node[i] as usize] }
        let m = y.mean(&s, 1); if m < best.0 - 1e-7 { best = (m, s.clone()); bad = 0 } else { bad += 1; if bad > 12 { break } }
    }
    let t: f64 = imp.iter().sum::<f64>().max(1e-9); (best.1, imp.iter().map(|v| v / t).collect())
}

/// Newton fit of linear weights on the rows of part 0, added to `off`. f[j] = column j.
pub fn linear(y: &Y, f: &[Vec<f32>], off: &[f32], ridge: f64) -> (Vec<f32>, Vec<f64>) {
    let (n, k) = (y.n(), f.len()); let mut w = vec![0f64; k + 1]; let mut s = off.to_vec();
    let rows: Vec<usize> = (0..n).filter(|&i| y.part[i] == 0).collect();
    for _ in 0..if y.loss == Loss::Sq { 1 } else { 5 } {
        let (g, h, _) = y.grad(&s);
        let r: Vec<(Vec<f64>, f64)> = par(k + 1, |a| {
            let mut v = vec![0f64; k + 1]; let mut b = 0.0;
            for &i in &rows { let xa = if a < k { f[a][i] } else { 1.0 }; if xa == 0.0 { continue } b += (xa * g[i]) as f64; let q = xa * h[i].max(if y.loss == Loss::Sq { 0.0 } else { 0.003 }); for c in 0..a.min(k) { v[c] += (q * f[c][i]) as f64 } v[a] += (q * if a < k { f[a][i] } else { 1.0 }) as f64 }
            (v, b)
        });
        let mut m: Vec<Vec<f64>> = r.iter().map(|r| r.0.clone()).collect(); let mut b: Vec<f64> = r.iter().map(|r| r.1).collect();
        for a in 0..=k { for c in 0..a { m[c][a] = m[a][c] } m[a][a] += ridge + 1e-6; b[a] -= ridge * w[a] }
        for a in 0..=k { let p = m[a][a]; for c in a + 1..=k { let q = m[c][a] / p; if q != 0.0 { for d in a..=k { m[c][d] -= q * m[a][d] } b[c] -= q * b[a] } } }
        let mut d = vec![0.0; k + 1]; for a in (0..=k).rev() { d[a] = (b[a] - (a + 1..=k).map(|c| m[a][c] * d[c]).sum::<f64>()) / m[a][a] }
        let old = y.mean(&s, 0); let mut st = 1.0;
        loop {
            let v: Vec<f64> = (0..=k).map(|a| w[a] + st * d[a]).collect();
            let z: Vec<f32> = par(n, |i| off[i] + (v[k] + (0..k).map(|c| v[c] * f[c][i] as f64).sum::<f64>()) as f32);
            if y.loss == Loss::Sq || y.mean(&z, 0) <= old { w = v; s = z; break }
            st *= 0.4; if st < 0.01 { break }
        }
    }
    (s, w)
}
