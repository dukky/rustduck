// Offline gate for ideas-a1: fit uncertainty predictors on the first half of a uncdump file,
// Build: rustc --edition 2021 -O fit.rs. Score them on the second half. Usage: fit <file.f32> [max |eval|]
use std::io::Read;
const NC: usize = 75;
const H1: usize = 32;
const H2: usize = 32;
fn sig(x: f64) -> f64 { 1.0 / (1.0 + (-x / 400.0).exp()) }

fn ranks(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|&a, &b| v[a].partial_cmp(&v[b]).unwrap());
    let mut r = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] { j += 1; }
        let avg = (i + j) as f64 / 2.0;
        for k in i..=j { r[idx[k]] = avg; }
        i = j + 1;
    }
    r
}
fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let ma = a.iter().sum::<f64>() / n; let mb = b.iter().sum::<f64>() / n;
    let (mut c, mut va, mut vb) = (0.0, 0.0, 0.0);
    for i in 0..a.len() { let x = a[i] - ma; let y = b[i] - mb; c += x * y; va += x * x; vb += y * y; }
    c / (va * vb).sqrt()
}
fn spearman(a: &[f64], b: &[f64]) -> f64 { pearson(&ranks(a), &ranks(b)) }
fn auc(score: &[f64], pos: &[bool]) -> f64 {
    let r = ranks(score);
    let np = pos.iter().filter(|&&p| p).count() as f64;
    let nn = pos.len() as f64 - np;
    let sr: f64 = r.iter().zip(pos).filter(|(_, &p)| p).map(|(x, _)| x + 1.0).sum();
    (sr - np * (np + 1.0) / 2.0) / (np * nn)
}
fn topdec(score: &[f64], pos: &[bool]) -> f64 {
    let mut idx: Vec<usize> = (0..score.len()).collect();
    idx.sort_by(|&a, &b| score[b].partial_cmp(&score[a]).unwrap());
    let k = score.len() / 10;
    let tot = pos.iter().filter(|&&p| p).count() as f64;
    idx[..k].iter().filter(|&&i| pos[i]).count() as f64 / tot
}
fn r2(pred: &[f64], t: &[f64]) -> f64 {
    let m = t.iter().sum::<f64>() / t.len() as f64;
    let ss: f64 = t.iter().map(|x| (x - m).powi(2)).sum();
    let se: f64 = pred.iter().zip(t).map(|(p, x)| (p - x).powi(2)).sum();
    1.0 - se / ss
}
// Solve (A + lambda I) w = b, A symmetric PD, by Cholesky.
fn solve(mut a: Vec<f64>, mut b: Vec<f64>, n: usize, lambda: f64) -> Vec<f64> {
    for i in 0..n { a[i * n + i] += lambda; }
    for j in 0..n {
        let mut s = a[j * n + j];
        for k in 0..j { s -= a[j * n + k] * a[j * n + k]; }
        let d = s.max(1e-12).sqrt();
        a[j * n + j] = d;
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j { s -= a[i * n + k] * a[j * n + k]; }
            a[i * n + j] = s / d;
        }
    }
    for i in 0..n { let mut s = b[i]; for k in 0..i { s -= a[i * n + k] * b[k]; } b[i] = s / a[i * n + i]; }
    for i in (0..n).rev() { let mut s = b[i]; for k in i + 1..n { s -= a[k * n + i] * b[k]; } b[i] = s / a[i * n + i]; }
    b
}

