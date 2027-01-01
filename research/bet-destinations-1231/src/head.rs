//! The shipped net's own small layers, trained on with the counts as further inputs of the first one; the big layer below stays as it is.
//! `headfens DIR LC0.bin N`: DIR/h.fen (N shuffled fitting positions, then test, J, N) and h.lab. Then `acts` of the patched engine (acts.py) makes h.act, h.head. `head DIR ARM...` with arms as in cot.rs (`base` for none).
use crate::{board::*, cot::*, fit::*};
use std::io::{BufReader, Read, Write};
const K: f32 = 200.0 / 183.0; // the net's output (engine value = 200 a unit) to the labels' logits (scale of its values on Lc0's labels)
pub fn fens(a: &[String]) {
    let d = load(&a[0], &a[1], std::env::var("KEEP").map_or(8, |k| k.parse().unwrap()), 7); let n: usize = a[2].parse().unwrap(); assert!(d.fit.len() >= n, "{}", d.fit.len());
    let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{}/h.fen", a[0])).unwrap()); let mut l = std::io::BufWriter::new(std::fs::File::create(format!("{}/h.lab", a[0])).unwrap());
    for &i in &d.ix[..n] { let r = &d.fit[i as usize]; writeln!(f, "{}", to_fen(&to_pos(r))).unwrap(); writeln!(l, "{}", score(r)).unwrap() }
    for (r, _) in &d.test { writeln!(f, "{}", to_fen(&to_pos(r))).unwrap() } for x in d.jj.iter().chain(&d.nn) { writeln!(f, "{}", to_fen(&x.1)).unwrap() }
    println!("{n} fit, {} test, {} J, {} N", d.test.len(), d.jj.len(), d.nn.len());
}
struct Item { b: u8, x: Vec<(u16, f32)> }
fn next(f: &mut impl Read) -> Option<Item> { let mut h = [0u8; 3]; f.read_exact(&mut h).ok()?; let n = u16::from_le_bytes([h[1], h[2]]) as usize; let mut e = vec![0u8; 3 * n]; f.read_exact(&mut e).unwrap(); Some(Item { b: h[0], x: e.chunks_exact(3).map(|c| (u16::from_le_bytes([c[0], c[1]]), c[2] as f32 * 512.0 / 65025.0)).collect() }) }
/// Width of the accumulator: 1,024 in today's net, 1,536 in the one before attack inputs (env X).
#[allow(non_snake_case)] fn width() -> usize { static W: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); *W.get_or_init(|| std::env::var("X").map_or(1024, |x| x.parse().unwrap())) }
/// Per bucket: W1 [16][X], b1 [16], W2 [32][16], b2, W3, b3 as in the net's file, then the counts' weights [16][nc].
fn pass(w: &[f32], nc: usize, i: &Item, c: &[f32], t: f32, g: Option<&mut [f32]>) -> f32 {
    #[allow(non_snake_case)] let X = width();
    let s = 16 * X + 16 + 512 + 32 + 32 + 1 + 16 * nc; let o = i.b as usize * s; let w = &w[o..o + s]; let (w1, r) = w.split_at(16 * X); let (b1, r) = r.split_at(16); let (w2, r) = r.split_at(512); let (b2, r) = r.split_at(32); let (w3, r) = r.split_at(32); let (b3, wc) = r.split_at(1);
    let mut z = [0f32; 16]; for k in 0..16 { let row = &w1[k * X..][..X]; z[k] = b1[k] + i.x.iter().map(|&(j, x)| row[j as usize] * x).sum::<f32>() + dot(&wc[k * nc..][..nc], c) }
    let mut u = [0f32; 16]; for k in 0..15 { let c = z[k].clamp(0.0, 1.0); u[k] = c * c }
    let mut y = [0f32; 32]; for m in 0..32 { y[m] = b2[m] + (0..15).map(|k| w2[m * 16 + k] * u[k]).sum::<f32>() }
    let out = b3[0] + z[15] + (0..32).map(|m| { let c = y[m].clamp(0.0, 1.0); w3[m] * c * c }).sum::<f32>();
    let Some(g) = g else { return out };
    let e = sg(K * out); let d = 2.0 * (e - t) * e * (1.0 - e) * K; let g = &mut g[o..o + s]; let (g1, r) = g.split_at_mut(16 * X); let (gb1, r) = r.split_at_mut(16); let (g2, r) = r.split_at_mut(512); let (gb2, r) = r.split_at_mut(32); let (g3, r) = r.split_at_mut(32); let (gb3, gc) = r.split_at_mut(1);
    gb3[0] += d; let mut dz = [0f32; 16]; dz[15] = d; for m in 0..32 { let c = y[m].clamp(0.0, 1.0); g3[m] += d * c * c; if y[m] > 0.0 && y[m] < 1.0 { let q = d * w3[m] * 2.0 * c; gb2[m] += q; for k in 0..15 { g2[m * 16 + k] += q * u[k]; dz[k] += q * w2[m * 16 + k] * if z[k] > 0.0 && z[k] < 1.0 { 2.0 * z[k] } else { 0.0 } } } }
    for k in 0..16 { if dz[k] != 0.0 { gb1[k] += dz[k]; let row = &mut g1[k * X..][..X]; for &(j, x) in &i.x { row[j as usize] += dz[k] * x } for (g, c) in gc[k * nc..][..nc].iter_mut().zip(c) { *g += dz[k] * c } } }
    out
}
pub fn run(a: &[String]) {
    let env = |k: &str, d: usize| std::env::var(k).map_or(d, |v| v.parse().unwrap()); let dir = &a[0]; let (th, ep, pre) = (env("T", 1), env("EP", 2), std::env::var("OUT").unwrap_or_default());
    let lab: Vec<f32> = std::fs::read_to_string(format!("{dir}/h.lab")).unwrap().lines().map(|l| l.parse().unwrap()).collect(); let n = lab.len();
    let pos: Vec<Pos> = std::io::BufRead::lines(BufReader::new(std::fs::File::open(format!("{dir}/h.fen")).unwrap())).map(|l| from_fen(&l.unwrap())).collect(); let words: Vec<f32> = std::fs::read(format!("{dir}/h.head")).unwrap().chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 8192.0).collect();
    let mut words = words; { // the output biases, which lie outside the small layers' words: from the engine's own values
        let v: Vec<f32> = std::io::BufRead::lines(BufReader::new(std::fs::File::open(format!("{dir}/h.val")).unwrap())).take(200_000).map(|l| l.unwrap().parse().unwrap()).collect(); let mut f = BufReader::new(std::fs::File::open(format!("{dir}/h.act")).unwrap()); let mut d = vec![vec![]; 8];
        for v in v { let i = next(&mut f).unwrap(); if v.abs() < 3000.0 { d[i.b as usize].push(v / 200.0 - pass(&words, 0, &i, &[], 0.0, None)) } }
        let o = words.len() / 8; for (b, d) in d.iter_mut().enumerate() { d.sort_by(f32::total_cmp); let m = d[d.len() / 2]; println!("bucket {b}: bias {m:.4}, 98% within {:.4}", (d[d.len() * 99 / 100] - d[d.len() / 100]) / 2.0); words[(b + 1) * o - 1] += m } }
    // Planted: the hidden mask of fit.rs moves every label by PLANT hundredths of a logit a square.
    let hidden = parse("XR !YP !Ymin Rays"); let amp = env("PLANT", 0) as f32 / 100.0; let plant = |p: &Pos| if amp > 0.0 { let k = counts(&hidden, &lits(p, false)); amp * (k[..6].iter().map(|&x| x as f32).sum::<f32>() - k[6..].iter().map(|&x| x as f32).sum::<f32>()) } else { 0.0 };
    if amp > 0.0 { std::fs::write(format!("{dir}/{pre}plant.txt"), pos[n..].iter().map(|p| format!("{}\n", plant(p))).collect::<String>()).unwrap() }
    let open = || BufReader::with_capacity(1 << 22, std::fs::File::open(format!("{dir}/h.act")).unwrap()); const B: usize = 4096;
    for spec in &a[1..] {
        let t0 = std::time::Instant::now(); let arm = arm(dir, &spec.replace("base", "pst")); let nc = arm.nc(); let old = words.len() / 8; let s = old + 16 * nc; let mut w = vec![0f32; 8 * s]; for b in 0..8 { w[b * s..][..old].copy_from_slice(&words[b * old..][..old]) }
        let len = w.len(); let (mut m1, mut m2) = (vec![0f32; len], vec![0f32; len]); let mut gs: Vec<Vec<f32>> = (0..th).map(|_| vec![0f32; len]).collect(); let steps = n / B * ep; let mut step = 0;
        let finish = |w: &[f32], tag: &str| { let mut f = open(); for _ in 0..n { let mut h = [0u8; 3]; f.read_exact(&mut h).unwrap(); f.seek_relative(3 * u16::from_le_bytes([h[1], h[2]]) as i64).unwrap() } let mut o = std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{pre}{spec}.{tag}")).unwrap()); let mut c = vec![0f32; nc]; for p in &pos[n..] { let i = next(&mut f).unwrap(); arm.extra(p, &mut c); writeln!(o, "{:.2}", 200.0 * pass(w, nc, &i, &c, 0.0, None)).unwrap() } };
        if spec == "base" { finish(&w, "start") }
        for _ in 0..ep { let mut f = open(); for b in 0..n / B {
            let items: Vec<Item> = (0..B).map(|_| next(&mut f).unwrap()).collect();
            std::thread::scope(|sc| for (q, g) in gs.iter_mut().enumerate() { let (w, items, pos, lab, arm, plant) = (&w, &items, &pos, &lab, &arm, &plant); sc.spawn(move || { let mut c = vec![0f32; nc]; for i in B * q / th..B * (q + 1) / th { let p = &pos[b * B + i]; arm.extra(p, &mut c); pass(w, nc, &items[i], &c, sg(lab[b * B + i] / 294.0 + plant(p)), Some(g)); } }); });
            let lr = 2e-4 * (0.5 + 0.5 * (std::f32::consts::PI * step as f32 / steps as f32).cos()).max(0.01) * (step as f32 / 100.0).min(1.0); step += 1; let (c1, c2) = (1.0 / (1.0 - 0.9f32.powi(step)), 1.0 / (1.0 - 0.999f32.powi(step))); let (g0, more) = gs.split_first_mut().unwrap();
            for o in more.iter_mut() { for (a, b) in g0.iter_mut().zip(o.iter_mut()) { *a += *b; *b = 0.0 } }
            if env("SHARE", 0) > 0 { for j in old..s { let q: f32 = (0..8).map(|b| g0[b * s + j]).sum(); for b in 0..8 { g0[b * s + j] = q } } } // one set of count weights for all eight sets of layers
            for (((w, g), m), v) in w.iter_mut().zip(g0.iter_mut()).zip(&mut m1).zip(&mut m2) { let d = *g / B as f32; *g = 0.0; *m = 0.9 * *m + 0.1 * d; *v = 0.999 * *v + 0.001 * d * d; *w -= lr * *m * c1 / ((*v * c2).sqrt() + 1e-8) }
        } }
        finish(&w, "end");
        if let (Ok(c), true) = (std::env::var("CHOOSE"), spec == "base") { // `deep:24,wide:6`: circuits chosen on what this net leaves, on fitting positions
            let few = 400_000; let mut f = open(); let v: Vec<f32> = (0..few).map(|_| 200.0 * pass(&w, 0, &next(&mut f).unwrap(), &[], 0.0, None)).collect();
            let s = Set { t: (0..few).map(|i| sg(lab[i] / 294.0 + plant(&pos[i]))).collect(), k: vec![K / 200.0; few], b: vec![0.0; few], p: pos[..few].to_vec(), v };
            for c in c.split(',') { let (k, n) = c.split_once(':').unwrap(); let cs = expand(&choose(&s, n.parse().unwrap(), false, 1, 3, k == "wide")); std::fs::write(format!("{dir}/{pre}s{k}.combos"), cs.iter().map(|c| name(c) + "\n").collect::<String>()).unwrap() }
        }
        println!("{spec}: {nc} counts, {} s", t0.elapsed().as_secs());
    }
}
