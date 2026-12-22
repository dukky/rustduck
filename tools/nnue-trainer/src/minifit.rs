//! `minifit`: many small nets (`--hidden`, default 128) that differ only in
//! how a perspective picks its feature block, trained side by side on the
//! same batches from one common one-bucket start. A proxy for ranking expert
//! routings. The production recipe in float: factoriser, pairwise head added
//! to the SCReLU linear output, 8 piece-count heads, AdamW without decay,
//! cosine rate, WDL-skip 4, lambda 0.5; no fake quantisation.
//!
//! `--arm`: a layout name (`kb16m`, `kb16m-e2`, `kb16m-e4`, `kb16m-s4`,
//! `kb32m`), or `tab:FILE` (kb16m times the 900-digit expert table);
//! `fine:FILE` (kb4m times a table of 16 groups, digits 0-f, for learning a
//! table: prints every group's loss under every other group's rows);
//! `@RULE` after it picks the output head by a `headfit` rule (8 heads).

use crate::headfit::{block_stats, head_bwd, head_fwd, Feat, Mat, Off, Route};
use crate::{decode, read_recs, sigmoid, wdl_skip_prob, KingLayout, Rec, Rng, Shape, CLIP, H1, H2, INPUTS, SIDE_SIGS};
use std::path::PathBuf;

struct Pos {
    f: [[u16; 32]; 2],
    n: usize,
    head: usize,
    target: f32,
}

struct Net {
    name: String,
    kl: &'static KingLayout,
    table: Option<Vec<u8>>,
    heads: Route,
    blocks: usize,
    /// Per-block rows `W`, shared rows `F`, their sum, and Adam state.
    w: Vec<f32>,
    f: Vec<f32>,
    eff: Vec<f32>,
    g: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    fm: Vec<f32>,
    fv: Vec<f32>,
    /// Rows that have had a gradient (the others stay at `F`).
    live: Vec<bool>,
    /// No factoriser: `F` stays 0 (second stage).
    plain: bool,
    /// Factor on the learning rate; 0 = not trained.
    mul: f32,
    /// FT bias, then the heads.
    r: Vec<f32>,
    rg: Vec<f32>,
    rm: Vec<f32>,
    rv: Vec<f32>,
    loss: f64,
}

/// Material signature of a perspective: faced side * 30 + own side.
pub(crate) fn sigs(r: &Rec) -> [usize; 2] {
    let m = crate::headfit::Mat::of(r);
    let (own, opp) = (crate::side_sig(&m.n[0]), crate::side_sig(&m.n[1]));
    [opp * SIDE_SIGS + own, own * SIDE_SIGS + opp]
}

#[inline(always)]
fn adam(p: &mut f32, m: &mut f32, v: &mut f32, g: f32, lr: f32, c1: f32, c2: f32) {
    *m = 0.9 * *m + 0.1 * g;
    *v = 0.999 * *v + 0.001 * g * g;
    *p = (*p - lr * (*m * c1) / ((*v * c2).sqrt() + 1e-8)).clamp(-CLIP, CLIP);
}

