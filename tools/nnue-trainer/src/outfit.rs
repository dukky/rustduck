//! The linear output's integers, fitted to training positions.
//!
//! - `sample`: a random sample of training sources (32-byte records);
//! - `outfit`: an exported net whose linear output is on a finer grid per
//!   output bucket, its integers chosen to reproduce the float output.
use super::*;
use std::io::Write as _;

/// The net params a file holds, factoriser folded: a trainer checkpoint
/// (float; the optimizer state is not read) or an exported i16 net.
pub(crate) fn load_params(path: &Path, buckets: usize, kl: &KingLayout, id10: Option<&str>) -> (Vec<f32>, Shape) {
    use std::io::Read;
    let mut f = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut head = [0u8; 40];
    f.read_exact(&mut head).unwrap();
    if &head[..8] != CKPT_MAGIC {
        return load_net(path, buckets, kl.kb());
    }
    let word = |i: usize| u64::from_le_bytes(head[8 + 8 * i..16 + 8 * i].try_into().unwrap());
    let sh = Shape { h: word(0) as usize, buckets, kb: kl.kb(), hd: (word(1) >> 56) as usize };
    let fac = Fac::new(sh, word(1) >> 40 & 1 == 1);
    let n = sh.len() + fac.fl;
    let len = f.metadata().unwrap().len() as usize;
    // 4 bytes per parameter: a checkpoint cut to its weights (no Adam state).
    assert!(len == 40 + 12 * n || len == 40 + 4 * n, "{}: size", path.display());
    // Trained rows: Adam's second moments, or the weights where they were cut.
    let moments = len == 40 + 12 * n;
    let rows = 40 + if moments { 8 * n } else { 0 };
    let trained = |row: usize| {
        let mut b = vec![0u8; 4 * sh.h];
        packed::read_at(&f, &mut b, (rows + 4 * row * sh.h) as u64).unwrap();
        b.iter().any(|&x| x != 0)
    };
    if let Err(e) = ckpt_header_fits(word(1), sh, kl, fac, id10, moments, trained) {
        panic!("{}: checkpoint does not match: {e}", path.display());
    }
    let mut bytes = vec![0u8; 4 * n];
    f.read_exact(&mut bytes).unwrap();
    let p: Vec<f32> = bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    if !fac.on() {
        return (p, sh);
    }
    let mut out = vec![0.0; sh.len()];
    merge_factor(&p, sh, fac, &mut out);
    (out, sh)
}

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

