//! Data-driven rounding of the feature weights to the engine's i8x4 grid.
//!
//! A position activates features of one king context (768 rows) per
//! perspective, so the squared accumulator error of neuron `j` is a sum of
//! independent quadratics `d' H d` per context, with `d` the rounding errors
//! of the 768 weights and `H` the (weighted) co-occurrence matrix of the
//! features. `round` minimises it by coordinate descent over the integers,
//! starting at the nearest grid point, with each sample weighted by
//! `(d prediction / d accumulator)^2` (Gauss-Newton). Commands:
//!
//! - `sample`: a random sample of training sources (32-byte records);
//! - `round`: the rows of some contexts, written as an i16 shard;
//! - `assemble`: shards and a reference net into an exported net.
use super::*;
use std::io::Write as _;

/// `sample --list <tsv: path first> --n N --seed S --wdl-skip s --out f`.
pub fn cmd_sample(args: &[String]) {
    let (mut list, mut n, mut seed, mut skip, mut out) = (String::new(), 0u64, 1u64, 4.0f32, String::new());
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--list" => list = a[1].clone(),
            "--n" => n = a[1].parse().unwrap(),
            "--seed" => seed = a[1].parse().unwrap(),
            "--wdl-skip" => skip = a[1].parse().unwrap(),
            "--out" => out = a[1].clone(),
            o => panic!("unknown option {o}"),
        }
    }
    const KEEP: u64 = 512; // records kept per chunk: a chunk is many games
    let mut rng = Rng::new(seed);
    let files: Vec<PathBuf> = std::fs::read_to_string(&list).unwrap().lines().map(|l| PathBuf::from(l.split('\t').next().unwrap())).collect();
    // (packed index or None, positions) per source.
    let src: Vec<(Option<packed::PackedFile>, u64)> = files
        .iter()
        .map(|f| {
            if packed::is_packed(f) {
                let p = packed::PackedFile::open(f).unwrap();
                let n = p.positions;
                (Some(p), n)
            } else {
                (None, std::fs::metadata(f).unwrap().len() / REC as u64)
            }
        })
        .collect();
    let total: u64 = src.iter().map(|s| s.1).sum();
    let mut recs: Vec<Rec> = Vec::new();
    for (path, (pf, m)) in files.iter().zip(&src) {
        let mut want = (n as f64 * *m as f64 / total as f64).round() as u64;
        let f = File::open(path).unwrap();
        let (mut buf, mut chunk) = (Vec::new(), Vec::new());
        while want > 0 {
            chunk.clear();
            match pf {
                Some(p) => p.read_chunk(&f, rng.below(p.chunks.len()), &mut buf, &mut chunk).unwrap(),
                None => {
                    let k = 1024u64.min(*m);
                    let at = rng.next_u64() % (m - k + 1);
                    let mut b = vec![0u8; k as usize * REC];
                    packed::read_at(&f, &mut b, at * REC as u64).unwrap();
                    chunk.extend(b.chunks_exact(REC).map(|c| <Rec>::try_from(c).unwrap()));
                }
            }
            for _ in 0..KEEP.min(want) {
                let r = chunk[rng.below(chunk.len())];
                if rng.below(1 << 24) as f32 / 16777216.0 >= wdl_skip_prob(&r, skip) {
                    recs.push(r);
                    want -= 1;
                }
            }
        }
    }
    shuffle(&mut recs, &mut rng);
    let mut w = BufWriter::new(File::create(&out).unwrap());
    recs.iter().for_each(|r| w.write_all(r).unwrap());
    println!("{} records from {} sources ({total} positions)", recs.len(), files.len());
}

