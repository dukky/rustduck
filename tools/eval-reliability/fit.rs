// fit <depth> <train files,...> -- <val files,...> [model names]
// Columns: 0 idx, 1 e, 2..11 cheap(hu nu ht nt mat npm imb r7u r7t nmoves), 12 bucket, 13 hmc, 14 lin, 15 hout,
// 16..23 scores d1..d8, 24..55 a1, 56..87 a2
use std::io::{BufRead, BufReader};
struct Row { c: Vec<f64> }
fn load(files: &[String]) -> Vec<Row> {
    let mut v = Vec::new();
    for f in files {
        for l in BufReader::new(std::fs::File::open(f).unwrap()).lines().map_while(Result::ok) {
            let c: Vec<f64> = l.split('\t').map(|x| x.parse::<f64>().unwrap()).collect();
            if c.len() < 88 { continue; }
            v.push(Row { c });
        }
    }
    v
}
fn target(r: &Row, d: usize) -> Option<f64> {
    let s = r.c[15 + d];
    if s.abs() > 3000.0 || r.c[1].abs() > 3000.0 { return None; }
    let mode = std::env::var("TGT").unwrap_or_default();
    let e = r.c[1];
    let v = match mode.as_str() {
        "over" => (e - s).max(0.0),
        "under" => (s - e).max(0.0),
        "res" => { let s1 = r.c[16]; if s1.abs() > 3000.0 { return None; } (s - s1).abs() }
        _ => (s - e).abs(),
    };
    Some(v.min(1000.0))
}
fn feats(r: &Row, m: &str) -> Vec<f64> {
    let c = &r.c;
    let e = c[1].abs();
    let mut f = vec![1.0];
    let cheap = |f: &mut Vec<f64>| {
        f.push(e / 100.0); f.push((e / 100.0).powi(2));
        for k in 2..12 { f.push(if k == 6 { c[k].abs() / 100.0 } else if k == 2 || k == 4 || k == 7 { c[k] / 100.0 } else { c[k] }); }
        f.push((2.0 * c[1] - c[6]).abs() / 100.0);
        f.push((c[3] > 0.0 && c[5] > 0.0) as i32 as f64);
        f.push((c[3] > 1.0) as i32 as f64);
    };
    let bucket = |f: &mut Vec<f64>| { for b in 1..8 { f.push((c[12] as usize == b) as i32 as f64); } };
    match m {
        "abs" => { f.push(e / 100.0); f.push((e / 100.0).powi(2)); }
        "cheap" => { cheap(&mut f); bucket(&mut f); }
        "cheapnm" => { cheap(&mut f); f.remove(12); bucket(&mut f); }
        "head" => { f.push(e / 100.0); f.push((e / 100.0).powi(2)); f.push(c[14].abs()); f.push(c[15].abs()); for k in 24..88 { f.push(c[k]); } bucket(&mut f); }
        "head2" => { for k in 56..88 { f.push(c[k]); } }
        "head1" => { for k in 24..56 { f.push(c[k]); } }
        "headE" => { f.push(e / 100.0); f.push((e / 100.0).powi(2)); for k in 24..88 { f.push(c[k]); } bucket(&mut f); }
        "headraw" => { for k in 24..88 { f.push(c[k]); } }
        "both" => { cheap(&mut f); f.push(c[14].abs()); f.push(c[15].abs()); for k in 24..88 { f.push(c[k]); } bucket(&mut f); }
        _ => panic!("model"),
    }
    f
}
fn solve(a: &mut Vec<Vec<f64>>, b: &mut Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        let mut p = i; for r in i+1..n { if a[r][i].abs() > a[p][i].abs() { p = r; } }
        a.swap(i, p); b.swap(i, p);
        for r in i+1..n { let f = a[r][i] / a[i][i]; for k in i..n { a[r][k] -= f * a[i][k]; } b[r] -= f * b[i]; }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() { let mut s = b[i]; for k in i+1..n { s -= a[i][k] * x[k]; } x[i] = s / a[i][i]; }
    x
}
fn ranks(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|&a, &b| v[a].partial_cmp(&v[b]).unwrap());
    let mut r = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() { let mut j = i; while j + 1 < idx.len() && v[idx[j+1]] == v[idx[i]] { j += 1; } let avg = (i + j) as f64 / 2.0; for k in i..=j { r[idx[k]] = avg; } i = j + 1; }
    r
}
fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64; let ma = a.iter().sum::<f64>() / n; let mb = b.iter().sum::<f64>() / n;
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for i in 0..a.len() { let x = a[i]-ma; let y = b[i]-mb; sab += x*y; saa += x*x; sbb += y*y; }
    sab / (saa * sbb).sqrt()
}
fn auc(pred: &[f64], lab: &[bool]) -> f64 {
    let r = ranks(pred); let np = lab.iter().filter(|&&x| x).count() as f64; let nn = lab.len() as f64 - np;
    let s: f64 = r.iter().zip(lab).filter(|(_, &l)| l).map(|(x, _)| x + 1.0).sum();
    (s - np * (np + 1.0) / 2.0) / (np * nn)
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d: usize = a[0].parse().unwrap();
    let sep = a.iter().position(|x| x == "--").unwrap();
    let tr = load(&a[1..sep].to_vec());
    let rest = &a[sep+1..];
    let sep2 = rest.iter().position(|x| x == "--").unwrap_or(rest.len());
    let va_files = rest[..sep2].to_vec();
    let models: Vec<String> = if sep2 < rest.len() { rest[sep2+1..].to_vec() } else { vec!["abs".into(), "cheap".into(), "head".into(), "both".into()] };
    let lambda = 1e-3;
    let tr: Vec<(&Row, f64)> = tr.iter().filter_map(|r| target(r, d).map(|t| (r, t))).collect();
    let mut sets: Vec<(String, Vec<(Row, f64)>)> = Vec::new();
    for f in &va_files { let v = load(&[f.clone()]); sets.push((f.clone(), v.into_iter().filter_map(|r| { let t = target(&r, d)?; Some((r, t)) }).collect())); }
    eprintln!("depth {} train {} rows", d, tr.len());
    for m in &models {
        let nf = feats(tr[0].0, m).len();
        let mut xtx = vec![vec![0.0; nf]; nf]; let mut xty = vec![0.0; nf];
        for (r, t) in &tr { let f = feats(r, m); let y = (1.0 + t).ln(); for i in 0..nf { xty[i] += f[i]*y; for k in 0..nf { xtx[i][k] += f[i]*f[k]; } } }
        let n = tr.len() as f64; for i in 0..nf { for k in 0..nf { xtx[i][k] /= n; } xty[i] /= n; if i > 0 { xtx[i][i] += lambda; } }
        let w = solve(&mut xtx, &mut xty);
        if m != "abs" { let ws: Vec<String> = w.iter().map(|x| format!("{:.4}", x)).collect(); std::fs::write(format!("w-{}-d{}.txt", m, d), ws.join(" ")).unwrap(); }
        for (name, v) in &sets {
            let pred: Vec<f64> = v.iter().map(|(r, _)| feats(r, m).iter().zip(&w).map(|(a, b)| a*b).sum()).collect();
            let y: Vec<f64> = v.iter().map(|(_, t)| *t).collect();
            let sp = pearson(&ranks(&pred), &ranks(&y));
            { let mut ps = pred.clone(); ps.sort_by(|a, b| a.partial_cmp(b).unwrap()); let n = ps.len(); let m = ps.iter().sum::<f64>() / n as f64; let sd = (ps.iter().map(|x| (x-m)*(x-m)).sum::<f64>() / n as f64).sqrt();
              eprintln!("  pred {:?} {}: mean {:.3} sd {:.3} p1 {:.3} p5 {:.3} p50 {:.3} p95 {:.3} p99 {:.3}", "", name, m, sd, ps[n/100], ps[n/20], ps[n/2], ps[n*95/100], ps[n*99/100]); }
            let mut ys = y.clone(); ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let q80 = ys[ys.len() * 8 / 10]; let q95 = ys[ys.len() * 95 / 100];
            let a80 = auc(&pred, &y.iter().map(|&x| x > q80).collect::<Vec<_>>());
            let a95 = auc(&pred, &y.iter().map(|&x| x > q95).collect::<Vec<_>>());
            // bootstrap-free SE of Spearman ~ (1-rho^2)/sqrt(n-3)
            println!("d{} {:8} {:30} n={:6} spearman={:.4}±{:.4} auc80(>{})={:.4} auc95(>{})={:.4}", d, m, name, v.len(), sp, 1.96*(1.0-sp*sp)/((v.len() as f64)-3.0).sqrt(), q80, a80, q95, a95);
        }
    }
}
