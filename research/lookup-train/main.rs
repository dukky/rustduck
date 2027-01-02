//! Can the piece-specific lookup M[R_i[P[Q_i[j]]]] be trained at all?
//! Planted targets on real positions. Std only, one thread.
//!
//!   main DATA info
//!   main DATA ARM TARGET SEED LR [key=value ...]
//!     ARM    piece | direct | pooled | plain
//!     TARGET a (crossed) | alit (rook file) | b (pooled control) | c (piece-square sum)
//!     keys   samples=N soft=F init=random|distinct temp=0|1 shuffle=0|1 gens=learned|oracle

const LANES: usize = 16;
const GH: usize = 32; // generator hidden
const HH: usize = 32; // head hidden
const BATCH: usize = 256;

#[derive(Clone)]
struct Pos {
    pawn: Vec<u16>,  // 0..128: own / their pawns
    minor: Vec<u16>, // 0..256: own N, own B, their N, their B
    piece: Vec<u16>, // 0..640: (own/their) x NBRQK x square
    all: Vec<u16>,   // 0..768: (own/their) x PNBRQK x square
}

fn load(path: &str) -> Vec<Pos> {
    let raw = std::fs::read(path).expect("read data");
    raw.chunks_exact(32)
        .map(|r| {
            let mut occ = u64::from_le_bytes(r[..8].try_into().unwrap());
            let stm = r[27] as usize & 1;
            let mut p = Pos { pawn: vec![], minor: vec![], piece: vec![], all: vec![] };
            let mut n = 0;
            while occ != 0 {
                let sq = occ.trailing_zeros() as usize;
                occ &= occ - 1;
                let nib = (r[8 + n / 2] >> (4 * (n & 1)) & 15) as usize;
                n += 1;
                let (c, k) = ((nib >> 3) ^ stm, nib & 7);
                let s = if stm == 1 { sq ^ 56 } else { sq };
                p.all.push((c * 384 + k * 64 + s) as u16);
                if k == 0 {
                    p.pawn.push((c * 64 + s) as u16);
                } else {
                    p.piece.push((c * 320 + (k - 1) * 64 + s) as u16);
                    if k <= 2 {
                        p.minor.push((c * 128 + (k - 1) * 64 + s) as u16);
                    }
                }
            }
            p
        })
        .collect()
}

// ------------------------------------------------------------ planted targets

fn open_file(p: &Pos, f: usize) -> bool {
    !p.pawn.iter().any(|&x| (x as usize) < 64 && x as usize % 8 == f)
}
/// Their knight or bishop covers `t` (bishop: same diagonal, blockers ignored).
fn covered(p: &Pos, t: usize) -> bool {
    p.minor.iter().any(|&x| {
        let x = x as usize;
        if x < 128 {
            return false;
        }
        let (kind, s) = ((x - 128) / 64, (x - 128) % 64);
        let df = (s % 8).abs_diff(t % 8);
        let dr = (s / 8).abs_diff(t / 8);
        if kind == 0 { df * dr == 2 } else { df == dr && df > 0 }
    })
}
const fn sq(file: usize, rank1: usize) -> usize {
    (rank1 - 1) * 8 + file
}
/// Square each own piece type (N B R Q K) asks about in target (a).
const ASK: [usize; 5] = [sq(3, 5), sq(4, 5), sq(3, 4), sq(4, 4), sq(2, 5)];

fn target_a(p: &Pos) -> f32 {
    let cov: Vec<bool> = ASK.iter().map(|&t| covered(p, t)).collect();
    p.piece.iter().filter(|&&i| (i as usize) < 320 && cov[i as usize / 64] && open_file(p, i as usize % 8)).count() as f32
}
fn target_alit(p: &Pos) -> f32 {
    p.piece
        .iter()
        .filter(|&&i| {
            let i = i as usize;
            i >= 128 && i < 192 && open_file(p, i % 8) && covered(p, sq(i % 8, 7))
        })
        .count() as f32
}
/// (piece-type mask, pawn file, minor square) for the pooled control.
fn target_b(p: &Pos, k: (usize, usize, usize)) -> f32 {
    // file >= 8: "has a pawn there"; square >= 64: "not covered".
    if open_file(p, k.1 % 8) != (k.1 < 8) || covered(p, k.2 % 64) != (k.2 < 64) {
        return 0.0;
    }
    p.piece.iter().filter(|&&i| (i as usize) < 320 && k.0 >> (i / 64) & 1 == 1).count() as f32
}
fn target_c(p: &Pos) -> f32 {
    p.all.iter().map(|&i| if Rng(i as u64 * 7919 + 5).next() & 1 == 1 { 1.0 } else { -1.0 }).sum()
}

fn moments(v: &[f32]) -> (f64, f64) {
    let m = v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64;
    (m, v.iter().map(|&x| (x as f64 - m).powi(2)).sum::<f64>() / v.len() as f64)
}