impl Net {
    fn new(full: &str, start: &[f32], h: usize, mats: &[Mat]) -> Net {
        let (spec, rule) = full.split_once('@').unwrap_or((full, "count8"));
        let (heads, k) = Route::parse(rule, mats);
        assert!(k <= 8, "{full}: at most 8 heads");
        let fine = spec.strip_prefix("fine:");
        let (kl, table) = match spec.strip_prefix("tab:").or(fine) {
            Some(f) => {
                let t: Vec<u8> = std::fs::read(f).unwrap().into_iter().filter(|b| !b.is_ascii_whitespace()).map(|b| (b as char).to_digit(16).unwrap() as u8).collect();
                assert!(t.len() == SIDE_SIGS * SIDE_SIGS && t.iter().all(|&x| x < if fine.is_some() { 16 } else { 4 }), "{f}");
                (KingLayout::by_name(if fine.is_some() { "kb4m" } else { "kb16m" }), Some(t))
            }
            None => (KingLayout::by_name(spec), None),
        };
        let blocks = if table.is_some() { 64 } else { kl.kb() };
        let (nw, nf) = (blocks * INPUTS * h, INPUTS * h);
        let r = start[nf..].to_vec();
        let z = |n: usize| vec![0.0f32; n];
        Net {
            name: full.rsplit('/').next().unwrap().to_string(),
            heads,
            kl,
            table,
            blocks,
            w: z(nw),
            f: start[..nf].to_vec(),
            eff: start[..nf].repeat(blocks),
            g: z(nw),
            m: z(nw),
            v: z(nw),
            fm: z(nf),
            fv: z(nf),
            live: vec![false; blocks * INPUTS],
            rg: z(r.len()),
            rm: z(r.len()),
            rv: z(r.len()),
            r,
            loss: 0.0,
            plain: false,
            mul: 1.0,
        }
    }
    /// A new net with the rows `rows` and the bias and heads of `self`, no
    /// factoriser, fresh optimizer: how a full-size continuation starts.
    fn next(&self, name: &str, layout: &str, rows: Vec<f32>, h: usize, mul: f32) -> Net {
        let mut start = vec![0.0; INPUTS * h];
        start.extend_from_slice(&self.r);
        let mut n = Net::new(layout, &start, h, &[]);
        assert_eq!(rows.len(), n.w.len());
        (n.name, n.plain, n.mul) = (name.to_string(), true, mul);
        n.eff.copy_from_slice(&rows);
        n.w = rows;
        n.live.fill(true);
        n
    }
    fn pos(&self, r: &Rec) -> Pos {
        let mut s = decode(r, 0.5, 8, false, self.kl);
        if let Some(t) = &self.table {
            for (f, sig) in s.f.iter_mut().zip(sigs(r)) {
                f[..s.n].iter_mut().for_each(|x| *x += t[sig] as u16 * (self.kl.king_kb() * INPUTS) as u16);
            }
        }
        Pos { f: s.f, n: s.n, head: self.heads.head(&Mat::of(r)), target: s.target }
    }
    fn forward(&self, o: &Off, p: &Pos, acc: &mut [f32], ft: &mut Feat, z: &mut [f32; H1 + H2]) -> f32 {
        let h = o.h;
        for side in 0..2 {
            let a = &mut acc[side * h..(side + 1) * h];
            a.copy_from_slice(&self.r[..h]);
            for &x in &p.f[side][..p.n] {
                let row = &self.eff[x as usize * h..(x as usize + 1) * h];
                for (a, w) in a.iter_mut().zip(row) {
                    *a += w;
                }
            }
            for a in a.iter_mut() {
                *a = a.clamp(0.0, 1.0);
            }
        }
        ft.idx.clear();
        ft.val.clear();
        for (s, a) in ft.sq.iter_mut().zip(acc.iter()) {
            *s = a * a;
        }
        for side in 0..2 {
            let (lo, hi) = acc[side * h..(side + 1) * h].split_at(h / 2);
            for (i, (a, b)) in lo.iter().zip(hi).enumerate() {
                let x = a * b;
                if x > 0.0 {
                    ft.idx.push((side * h / 2 + i) as u16);
                    ft.val.push(x);
                }
            }
        }
        let b = h + p.head * o.len;
        head_fwd(o, &self.r[b..b + o.len], ft, z)
    }
    fn train(&mut self, o: &Off, p: &Pos, acc: &mut [f32], d: &mut [f32], ft: &mut Feat) {
        let h = o.h;
        let mut z = [0.0; H1 + H2];
        let pred = sigmoid(self.forward(o, p, acc, ft, &mut z));
        let e = pred - p.target;
        self.loss += (e * e) as f64;
        let g = 2.0 * e * pred * (1.0 - pred);
        let b = h + p.head * o.len;
        let w = &self.r[b..b + o.len];
        let d1 = head_bwd(o, w, ft, &z, g, &mut self.rg[b..b + o.len]);
        for ((d, a), w) in d.iter_mut().zip(acc.iter()).zip(&w[o.ow..o.ob]) {
            *d = 2.0 * g * a * w;
        }
        for &i in &ft.idx {
            let i = i as usize;
            let row: &[f32; H1] = w[i * H1..(i + 1) * H1].try_into().unwrap();
            let mut e = 0.0;
            for k in 0..H1 {
                e += d1[k] * row[k];
            }
            let l = i / (h / 2) * h + i % (h / 2);
            d[l] += e * acc[l + h / 2];
            d[l + h / 2] += e * acc[l];
        }
        for (d, a) in d.iter_mut().zip(acc.iter()) {
            *d = if *a > 0.0 && *a < 1.0 { *d } else { 0.0 };
        }
        for side in 0..2 {
            let d = &d[side * h..(side + 1) * h];
            self.rg[..h].iter_mut().zip(d).for_each(|(g, d)| *g += d);
            for &x in &p.f[side][..p.n] {
                self.live[x as usize] = true;
                let row = &mut self.g[x as usize * h..(x as usize + 1) * h];
                row.iter_mut().zip(d).for_each(|(g, d)| *g += d);
            }
        }
    }
    fn step(&mut self, t: i32, lr: f32, inv: f32, h: usize) {
        let (c1, c2) = (1.0 / (1.0 - 0.9f32.powi(t)), 1.0 / (1.0 - 0.999f32.powi(t)));
        for ((p, g), (m, v)) in self.r.iter_mut().zip(&mut self.rg).zip(self.rm.iter_mut().zip(&mut self.rv)) {
            adam(p, m, v, *g * inv, lr, c1, c2);
            *g = 0.0;
        }
        // One feature at a time: F from the summed gradient, then the blocks.
        let mut sum = vec![0.0f32; h];
        for x in 0..INPUTS {
            if self.blocks > 1 && !self.plain {
                sum.fill(0.0);
                for b in 0..self.blocks {
                    let i = b * INPUTS + x;
                    if self.live[i] {
                        sum.iter_mut().zip(&self.g[i * h..(i + 1) * h]).for_each(|(s, g)| *s += g);
                    }
                }
                let r = x * h..(x + 1) * h;
                for ((p, g), (m, v)) in self.f[r.clone()].iter_mut().zip(&sum).zip(self.fm[r.clone()].iter_mut().zip(&mut self.fv[r])) {
                    adam(p, m, v, g * inv, lr, c1, c2);
                }
            }
            let f = &self.f[x * h..(x + 1) * h];
            for b in 0..self.blocks {
                let i = b * INPUTS + x;
                let r = i * h..(i + 1) * h;
                let eff = &mut self.eff[r.clone()];
                if self.live[i] {
                    let (w, g) = (&mut self.w[r.clone()], &mut self.g[r.clone()]);
                    let (m, v) = (&mut self.m[r.clone()], &mut self.v[r]);
                    for j in 0..h {
                        adam(&mut w[j], &mut m[j], &mut v[j], g[j] * inv, lr, c1, c2);
                        g[j] = 0.0;
                        eff[j] = (w[j] + f[j]).clamp(-CLIP, CLIP);
                    }
                } else {
                    eff.copy_from_slice(f);
                }
            }
        }
    }
}