struct Row { t: f64, cp: f64, eval: f64, pieces: f64, bucket: usize, sep: f64, oep: f64, mat: f64, chk: f64, h: Vec<f64> }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut buf = Vec::new();
    std::fs::File::open(&args[1]).unwrap().read_to_end(&mut buf).unwrap();
    let v: Vec<f32> = buf.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let near: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1e9); // |eval| filter
    let n = v.len() / NC;
    // material -> eval scale
    let mut rows = Vec::with_capacity(n);
    for i in 0..n {
        let r = &v[i * NC..(i + 1) * NC];
        let (label, eval) = (r[0] as f64, r[1] as f64);
        if eval.abs() > near { continue; }
        rows.push(Row {
            t: (sig(label) - sig(eval)).abs(),
            cp: (label - eval).abs().min(2000.0),
            eval, pieces: r[3] as f64, bucket: r[4] as usize, sep: r[5] as f64, oep: r[6] as f64,
            mat: r[7] as f64, chk: r[8] as f64,
            h: r[11..11 + H1 + H2].iter().map(|&x| x as f64).collect(),
        });
    }
    let n = rows.len();
    let half = n / 2;
    let (tr, te) = rows.split_at(half);
    // material scale fit on train
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for r in tr { if r.eval.abs() < 1500.0 { sxy += r.mat * r.eval; sxx += r.mat * r.mat; } }
    let ms = sxy / sxx;
    eprintln!("rows {n} (train {half}), material scale {ms:.3}");
    let large = |r: &Row| r.t > 0.0622;
    let tt: Vec<f64> = te.iter().map(|r| r.t).collect();
    let tcp: Vec<f64> = te.iter().map(|r| r.cp).collect();
    let pos: Vec<bool> = te.iter().map(large).collect();
    let pos100: Vec<bool> = te.iter().map(|r| r.cp > 100.0).collect();
    println!("test rows {}, mean t {:.4}, mean cp {:.1}, P(large) {:.3}, P(>100cp) {:.3}", te.len(),
        tt.iter().sum::<f64>() / te.len() as f64, tcp.iter().sum::<f64>() / te.len() as f64,
        pos.iter().filter(|&&p| p).count() as f64 / te.len() as f64, pos100.iter().filter(|&&p| p).count() as f64 / te.len() as f64);
    let report = |name: &str, p: &[f64]| {
        println!("{:<34} spearman_t {:+.3}  spearman_cp {:+.3}  AUC_large {:.3}  AUC_100cp {:.3}  top10_large {:.3}  R2_t {:.3}",
            name, spearman(p, &tt), spearman(p, &tcp), auc(p, &pos), auc(p, &pos100), topdec(p, &pos), r2(p, &tt));
    };
    // single cheap features
    report("-|eval|", &te.iter().map(|r| -r.eval.abs()).collect::<Vec<_>>());
    report("pieces", &te.iter().map(|r| r.pieces).collect::<Vec<_>>());
    report("en-prise stm+opp", &te.iter().map(|r| r.sep + r.oep).collect::<Vec<_>>());
    report("|material - eval|", &te.iter().map(|r| (r.mat * ms - r.eval).abs()).collect::<Vec<_>>());
    // cheap cells
    let cell = |r: &Row| -> usize {
        let e = r.eval.abs();
        let eb = [50.0, 100.0, 200.0, 350.0, 600.0, 1000.0, 2000.0].iter().filter(|&&x| e >= x).count();
        let pb = ((r.pieces as usize).saturating_sub(2) * 4 / 31).min(3);
        let s = (r.sep as usize).min(2);
        let o = (r.oep as usize).min(2);
        let g = (r.mat * ms - r.eval).abs();
        let gb = [50.0, 150.0, 300.0, 600.0].iter().filter(|&&x| g >= x).count();
        let c = r.chk as usize;
        ((((eb * 4 + pb) * 3 + s) * 3 + o) * 5 + gb) * 2 + c
    };
    let ncell = 8 * 4 * 3 * 3 * 5 * 2;
    let mut cs = vec![0.0; ncell]; let mut cn = vec![0.0; ncell];
    let gm = tr.iter().map(|r| r.t).sum::<f64>() / tr.len() as f64;
    for r in tr { let c = cell(r); cs[c] += r.t; cn[c] += 1.0; }
    let cellpred = |r: &Row| { let c = cell(r); (cs[c] + 20.0 * gm) / (cn[c] + 20.0) };
    let pc: Vec<f64> = te.iter().map(cellpred).collect();
    report("cheap cells (6 feats)", &pc);
    // additive control: ridge on one-hot bins of the same cheap features (24 pieces bins max)
    let addf = |r: &Row| -> Vec<f64> {
        let mut f = vec![0.0; 1 + 8 + 16 + 4 + 4 + 5 + 1];
        f[0] = 1.0;
        let e = r.eval.abs();
        f[1 + [50.0, 100.0, 200.0, 350.0, 600.0, 1000.0, 2000.0].iter().filter(|&&x| e >= x).count()] = 1.0;
        f[9 + ((r.pieces as usize).saturating_sub(2) / 2).min(15)] = 1.0;
        f[25 + (r.sep as usize).min(3)] = 1.0;
        f[29 + (r.oep as usize).min(3)] = 1.0;
        let g = (r.mat * ms - r.eval).abs();
        f[33 + [50.0, 150.0, 300.0, 600.0].iter().filter(|&&x| g >= x).count()] = 1.0;
        f[38] = r.chk;
        f
    };
    let pa: Vec<f64> = {
        let d = 39;
        let (mut a, mut y) = (vec![0.0; d * d], vec![0.0; d]);
        for r in tr { let f = addf(r); for i in 0..d { if f[i] != 0.0 { y[i] += f[i] * r.t; for j in 0..d { a[i * d + j] += f[i] * f[j]; } } } }
        let w = solve(a, y, d, 1.0);
        te.iter().map(|r| addf(r).iter().zip(&w).map(|(a, b)| a * b).sum()).collect()
    };
    report("cheap additive (6 feats)", &pa);
    let blockdiff = |p: &[f64], q: &[f64], what: &str| {
        let nb = 20; let bl = p.len() / nb;
        let v: Vec<f64> = (0..nb).map(|b| { let r = b * bl..(b + 1) * bl; auc(&p[r.clone()], &pos[r.clone()]) - auc(&q[r.clone()], &pos[r]) }).collect();
        let m = v.iter().sum::<f64>() / nb as f64;
        let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (nb - 1) as f64).sqrt();
        println!("   AUC_large diff {what}: {:+.4} +- {:.4}", m, 1.96 * sd / (nb as f64).sqrt());
    };
    // head ridge readouts per bucket
    let feats_head = |r: &Row, which: u8| -> Vec<f64> {
        let mut f = vec![1.0];
        match which {
            0 => f.extend_from_slice(&r.h[H1..]),            // sq(z2)
            1 => f.extend_from_slice(&r.h),                  // sq(z1)+sq(z2)
            _ => {                                            // head + cheap
                f.extend_from_slice(&r.h);
                let e = r.eval.abs() / 400.0;
                f.extend_from_slice(&[e, e * e, r.sep.min(3.0), r.oep.min(3.0), ((r.mat * ms - r.eval).abs() / 400.0).min(5.0), r.chk, r.pieces / 32.0]);
            }
        }
        f
    };
    for (which, name) in [(0u8, "head ridge sq(z2) [33/bucket]"), (1, "head ridge sq(z1,z2) [65/bucket]"), (2, "head+cheap ridge [72/bucket]")] {
        let d = feats_head(&tr[0], which).len();
        let mut ws = Vec::new();
        for b in 0..8 {
            let mut a = vec![0.0; d * d]; let mut y = vec![0.0; d];
            let mut cnt = 0;
            for r in tr.iter().filter(|r| r.bucket == b) {
                let f = feats_head(r, which);
                for i in 0..d { y[i] += f[i] * r.t; for j in 0..d { a[i * d + j] += f[i] * f[j]; } }
                cnt += 1;
            }
            ws.push(if cnt > 100 { solve(a, y, d, 1.0) } else { let mut w = vec![0.0; d]; w[0] = gm; w });
        }
        let p: Vec<f64> = te.iter().map(|r| { let f = feats_head(r, which); f.iter().zip(&ws[r.bucket]).map(|(a, b)| a * b).sum() }).collect();
        report(name, &p);
        blockdiff(&p, &pa, "vs additive");
        blockdiff(&p, &pc, "vs 6-feature cells");
        if which == 1 {
            // combined: cells x head quintile like the Nov study
            let mut sorted = p.clone(); sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let _ = sorted;
            // dump weights for engine use
            let mut out = String::new();
            for b in 0..8 { out.push_str(&format!("{:?}\n", ws[b].iter().map(|x| (*x as f32)).collect::<Vec<_>>())); }
            std::fs::write(format!("{}.w{}.txt", args[1], which), out).unwrap();
        }
    }

    // spec's 3-feature cheap cells: |eval|, en-prise count, material gap
    let cell3 = |r: &Row| -> usize {
        let e = r.eval.abs();
        let eb = [50.0, 100.0, 200.0, 350.0, 600.0, 1000.0, 2000.0].iter().filter(|&&x| e >= x).count();
        let s = ((r.sep + r.oep) as usize).min(3);
        let g = (r.mat * ms - r.eval).abs();
        let gb = [50.0, 150.0, 300.0, 600.0].iter().filter(|&&x| g >= x).count();
        (eb * 4 + s) * 5 + gb
    };
    let mut cs3 = vec![0.0; 160]; let mut cn3 = vec![0.0; 160];
    for r in tr { let c = cell3(r); cs3[c] += r.t; cn3[c] += 1.0; }
    let pc3: Vec<f64> = te.iter().map(|r| { let c = cell3(r); (cs3[c] + 20.0 * gm) / (cn3[c] + 20.0) }).collect();
    report("cheap cells (spec 3 feats)", &pc3);
    // MLP readout: inputs sq(z1), sq(z2) (+ cheap), hidden NH relu, per-bucket output bias; Adam, squared loss on t.
    let feat_mlp = |r: &Row, cheap: bool| -> Vec<f32> {
        let mut f: Vec<f32> = r.h.iter().map(|&x| x as f32).collect();
        if cheap {
            let e = (r.eval.abs() / 400.0) as f32;
            f.extend_from_slice(&[e.min(5.0), r.sep.min(3.0) as f32, r.oep.min(3.0) as f32, (((r.mat * ms - r.eval).abs() / 400.0).min(5.0)) as f32, r.chk as f32, (r.pieces / 32.0) as f32]);
        }
        let mut b = vec![0.0f32; 8]; b[r.bucket] = 1.0; f.extend_from_slice(&b);
        f
    };
    for cheap in [false, true] {
        const NH: usize = 32;
        let xtr: Vec<Vec<f32>> = tr.iter().map(|r| feat_mlp(r, cheap)).collect();
        let d = xtr[0].len();
        let mut seed = 12345u64;
        let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; ((seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5) as f32 };
        let mut w1: Vec<f32> = (0..NH * d).map(|_| rnd() * 2.0 * (3.0 / d as f32).sqrt()).collect();
        let mut b1 = vec![0.0f32; NH];
        let mut w2: Vec<f32> = (0..NH).map(|_| rnd() * 0.02).collect();
        let mut b2 = gm as f32;
        let np = NH * d + NH + NH + 1;
        let (mut m, mut vv) = (vec![0.0f32; np], vec![0.0f32; np]);
        let mut order: Vec<usize> = (0..xtr.len()).collect();
        let bs = 256; let epochs = 6; let mut step = 0;
        let total = epochs * (xtr.len() / bs);
        for _ep in 0..epochs {
            for i in (1..order.len()).rev() { let j = ((rnd() + 0.5) * (i + 1) as f32) as usize % (i + 1); order.swap(i, j); }
            for chunk in order.chunks_exact(bs) {
                let mut g = vec![0.0f32; np];
                for &i in chunk {
                    let x = &xtr[i];
                    let mut h = [0.0f32; NH];
                    for k in 0..NH { let mut z = b1[k]; let w = &w1[k * d..(k + 1) * d]; for j in 0..d { z += w[j] * x[j]; } h[k] = z.max(0.0); }
                    let mut y = b2; for k in 0..NH { y += w2[k] * h[k]; }
                    let e = 2.0 * (y - tr[i].t as f32) / bs as f32;
                    for k in 0..NH {
                        g[NH * d + NH + k] += e * h[k];
                        if h[k] > 0.0 { let gk = e * w2[k]; g[NH * d + k] += gk; let gw = &mut g[k * d..(k + 1) * d]; for j in 0..d { gw[j] += gk * x[j]; } }
                    }
                    g[np - 1] += e;
                }
                step += 1;
                let lr = 1e-3 * (1.0 - step as f32 / total as f32).max(0.01);
                let (be1, be2) = (0.9f32, 0.999f32);
                let c1 = 1.0 - be1.powi(step as i32); let c2 = 1.0 - be2.powi(step as i32);
                let mut upd = |p: &mut f32, k: usize| { m[k] = be1 * m[k] + (1.0 - be1) * g[k]; vv[k] = be2 * vv[k] + (1.0 - be2) * g[k] * g[k]; *p -= lr * (m[k] / c1) / ((vv[k] / c2).sqrt() + 1e-8); };
                for k in 0..NH * d { upd(&mut w1[k], k); }
                for k in 0..NH { upd(&mut b1[k], NH * d + k); }
                for k in 0..NH { upd(&mut w2[k], NH * d + NH + k); }
                upd(&mut b2, np - 1);
            }
        }
        let p: Vec<f64> = te.iter().map(|r| {
            let x = feat_mlp(r, cheap);
            let mut y = b2;
            for k in 0..NH { let mut z = b1[k]; for j in 0..d { z += w1[k * d + j] * x[j]; } y += w2[k] * z.max(0.0); }
            y as f64
        }).collect();
        report(if cheap { "MLP32 head+cheap" } else { "MLP32 head only" }, &p);
        // paired AUC difference vs cheap cells (6 feats), 20 contiguous blocks
        let nb = 20; let bl = te.len() / nb; let mut diffs = Vec::new();
        for b in 0..nb {
            let r = b * bl..(b + 1) * bl;
            diffs.push(auc(&p[r.clone()], &pos[r.clone()]) - auc(&pc[r.clone()], &pos[r]));
        }
        let mean = diffs.iter().sum::<f64>() / nb as f64;
        let sd = (diffs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (nb - 1) as f64).sqrt();
        println!("   AUC_large diff vs cheap6 cells: {:+.4} +- {:.4} (95%, 20 game blocks)", mean, 1.96 * sd / (nb as f64).sqrt());
    }
}