/// Pick the control whose mean and variance are closest to target (a).
fn match_b(data: &[Pos]) -> (usize, usize, usize) {
    let s: Vec<&Pos> = data.iter().step_by(37).collect();
    let (ma, va) = moments(&s.iter().map(|p| target_a(p)).collect::<Vec<_>>());
    let open: Vec<[bool; 8]> = s.iter().map(|p| std::array::from_fn(|f| open_file(p, f))).collect();
    let cov: Vec<Vec<bool>> = s.iter().map(|p| (0..64).map(|t| covered(p, t)).collect()).collect();
    let cnt: Vec<[u32; 5]> = s
        .iter()
        .map(|p| {
            let mut c = [0; 5];
            p.piece.iter().filter(|&&i| i < 320).for_each(|&i| c[i as usize / 64] += 1);
            c
        })
        .collect();
    let rate = |n: usize| n as f64 / s.len() as f64;
    let nz = |v: &[f32]| v.iter().filter(|&&x| x != 0.0).count() as f64 / v.len() as f64;
    let za = nz(&s.iter().map(|p| target_a(p)).collect::<Vec<_>>());
    let mut best = (f64::MAX, (0, 0, 0));
    for f in 0..16 {
        let pf = rate(open.iter().filter(|o| o[f % 8] == (f < 8)).count());
        for t in 0..128 {
            let pm = rate(cov.iter().filter(|c| c[t % 64] == (t < 64)).count());
            if !(0.15..=0.85).contains(&pf) || !(0.15..=0.85).contains(&pm) {
                continue;
            }
            for mask in 1..32usize {
                let v: Vec<f32> = (0..s.len())
                    .map(|n| {
                        if open[n][f % 8] == (f < 8) && cov[n][t % 64] == (t < 64) {
                            (0..5).filter(|k| mask >> k & 1 == 1).map(|k| cnt[n][k]).sum::<u32>() as f32
                        } else {
                            0.0
                        }
                    })
                    .collect();
                let (m, var) = moments(&v);
                let d = (m / ma).ln().abs() + (var / va).ln().abs() + (nz(&v) / za).ln().abs();
                if d < best.0 {
                    best = (d, (mask, f, t));
                }
            }
        }
    }
    best.1
}

// ------------------------------------------------------------ parameters

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn sym(&mut self, a: f32) -> f32 {
        (self.f() * 2.0 - 1.0) * a
    }
}

struct Par {
    w: Vec<f32>,
    g: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    unit: bool, // clamp to [0,1]
}
impl Par {
    fn new(n: usize, unit: bool, mut f: impl FnMut(usize) -> f32) -> Par {
        Par { w: (0..n).map(&mut f).collect(), g: vec![0.0; n], m: vec![0.0; n], v: vec![0.0; n], unit }
    }
    fn adam(&mut self, lr: f32, t: i32) {
        let (b1, b2) = (0.9f32, 0.99f32);
        let (c1, c2) = (1.0 / (1.0 - b1.powi(t)), 1.0 / (1.0 - b2.powi(t)));
        for i in 0..self.w.len() {
            let g = self.g[i];
            self.m[i] = b1 * self.m[i] + (1.0 - b1) * g;
            self.v[i] = b2 * self.v[i] + (1.0 - b2) * g * g;
            self.w[i] -= lr * self.m[i] * c1 / ((self.v[i] * c2).sqrt() + 1e-8);
            if self.unit {
                self.w[i] = self.w[i].clamp(0.0, 1.0);
            }
            self.g[i] = 0.0;
        }
    }
}

/// Context generator: sparse inputs -> GH leaky ReLU -> 16 sigmoids.
struct Gen {
    w1: Par,
    b1: Par,
    w2: Par,
    b2: Par,
}
struct GenOut {
    a: [f32; GH],
    h: [f32; GH],
    o: [f32; LANES], // in (0,1)
}
impl Gen {
    fn new(n: usize, r: &mut Rng, distinct: bool) -> Gen {
        Gen {
            w1: Par::new(n * GH, false, |_| r.sym(0.3)),
            b1: Par::new(GH, false, |_| r.sym(0.3)),
            w2: Par::new(GH * LANES, false, |_| r.sym(if distinct { 0.03 } else { 0.3 })),
            b2: Par::new(LANES, false, |k| {
                if distinct {
                    let y = (k as f32 + 0.5) / 16.0;
                    (y / (1.0 - y)).ln()
                } else {
                    0.0
                }
            }),
        }
    }
    fn forward(&self, x: &[u16]) -> GenOut {
        let mut a = [0.0; GH];
        a.copy_from_slice(&self.b1.w);
        for &i in x {
            let row = &self.w1.w[i as usize * GH..][..GH];
            for k in 0..GH {
                a[k] += row[k];
            }
        }
        let h = a.map(|v| if v > 0.0 { v } else { 0.05 * v });
        let mut z = [0.0; LANES];
        z.copy_from_slice(&self.b2.w);
        for k in 0..GH {
            let row = &self.w2.w[k * LANES..][..LANES];
            for j in 0..LANES {
                z[j] += h[k] * row[j];
            }
        }
        GenOut { a, h, o: z.map(|v| 1.0 / (1.0 + (-v).exp())) }
    }
    fn backward(&mut self, x: &[u16], s: &GenOut, go: &[f32; LANES]) {
        let mut dz = [0.0; LANES];
        for j in 0..LANES {
            dz[j] = go[j] * s.o[j] * (1.0 - s.o[j]);
            self.b2.g[j] += dz[j];
        }
        let mut dh = [0.0; GH];
        for k in 0..GH {
            let mut sum = 0.0;
            for j in 0..LANES {
                self.w2.g[k * LANES + j] += s.h[k] * dz[j];
                sum += self.w2.w[k * LANES + j] * dz[j];
            }
            dh[k] = sum * if s.a[k] > 0.0 { 1.0 } else { 0.05 };
            self.b1.g[k] += dh[k];
        }
        for &i in x {
            let row = &mut self.w1.g[i as usize * GH..][..GH];
            for k in 0..GH {
                row[k] += dh[k];
            }
        }
    }
    fn adam(&mut self, lr: f32, t: i32) {
        for p in [&mut self.w1, &mut self.b1, &mut self.w2, &mut self.b2] {
            p.adam(lr, t);
        }
    }
}

