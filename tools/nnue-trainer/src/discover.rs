//! Prices new rows of the accumulator without training them (docs/discover-inputs-2027-01-01.md).
//!
//! For a trained net: g = dLoss/dy, c = the curvature of the loss in y (Gauss-Newton), J = dy/da for each of the two
//! accumulators. A row x that holds in n cases with G = sum of g J over them lowers the loss by G' M^-1 G / (2 n), where
//! M = mean of c J J' (one matrix for all rows, plus a ridge). G is kept in coordinates u = M^-1/2 J, apart for two
//! halves of the GAMES (chunks), so that G1.G2 has no noise term: gain = 2 G1.G2 / n.
//!
//! `sieve --net N --buckets 8 --king-buckets L [rows' flags] --data F.. --stride S --positions M --space 1|2|4 --out O`
//! writes, for each fact seen at least `--least` times, 32 bytes: id, n, effective n, G1.G1, G2.G2, G1.G2 (f32), two zeros.
//! `pick ... --rows IDS --out O`: the G of the listed facts and how often they occur together; then chooses facts one after
//! the other by what each adds to those already chosen; choice and reported gain both use G1.G2, so the gain of a chosen set is
//! flattered and only a fit on other positions counts.

use super::*;
use found::{CTRL, PAIRS, TRI};
use packed::PackedFile;
use std::fs::File;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

struct Opts {
    net: PathBuf,
    kl: &'static KingLayout,
    buckets: usize,
    data: Vec<PathBuf>,
    stride: usize,
    positions: usize,
    k: usize,
    ridge: f64,
    space: u8,
    out: String,
    rows: String,
    least: u32,
    threads: usize,
    donor: bool,
    /// Chunks of the drawn order that are passed over: those that earlier runs used.
    skip: usize,
}

fn options(args: &[String]) -> Opts {
    let mut o = Opts { net: PathBuf::new(), kl: NO_BUCKETS, buckets: 8, data: vec![], stride: 4, positions: 1 << 24, k: 128, ridge: 0.3, space: 1, out: String::new(), rows: String::new(), least: 200, threads: 4, donor: false, skip: 0 };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut v = || it.next().unwrap_or_else(|| panic!("missing value for {a}")).clone();
        match a.as_str() {
            "--net" => o.net = v().into(),
            "--buckets" => o.buckets = v().parse().unwrap(),
            "--king-buckets" => o.kl = KingLayout::by_name(&v()),
            "--data" => o.data.push(v().into()),
            "--stride" => o.stride = v().parse().unwrap(),
            "--positions" => o.positions = v().parse().unwrap(),
            "--dirs" => o.k = v().parse().unwrap(),
            "--ridge" => o.ridge = v().parse().unwrap(),
            "--space" => o.space = v().parse().unwrap(),
            "--out" => o.out = v(),
            "--rows" => o.rows = v(),
            "--least" => o.least = v().parse().unwrap(),
            "--threads" => o.threads = v().parse().unwrap(),
            // Facts of another position with as many men (`--hot-donor` gives the file).
            "--shuffled" => o.donor = true,
            "--skip-chunks" => o.skip = v().parse().unwrap(),
            other => panic!("unknown option {other}"),
        }
    }
    o
}

type Plant = (usize, usize, i32, i32, f32);
/// `--plant-at`: `kind own,kind enemy,files,ranks,size`, more of them after semicolons: each adds size * (own pairs at that
/// offset - the other side's) to the target's logit.
pub static PLANT: std::sync::OnceLock<Vec<Plant>> = std::sync::OnceLock::new();
pub fn plant_arg(s: &str) -> Vec<Plant> {
    s.split(';')
        .map(|s| {
            let v: Vec<f32> = s.split(',').map(|x| x.parse().expect("--plant-at k1,k2,df,dr,size;...")).collect();
            (v[0] as usize, v[1] as usize, v[2] as i32, v[3] as i32, v[4])
        })
        .collect()
}
/// Pairs (own man of kind k1, enemy one of kind k2) with the enemy `df` files and `dr` ranks away, or mirrored.
fn plant_count(bb: &[[u64; 6]; 2], p: Plant) -> f32 {
    let (mut x, mut n) = (bb[0][p.0], 0);
    while x != 0 {
        let s = x.trailing_zeros() as i32;
        x &= x - 1;
        for df in [p.2, -p.2].into_iter().take(if p.2 == 0 { 1 } else { 2 }) {
            let (f, r) = (s % 8 + df, s / 8 + p.3);
            n += ((0..8).contains(&f) && (0..8).contains(&r) && bb[1][p.1] >> (r * 8 + f) & 1 == 1) as i32;
        }
    }
    n as f32
}
pub fn planted(r: &Rec, ps: &[Plant]) -> f32 {
    let (a, b) = (hot::seen(r, 0), hot::seen(r, 1));
    ps.iter().map(|&p| p.4 * (plant_count(&a, p) - plant_count(&b, p))).sum()
}

