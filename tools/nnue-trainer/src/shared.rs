//! Position-dependent layers without a table of their own (`--shared R`, docs/dynamic-layers-study-2027-01-01.md, sections F and G): the
//! matrices are the sums that the relations (`rel.rs`) add to their own columns of the accumulator. With `--rel-width` 256 these 256 numbers
//! of a side, without the men's share, are one 16 x 16 matrix S (512: two, S0 and S1, used in turn). Read r has W_r = B_r + A_r * S,
//! number by number; A_r, B_r learned constants, so that the reads differ. With q0 = clip(b + sum of the rows of the side's men):
//!     q(r+1) = clip(q(r) + W_r q(r)),   and both sides' q(R) times a matrix U of the output bucket go into the head's first 16 sums,
//! as in `dynamic.rs`, whose arithmetic, units and start this uses. The relations' rows get the slopes of both their uses.
//! `--shared-queries K`: K questions a side, each with lanes of its own, through the same matrices.
//! `--shared-query fixed`: the reads start from learned constants c; the head sees clip(q0 + q(R)).
//! `--shared-plain` (R = 2): the control: the head sees clip(q0 + y), y_i = sum_j C_ij clip(W_0[i,j]) clip(W_1[i,j]), the same numbers and
//! as many multiplications. W_1 takes number k from S[k + 37 mod 256] (of S1, if there are two): S[k] times itself would be a square, and the net's own
//! activation already multiplies S[k] with S[k ^ 128] (S0[k] with S1[k]).
//! `--shared-lean`: W_r[i,j] = a_r[i] c_r[j] (B[i,j] + S[i,j]): one B for all reads, which an engine keeps in the sums themselves, and 32 factors a read
//! instead of 256 numbers A_r and 256 B_r: nothing has to be built at an evaluation.
//! `--shared-rate`: of A, B and C; `--shared-qrate`: of q0's rows, b and c; `--shared-range Z` as `--dyn-range`.
//!
//! In whole numbers (`value`): S 16 bits in 1/255 as the engine holds it, A in 1/32768, B and W in 1/1024, all 16 bits; q in 1/2032.
//! Units: S counts as 1/256 (T below). File `<net>.shr`, 16-bit numbers: B, A, men's rows, b and c, U, C.

use super::allpairs::P;
use super::batch::{par_units, Pool};
use super::dynamic::{clip, live, men_of, mul, mul_t, outer, part, rms, Table, BUCKETS, MEN, PARTS, SEED};
use super::{hot, rel, Rec, Rng, H1, QA};
use std::cell::UnsafeCell;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

const W: usize = 16;
const WW: usize = W * W;
/// Most reads, queries and matrices of the sums.
const R: usize = 4;
const K: usize = 4;
const SM: usize = 2;
const T: f32 = QA / 256.0;
const UNITS: [f32; 6] = [1024.0, 32768.0, 8128.0, 8128.0, 4096.0, 4096.0];
const QQ: f32 = 2032.0;
/// B of the lean form lies in the sums, and counts as they do.
fn unit(i: usize) -> f32 {
    if i == BASE && opt().lean { 256.0 } else { UNITS[i] }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Men,
    Fixed,
    Plain,
}
#[derive(Clone, Copy)]
pub struct Opt {
    on: bool,
    r: usize,
    k: usize,
    /// Matrices that the sums hold.
    sm: usize,
    kind: Kind,
    rate: f32,
    qrate: f32,
    z: f32,
    lean: bool,
}
impl Opt {
    /// Numbers of B, and of A for one read.
    fn base(&self) -> usize {
        if self.lean { self.sm * WW } else { self.r * WW }
    }
    fn fact(&self) -> usize {
        if self.lean { 2 * W } else { WW }
    }
}
static OPT: OnceLock<Opt> = OnceLock::new();
static OFF: Opt = Opt { on: false, r: 0, k: 0, sm: 0, kind: Kind::Men, rate: 1.0, qrate: 1.0, z: 1.0, lean: false };
fn opt() -> &'static Opt {
    OPT.get().unwrap_or(&OFF)
}
#[inline(always)]
pub fn on() -> bool {
    opt().on
}
/// The sums of one side.
pub fn width() -> usize {
    opt().sm * WW
}
pub fn take(rest: &mut Vec<String>) {
    let mut val = |name: &str| rest.iter().position(|a| a == name).map(|i| rest.drain(i..i + 2).nth(1).unwrap());
    let r = val("--shared").map(|v| v.parse::<usize>().expect("--shared R"));
    let k = val("--shared-queries").map(|v| v.parse::<usize>().expect("--shared-queries"));
    let mut f = |n: &str| val(n).map(|v| v.parse::<f32>().expect("--shared-..."));
    let (rate, qrate, z) = (f("--shared-rate"), f("--shared-qrate"), f("--shared-range"));
    let query = val("--shared-query");
    let plain = rest.iter().position(|a| a == "--shared-plain").map(|i| rest.remove(i)).is_some();
    let lean = rest.iter().position(|a| a == "--shared-lean").map(|i| rest.remove(i)).is_some();
    let Some(r) = r else {
        assert!(!lean && k.is_none() && rate.is_none() && qrate.is_none() && z.is_none() && query.is_none() && !plain, "the other --shared switches go with --shared R");
        return;
    };
    let kind = match (query.as_deref(), plain) {
        (None | Some("men"), false) => Kind::Men,
        (Some("fixed"), false) => Kind::Fixed,
        (None, true) => Kind::Plain,
        _ => panic!("--shared-query men|fixed, or --shared-plain"),
    };
    let (k, wd) = (k.unwrap_or(1), rel::width(1 << 20));
    assert!((1..=R).contains(&r) && (1..=K).contains(&k), "--shared 1..{R}, --shared-queries 1..{K}");
    assert!(kind != Kind::Plain || r == 2 && k == 1, "--shared-plain goes with --shared 2 and one query");
    assert!(!lean || kind != Kind::Plain, "--shared-lean: for the reads");
    assert!(wd == WW || wd == SM * WW, "--shared needs --rel-width 256 or 512");
    let _ = OPT.set(Opt { on: true, r, k, sm: wd / WW, kind, rate: rate.unwrap_or(1.0), qrate: qrate.unwrap_or(1.0), z: z.unwrap_or(1.0), lean });
}
/// Where number `k` of the matrix of read `m` lies in the sums.
#[inline(always)]
fn place(o: &Opt, m: usize, k: usize) -> usize {
    m % o.sm * WW + if o.kind == Kind::Plain && m == 1 { (k + 37) % WW } else { k }
}

