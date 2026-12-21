//! `fm-residual`: screen for the low-rank piece-pair (factorisation machine)
//! interaction term (ideas program C2, 21 Dec 2026) without a GPU run.
//!
//! A trained net is frozen; its output `o` (in `eval / SCALE` units, the
//! trainer's float forward) is computed once per position. Then only a small
//! residual term is fitted on held-out data, and the validation loss of
//! `sigmoid(o + y)` is compared with the frozen net's own loss on the same
//! positions:
//!
//! - `lin`: `y = sum_{f in X_0} c[0][f] + sum_{f in X_1} c[1][f]` (first-order
//!   control: any residual a per-feature bias can absorb, e.g. data shift);
//! - `fm`: `y = sum_h sum_k w[b][h][k] * s_h[k] * t_h[k]` with
//!   `s_h = sum_{f in X_h} U[f]`, `t_h = sum_{f in X_h} V[f]` (the C2 term:
//!   tables shared by both perspectives, readout per output bucket and half);
//! - `fmlin`: both. Pairwise structure the net misses shows as `fmlin`
//!   beating `lin` on the held-out positions.
//!
//! The frozen net already contains a rank-H quadratic form (SCReLU squares
//! of linear feature sums, and the pairwise head's products), so the
//! expected gain is small; this measures it.

use super::*;

#[derive(Clone, Copy)]
struct FSample {
    f: [[u16; 32]; 2],
    n: u8,
    bucket: u8,
    target: f32,
    base: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Lin,
    Fm,
    FmLin,
}

struct Model {
    nf: usize,
    r: usize,
    buckets: usize,
    mode: Mode,
    /// Layout: U [nf*r], V [nf*r], w [buckets*2*r], c [2*nf].
    p: Vec<f32>,
}

impl Model {
    fn u_off(&self) -> usize {
        0
    }
    fn v_off(&self) -> usize {
        self.nf * self.r
    }
    fn w_off(&self) -> usize {
        2 * self.nf * self.r
    }
    fn c_off(&self) -> usize {
        self.w_off() + self.buckets * 2 * self.r
    }
    fn len(&self) -> usize {
        self.c_off() + 2 * self.nf
    }
    fn fm(&self) -> bool {
        self.mode != Mode::Lin
    }
    fn lin(&self) -> bool {
        self.mode != Mode::Fm
    }
}

#[inline]
fn feat(f: u16, piece_only: bool) -> usize {
    if piece_only { f as usize % INPUTS } else { f as usize }
}

/// Residual `y` for one sample; fills `st` with `s_h`, `t_h` (len 4r).
#[inline]
fn resid(m: &Model, p: &[f32], s: &FSample, piece_only: bool, st: &mut [f32]) -> f32 {
    let r = m.r;
    let mut y = 0.0f32;
    for h in 0..2 {
        let fs = &s.f[h][..s.n as usize];
        if m.lin() {
            let c = &p[m.c_off() + h * m.nf..];
            for &f in fs {
                y += c[feat(f, piece_only)];
            }
        }
        if m.fm() {
            let (sv, tv) = st[h * 2 * r..(h + 1) * 2 * r].split_at_mut(r);
            sv.fill(0.0);
            tv.fill(0.0);
            for &f in fs {
                let o = feat(f, piece_only) * r;
                let (ur, vr) = (&p[m.u_off() + o..m.u_off() + o + r], &p[m.v_off() + o..m.v_off() + o + r]);
                for k in 0..r {
                    sv[k] += ur[k];
                    tv[k] += vr[k];
                }
            }
            let w = &p[m.w_off() + (s.bucket as usize * 2 + h) * r..][..r];
            for k in 0..r {
                y += w[k] * sv[k] * tv[k];
            }
        }
    }
    y
}

fn grad_sample(m: &Model, p: &[f32], s: &FSample, piece_only: bool, st: &mut [f32], g: &mut [f32]) -> f32 {
    let y = resid(m, p, s, piece_only, st);
    let pred = sigmoid(s.base + y);
    let err = pred - s.target;
    let gr = 2.0 * err * pred * (1.0 - pred);
    let r = m.r;
    for h in 0..2 {
        let fs = &s.f[h][..s.n as usize];
        if m.lin() {
            let co = m.c_off() + h * m.nf;
            for &f in fs {
                g[co + feat(f, piece_only)] += gr;
            }
        }
        if m.fm() {
            let sv = &st[h * 2 * r..h * 2 * r + r];
            let tv = &st[h * 2 * r + r..(h + 1) * 2 * r];
            let wo = m.w_off() + (s.bucket as usize * 2 + h) * r;
            let mut du = [0.0f32; 256];
            let mut dv = [0.0f32; 256];
            for k in 0..r {
                let w = p[wo + k];
                g[wo + k] += gr * sv[k] * tv[k];
                du[k] = gr * w * tv[k];
                dv[k] = gr * w * sv[k];
            }
            for &f in fs {
                let o = feat(f, piece_only) * r;
                for k in 0..r {
                    g[m.u_off() + o + k] += du[k];
                    g[m.v_off() + o + k] += dv[k];
                }
            }
        }
    }
    err * err
}