/// d prediction / d accumulator of one sample (2H values into `d`).
/// `w1t`: the bucket's `head_w1t`.
fn pred_dacc(p: &[f32], sh: Shape, s: &Sample, acc: &mut [f32], w1t: &[f32], d: &mut [f32]) {
    let h = sh.h;
    let pr = sigmoid(forward_acc(p, sh, s, acc, w1t));
    let g = pr * (1.0 - pr);
    let mut scr = [0.0f32; HS];
    head_fwd_acc(p, sh, s.bucket, acc, Some(w1t), &mut scr);
    head_backward(p, sh, s.bucket, g, &mut scr);
    let dz: &[f32; H1] = scr[H1 + H2..].try_into().unwrap();
    let ow = &p[sh.out_w() + s.bucket * 2 * h..][..2 * h];
    for i in 0..h {
        let row: &[f32; H1] = w1t[i * H1..(i + 1) * H1].try_into().unwrap();
        let mut e = 0.0f32;
        for k in 0..H1 {
            e += dz[k] * row[k];
        }
        let a = i / (h / 2) * h + i % (h / 2);
        let b = a + h / 2;
        let (x, y) = (acc[a], acc[b]);
        d[a] = pw_dacc(x, g * ow[a] * 2.0 * x.clamp(0.0, 1.0), e, y.clamp(0.0, 1.0));
        d[b] = pw_dacc(y, g * ow[b] * 2.0 * y.clamp(0.0, 1.0), e, x.clamp(0.0, 1.0));
    }
}

/// `forward` with the bucket's transposed W1.
pub fn forward_acc(p: &[f32], sh: Shape, s: &Sample, acc: &mut [f32], w1t: &[f32]) -> f32 {
    let h = sh.h;
    let fb = &p[sh.ft_b()..sh.ft_b() + h];
    for side in 0..2 {
        let a = &mut acc[side * h..(side + 1) * h];
        a.copy_from_slice(fb);
        for &f in &s.f[side][..s.n] {
            for (x, w) in a.iter_mut().zip(&p[f as usize * h..(f as usize + 1) * h]) {
                *x += *w;
            }
        }
    }
    let ow = &p[sh.out_w() + s.bucket * 2 * h..][..2 * h];
    let mut sum = 0.0f32;
    for (x, w) in acc.iter().zip(ow) {
        let a = x.clamp(0.0, 1.0);
        sum += a * a * *w;
    }
    let mut scr = [0.0f32; HS];
    p[sh.out_b() + s.bucket] + sum + head_fwd_acc(p, sh, s.bucket, acc, Some(w1t), &mut scr)
}

pub fn all_w1t(p: &[f32], sh: Shape) -> Vec<Vec<f32>> {
    (0..sh.buckets)
        .map(|b| {
            let mut t = vec![0.0; H1 * sh.head_in()];
            head_w1t(p, sh, b, &mut t);
            t
        })
        .collect()
}