// ------------------------------------------------------------ lookups

#[derive(Clone, Copy)]
struct Look {
    v: f32,     // value read, 0..15
    slope: f32, // d v / d index
    k: usize,   // lower entry
    s: f32,     // gradient share of entry k+1
}
/// `table` is in 0..1 (scaled by 15), `x` in 0..15.
#[inline]
fn look(table: &[f32], x: f32, hard: bool, tau: f32) -> Look {
    let x = x.clamp(0.0, 15.0);
    let k = (x as usize).min(14);
    let t = x - k as f32;
    let d = 15.0 * (table[k + 1] - table[k]);
    if hard {
        let n = x.round() as usize;
        Look { v: (15.0 * table[n]).round(), slope: d, k, s: (n - k) as f32 }
    } else if tau >= 1.0 {
        Look { v: 15.0 * table[k] + t * d, slope: d, k, s: t }
    } else {
        let sg = |z: f32| 1.0 / (1.0 + (-z).exp());
        let (lo, hi) = (sg(-0.5 / tau), sg(0.5 / tau));
        let y = sg((t - 0.5) / tau);
        let s = (y - lo) / (hi - lo);
        Look { v: 15.0 * table[k] + s * d, slope: d * y * (1.0 - y) / tau / (hi - lo), k, s }
    }
}

#[derive(Default)]
struct Stats {
    q: [u64; 16],
    p: [u64; 16],
    r: [u64; 16],
    m: [u64; 16],
}

#[derive(Clone, Copy, PartialEq)]
enum Arm {
    Piece,
    Direct,
    Pooled,
    Plain,
    /// Exploratory: Q and R trained as 16-way choices; same exported tables.
    Cat,
}

struct Model {
    arm: Arm,
    gp: Gen,
    gm: Gen,
    t1: Par, // piece: Q; direct: Q; pooled/plain: accumulator weights
    t2: Par, // piece: R; direct: lane weights
    acc_n: usize,
    abias: Par,
    h1: Par,
    hb: Par,
    h2: Par,
    ob: Par,
    nin: usize,
    /// Diagnostic: hand-built P and M instead of the generators.
    oracle_gens: bool,
    /// Cat: softmax of the logits in t1/t2 and the gradient on those.
    pq: Vec<f32>,
    pr: Vec<f32>,
    gq: Vec<f32>,
    gr: Vec<f32>,
    ctau: f32,
}

impl Model {
    fn new(arm: Arm, seed: u64, distinct: bool) -> Model {
        let mut r = Rng(seed * 1_000_003 + 17);
        let gp = Gen::new(128, &mut r, distinct);
        let gm = Gen::new(256, &mut r, distinct);
        let (acc_n, nin, ids) = match arm {
            Arm::Piece | Arm::Direct | Arm::Cat => (LANES, LANES, 640),
            Arm::Pooled => (32, 112, 640),
            Arm::Plain => (48, 72, 768),
        };
        let lookup = matches!(arm, Arm::Piece | Arm::Direct);
        let jit = |r: &mut Rng, k: usize| ((k as f32 + r.sym(0.3)) / 15.0).clamp(0.0, 1.0);
        let t1 = Par::new(ids * acc_n, lookup, |i| match (lookup, distinct) {
            (true, true) => jit(&mut r, i % 16),
            (true, false) => r.f(),
            _ => r.sym(0.05),
        });
        let t2 = match arm {
            Arm::Piece => Par::new(ids * 16, true, |i| if distinct { jit(&mut r, i % 16) } else { r.f() }),
            Arm::Direct => Par::new(ids * 16, false, |_| 1.0 + r.sym(0.3)),
            _ => Par::new(0, false, |_| 0.0),
        };
        let (t1, t2) = if arm == Arm::Cat {
            // 16 logits per table entry; distinct = entry k favours code k.
            let mut logits = |i: usize| r.sym(0.5) + if distinct && i % 16 == i / 16 % 16 { 3.0 } else { 0.0 };
            (Par::new(640 * 256, false, &mut logits), Par::new(640 * 256, false, &mut logits))
        } else {
            (t1, t2)
        };
        let mut m = Model {
            arm,
            gp,
            gm,
            t1,
            t2,
            acc_n,
            abias: Par::new(acc_n, false, |_| if lookup { -1.0 } else { 0.4 }),
            h1: Par::new(nin * HH, false, |_| r.sym((3.0 / nin as f32).sqrt())),
            hb: Par::new(HH, false, |_| r.sym(1.0)),
            h2: Par::new(HH, false, |_| r.sym(0.2)),
            ob: Par::new(1, false, |_| 0.0),
            nin,
            oracle_gens: false,
            pq: vec![],
            pr: vec![],
            gq: vec![],
            gr: vec![],
            ctau: 1.0,
        };
        if arm == Arm::Cat {
            m.gq = vec![0.0; 640 * 256];
            m.gr = vec![0.0; 640 * 256];
            m.pq = vec![0.0; 640 * 256];
            m.pr = vec![0.0; 640 * 256];
            m.softmax();
        }
        m
    }