/// Per-position losses (frozen, with residual) over `set`.
fn losses(m: &Model, set: &[FSample], piece_only: bool, threads: usize) -> Vec<(f32, f32)> {
    let chunk = set.len().div_ceil(threads.max(1)).max(1);
    std::thread::scope(|sc| {
        let hs: Vec<_> = set
            .chunks(chunk)
            .map(|part| {
                sc.spawn(move || {
                    let mut st = vec![0.0f32; 4 * m.r.max(1)];
                    part.iter()
                        .map(|s| {
                            let d0 = sigmoid(s.base) - s.target;
                            let y = resid(m, &m.p, s, piece_only, &mut st);
                            let d1 = sigmoid(s.base + y) - s.target;
                            (d0 * d0, d1 * d1)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// Mean frozen loss, mean residual loss, mean difference and its block
/// standard error (blocks of `blk` consecutive positions: whole-game data is
/// correlated within a game, so per-position SEs would be too small).
fn summarise(l: &[(f32, f32)], blk: usize) -> (f64, f64, f64, f64) {
    let n = l.len() as f64;
    let l0 = l.iter().map(|x| x.0 as f64).sum::<f64>() / n;
    let l1 = l.iter().map(|x| x.1 as f64).sum::<f64>() / n;
    let means: Vec<f64> = l
        .chunks(blk)
        .filter(|c| c.len() == blk)
        .map(|c| c.iter().map(|x| (x.1 - x.0) as f64).sum::<f64>() / blk as f64)
        .collect();
    let k = means.len() as f64;
    let mu = means.iter().sum::<f64>() / k;
    let var = means.iter().map(|x| (x - mu) * (x - mu)).sum::<f64>() / (k - 1.0);
    (l0, l1, l1 - l0, (var / k).sqrt())
}

fn precompute(p: &[f32], sh: Shape, kl: &KingLayout, recs: &[Rec], lambda: f32, threads: usize) -> Vec<FSample> {
    let chunk = recs.len().div_ceil(threads.max(1)).max(1);
    std::thread::scope(|sc| {
        let hs: Vec<_> = recs
            .chunks(chunk)
            .map(|part| {
                sc.spawn(move || {
                    let mut acc = vec![0.0f32; 2 * sh.h];
                    part.iter()
                        .map(|r| {
                            let s = decode(r, lambda, sh.buckets, false, kl);
                            let base = forward(p, sh, &s, &mut acc);
                            FSample { f: s.f, n: s.n as u8, bucket: s.bucket as u8, target: s.target, base }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn read_any(path: &str, max: usize) -> Vec<Rec> {
    if packed::is_packed(Path::new(path)) {
        let mut out = Vec::new();
        packed::for_each_record(path, |r| {
            if out.len() < max {
                out.push(*r);
            }
        });
        out
    } else {
        read_recs_n(Path::new(path), max)
    }
}

fn save_cache(path: &str, a: &[FSample], b: &[FSample]) {
    let mut out = Vec::with_capacity((a.len() + b.len()) * 140 + 16);
    for set in [a, b] {
        out.extend_from_slice(&(set.len() as u64).to_le_bytes());
        for s in set {
            for h in 0..2 {
                for &f in &s.f[h] {
                    out.extend_from_slice(&f.to_le_bytes());
                }
            }
            out.push(s.n);
            out.push(s.bucket);
            out.extend_from_slice(&s.target.to_le_bytes());
            out.extend_from_slice(&s.base.to_le_bytes());
        }
    }
    std::fs::write(path, out).unwrap();
}

fn load_cache(path: &str) -> (Vec<FSample>, Vec<FSample>) {
    let bytes = std::fs::read(path).unwrap();
    let mut o = 0usize;
    let mut sets = Vec::new();
    for _ in 0..2 {
        let n = u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
        o += 8;
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            let mut s = FSample { f: [[0; 32]; 2], n: 0, bucket: 0, target: 0.0, base: 0.0 };
            for h in 0..2 {
                for k in 0..32 {
                    s.f[h][k] = u16::from_le_bytes([bytes[o], bytes[o + 1]]);
                    o += 2;
                }
            }
            s.n = bytes[o];
            s.bucket = bytes[o + 1];
            s.target = f32::from_le_bytes(bytes[o + 2..o + 6].try_into().unwrap());
            s.base = f32::from_le_bytes(bytes[o + 6..o + 10].try_into().unwrap());
            o += 10;
            v.push(s);
        }
        sets.push(v);
    }
    let b = sets.pop().unwrap();
    (sets.pop().unwrap(), b)
}

pub fn cmd_fm_residual(args: &[String]) {
    let (mut net, mut val) = (None, None);
    let mut data: Vec<String> = Vec::new();
    let (mut buckets, mut lambda, mut threads) = (8usize, 0.5f32, threads_default());
    let mut kl = NO_BUCKETS;
    let (mut data_n, mut val_split, mut rank, mut epochs) = (4_000_000usize, 0usize, 16usize, 3usize);
    let (mut lr, mut batch, mut seed, mut init) = (1e-3f32, 16384usize, 1u64, 0.01f32);
    let mut arms: Vec<(Mode, usize, bool)> = Vec::new();
    let mut piece_only = false;
    let mut blk = 1000usize;
    let mut cache: Option<String> = None;
    let mut val_n = usize::MAX;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut v = || it.next().unwrap().clone();
        match a.as_str() {
            "--net" => net = Some(PathBuf::from(v())),
            "--val" => val = Some(PathBuf::from(v())),
            "--data" => data.push(v()),
            "--data-n" => data_n = v().parse().unwrap(),
            "--val-split" => val_split = v().parse().unwrap(),
            "--buckets" => buckets = v().parse().unwrap(),
            "--king-buckets" => kl = KingLayout::by_name(&v()),
            "--lambda" => lambda = v().parse().unwrap(),
            "--threads" => threads = v().parse().unwrap(),
            "--rank" => rank = v().parse().unwrap(),
            "--epochs" => epochs = v().parse().unwrap(),
            "--lr" => lr = v().parse().unwrap(),
            "--batch" => batch = v().parse().unwrap(),
            "--seed" => seed = v().parse().unwrap(),
            "--init" => init = v().parse().unwrap(),
            "--block" => blk = v().parse().unwrap(),
            "--cache" => cache = Some(v()),
            "--val-n" => val_n = v().parse().unwrap(),
            "--piece-only" => piece_only = true,
            // `--arm lin` / `--arm fm:16` / `--arm fmlin:64`, repeatable: each
            // arm is fitted from scratch on the same frozen outputs.
            "--arm" => {
                let a = v();
                // A trailing `:p` (e.g. `fmlin:16:p`) indexes the term by piece-square only.
                let (a, po) = match a.strip_suffix(":p") {
                    Some(x) => (x.to_string(), true),
                    None => (a.clone(), false),
                };
                let (name, r) = a.split_once(':').unwrap_or((a.as_str(), ""));
                let mode = match name {
                    "lin" => Mode::Lin,
                    "fm" => Mode::Fm,
                    "fmlin" => Mode::FmLin,
                    m => panic!("--arm lin|fm:R|fmlin:R, not {m}"),
                };
                arms.push((mode, if r.is_empty() { rank } else { r.parse().unwrap() }, po || piece_only));
            }
            other => panic!("unknown option {other}"),
        }
    }
    assert!(rank <= 256);
    let t0 = Instant::now();
    let (p, sh) = load_net(&net.expect("--net"), buckets, kl.kb());
    let mut val_recs = read_any(val.expect("--val").to_str().unwrap(), val_n);
    // `--val-split k`: the first k validation records join the fit set; the
    // rest are the held-out evaluation set (val-g19 is whole games in order).
    let mut fit_recs: Vec<Rec> = val_recs.drain(..val_split.min(val_recs.len())).collect();
    for d in &data {
        let left = data_n.saturating_sub(fit_recs.len());
        fit_recs.extend(read_any(d, left));
    }
    println!(
        "net H={} buckets={} kb={} ({}); fit {} positions, held-out {} positions; read in {:.1}s",
        sh.h,
        sh.buckets,
        kl.kb(),
        kl.name,
        fit_recs.len(),
        val_recs.len(),
        t0.elapsed().as_secs_f64()
    );
    // `--cache file`: the frozen outputs are computed once and reused by
    // later runs with the same net / data / split (checked by counts only).
    let (fit, hold) = match &cache {
        Some(c) if Path::new(c).exists() => {
            let (a, b) = load_cache(c);
            assert_eq!((a.len(), b.len()), (fit_recs.len(), val_recs.len()), "cache {c} does not match the inputs");
            (a, b)
        }
        _ => {
            let a = precompute(&p, sh, kl, &fit_recs, lambda, threads);
            let b = precompute(&p, sh, kl, &val_recs, lambda, threads);
            if let Some(c) = &cache {
                save_cache(c, &a, &b);
            }
            (a, b)
        }
    };
    drop(fit_recs);
    drop(val_recs);
    drop(p);
    println!("frozen outputs computed in {:.1}s", t0.elapsed().as_secs_f64());

    if arms.is_empty() {
        arms.push((Mode::FmLin, rank, piece_only));
    }
    for (mode, rank, piece_only) in arms {
        let nf = if piece_only { INPUTS } else { kl.kb() * INPUTS };
        let r = if mode == Mode::Lin { 0 } else { rank };
        let mut m = Model { nf, r, buckets, mode, p: Vec::new() };
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        m.p = vec![0.0; m.len()];
        for i in 0..m.w_off() {
            m.p[i] = rng.uniform(init);
        }
        // w starts at zero: the residual is exactly 0 at step 0.
        println!(
            "arm {} rank {} features {} params {} lr {lr} batch {batch} epochs {epochs} lambda {lambda}",
            match mode {
                Mode::Lin => "lin",
                Mode::Fm => "fm",
                Mode::FmLin => "fmlin",
            },
            r,
            nf,
            m.len()
        );

        let np = m.len();
        let (mut am, mut av) = (vec![0.0f32; np], vec![0.0f32; np]);
        let (b1, b2, eps) = (0.9f32, 0.999f32, 1e-8f32);
        let mut step = 0i32;
        let mut order: Vec<u32> = (0..fit.len() as u32).collect();
        let mut grads: Vec<Vec<f32>> = (0..threads).map(|_| vec![0.0f32; np]).collect();
        let steps_total = (epochs * fit.len().div_ceil(batch)) as f32;
        for ep in 1..=epochs {
            shuffle(&mut order, &mut rng);
            let mut tl = 0.0f64;
            for bi in order.chunks(batch) {
                let per = bi.len().div_ceil(threads);
                let (mm, fitr) = (&m, &fit);
                let parts: Vec<f64> = std::thread::scope(|sc| {
                    let hs: Vec<_> = bi
                        .chunks(per)
                        .zip(grads.iter_mut())
                        .map(|(idx, g)| {
                            sc.spawn(move || {
                                g.fill(0.0);
                                let mut st = vec![0.0f32; 4 * mm.r.max(1)];
                                let mut l = 0.0f64;
                                for &i in idx {
                                    l += grad_sample(mm, &mm.p, &fitr[i as usize], piece_only, &mut st, g) as f64;
                                }
                                l
                            })
                        })
                        .collect();
                    hs.into_iter().map(|h| h.join().unwrap()).collect()
                });
                tl += parts.iter().sum::<f64>();
                step += 1;
                // Linear LR decay to 0 over the run.
                let lr_t = lr * (1.0 - (step as f32 - 1.0) / steps_total);
                let inv = 1.0 / bi.len() as f32;
                let (c1, c2) = (1.0 - b1.powi(step), 1.0 - b2.powi(step));
                let used = bi.len().div_ceil(per);
                for j in 0..np {
                    let mut gj = 0.0f32;
                    for g in &grads[..used] {
                        gj += g[j];
                    }
                    gj *= inv;
                    am[j] = b1 * am[j] + (1.0 - b1) * gj;
                    av[j] = b2 * av[j] + (1.0 - b2) * gj * gj;
                    m.p[j] -= lr_t * (am[j] / c1) / ((av[j] / c2).sqrt() + eps);
                }
            }
            let l = losses(&m, &hold, piece_only, threads);
            let (l0, l1, d, se) = summarise(&l, blk);
            println!(
                "epoch {ep} fit-loss {:.6} | held-out frozen {l0:.6} resid {l1:.6} delta {d:+.6} se {se:.6} ({:.1}s)",
                tl / fit.len() as f64,
                t0.elapsed().as_secs_f64()
            );
        }
    }
}