/// For learning a table: `[i][j]` = summed loss of the perspectives of
/// group `i` when they read group `j`'s rows (the other perspective keeps
/// its own), and the perspectives per group.
fn cross(n: &Net, recs: &[Rec], o: &Off) -> (Vec<[f64; 16]>, [f64; 16]) {
    let (mut t, mut cnt) = (vec![[0.0f64; 16]; 16], [0.0; 16]);
    let span = (n.kl.king_kb() * INPUTS) as u16;
    let mut acc = vec![0.0; 2 * o.h];
    let mut ft = Feat { sq: vec![0.0; 2 * o.h], idx: vec![], val: vec![] };
    for r in recs {
        let mut p = n.pos(r);
        for side in 0..2 {
            let own = p.f[side];
            let g = (own[0] / span) as usize;
            cnt[g] += 1.0;
            for e in 0..16 {
                for i in 0..p.n {
                    p.f[side][i] = own[i] % span + e as u16 * span;
                }
                t[g][e] += (sigmoid(n.forward(o, &p, &mut acc, &mut ft, &mut [0.0; H1 + H2])) - p.target).powi(2) as f64;
            }
            p.f[side] = own;
        }
    }
    (t, cnt)
}

/// The routes to a full-size kb16m-q4 net, after a first stage of `kb16m-s4`
/// and `kb16m-q4`: the shipped net's continuation, q4's own, and q4 from the
/// s4 net's rows (`remap`), at the same and at twice and four times the rate.
fn second_stage(nets: &mut Vec<Net>, stream: &mut crate::stream::Stream, h: usize) {
    let find = |n: &str| nets.iter().position(|x| x.name == n).unwrap();
    let (s4, q4) = (find("kb16m-s4"), find("kb16m-q4"));
    let mut recs = Vec::new();
    stream.batch(&mut recs, 1_000_000);
    let (a, b) = (KingLayout::by_name("kb16m-s4"), KingLayout::by_name("kb16m-q4"));
    let rows = crate::remap::remap_rows(&nets[s4].eff, h, a, b, &recs);
    let new = vec![
        nets[s4].next("ship", "kb16m-s4", nets[s4].eff.clone(), h, 1.0),
        nets[q4].next("q4-full", "kb16m-q4", nets[q4].eff.clone(), h, 1.0),
        nets[s4].next("remap", "kb16m-q4", rows.clone(), h, 1.0),
        nets[s4].next("remap-x2", "kb16m-q4", rows.clone(), h, 2.0),
        nets[s4].next("remap-x4", "kb16m-q4", rows.clone(), h, 4.0),
        nets[s4].next("remap-start", "kb16m-q4", rows, h, 0.0),
    ];
    // Q4_SHORT: only q4 continued, at three rates (a short first stage stands for the 1/10 net).
    let new = if std::env::var_os("Q4_SHORT").is_some() {
        [("short", 1.0), ("short-x2", 2.0), ("short-x4", 4.0)].map(|(n, m)| nets[q4].next(n, "kb16m-q4", nets[q4].eff.clone(), h, m)).into()
    } else {
        new
    };
    nets.iter_mut().for_each(|n| n.mul = 0.0);
    nets.extend(new);
}