/// The net's slopes for one position: y, g, c, J (2 H).
struct Net<'a> {
    p: &'a [f32],
    sh: Shape,
    w1t: Vec<f32>,
    kl: &'static KingLayout,
}
impl Net<'_> {
    fn slopes(&self, r: &Rec, acc: &mut [f32], j: &mut [f32]) -> (f32, f32) {
        let (sh, h) = (self.sh, self.sh.h);
        let s = decode(r, 0.5, sh.buckets, false, self.kl);
        let (fw, fb) = (&self.p[..sh.ft_b()], &self.p[sh.ft_b()..sh.ft_b() + h]);
        for side in 0..2 {
            let a = &mut acc[side * h..(side + 1) * h];
            a.copy_from_slice(fb);
            for &f in &s.f[side][..s.n] {
                for (x, w) in a.iter_mut().zip(&fw[f as usize * h..][..h]) {
                    *x += *w;
                }
            }
        }
        if sh.rel_len() > 0 {
            let mut rl = rel::Rels::NONE;
            rel::fill(&s, &mut rl);
            rel::add(&self.p[sh.rel_off()..sh.len()], h, &rl, acc);
        }
        let n = sh.head_in() * H1;
        let t = &self.w1t[s.bucket * n..(s.bucket + 1) * n];
        let mut scr = [0.0; HS];
        let y = self.p[sh.out_b() + s.bucket] + head_fwd_acc(self.p, sh, s.bucket, acc, Some(t), &mut scr, &s.t[..s.nt]);
        head_backward(self.p, sh, s.bucket, 1.0, &mut scr);
        let dz: [f32; H1] = scr[H1 + H2..2 * H1 + H2].try_into().unwrap();
        let half = h / 2;
        for side in 0..2 {
            for i in 0..half {
                let row: &[f32; H1] = t[(side * half + i) * H1..][..H1].try_into().unwrap();
                let mut e = 0.0;
                for k in 0..H1 {
                    e += dz[k] * row[k];
                }
                let (a, b) = (acc[side * h + i], acc[side * h + i + half]);
                j[side * h + i] = pw_dacc(a, 0.0, e, b.clamp(0.0, 1.0));
                j[side * h + i + half] = pw_dacc(b, 0.0, e, a.clamp(0.0, 1.0));
            }
        }
        let q = sigmoid(y);
        (2.0 * (q - s.target) * q * (1.0 - q), 2.0 * (q * (1.0 - q)).powi(2))
    }
}

