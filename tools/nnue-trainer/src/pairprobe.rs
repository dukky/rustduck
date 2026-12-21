//! `pairprobe`: does an explicit piece-pair term explain what a trained net
//! leaves unexplained? (ideas program, 21 Dec 2026; research tool, not used
//! by training.)
//!
//! The net is frozen: its output `o` (logit units, eval = 400 o) is computed
//! once per record and cached. Small models are then fitted on top of it by
//! Adam on the trainer's loss, `(sigmoid(z) - target)^2`, and scored on
//! held-out files:
//!
//! - `c0`:   z = a_b o + c_b                       (per output bucket b; 16 params)
//! - `c1`:   c0 + sum_i P[f_i]                     (stm-relative piece-square, 768)
//! - `rel`:  c1 + s_b sum_{i<j} R[rel(i, j)]       (pair table by the two pieces'
//!           kinds (own/their x 6, side-to-move relative), rank offset and
//!           |file offset|: 8,688 entries, left-right symmetric)
//! - `abs`:  c1 + s_b sum_{i<j} A[f_i, f_j]        (full pair table, 768 x 768 / 2)
//!
//! The gain of `rel`/`abs` over `c1` on held-out data is what a pair term
//! could add on top of this net if trained jointly at least as well as the
//! net already fits (a residual probe: joint training may differ).
//!
//!   nnue-trainer pairprobe --net plain.bin --king-buckets kb16m-s4 --buckets 8 \
//!     --train a.bin,b.bin --val val-g19.bin[,val-g10.bin] --cache DIR \
//!     --models c0,c1,rel --epochs 4 --threads 2

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// `--radius r`: only pairs within Chebyshev distance r (0 = all).
static RADIUS: AtomicUsize = AtomicUsize::new(0);

#[inline]
fn near(sa: u8, sb: u8) -> bool {
    let r = RADIUS.load(Relaxed);
    r == 0 || ((sa >> 3) as i32 - (sb >> 3) as i32).unsigned_abs().max(((sa & 7) as i32 - (sb & 7) as i32).unsigned_abs()) as usize <= r
}

/// Unordered pairs of distinct kinds (66) x rank offset -7..7 (15) x |file offset| 0..7 (8),
/// then same-kind pairs (12) x |rank offset| (8) x |file offset| (8).
pub const REL_N: usize = 66 * 120 + 12 * 64;

/// Canonical index of the pair (kind a at square sa, kind b at sb), kinds
/// 0..12 (own 0..5, their 6..11), squares side-to-move relative.
#[inline]
pub fn rel_index(a: usize, sa: usize, b: usize, sb: usize) -> usize {
    let dr = (sb >> 3) as i32 - (sa >> 3) as i32;
    let df = ((sb & 7) as i32 - (sa & 7) as i32).unsigned_abs() as usize;
    if a == b {
        return 66 * 120 + a * 64 + dr.unsigned_abs() as usize * 8 + df;
    }
    let (lo, hi, dr) = if a < b { (a, b, dr) } else { (b, a, -dr) };
    // Index of the unordered pair (lo < hi) among the 66.
    let p = lo * (23 - lo) / 2 + (hi - lo - 1);
    p * 120 + (dr + 7) as usize * 8 + df
}

/// Side-to-move relative pieces of a record: (kind 0..12, square), the output bucket, target, stm.
fn pieces(r: &Rec, buckets: usize, lambda: f32) -> (Vec<(u8, u8)>, usize, f32) {
    let mut occ = u64::from_le_bytes(r[..8].try_into().unwrap());
    let stm_black = r[27] == 1;
    let mut v = Vec::with_capacity(32);
    let mut n = 0;
    while occ != 0 {
        let sq = occ.trailing_zeros() as u8;
        occ &= occ - 1;
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        let black = nib >> 3 == 1;
        let kind = nib & 7;
        let k = if black == stm_black { kind } else { 6 + kind };
        v.push((k, if stm_black { sq ^ 56 } else { sq }));
        n += 1;
    }
    let score = i16::from_le_bytes([r[24], r[25]]) as f32;
    let (mut wdl, mut sc) = (r[26] as f32 / 2.0, score);
    if stm_black {
        wdl = 1.0 - wdl;
        sc = -sc;
    }
    (v, out_bucket(n, buckets), lambda * wdl + (1.0 - lambda) * sigmoid(sc / SCALE))
}

#[derive(Clone, Copy, PartialEq)]
enum Model {
    C0,
    C1,
    Rel,
    Abs,
}