const BASE: usize = 0;
const FACT: usize = 1;
const MENS: usize = 2;
const BIAS: usize = 3;
const OUT: usize = 4;
const MIX: usize = 5;
const NAMES: [&str; 6] = ["B", "A", "men", "b c", "U", "C"];

struct State {
    t: [Table; 6],
    n: usize,
    steps: u32,
    size: [f64; 6],
    men: Vec<[u16; 32]>,
    nm: Vec<u8>,
    /// Of every (sample, side): q0; the sums; the input of every read and, last, what comes out (query by query); what the head sees.
    lane: Vec<f32>,
    sums: Vec<f32>,
    x: Vec<f32>,
    o: Vec<f32>,
    /// Slopes: of every read's result before its clip, of q0 and of c after theirs; of the head's 16 sums, and the sample's bucket.
    d: Vec<f32>,
    dl: Vec<f32>,
    dc: Vec<f32>,
    dz: Vec<f32>,
    bucket: Vec<u8>,
    /// For `export`: how much rounding changes, on records of the last batch.
    some: Vec<Rec>,
}
struct Cell<T>(UnsafeCell<Option<T>>);
// SAFETY: STATE: see `state`. VIEW: written by `begin` alone, read by the workers after it.
unsafe impl<T> Sync for Cell<T> {}
static STATE: Cell<State> = Cell(UnsafeCell::new(None));

