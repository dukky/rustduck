// Build: rustc --edition 2021 -O fit2.rs. ideas-a1 engine-unit fit: cp-target predictors from in-search features, RFP-style pruning simulation,
// and Rust const export. Usage: fit2 <val.f32>
use std::io::Read;
const NC: usize = 75;
const NH: usize = 64;
fn ranks(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|&a, &b| v[a].partial_cmp(&v[b]).unwrap());
    let mut r = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() { let mut j = i; while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] { j += 1; } for k in i..=j { r[idx[k]] = (i + j) as f64 / 2.0; } i = j + 1; }
    r
}
fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64; let ma = a.iter().sum::<f64>() / n; let mb = b.iter().sum::<f64>() / n;
    let (mut c, mut va, mut vb) = (0.0, 0.0, 0.0);
    for i in 0..a.len() { let x = a[i] - ma; let y = b[i] - mb; c += x * y; va += x * x; vb += y * y; }
    c / (va * vb).sqrt()
}
fn spearman(a: &[f64], b: &[f64]) -> f64 { pearson(&ranks(a), &ranks(b)) }
fn auc(score: &[f64], pos: &[bool]) -> f64 {
    let r = ranks(score); let np = pos.iter().filter(|&&p| p).count() as f64; let nn = pos.len() as f64 - np;
    let sr: f64 = r.iter().zip(pos).filter(|(_, &p)| p).map(|(x, _)| x + 1.0).sum();
    (sr - np * (np + 1.0) / 2.0) / (np * nn)
}
fn solve(mut a: Vec<f64>, mut b: Vec<f64>, n: usize, lambda: f64) -> Vec<f64> {
    for i in 0..n { a[i * n + i] += lambda; }
    for j in 0..n { let mut s = a[j * n + j]; for k in 0..j { s -= a[j * n + k] * a[j * n + k]; } let d = s.max(1e-12).sqrt(); a[j * n + j] = d;
        for i in j + 1..n { let mut s = a[i * n + j]; for k in 0..j { s -= a[i * n + k] * a[j * n + k]; } a[i * n + j] = s / d; } }
    for i in 0..n { let mut s = b[i]; for k in 0..i { s -= a[i * n + k] * b[k]; } b[i] = s / a[i * n + i]; }
    for i in (0..n).rev() { let mut s = b[i]; for k in i + 1..n { s -= a[k * n + i] * b[k]; } b[i] = s / a[i * n + i]; }
    b
}
struct Row { e: f64, l: f64, pieces: usize, bucket: usize, hs: usize, ho: usize, h: Vec<f64> }
fn ebin(e: f64) -> usize { [25.0, 50.0, 100.0, 175.0, 300.0, 500.0, 1000.0].iter().filter(|&&x| e.abs() >= x).count() }
fn cell(r: &Row) -> usize { ((ebin(r.e) * 4 + ((r.pieces.saturating_sub(2)) * 4 / 31).min(3)) * 3 + r.hs.min(2)) * 3 + r.ho.min(2) }
fn hfeat(r: &Row) -> Vec<f64> { let mut f = vec![1.0]; f.extend_from_slice(&r.h); let a = r.e.abs() / 200.0; f.push(a.min(10.0)); f.push(a.min(10.0).powi(2)); f }
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut buf = Vec::new(); std::fs::File::open(&args[1]).unwrap().read_to_end(&mut buf).unwrap();
    let v: Vec<f32> = buf.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let n = v.len() / NC;
    let mut rows = Vec::new();
    for i in 0..n {
        let r = &v[i * NC..(i + 1) * NC];
        if r[8] != 0.0 { continue; } // in check: no static eval in search
        rows.push(Row { l: r[0] as f64 / 2.0, e: r[1] as f64 / 2.0, pieces: r[3] as usize, bucket: r[4] as usize, hs: r[9] as usize, ho: r[10] as usize,
            h: r[11..11 + NH].iter().map(|&x| x as f64).collect() });
    }
    let half = rows.len() / 2; let (tr, te) = rows.split_at(half);
    let err = |r: &Row| (r.l - r.e).abs().min(400.0);
    let down = |r: &Row| (r.e - r.l).clamp(0.0, 400.0);
    let up = |r: &Row| (r.l - r.e).clamp(0.0, 400.0);
    // cheap cells
    let nc = 8 * 4 * 3 * 3; let gm = tr.iter().map(err).sum::<f64>() / tr.len() as f64;
    let (mut cs, mut cn) = (vec![0.0; nc], vec![0.0; nc]);
    for r in tr { cs[cell(r)] += err(r); cn[cell(r)] += 1.0; }
    let ctab: Vec<f64> = (0..nc).map(|c| (cs[c] + 50.0 * gm) / (cn[c] + 50.0)).collect();
    // head ridge per bucket
    let d = hfeat(&tr[0]).len();
    let mut ws = Vec::new();
    for b in 0..8 {
        let (mut a, mut y) = (vec![0.0; d * d], vec![0.0; d]);
        for r in tr.iter().filter(|r| r.bucket == b) { let f = hfeat(r); for i in 0..d { y[i] += f[i] * err(r); for j in 0..d { a[i * d + j] += f[i] * f[j]; } } }
        ws.push(solve(a, y, d, 1.0));
    }
    let ph = |r: &Row| -> f64 { hfeat(r).iter().zip(&ws[r.bucket]).map(|(a, b)| a * b).sum::<f64>().max(5.0) };
    let pc = |r: &Row| ctab[cell(r)];
    let preds: Vec<(&str, Vec<f64>)> = vec![("const", te.iter().map(|_| 1.0).collect()), ("|eval|", te.iter().map(|r| r.e.abs()).collect()),
        ("cheap cells", te.iter().map(pc).collect()), ("head ridge", te.iter().map(ph).collect())];
    let te_err: Vec<f64> = te.iter().map(err).collect();
    let te_down: Vec<f64> = te.iter().map(down).collect();
    let te_up: Vec<f64> = te.iter().map(up).collect();
    println!("test rows {} mean err {:.1} cp (engine cp), P(err>50) {:.3}", te.len(), te_err.iter().sum::<f64>() / te.len() as f64,
        te_err.iter().filter(|&&x| x > 50.0).count() as f64 / te.len() as f64);
    for (name, p) in &preds {
        if *name == "const" { continue; }
        let pos: Vec<bool> = te_err.iter().map(|&x| x > 50.0).collect();
        let pd: Vec<bool> = te_down.iter().map(|&x| x > 50.0).collect();
        println!("{:<12} spearman err {:+.3} down {:+.3} up {:+.3}  AUC err>50 {:.3}  AUC down>50 {:.3}", name, spearman(p, &te_err), spearman(p, &te_down), spearman(p, &te_up), auc(p, &pos), auc(p, &pd));
    }
    // RFP simulation: wrong-prune mass E[max(0, down - m*s)] at E[s] = 1, s = clamp((u/med)^k, .5, 2) renormalised.
    println!("RFP sim: relative wrong-prune mass (1.00 = fixed margin), same mean margin; near-equal subset |e|<300 in brackets");
    for (name, p) in &preds {
        if *name == "const" { continue; }
        let mut srt = p.clone(); srt.sort_by(|a, b| a.partial_cmp(b).unwrap()); let med = srt[srt.len() / 2];
        let mut line = format!("{:<12}", name);
        for k in [0.5, 1.0] {
            for m in [60.0, 120.0, 240.0] {
                let s: Vec<f64> = p.iter().map(|&u| (u / med).powf(k).clamp(0.5, 2.0)).collect();
                let ms = s.iter().sum::<f64>() / s.len() as f64;
                let (mut base, mut sc, mut bn, mut sn) = (0.0, 0.0, 0.0, 0.0);
                for i in 0..te.len() { let w = (te_down[i] - m).max(0.0); let x = (te_down[i] - m * s[i] / ms).max(0.0); base += w; sc += x;
                    if te[i].e.abs() < 300.0 { bn += w; sn += x; } }
                line.push_str(&format!("  k{k} m{m}: {:.3} [{:.3}]", sc / base, sn / bn));
            }
        }
        println!("{line}");
    }
    // export
    let mut out = String::from("// generated by fit2 (ideas-a1) from val-g19 first half; engine cp\n");
    let mut srt: Vec<f64> = te.iter().map(ph).collect(); srt.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out.push_str(&format!("pub(crate) const UNC_HEAD_MEDIAN: f32 = {:.3};\n", srt[srt.len() / 2]));
    let mut srt: Vec<f64> = te.iter().map(pc).collect(); srt.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out.push_str(&format!("pub(crate) const UNC_CHEAP_MEDIAN: f32 = {:.3};\n", srt[srt.len() / 2]));
    out.push_str(&format!("pub(crate) const UNC_HEAD_W: [[f32; {}]; 8] = [\n", d));
    for b in 0..8 { out.push_str(&format!("    {:?},\n", ws[b].iter().map(|&x| x as f32).collect::<Vec<_>>())); }
    out.push_str("];\n");
    out.push_str(&format!("pub(crate) const UNC_CHEAP: [f32; {}] = {:?};\n", nc, ctab.iter().map(|&x| (x * 10.0).round() as f32 / 10.0).collect::<Vec<_>>()));
    std::fs::write("unc_weights.rs", out).unwrap();
}