struct Layout {
    nb: usize,
    // offsets: a[nb], c[nb], s[nb], psqt[768], pair[...]
    psqt: usize,
    pair: usize,
    len: usize,
}

impl Layout {
    fn new(nb: usize, m: Model) -> Self {
        let psqt = 3 * nb;
        let pair = psqt + 768;
        let np = match m {
            Model::Rel => REL_N,
            Model::Abs => 768 * 768,
            _ => 0,
        };
        Layout { nb, psqt, pair, len: pair + np }
    }
}

/// z and, with `g`, accumulates dloss/dparam (scaled by 1) into `g`; returns squared error.
#[inline]
fn step(m: Model, ly: &Layout, p: &[f32], o: f32, ps: &[(u8, u8)], b: usize, t: f32, g: Option<&mut [f32]>) -> f64 {
    let mut z = p[b] * o + p[ly.nb + b];
    let use_psqt = m != Model::C0;
    if use_psqt {
        for &(k, s) in ps {
            z += p[ly.psqt + k as usize * 64 + s as usize];
        }
    }
    let mut pair = 0.0f32;
    let sb = p[2 * ly.nb + b];
    match m {
        Model::Rel => {
            for i in 0..ps.len() {
                for j in i + 1..ps.len() {
                    if !near(ps[i].1, ps[j].1) {
                        continue;
                    }
                    pair += p[ly.pair + rel_index(ps[i].0 as usize, ps[i].1 as usize, ps[j].0 as usize, ps[j].1 as usize)];
                }
            }
        }
        Model::Abs => {
            for i in 0..ps.len() {
                let fi = ps[i].0 as usize * 64 + ps[i].1 as usize;
                for j in i + 1..ps.len() {
                    let fj = ps[j].0 as usize * 64 + ps[j].1 as usize;
                    let (lo, hi) = if fi < fj { (fi, fj) } else { (fj, fi) };
                    pair += p[ly.pair + lo * 768 + hi];
                }
            }
        }
        _ => {}
    }
    z += sb * pair;
    let pred = sigmoid(z);
    let err = pred - t;
    if let Some(g) = g {
        let dz = 2.0 * err * pred * (1.0 - pred);
        g[b] += dz * o;
        g[ly.nb + b] += dz;
        if use_psqt {
            for &(k, s) in ps {
                g[ly.psqt + k as usize * 64 + s as usize] += dz;
            }
        }
        if m == Model::Rel || m == Model::Abs {
            g[2 * ly.nb + b] += dz * pair;
            let dp = dz * sb;
            for i in 0..ps.len() {
                for j in i + 1..ps.len() {
                    if m == Model::Rel && !near(ps[i].1, ps[j].1) {
                        continue;
                    }
                    let idx = if m == Model::Rel {
                        rel_index(ps[i].0 as usize, ps[i].1 as usize, ps[j].0 as usize, ps[j].1 as usize)
                    } else {
                        let fi = ps[i].0 as usize * 64 + ps[i].1 as usize;
                        let fj = ps[j].0 as usize * 64 + ps[j].1 as usize;
                        let (lo, hi) = if fi < fj { (fi, fj) } else { (fj, fi) };
                        lo * 768 + hi
                    };
                    g[ly.pair + idx] += dp;
                }
            }
        }
    }
    (err * err) as f64
}