/// Mean loss with precomputed W1s (as `validate`, faster).
pub fn loss(p: &[f32], sh: Shape, kl: &KingLayout, recs: &[Rec], threads: usize) -> f64 {
    let t = all_w1t(p, sh);
    let chunk = recs.len().div_ceil(threads);
    std::thread::scope(|sc| {
        let hs: Vec<_> = recs
            .chunks(chunk)
            .map(|part| {
                let t = &t;
                sc.spawn(move || {
                    let mut acc = vec![0.0f32; 2 * sh.h];
                    let mut l = 0.0f64;
                    for r in part {
                        let s = decode(r, 0.5, sh.buckets, false, kl);
                        let d = sigmoid(forward_acc(p, sh, &s, &mut acc, &t[s.bucket])) - s.target;
                        l += (d * d) as f64;
                    }
                    l
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).sum::<f64>()
    }) / recs.len() as f64
}

/// Integer coordinate descent on `d' H d + lam |d|^2`, `d = k - l`:
/// returns (objective at `k` before, after, moves).
fn descend(hm: &[f32], m: usize, l: &[f32], k: &mut [i32], lam: f32) -> (f64, f64, usize) {
    let mut d: Vec<f32> = k.iter().zip(l).map(|(&k, &l)| k as f32 - l).collect();
    let mut g = vec![0.0f32; m];
    for i in 0..m {
        if d[i] != 0.0 {
            for (x, y) in g.iter_mut().zip(&hm[i * m..(i + 1) * m]) {
                *x += d[i] * y;
            }
        }
    }
    let obj = |d: &[f32], g: &[f32]| d.iter().zip(g).map(|(&a, &b)| (a * b) as f64).sum::<f64>();
    let before = obj(&d, &g);
    let mut moves = 0;
    for _ in 0..50 {
        let mut any = false;
        for i in 0..m {
            let hii = hm[i * m + i] + lam;
            let t = (-(g[i] + lam * d[i]) / hii).round() as i32;
            let t = (k[i] + t).clamp(-127, 127) - k[i];
            if t == 0 {
                continue;
            }
            let tf = t as f32;
            if 2.0 * tf * (g[i] + lam * d[i]) + tf * tf * hii >= 0.0 {
                continue;
            }
            k[i] += t;
            d[i] += tf;
            for (x, y) in g.iter_mut().zip(&hm[i * m..(i + 1) * m]) {
                *x += tf * y;
            }
            moves += 1;
            any = true;
        }
        if !any {
            break;
        }
    }
    (before, obj(&d, &g), moves)
}

/// `round --net <ckpt> --data <sample> --ctx a..b --cap N --out shard`.
pub fn cmd_round(args: &[String]) {
    let (mut net, mut data, mut out) = (PathBuf::new(), PathBuf::new(), PathBuf::new());
    let (mut kl, mut lo, mut hi, mut cap, mut lam, mut mode) = (NO_BUCKETS, 0usize, 0usize, 100_000usize, 1e-3f32, "gn".to_string());
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--net" => net = a[1].clone().into(),
            "--data" => data = a[1].clone().into(),
            "--out" => out = a[1].clone().into(),
            "--king-buckets" => kl = KingLayout::by_name(&a[1]),
            "--ctx" => {
                let (x, y) = a[1].split_once("..").unwrap();
                (lo, hi) = (x.parse().unwrap(), y.parse().unwrap());
            }
            "--cap" => cap = a[1].parse().unwrap(),
            "--lam" => lam = a[1].parse().unwrap(),
            // gn: weights (d pred / d acc)^2; flat: 1 for every sample
            "--mode" => mode = a[1].clone(),
            o => panic!("unknown option {o}"),
        }
    }
    let flat = mode == "flat";
    let (p, sh) = load_params(&net, 8, kl);
    let h = sh.h;
    assert_eq!(sh.hd, 2);
    let recs = read_recs(&data);
    let w1t = all_w1t(&p, sh);
    let mut f = File::create(&out).unwrap();
    // Perspective samples per context, in data order (already shuffled).
    let mut idx: Vec<Vec<u32>> = vec![Vec::new(); sh.kb];
    for (i, r) in recs.iter().enumerate() {
        let s = decode(r, 0.5, sh.buckets, false, kl);
        for side in 0..2 {
            let c = s.f[side][0] as usize / INPUTS;
            if (lo..hi).contains(&c) && idx[c].len() < cap {
                idx[c].push((i * 2 + side) as u32);
            }
        }
    }
    let (mut acc, mut da) = (vec![0.0f32; 2 * h], vec![0.0f32; 2 * h]);
    for c in lo..hi {
        let t0 = std::time::Instant::now();
        let ns = idx[c].len();
        let mut feats: Vec<([u16; 32], usize)> = Vec::with_capacity(ns);
        // sqrt weights, neuron major, as the high half of the f32.
        let mut wt = vec![0u16; ns * h];
        const B: usize = 64;
        let mut blk = vec![0.0f32; B * h];
        for (q, &e) in idx[c].iter().enumerate() {
            let s = decode(&recs[e as usize / 2], 0.5, sh.buckets, false, kl);
            let side = e as usize & 1;
            let mut fl = s.f[side];
            fl[..s.n].iter_mut().for_each(|x| *x -= (c * INPUTS) as u16);
            feats.push((fl, s.n));
            if flat {
                continue;
            }
            pred_dacc(&p, sh, &s, &mut acc, &w1t[s.bucket], &mut da);
            blk[q % B * h..(q % B + 1) * h].copy_from_slice(&da[side * h..(side + 1) * h]);
            if q % B == B - 1 || q == ns - 1 {
                let q0 = q / B * B;
                for j in 0..h {
                    for r in 0..=q % B {
                        wt[j * ns + q0 + r] = (blk[r * h + j].abs().to_bits() >> 16) as u16;
                    }
                }
            }
        }
        // Only features seen here take part; the rest stay nearest.
        let mut map = vec![usize::MAX; INPUTS];
        let mut seen = Vec::new();
        for (fl, n) in &feats {
            for &x in &fl[..*n] {
                if map[x as usize] == usize::MAX {
                    map[x as usize] = 0;
                    seen.push(x as usize);
                }
            }
        }
        seen.sort();
        seen.iter().enumerate().for_each(|(i, &x)| map[x] = i);
        let m = seen.len();
        for (fl, n) in feats.iter_mut() {
            fl[..*n].iter_mut().for_each(|x| *x = map[*x as usize] as u16);
            fl[..*n].sort();
        }
        let build = |weight: &dyn Fn(usize) -> f32| -> Vec<f32> {
            let mut hm = vec![0.0f32; m * m];
            let mut tot = 0.0f64;
            for (q, (fl, n)) in feats.iter().enumerate() {
                let w = weight(q);
                if w == 0.0 {
                    continue;
                }
                tot += w as f64;
                for a in 0..*n {
                    let row = &mut hm[fl[a] as usize * m..(fl[a] as usize + 1) * m];
                    for &b in &fl[a..*n] {
                        row[b as usize] += w;
                    }
                }
            }
            let inv = if tot > 0.0 { (1.0 / tot) as f32 } else { 0.0 };
            for a in 0..m {
                for b in a..m {
                    let v = hm[a * m + b] * inv;
                    hm[a * m + b] = v;
                    hm[b * m + a] = v;
                }
            }
            hm
        };
        let shared = build(&|_| 1.0);
        let mut rows = vec![0i16; INPUTS * h];
        let base = c * INPUTS * h;
        for (o, &x) in rows.iter_mut().zip(&p[base..base + INPUTS * h]) {
            *o = (x * QA / 4.0).round().clamp(-127.0, 127.0) as i16 * 4;
        }
        let (mut b0, mut b1, mut mv) = (0.0f64, 0.0f64, 0usize);
        let mut own;
        for j in 0..h {
            let hm: &[f32] = if flat {
                &shared
            } else {
                let w = &wt[j * ns..(j + 1) * ns];
                own = build(&|q| {
                    let x = f32::from_bits((w[q] as u32) << 16);
                    x * x
                });
                // 5% of the unweighted matrix: weights cover only the
                // samples where the neuron is active.
                own.iter_mut().zip(&shared).for_each(|(a, b)| *a = 0.95 * *a + 0.05 * b);
                &own
            };
            let l: Vec<f32> = seen.iter().map(|&x| p[base + x * h + j] * QA / 4.0).collect();
            let mut k: Vec<i32> = seen.iter().map(|&x| rows[x * h + j] as i32 / 4).collect();
            let (x, y, n) = descend(hm, m, &l, &mut k, lam);
            (b0, b1, mv) = (b0 + x, b1 + y, mv + n);
            for (&x, &k) in seen.iter().zip(&k) {
                rows[x * h + j] = (k * 4) as i16;
            }
        }
        let bytes: Vec<u8> = rows.iter().flat_map(|x| x.to_le_bytes()).collect();
        f.write_all(&(c as u64).to_le_bytes()).unwrap();
        f.write_all(&bytes).unwrap();
        println!(
            "ctx {c} samples {ns} features {m} mean sq error (steps) {:.4} -> {:.4} moves/neuron {:.1} {:.0}s",
            b0 / h as f64,
            b1 / h as f64,
            mv as f64 / h as f64,
            t0.elapsed().as_secs_f64()
        );
    }
}

/// `assemble --net <ref> [--shard f]... [--budget 1] [--bias-data f] --val f --out net.bin`:
/// the exported loss with the shards' rows (nearest rounding elsewhere).
pub fn cmd_assemble(args: &[String]) {
    let (mut net, mut shards, mut vals, mut out, mut bias) = (PathBuf::new(), Vec::new(), Vec::new(), None, None);
    let (mut kl, mut threads, mut budget) = (NO_BUCKETS, 1usize, false);
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--net" => net = a[1].clone().into(),
            "--shard" => shards.push(a[1].clone()),
            "--val" => vals.push(PathBuf::from(&a[1])),
            "--out" => out = Some(a[1].clone()),
            "--bias-data" => bias = Some(PathBuf::from(&a[1])),
            "--king-buckets" => kl = KingLayout::by_name(&a[1]),
            "--threads" => threads = a[1].parse().unwrap(),
            "--budget" => budget = a[1] == "1",
            o => panic!("unknown option {o}"),
        }
    }
    let (p, sh) = load_params(&net, 8, kl);
    let (h, ftb) = (sh.h, sh.ft_b());
    let sets: Vec<Vec<Rec>> = vals.iter().map(|v| read_recs(v)).collect();
    let report = |name: &str, q: &[f32]| {
        for (v, r) in vals.iter().zip(&sets) {
            println!("{name} {} {:.7}", v.file_name().unwrap().to_string_lossy(), loss(q, sh, kl, r, threads));
        }
    };
    let near = |x: f32, s: f32, lim: f32| (x * QA / s).round().clamp(-lim, lim) * s / QA;
    if budget {
        report("float", &p);
        let full = dequantize(&quantize(&p, sh), sh);
        let part = |name: &str, f: &dyn Fn(usize) -> Option<f32>| {
            let q: Vec<f32> = p.iter().enumerate().map(|(i, &x)| f(i).unwrap_or(x)).collect();
            report(name, &q);
        };
        part("clip-only", &|i| (i < ftb).then(|| p[i].clamp(-508.0 / QA, 508.0 / QA)));
        part("ft-step4-noclip", &|i| (i < ftb).then(|| near(p[i], 4.0, 1e9)));
        part("ft-step4", &|i| (i < ftb).then(|| near(p[i], 4.0, 127.0)));
        part("ft-step3", &|i| (i < ftb).then(|| near(p[i], 3.0, 1e9)));
        part("ft-step2", &|i| (i < ftb).then(|| near(p[i], 2.0, 1e9)));
        part("ft-step1", &|i| (i < ftb).then(|| near(p[i], 1.0, 1e9)));
        part("ft-bias", &|i| (ftb..ftb + h).contains(&i).then(|| full[i]));
        part("out-linear", &|i| (sh.out_w()..sh.head_off()).contains(&i).then(|| full[i]));
        part("head", &|i| (i >= sh.head_off()).then(|| full[i]));
        for b in 0..4 {
            part(&format!("band{b}"), &|i| (i < ftb && i / h / INPUTS / 16 == b).then(|| near(p[i], 4.0, 127.0)));
        }
        for t in 0..12 {
            part(&format!("piece{t}"), &|i| (i < ftb && i / h % INPUTS / 64 == t).then(|| near(p[i], 4.0, 127.0)));
        }
        // Control: the same error sizes with random signs.
        let mut rng = Rng::new(7);
        let q: Vec<f32> = p
            .iter()
            .enumerate()
            .map(|(i, &x)| if i < ftb { x + (near(x, 4.0, 127.0) - x) * if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 } } else { x })
            .collect();
        report("ft-random-sign", &q);
        let clipped = p[..ftb].iter().filter(|x| x.abs() * QA > 510.0).count();
        println!("weights over the i8 limit: {clipped} of {ftb}");
        return;
    }
    FT_STEP.store((4.0 / QA).to_bits(), std::sync::atomic::Ordering::Relaxed);
    let mut bytes = quantize(&p, sh);
    let row_bytes = INPUTS * h * 2;
    let mut done = vec![false; sh.kb];
    for s in &shards {
        let b = std::fs::read(s).unwrap();
        for c in b.chunks_exact(8 + row_bytes) {
            let k = u64::from_le_bytes(c[..8].try_into().unwrap()) as usize;
            bytes[k * row_bytes..(k + 1) * row_bytes].copy_from_slice(&c[8..]);
            done[k] = true;
        }
    }
    println!("contexts from shards: {}", done.iter().filter(|x| **x).count());
    report("rounded", &dequantize(&bytes, sh));
    if let Some(d) = bias {
        // Weighted mean accumulator error per neuron, taken off the bias.
        let q = dequantize(&bytes, sh);
        let t = all_w1t(&p, sh);
        let (mut a0, mut a1, mut da) = (vec![0.0f32; 2 * h], vec![0.0f32; 2 * h], vec![0.0f32; 2 * h]);
        let (mut num, mut den) = (vec![0.0f64; h], vec![0.0f64; h]);
        for r in read_recs(&d) {
            let s = decode(&r, 0.5, sh.buckets, false, kl);
            forward_acc(&q, sh, &s, &mut a1, &t[s.bucket]);
            pred_dacc(&p, sh, &s, &mut a0, &t[s.bucket], &mut da);
            for i in 0..2 * h {
                let w = (da[i] * da[i]) as f64;
                num[i % h] += w * (a1[i] - a0[i]) as f64;
                den[i % h] += w;
            }
        }
        let mut moved = 0;
        for j in 0..h {
            let at = (ftb + j) * 2;
            let b = i16::from_le_bytes([bytes[at], bytes[at + 1]]) as f32;
            // The bias's own rounding error is part of a1 - a0.
            let nb = b - if den[j] > 0.0 { (num[j] / den[j]) as f32 * QA } else { 0.0 };
            moved += (nb.round() != b) as usize;
            bytes[at..at + 2].copy_from_slice(&(nb.round() as i16).to_le_bytes());
        }
        println!("biases moved: {moved}");
        report("rounded+bias", &dequantize(&bytes, sh));
    }
    if let Some(o) = out {
        std::fs::write(&o, &bytes).unwrap();
    }
}

