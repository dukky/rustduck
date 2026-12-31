//! Three-input tables trained by gradient (sigmoid entries, fixed random wiring), two layers, then made hard and thinned out.
use crate::learn::*;
struct Net { wire: Vec<[usize; 3]>, q: Vec<f32>, w: Vec<f32>, n1: usize, inp: usize }
struct Adam { m: Vec<f32>, v: Vec<f32>, t: i32 }
impl Adam { fn new(n: usize) -> Self { Adam { m: vec![0.0; n], v: vec![0.0; n], t: 0 } }
    fn go(&mut self, p: &mut [f32], g: &[f32], lr: f32) { self.t += 1; let (a, b) = (1.0 - 0.9f32.powi(self.t), 1.0 - 0.999f32.powi(self.t)); for i in 0..p.len() { self.m[i] = 0.9 * self.m[i] + 0.1 * g[i]; self.v[i] = 0.999 * self.v[i] + 0.001 * g[i] * g[i]; p[i] += lr * self.m[i] / a / ((self.v[i] / b).sqrt() + 1e-6) } } }
impl Net {
    fn fwd(&self, x: &mut Vec<f32>, q: &[f32], corners: &mut Vec<[f32; 8]>) { corners.clear(); x.truncate(self.inp);
        for (g, w) in self.wire.iter().enumerate() { let (a, b, c) = (x[w[0]], x[w[1]], x[w[2]]); let ab = [(1.0 - a) * (1.0 - b), a * (1.0 - b), (1.0 - a) * b, a * b]; let mut k = [0f32; 8]; for i in 0..4 { k[i] = ab[i] * (1.0 - c); k[i + 4] = ab[i] * c } let mut o = 0.0; for i in 0..8 { o += k[i] * q[g * 8 + i] } corners.push(k); x.push(o) } }
}
/// Trains on part 0 beyond the scores `off`; prints the gain soft, hard, and hard with the best 64 and 24 gates.
pub fn run(y: &Y, off: &[f32], cols: &[&Vec<u8>], epochs: usize) {
    let (n1, n2, inp) = (384, 192, cols.len()); let n = y.n(); let mut r = Rng(11);
    let mut net = Net { wire: vec![], q: vec![], w: vec![0.0; n1 + n2], n1, inp };
    for g in 0..n1 + n2 { net.wire.push(if g < n1 { [r.n(inp), r.n(inp), r.n(inp)] } else { [inp + r.n(n1), inp + r.n(n1), if r.n(2) == 0 { inp + r.n(n1) } else { r.n(inp) }] }); for _ in 0..8 { net.q.push((r.f() as f32 - 0.5) * 4.0) } }
    // Groups of the fit part.
    let mut grp = vec![]; let mut a = 0; while a < n { let mut b = a + 1; while y.loss == Loss::Soft && b < n && y.grp[b] == y.grp[a] { b += 1 } if y.part[a] == 0 { grp.push((a, b)) } a = b }
    let (mut oq, mut ow) = (Adam::new(net.q.len()), Adam::new(net.w.len()));
    let batch = 64 * if y.loss == Loss::Soft { 1 } else { 12 }; let steps = grp.len() * epochs / batch;
    for st in 0..steps {
        let lr = 0.02 * (1.0 - st as f32 / steps as f32) + 0.0005; let q: Vec<f32> = net.q.iter().map(|v| 1.0 / (1.0 + (-v).exp())).collect();
        let pick: Vec<(usize, usize)> = (0..batch).map(|_| grp[r.n(grp.len())]).collect();
        let gs: Vec<(Vec<f32>, Vec<f32>)> = par(threads(), |t| {
            let (mut gq, mut gw) = (vec![0f32; q.len()], vec![0f32; net.w.len()]); let mut ks: Vec<Vec<[f32; 8]>> = vec![]; let mut xs: Vec<Vec<f32>> = vec![];
            for &(a, b) in pick.iter().skip(t).step_by(threads()) {
                let m = b - a; let mut s = vec![0f32; m]; while xs.len() < m { xs.push(vec![]); ks.push(vec![]) }
                for i in 0..m { let x = &mut xs[i]; x.clear(); x.extend(cols.iter().map(|c| c[a + i] as f32)); net.fwd(x, &q, &mut ks[i]); s[i] = off[a + i] + (0..net.w.len()).map(|g| net.w[g] * (x[inp + g] - 0.5)).sum::<f32>() }
                let mx = s.iter().cloned().fold(f32::MIN, f32::max); let z: f32 = s.iter().map(|v| (v - mx).exp()).sum();
                for i in 0..m { let e = y.t[a + i] - if y.loss == Loss::Soft { (s[i] - mx).exp() / z } else { 1.0 / (1.0 + (-s[i]).exp()) };
                    let x = &xs[i]; let mut d: Vec<f32> = (0..net.w.len()).map(|g| e * net.w[g]).collect(); for g in 0..net.w.len() { gw[g] += e * (x[inp + g] - 0.5) }
                    for g in (0..net.wire.len()).rev() { let dg = d[g]; let k = &ks[i][g]; for j in 0..8 { gq[g * 8 + j] += dg * k[j] * q[g * 8 + j] * (1.0 - q[g * 8 + j]) }
                        if g >= net.n1 { for (p, &wi) in net.wire[g].iter().enumerate() { if wi < inp { continue } let v: [f32; 3] = net.wire[g].map(|u| x[u]); let mut s = 0.0; for j in 0..8usize { let mut t = 1.0; for o in 0..3 { if o != p { t *= if j >> o & 1 == 1 { v[o] } else { 1.0 - v[o] } } } s += if j >> p & 1 == 1 { t } else { -t } * q[g * 8 + j] } d[wi - inp] += dg * s } } } }
            }
            (gq, gw)
        });
        let (mut gq, mut gw) = (vec![0f32; q.len()], vec![0f32; net.w.len()]); for (a, b) in &gs { for i in 0..a.len() { gq[i] += a[i] } for i in 0..b.len() { gw[i] += b[i] } }
        for (g, v) in gq.iter_mut().enumerate() { *v += 0.02 * net.q[g].signum() } // towards 0 or 1
        for (g, v) in gw.iter_mut().enumerate() { *v -= 0.02 * net.w[g].signum() } // few gates
        oq.go(&mut net.q, &gq, lr); ow.go(&mut net.w, &gw, lr * 0.2); for v in &mut net.q { *v = v.clamp(-8.0, 8.0) }
    }
    let score = |q: &[f32]| -> Vec<f32> { par(n, |i| { let mut x: Vec<f32> = cols.iter().map(|c| c[i] as f32).collect(); let mut k = vec![]; net.fwd(&mut x, q, &mut k); off[i] + (0..net.w.len()).map(|g| net.w[g] * (x[inp + g] - 0.5)).sum::<f32>() }) };
    let show = |t: &str, s: &[f32]| { let g = y.gain(off, s); println!("  soft gates, {t}: {:+.2}% [{:+.2}, {:+.2}]", g.0, g.1, g.2) };
    let soft: Vec<f32> = net.q.iter().map(|v| 1.0 / (1.0 + (-v).exp())).collect(); show(&format!("{} as trained", n1 + n2), &score(&soft));
    let hard: Vec<f32> = net.q.iter().map(|v| (*v > 0.0) as u8 as f32).collect();
    let out: Vec<Vec<f32>> = { let rows: Vec<Vec<f32>> = par(n, |i| { let mut x: Vec<f32> = cols.iter().map(|c| c[i] as f32).collect(); let mut k = vec![]; net.fwd(&mut x, &hard, &mut k); x[inp..].to_vec() }); (0..n1 + n2).map(|g| rows.iter().map(|r| r[g]).collect()).collect() };
    let mut keep: Vec<usize> = (0..n1 + n2).collect(); keep.sort_by(|&a, &b| net.w[b].abs().total_cmp(&net.w[a].abs())); keep.truncate(200);
    let mut s;
    for want in [200, 128, 64, 24, 8] { // thin out by the size of weight times spread, refitted at each step
        loop { let f: Vec<Vec<f32>> = keep.iter().map(|&g| out[g].clone()).collect(); let l = linear(y, &f, off, 1.0); s = l.0; if keep.len() <= want { break }
            let mut im: Vec<(f64, usize)> = keep.iter().enumerate().map(|(j, &g)| { let m = out[g].iter().sum::<f32>() / n as f32; (l.1[j].abs() * ((m * (1.0 - m)) as f64).sqrt(), g) }).collect(); im.sort_by(|a, b| b.0.total_cmp(&a.0)); let to = want.max(keep.len() * 3 / 4); keep = im[..to].iter().map(|v| v.1).collect() }
        let mut cone: std::collections::HashSet<usize> = keep.iter().cloned().collect(); for &g in &keep { for w in net.wire[g] { if g >= n1 && w >= inp { cone.insert(w - inp); } } }
        show(&format!("hard, {want} read ({} gates in all)", cone.len()), &s);
    }
}