pub fn cmd_minifit(args: &[String]) {
    let (mut data, mut vals, mut arms) = (Vec::new(), Vec::new(), Vec::new());
    let (mut init, mut save, mut base, mut losses) = (None::<PathBuf>, None::<PathBuf>, "kb16m".to_string(), None::<PathBuf>);
    let (mut h, mut samples, mut lr, mut lr_end, mut batch, mut seed) = (128usize, 80_000_000u64, 1e-3f32, 1e-6f32, 16384usize, 1u64);
    let (mut buffer, mut stride, mut val_n) = (1usize << 22, 4u64, usize::MAX);
    let (mut second, mut lr2) = (0u64, 1.25e-4f32);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = it.next().unwrap_or_else(|| panic!("missing value for {a}")).clone();
        match a.as_str() {
            "--data" => data.push(PathBuf::from(v)),
            "--val" => vals.push(PathBuf::from(v)),
            "--arm" => arms.push(v),
            "--init" => init = Some(v.into()),
            "--save" => save = Some(v.into()),
            "--losses" => losses = Some(v.into()),
            "--base" => base = v,
            "--hidden" => h = v.parse().unwrap(),
            "--samples" => samples = v.parse().unwrap(),
            "--lr" => lr = v.parse().unwrap(),
            "--lr-end" => lr_end = v.parse().unwrap(),
            "--batch" => batch = v.parse().unwrap(),
            "--seed" => seed = v.parse().unwrap(),
            "--buffer" => buffer = v.parse().unwrap(),
            "--stride" => stride = v.parse().unwrap(),
            "--second" => second = v.parse().unwrap(),
            "--lr2" => lr2 = v.parse().unwrap(),
            "--val-n" => val_n = v.parse().unwrap(),
            _ => panic!("unknown option {a}"),
        }
    }
    let o = Off::new(h);
    // The common start: 768 rows, the bias, 8 heads.
    let start: Vec<f32> = match &init {
        Some(f) => std::fs::read(f).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect(),
        None => {
            let sh = Shape { h, buckets: 8, kb: 1, hd: 2 };
            let p = crate::init_params(sh, &mut Rng::new(seed));
            let mut s = p[..sh.out_w()].to_vec();
            (0..8).for_each(|b| s.extend(o.import(&p, sh, b)));
            s
        }
    };
    assert_eq!(start.len(), INPUTS * h + h + 8 * o.len, "--init has another shape");
    let mut stream = crate::stream::Stream::with_stride(crate::stream::open_sources(&data), buffer, 0, seed, stride);
    // Training positions for the quantiles of head rules.
    let mut mats = Vec::new();
    stream.batch(&mut mats, 500_000);
    let mats: Vec<Mat> = mats.iter().map(Mat::of).collect();
    let mut nets: Vec<Net> = arms.iter().map(|a| Net::new(a, &start, h, &mats)).collect();
    let mut skip = Rng::new(seed ^ 0x5EED);
    let (mut acc, mut d) = (vec![0.0f32; 2 * h], vec![0.0f32; 2 * h]);
    let mut ft = Feat { sq: vec![0.0; 2 * h], idx: vec![], val: vec![] };
    let (mut tmp, mut recs) = (Vec::new(), Vec::<Rec>::new());
    let t0 = std::time::Instant::now();
    for stage in 0..1 + (second > 0) as usize {
    let steps = [samples, second][stage].div_ceil(batch as u64);
    let lr = [lr, lr2][stage];
    if stage == 1 {
        second_stage(&mut nets, &mut stream, h);
    }
    for s in 0..steps {
        recs.clear();
        while recs.len() < batch {
            stream.batch(&mut tmp, batch - recs.len());
            recs.extend(tmp.iter().filter(|r| (skip.next_u64() >> 40) as f32 / (1u64 << 24) as f32 >= wdl_skip_prob(r, 4.0)));
        }
        let lr = lr_end + 0.5 * (lr - lr_end) * (1.0 + (std::f64::consts::PI * s as f64 / steps as f64).cos() as f32);
        for n in nets.iter_mut().filter(|n| n.mul > 0.0) {
            for r in &recs {
                let p = n.pos(r);
                n.train(&o, &p, &mut acc, &mut d, &mut ft);
            }
            n.step(s as i32 + 1, lr * n.mul, 1.0 / batch as f32, h);
        }
        let k = (steps / 10).max(1);
        if (s + 1) % k == 0 {
            let l: Vec<String> = nets.iter_mut().filter(|n| n.mul > 0.0).map(|n| format!("{} {:.6}", n.name, std::mem::take(&mut n.loss) / (k * batch as u64) as f64)).collect();
            println!("{:.0}s {}/{steps} lr {lr:.1e} train: {}", t0.elapsed().as_secs_f64(), s + 1, l.join(", "));
        }
    }
    }
    for n in nets.iter().filter(|n| n.name.starts_with("fine:")) {
        // Fresh training positions (never a validation set).
        stream.batch(&mut recs, 300_000);
        let (t, cnt) = cross(n, &recs, &o);
        for (row, c) in t.iter().zip(cnt) {
            println!("cross {c} {}", row.map(|x| format!("{x:.4}")).join(" "));
        }
    }
    if let Some(f) = &save {
        assert!(nets.len() == 1 && nets[0].blocks == 1, "--save writes a one-block start net");
        let n = &nets[0];
        let bytes: Vec<u8> = n.eff.iter().chain(&n.r).flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(f, bytes).unwrap();
    }
    let ctl = nets.iter().position(|n| n.name == base).unwrap_or(0);
    for path in &vals {
        let mut rs = read_recs(path);
        rs.truncate(val_n);
        let mut z = [0.0; H1 + H2];
        let err: Vec<Vec<f32>> = nets
            .iter()
            .map(|n| {
                rs.iter()
                    .map(|r| {
                        let p = n.pos(r);
                        (sigmoid(n.forward(&o, &p, &mut acc, &mut ft, &mut z)) - p.target).powi(2)
                    })
                    .collect()
            })
            .collect();
        println!("val {} ({} positions); gain over {} x1e-6, +- one standard error (blocks of 1000)", path.display(), rs.len(), nets[ctl].name);
        for (n, e) in nets.iter().zip(&err) {
            let (l, _) = block_stats(e);
            let d: Vec<f32> = err[ctl].iter().zip(e).map(|(c, x)| c - x).collect();
            let (g, se) = block_stats(&d);
            println!("  {:<24} {:>2} blocks loss {l:.6} gain {:+7.1} +- {:.1}", n.name, n.blocks, g * 1e6, se * 1e6);
        }
        // Per-signature loss sums of every net (for learning a table).
        if let Some(f) = &losses {
            let mut t = vec![0.0f64; SIDE_SIGS * SIDE_SIGS * (nets.len() + 1)];
            for (i, r) in rs.iter().enumerate() {
                let row = sigs(r)[0] * (nets.len() + 1);
                t[row] += 1.0;
                for (k, e) in err.iter().enumerate() {
                    t[row + 1 + k] += e[i] as f64;
                }
            }
            let s: String = t.chunks(nets.len() + 1).map(|c| c.iter().map(|x| format!("{x:.6}")).collect::<Vec<_>>().join(" ") + "\n").collect();
            std::fs::write(f.with_extension(path.file_stem().unwrap()), s).unwrap();
        }
    }
    println!("done in {:.0}s", t0.elapsed().as_secs_f64());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradients_match_the_trainer() {
        let h = 32;
        let (sh, o) = (Shape { h, buckets: 8, kb: 1, hd: 2 }, Off::new(h));
        let mut p0 = crate::init_params(sh, &mut Rng::new(5));
        p0[sh.ft_b()..sh.out_w()].fill(0.4);
        let mut start = p0[..sh.out_w()].to_vec();
        (0..8).for_each(|b| start.extend(o.import(&p0, sh, b)));
        let mut n = Net::new("m1", &start, h, &[]);
        crate::NO_QAT.with(|c| c.set(true));
        for fen in ["r1bqk2r/pp3ppp/2n1pn2/3p4/1b1P4/2NB1N2/PP3PPP/R1BQK2R b KQkq - 0 1 | 30 | 0.5", "8/5k2/8/3P4/8/2R3K1/8/5r2 w - - 0 1 | -80 | 1"] {
            let r = crate::encode(fen).unwrap();
            let p = n.pos(&r);
            let (mut acc, mut d) = (vec![0.0; 2 * h], vec![0.0; 2 * h]);
            let mut ft = Feat { sq: vec![0.0; 2 * h], idx: vec![], val: vec![] };
            n.g.fill(0.0);
            n.rg.fill(0.0);
            n.train(&o, &p, &mut acc, &mut d, &mut ft);
            let mut g = vec![0.0; sh.len()];
            crate::train_sample(&p0, sh, &decode(&r, 0.5, 8, false, n.kl), &mut g, &mut acc, &mut d);
            let close = |a: &[f32], b: &[f32], what: &str| {
                let top = b.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(top > 0.0, "{what}: no gradient");
                a.iter().zip(b).for_each(|(x, y)| assert!((x - y).abs() < 1e-4 * top + 1e-7, "{what}: {x} vs {y}"));
            };
            close(&n.g, &g[..sh.ft_b()], "rows");
            close(&n.rg[..h], &g[sh.ft_b()..sh.out_w()], "bias");
            close(&n.rg[h + p.head * o.len..h + (p.head + 1) * o.len], &o.import(&g, sh, p.head), "head");
        }
        crate::NO_QAT.with(|c| c.set(false));
    }
}