/// `outfit --net <ref> --base <net.bin> --data <sample> --cap N --val f... --out net.bin`:
/// the linear output's integers refitted per output bucket, so that the
/// exported net `base` reproduces the reference's output: least squares over
/// training positions, weighted by `(d prediction / d output)^2`, solved by
/// coordinate descent over the integers from the plain rounding. Nothing
/// else changes. The labels are not used.
pub fn cmd_outfit(args: &[String]) {
    let (mut net, mut base, mut data, mut out) = (PathBuf::new(), None, PathBuf::new(), None);
    let (mut kl, mut threads, mut cap, mut lam, mut vals) = (NO_BUCKETS, 1usize, 200_000usize, 0.0f64, Vec::new());
    let (mut teacher, mut kicks) = ("rounded".to_string(), 100_000usize);
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--net" => net = a[1].clone().into(),
            "--base" => base = Some(PathBuf::from(&a[1])),
            "--data" => data = a[1].clone().into(),
            "--out" => out = Some(a[1].clone()),
            "--val" => vals.push(PathBuf::from(&a[1])),
            "--king-buckets" => kl = KingLayout::by_name(&a[1]),
            "--threads" => threads = a[1].parse().unwrap(),
            "--cap" => cap = a[1].parse().unwrap(),
            "--teacher" => teacher = a[1].clone(), // rounded or float
            "--kicks" => kicks = a[1].parse().unwrap(),
            "--lam" => lam = a[1].parse().unwrap(),
            o => panic!("unknown option {o}"),
        }
    }
    let (mut p, sh) = load_params(&net, 8, kl);
    let h = sh.h;
    FT_STEP.store((4.0 / QA).to_bits(), std::sync::atomic::Ordering::Relaxed);
    let mut bytes = base.map_or_else(|| quantize(&p, sh), |b| std::fs::read(b).unwrap());
    let q = dequantize(&bytes, sh);
    if teacher == "rounded" {
        // Everything but the linear output as exported: only its rounding
        // is corrected (training has fitted the net to the feature grid).
        for i in (0..sh.out_w()).chain(sh.head_off()..sh.len()) {
            p[i] = q[i];
        }
    }
    let sets: Vec<Vec<Rec>> = vals.iter().map(|v| read_recs(v)).collect();
    let report = |name: &str, q: &[f32]| {
        for (v, r) in vals.iter().zip(&sets) {
            println!("{name} {} {:.7}", v.file_name().unwrap().to_string_lossy(), loss(q, sh, kl, r, threads));
        }
    };
    report("teacher", &p);
    report("base", &q);
    let (tp, tq) = (all_w1t(&p, sh), all_w1t(&q, sh));
    let recs = read_recs(&data);
    let m = 2 * h + 1; // the weights and the bias
    const B: usize = 256;
    for b in 0..sh.buckets {
        let t0 = std::time::Instant::now();
        let mine: Vec<Sample> = recs
            .iter()
            .filter(|r| out_bucket(u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones() as usize, sh.buckets) == b)
            .take(cap)
            .map(|r| decode(r, 0.5, sh.buckets, false, kl))
            .collect();
        let ow = &q[sh.out_w() + b * 2 * h..][..2 * h];
        // Gram matrix (upper) and right-hand side in units of one weight step.
        let part = |ss: &[Sample]| {
            let (mut gram, mut rhs, mut rr) = (vec![0.0f32; m * m], vec![0.0f64; m], 0.0f64);
            let (mut acc, mut aq) = (vec![0.0f32; 2 * h], vec![0.0f32; 2 * h]);
            let mut x = vec![0.0f32; m * B]; // column major
            for blk in ss.chunks(B) {
                x.fill(0.0);
                for (n, s) in blk.iter().enumerate() {
                    let o = forward_acc(&p, sh, s, &mut acc, &tp[b]);
                    let oq = forward_acc(&q, sh, s, &mut aq, &tq[b]);
                    let pr = sigmoid(o);
                    let w = pr * (1.0 - pr);
                    // Output error left to correct (positive: base too low).
                    let e = (w * (o - oq)) as f64;
                    rr += e * e;
                    for i in 0..2 * h {
                        let c = aq[i].clamp(0.0, 1.0);
                        let v = w * c * c / QB;
                        x[i * B + n] = v;
                        rhs[i] += e * v as f64;
                    }
                    let v = w / QB; // the bias in the same unit; rounded at the end
                    x[2 * h * B + n] = v;
                    rhs[2 * h] += e * v as f64;
                }
                for i in 0..m {
                    let xi: &[f32; B] = x[i * B..(i + 1) * B].try_into().unwrap();
                    if xi.iter().all(|&v| v == 0.0) {
                        continue;
                    }
                    for j in i..m {
                        let xj: &[f32; B] = x[j * B..(j + 1) * B].try_into().unwrap();
                        let mut l = [0.0f32; 16];
                        for r in 0..B / 16 {
                            for z in 0..16 {
                                l[z] += xi[r * 16 + z] * xj[r * 16 + z];
                            }
                        }
                        gram[i * m + j] += l.iter().sum::<f32>();
                    }
                }
            }
            (gram, rhs, rr)
        };
        let parts: Vec<_> = std::thread::scope(|sc| {
            let hs: Vec<_> = mine.chunks(mine.len().div_ceil(threads)).map(|c| sc.spawn(|| part(c))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let ns = mine.len() as f64;
        let mut gram = vec![0.0f64; m * m];
        let (mut g, mut rr) = (vec![0.0f64; m], 0.0);
        for (a, r, e) in &parts {
            gram.iter_mut().zip(a).for_each(|(x, &y)| *x += y as f64 / ns);
            g.iter_mut().zip(r).for_each(|(x, y)| *x -= y / ns);
            rr += e / ns;
        }
        for i in 0..m {
            for j in 0..i {
                gram[i * m + j] = gram[j * m + i];
            }
        }
        // Minimise d'Gd + 2 g'd over integer moves d (the bias: real);
        // `grad` = Gd + g.
        let w0: Vec<i32> = ow.iter().map(|&w| (w * QB).round() as i32).collect();
        let descend = |d: &mut [f64], grad: &mut [f64], obj: &mut f64| loop {
            let start = *obj;
            for i in 0..m {
                let hii = gram[i * m + i] + lam;
                if hii <= 0.0 {
                    continue;
                }
                let gi = grad[i] + lam * d[i];
                let mut t = -gi / hii;
                if i < 2 * h {
                    if t.abs() <= 0.5 {
                        continue;
                    }
                    let at = w0[i] as f64 + d[i];
                    t = (at + t.round()).clamp(-127.0, 127.0) - at;
                }
                let gain = 2.0 * t * gi + t * t * hii;
                if gain >= 0.0 {
                    continue;
                }
                *obj += gain;
                d[i] += t;
                grad.iter_mut().zip(&gram[i * m..(i + 1) * m]).for_each(|(x, y)| *x += t * y);
            }
            if start - *obj <= 1e-6 * start {
                break;
            }
        };
        let (mut d, mut grad, mut obj) = (vec![0.0f64; m], g.clone(), rr);
        descend(&mut d, &mut grad, &mut obj);
        let first = obj;
        // Iterated local search: a few random unit moves, then descend.
        let mut rng = Rng::new(b as u64 + 1);
        for _ in 0..kicks {
            let (mut d2, mut g2, mut o2) = (d.clone(), grad.clone(), obj);
            for _ in 0..2 + rng.below(4) {
                let i = rng.below(2 * h);
                let t = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
                if gram[i * m + i] <= 0.0 || (w0[i] as f64 + d2[i] + t).abs() > 127.0 {
                    continue;
                }
                o2 += 2.0 * t * (g2[i] + lam * d2[i]) + t * t * (gram[i * m + i] + lam);
                d2[i] += t;
                g2.iter_mut().zip(&gram[i * m..(i + 1) * m]).for_each(|(x, y)| *x += t * y);
            }
            descend(&mut d2, &mut g2, &mut o2);
            if o2 < obj {
                (d, grad, obj) = (d2, g2, o2);
            }
        }
        for i in 0..2 * h {
            let at = (sh.out_w() + b * 2 * h + i) * 2;
            bytes[at..at + 2].copy_from_slice(&((w0[i] + d[i] as i32) as i16).to_le_bytes());
        }
        let at = (sh.out_b() + b) * 2;
        let ob = i16::from_le_bytes([bytes[at], bytes[at + 1]]) as f64 + d[2 * h] / QB as f64 * (QA * QB) as f64;
        bytes[at..at + 2].copy_from_slice(&(ob.round() as i16).to_le_bytes());
        let moved = d[..2 * h].iter().filter(|x| **x != 0.0).count();
        let big = d[..2 * h].iter().map(|x| x.abs()).fold(0.0, f64::max);
        println!(
            "bucket {b} samples {ns} sq prediction error {rr:.3e} -> {first:.3e} -> {obj:.3e} moved {moved} max move {big} bias {:.2} {:.0}s",
            d[2 * h],
            t0.elapsed().as_secs_f64()
        );
    }
    report("fitted", &dequantize(&bytes, sh));
    if let Some(o) = out {
        std::fs::write(&o, &bytes).unwrap();
    }
}