    fn softmax(&mut self) {
        for (w, p) in [(&self.t1.w, &mut self.pq), (&self.t2.w, &mut self.pr)] {
            for (w, p) in w.chunks_exact(16).zip(p.chunks_exact_mut(16)) {
                let top = w.iter().fold(f32::MIN, |a, &b| a.max(b));
                let mut sum = 0.0;
                for k in 0..16 {
                    p[k] = ((w[k] - top) / self.ctau).exp();
                    sum += p[k];
                }
                p.iter_mut().for_each(|v| *v /= sum);
            }
        }
    }

    /// Forward, and backward when `want` is the target. Returns the prediction.
    fn run(&mut self, x: &Pos, hard: bool, tau: f32, want: Option<f32>, st: Option<&mut Stats>) -> f32 {
        let lookup = matches!(self.arm, Arm::Piece | Arm::Direct);
        let uses_gen = self.arm != Arm::Plain;
        let ids: &[u16] = if self.arm == Arm::Plain { &x.all } else { &x.piece };
        let (pg, mg) = if uses_gen {
            let (mut p, mut m) = (self.gp.forward(&x.pawn), self.gm.forward(&x.minor));
            if self.oracle_gens {
                // P[f]: code 1 when own file f is open. M[1..=5]: ASK covered.
                p.o = std::array::from_fn(|f| if f < 8 && open_file(x, f) { 1.0 / 15.0 } else { 0.0 });
                m.o = std::array::from_fn(|k| if (1..=5).contains(&k) && covered(x, ASK[k - 1]) { 1.0 } else { 0.0 });
            }
            (Some(p), Some(m))
        } else {
            (None, None)
        };
        let an = self.acc_n;
        let mut acc = [0.0f32; 48];
        acc[..an].copy_from_slice(&self.abias.w);
        let mut tape: Vec<(Look, Look, Look)> = Vec::new();
        let mut st = st;
        let mut cat: Vec<(usize, usize, usize)> = Vec::new();
        if lookup {
            let (po, mo) = (pg.as_ref().unwrap().o, mg.as_ref().unwrap().o);
            tape.reserve(ids.len() * LANES);
            for &i in ids {
                let i = i as usize;
                for j in 0..LANES {
                    let q = 15.0 * self.t1.w[i * 16 + j];
                    let a = look(&po, q, hard, tau);
                    // In the hard form the slope of the next table is read at the
                    // unrounded value of this one.
                    let idx = |l: &Look, t: &[f32]| if hard { 15.0 * t[l.k + l.s as usize] } else { l.v };
                    let (b, c, val) = if self.arm == Arm::Piece {
                        let rt = &self.t2.w[i * 16..i * 16 + 16];
                        let ac = idx(&a, &po);
                        let mut b = look(rt, if hard { a.v } else { ac }, hard, tau);
                        if hard {
                            b.slope = look(rt, ac, false, 1.0).slope;
                        }
                        let bc = if hard { 15.0 * rt[a.v as usize] } else { b.v };
                        let mut c = look(&mo, if hard { b.v } else { bc }, hard, tau);
                        if hard {
                            c.slope = look(&mo, bc, false, 1.0).slope;
                        }
                        (b, c, c.v / 15.0)
                    } else {
                        let pc = idx(&a, &po);
                        let mut c = look(&mo, if hard { a.v } else { pc }, hard, tau);
                        if hard {
                            c.slope = look(&mo, pc, false, 1.0).slope;
                        }
                        (c, c, self.t2.w[i * 16 + j] * c.v / 15.0)
                    };
                    acc[j] += val;
                    if want.is_some() {
                        tape.push((a, b, c));
                    }
                    if let Some(s) = st.as_deref_mut() {
                        s.q[q.round() as usize] += 1;
                        s.p[a.v.round() as usize] += 1;
                        if self.arm == Arm::Piece {
                            s.r[b.v.round() as usize] += 1;
                        }
                        s.m[c.v.round() as usize] += 1;
                    }
                }
            }
        } else if self.arm == Arm::Cat {
            let (po, mo) = (pg.as_ref().unwrap().o, mg.as_ref().unwrap().o);
            for &i in ids {
                for j in 0..16 {
                    let e = i as usize * 16 + j;
                    let pq: &[f32; 16] = self.pq[e * 16..e * 16 + 16].try_into().unwrap();
                    let (v, q, p, r) = if hard {
                        let q = argmax(pq);
                        let p = (15.0 * po[q]).round() as usize;
                        let row = i as usize * 16 + p;
                        let r = argmax(self.pr[row * 16..row * 16 + 16].try_into().unwrap());
                        ((15.0 * mo[r]).round(), q, p, r)
                    } else {
                        let x: f32 = (0..16).map(|q| pq[q] * 15.0 * po[q]).sum();
                        let k = (x as usize).min(14);
                        let t = x - k as f32;
                        let rows = &self.pr[(i as usize * 16 + k) * 16..][..32];
                        ((0..16).map(|r| ((1.0 - t) * rows[r] + t * rows[16 + r]) * 15.0 * mo[r]).sum(), 0, 0, 0)
                    };
                    acc[j] += v / 15.0;
                    if want.is_some() {
                        cat.push((q, p, r));
                    }
                }
            }
        } else {
            for &i in ids {
                let row = &self.t1.w[i as usize * an..][..an];
                for j in 0..an {
                    acc[j] += row[j];
                }
            }
        }
        // Head input.
        let mut inp = [0.0f32; 112];
        let act = |v: f32| v.clamp(0.0, 1.0);
        match self.arm {
            Arm::Piece | Arm::Direct | Arm::Cat => inp[..16].copy_from_slice(&acc[..16]),
            Arm::Plain => {
                for j in 0..48 {
                    inp[j] = act(acc[j]);
                }
                for j in 0..24 {
                    inp[48 + j] = inp[j] * inp[24 + j];
                }
            }
            Arm::Pooled => {
                let (p, m) = (pg.as_ref().unwrap().o, mg.as_ref().unwrap().o);
                for j in 0..32 {
                    inp[j] = act(acc[j]);
                }
                for j in 0..16 {
                    inp[32 + j] = p[j];
                    inp[48 + j] = m[j];
                    inp[64 + j] = inp[j] * p[j] * m[j];
                    inp[80 + j] = inp[16 + j] * p[j];
                    inp[96 + j] = inp[16 + j] * m[j];
                }
            }
        }
        let n = self.nin;
        let mut a = [0.0f32; HH];
        a.copy_from_slice(&self.hb.w);
        for i in 0..n {
            let row = &self.h1.w[i * HH..][..HH];
            for k in 0..HH {
                a[k] += inp[i] * row[k];
            }
        }
        let h = a.map(|v| if v > 0.0 { v } else { 0.05 * v });
        let mut y = self.ob.w[0];
        for k in 0..HH {
            y += h[k] * self.h2.w[k];
        }
        let Some(t) = want else { return y };
        // Backward.
        let dy = 2.0 * (y - t) / BATCH as f32;
        self.ob.g[0] += dy;
        let mut da = [0.0f32; HH];
        for k in 0..HH {
            self.h2.g[k] += dy * h[k];
            da[k] = dy * self.h2.w[k] * if a[k] > 0.0 { 1.0 } else { 0.05 };
            self.hb.g[k] += da[k];
        }
        let mut di = [0.0f32; 112];
        for i in 0..n {
            for k in 0..HH {
                self.h1.g[i * HH + k] += inp[i] * da[k];
                di[i] += self.h1.w[i * HH + k] * da[k];
            }
        }
        let mut dacc = [0.0f32; 48];
        let mut dp = [0.0f32; 16];
        let mut dm = [0.0f32; 16];
        match self.arm {
            Arm::Piece | Arm::Direct | Arm::Cat => dacc[..16].copy_from_slice(&di[..16]),
            Arm::Plain => {
                for j in 0..24 {
                    di[j] += di[48 + j] * inp[24 + j];
                    di[24 + j] += di[48 + j] * inp[j];
                }
                dacc[..48].copy_from_slice(&di[..48]);
            }
            Arm::Pooled => {
                for j in 0..16 {
                    let (a0, a1, p, m) = (inp[j], inp[16 + j], inp[32 + j], inp[48 + j]);
                    let (g3, g1, g2) = (di[64 + j], di[80 + j], di[96 + j]);
                    di[j] += g3 * p * m;
                    di[16 + j] += g1 * p + g2 * m;
                    dp[j] = di[32 + j] + g3 * a0 * m + g1 * a1;
                    dm[j] = di[48 + j] + g3 * a0 * p + g2 * a1;
                }
                dacc[..32].copy_from_slice(&di[..32]);
            }
        }
        if !lookup && self.arm != Arm::Cat {
            // Clipped lanes pass a small gradient outside the clip so they can return.
            for j in 0..an {
                if acc[j] <= 0.0 || acc[j] >= 1.0 {
                    dacc[j] *= 0.05;
                }
            }
        }
        for j in 0..an {
            self.abias.g[j] += dacc[j];
        }
        if lookup {
            let mut it = tape.iter();
            for &i in ids {
                let i = i as usize;
                for j in 0..16 {
                    let &(a, b, c) = it.next().unwrap();
                    let mut g = dacc[j] / 15.0;
                    if self.arm == Arm::Direct {
                        self.t2.g[i * 16 + j] += g * c.v;
                        g *= self.t2.w[i * 16 + j];
                    }
                    // M entries (the generator output is in 0..1, entries are 15x).
                    dm[c.k] += g * (1.0 - c.s) * 15.0;
                    dm[c.k + 1] += g * c.s * 15.0;
                    let mut gx = g * c.slope;
                    if self.arm == Arm::Piece {
                        self.t2.g[i * 16 + b.k] += gx * (1.0 - b.s) * 15.0;
                        self.t2.g[i * 16 + b.k + 1] += gx * b.s * 15.0;
                        gx *= b.slope;
                    }
                    dp[a.k] += gx * (1.0 - a.s) * 15.0;
                    dp[a.k + 1] += gx * a.s * 15.0;
                    self.t1.g[i * 16 + j] += gx * a.slope * 15.0;
                }
            }
        } else if self.arm == Arm::Cat {
            let (po, mo) = (pg.as_ref().unwrap().o, mg.as_ref().unwrap().o);
            let mv: [f32; 16] = mo.map(|v| 15.0 * v);
            let mut it = cat.iter();
            for &i in ids {
                for j in 0..16 {
                    let &(q, p, r) = it.next().unwrap();
                    let e = i as usize * 16 + j;
                    let g = dacc[j] / 15.0;
                    let mut pq = [0.0f32; 16];
                    pq.copy_from_slice(&self.pq[e * 16..e * 16 + 16]);
                    let x: f32 = if hard { 15.0 * po[q] } else { (0..16).map(|q| pq[q] * 15.0 * po[q]).sum() };
                    let k = (x as usize).min(14);
                    let t = x - k as f32;
                    let base = (i as usize * 16 + k) * 16;
                    let slope: f32 = (0..16).map(|r| (self.pr[base + 16 + r] - self.pr[base + r]) * mv[r]).sum();
                    let dx = g * slope;
                    if hard {
                        dm[r] += g * 15.0;
                        let row = (i as usize * 16 + p) * 16;
                        for n in 0..16 {
                            self.gr[row + n] += g * mv[n];
                        }
                        dp[q] += dx * 15.0;
                    } else {
                        for n in 0..16 {
                            dm[n] += g * ((1.0 - t) * self.pr[base + n] + t * self.pr[base + 16 + n]) * 15.0;
                            self.gr[base + n] += g * (1.0 - t) * mv[n];
                            self.gr[base + 16 + n] += g * t * mv[n];
                            dp[n] += dx * pq[n] * 15.0;
                        }
                    }
                    for n in 0..16 {
                        self.gq[e * 16 + n] += dx * 15.0 * po[n];
                    }
                }
            }
        } else {
            for &i in ids {
                let row = &mut self.t1.g[i as usize * an..][..an];
                for j in 0..an {
                    row[j] += dacc[j];
                }
            }
        }
        if uses_gen && !self.oracle_gens {
            self.gp.backward(&x.pawn, pg.as_ref().unwrap(), &dp);
            self.gm.backward(&x.minor, mg.as_ref().unwrap(), &dm);
        }
        y
    }