/// What the workers of the net's own pass touch between `begin` and `finish`, as in `dynamic.rs`.
#[derive(Clone, Copy)]
struct View {
    t: [*const f32; 6],
    lane: *const f32,
    sums: *mut f32,
    x: *mut f32,
    o: *mut f32,
    d: *mut f32,
    dl: *mut f32,
    dc: *mut f32,
    dz: *mut f32,
    bucket: *mut u8,
}
static VIEW: Cell<View> = Cell(UnsafeCell::new(None));
/// SAFETY: between `begin` and `finish`.
unsafe fn view() -> View {
    (*VIEW.0.get()).expect("begin")
}
/// SAFETY: one trainer a process; `begin`, `finish`, `export` and `load` are called by its main thread, never at once.
#[allow(clippy::mut_from_ref)]
unsafe fn state() -> &'static mut State {
    (*STATE.0.get()).get_or_insert_with(|| {
        let o = opt();
        let (l, plain) = (o.k * W, o.kind == Kind::Plain);
        let mut rng = Rng::new(0x54A2_0102 ^ SEED.load(std::sync::atomic::Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let t = [
            // The sums start at zero, and a product of two zeros has no slope.
            Table::new(1, o.base(), 8.0).random(&mut rng, if plain { 0.3 } else { 0.0 }),
            {
                let mut t = Table::new(1, o.r * o.fact(), 32767.0 / 32768.0).random(&mut rng, if o.lean { 0.1 } else { 0.25 });
                // Products of two near 0.5.
                t.w.iter_mut().for_each(|x| *x += if o.lean { 0.5 } else { 0.0 });
                t
            },
            Table::new(MEN, l, 1.0).random(&mut rng, 0.1 / o.z),
            Table::new(1, 2 * l, 4.0).random(&mut rng, 0.5 / o.z),
            Table::new(BUCKETS, 2 * l * H1, 32767.0 / UNITS[OUT]).random(&mut rng, 0.06 * o.z),
            Table::new(1, if plain { WW } else { 0 }, 32767.0 / UNITS[MIX]).random(&mut rng, 0.25),
        ];
        State { t, n: 0, steps: 0, size: [0.0; 6], men: vec![], nm: vec![], lane: vec![], sums: vec![], x: vec![], o: vec![], d: vec![], dl: vec![], dc: vec![], dz: vec![], bucket: vec![], some: vec![] }
    })
}

/// q0 of the batch, and room for the rest.
pub fn begin(pool: &Pool, recs: &[Rec]) {
    assert!(!rel::xray() && (hot::rows() == 0 || hot::opt().right), "--shared: the relations need their columns to themselves");
    let o = opt();
    let l = o.k * W;
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let n = 2 * recs.len();
    st.n = n;
    st.some = recs[..recs.len().min(2048)].to_vec();
    st.men.resize(n, [0; 32]);
    st.nm.resize(n, 0);
    st.sums.resize(n * width(), 0.0);
    st.x.resize(n * l * (o.r + 1), 0.0);
    st.d.resize(n * l * o.r, 0.0);
    st.dz.resize(n / 2 * H1, 0.0);
    st.bucket.resize(n / 2, 0);
    for v in [&mut st.lane, &mut st.o, &mut st.dl, &mut st.dc] {
        v.resize(n * l, 0.0);
    }
    let (men, nm, lane) = (P(st.men.as_mut_ptr()), P(st.nm.as_mut_ptr()), P(st.lane.as_mut_ptr()));
    let (mw, bias) = (&st.t[MENS].w, &st.t[BIAS].w);
    par_units(pool, PARTS, &|p| {
        for i in part(recs.len(), p)..part(recs.len(), p + 1) {
            // SAFETY: each place once.
            unsafe {
                let m = &mut *(men.at(2 * i) as *mut [[u16; 32]; 2]);
                let c = men_of(&recs[i], m);
                for (s, m) in m.iter().enumerate() {
                    *nm.at(2 * i + s) = c as u8;
                    let q = lane.s((2 * i + s) * l, l);
                    q.copy_from_slice(&bias[..l]);
                    for &f in &m[..c] {
                        q.iter_mut().zip(&mw[f as usize * l..]).for_each(|(q, w)| *q += *w);
                    }
                    q.iter_mut().for_each(|q| *q = clip(*q));
                }
            }
        }
    });
    let t = [0, 1, 2, 3, 4, 5].map(|i| st.t[i].w.as_ptr());
    // SAFETY: no worker runs.
    unsafe { *VIEW.0.get() = Some(View { t, lane: st.lane.as_ptr(), sums: st.sums.as_mut_ptr(), x: st.x.as_mut_ptr(), o: st.o.as_mut_ptr(), d: st.d.as_mut_ptr(), dl: st.dl.as_mut_ptr(), dc: st.dc.as_mut_ptr(), dz: st.dz.as_mut_ptr(), bucket: st.bucket.as_mut_ptr() }) };
}

/// The relations' sums of both sides, side by side, out of what they add to the accumulators (2H).
#[inline]
pub fn gather(h: usize, acc: &[f32], sums: &mut [f32]) {
    let c = width() / 2;
    for (p, s) in sums.chunks_exact_mut(c).enumerate() {
        s.copy_from_slice(&acc[p * h / 2..][..c]);
    }
}
/// The way back: adds slopes of the sums to slopes of the accumulators.
#[inline]
pub fn scatter(h: usize, ds: &[f32], dacc: &mut [f32]) {
    let c = width() / 2;
    for (p, s) in ds.chunks_exact(c).enumerate() {
        dacc[p * h / 2..][..c].iter_mut().zip(s).for_each(|(a, b)| *a += *b);
    }
}
/// The matrices of one side.
#[inline(always)]
fn matrices(o: &Opt, b: &[f32], a: &[f32], s: &[f32], w: &mut [[f32; WW]; R]) {
    if o.lean {
        for (m, w) in w[..o.r].iter_mut().enumerate() {
            let at = m % o.sm * WW;
            let (b, s, (ai, aj)) = (&b[at..][..WW], &s[at..][..WW], a[m * 2 * W..][..2 * W].split_at(W));
            for j in 0..W {
                for i in 0..W {
                    w[j * W + i] = ai[i] * aj[j] * (b[j * W + i] + T * s[j * W + i]);
                }
            }
        }
        return;
    }
    for (m, w) in w[..o.r].iter_mut().enumerate() {
        let (b, a) = (&b[m * WW..][..WW], &a[m * WW..][..WW]);
        if o.kind == Kind::Plain {
            (0..WW).for_each(|k| w[k] = b[k] + a[k] * T * s[place(o, m, k)]);
        } else {
            let s = &s[place(o, m, 0)..][..WW];
            (0..WW).for_each(|k| w[k] = b[k] + a[k] * T * s[k]);
        }
    }
}

/// From the slope `g` of the matrix of read `m` to those of the sums, or else to those of B and A.
#[inline(always)]
fn through(o: &Opt, m: usize, g: &[f32; WW], b: &[f32], a: &[f32], s: &[f32], ds: Option<&mut [f32]>, own: Option<(&mut [f32], &mut [f32])>) {
    if o.lean {
        let at = m % o.sm * WW;
        let (ai, aj) = a[m * 2 * W..][..2 * W].split_at(W);
        if let Some(ds) = ds {
            let ds = &mut ds[at..][..WW];
            (0..WW).for_each(|k| ds[k] += g[k] * T * ai[k % W] * aj[k / W]);
        }
        if let Some((gb, ga)) = own {
            for k in 0..WW {
                let (i, j, v) = (k % W, k / W, b[at + k] + T * s[at + k]);
                gb[at + k] += g[k] * ai[i] * aj[j];
                ga[m * 2 * W + i] += g[k] * aj[j] * v;
                ga[m * 2 * W + W + j] += g[k] * ai[i] * v;
            }
        }
        return;
    }
    if let Some(ds) = ds {
        (0..WW).for_each(|k| ds[place(o, m, k)] += g[k] * T * a[m * WW + k]);
    }
    if let Some((gb, ga)) = own {
        for k in 0..WW {
            gb[m * WW + k] += g[k];
            ga[m * WW + k] += g[k] * T * s[place(o, m, k)];
        }
    }
}

/// What sample `i` adds to the 16 sums of the head's first layer; `sums`: `gather`'s.
#[inline]
pub fn add(i: usize, bucket: usize, sums: &[f32]) -> [f32; H1] {
    let (o, sw) = (opt(), width());
    let l = o.k * W;
    let mut z = [0.0; H1];
    // SAFETY: see `View`; this sample's own places, `begin` made room; nothing writes the tables before `finish`.
    unsafe {
        let v = view();
        let t = |i: usize, at: usize, n: usize| std::slice::from_raw_parts(v.t[i].add(at), n);
        for p in 0..2 {
            let q = 2 * i + p;
            let s = &sums[p * sw..][..sw];
            std::slice::from_raw_parts_mut(v.sums.add(q * sw), sw).copy_from_slice(s);
            let mut w = [[0.0f32; WW]; R];
            matrices(o, t(BASE, 0, o.base()), t(FACT, 0, o.r * o.fact()), s, &mut w);
            let lane = std::slice::from_raw_parts(v.lane.add(q * l), l);
            let x = std::slice::from_raw_parts_mut(v.x.add(q * l * (o.r + 1)), l * (o.r + 1));
            let out = std::slice::from_raw_parts_mut(v.o.add(q * l), l);
            if o.kind == Kind::Plain {
                let c = t(MIX, 0, WW);
                let mut y = [0.0f32; W];
                for j in 0..W {
                    for i in 0..W {
                        y[i] += c[j * W + i] * clip(w[0][j * W + i]) * clip(w[1][j * W + i]);
                    }
                }
                (0..W).for_each(|i| out[i] = clip(lane[i] + y[i]));
            } else {
                match o.kind {
                    Kind::Fixed => x[..l].iter_mut().zip(t(BIAS, l, l)).for_each(|(x, c)| *x = clip(*c)),
                    _ => x[..l].copy_from_slice(lane),
                }
                for r in 0..o.r {
                    let (from, to) = x[r * l..(r + 2) * l].split_at_mut(l);
                    for (from, to) in from.chunks_exact(W).zip(to.chunks_exact_mut(W)) {
                        let mut y = [0.0f32; W];
                        mul::<W>(&w[r], from, &mut y);
                        (0..W).for_each(|i| to[i] = clip(from[i] + y[i]));
                    }
                }
                let last = &x[o.r * l..];
                match o.kind {
                    Kind::Men => out.copy_from_slice(last),
                    _ => (0..l).for_each(|i| out[i] = clip(lane[i] + last[i])),
                }
            }
            for (u, o) in t(OUT, (bucket * 2 + p) * l * H1, l * H1).chunks_exact(H1).zip(out) {
                z.iter_mut().zip(u).for_each(|(z, u)| *z += *u * *o);
            }
        }
    }
    z
}
/// The way back from the slopes `dz` of these 16 sums; `ds` gets the slopes of the relations' sums.
#[inline]
pub fn keep(i: usize, bucket: usize, dz: &[f32], ds: &mut [f32]) {
    let (o, sw) = (opt(), width());
    let l = o.k * W;
    ds.fill(0.0);
    // SAFETY: as in `add`, which ran for this sample.
    unsafe {
        let v = view();
        let t = |i: usize, at: usize, n: usize| std::slice::from_raw_parts(v.t[i].add(at), n);
        *v.bucket.add(i) = bucket as u8;
        std::slice::from_raw_parts_mut(v.dz.add(i * H1), H1).copy_from_slice(&dz[..H1]);
        for p in 0..2 {
            let q = 2 * i + p;
            let (s, ds) = (std::slice::from_raw_parts(v.sums.add(q * sw), sw), &mut ds[p * sw..][..sw]);
            let mut w = [[0.0f32; WW]; R];
            let (b, a) = (t(BASE, 0, o.base()), t(FACT, 0, o.r * o.fact()));
            matrices(o, b, a, s, &mut w);
            let x = std::slice::from_raw_parts(v.x.add(q * l * (o.r + 1)), l * (o.r + 1));
            let out = std::slice::from_raw_parts(v.o.add(q * l), l);
            let d = std::slice::from_raw_parts_mut(v.d.add(q * l * o.r), l * o.r);
            let (dl, dc) = (std::slice::from_raw_parts_mut(v.dl.add(q * l), l), std::slice::from_raw_parts_mut(v.dc.add(q * l), l));
            // Slopes of what the head sees.
            let mut dx = [0.0f32; K * W];
            let dx = &mut dx[..l];
            for (d, u) in dx.iter_mut().zip(t(OUT, (bucket * 2 + p) * l * H1, l * H1).chunks_exact(H1)) {
                *d = u.iter().zip(dz).map(|(u, z)| u * z).sum();
            }
            if o.kind != Kind::Men {
                dx.iter_mut().zip(out).for_each(|(d, o)| *d *= live(*o));
                dl.copy_from_slice(dx);
            }
            if o.kind == Kind::Plain {
                let mut g = [[0.0f32; WW]; 2];
                plain_back(t(MIX, 0, WW), &w, dx, &mut g, None);
                for m in 0..2 {
                    through(o, m, &g[m], b, a, s, Some(&mut *ds), None);
                }
                continue;
            }
            for r in (0..o.r).rev() {
                let mut g = [0.0f32; WW];
                for k in 0..o.k {
                    let at = k * W..(k + 1) * W;
                    let (d, dx) = (&mut d[r * l..(r + 1) * l][at.clone()], &mut dx[at.clone()]);
                    let (from, to) = (&x[r * l..(r + 1) * l][at.clone()], &x[(r + 1) * l..(r + 2) * l][at]);
                    (0..W).for_each(|i| d[i] = dx[i] * live(to[i]));
                    dx.copy_from_slice(d);
                    mul_t::<W>(&w[r], d, dx);
                    outer::<W>(&mut g, d, from);
                }
                through(o, r, &g, b, a, s, Some(&mut *ds), None);
            }
            if o.kind == Kind::Men { dl.copy_from_slice(dx) } else { dc.copy_from_slice(dx) }
        }
    }
}
/// Slopes of both matrices of the plain control, and of C.
#[inline(always)]
fn plain_back(c: &[f32], w: &[[f32; WW]; R], dy: &[f32], g: &mut [[f32; WW]; 2], gc: Option<&mut [f32]>) {
    let u = |m: usize, k: usize| clip(w[m][k]);
    for j in 0..W {
        for i in 0..W {
            let k = j * W + i;
            g[0][k] = dy[i] * c[k] * u(1, k) * live(u(0, k));
            g[1][k] = dy[i] * c[k] * u(0, k) * live(u(1, k));
        }
    }
    if let Some(gc) = gc {
        for j in 0..W {
            for i in 0..W {
                gc[j * W + i] += dy[i] * u(0, j * W + i) * u(1, j * W + i);
            }
        }
    }
}

/// The slopes of the batch's summed loss in every table.
fn slopes(pool: &Pool, st: &State) -> [Vec<f32>; 6] {
    let (o, n, sw) = (opt(), st.n, width());
    let l = o.k * W;
    let mut parts: Vec<[Vec<f32>; 6]> = (0..PARTS).map(|_| [0, 1, 2, 3, 4, 5].map(|i| vec![0.0; st.t[i].w.len()])).collect();
    let to = P(parts.as_mut_ptr());
    par_units(pool, PARTS, &|p| {
        // SAFETY: each part its own tables.
        let [gb, ga, gm, gc, gu, gx] = unsafe { &mut *to.at(p) };
        for q in part(n / 2, p) * 2..part(n / 2, p + 1) * 2 {
            let s = &st.sums[q * sw..][..sw];
            let (dl, lane) = (&st.dl[q * l..][..l], &st.lane[q * l..][..l]);
            let mut g = [[0.0f32; WW]; R];
            if o.kind == Kind::Plain {
                let mut w = [[0.0f32; WW]; R];
                matrices(o, &st.t[BASE].w, &st.t[FACT].w, s, &mut w);
                plain_back(&st.t[MIX].w, &w, dl, (&mut g[..2]).try_into().unwrap(), Some(gx));
            } else {
                let (x, d) = (&st.x[q * l * (o.r + 1)..], &st.d[q * l * o.r..]);
                for r in 0..o.r {
                    for k in 0..o.k {
                        outer::<W>(&mut g[r], &d[r * l + k * W..][..W], &x[r * l + k * W..][..W]);
                    }
                }
            }
            for m in 0..o.r {
                through(o, m, &g[m], &st.t[BASE].w, &st.t[FACT].w, s, None, Some((&mut *gb, &mut *ga)));
            }
            let mut d = [0.0f32; K * W];
            for i in 0..l {
                d[i] = dl[i] * live(lane[i]);
                gc[i] += d[i];
                if o.kind == Kind::Fixed {
                    gc[l + i] += st.dc[q * l + i] * live(st.x[q * l * (o.r + 1) + i]);
                }
            }
            for &f in &st.men[q][..st.nm[q] as usize] {
                gm[f as usize * l..][..l].iter_mut().zip(&d).for_each(|(g, d)| *g += *d);
            }
            let gu = &mut gu[(st.bucket[q / 2] as usize * 2 + q % 2) * l * H1..][..l * H1];
            for (g, x) in gu.chunks_exact_mut(H1).zip(&st.o[q * l..]) {
                g.iter_mut().zip(&st.dz[q / 2 * H1..]).for_each(|(g, z)| *g += *x * *z);
            }
        }
    });
    // Parts in order: the same sums with any number of threads.
    let mut all = parts.remove(0);
    for p in &parts {
        all.iter_mut().flatten().zip(p.iter().flatten()).for_each(|(a, b)| *a += *b);
    }
    all
}
/// An Adam step of every row with a slope.
pub fn finish(pool: &Pool, n: usize, lr: f32) {
    let o = opt();
    // SAFETY: see `state`.
    let st = unsafe { state() };
    assert_eq!(st.n, 2 * n);
    let all = slopes(pool, st);
    st.steps += 1;
    for (i, mut g) in all.into_iter().enumerate().filter(|g| !g.1.is_empty()) {
        st.size[i] += rms(&mut g.iter().copied());
        g.iter_mut().for_each(|g| *g *= 1.0 / n as f32);
        let rate = [o.rate, o.rate, o.qrate / o.z, o.qrate / o.z, o.z, o.rate][i];
        let (wid, open) = (st.t[i].wid, st.t[i].open());
        for (f, g) in g.chunks_exact(wid).enumerate() {
            if g.iter().any(|g| *g != 0.0) {
                // SAFETY: one thread.
                unsafe { open.step(f, g, lr * rate) };
            }
        }
    }
}

// ---------------------------------------------------------------- files and values

static WHOLE: RwLock<Option<[Vec<i16>; 6]>> = RwLock::new(None);
fn path(net: &Path) -> std::path::PathBuf {
    let mut s = net.as_os_str().to_owned();
    s.push(".shr");
    s.into()
}
/// Rounds the numbers as a file holds them, for `value`, and writes `<net>.shr` if a name is given.
pub fn export(net: Option<&Path>) {
    if !on() {
        return;
    }
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let w = [0, 1, 2, 3, 4, 5].map(|i| st.t[i].w.iter().map(|x| (x * unit(i)).round().clamp(-32767.0, 32767.0) as i16).collect::<Vec<_>>());
    if st.n > 0 {
        let (o, l) = (opt(), opt().k * W);
        let out = |v: &[f32]| 100.0 * v.iter().filter(|x| live(**x) == 0.0).count() as f64 / v.len().max(1) as f64;
        print!("shared: sums {:.3}, q0 {:.3}, {:.1}% clipped", rms(&mut st.sums.iter().copied()), rms(&mut st.lane.iter().copied()), out(&st.lane));
        if o.kind != Kind::Plain {
            for r in 0..o.r {
                let (mut c, mut to) = (vec![], vec![]);
                for x in st.x.chunks_exact(l * (o.r + 1)) {
                    c.extend((0..l).map(|i| x[(r + 1) * l + i] - x[r * l + i]));
                    to.extend_from_slice(&x[(r + 1) * l..(r + 2) * l]);
                }
                print!("; read: change {:.3}, {:.1}% clipped", rms(&mut c.iter().copied()), out(&to));
            }
        }
        println!("; into the head's matrix {:.3}, {:.1}% clipped", rms(&mut st.o.iter().copied()), out(&st.o));
        print!("shared: size and slope of");
        for i in (0..6).filter(|&i| !st.t[i].w.is_empty()) {
            print!(" {} {:.3} {:.2e},", NAMES[i], rms(&mut st.t[i].w.iter().copied()), st.size[i] / st.steps.max(1) as f64);
        }
        println!(" A at its limit {:.1}%", 100.0 * w[FACT].iter().filter(|x| x.abs() == 32767).count() as f64 / w[FACT].len() as f64);
    }
    if let Some(n) = net {
        std::fs::write(path(n), w.iter().flatten().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    }
    *WHOLE.write().unwrap() = Some(w);
    // What rounding of everything but the relations' rows does, on the first samples of the batch with their sums. `begin` and `add` take
    // the state for themselves, so `st` ends before them; what is read after them comes from a fresh borrow.
    let (sw, m) = (width(), st.some.len());
    if m > 0 {
        let sums: Vec<f32> = st.sums[..2 * m * sw].iter().map(|s| (s * QA).round() / QA).collect();
        let recs = std::mem::take(&mut st.some);
        Pool::with(1, |pool| begin(pool, &recs));
        let (mut a, mut b) = (0.0, 0.0);
        for (i, r) in recs.iter().enumerate() {
            let s = &sums[2 * i * sw..][..2 * sw];
            for (x, y) in add(i, i % BUCKETS, s).iter().zip(value(r, i % BUCKETS, s)) {
                (a, b) = (a + (x * x) as f64, b + ((x - y) * (x - y)) as f64);
            }
        }
        if opt().lean {
            // `value` cuts a read at twice the clip before the factors a; training does not.
            // SAFETY: see `state`; `begin` is over, and `add` left no borrow.
            let st = unsafe { &*(state() as *const State) };
            let (o, l) = (opt(), opt().k * W);
            let (b, f) = (&st.t[BASE].w, &st.t[FACT].w);
            let (mut past, mut all, mut most) = (0, 0, 0.0f32);
            for q in 0..2 * m {
                for r in 0..o.r {
                    let (at, c) = (r % o.sm * WW, &f[r * 2 * W + W..][..W]);
                    for x in st.x[(q * (o.r + 1) + r) * l..][..l].chunks_exact(W) {
                        for i in 0..W {
                            let y: f32 = (0..W).map(|j| c[j] * x[j] * (b[at + j * W + i] + T * sums[q * sw + at + j * W + i])).sum();
                            (past, all, most) = (past + (y.abs() > 2.0) as u32, all + 1, most.max(y.abs()));
                        }
                    }
                }
            }
            println!("shared: lean: {:.3}% of the reads' numbers past 2 before the factors, largest {most:.2}", 100.0 * past as f64 / all as f64);
        }
        println!("shared: into the head {:.4}, rounding {:.5}", (a / (m * H1) as f64).sqrt(), (b / (m * H1) as f64).sqrt());
    }
}
/// Reads `<net>.shr`, for `value` and, with `start`, as the start of a training.
pub fn load(net: &Path, start: bool) {
    if !on() {
        return;
    }
    let p = path(net);
    let Ok(b) = std::fs::read(&p) else {
        assert!(start, "--shared: no {}", p.display());
        println!("shared: no {}, its own start", p.display());
        return;
    };
    let o = opt();
    let l = o.k * W;
    let len = [o.base(), o.r * o.fact(), MEN * l, 2 * l, BUCKETS * 2 * l * H1, if o.kind == Kind::Plain { WW } else { 0 }];
    assert_eq!(b.len(), 2 * len.iter().sum::<usize>(), "{}: size", p.display());
    let mut at = 0;
    let w = len.map(|n| {
        at += 2 * n;
        b[at - 2 * n..at].chunks_exact(2).map(|c| i16::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>()
    });
    if start {
        // SAFETY: see `state`.
        let t = unsafe { &mut state().t };
        for (i, w) in w.iter().enumerate() {
            t[i].w = w.iter().map(|&x| x as f32 / unit(i)).collect();
        }
    }
    *WHOLE.write().unwrap() = Some(w);
}
/// What a record adds to the 16 sums of the head's first layer, from the rounded numbers, in the engine's whole numbers up to U.
/// `sums`: `gather`'s, whole numbers of 1/255.
pub fn value(r: &Rec, bucket: usize, sums: &[f32]) -> [f32; H1] {
    #[cfg(test)]
    if tests::NAIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return tests::naive(r, bucket, sums);
    }
    let (o, sw, mut z) = (opt(), width(), [0.0f32; H1]);
    let t = WHOLE.read().unwrap();
    let Some([base, scale, rows, bias, u, c]) = t.as_ref() else { return z };
    let l = o.k * W;
    let mut men = [[0; 32]; 2];
    let n = men_of(r, &mut men);
    let near = |x: i32, by: u32| (x + (1 << (by - 1))) >> by;
    for p in 0..2 {
        let lane: Vec<i32> = (0..l).map(|i| near(bias[i] as i32 + men[p][..n].iter().map(|&f| rows[f as usize * l + i] as i32).sum::<i32>(), 2).clamp(-2032, 2032)).collect();
        let s: Vec<i32> = sums[p * sw..][..sw].iter().map(|s| (s * QA).round() as i32).collect();
        // Sums and matrices hold 16 bits.
        let w = |m: usize, k: usize| (base[m * WW + k] as i32 + near(scale[m * WW + k] as i32 * s[place(o, m, k)].clamp(-32768, 32767), 13)).clamp(-32768, 32767);
        let mut q: Vec<i32>;
        if o.kind == Kind::Plain {
            q = (0..W).map(|i| {
                let y: i64 = (0..W).map(|j| ((w(0, j * W + i).clamp(-1024, 1024) * w(1, j * W + i).clamp(-1024, 1024)) >> 10) as i64 * c[j * W + i] as i64).sum();
                ((y * 2032 + (1 << 21)) >> 22) as i32
            }).collect();
        } else {
            q = if o.kind == Kind::Fixed { bias[l..].iter().map(|&b| near(b as i32, 2).clamp(-2032, 2032)).collect() } else { lane.clone() };
            for r in 0..o.r {
                if o.lean {
                    let (at, by) = (r % o.sm * WW, &scale[r * 2 * W..][..2 * W]);
                    let short = |x: i32| x.clamp(-32768, 32767);
                    for q in q.chunks_exact_mut(W) {
                        let c: [i32; W] = std::array::from_fn(|j| near(8 * q[j] * by[W + j] as i32, 15));
                        for i in 0..W {
                            // In 1/256 x 1/16256; cut to 16 bits at 1/16256, two times the clip.
                            debug_assert!((0..W).map(|j| (base[at + j * W + i] as i32 + s[at + j * W + i]).unsigned_abs() as u64).sum::<u64>() <= 16 * 8192, "the sum needs more than 32 bits");
                            let y: i32 = (0..W).map(|j| short(base[at + j * W + i] as i32 + s[at + j * W + i]) * c[j]).sum();
                            q[i] = (q[i] + near(near(short(near(y, 8)) * by[i] as i32, 15), 3)).clamp(-2032, 2032);
                        }
                    }
                    continue;
                }
                let m: Vec<i32> = (0..WW).map(|k| w(r, k)).collect();
                for q in q.chunks_exact_mut(W) {
                    let y: [i32; W] = std::array::from_fn(|i| (0..W).map(|j| m[j * W + i] * q[j]).sum());
                    q.iter_mut().zip(y).for_each(|(q, y)| *q = (*q + near(y, 10)).clamp(-2032, 2032));
                }
            }
        }
        if o.kind != Kind::Men {
            q.iter_mut().zip(&lane).for_each(|(q, l)| *q = (*q + *l).clamp(-2032, 2032));
        }
        for (u, q) in u[(bucket * 2 + p) * l * H1..].chunks_exact(H1).zip(&q) {
            z.iter_mut().zip(u).for_each(|(z, u)| *z += *u as f32 / UNITS[OUT] * (*q as f32 / QQ));
        }
    }
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    /// `value` by plain sums, from the unrounded numbers.
    pub(super) static NAIVE: AtomicBool = AtomicBool::new(false);
    pub(super) fn naive(r: &Rec, bucket: usize, sums: &[f32]) -> [f32; H1] {
        let (o, st) = (opt(), unsafe { &*(state() as *const State) });
        let t = |i: usize, k: usize| st.t[i].w[k] as f64;
        let c = |x: f64| x.clamp(-1.0, 1.0);
        let (l, mut men, mut z) = (o.k * 16, [[0; 32]; 2], [0.0; H1]);
        let n = men_of(r, &mut men);
        for p in 0..2 {
            let s = &sums[p * o.sm * 256..];
            // Row i, column j of the matrix of read m.
            let w = |m: usize, i: usize, j: usize| {
                let k = 16 * j + i;
                let from = match (o.kind, o.sm, m) { (Kind::Plain, 1, 1) => (k + 37) % 256, (Kind::Plain, 2, 1) => 256 + (k + 37) % 256, (_, 2, 1 | 3) => 256 + k, _ => k };
                if o.lean {
                    let at = m % o.sm * 256 + k;
                    return t(FACT, m * 32 + i) * t(FACT, m * 32 + 16 + j) * (t(BASE, at) + s[at] as f64 * 255.0 / 256.0);
                }
                t(BASE, m * 256 + k) + t(FACT, m * 256 + k) * s[from] as f64 * 255.0 / 256.0
            };
            let lane: Vec<f64> = (0..l).map(|i| c(t(BIAS, i) + men[p][..n].iter().map(|&f| t(MENS, f as usize * l + i)).sum::<f64>())).collect();
            let mut out = lane.clone();
            for k in 0..o.k {
                let mut q: Vec<f64> = (0..16).map(|i| if o.kind == Kind::Fixed { c(t(BIAS, l + k * 16 + i)) } else { lane[k * 16 + i] }).collect();
                if o.kind == Kind::Plain {
                    q = (0..16).map(|i| (0..16).map(|j| t(MIX, 16 * j + i) * c(w(0, i, j)) * c(w(1, i, j))).sum()).collect();
                } else {
                    for m in 0..o.r {
                        q = (0..16).map(|i| c(q[i] + (0..16).map(|j| w(m, i, j) * q[j]).sum::<f64>())).collect();
                    }
                }
                for i in 0..16 {
                    out[k * 16 + i] = if o.kind == Kind::Men { q[i] } else { c(q[i] + lane[k * 16 + i]) };
                }
            }
            for k in 0..H1 {
                z[k] += (0..l).map(|j| t(OUT, ((bucket * 2 + p) * l + j) * H1 + k) * out[j]).sum::<f64>();
            }
        }
        z.map(|z| z as f32)
    }

    /// Process-wide state, so each case runs in a child.
    #[test]
    fn shared() {
        for mode in ["256 1", "256 2", "512 2", "512 4", "256 2 --shared-queries 3", "256 2 --shared-range 4", "256 2 --shared-query fixed", "256 2 --shared-plain", "512 2 --shared-plain", "256 2 --shared-lean", "512 2 --shared-lean --shared-queries 2", "256 2 --shared-lean --shared-query fixed"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "shared::tests::child", "--ignored", "--nocapture", "--test-threads", "1"]).env("NNUE_SHARED_CHILD", mode).output().unwrap();
            let t = String::from_utf8_lossy(&o.stdout);
            assert!(o.status.success() && t.contains("CHILD DONE"), "{mode}: {t}{}", String::from_utf8_lossy(&o.stderr));
            println!("== {mode}: {t}");
        }
    }

    #[test]
    #[ignore = "run by `shared` in a child process"]
    fn child() {
        use crate::{batch::BatchTrainer, *};
        let Ok(mode) = std::env::var("NNUE_SHARED_CHILD") else { return };
        let (wd, mode) = mode.split_once(' ').unwrap();
        let wd: usize = wd.parse().unwrap();
        rel::set(2, wd);
        let mut a: Vec<String> = format!("--shared {mode}").split(' ').map(String::from).collect();
        take(&mut a);
        assert!(a.is_empty());
        let kl = KingLayout::by_name("kb8m");
        let sh = Shape { h: 2 * wd, buckets: 8, kb: kl.kb(), hd: 3 };
        let mut rng = Rng::new(7);
        let mut p = init_params(sh, &mut rng);
        p[sh.ft_b()..sh.out_w()].fill(0.3);
        for x in &mut p[sh.rel_off()..sh.len()] {
            *x = rng.uniform(0.05);
        }
        let (recs, mirror) = crate::tests::test_recs(130);
        NO_QAT.with(|c| c.set(true));
        let st = unsafe { state() };
        // `s.rec` is the record as it came; the relations of the sample are mirrored with it, so the sums are those of `rel::add`.
        let fwd = |p: &[f32], whole: bool| {
            NAIVE.store(!whole, Relaxed);
            let l = recs.iter().zip(&mirror).map(|(r, &m)| {
                let s = decode(r, 0.5, 8, m, kl);
                let e = sigmoid(forward(p, sh, &s, &mut vec![0.0; 2 * sh.h])) - s.target;
                (e * e) as f64
            }).sum::<f64>();
            NAIVE.store(false, Relaxed);
            l
        };
        // One thread: `NO_QAT` holds for this thread only.
        batch::Pool::with(1, |pool| {
            let mut bt = BatchTrainer::new(sh, 64, true, 0, false);
            let mut loss = |p: &[f32]| {
                begin(pool, &recs);
                bt.batch(pool, p, &recs, &mirror, 0.5, kl)
            };
            st.t[OUT].w.iter_mut().for_each(|x| *x *= 3.0);
            st.t[BASE].w.iter_mut().for_each(|x| *x += rng.uniform(0.03));
            // Larger than at the start, so that differences of the loss stand out from its rounding.
            st.t[MIX].w.iter_mut().for_each(|x| *x *= 4.0);
            let base = loss(&p);
            let f = fwd(&p, false);
            assert!((base - f).abs() < 1e-5 * base, "{base} {f}");
            let keep = std::mem::replace(&mut st.t[FACT].w, vec![0.0; opt().r * opt().fact()]);
            let none = loss(&p);
            st.t[FACT].w = keep;
            assert!((none - base).abs() > 1e-5 * base, "no effect: {none} {base}");
            loss(&p);
            let g = slopes(pool, st);
            let mut worst = [0.0f64; 7];
            let off = |num: f64, g: f32| (num - g as f64).abs() / (num.abs() + 3e-3);
            let mut pick = |g: &[f32]| {
                let mut by: Vec<usize> = (0..g.len()).filter(|&i| g[i] != 0.0).collect();
                by.sort_by(|&a, &b| g[b].abs().total_cmp(&g[a].abs()));
                let some: Vec<usize> = (0..25).map(|_| by[rng.below(by.len().div_ceil(2))]).collect();
                by.into_iter().take(25).chain(some).collect::<Vec<_>>()
            };
            let mut judge = |t: usize, mut o: Vec<f64>| {
                o.sort_by(f64::total_cmp);
                // A number whose step crosses a clip is off; most are not.
                worst[t] = o[o.len() * 9 / 10];
                assert!(worst[t] < 0.05, "{t}: {o:?}");
            };
            for t in 0..6 {
                if g[t].is_empty() {
                    continue;
                }
                let o = pick(&g[t]).into_iter().map(|at| {
                    let old = st.t[t].w[at];
                    // A moves little: a longer step, or the loss's rounding shows.
                    let e = if t == FACT { 1e-2 } else { 1e-3 };
                    let l = [e, -e].map(|e| { st.t[t].w[at] = old + e; loss(&p) });
                    st.t[t].w[at] = old;
                    off((l[0] - l[1]) / 2.0 / e as f64, g[t][at])
                }).collect();
                judge(t, o);
            }
            // The relations' rows, through both their uses; and that the second use matters there.
            let grads = |p: &[f32]| {
                let mut bt = BatchTrainer::new(sh, 64, true, 0, false);
                begin(pool, &recs);
                bt.batch(pool, p, &recs, &mirror, 0.5, kl);
                bt.grad_rest()[sh.rel_off() - sh.ft_b()..].to_vec()
            };
            let gr = grads(&p);
            let u = std::mem::replace(&mut st.t[OUT].w, vec![0.0; g[OUT].len()]);
            let plain = grads(&p);
            st.t[OUT].w = u;
            let diff = gr.iter().zip(&plain).map(|(a, b)| ((a - b) * (a - b)) as f64).sum::<f64>().sqrt() / gr.iter().map(|a| (a * a) as f64).sum::<f64>().sqrt();
            assert!(diff > 1e-3, "{diff}");
            let mut p2 = p.clone();
            let o = pick(&gr).into_iter().map(|at| {
                let k = sh.rel_off() + at;
                let l = [1e-3, -1e-3].map(|e| { p2[k] = p[k] + e; loss(&p2) });
                p2[k] = p[k];
                off((l[0] - l[1]) / 2e-3, gr[at])
            }).collect();
            judge(6, o);
            println!("loss {base:.6}, listed {f:.6}, without the sums {none:.6}; rows' slopes by the reads {diff:.3}; nine in ten slopes at most this far off: {worst:.4?}");
            // Rounded, written, read again: the same numbers, near the unrounded ones.
            let file = std::env::temp_dir().join(format!("shared-test-{}.bin", std::process::id()));
            for x in &mut p[sh.rel_off()..] {
                *x = (*x * QA).round() / QA;
            }
            let base = loss(&p);
            export(Some(&file));
            let t = WHOLE.write().unwrap().take();
            let empty = fwd(&p, true);
            load(&file, false);
            assert_eq!(t, *WHOLE.read().unwrap());
            let whole = fwd(&p, true);
            assert!(whole != empty && (whole - base).abs() < 3e-3 * base, "{whole} {base} {empty}");
            load(&file, true);
            let back = loss(&p);
            assert!((back - base).abs() < 3e-3 * base, "{back} {base}");
            std::fs::remove_file(path(&file)).unwrap();
            println!("unrounded {base:.6}, rounded {whole:.6}");
        });
        // The same numbers with one thread and with four, through whole steps of the trainer; and they lower the loss.
        NO_QAT.with(|c| c.set(false)); // it holds for this thread only
        let many: Vec<Rec> = recs.iter().cycle().take(3000).copied().collect();
        let flags: Vec<bool> = (0..many.len()).map(|i| i % 3 == 0).collect();
        let w: Vec<Vec<u32>> = [1, 4].iter().map(|&n| {
            unsafe { *STATE.0.get() = None };
            let (mut p, mut bt) = (p.clone(), BatchTrainer::new(sh, 64, false, 0, false));
            let mut ad = Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 };
            let l: Vec<f64> = batch::Pool::with(n, |pool| (0..5).map(|_| bt.step(pool, &mut p, &mut ad, &many, &flags, 0.5, kl, 3e-4, 0.0)).collect());
            assert!(l[4] < l[0], "{l:?}");
            bt.export(&mut p, &mut ad);
            unsafe { state() }.t.iter().flat_map(|t| t.w.iter().chain(&t.m).chain(&t.v)).chain(&p).map(|x| x.to_bits()).collect()
        }).collect();
        assert!(w[0] == w[1], "threads");
        // The net's outputs, rounded part and all, as bits.
        let fwd_all = |p: &[f32]| -> Vec<u32> { many[..200].iter().map(|r| forward(p, sh, &decode(r, 0.5, 8, false, kl), &mut vec![0.0; 2 * sh.h]).to_bits()).collect() };
        // Two exports after a batch larger than what they look at, and a reload, change nothing: the files agree, and the next step gives the same numbers as
        // without them.
        let w: Vec<Vec<u32>> = [false, true].iter().map(|&look| {
            unsafe { *STATE.0.get() = None };
            let (mut p, mut bt) = (p.clone(), BatchTrainer::new(sh, 64, false, 0, false));
            let mut ad = Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 };
            let file = std::env::temp_dir().join(format!("shared-twice-{}.bin", std::process::id()));
            batch::Pool::with(2, |pool| (0..3).for_each(|i| {
                if look && i == 2 {
                    export(Some(&file));
                    let (a, seen) = (std::fs::read(path(&file)).unwrap(), fwd_all(&p));
                    export(Some(&file));
                    assert!(a == std::fs::read(path(&file)).unwrap() && seen == fwd_all(&p));
                    load(&file, false);
                    assert!(seen == fwd_all(&p), "reload");
                    std::fs::remove_file(path(&file)).unwrap();
                }
                bt.step(pool, &mut p, &mut ad, &many, &flags, 0.5, kl, 3e-4, 0.0);
            }));
            bt.export(&mut p, &mut ad);
            unsafe { state() }.t.iter().flat_map(|t| t.w.iter().chain(&t.m).chain(&t.v)).chain(&p).map(|x| x.to_bits()).collect()
        }).collect();
        assert!(w[0] == w[1], "exports");
        println!("CHILD DONE");
    }
}