/// Net outputs for a record file, cached in `cache/<name>.out` (f32 LE).
fn outputs(p: &[f32], sh: Shape, kl: &KingLayout, path: &Path, cache: &Path, threads: usize) -> (Vec<Rec>, Vec<f32>) {
    let recs = read_recs(path);
    let cp = cache.join(format!("{}.out", path.file_name().unwrap().to_string_lossy()));
    if let Ok(b) = std::fs::read(&cp) {
        if b.len() == recs.len() * 4 {
            let o = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
            return (recs, o);
        }
    }
    let t0 = Instant::now();
    let chunk = recs.len().div_ceil(threads);
    let o: Vec<f32> = std::thread::scope(|sc| {
        let hs: Vec<_> = recs
            .chunks(chunk)
            .map(|part| {
                sc.spawn(move || {
                    let mut acc = vec![0.0f32; 2 * sh.h];
                    part.iter().map(|r| forward(p, sh, &decode(r, 0.5, sh.buckets, false, kl), &mut acc)).collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let mut b = Vec::with_capacity(o.len() * 4);
    for x in &o {
        b.extend_from_slice(&x.to_le_bytes());
    }
    std::fs::write(&cp, b).unwrap();
    eprintln!("{}: {} outputs in {:.0}s", path.display(), o.len(), t0.elapsed().as_secs_f64());
    (recs, o)
}

struct Set {
    name: String,
    ps: Vec<Vec<(u8, u8)>>,
    b: Vec<u8>,
    t: Vec<f32>,
    o: Vec<f32>,
}

fn load_set(name: String, files: &[(Vec<Rec>, Vec<f32>)], buckets: usize, lambda: f32) -> Set {
    let mut s = Set { name, ps: vec![], b: vec![], t: vec![], o: vec![] };
    for (recs, o) in files {
        for (r, &x) in recs.iter().zip(o) {
            let (v, b, t) = pieces(r, buckets, lambda);
            s.ps.push(v);
            s.b.push(b as u8);
            s.t.push(t);
            s.o.push(x);
        }
    }
    s
}

fn loss_on(m: Model, ly: &Layout, p: &[f32], s: &Set, threads: usize) -> f64 {
    let n = s.o.len();
    let chunk = n.div_ceil(threads);
    let parts: Vec<f64> = std::thread::scope(|sc| {
        (0..threads)
            .map(|k| {
                sc.spawn(move || {
                    let (lo, hi) = (k * chunk, ((k + 1) * chunk).min(n));
                    (lo..hi).map(|i| step(m, ly, p, s.o[i], &s.ps[i], s.b[i] as usize, s.t[i], None)).sum::<f64>()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect()
    });
    parts.iter().sum::<f64>() / n as f64
}

pub fn cmd_pairprobe(args: &[String]) {
    let (mut net, mut buckets, mut kl, mut threads) = (None, 8usize, NO_BUCKETS, 2usize);
    let (mut train, mut val, mut cache) = (vec![], vec![], PathBuf::from("."));
    let (mut models, mut epochs, mut lr, mut lambda, mut batch, mut wd) =
        (vec![Model::C0, Model::C1, Model::Rel], 4usize, 1e-3f32, 0.5f32, 16384usize, 0.0f32);
    let mut seed = 1u64;
    let mut it = args.iter();
    let list = |s: &String| s.split(',').map(PathBuf::from).collect::<Vec<_>>();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--net" => net = Some(PathBuf::from(it.next().unwrap())),
            "--buckets" => buckets = it.next().unwrap().parse().unwrap(),
            "--king-buckets" => kl = KingLayout::by_name(it.next().unwrap()),
            "--threads" => threads = it.next().unwrap().parse().unwrap(),
            "--train" => train = list(it.next().unwrap()),
            "--val" => val = list(it.next().unwrap()),
            "--cache" => cache = PathBuf::from(it.next().unwrap()),
            "--epochs" => epochs = it.next().unwrap().parse().unwrap(),
            "--lr" => lr = it.next().unwrap().parse().unwrap(),
            "--wd" => wd = it.next().unwrap().parse().unwrap(),
            "--lambda" => lambda = it.next().unwrap().parse().unwrap(),
            "--batch" => batch = it.next().unwrap().parse().unwrap(),
            "--radius" => RADIUS.store(it.next().unwrap().parse().unwrap(), Relaxed),
            "--seed" => seed = it.next().unwrap().parse().unwrap(),
            "--models" => {
                models = it
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|m| match m {
                        "c0" => Model::C0,
                        "c1" => Model::C1,
                        "rel" => Model::Rel,
                        "abs" => Model::Abs,
                        _ => panic!("unknown model {m}"),
                    })
                    .collect()
            }
            other => panic!("unknown option {other}"),
        }
    }
    let (p, sh) = load_net(&net.expect("--net"), buckets, kl.kb());
    std::fs::create_dir_all(&cache).unwrap();
    let tr: Vec<_> = train.iter().map(|f| outputs(&p, sh, kl, f, &cache, threads)).collect();
    let tr = load_set("train".into(), &tr, buckets, lambda);
    let vals: Vec<Set> = val
        .iter()
        .map(|f| {
            let x = outputs(&p, sh, kl, f, &cache, threads);
            load_set(f.file_name().unwrap().to_string_lossy().into(), &[x], buckets, lambda)
        })
        .collect();
    drop(p);
    for s in std::iter::once(&tr).chain(&vals) {
        let raw: f64 = s.o.iter().zip(&s.t).map(|(&o, &t)| ((sigmoid(o) - t) as f64).powi(2)).sum::<f64>() / s.o.len() as f64;
        println!("{}: {} positions, net loss {raw:.6}", s.name, s.o.len());
    }
    let n = tr.o.len();
    for &m in &models {
        let ly = Layout::new(buckets, m);
        let mut p = vec![0.0f32; ly.len];
        p[..buckets].fill(1.0); // a_b
        p[2 * buckets..3 * buckets].fill(1.0); // s_b
        let (mut mo, mut vo) = (vec![0.0f32; ly.len], vec![0.0f32; ly.len]);
        let mut order: Vec<u32> = (0..n as u32).collect();
        let mut rng = Rng::new(seed);
        let (b1, b2, eps) = (0.9f32, 0.999f32, 1e-8f32);
        let mut t = 0i32;
        let steps = epochs * n.div_ceil(batch);
        let t0 = Instant::now();
        for ep in 0..epochs {
            shuffle(&mut order, &mut rng);
            let mut tl = 0.0f64;
            for mb in order.chunks(batch) {
                let chunk = mb.len().div_ceil(threads);
                let (pr, lyr, trr) = (&p, &ly, &tr);
                let gs: Vec<(Vec<f32>, f64)> = std::thread::scope(|sc| {
                    mb.chunks(chunk)
                        .map(|part| {
                            sc.spawn(move || {
                                let mut g = vec![0.0f32; lyr.len];
                                let mut l = 0.0;
                                for &i in part {
                                    let i = i as usize;
                                    l += step(m, lyr, pr, trr.o[i], &trr.ps[i], trr.b[i] as usize, trr.t[i], Some(&mut g));
                                }
                                (g, l)
                            })
                        })
                        .collect::<Vec<_>>()
                        .into_iter()
                        .map(|h| h.join().unwrap())
                        .collect()
                });
                t += 1;
                // Cosine-free linear decay to lr/10 over the run.
                let lr_t = lr * (1.0 - 0.9 * (t as f32 / steps as f32));
                let inv = 1.0 / mb.len() as f32;
                let (c1, c2) = (1.0 - b1.powi(t), 1.0 - b2.powi(t));
                for k in 0..ly.len {
                    let mut gk = 0.0;
                    for (g, _) in &gs {
                        gk += g[k];
                    }
                    if gk == 0.0 && wd == 0.0 {
                        continue; // sparse rows: lazy (no momentum decay for untouched entries)
                    }
                    gk *= inv;
                    mo[k] = b1 * mo[k] + (1.0 - b1) * gk;
                    vo[k] = b2 * vo[k] + (1.0 - b2) * gk * gk;
                    p[k] -= lr_t * ((mo[k] / c1) / ((vo[k] / c2).sqrt() + eps) + wd * p[k]);
                }
                tl += gs.iter().map(|x| x.1).sum::<f64>();
            }
            let vl: Vec<String> = vals.iter().map(|s| format!("{} {:.6}", s.name, loss_on(m, &ly, &p, s, threads))).collect();
            println!(
                "model {:?} epoch {} train {:.6} | {} | {:.0}s",
                ["c0", "c1", "rel", "abs"][m as usize],
                ep + 1,
                tl / n as f64,
                vl.join(" | "),
                t0.elapsed().as_secs_f64()
            );
        }
        let sbs: Vec<String> = (0..buckets).map(|b| format!("{:.3}/{:.3}/{:.3}", p[b], p[buckets + b], p[2 * buckets + b])).collect();
        println!("  a/c/s per bucket: {}", sbs.join(" "));
        if m == Model::Rel {
            // Largest pair weights, in cp.
            let mut top: Vec<(f32, usize)> = (0..REL_N).map(|i| (p[ly.pair + i], i)).collect();
            top.sort_by(|x, y| y.0.abs().partial_cmp(&x.0.abs()).unwrap());
            let mut out = File::create(cache.join("rel-weights.txt")).unwrap();
            for &(w, i) in &top {
                writeln!(out, "{i} {:.2}", w * SCALE).unwrap();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rel_index_is_symmetric_and_in_range() {
        let mut seen = vec![false; REL_N];
        for a in 0..12 {
            for b in 0..12 {
                for sa in 0..64 {
                    for sb in 0..64 {
                        if a == b && sa == sb {
                            continue;
                        }
                        let i = rel_index(a, sa, b, sb);
                        assert!(i < REL_N);
                        assert_eq!(i, rel_index(b, sb, a, sa));
                        // Left-right mirror of both squares: same index.
                        assert_eq!(i, rel_index(a, sa ^ 7, b, sb ^ 7));
                        seen[i] = true;
                    }
                }
            }
        }
        // Every distinct-kind slot is reachable; same-kind (0,0) offsets are not.
        assert!(seen[..66 * 120].iter().all(|&x| x));
    }
}