    fn adam(&mut self, lr: f32, t: i32) {
        if self.arm == Arm::Cat {
            for (par, p, g) in [(&mut self.t1, &self.pq, &mut self.gq), (&mut self.t2, &self.pr, &mut self.gr)] {
                for ((w, p), g) in par.g.chunks_exact_mut(16).zip(p.chunks_exact(16)).zip(g.chunks_exact_mut(16)) {
                    let mean: f32 = (0..16).map(|k| p[k] * g[k]).sum();
                    for k in 0..16 {
                        w[k] = p[k] * (g[k] - mean);
                        g[k] = 0.0;
                    }
                }
            }
        }
        if self.arm != Arm::Plain {
            self.gp.adam(lr, t);
            self.gm.adam(lr, t);
        }
        for p in [&mut self.t1, &mut self.t2, &mut self.abias, &mut self.h1, &mut self.hb, &mut self.h2, &mut self.ob] {
            p.adam(lr, t);
        }
        if self.arm == Arm::Cat {
            self.softmax();
        }
    }

    /// Share of target variance explained on `set`.
    fn r2(&mut self, data: &[Pos], y: &[f32], set: &[u32], hard: bool, st: Option<&mut Stats>) -> f64 {
        let mean = set.iter().map(|&i| y[i as usize] as f64).sum::<f64>() / set.len() as f64;
        let (mut se, mut sv) = (0.0, 0.0);
        let mut st = st;
        for &i in set {
            let p = self.run(&data[i as usize], hard, 1.0, None, st.as_deref_mut()) as f64;
            se += (p - y[i as usize] as f64).powi(2);
            sv += (y[i as usize] as f64 - mean).powi(2);
        }
        1.0 - se / sv
    }
}