/// Eigenvalues (falling) and vectors (rows) of a symmetric matrix, by Jacobi's rotations.
fn eigen(a: &mut [f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut v = vec![0.0; n * n];
    (0..n).for_each(|i| v[i * n + i] = 1.0);
    for _ in 0..30 {
        let off: f64 = (0..n).map(|i| (0..i).map(|j| a[i * n + j] * a[i * n + j]).sum::<f64>()).sum();
        let diag: f64 = (0..n).map(|i| a[i * n + i] * a[i * n + i]).sum();
        if off < 1e-18 * diag {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let x = a[p * n + q];
                if x * x < 1e-24 * (a[p * n + p] * a[q * n + q]).abs() {
                    continue;
                }
                let th = (a[q * n + q] - a[p * n + p]) / (2.0 * x);
                let t = th.signum() / (th.abs() + (th * th + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                // Rows p and q, then the same columns; the matrix stays symmetric.
                let rot = |m: &mut [f64]| {
                    let (lo, hi) = m.split_at_mut(q * n);
                    for (x, y) in lo[p * n..p * n + n].iter_mut().zip(&mut hi[..n]) {
                        (*x, *y) = (c * *x - s * *y, s * *x + c * *y);
                    }
                };
                rot(a);
                for i in 0..n {
                    let (x, y) = (a[i * n + p], a[i * n + q]);
                    (a[i * n + p], a[i * n + q]) = (c * x - s * y, s * x + c * y);
                }
                rot(&mut v);
            }
        }
    }
    let mut ix: Vec<usize> = (0..n).collect();
    ix.sort_by(|&x, &y| a[y * n + y].total_cmp(&a[x * n + x]));
    (ix.iter().map(|&i| a[i * n + i]).collect(), ix.iter().flat_map(|&i| v[i * n..(i + 1) * n].to_vec()).collect())
}

#[derive(Clone, Copy)]
struct SendPtr<T>(*mut T);
unsafe impl<T> Send for SendPtr<T> {}
unsafe impl<T> Sync for SendPtr<T> {}
impl<T> SendPtr<T> {
    fn at(self, i: usize) -> *mut T {
        unsafe { self.0.add(i) }
    }
}

/// A position ready for the sums: both boards, and both rows' parts g u (K values each).
struct Ready {
    bb: Vec<[[[u64; 6]; 2]; 2]>,
    u: Vec<f32>,
    half: usize,
    loss: f64,
}

/// Reads the chosen positions chunk by chunk; `f(four chunks ready)` in order. Returns positions used.
fn walk(o: &Opts, net: &Net, proj: &[f32], mut f: impl FnMut(&[Ready])) -> (usize, f64) {
    let files: Vec<PackedFile> = stream::expand(&o.data).iter().map(|p| PackedFile::open(p).unwrap()).collect();
    let mut order: Vec<(usize, usize)> = files.iter().enumerate().flat_map(|(i, p)| (0..p.chunks.len()).map(move |c| (i, c))).collect();
    shuffle(&mut order, &mut Rng::new(77));
    let (mut used, mut loss, mut at) = (0, 0.0, o.skip);
    let (h, k) = (net.sh.h, o.k);
    while used < o.positions && at < order.len() {
        let part = &order[at..(at + o.threads * 2).min(order.len())];
        let next = AtomicUsize::new(0);
        let done: std::sync::Mutex<Vec<(usize, Ready)>> = Default::default();
        std::thread::scope(|sc| {
            for _ in 0..o.threads {
                sc.spawn(|| {
                    let (mut buf, mut recs) = (vec![], vec![]);
                    let (mut acc, mut j) = (vec![0.0; 2 * h], vec![0.0; 2 * h]);
                    loop {
                        let i = next.fetch_add(1, Relaxed);
                        if i >= part.len() {
                            break;
                        }
                        recs.clear();
                        let (fi, c) = part[i];
                        files[fi].read_chunk(&File::open(&files[fi].path).unwrap(), c, &mut buf, &mut recs).unwrap();
                        let mut rd = Ready { bb: vec![], u: vec![], half: (at + i) & 1, loss: 0.0 };
                        let mut rng = Rng::new((at + i) as u64 * 977 + 5);
                        for r in recs.iter().skip((at + i) % o.stride).step_by(o.stride) {
                            let x = (rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
                            if x < wdl_skip_prob(r, 4.0) {
                                continue;
                            }
                            let (g, _) = net.slopes(r, &mut acc, &mut j);
                            let from = if o.donor { hot::source(r) } else { r };
                            rd.bb.push([hot::seen(from, 0), hot::seen(from, 1)]);
                            for side in 0..2 {
                                let js = &j[side * h..(side + 1) * h];
                                for d in 0..k {
                                    // Eight sums at a time, which the compiler makes a vector.
                                    let mut s = [0.0f32; 8];
                                    for (x, y) in proj[d * h..(d + 1) * h].chunks_exact(8).zip(js.chunks_exact(8)) {
                                        for l in 0..8 {
                                            s[l] += x[l] * y[l];
                                        }
                                    }
                                    rd.u.push(g * s.iter().sum::<f32>());
                                }
                            }
                            rd.loss += g as f64 * g as f64;
                        }
                        done.lock().unwrap().push((i, rd));
                    }
                });
            }
        });
        let mut v = done.into_inner().unwrap();
        v.sort_by_key(|x| x.0);
        let v: Vec<Ready> = v.into_iter().map(|x| x.1).collect();
        f(&v);
        used += v.iter().map(|x| x.bb.len()).sum::<usize>();
        loss += v.iter().map(|x| x.loss).sum::<f64>();
        at += part.len();
    }
    println!("chunks {} to {at} of {}", o.skip, order.len());
    (used, loss)
}

/// M = mean of c J J' over both sides, and the matrix that turns J into u; the loss itself.
fn metric(o: &Opts, net: &Net) -> Vec<f32> {
    let h = net.sh.h;
    let mut recs = vec![];
    for p in stream::expand(&o.data) {
        let pf = PackedFile::open(&p).unwrap();
        let (mut b, mut r) = (vec![], vec![]);
        pf.read_chunk(&File::open(&p).unwrap(), pf.chunks.len() / 2, &mut b, &mut r).unwrap();
        recs.extend(r.into_iter().step_by(8));
    }
    let n = recs.len();
    let parts: Vec<(Vec<f64>, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = recs
            .chunks(n.div_ceil(o.threads))
            .map(|rs| {
                sc.spawn(move || {
                    let (mut m, mut acc, mut j, mut l) = (vec![0.0f64; h * h], vec![0.0; 2 * h], vec![0.0; 2 * h], 0.0);
                    let mut f32m = vec![0.0f32; h * h];
                    for (i, r) in rs.iter().enumerate() {
                        let (g, c) = net.slopes(r, &mut acc, &mut j);
                        // err^2 = (g / 2 q (1 - q))^2 = g^2 / (2 c)
                        l += (g * g / (2.0 * c).max(1e-12)) as f64;
                        for side in 0..2 {
                            let js = &j[side * h..(side + 1) * h];
                            for a in 0..h {
                                let x = c * js[a];
                                if x != 0.0 {
                                    for (y, z) in f32m[a * h..(a + 1) * h].iter_mut().zip(js) {
                                        *y += x * z;
                                    }
                                }
                            }
                        }
                        if i % 512 == 511 || i + 1 == rs.len() {
                            m.iter_mut().zip(&mut f32m).for_each(|(a, b)| {
                                *a += *b as f64;
                                *b = 0.0;
                            });
                        }
                    }
                    (m, l)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut m = vec![0.0; h * h];
    parts.iter().for_each(|p| m.iter_mut().zip(&p.0).for_each(|(a, b)| *a += b / (2 * n) as f64));
    let (val, vec) = eigen(&mut m, h);
    let all: f64 = val.iter().sum();
    let mean = all / h as f64;
    println!("slopes: {n} positions, loss {:.6}, {} of {h} directions hold {:.1}% of the curvature, ridge {:.3e}", parts.iter().map(|p| p.1).sum::<f64>() / n as f64, o.k, 100.0 * val[..o.k].iter().sum::<f64>() / all, o.ridge * mean);
    (0..o.k).flat_map(|d| vec[d * h..(d + 1) * h].iter().map(|x| (x / (val[d] + o.ridge * mean).sqrt()) as f32).collect::<Vec<_>>()).collect()
}

fn setup(o: &Opts) -> (Vec<f32>, Shape) {
    assert!(o.data.len() > 0 && o.k % 8 == 0);
    load_net(&o.net, o.buckets, o.kl.kb())
}
fn w1ts(p: &[f32], sh: Shape) -> Vec<f32> {
    let n = sh.head_in() * H1;
    let mut t = vec![0.0; sh.buckets * n];
    for b in 0..sh.buckets {
        head_w1t(p, sh, b, &mut t[b * n..(b + 1) * n]);
    }
    t
}

pub fn cmd_sieve(args: &[String]) {
    let mut o = options(args);
    let (p, sh) = setup(&o);
    o.k = o.k.min(sh.h);
    let net = Net { w1t: w1ts(&p, sh), p: &p, sh, kl: o.kl };
    let proj = metric(&o, &net);
    let k = o.k;
    let parents = if o.space & 4 != 0 { found::read_ids(&o.rows) } else { vec![] };
    assert!(parents.len() <= found::PARENTS);
    let par = if parents.is_empty() { vec![] } else { found::parent_table(&parents) };
    // Ids used, without the gaps of spaces that are off.
    let lo = if o.space & 1 != 0 { 0 } else if o.space & 2 != 0 { CTRL } else { TRI };
    let hi = if o.space & 4 != 0 { TRI + parents.len() * found::THIRD } else if o.space & 2 != 0 { TRI } else { CTRL };
    let (mut sum, mut cnt, mut men) = (vec![0.0f32; (hi - lo) * 2 * k], vec![0u32; hi - lo], vec![0u32; found::MEN]);
    // Offsets: the mean of g u by half, number of men and side is no fact's merit and is taken off every fact in the end.
    let mut by = vec![0u32; (hi - lo) * CLASSES];
    let (mut off, mut offn) = (vec![0.0f64; CLASSES * k], vec![0.0f64; CLASSES]);
    let (mut mg, mut mby) = (vec![0.0f64; found::MEN * 2 * k], vec![0u32; found::MEN * CLASSES]);
    let (sp, cp, bp) = (SendPtr(sum.as_mut_ptr()), SendPtr(cnt.as_mut_ptr()), SendPtr(by.as_mut_ptr()));
    let t0 = Instant::now();
    let (mut seen, mut told) = (0, 0);
    let (used, _) = walk(&o, &net, &proj, |rs| {
        std::thread::scope(|sc| {
            for t in 0..o.threads {
                let par = &par;
                let o = &o;
                sc.spawn(move || {
                    for r in rs {
                        for (i, bb) in r.bb.iter().enumerate() {
                            for side in 0..2 {
                                let u = &r.u[(2 * i + side) * k..(2 * i + side + 1) * k];
                                let class = class_of(&bb[side], r.half, side);
                                let mut ids = [0u32; 8192];
                                let mut n = 0;
                                found::each(&bb[side], o.space, par, o.threads, t, |id| unsafe {
                                    let x = id - lo;
                                    *cp.at(x) += 1;
                                    *bp.at(x * CLASSES + class) += 1;
                                    #[cfg(target_arch = "x86_64")]
                                    std::arch::x86_64::_mm_prefetch(sp.at((x * 2 + r.half) * k) as *const i8, std::arch::x86_64::_MM_HINT_T0);
                                    if n < ids.len() {
                                        ids[n] = x as u32;
                                        n += 1;
                                    }
                                });
                                for &x in &ids[..n] {
                                    // SAFETY: a fact belongs to the thread of its first man; triples to that of their pair's.
                                    let s = unsafe { std::slice::from_raw_parts_mut(sp.at((x as usize * 2 + r.half) * k), k) };
                                    s.iter_mut().zip(u).for_each(|(a, b)| *a += b);
                                }
                            }
                        }
                    }
                });
            }
        });
        for r in rs {
            for (i, bb) in r.bb.iter().enumerate() {
                for (side, b) in bb.iter().enumerate() {
                    let mut m = [0u16; 32];
                    let n = found::men(b, &mut m);
                    let u = &r.u[(2 * i + side) * k..(2 * i + side + 1) * k];
                    let c = class_of(b, r.half, side);
                    offn[c] += 1.0;
                    off[c * k..(c + 1) * k].iter_mut().zip(u).for_each(|(a, b)| *a += *b as f64);
                    for &x in &m[..n] {
                        men[x as usize] += 1;
                        mby[x as usize * CLASSES + c] += 1;
                        mg[(x as usize * 2 + r.half) * k..][..k].iter_mut().zip(u).for_each(|(a, b)| *a += *b as f64);
                    }
                }
            }
            seen += r.bb.len();
        }
        if seen > told + 2_000_000 {
            told = seen;
            println!("{seen} positions, {:.0} a second", seen as f64 / t0.elapsed().as_secs_f64());
        }
    });
    let cases = 2.0 * used as f64;
    off.chunks_mut(k).zip(&offn).for_each(|(v, n)| v.iter_mut().for_each(|x| *x /= n.max(1.0)));
    for x in 0..hi - lo {
        if cnt[x] >= o.least || lo == TRI {
            for (c, &n) in by[x * CLASSES..(x + 1) * CLASSES].iter().enumerate().filter(|c| *c.1 > 0) {
                let h = c & 1;
                sum[(x * 2 + h) * k..(x * 2 + h + 1) * k].iter_mut().zip(&off[c * k..]).for_each(|(a, b)| *a -= (n as f64 * b) as f32);
            }
        }
    }
    // The net's own rows: what they still could gain should be little.
    let mut own = 0.0;
    for x in 0..found::MEN {
        for c in 0..CLASSES {
            let n = mby[x * CLASSES + c] as f64;
            mg[(x * 2 + (c & 1)) * k..][..k].iter_mut().zip(&off[c * k..]).for_each(|(a, b)| *a -= n * b);
        }
        let (a, b) = mg[x * 2 * k..(x + 1) * 2 * k].split_at(k);
        let n = men[x] as f64;
        if n >= o.least as f64 {
            own += 2.0 * a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>() / (n * (1.0 - n / cases).max(0.02)) / cases;
        }
    }
    println!("own rows of the net (men, no king blocks): sum of single gains {own:.3e} a case");
    let mut out = Vec::new();
    let mut total = [0.0f64; 2];
    for x in 0..hi - lo {
        let n = cnt[x] as f64;
        if cnt[x] < o.least {
            continue;
        }
        let id = x + lo;
        let (g1, g2) = sum[x * 2 * k..(x + 1) * 2 * k].split_at(k);
        let mut v = [0.0f64; 3];
        let mut add = |a: &dyn Fn(usize) -> (f64, f64)| {
            for d in 0..k {
                let (p, q) = a(d);
                v[0] += p * p;
                v[1] += q * q;
                v[2] += p * q;
            }
        };
        // Cases that differ for the row once the net's own rows of both men (and the constant) are taken out: the
        // variance of the product term of a two by two table.
        let eff = |n11: f64, na: f64, nb: f64, all: f64| {
            let c = [n11, na - n11, nb - n11, all - na - nb + n11].map(|c| c.max(0.5));
            1.0 / c.iter().map(|c| 1.0 / c).sum::<f64>()
        };
        let neff = match found::kind(id) {
            1 => {
                let (a, b) = found::unpair(id / 3);
                let x0 = id / 3 * 3 - lo;
                let n11: f64 = (0..3).map(|c| cnt[x0 + c] as f64).sum();
                // A class within the pair: what is left of it after the pair too, if there are other classes.
                let e = eff(n11, men[a] as f64, men[b] as f64, cases);
                add(&|d| (g1[d] as f64, g2[d] as f64));
                if n11 > n { n * n / n11 * (e / n11) + n * (n11 - n) / n11 } else { e }
            }
            2 => {
                add(&|d| (g1[d] as f64, g2[d] as f64));
                n * (1.0 - n / men[(id - CTRL) / 256] as f64).max(0.02)
            }
            _ => {
                // Beyond the parent: its own best row is taken off.
                let q = (id - TRI) / found::THIRD;
                let np = parent_n(&sum, &cnt, q, lo, k, parents[q] as usize);
                let (pn, pg) = np;
                let f = n / pn;
                add(&|d| (g1[d] as f64 - f * pg[d], g2[d] as f64 - f * pg[k + d]));
                n * (1.0 - f).max(0.02)
            }
        };
        total[0] += 2.0 * v[2] / neff / cases;
        total[1] += (v[2] > 0.0) as u8 as f64;
        out.extend((id as u32).to_le_bytes());
        for f in [n, neff, v[0], v[1], v[2], cases, 0.0] {
            out.extend((f as f32).to_le_bytes());
        }
    }
    std::fs::write(&o.out, &out).unwrap();
    println!("sieve: {used} positions in {:.0} s, {} facts of {}, sum of single gains {:.3e} a case, {:.1}% above zero -> {}", t0.elapsed().as_secs_f64(), out.len() / 32, hi - lo, total[0], 100.0 * total[1] / (out.len() / 32) as f64, o.out);
}

/// Half (lowest bit), side, and number of men in pairs.
const CLASSES: usize = 64;
fn class_of(bb: &[[u64; 6]; 2], half: usize, side: usize) -> usize {
    let n = bb.iter().flatten().map(|b| b.count_ones() as usize).sum::<usize>();
    (n.clamp(1, 32) - 1) / 2 * 4 + side * 2 + half
}

/// How often a parent holds, and its sums: from its triples with the own king, who is always on some square.
fn parent_n(sum: &[f32], cnt: &[u32], q: usize, lo: usize, k: usize, pair: usize) -> (f64, Vec<f64>) {
    thread_local!(static LAST: std::cell::RefCell<(usize, f64, Vec<f64>)> = const { std::cell::RefCell::new((usize::MAX, 0.0, Vec::new())) });
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        if l.0 != q {
            let (a, b) = found::unpair(pair / 3);
            // The own king or, if he is one of the two, the enemy's.
            let own = |x: usize| x / 64 == 5;
            let kings = if own(a) || own(b) { 11 * 64 } else { 5 * 64 };
            let (mut n, mut g) = (0.0, vec![0.0; 2 * k]);
            for s in 0..64 {
                let x = TRI + q * found::THIRD + kings + s - lo;
                n += cnt[x] as f64;
                g.iter_mut().zip(&sum[x * 2 * k..(x + 1) * 2 * k]).for_each(|(a, b)| *a += *b as f64);
            }
            *l = (q, n.max(1.0), g);
        }
        (l.1, l.2.clone())
    })
}

/// Chooses facts one after the other.
pub fn cmd_pick(args: &[String]) {
    let mut o = options(args);
    let (p, sh) = setup(&o);
    o.k = o.k.min(sh.h);
    let net = Net { w1t: w1ts(&p, sh), p: &p, sh, kl: o.kl };
    let proj = metric(&o, &net);
    let k = o.k;
    let ids = found::read_ids(&o.rows);
    let m = ids.len();
    let kinds = ids.iter().fold(0, |a, &x| a | found::kind(x as usize));
    assert!(kinds & 4 == 0, "pick: pairs and control only");
    let mut of = vec![0u32; TRI];
    ids.iter().enumerate().for_each(|(i, &x)| of[x as usize] = i as u32 + 1);
    // Together: counts of pairs of facts, lower triangle; sums of each half.
    let both: Vec<AtomicU64> = (0..m * (m + 1) / 2 / 2 + 1).map(|_| AtomicU64::new(0)).collect();
    let mut g = vec![0.0f32; m * 2 * k];
    let mut by = vec![0u32; m * CLASSES];
    let (mut off, mut offn) = (vec![0.0f64; CLASSES * k], vec![0.0f64; CLASSES]);
    let (gp, bp) = (SendPtr(g.as_mut_ptr()), SendPtr(by.as_mut_ptr()));
    let (used, _) = walk(&o, &net, &proj, |rs| {
        std::thread::scope(|sc| {
            for t in 0..o.threads {
                let (of, both) = (&of, &both);
                let th = o.threads;
                sc.spawn(move || {
                    for r in rs {
                        for (i, bb) in r.bb.iter().enumerate() {
                            for side in 0..2 {
                                let mut l = [0u32; 1024];
                                let mut n = 0;
                                found::each(&bb[side], kinds, &[], 1, 0, |id| {
                                    if of[id] != 0 && n < l.len() {
                                        l[n] = of[id] - 1;
                                        n += 1;
                                    }
                                });
                                let u = &r.u[(2 * i + side) * k..(2 * i + side + 1) * k];
                                let class = class_of(&bb[side], r.half, side);
                                for &x in l[..n].iter().filter(|&&x| x as usize % th == t) {
                                    unsafe { *bp.at(x as usize * CLASSES + class) += 1 };
                                    let s = unsafe { std::slice::from_raw_parts_mut(gp.at((x as usize * 2 + r.half) * k), k) };
                                    s.iter_mut().zip(u).for_each(|(a, b)| *a += b);
                                    for &y in l[..n].iter().filter(|&&y| y <= x) {
                                        let c = x as usize * (x as usize + 1) / 2 + y as usize;
                                        both[c / 2].fetch_add(1 << (32 * (c & 1)), Relaxed);
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });
        for r in rs {
            for (i, bb) in r.bb.iter().enumerate() {
                for (side, b) in bb.iter().enumerate() {
                    let c = class_of(b, r.half, side);
                    offn[c] += 1.0;
                    off[c * k..(c + 1) * k].iter_mut().zip(&r.u[(2 * i + side) * k..]).for_each(|(a, b)| *a += *b as f64);
                }
            }
        }
    });
    // The offsets, as in `sieve`.
    for x in 0..m {
        for c in 0..CLASSES {
            let n = by[x * CLASSES + c] as f64 / offn[c].max(1.0);
            g[(x * 2 + (c & 1)) * k..][..k].iter_mut().zip(&off[c * k..]).for_each(|(a, b)| *a -= (n * b) as f32);
        }
    }
    let count = |x: usize, y: usize| {
        let (x, y) = (x.max(y), x.min(y));
        let c = x * (x + 1) / 2 + y;
        (both[c / 2].load(Relaxed) >> (32 * (c & 1)) & 0xFFFF_FFFF) as f32
    };
    let cases = 2.0 * used as f64;
    println!("pick: {used} positions, {m} facts");
    // Pivoted Cholesky on N = X'X, with G reduced along: gain of the next fact = 2 G1.G2 / (what is left of its count).
    let want = o.least.min(m as u32) as usize;
    let mut left: Vec<f32> = (0..m).map(|i| count(i, i).max(1.0)).collect();
    let full = left.clone();
    let mut l = vec![0.0f32; m * want];
    let mut taken = vec![false; m];
    let mut text = String::from("step\tid\tcount\tleft\tgain\tsum\tchosen_by_half1\tchecked_on_half2\n");
    let mut total = [0.0f64; 3];
    for step in 0..want {
        let best = (0..m).filter(|&i| !taken[i] && left[i] > 0.02 * full[i]).map(|i| {
            let (a, b) = g[i * 2 * k..(i + 1) * 2 * k].split_at(k);
            (a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (left[i] + 300.0), i)
        });
        let Some((gain, i)) = best.max_by(|a, b| a.0.total_cmp(&b.0)) else { break };
        if gain <= 0.0 {
            break;
        }
        taken[i] = true;
        let d = left[i].sqrt();
        let row: Vec<f32> = l[i * want..i * want + step].to_vec();
        let gi: Vec<f32> = g[i * 2 * k..(i + 1) * 2 * k].iter().map(|x| x / d).collect();
        let next = AtomicUsize::new(0);
        let (lp, gp, np) = (SendPtr(l.as_mut_ptr()), SendPtr(g.as_mut_ptr()), SendPtr(left.as_mut_ptr()));
        std::thread::scope(|sc| {
            for _ in 0..o.threads {
                sc.spawn(|| loop {
                    let j0 = next.fetch_add(64, Relaxed);
                    if j0 >= m {
                        break;
                    }
                    for j in j0..(j0 + 64).min(m) {
                        if taken[j] {
                            continue;
                        }
                        unsafe {
                            let lj = std::slice::from_raw_parts_mut(lp.at(j * want), want);
                            let x = (count(i, j) - row.iter().zip(&lj[..step]).map(|(a, b)| a * b).sum::<f32>()) / d;
                            lj[step] = x;
                            *np.at(j) -= x * x;
                            let gj = std::slice::from_raw_parts_mut(gp.at(j * 2 * k), 2 * k);
                            gj.iter_mut().zip(&gi).for_each(|(a, b)| *a -= x * b);
                        }
                    }
                });
            }
        });
        let (a, b) = gi.split_at(k);
        let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(a, b)| (a * b) as f64).sum::<f64>();
        total[0] += 2.0 * dot(a, b) / cases;
        text += &format!("{step}\t{}\t{}\t{:.0}\t{:.4e}\t{:.4e}\t{:.3e}\t{:.3e}\n", ids[i], full[i], left[i], 2.0 * dot(a, b) / cases, total[0], dot(a, a), dot(b, b));
    }
    std::fs::write(&o.out, text).unwrap();
    println!("chosen: {} facts, {:.4e} a case -> {}", taken.iter().filter(|&&x| x).count(), total[0], o.out);
}

/// `donors OUT EVERY FILE...`: every EVERYth record, as 32-byte records, for `--twin`.
pub fn cmd_donors(a: &[String]) {
    let (every, mut n, mut out) = (a[1].parse::<u64>().unwrap(), 0u64, vec![]);
    for f in &a[2..] {
        packed::for_each_record(f, |r| {
            n += 1;
            if n % every == 0 {
                out.extend_from_slice(r);
            }
        });
    }
    std::fs::write(&a[0], &out).unwrap();
    println!("donors: {} of {n}", out.len() / 32);
}

/// `active FILE KING-BUCKETS` with the rows' flags: mean number of active facts a side, by kind.
pub fn cmd_active(a: &[String]) {
    let (kl, mut n, mut t) = (KingLayout::by_name(&a[1]), 0u64, [0usize; 5]);
    for r in read_recs(Path::new(&a[0])).iter().step_by(37) {
        let s = decode(r, 0.5, 8, false, kl);
        let mut l = rel::Rels::NONE;
        rel::fill(&s, &mut l);
        n += 1;
        t.iter_mut().zip([l.hot, l.cut - l.hot, l.hot2 - l.cut, l.n - l.hot2, s.nt]).for_each(|(a, b)| *a += b);
    }
    let m = t.map(|x| x as f64 / n as f64);
    println!("relations (and through one man) {:.2}, hot or found left {:.2}, pairs {:.2}, hot or found right {:.2}, into the first layer {:.2}", m[0], m[1], m[2], m[3], m[4]);
}

/// `heads IN OUT KING-BUCKETS count|twice`: a net of 8 heads as one of 16 that plays the same: split further by number of men, or
/// all eight twice (`--heads wings|rams`).
pub fn cmd_heads(a: &[String]) {
    let (p, sh) = load_net(Path::new(&a[0]), 8, KingLayout::by_name(&a[2]).kb());
    let of = |b: usize| if a[3] == "count" { b / 2 } else { b % 8 };
    let mut q = p[..sh.out_w()].to_vec();
    (0..16).for_each(|b| q.extend(&p[sh.out_w() + of(b) * 2 * sh.h..][..2 * sh.h]));
    (0..16).for_each(|b| q.push(p[sh.out_b() + of(b)]));
    (0..16).for_each(|b| q.extend(&p[sh.head_off() + of(b) * sh.head_len()..][..sh.head_len()]));
    let s16 = Shape { buckets: 16, ..sh };
    assert_eq!(q.len(), s16.file_len());
    let mut all = quantize(&[q, vec![0.0; s16.len() - s16.file_len()]].concat(), s16);
    all.truncate(s16.file_bytes());
    std::fs::write(&a[1], all).unwrap();
}

const _: () = assert!(PAIRS * 3 == CTRL);

#[cfg(test)]
mod tests {
    use super::*;
    /// The eigenvectors give the matrix back.
    #[test]
    fn eigen_back() {
        let n = 24;
        let mut r = Rng::new(3);
        let b: Vec<f64> = (0..n * n).map(|_| r.uniform(1.0) as f64).collect();
        let a: Vec<f64> = (0..n * n).map(|i| (0..n).map(|k| b[i / n * n + k] * b[i % n * n + k]).sum()).collect();
        let (v, e) = eigen(&mut a.clone(), n);
        for i in 0..n * n {
            let x: f64 = (0..n).map(|k| v[k] * e[k * n + i / n] * e[k * n + i % n]).sum();
            assert!((x - a[i]).abs() < 1e-8, "{x} {}", a[i]);
        }
    }
}
