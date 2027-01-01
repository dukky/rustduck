//! Reviewer's scratch check (not committed): prices by the sieve's formula against what really happens.
use super::*;
use std::collections::HashMap;
fn key(id: usize) -> usize {
    let (x, y) = found::unpair(id / 3);
    let (m, n) = (x / 64, y / 64);
    let df = (y % 8).abs_diff(x % 8);
    let dr = (y % 64 / 8 + 7) - x % 64 / 8;
    (((m * 12 + n) * 8 + df) * 15 + dr) * 3 + id % 3
}
fn solve(a: &[f64], b: &[f64], n: usize) -> Vec<f64> {
    let mut l = a.to_vec();
    for i in 0..n { for j in 0..=i {
        let mut s = l[i * n + j];
        for k in 0..j { s -= l[i * n + k] * l[j * n + k]; }
        l[i * n + j] = if i == j { s.max(1e-30).sqrt() } else { s / l[j * n + j] };
    } }
    let mut x = b.to_vec();
    for i in 0..n { for k in 0..i { x[i] -= l[i * n + k] * x[k]; } x[i] /= l[i * n + i]; }
    for i in (0..n).rev() { for k in i + 1..n { x[i] -= l[k * n + i] * x[k]; } x[i] /= l[i * n + i]; }
    x
}
pub fn cmd(a: &[String]) {
    let kl = KingLayout::by_name("kb8m");
    let (p, sh) = load_net(Path::new(&a[0]), 8, kl.kb());
    let h = sh.h;
    let raw = std::fs::read(&a[1]).unwrap();
    let stride: usize = a[2].parse().unwrap();
    let groups: Vec<usize> = std::fs::read_to_string(&a[3]).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let gi: HashMap<usize, usize> = groups.iter().enumerate().map(|(i, &g)| (g, i)).collect();
    let recs: Vec<(usize, Rec)> = raw.chunks_exact(32).enumerate().step_by(stride).map(|(i, r)| (i / 4096 % 2, r.try_into().unwrap())).collect();
    let n = recs.len();
    println!("{n} positions, h {h}"); discover::review_slopes(&p, sh, kl, &recs.iter().step_by(200).map(|r| r.1).collect::<Vec<_>>()); if a.len() > 6 { return; }
    let yof = |acc: &[f32], b: usize| { let mut s = [0.0; HS]; head_fwd_acc(&p, sh, b, acc, None, &mut s, &[]) };
    // Slopes by central differences of the net itself: independent of discover.rs.
    struct P { acc: Vec<f32>, j: Vec<f32>, b: usize, t: f32, y: f32, half: usize, ids: [Vec<(u32, u8)>; 2], all: [Vec<u32>; 2], mat: u64, men: usize }
    let th = 2;
    let net = discover::Net { w1t: discover::w1ts(&p, sh), p: &p, sh, kl };
    let ps: Vec<P> = std::thread::scope(|sc| {
        let hs: Vec<_> = recs.chunks(n.div_ceil(th)).map(|rs| { let (p, gi, net) = (&p, &gi, &net); sc.spawn(move || rs.iter().map(|(half, r)| {
            let s = decode(r, 0.5, 8, false, kl);
            let mut acc = vec![0.0; 2 * h];
            let y = forward(p, sh, &s, &mut acc);
            let mut j = vec![0.0; 2 * h];
            net.slopes(r, &mut acc.clone(), &mut j);
            let bb = [hot::seen(r, 0), hot::seen(r, 1)];
            let mut ids = [vec![], vec![]]; let mut all = [vec![], vec![]];
            for side in 0..2 {
                let mut c: HashMap<u32, u8> = HashMap::new();
                found::each(&bb[side], 1, &[], 1, 0, |id| { all[side].push(key(id) as u32); if let Some(&g) = gi.get(&key(id)) { *c.entry(g as u32).or_default() += 1 } });
                ids[side] = c.into_iter().collect();
            }
            let mat = bb[0].iter().flatten().fold(0u64, |a, b| a * 11 + b.count_ones() as u64);
            P { acc, j, b: s.bucket, t: s.target, y, half: *half, ids, all, mat, men: s.n }
        }).collect::<Vec<_>>()) }).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let gc = |x: &P| { let q = sigmoid(x.y); (2.0 * (q - x.t) * q * (1.0 - q), 2.0 * (q * (1.0 - q)).powi(2)) };
    println!("loss {:.6}", ps.iter().map(|x| ((sigmoid(x.y) - x.t) as f64).powi(2)).sum::<f64>() / n as f64);
    let mut m = vec![0.0f64; h * h];
    for x in &ps { let c = gc(x).1; for s in 0..2 { let j = &x.j[s * h..][..h]; for i in 0..h { let v = (c * j[i]) as f64; if v != 0.0 { for k in 0..h { m[i * h + k] += v * j[k] as f64; } } } } }
    m.iter_mut().for_each(|v| *v /= 2.0 * n as f64);
    let mean = (0..h).map(|i| m[i * h + i]).sum::<f64>() / h as f64;
    println!("ridge {:.3e} (theirs 1.110e-3)", 0.3 * mean);
    let mr = { let mut r = m.clone(); (0..h).for_each(|i| r[i * h + i] += 0.3 * mean); r };
    // Curvature of every group's cases against the mean (trace of c J J').
    let tr = |x: &P, s: usize| { let j = &x.j[s * h..][..h]; gc(x).1 as f64 * j.iter().map(|v| (v * v) as f64).sum::<f64>() };
    let mut k: HashMap<u32, (f64, f64)> = HashMap::new();
    for x in &ps { for s in 0..2 { let t = tr(x, s); for &g in &x.all[s] { let e = k.entry(g).or_default(); e.0 += 1.0; e.1 += t; } } }
    let mut o = String::new();
    for (g, (c, t)) in &k { o += &format!("{g}\t{c}\t{:.4}\n", t / c / (mean * h as f64)); }
    std::fs::write(&a[4], o).unwrap();
    let mut bym = [(0.0f64, 0.0f64); 33];
    for x in &ps { for s in 0..2 { bym[x.men].0 += 1.0; bym[x.men].1 += tr(x, s); } }
    for c in (4..=32).step_by(4) { let (q, t) = (0..4).map(|i| bym[c - i]).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1)); println!("men {}-{}: {q} cases, curvature against the mean {:.3}", c - 3, c, t / q / (mean * h as f64)); }
    // Offsets by (men, side, half) and by (material of both sides, side, half).
    let mut out = String::from("group\tcases\tpred_shared\tactual_shared\tpred_own\tactual_own\tcross\tcross_mat\n");
    let mut off: HashMap<(usize, usize, usize), (f64, Vec<f64>)> = HashMap::new();
    let mut ofm: HashMap<(u64, usize, usize), (f64, Vec<f64>)> = HashMap::new();
    for x in &ps { let g = gc(x).0; for s in 0..2 {
        for e in [off.entry(((x.men - 1) / 2, s, x.half)).or_insert((0.0, vec![0.0; h])), ofm.entry((x.mat, s, x.half)).or_insert((0.0, vec![0.0; h]))] {
            e.0 += 1.0; for i in 0..h { e.1[i] += (g * x.j[s * h + i]) as f64; } } } }
    // One shared row for each listed group (x = how many of its facts hold): step from half 0, judged on half 1 by the net itself.
    for (gix, g) in groups.iter().enumerate() {
        let mut gs = [vec![0.0f64; h], vec![0.0f64; h]]; let mut gm = gs.clone(); let mut nn = [0.0f64; 2]; let mut own = vec![0.0f64; h * h];
        let cs: Vec<(usize, usize, f64)> = ps.iter().enumerate().flat_map(|(i, x)| (0..2).filter_map(move |s| x.ids[s].iter().find(|v| v.0 as usize == gix).map(|v| (i, s, v.1 as f64)))).collect();
        for &(i, s, c) in &cs { let x = &ps[i]; let (gr, cu) = gc(x); nn[x.half] += c * c;
            let o = &off[&((x.men - 1) / 2, s, x.half)]; let om = &ofm[&(x.mat, s, x.half)];
            for d in 0..h { let v = (gr * x.j[s * h + d]) as f64; gs[x.half][d] += c * (v - o.1[d] / o.0); if om.0 > 1.0 { gm[x.half][d] += c * (v - om.1[d] / om.0) * om.0 / (om.0 - 1.0); }
                if x.half == 0 { let w = c * c * (cu * x.j[s * h + d]) as f64; for e in 0..=d { own[d * h + e] += w * x.j[s * h + e] as f64; } } } }
        for d in 0..h { for e in 0..d { own[e * h + d] = own[d * h + e]; } own[d * h + d] += 0.3 * mean * nn[0]; }
        let mut line = format!("{g}\t{}", cs.len());
        for w in 0..2 {
            let mat = if w == 0 { mr.iter().map(|v| v * nn[0]).collect::<Vec<_>>() } else { own.clone() };
            let dl: Vec<f64> = solve(&mat, &gs[0], h).iter().map(|v| -v).collect();
            // Expected on half 1 by the formula's own quadratic, and what the net's loss does.
            let q: f64 = (0..h).map(|a| (0..h).map(|b| dl[a] * m[a * h + b] * dl[b]).sum::<f64>()).sum();
            let pred = -(gs[1].iter().zip(&dl).map(|(a, b)| a * b).sum::<f64>() + 0.5 * nn[1] * q);
            let mut by: HashMap<usize, [f64; 2]> = HashMap::new();
            for &(i, s, c) in &cs { if ps[i].half == 1 { by.entry(i).or_default()[s] = c; } }
            let mut act = 0.0;
            for (i, c) in by { let x = &ps[i]; let mut acc = x.acc.clone(); for s in 0..2 { for d in 0..h { acc[s * h + d] += (c[s] * dl[d]) as f32; } }
                act += ((sigmoid(x.y) - x.t) as f64).powi(2) - ((sigmoid(yof(&acc, x.b)) - x.t) as f64).powi(2); }
            line += &format!("\t{pred:.4}\t{act:.4}");
        }
        let cr = |z: &[Vec<f64>; 2]| 2.0 * z[0].iter().zip(&solve(&mr, &z[1], h)).map(|(a, b)| a * b).sum::<f64>() / (nn[0] + nn[1]);
        out += &format!("{line}\t{:.4}\t{:.4}\n", cr(&gs), cr(&gm));
    }
    std::fs::write(&a[5], out).unwrap();
}