fn argmax(v: &[f32; 16]) -> usize {
    (1..16).fold(0, |a, b| if v[b] > v[a] { b } else { a })
}

/// Codes seen, codes covering all but 0.1%, and share at 0 or 15.
fn codes(h: &[u64; 16]) -> String {
    let n: u64 = h.iter().sum();
    if n == 0 {
        return "-".into();
    }
    let used = h.iter().filter(|&&c| c > 0).count();
    let real = h.iter().filter(|&&c| c * 1000 > n).count();
    format!("{}/{}/{:.2}", used, real, (h[0] + h[15]) as f64 / n as f64)
}

/// Analytic against numerical gradients of the soft form.
fn gradcheck(data: &[Pos]) {
    for arm in [Arm::Piece, Arm::Direct, Arm::Pooled, Arm::Plain] {
        let mut model = Model::new(arm, 5, false);
        let x = &data[1000];
        let t = 1.5;
        model.run(x, false, 1.0, Some(t), None);
        let piece = x.piece[0] as usize;
        let pawn = x.pawn[0] as usize;
        let (mut ok, mut n) = (0, 0);
        let mut rng = Rng(3);
        for which in 0..5 {
            for _ in 0..200 {
                let pick: fn(&mut Model, usize) -> &mut Par = |m, w| match w {
                    0 => &mut m.t1,
                    1 => &mut m.t2,
                    2 => &mut m.gp.w1,
                    3 => &mut m.gm.w2,
                    _ => &mut m.gp.w2,
                };
                if pick(&mut model, which).w.is_empty() {
                    continue;
                }
                let len = pick(&mut model, which).w.len();
                let i = match which {
                    0 => piece * model.t1.w.len() / if arm == Arm::Plain { 768 } else { 640 } + (rng.next() % 16) as usize,
                    1 => piece * 16 + (rng.next() % 16) as usize,
                    2 => pawn * GH + (rng.next() % GH as u64) as usize,
                    _ => (rng.next() % len as u64) as usize,
                };
                let g = pick(&mut model, which).g[i];
                if g.abs() < 2e-5 {
                    continue;
                }
                let w = pick(&mut model, which).w[i];
                let eps = 2e-4;
                pick(&mut model, which).w[i] = w + eps;
                let a = (model.run(x, false, 1.0, None, None) - t).powi(2) / BATCH as f32;
                pick(&mut model, which).w[i] = w - eps;
                let b = (model.run(x, false, 1.0, None, None) - t).powi(2) / BATCH as f32;
                pick(&mut model, which).w[i] = w;
                let num = (a - b) / (2.0 * eps);
                n += 1;
                if (num - g).abs() < 0.15 * g.abs().max(num.abs()) + 2e-5 {
                    ok += 1;
                }
            }
        }
        println!("gradcheck arm {}: {ok}/{n} agree", arm as u8);
    }
}