/// `forward` with the bucket's transposed W1.
pub fn forward_acc(p: &[f32], sh: Shape, s: &Sample, acc: &mut [f32], w1t: &[f32]) -> f32 {
    let h = sh.h;
    assert!(sh.rel_len() == 0, "outfit does not know --rel");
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
    p[sh.out_b() + s.bucket] + sum + head_fwd_acc(p, sh, s.bucket, acc, Some(w1t), &mut scr, &s.t[..s.nt], &mut [])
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

/// `outfit --net <float ckpt> --data <sample> [--scales 0,1,2] [--cap N] --val f... --out net.bin`:
/// the exported net (features on the i8x4 grid, compact `RDN8` file) with
/// the linear output of each output bucket on a grid of `1 / (64 << s)`,
/// the `s` of `--scales` that fits best. The integers (|w| <= 127, the
/// engine's fast path) and the bias are fitted by weighted least squares to
/// the output with float linear weights, over training positions: integer
/// coordinate descent from the plain rounding, then random kicks. The game
/// results and scores are not used; everything else is the plain export.
pub fn cmd_outfit(args: &[String]) {
    let (mut net, mut data, mut out, mut vals) = (PathBuf::new(), PathBuf::new(), None, Vec::new());
    let (mut kl, mut threads, mut cap, mut kicks) = (NO_BUCKETS, 1usize, 200_000usize, 50_000usize);
    let mut scales = vec![0u32, 1, 2];
    let mut id10: Option<String> = None; // see ckpt_header_fits
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--net" => net = a[1].clone().into(),
            "--data" => data = a[1].clone().into(),
            "--out" => out = Some(a[1].clone()),
            "--val" => vals.push(PathBuf::from(&a[1])),
            "--king-buckets" => kl = KingLayout::by_name(&a[1]),
            "--id10-layout" => id10 = Some(a[1].clone()),
            "--threads" => threads = a[1].parse().unwrap(),
            "--cap" => cap = a[1].parse().unwrap(),
            "--kicks" => kicks = a[1].parse().unwrap(),
            "--scales" => scales = a[1].split(',').map(|x| x.parse().unwrap()).collect(),
            o => panic!("unknown option {o}"),
        }
    }
    let (mut p, sh) = load_params(&net, 8, kl, id10.as_deref());
    let h = sh.h;
    FT_STEP.store((4.0 / QA).to_bits(), std::sync::atomic::Ordering::Relaxed);
    let sets: Vec<Vec<Rec>> = vals.iter().map(|v| read_recs(v)).collect();
    let report = |name: &str, q: &[f32]| {
        for (v, r) in vals.iter().zip(&sets) {
            println!("{name} {} {:.7}", v.file_name().unwrap().to_string_lossy(), loss(q, sh, kl, r, threads));
        }
    };
    report("float", &p);
    let mut bytes = quantize(&p, sh);
    let q = dequantize(&bytes, sh);
    report("plain export", &q);
    // The target: as exported except for float linear weights and bias.
    for i in (0..sh.out_w()).chain(sh.head_off()..sh.len()) {
        p[i] = q[i];
    }
    report("target", &p);
    let w1t = all_w1t(&p, sh);
    let recs = read_recs(&data);
    let m = 2 * h + 1; // the weights and the bias
    const B: usize = 256;
    let mut shifts = [0u8; 8];
    for b in 0..sh.buckets {
        let t0 = std::time::Instant::now();
        let mine: Vec<Sample> = recs
            .iter()
            .filter(|r| out_bucket(u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones() as usize, sh.buckets) == b)
            .take(cap)
            .map(|r| decode(r, 0.5, sh.buckets, false, kl))
            .collect();
        // Gram matrix (upper) of the prediction's derivatives by the weights.
        let part = |ss: &[Sample]| {
            let mut gram = vec![0.0f32; m * m];
            let mut acc = vec![0.0f32; 2 * h];
            let mut x = vec![0.0f32; m * B]; // column major
            for blk in ss.chunks(B) {
                x.fill(0.0);
                for (n, s) in blk.iter().enumerate() {
                    let pr = sigmoid(forward_acc(&p, sh, s, &mut acc, &w1t[b]));
                    let w = pr * (1.0 - pr);
                    for i in 0..2 * h {
                        let c = acc[i].clamp(0.0, 1.0);
                        x[i * B + n] = w * c * c;
                    }
                    x[2 * h * B + n] = w;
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
            gram
        };
        let parts: Vec<_> = std::thread::scope(|sc| {
            let hs: Vec<_> = mine.chunks(mine.len().div_ceil(threads)).map(|c| sc.spawn(|| part(c))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let ns = mine.len() as f64;
        let mut gram = vec![0.0f64; m * m];
        for a in &parts {
            gram.iter_mut().zip(a).for_each(|(x, &y)| *x += y as f64 / ns);
        }
        for i in 0..m {
            // Weights active in only a few of the positions stay at their
            // plain rounding: the data say too little about them.
            gram[i * m + i] += 1e-7;
            for j in 0..i {
                gram[i * m + j] = gram[j * m + i];
            }
        }
        let float = &p[sh.out_w() + b * 2 * h..][..2 * h];
        let mut best: Option<(f64, u32, Fit)> = None;
        for &s in &scales {
            let f = fit_integers(&gram, m, float, 1.0 / (64 << s) as f64, kicks, b as u64 + 1);
            println!("bucket {b} scale {} samples {ns} sq prediction error {:.3e} -> {:.3e} -> {:.3e} moved {} at the limit {}", 64 << s, f.obj[0], f.obj[1], f.obj[2], f.moved, f.k.iter().filter(|k| k.abs() == 127).count());
            if best.as_ref().is_none_or(|x| f.obj[2] < x.0) {
                best = Some((f.obj[2], s, f));
            }
        }
        let (_, s, f) = best.unwrap();
        shifts[b] = s as u8;
        for (i, k) in f.k.iter().enumerate() {
            let at = (sh.out_w() + b * 2 * h + i) * 2;
            bytes[at..at + 2].copy_from_slice(&(*k as i16).to_le_bytes());
        }
        let at = (sh.out_b() + b) * 2;
        let ob = ((p[sh.out_b() + b] as f64 + f.bias) * (QA * QB) as f64).round() as i16;
        bytes[at..at + 2].copy_from_slice(&ob.to_le_bytes());
        println!("bucket {b}: scale {} bias {ob} {:.0}s", 64 << s, t0.elapsed().as_secs_f64());
    }
    let file = pack(&bytes, sh, &shifts);
    let (plain, back) = unpack(&file, sh).unwrap();
    assert!(plain == bytes && back == shifts);
    report("fitted export", &dequantize_scaled(&bytes, sh, &shifts));
    if let Some(o) = out {
        std::fs::write(&o, &file).unwrap();
        println!("wrote {o}");
    }
}

struct Fit {
    k: Vec<i32>,
    /// Change of the bias, output units.
    bias: f64,
    /// Objective after rounding, after descent, after the kicks.
    obj: [f64; 3],
    moved: usize,
}

/// Minimises `d' G d` over `d = u k - w`, integers |k| <= 127, and a real
/// last coordinate (the bias change).
fn fit_integers(gram: &[f64], m: usize, w: &[f32], u: f64, kicks: usize, seed: u64) -> Fit {
    let n = m - 1;
    let row = |i: usize| &gram[i * m..(i + 1) * m];
    let k0: Vec<i32> = w.iter().map(|&w| (w as f64 / u).round().clamp(-127.0, 127.0) as i32).collect();
    let mut k = k0.clone();
    let mut d: Vec<f64> = k.iter().zip(w).map(|(&k, &w)| k as f64 * u - w as f64).chain([0.0]).collect();
    let mut g: Vec<f64> = (0..m).map(|i| row(i).iter().zip(&d).map(|(a, b)| a * b).sum()).collect();
    let mut obj: f64 = d.iter().zip(&g).map(|(a, b)| a * b).sum();
    let start = obj;
    // Moves coordinate `i` by `t`.
    let shift = |i: usize, t: f64, d: &mut [f64], g: &mut [f64], obj: &mut f64| {
        *obj += t * (2.0 * g[i] + t * gram[i * m + i]);
        d[i] += t;
        g.iter_mut().zip(row(i)).for_each(|(x, y)| *x += t * y);
    };
    let descend = |k: &mut [i32], d: &mut [f64], g: &mut [f64], obj: &mut f64| loop {
        let before = *obj;
        for i in 0..n {
            let t = -g[i] / gram[i * m + i] / u;
            if t.abs() > 0.5 {
                let to = (k[i] + t.round() as i32).clamp(-127, 127);
                if to != k[i] {
                    shift(i, (to - k[i]) as f64 * u, d, g, obj);
                    k[i] = to;
                }
            }
        }
        shift(n, -g[n] / gram[n * m + n], d, g, obj);
        if before - *obj <= 1e-6 * before {
            break;
        }
    };
    descend(&mut k, &mut d, &mut g, &mut obj);
    let first = obj;
    let mut rng = Rng::new(seed);
    for _ in 0..kicks {
        let (mut k2, mut d2, mut g2, mut o2) = (k.clone(), d.clone(), g.clone(), obj);
        for _ in 0..2 + rng.below(4) {
            let i = rng.below(n);
            let to = k2[i] + if rng.next_u64() & 1 == 0 { 1 } else { -1 };
            if to.abs() <= 127 {
                shift(i, (to - k2[i]) as f64 * u, &mut d2, &mut g2, &mut o2);
                k2[i] = to;
            }
        }
        descend(&mut k2, &mut d2, &mut g2, &mut o2);
        if o2 < obj {
            (k, d, g, obj) = (k2, d2, g2, o2);
        }
    }
    let moved = k.iter().zip(&k0).filter(|(a, b)| a != b).count();
    Fit { k, bias: d[n], obj: [start, first, obj], moved }
}

const MAGIC: &[u8; 4] = b"RDN8";

/// The compact net file the engine reads (`src/nnue.rs`, `pack_header`):
/// features as i8 << 2, then the plain tail. The linear output of bucket `b`
/// is at scale `64 << shifts[b]`; the shifts are 2-bit fields of a
/// little-endian u16 at byte 5 (0 = the old files).
pub fn pack(plain: &[u8], sh: Shape, shifts: &[u8; 8]) -> Vec<u8> {
    assert!(shifts.iter().all(|&s| s < 4));
    let s = shifts.iter().enumerate().fold(0u16, |a, (b, &s)| a | (s as u16) << (2 * b));
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&[2, s as u8, (s >> 8) as u8, 0]);
    let (ft, tail) = plain.split_at(2 * sh.ft_b());
    out.extend(ft.chunks_exact(2).map(|c| {
        let w = i16::from_le_bytes([c[0], c[1]]);
        assert!(w % 4 == 0 && w.abs() <= 508, "feature weight {w} is not on the i8x4 grid");
        (w >> 2) as i8 as u8
    }));
    out.extend_from_slice(tail);
    out
}

/// A compact net file's plain bytes and output shifts (None: not one).
pub fn unpack(file: &[u8], sh: Shape) -> Option<(Vec<u8>, [u8; 8])> {
    if file.len() < 8 || &file[..4] != MAGIC {
        return None;
    }
    assert!(file[4] < 8 && file[7] == 0, "bad compact net header");
    let s = u16::from_le_bytes([file[5], file[6]]);
    let (ft, tail) = file[8..].split_at(sh.ft_b());
    let mut plain: Vec<u8> = ft.iter().flat_map(|&b| ((b as i8 as i16) << file[4]).to_le_bytes()).collect();
    plain.extend_from_slice(tail);
    Some((plain, std::array::from_fn(|b| (s >> (2 * b)) as u8 & 3)))
}

/// `dequantize` with the linear output of bucket `b` at `64 << shifts[b]`.
pub fn dequantize_scaled(plain: &[u8], sh: Shape, shifts: &[u8; 8]) -> Vec<f32> {
    let mut p = dequantize(plain, sh);
    for (b, w) in p[sh.out_w()..sh.out_b()].chunks_exact_mut(2 * sh.h).enumerate() {
        w.iter_mut().for_each(|x| *x /= (1 << shifts[b]) as f32);
    }
    p
}

pub fn is_compact(path: &Path) -> bool {
    use std::io::Read;
    let mut m = [0u8; 4];
    File::open(path).and_then(|mut f| f.read_exact(&mut m)).is_ok() && &m == MAGIC
}

/// `load_net` for a compact file (None: not one). A command that writes a
/// plain net from it rounds the linear output back to 1/64.
pub fn load_compact(bytes: &[u8], buckets: usize, kb: usize) -> Option<(Vec<f32>, Shape)> {
    if bytes.len() < 8 || &bytes[..4] != MAGIC {
        return None;
    }
    // The features take one byte instead of two; find the width that fits.
    let sh = (32..=8192).step_by(32).find_map(|h| {
        let sh = Shape::from_file_bytes(bytes.len() - 8 + kb * INPUTS * h, buckets, kb)?;
        (sh.h == h).then_some(sh)
    })?;
    let (plain, shifts) = unpack(bytes, sh)?;
    Some((dequantize_scaled(&plain, sh, &shifts), sh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_file_round_trip_with_output_scales() {
        let sh = Shape { h: 32, buckets: 8, kb: 4, hd: 2 };
        let mut rng = Rng::new(3);
        let words: Vec<i16> = (0..sh.len()).map(|i| (rng.below(255) as i16 - 127) * if i < sh.ft_b() { 4 } else { 1 }).collect();
        let plain: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let shifts = [0, 1, 2, 3, 2, 1, 0, 3];
        let file = pack(&plain, sh, &shifts);
        assert_eq!(unpack(&file, sh).unwrap(), (plain.clone(), shifts));
        let (p, got) = load_compact(&file, 8, 4).unwrap();
        assert!(got == sh);
        let q = dequantize(&plain, sh);
        for (i, (a, b)) in p.iter().zip(&q).enumerate() {
            let s = if (sh.out_w()..sh.out_b()).contains(&i) { shifts[(i - sh.out_w()) / 64] } else { 0 };
            assert_eq!(*a, *b / (1 << s) as f32);
        }
        assert!(load_compact(&plain, 8, 4).is_none());
    }

    #[test]
    fn fit_integers_never_does_worse_than_rounding() {
        let (m, ns) = (41, 200);
        let mut rng = Rng::new(9);
        let mut r = |a: f64| rng.below(1 << 20) as f64 / (1 << 20) as f64 * a;
        let x: Vec<f64> = (0..m * ns).map(|i| if i % m == m - 1 { 1.0 } else { r(1.0) }).collect();
        let w: Vec<f32> = (0..m - 1).map(|i| if i == 0 { 1.9 } else { (r(1.0) - 0.5) as f32 }).collect();
        let mut gram = vec![0.0; m * m];
        for s in x.chunks(m) {
            for i in 0..m {
                for j in 0..m {
                    gram[i * m + j] += s[i] * s[j];
                }
            }
        }
        let f = fit_integers(&gram, m, &w, 1.0 / 128.0, 500, 1);
        assert!(f.obj[0] > f.obj[1] && f.obj[1] >= f.obj[2]);
        assert!(f.k.iter().all(|k| k.abs() <= 127));
        // The running objective is the true squared error.
        let e: f64 = x.chunks(m).map(|s| {
            let d: f64 = (0..m - 1).map(|i| s[i] * (f.k[i] as f64 / 128.0 - w[i] as f64)).sum::<f64>() + f.bias;
            d * d
        }).sum();
        assert!((e - f.obj[2]).abs() < 1e-6 * (1.0 + e), "{e} {}", f.obj[2]);
    }
}