/// Hand-built tables for (a): proves the hard form can hold the fact exactly.
fn oracle(data: &[Pos]) -> usize {
    data.iter()
        .filter(|p| {
            let pt: [usize; 16] = std::array::from_fn(|f| (f < 8 && open_file(p, f)) as usize);
            let mt: [usize; 16] = std::array::from_fn(|k| if (1..=5).contains(&k) && covered(p, ASK[k - 1]) { 1 } else { 0 });
            let out: usize = p
                .piece
                .iter()
                .map(|&i| {
                    let i = i as usize;
                    let q = i % 8;
                    let r = if i < 320 { [0, i / 64 + 1] } else { [0, 0] };
                    mt[r[pt[q]]]
                })
                .sum();
            out as f32 != target_a(p)
        })
        .count()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = load(&args[1]);
    // Blocks of 4096 consecutive records: 7 train, 1 dev, 2 test out of 10.
    let (mut train, mut dev, mut test) = (vec![], vec![], vec![]);
    for i in 0..data.len() {
        match (i / 4096) % 10 {
            0..=6 => train.push(i as u32),
            7 => dev.push(i as u32),
            _ => test.push(i as u32),
        }
    }
    if args[2] == "gradcheck" {
        gradcheck(&data);
        return;
    }
    let kb = match std::env::var("BKEY") {
        Ok(s) => {
            let v: Vec<usize> = s.split(',').map(|x| x.parse().unwrap()).collect();
            (v[0], v[1], v[2])
        }
        Err(_) => match_b(&data),
    };
    if args[2] == "info" {
        println!("positions {} train {} dev {} test {}", data.len(), train.len(), dev.len(), test.len());
        println!("BKEY={},{},{} (piece mask NBRQK, pawn file, minor square)", kb.0, kb.1, kb.2);
        let fs: [(&str, Box<dyn Fn(&Pos) -> f32>); 4] = [
            ("a", Box::new(target_a)),
            ("alit", Box::new(target_alit)),
            ("b", Box::new(move |p| target_b(p, kb))),
            ("c", Box::new(target_c)),
        ];
        for (n, f) in fs {
            let v: Vec<f32> = data.iter().map(|p| f(p)).collect();
            let (m, var) = moments(&v);
            let nz = v.iter().filter(|&&x| x != 0.0).count() as f64 / v.len() as f64;
            println!("target {n}: mean {m:.3} var {var:.3} nonzero {nz:.3}");
        }
        println!("oracle for (a): {} mismatches", oracle(&data));
        return;
    }
    let arm = match args[2].as_str() {
        "piece" => Arm::Piece,
        "direct" => Arm::Direct,
        "pooled" => Arm::Pooled,
        "plain" => Arm::Plain,
        "cat" => Arm::Cat,
        _ => panic!("arm"),
    };
    let tname = args[3].as_str();
    let seed: u64 = args[4].parse().unwrap();
    let lr: f32 = args[5].parse().unwrap();
    let opt = |k: &str, d: &str| {
        args[6..].iter().find_map(|a| a.strip_prefix(&format!("{k}="))).unwrap_or(d).to_string()
    };
    let samples: usize = opt("samples", "6000000").parse().unwrap();
    let soft: f64 = opt("soft", "0.5").parse().unwrap();
    let distinct = opt("init", "random") == "distinct";
    let temp = opt("temp", "0") == "1";
    let shuffle = opt("shuffle", "0") == "1";

    let mut y: Vec<f32> = data
        .iter()
        .map(|p| match tname {
            "a" => target_a(p),
            "alit" => target_alit(p),
            "b" => target_b(p, kb),
            "c" => target_c(p),
            _ => panic!("target"),
        })
        .collect();
    if shuffle {
        let mut r = Rng(99);
        for i in (1..y.len()).rev() {
            y.swap(i, (r.next() % (i as u64 + 1)) as usize);
        }
    }
    // Standardize on the training blocks.
    let (m, v) = moments(&train.iter().map(|&i| y[i as usize]).collect::<Vec<_>>());
    y.iter_mut().for_each(|x| *x = (*x - m as f32) / v.sqrt() as f32);

    let t0 = std::time::Instant::now();
    let mut model = Model::new(arm, seed, distinct);
    model.oracle_gens = opt("gens", "learned") == "oracle";
    let mut rng = Rng(seed + 12345);
    let steps = samples / BATCH;
    let lookup = matches!(arm, Arm::Piece | Arm::Direct | Arm::Cat);
    let switch = if lookup { (steps as f64 * soft) as usize } else { usize::MAX };
    let quick: Vec<u32> = dev.iter().step_by(4).copied().collect();
    let (mut soft_soft, mut soft_hard) = (f64::NAN, f64::NAN);
    let mut curve = String::new();
    for step in 0..steps {
        if step == switch {
            soft_soft = model.r2(&data, &y, &test, false, None);
            soft_hard = model.r2(&data, &y, &test, true, None);
        }
        let hard = step >= switch;
        let tau = if temp && !hard && switch > 0 { (0.15f32).powf(step as f32 / switch as f32) } else { 1.0 };
        for _ in 0..BATCH {
            let i = train[(rng.next() % train.len() as u64) as usize] as usize;
            model.run(&data[i], hard, tau, Some(y[i]), None);
        }
        // Cosine-free schedule: drop the rate in the last fifth.
        let f = if step * 5 >= steps * 4 { 0.25 } else { 1.0 };
        if arm == Arm::Cat && temp {
            // Anneal over the soft phase, then hold.
            model.ctau = (0.1f32).powf((step as f32 / switch.max(1) as f32).min(1.0));
        }
        model.adam(lr * f, step as i32 + 1);
        if (step + 1) % (steps / 5) == 0 {
            curve += &format!("{:.3};", model.r2(&data, &y, &quick, lookup, None));
        }
    }
    let mut st = Stats::default();
    let d = model.r2(&data, &y, &dev, lookup, None);
    let t = model.r2(&data, &y, &test, lookup, Some(&mut st));
    println!(
        "arm={} target={} seed={} lr={} samples={} soft={} init={} temp={} shuffle={} gens={} dev={:.4} test={:.4} mid_soft={:.4} mid_hard={:.4} q={} p={} r={} m={} curve={} secs={:.0}",
        args[2], tname, seed, lr, samples, soft, if distinct { "distinct" } else { "random" }, temp as u8, shuffle as u8, opt("gens", "learned"),
        d, t, soft_soft, soft_hard, codes(&st.q), codes(&st.p), codes(&st.r), codes(&st.m), curve, t0.elapsed().as_secs_f64()
    );
}
