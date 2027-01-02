//! Position-dependent layers (`--dyn R`, docs/dynamic-layers-study-2027-01-01.md): every relation (`rel.rs`, `full`) has a row of a table of
//! its own, `M` matrices of W x W numbers (`--dyn-width` 16 or 32). For each side, W_m = B_m + the sum of its relations' rows m, and
//!     q0 = clip(b + sum of the rows of its men),   q(r+1) = clip(q(r) + W_(r mod M) q(r)),   r < R,
//! clip to +-1. Men and relations as the side sees the board, its king on files a-d. Both sides' q(R), times a matrix U of the output
//! bucket, are added to the 16 sums of the head's first layer, before its activation and its way straight to the output.
//! `--dyn-mats M`: default min(R, 2); more reads use the matrices in turn. `--dyn 0`: the lanes q0 alone.
//! Controls, with the same q0 and the same U: `--dyn-query fixed`: the reads start from a learned constant c instead of q0, and the head
//! sees clip(q0 + q(R)). `--dyn-fixed` (with `--dyn 2`): a fixed network on the same sums; the head sees clip(q0 + y),
//! y_i = sum_j A_ij clip(W_0[i,j]) clip(W_1[i,j]): W x W products and as many weights, the multiplications of two reads.
//! Rates: `--dyn-rate` for the matrices (rows, B, A), `--dyn-qrate` for q0's rows, b and c, times the net's; U learns at the net's.
//! `--dyn-range Z` (default 1): the clip is Z times as far away. Done by units: q0's rows, b and c start at and learn by 1/Z of the
//! usual, U by Z times.
//!
//! Start: the rows and B zero, so that the net starts as one with W more plain lanes; q0's rows and U random, so that both the
//! matrices and U have slopes from the first batch. (For `--dyn-fixed` B is random: a product of two zeros has no slope.)
//!
//! In whole numbers, what an engine would hold and `value` computes: q in 1/2032, 16 bits; q0's rows and sums 16 bits in 1/8128 (the
//! sum fits while it is within 4 of the clip's 1; `export` prints the largest seen); the matrices' rows signed bytes in 1/256, sums in 16 bits; (sum_j W_ij q_j + 128) >> 8 in 32 bits. U and A in 1/4096, 16 bits. Training does not round.
//! File `<net>.dyn`: the rows of the relations (matrix, column j, row i), then 16-bit numbers: B, men's rows, b and c, U, A.
//!
//! How it trains: nothing here depends on the rest of the net but the slopes that come back from the head, so `begin` does all reads of
//! the batch before the net's own pass, and `finish` all of the way back. Both go by relation: a row, held in the nearest cache, meets all
//! its samples, and only the W numbers of q travel. So 512 numbers a relation cost arithmetic, not memory traffic.

use super::allpairs::{big, fetch, P};
use super::batch::{par_units, Pool};
use super::{rel, Rec, Rng, Sample, H1};
use std::cell::UnsafeCell;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

const REL: usize = rel::FULL;
pub(super) const MEN: usize = 768;
pub(super) const BUCKETS: usize = 8;
pub(super) const PARTS: usize = 8;
/// Samples of a relation that are fetched ahead.
const AHEAD: usize = 8;
/// Units of q, of q0's rows, of the matrices, of U and A.
const QQ: f32 = 2032.0;
const QL: f32 = 8128.0;
const QM: f32 = 256.0;
const QU: f32 = 4096.0;
const WIDE: f32 = 32767.0 / QU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Dyn,
    FixedQuery,
    FixedNet,
}
#[derive(Clone, Copy)]
pub struct Opt {
    on: bool,
    r: usize,
    m: usize,
    w: usize,
    kind: Kind,
    rate: f32,
    qrate: f32,
    z: f32,
}
impl Opt {
    /// Numbers of a relation's row.
    fn s(&self) -> usize {
        self.m * self.w * self.w
    }
}
static OPT: OnceLock<Opt> = OnceLock::new();
static OFF: Opt = Opt { on: false, r: 0, m: 0, w: 16, kind: Kind::Dyn, rate: 1.0, qrate: 1.0, z: 1.0 };
fn opt() -> &'static Opt {
    OPT.get().unwrap_or(&OFF)
}
#[inline(always)]
pub fn on() -> bool {
    opt().on
}
pub fn take(rest: &mut Vec<String>) {
    let mut val = |name: &str| rest.iter().position(|a| a == name).map(|i| rest.drain(i..i + 2).nth(1).unwrap());
    let r = val("--dyn").map(|v| v.parse::<usize>().expect("--dyn R"));
    let (m, w) = (val("--dyn-mats").map(|v| v.parse::<usize>().expect("--dyn-mats")), val("--dyn-width").map(|v| v.parse::<usize>().expect("--dyn-width")));
    let (rate, qrate) = (val("--dyn-rate").map(|v| v.parse().expect("--dyn-rate")), val("--dyn-qrate").map(|v| v.parse().expect("--dyn-qrate")));
    let z = val("--dyn-range").map(|v| v.parse().expect("--dyn-range"));
    let query = val("--dyn-query");
    let fixed = rest.iter().position(|a| a == "--dyn-fixed").map(|i| rest.remove(i)).is_some();
    let Some(r) = r else {
        assert!(m.is_none() && w.is_none() && rate.is_none() && qrate.is_none() && z.is_none() && query.is_none() && !fixed, "the other --dyn switches go with --dyn R");
        return;
    };
    let kind = match (query.as_deref(), fixed) {
        (None | Some("men"), false) => Kind::Dyn,
        (Some("fixed"), false) => Kind::FixedQuery,
        (None, true) => Kind::FixedNet,
        _ => panic!("--dyn-query men|fixed, or --dyn-fixed"),
    };
    let (m, w) = (m.unwrap_or(r.min(2)), w.unwrap_or(16));
    assert!(w == 16 || w == 32, "--dyn-width 16|32");
    assert!(r <= 8 && m <= r && (m > 0) == (r > 0), "--dyn R, at most 8, with 1 to R matrices");
    assert!(kind == Kind::Dyn || r > 0);
    assert!(kind != Kind::FixedNet || r == 2 && m == 2, "--dyn-fixed goes with --dyn 2");
    let _ = OPT.set(Opt { on: true, r, m, w, kind, rate: rate.unwrap_or(1.0), qrate: qrate.unwrap_or(1.0), z: z.unwrap_or(1.0) });
}

// ---------------------------------------------------------------- weights

/// Rows of weights with their Adam moments; `n` steps of each row.
#[derive(Default)]
pub(super) struct Table {
    pub(super) w: Vec<f32>,
    pub(super) m: Vec<f32>,
    pub(super) v: Vec<f32>,
    n: Vec<u32>,
    pub(super) wid: usize,
    clip: f32,
}
impl Table {
    pub(super) fn new(rows: usize, wid: usize, clip: f32) -> Self {
        let n = rows * wid;
        Table { w: big(n), m: big(n), v: big(n), n: vec![0; rows], wid, clip }
    }
    pub(super) fn random(mut self, rng: &mut Rng, a: f32) -> Self {
        self.w.iter_mut().for_each(|x| *x = rng.uniform(a));
        self
    }
    /// Pointers to the rows, for steps of different rows at once.
    pub(super) fn open(&mut self) -> Open {
        Open { w: P(self.w.as_mut_ptr()), m: P(self.m.as_mut_ptr()), v: P(self.v.as_mut_ptr()), n: P(self.n.as_mut_ptr()), wid: self.wid, clip: self.clip }
    }
}
pub(super) struct Open {
    w: P<f32>,
    m: P<f32>,
    v: P<f32>,
    n: P<u32>,
    wid: usize,
    clip: f32,
}
impl Open {
    /// An Adam step of row `f` with the slope `g`.
    /// SAFETY: the table is borrowed for as long, and no two threads have one row.
    pub(super) unsafe fn step(&self, f: usize, g: &[f32], lr: f32) {
        let (w, m, v, n) = (self.w.s(f * self.wid, self.wid), self.m.s(f * self.wid, self.wid), self.v.s(f * self.wid, self.wid), &mut *self.n.at(f));
        *n += 1;
        let k = (*n).min(1 << 20) as i32;
        let (c1, c2) = (lr / (1.0 - 0.9f32.powi(k)), 1.0 / (1.0 - 0.999f32.powi(k)));
        for (((w, m), v), g) in w.iter_mut().zip(m).zip(v).zip(g) {
            *m = 0.9 * *m + 0.1 * g;
            *v = 0.999 * *v + 0.001 * g * g;
            *w = (*w - c1 * *m / ((*v * c2).sqrt() + 1e-8)).clamp(-self.clip, self.clip);
        }
    }
}
/// Names of the tables of `State::t`.
const ROWS: usize = 0;
const BASE: usize = 1;
const MENS: usize = 2;
const BIAS: usize = 3;
const OUT: usize = 4;
const MIX: usize = 5;
#[cfg(test)]
const NAMES: [&str; 6] = ["relations", "B", "men", "b, c", "U", "A"];

struct State {
    t: [Table; 6],
    n: usize,
    /// The first records of the batch, for `export`.
    some: Vec<Rec>,
    /// For the log: steps, and the summed sizes of the slopes: the small tables', every read's, what the head sees.
    steps: u32,
    size: [f64; 16],
    /// For every (sample, side) `q`: its men and relations.
    men: Vec<[u16; 32]>,
    nm: Vec<u8>,
    rel: Vec<[u32; rel::MOST]>,
    nr: Vec<u8>,
    /// q0; the input of every read and, last, what comes out; what the head sees.
    lane: Vec<f32>,
    x: Vec<Vec<f32>>,
    o: Vec<f32>,
    /// Of every sample the slopes of the head's 16 sums, and its bucket.
    dz: Vec<f32>,
    bucket: Vec<u8>,
    /// Slopes of what the head sees; of every read's result before its clip.
    dout: Vec<f32>,
    d: Vec<Vec<f32>>,
    /// The `q` of every relation: `occ[start[f]..start[f + 1]]`; the relations that occur, and their parts.
    start: Vec<u32>,
    occ: Vec<u32>,
    seen: Vec<u32>,
    cut: [usize; PARTS + 1],
    y: Vec<Vec<f32>>,
    /// `--dyn-fixed`: the sums, later their slopes.
    sums: Vec<f32>,
}
struct Cell(UnsafeCell<Option<State>>);
// SAFETY: see `state`.
unsafe impl Sync for Cell {}
static STATE: Cell = Cell(UnsafeCell::new(None));

/// What the workers of the net's own pass may touch between `begin` and `finish`: pointers that `begin` takes from its own exclusive
/// access once the vectors have their size. Workers never reach `state`, so no two exclusive references to it exist.
#[derive(Clone, Copy)]
struct View {
    u: *const f32,
    o: *const f32,
    dout: *mut f32,
    dz: *mut f32,
    bucket: *mut u8,
}
struct ViewCell(UnsafeCell<Option<View>>);
// SAFETY: written by `begin` alone, read by the workers after it.
unsafe impl Sync for ViewCell {}
static VIEW: ViewCell = ViewCell(UnsafeCell::new(None));
/// SAFETY: between `begin` and `finish`.
unsafe fn view() -> View {
    (*VIEW.0.get()).expect("begin")
}

/// The run's `--seed`: the new part draws its start from a stream of its own that depends on it, the same one in every arm of a seed.
pub static SEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
/// SAFETY of all uses: one trainer a process; `begin`, `finish`, `export` and `load` are called by its main thread, never at once.
#[allow(clippy::mut_from_ref)]
unsafe fn state() -> &'static mut State {
    (*STATE.0.get()).get_or_insert_with(|| {
        let (o, mut rng) = (opt(), Rng::new(0xD1A7_0101 ^ SEED.load(std::sync::atomic::Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        let (w, s, net) = (o.w, o.s(), o.kind == Kind::FixedNet);
        let t = [
            Table::new(if s > 0 { REL } else { 0 }, s, 127.0 / QM),
            Table::new(1, s, 8.0).random(&mut rng, if net { 0.3 } else { 0.0 }),
            // Thirty men: q0 near 0.3.
            Table::new(MEN, w, 1.0).random(&mut rng, 0.1 / o.z),
            Table::new(1, 2 * w, 8.0).random(&mut rng, 0.5 / o.z),
            Table::new(BUCKETS, 2 * w * H1, WIDE).random(&mut rng, 0.06 * o.z),
            Table::new(1, if net { w * w } else { 0 }, WIDE).random(&mut rng, 0.25),
        ];
        State { t, n: 0, some: vec![], steps: 0, size: [0.0; 16], men: vec![], nm: vec![], rel: vec![], nr: vec![], lane: vec![], x: vec![], o: vec![], dz: vec![], bucket: vec![], dout: vec![], d: vec![], start: vec![], occ: vec![], seen: vec![], cut: [0; PARTS + 1], y: vec![], sums: vec![] }
    })
}

// ---------------------------------------------------------------- arithmetic

/// y += M x, for M by columns.
#[inline(always)]
pub(super) fn mul<const W: usize>(m: &[f32], x: &[f32], y: &mut [f32]) {
    let (m, x, y): (&[f32], &[f32; W], &mut [f32; W]) = (&m[..W * W], x.try_into().unwrap(), y.try_into().unwrap());
    let mut a = *y;
    for j in 0..W {
        for i in 0..W {
            a[i] += m[j * W + i] * x[j];
        }
    }
    *y = a;
}
/// Left to itself the compiler turns the loops over whole matrices below inside out and gathers and scatters single numbers where there is
/// AVX-512, several times slower. So these two are spelt out for x86; the same operations in the same order, the same bits.
#[inline(always)]
fn dot<const W: usize>(a: &[f32; W], b: &[f32; W]) -> f32 {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx"))]
    // SAFETY: W is a multiple of 8; the build's target has AVX.
    unsafe {
        use std::arch::x86_64::*;
        let mut s = _mm256_setzero_ps();
        for i in (0..W).step_by(8) {
            s = _mm256_add_ps(s, _mm256_mul_ps(_mm256_loadu_ps(a.as_ptr().add(i)), _mm256_loadu_ps(b.as_ptr().add(i))));
        }
        let h = _mm_add_ps(_mm256_castps256_ps128(s), _mm256_extractf128_ps::<1>(s));
        let h = _mm_add_ps(h, _mm_movehl_ps(h, h));
        _mm_cvtss_f32(_mm_add_ss(h, _mm_shuffle_ps::<1>(h, h)))
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx")))]
    {
        let mut s = [0.0f32; 8];
        for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
            for k in 0..8 {
                s[k] += a[k] * b[k];
            }
        }
        let h: [f32; 4] = std::array::from_fn(|k| s[k] + s[k + 4]);
        (h[0] + h[2]) + (h[1] + h[3])
    }
}
/// g += d x.
#[inline(always)]
fn axpy<const W: usize>(g: &mut [f32; W], d: &[f32; W], x: f32) {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx"))]
    // SAFETY: as in `dot`.
    unsafe {
        use std::arch::x86_64::*;
        let x = _mm256_set1_ps(x);
        for i in (0..W).step_by(8) {
            let g = g.as_mut_ptr().add(i);
            _mm256_storeu_ps(g, _mm256_add_ps(_mm256_loadu_ps(g), _mm256_mul_ps(_mm256_loadu_ps(d.as_ptr().add(i)), x)));
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx")))]
    for i in 0..W {
        g[i] += d[i] * x;
    }
}
/// y += M' d.
#[inline(always)]
pub(super) fn mul_t<const W: usize>(m: &[f32], d: &[f32], y: &mut [f32]) {
    let (m, d, y): (&[f32], &[f32; W], &mut [f32; W]) = (&m[..W * W], d.try_into().unwrap(), y.try_into().unwrap());
    for (m, y) in m.chunks_exact(W).zip(y) {
        let m: &[f32; W] = m.try_into().unwrap();
        *y += dot::<W>(m, d);
    }
}
/// The slope of M: g += d x'.
#[inline(always)]
pub(super) fn outer<const W: usize>(g: &mut [f32], d: &[f32], x: &[f32]) {
    let (d, x): (&[f32; W], &[f32; W]) = (d.try_into().unwrap(), x.try_into().unwrap());
    for (g, x) in g[..W * W].chunks_exact_mut(W).zip(x) {
        axpy::<W>(g.try_into().unwrap(), d, *x);
    }
}
#[inline(always)]
pub(super) fn clip(x: f32) -> f32 {
    x.clamp(-1.0, 1.0)
}
/// The slope of `clip` where it gave `y`.
#[inline(always)]
pub(super) fn live(y: f32) -> f32 {
    if y.abs() < 1.0 { 1.0 } else { 0.0 }
}
macro_rules! by_width {
    ($f:ident($($a:expr),*)) => { if opt().w == 16 { $f::<16>($($a),*) } else { $f::<32>($($a),*) } };
}
pub(super) fn part(n: usize, k: usize) -> usize {
    n * k / PARTS
}

// ---------------------------------------------------------------- the men and relations of a record

/// Men of both sides of a record (as `hot::seen`: colour, kind, square), and how many.
pub(super) fn men_of(r: &Rec, men: &mut [[u16; 32]; 2]) -> usize {
    let mut n = 0;
    for (p, men) in men.iter_mut().enumerate() {
        n = 0;
        for (c, kinds) in super::hot::seen(r, p).iter().enumerate() {
            for (k, &b) in kinds.iter().enumerate() {
                let mut b = b;
                while b != 0 && n < 32 {
                    men[n] = (c * 384 + k * 64 + b.trailing_zeros() as usize) as u16;
                    b &= b - 1;
                    n += 1;
                }
            }
        }
    }
    n
}
/// Men and relations of both sides of a record.
fn facts(r: &Rec, x: &mut rel::Rels, men: &mut [[u16; 32]; 2]) -> usize {
    let n = men_of(r, men);
    (x.n, x.tri) = (0, 0);
    if opt().s() > 0 {
        let kings = super::attacks::boards(r).map(|b| b[5]);
        let stm = (r[27] == 1) as usize;
        // The flip of files that puts a side's own king on a-d.
        let kflip = [kings[stm], kings[1 - stm]].map(|k| if k & 0xF0F0_F0F0_F0F0_F0F0 != 0 { 7 } else { 0 });
        rel::relations(&Sample { rec: *r, kflip, ..Sample::BLANK }, x);
    }
    n
}

// ---------------------------------------------------------------- forward

/// Facts, q0 and all reads of the batch.
pub fn begin(pool: &Pool, recs: &[Rec]) {
    by_width!(begin_w(pool, recs))
}
fn begin_w<const W: usize>(pool: &Pool, recs: &[Rec]) {
    let o = opt();
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let n = 2 * recs.len();
    st.n = n;
    st.some = recs[..recs.len().min(2048)].to_vec();
    st.men.resize(n, [0; 32]);
    st.nm.resize(n, 0);
    st.rel.resize(n, [0; rel::MOST]);
    st.nr.resize(n, 0);
    st.dz.resize(n / 2 * H1, 0.0);
    st.bucket.resize(n / 2, 0);
    for v in [&mut st.lane, &mut st.o, &mut st.dout] {
        v.resize(n * W, 0.0);
    }
    st.x.resize_with(o.r + 1, Vec::new);
    st.d.resize_with(o.r, Vec::new);
    st.y.resize_with(PARTS, Vec::new);
    st.x.iter_mut().chain(&mut st.d).chain(&mut st.y).for_each(|v| v.resize(n * W, 0.0));
    {
        let (men, nm, rl, nr, lane, x0) = (P(st.men.as_mut_ptr()), P(st.nm.as_mut_ptr()), P(st.rel.as_mut_ptr()), P(st.nr.as_mut_ptr()), P(st.lane.as_mut_ptr()), P(st.x[0].as_mut_ptr()));
        let (mw, bias) = (&st.t[MENS].w, &st.t[BIAS].w);
        par_units(pool, PARTS, &|k| {
            let (mut rels, mut m) = (Box::new(rel::Rels::NONE), [[0u16; 32]; 2]);
            for i in part(recs.len(), k)..part(recs.len(), k + 1) {
                let c = facts(&recs[i], &mut rels, &mut m);
                for p in 0..2 {
                    let q = 2 * i + p;
                    // SAFETY: each place once.
                    unsafe {
                        (*men.at(q), *nm.at(q), *nr.at(q)) = (m[p], c as u8, rels.tri as u8);
                        (&mut *rl.at(q))[..rels.tri].copy_from_slice(&rels.f[p][..rels.tri]);
                        let l = lane.s(q * W, W);
                        l.copy_from_slice(&bias[..W]);
                        for &f in &m[p][..c] {
                            l.iter_mut().zip(&mw[f as usize * W..]).for_each(|(l, w)| *l += *w);
                        }
                        l.iter_mut().for_each(|l| *l = clip(*l));
                        let x = x0.s(q * W, W);
                        x.copy_from_slice(l);
                        if o.kind == Kind::FixedQuery {
                            x.iter_mut().zip(&bias[W..]).for_each(|(x, c)| *x = clip(*c));
                        }
                    }
                }
            }
        });
    }
    if o.r > 0 {
        sort(st);
        if o.kind == Kind::FixedNet {
            sums::<W>(pool, st);
        } else {
            (0..o.r).for_each(|r| read::<W>(pool, st, r));
        }
    }
    let (out, lane, last) = (P(st.o.as_mut_ptr()), &st.lane, &st.x[o.r]);
    par_units(pool, PARTS, &|k| {
        for i in part(n, k) * W..part(n, k + 1) * W {
            // SAFETY: each place once.
            unsafe { *out.at(i) = if o.kind == Kind::Dyn { last[i] } else { clip(lane[i] + last[i]) } };
        }
    });
    // SAFETY: no worker runs.
    unsafe { *VIEW.0.get() = Some(View { u: st.t[OUT].w.as_ptr(), o: st.o.as_ptr(), dout: st.dout.as_mut_ptr(), dz: st.dz.as_mut_ptr(), bucket: st.bucket.as_mut_ptr() }) };
}
/// Sorts the batch's relations by row, and cuts the rows into parts of about equal work.
fn sort(st: &mut State) {
    let n = st.n;
    st.start.clear();
    st.start.resize(REL + 2, 0);
    for q in 0..n {
        for &f in &st.rel[q][..st.nr[q] as usize] {
            st.start[f as usize + 2] += 1;
        }
    }
    st.seen.clear();
    for f in 0..REL {
        if st.start[f + 2] > 0 {
            st.seen.push(f as u32);
        }
        st.start[f + 2] += st.start[f + 1];
    }
    let all = st.start[REL + 1];
    st.occ.resize(all as usize, 0);
    for q in 0..n {
        for &f in &st.rel[q][..st.nr[q] as usize] {
            let s = &mut st.start[f as usize + 1];
            st.occ[*s as usize] = q as u32;
            *s += 1;
        }
    }
    for k in 0..=PARTS {
        st.cut[k] = st.seen.partition_point(|&f| (st.start[f as usize] as usize) < part(all as usize, k));
    }
}
/// For every relation that occurs, its row and its `q`s, a part `k` of them.
#[inline(always)]
fn rows<'a>(st: &'a State, k: usize) -> impl Iterator<Item = (usize, &'a [u32])> {
    st.seen[st.cut[k]..st.cut[k + 1]].iter().map(|&f| (f as usize, &st.occ[st.start[f as usize] as usize..st.start[f as usize + 1] as usize]))
}
/// y = the sum over the relations of each `q` of M x (`T`: of M' x), M their matrix `m`; then `done(q, y)` with B's share in it too.
fn pass<const W: usize, const T: bool>(pool: &Pool, st: &State, buf: &mut [Vec<f32>], m: usize, x: &[f32], done: &(dyn Fn(usize, &[f32; W]) + Sync)) {
    let (s, at) = (opt().s(), m * W * W);
    let (w, b) = (&st.t[ROWS].w, &st.t[BASE].w[at..at + W * W]);
    let to = P(buf.as_mut_ptr());
    par_units(pool, PARTS, &|k| {
        // SAFETY: each part its own buffer.
        let y = unsafe { &mut *to.at(k) };
        y.fill(0.0);
        for (f, qs) in rows(st, k) {
            let row = &w[f * s + at..f * s + at + W * W];
            for (k, &q) in qs.iter().enumerate() {
                if let Some(&n) = qs.get(k + AHEAD) {
                    fetch(x.as_ptr().wrapping_add(n as usize * W), W);
                    fetch(y.as_ptr().wrapping_add(n as usize * W), W);
                }
                let q = q as usize * W;
                if T { mul_t::<W>(row, &x[q..q + W], &mut y[q..q + W]) } else { mul::<W>(row, &x[q..q + W], &mut y[q..q + W]) }
            }
        }
    });
    // Parts in order: the same sums with any number of threads.
    let buf = &*buf;
    par_units(pool, PARTS, &|k| {
        for q in part(st.n, k)..part(st.n, k + 1) {
            let mut y = [0.0f32; W];
            if T { mul_t::<W>(b, &x[q * W..][..W], &mut y) } else { mul::<W>(b, &x[q * W..][..W], &mut y) }
            for p in buf {
                y.iter_mut().zip(&p[q * W..]).for_each(|(a, b)| *a += *b);
            }
            done(q, &y);
        }
    });
}
fn read<const W: usize>(pool: &Pool, st: &mut State, r: usize) {
    let (mut next, mut buf) = (std::mem::take(&mut st.x[r + 1]), std::mem::take(&mut st.y));
    let (x, to) = (&st.x[r], P(next.as_mut_ptr()));
    pass::<W, false>(pool, st, &mut buf, r % opt().m, x, &|q, y| {
        // SAFETY: each place once.
        let to = unsafe { to.s(q * W, W) };
        for i in 0..W {
            to[i] = clip(x[q * W + i] + y[i]);
        }
    });
    (st.x[r + 1], st.y) = (next, buf);
}
/// `--dyn-fixed`: the sums themselves, and y in the place of the last read.
fn sums<const W: usize>(pool: &Pool, st: &mut State) {
    let (n, s) = (st.n, opt().s());
    st.sums.resize(n * s, 0.0);
    let (to, y) = (P(st.sums.as_mut_ptr()), P(st.x[2].as_mut_ptr()));
    let (w, b, a, rl, nr) = (&st.t[ROWS].w, &st.t[BASE].w, &st.t[MIX].w, &st.rel, &st.nr);
    par_units(pool, PARTS, &|k| {
        for q in part(n, k)..part(n, k + 1) {
            // SAFETY: each place once.
            let (sum, y) = unsafe { (to.s(q * s, s), y.s(q * W, W)) };
            sum.copy_from_slice(b);
            for &f in &rl[q][..nr[q] as usize] {
                sum.iter_mut().zip(&w[f as usize * s..]).for_each(|(s, w)| *s += *w);
            }
            y.fill(0.0);
            let (s0, s1) = sum.split_at(W * W);
            for j in 0..W {
                for i in 0..W {
                    y[i] += a[j * W + i] * clip(s0[j * W + i]) * clip(s1[j * W + i]);
                }
            }
        }
    });
}

/// What sample `i` adds to the 16 sums of the head's first layer.
#[inline]
pub fn add(i: usize, bucket: usize) -> [f32; H1] {
    let n = 2 * opt().w;
    // SAFETY: see `View`; nothing writes these two before `finish`.
    let (u, o) = unsafe { let v = view(); (std::slice::from_raw_parts(v.u.add(bucket * n * H1), n * H1), std::slice::from_raw_parts(v.o.add(i * n), n)) };
    let mut z = [0.0; H1];
    for (u, o) in u.chunks_exact(H1).zip(o) {
        z.iter_mut().zip(u).for_each(|(z, u)| *z += *u * *o);
    }
    z
}
/// Keeps the slopes `dz` of these sums.
#[inline]
pub fn keep(i: usize, bucket: usize, dz: &[f32]) {
    let n = 2 * opt().w;
    // SAFETY: see `View`; this sample's own places, `begin` made room.
    unsafe {
        let v = view();
        *v.bucket.add(i) = bucket as u8;
        std::slice::from_raw_parts_mut(v.dz.add(i * H1), H1).copy_from_slice(&dz[..H1]);
        let (u, d) = (std::slice::from_raw_parts(v.u.add(bucket * n * H1), n * H1), std::slice::from_raw_parts_mut(v.dout.add(i * n), n));
        for (d, u) in d.iter_mut().zip(u.chunks_exact(H1)) {
            *d = u.iter().zip(dz).map(|(u, z)| u * z).sum();
        }
    }
}

// ---------------------------------------------------------------- the way back

/// The slopes of the batch's summed loss in the small tables; leaves what `each_row` needs.
fn slopes<const W: usize>(pool: &Pool, st: &mut State) -> [Vec<f32>; 6] {
    let (o, n, s) = (opt(), st.n, opt().s());
    // Slopes of q0 after its clip, and of c after its clip.
    let (mut dl, mut dc) = (vec![0.0f32; n * W], vec![0.0f32; if o.kind == Kind::FixedQuery { n * W } else { 0 }]);
    if o.kind == Kind::Dyn && o.r == 0 {
        dl.copy_from_slice(&st.dout);
    }
    if o.kind != Kind::Dyn {
        dl.iter_mut().zip(&st.dout).zip(&st.o).for_each(|((l, d), o)| *l = d * live(*o));
    }
    if o.kind == Kind::FixedNet {
        let sums = P(st.sums.as_mut_ptr());
        // The slopes of A, then of the sums in their place.
        let mut ga = vec![vec![0.0f32; W * W]; PARTS];
        let (gp, a, dl) = (P(ga.as_mut_ptr()), &st.t[MIX].w, &dl);
        par_units(pool, PARTS, &|k| {
            // SAFETY: each part its own table and samples.
            let ga = unsafe { &mut *gp.at(k) };
            for q in part(n, k)..part(n, k + 1) {
                let (s0, s1) = unsafe { sums.s(q * s, s) }.split_at_mut(W * W);
                for j in 0..W {
                    for i in 0..W {
                        let (at, d) = (j * W + i, dl[q * W + i]);
                        let (c0, c1) = (clip(s0[at]), clip(s1[at]));
                        ga[at] += d * c0 * c1;
                        s0[at] = d * a[at] * c1 * live(c0);
                        s1[at] = d * a[at] * c0 * live(c1);
                    }
                }
            }
        });
        st.d[0] = ga.concat();
    } else if o.r > 0 {
        let mut dx = if o.kind == Kind::Dyn { st.dout.clone() } else { dl.clone() };
        for r in (0..o.r).rev() {
            let (mut d, mut buf) = (std::mem::take(&mut st.d[r]), std::mem::take(&mut st.y));
            d.iter_mut().zip(&dx).zip(&st.x[r + 1]).for_each(|((d, x), y)| *d = x * live(*y));
            let to = P(dx.as_mut_ptr());
            pass::<W, true>(pool, st, &mut buf, r % o.m, &d, &|q, y| {
                // SAFETY: each place once.
                let to = unsafe { to.s(q * W, W) };
                for i in 0..W {
                    to[i] = d[q * W + i] + y[i];
                }
            });
            (st.d[r], st.y) = (d, buf);
        }
        if o.kind == Kind::Dyn { dl = dx } else { dc = dx }
    }
    let st = &*st;
    let mut small: Vec<[Vec<f32>; 6]> = (0..PARTS).map(|_| [0, 1, 2, 3, 4, 5].map(|i| if i == ROWS { Vec::new() } else { vec![0.0; st.t[i].w.len()] })).collect();
    let sp = P(small.as_mut_ptr());
    par_units(pool, PARTS, &|k| {
        // SAFETY: each part its own tables.
        let [_, gb, gm, gc, gu, _] = unsafe { &mut *sp.at(k) };
        for q in part(n / 2, k) * 2..part(n / 2, k + 1) * 2 {
            let at = q * W..(q + 1) * W;
            if o.kind == Kind::FixedNet {
                gb.iter_mut().zip(&st.sums[q * s..]).for_each(|(g, d)| *g += *d);
            } else {
                for r in 0..o.r {
                    outer::<W>(&mut gb[r % o.m * W * W..][..W * W], &st.d[r][at.clone()], &st.x[r][at.clone()]);
                }
            }
            let mut d = [0.0f32; W];
            for i in 0..W {
                d[i] = dl[q * W + i] * live(st.lane[q * W + i]);
                gc[i] += d[i];
                if o.kind == Kind::FixedQuery {
                    gc[W + i] += dc[q * W + i] * live(st.x[0][q * W + i]);
                }
            }
            for &f in &st.men[q][..st.nm[q] as usize] {
                gm[f as usize * W..][..W].iter_mut().zip(&d).for_each(|(g, d)| *g += *d);
            }
            let (i, side) = (q / 2, q % 2);
            let gu = &mut gu[(st.bucket[i] as usize * 2 + side) * W * H1..][..W * H1];
            for (g, x) in gu.chunks_exact_mut(H1).zip(&st.o[at]) {
                g.iter_mut().zip(&st.dz[i * H1..]).for_each(|(g, z)| *g += *x * *z);
            }
        }
    });
    let mut all = small.remove(0);
    for p in &small {
        all.iter_mut().flatten().zip(p.iter().flatten()).for_each(|(a, b)| *a += *b);
    }
    if o.kind == Kind::FixedNet {
        for p in st.d[0].chunks_exact(W * W) {
            all[MIX].iter_mut().zip(p).for_each(|(a, b)| *a += *b);
        }
    }
    all
}
/// After `slopes`: `row(f, g)` with the slope of every relation that occurs, each once, from several threads.
fn each_row<const W: usize>(pool: &Pool, st: &State, row: &(dyn Fn(usize, &mut [f32]) + Sync)) {
    let (o, s) = (opt(), opt().s());
    if o.r > 0 {
        par_units(pool, PARTS, &|k| {
            let mut g = vec![0.0f32; s];
            for (f, qs) in rows(st, k) {
                g.fill(0.0);
                for (k, &q) in qs.iter().enumerate() {
                    if let Some(&n) = qs.get(k + AHEAD).filter(|_| o.kind != Kind::FixedNet) {
                        for r in 0..o.r {
                            fetch(st.d[r].as_ptr().wrapping_add(n as usize * W), W);
                            fetch(st.x[r].as_ptr().wrapping_add(n as usize * W), W);
                        }
                    }
                    let q = q as usize;
                    if o.kind == Kind::FixedNet {
                        g.iter_mut().zip(&st.sums[q * s..]).for_each(|(g, d)| *g += *d);
                        continue;
                    }
                    let at = q * W..(q + 1) * W;
                    for r in 0..o.r {
                        outer::<W>(&mut g[r % o.m * W * W..][..W * W], &st.d[r][at.clone()], &st.x[r][at.clone()]);
                    }
                }
                row(f, &mut g);
            }
        });
    }
}

/// An Adam step of everything, as the other weights': the rows that occurred, and the small tables' every row with a slope.
pub fn finish(pool: &Pool, n: usize, lr: f32) {
    by_width!(finish_w(pool, n, lr))
}
fn finish_w<const W: usize>(pool: &Pool, n: usize, lr: f32) {
    let o = opt();
    let inv = 1.0 / n as f32;
    // SAFETY: see `state`.
    let st = unsafe { state() };
    assert_eq!(st.n, 2 * n);
    let small = slopes::<W>(pool, st);
    st.steps += 1;
    for (a, g) in st.size.iter_mut().zip(small.iter().skip(1).chain(&st.d).chain([&st.dout])) {
        *a += rms(&mut g.iter().copied());
    }
    // The rows' table out of the state that `each_row` reads.
    let mut rows = std::mem::take(&mut st.t[ROWS]);
    let open = rows.open();
    each_row::<W>(pool, st, &|f, g| {
        g.iter_mut().for_each(|g| *g *= inv);
        // SAFETY: every row once.
        unsafe { open.step(f, g, lr * o.rate) };
    });
    st.t[ROWS] = rows;
    for (i, mut g) in small.into_iter().enumerate().skip(1).filter(|g| !g.1.is_empty()) {
        g.iter_mut().for_each(|g| *g *= inv);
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
pub(super) fn rms(v: &mut dyn Iterator<Item = f32>) -> f64 {
    let (s, n) = v.fold((0.0f64, 0u64), |a, x| (a.0 + (x * x) as f64, a.1 + 1));
    (s / n.max(1) as f64).sqrt()
}

// ---------------------------------------------------------------- files and values

/// The rounded numbers: rows, then B, men, (b, c), U, A.
#[derive(Default, PartialEq, Debug)]
struct Whole {
    rows: Vec<i8>,
    small: [Vec<i16>; 5],
}
static WHOLE: RwLock<Option<Whole>> = RwLock::new(None);
const UNITS: [f32; 6] = [QM, QM, QL, QL, QU, QU];

fn path(net: &Path) -> std::path::PathBuf {
    let mut s = net.as_os_str().to_owned();
    s.push(".dyn");
    s.into()
}
/// Rounds the numbers as a file holds them, for `value`, and writes `<net>.dyn` if a name is given.
pub fn export(net: Option<&Path>) {
    if !on() {
        return;
    }
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let round = |t: usize, most: f32| st.t[t].w.iter().map(move |x| (x * UNITS[t]).round().clamp(-most, most));
    let w = Whole { rows: round(ROWS, 127.0).map(|x| x as i8).collect(), small: [BASE, MENS, BIAS, OUT, MIX].map(|t| round(t, 32767.0).map(|x| x as i16).collect()) };
    let wid = opt().s();
    let x: Vec<i32> = (0..st.t[ROWS].n.len()).filter(|&f| st.t[ROWS].n[f] > 0).flat_map(|f| w.rows[f * wid..(f + 1) * wid].iter().map(|x| x.unsigned_abs() as i32)).collect();
    let n = x.len().max(1) as f64;
    println!("dynamic: relations' numbers: mean size {:.2}, {:.2}% at 127, {:.1}% zero", x.iter().sum::<i32>() as f64 / n, 100.0 * x.iter().filter(|&&x| x == 127).count() as f64 / n, 100.0 * x.iter().filter(|&&x| x == 0).count() as f64 / n);
    if st.n > 0 {
        // Of the last batch: the size of q0, by how much every read changed it, and the share at the clip.
        print!("dynamic: q0 {:.3}, {:.1}% clipped", rms(&mut st.lane.iter().copied()), 100.0 * st.lane.iter().filter(|x| live(**x) == 0.0).count() as f64 / st.lane.len() as f64);
        if opt().kind == Kind::FixedNet {
            print!("; y {:.3}", rms(&mut st.x[2].iter().copied()));
        } else {
            for x in st.x.windows(2) {
                print!("; read: change {:.3}, {:.1}% clipped", rms(&mut x[0].iter().zip(&x[1]).map(|(a, b)| a - b)), 100.0 * x[1].iter().filter(|x| live(**x) == 0.0).count() as f64 / x[1].len() as f64);
            }
        }
        println!("; U {:.3}", rms(&mut st.t[OUT].w.iter().copied()));
        // Of a batch's summed loss, mean over the steps.
        let s = |i: usize| st.size[i] / st.steps.max(1) as f64;
        print!("dynamic: slopes, rms: B {:.2e}, men {:.2e}, b c {:.2e}, U {:.2e}, A {:.2e}; a sample's:", s(0), s(1), s(2), s(3), s(4));
        (0..st.d.len()).for_each(|r| print!(" read {} {:.2e},", r + 1, s(5 + r)));
        println!(" into the head {:.2e}", s(5 + st.d.len()));
    }
    if let Some(n) = net {
        let mut f: Vec<u8> = w.rows.iter().map(|&x| x as u8).collect();
        f.extend(w.small.iter().flatten().flat_map(|x| x.to_le_bytes()));
        std::fs::write(path(n), f).unwrap();
    }
    *WHOLE.write().unwrap() = Some(w);
    if !st.some.is_empty() {
        // What rounding does: the 16 sums of some records, unrounded and rounded.
        let recs = std::mem::take(&mut st.some);
        // `begin` takes the state for itself: `st` ends here, and what is read later comes from a fresh borrow.
        Pool::with(1, |pool| begin(pool, &recs));
        let (mut a, mut b) = (0.0, 0.0);
        for (i, r) in recs.iter().enumerate() {
            for (x, y) in add(i, i % BUCKETS).iter().zip(value(r, i % BUCKETS)) {
                (a, b) = (a + (x * x) as f64, b + ((x - y) * (x - y)) as f64);
            }
        }
        // SAFETY: see `state`; `add` left no borrow.
        let st = unsafe { &*(state() as *const State) };
        let (mut men, mut most) = ([[0u16; 32]; 2], 0.0f32);
        let mut x = Box::new(rel::Rels::NONE);
        for r in &recs {
            let n = facts(r, &mut x, &mut men);
            for m in &men {
                (0..opt().w).for_each(|i| most = most.max((st.t[BIAS].w[i] + m[..n].iter().map(|&f| st.t[MENS].w[f as usize * opt().w + i]).sum::<f32>()).abs()));
            }
        }
        println!("dynamic: largest sum for q0 {most:.2}; into the head {:.4}, rounding {:.5}", (a / (recs.len() * H1) as f64).sqrt(), (b / (recs.len() * H1) as f64).sqrt());
    }
}
/// Reads `<net>.dyn`, for `value` and, with `start`, as the start of a training.
pub fn load(net: &Path, start: bool) {
    if !on() {
        return;
    }
    let p = path(net);
    let Ok(b) = std::fs::read(&p) else {
        assert!(start, "--dyn: no {}", p.display());
        println!("dynamic: no {}, its own start", p.display());
        return;
    };
    let (o, net) = (opt(), opt().kind == Kind::FixedNet);
    let (w, s) = (o.w, o.s());
    let nr = if s > 0 { REL * s } else { 0 };
    let len = [s, MEN * w, 2 * w, BUCKETS * 2 * w * H1, if net { w * w } else { 0 }];
    assert_eq!(b.len(), nr + 2 * len.iter().sum::<usize>(), "{}: size", p.display());
    let mut at = nr;
    let small = len.map(|n| {
        at += 2 * n;
        b[at - 2 * n..at].chunks_exact(2).map(|c| i16::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>()
    });
    let whole = Whole { rows: b[..nr].iter().map(|&x| x as i8).collect(), small };
    if start {
        // SAFETY: see `state`.
        let t = unsafe { &mut state().t };
        t[ROWS].w = whole.rows.iter().map(|&x| x as f32 / QM).collect();
        for (i, v) in [BASE, MENS, BIAS, OUT, MIX].into_iter().zip(&whole.small) {
            t[i].w = v.iter().map(|&x| x as f32 / UNITS[i]).collect();
        }
    }
    *WHOLE.write().unwrap() = Some(whole);
}
/// What a record adds to the 16 sums of the head's first layer, from the rounded numbers, in the engine's whole numbers up to U.
pub fn value(r: &Rec, bucket: usize) -> [f32; H1] {
    #[cfg(test)]
    if tests::NAIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return tests::naive(r, bucket);
    }
    let (o, mut z) = (opt(), [0.0f32; H1]);
    let t = WHOLE.read().unwrap();
    let Some(t) = t.as_ref() else { return z };
    let (w, s) = (o.w, o.s());
    let [base, rows, bias, u, a] = &t.small;
    let (mut x, mut men) = (Box::new(rel::Rels::NONE), [[0; 32]; 2]);
    let n = facts(r, &mut x, &mut men);
    for p in 0..2 {
        let mut lane: Vec<i32> = bias[..w].iter().map(|&b| b as i32).collect();
        for &f in &men[p][..n] {
            lane.iter_mut().zip(&rows[f as usize * w..]).for_each(|(l, w)| *l += *w as i32);
        }
        debug_assert!(lane.iter().all(|l| l.abs() <= 32767));
        let quarter = |l: i32| ((l + 2) >> 2).clamp(-2032, 2032);
        lane.iter_mut().for_each(|l| *l = quarter(*l));
        let mut sum: Vec<i16> = base.clone();
        for &f in &x.f[p][..x.tri] {
            // Within 16 bits: 192 rows of 127 and B within 8 x 256.
            sum.iter_mut().zip(&t.rows[f as usize * s..]).for_each(|(s, w)| *s += *w as i16);
        }
        let mut q = if o.kind == Kind::FixedQuery { bias[w..].iter().map(|&b| quarter(b as i32)).collect() } else { lane.clone() };
        if o.kind == Kind::FixedNet {
            q = (0..w).map(|i| {
                let y: i32 = (0..w).map(|j| (sum[j * w + i] as i32).clamp(-256, 256) * (sum[w * w + j * w + i] as i32).clamp(-256, 256) / 256 * a[j * w + i] as i32).sum();
                // In 1/256 x 1/4096, to 1/2032.
                ((y as i64 * 2032 + (1 << 19)) >> 20) as i32
            }).collect();
        } else {
            for r in 0..o.r {
                let m = &sum[r % o.m * w * w..][..w * w];
                q = (0..w).map(|i| {
                    let y: i32 = (0..w).map(|j| m[j * w + i] as i32 * q[j]).sum();
                    (q[i] + ((y + 128) >> 8)).clamp(-2032, 2032)
                }).collect();
            }
        }
        if o.kind != Kind::Dyn {
            q.iter_mut().zip(&lane).for_each(|(q, l)| *q = (*q + *l).clamp(-2032, 2032));
        }
        for (u, q) in u[(bucket * 2 + p) * w * H1..].chunks_exact(H1).zip(&q) {
            z.iter_mut().zip(u).for_each(|(z, u)| *z += *u as f32 / QU * (*q as f32 / QQ));
        }
    }
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    /// `value` by plain sums of matrices, from the unrounded numbers.
    pub(super) static NAIVE: AtomicBool = AtomicBool::new(false);
    pub(super) fn naive(r: &Rec, bucket: usize) -> [f32; H1] {
        let (o, st) = (opt(), unsafe { &*(state() as *const State) });
        let (w, s, bias) = (o.w, o.s(), &st.t[BIAS].w);
        let c = |x: f64| x.clamp(-1.0, 1.0);
        let (mut x, mut men, mut z) = (Box::new(rel::Rels::NONE), [[0; 32]; 2], [0.0; H1]);
        let n = facts(r, &mut x, &mut men);
        for p in 0..2 {
            let lane: Vec<f64> = (0..w).map(|i| c(bias[i] as f64 + men[p][..n].iter().map(|&f| st.t[MENS].w[f as usize * w + i] as f64).sum::<f64>())).collect();
            let sum: Vec<f64> = (0..s).map(|i| st.t[BASE].w[i] as f64 + x.f[p][..x.tri].iter().map(|&f| st.t[ROWS].w[f as usize * s + i] as f64).sum::<f64>()).collect();
            let at = |m: usize, i: usize, j: usize| sum[(m * w + j) * w + i];
            let mut q = if o.kind == Kind::FixedQuery { (0..w).map(|i| c(bias[w + i] as f64)).collect() } else { lane.clone() };
            for r in 0..o.r {
                q = match o.kind {
                    Kind::FixedNet => (0..w).map(|i| (0..w).map(|j| st.t[MIX].w[j * w + i] as f64 * c(at(0, i, j)) * c(at(1, i, j))).sum()).collect(),
                    _ => (0..w).map(|i| c(q[i] + (0..w).map(|j| at(r % o.m, i, j) * q[j]).sum::<f64>())).collect(),
                };
            }
            if o.kind != Kind::Dyn {
                q = q.iter().zip(&lane).map(|(q, l)| c(q + l)).collect();
            }
            for k in 0..H1 {
                z[k] += (0..w).map(|j| st.t[OUT].w[((bucket * 2 + p) * w + j) * H1 + k] as f64 * q[j]).sum::<f64>();
            }
        }
        z.map(|z| z as f32)
    }

    /// Process-wide state, so each case runs in a child.
    #[test]
    fn dynamic() {
        for mode in ["0", "1", "2", "4", "2 --dyn-width 32", "2 --dyn-range 4", "4 --dyn-mats 4", "2 --dyn-query fixed", "2 --dyn-fixed"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "dynamic::tests::child", "--ignored", "--nocapture", "--test-threads", "1"]).env("NNUE_DYN_CHILD", mode).output().unwrap();
            let t = String::from_utf8_lossy(&o.stdout);
            assert!(o.status.success() && t.contains("CHILD DONE"), "{mode}: {t}{}", String::from_utf8_lossy(&o.stderr));
            println!("== --dyn {mode}: {t}");
        }
    }

    #[test]
    #[ignore = "run by `dynamic` in a child process"]
    fn child() {
        use crate::{batch::BatchTrainer, *};
        let Ok(mode) = std::env::var("NNUE_DYN_CHILD") else { return };
        rel::set(2, 32);
        let mut a: Vec<String> = format!("--dyn {mode} --dyn-rate 3").split(' ').map(String::from).collect();
        take(&mut a);
        assert!(a.is_empty());
        let kl = KingLayout::by_name("kb8m");
        let sh = Shape { h: 64, buckets: 8, kb: kl.kb(), hd: 3 };
        let mut rng = Rng::new(7);
        let mut p = init_params(sh, &mut rng);
        p[sh.ft_b()..sh.out_w()].fill(0.3);
        let (recs, mirror) = crate::tests::test_recs(130);
        NO_QAT.with(|c| c.set(true));
        // The relations are those of the net's own rows, on a board that is not mirrored.
        let (mut x, mut y, mut men) = (Box::new(rel::Rels::NONE), Box::new(rel::Rels::NONE), [[0; 32]; 2]);
        for r in &recs {
            rel::fill(&decode(r, 0.5, 8, false, kl), &mut x);
            facts(r, &mut y, &mut men);
            assert!(opt().r == 0 || x.tri == y.tri && (0..2).all(|p| x.f[p][..x.tri] == y.f[p][..y.tri]));
        }
        let st = unsafe { state() };
        let fwd = |p: &[f32], tab: bool| {
            NAIVE.store(!tab, Relaxed);
            recs.iter().zip(&mirror).map(|(r, &m)| {
                let s = decode(r, 0.5, 8, m, kl);
                let e = sigmoid(forward(p, sh, &s, &mut vec![0.0; 128])) - s.target;
                (e * e) as f64
            }).sum::<f64>()
        };
        // One thread: `NO_QAT` holds for this thread only.
        batch::Pool::with(1, |pool| {
            let mut bt = BatchTrainer::new(sh, 64, true, 0, false);
            let mut loss = |p: &[f32]| {
                begin(pool, &recs);
                let l = bt.batch(pool, p, &recs, &mirror, 0.5, kl);
                // The net's own slopes pile up in `bt`; nothing here reads them.
                l
            };
            let grads = |st: &mut State| {
                let g = P(Box::leak(Box::new(vec![0.0f32; st.t[ROWS].w.len()])).as_mut_ptr());
                let len = st.t[ROWS].w.len();
                let row = |f: usize, x: &mut [f32]| unsafe { g.s(f * x.len(), x.len()) }.copy_from_slice(x);
                let mut all = by_width!(slopes(pool, st));
                by_width!(each_row(pool, st, &row));
                all[ROWS] = unsafe { g.s(0, len) }.to_vec();
                all
            };
            let size = |g: &[f32]| (g.iter().map(|x| (x * x) as f64).sum::<f64>()).sqrt();
            // At the start every part that is meant to learn has a slope.
            loss(&p);
            let g = grads(st);
            print!("slopes at the start:");
            for (i, g) in g.iter().enumerate().filter(|g| !g.1.is_empty()) {
                print!(" {} {:.2e}", NAMES[i], size(g));
                assert!(size(g) > 0.0, "{}", NAMES[i]);
            }
            println!();
            // Then with matrices that matter.
            for i in [ROWS, BASE] {
                let a = if opt().kind == Kind::FixedNet { 0.1 } else { 0.03 };
                st.t[i].w.iter_mut().for_each(|x| *x += rng.uniform(a));
            }
            st.t[OUT].w.iter_mut().for_each(|x| *x *= 3.0);
            let base = loss(&p);
            let f = fwd(&p, false);
            assert!((base - f).abs() < 1e-5 * base, "{base} {f}");
            let none = if opt().r > 0 {
                let keep = [ROWS, BASE].map(|i| {
                    let n = st.t[i].w.len();
                    std::mem::replace(&mut st.t[i].w, vec![0.0; n])
                });
                let none = loss(&p);
                for (i, k) in [ROWS, BASE].into_iter().zip(keep) {
                    st.t[i].w = k;
                }
                assert!((none - base).abs() > 1e-4 * base, "no effect: {none} {base}");
                none
            } else { base };
            loss(&p);
            let clipped = st.o.iter().filter(|x| live(**x) == 0.0).count() as f64 / st.o.len() as f64;
            let g = grads(st);
            // Slopes against differences, in every table: the largest, and some at random.
            let mut worst = [0.0f64; 6];
            for t in 0..6 {
                let mut by: Vec<usize> = (0..g[t].len()).filter(|&i| g[t][i] != 0.0).collect();
                if by.is_empty() {
                    continue;
                }
                by.sort_by(|&a, &b| g[t][b].abs().total_cmp(&g[t][a].abs()));
                let some: Vec<usize> = (0..25).map(|_| by[rng.below(by.len().div_ceil(2))]).collect();
                let mut off = vec![];
                for &at in by[..25.min(by.len())].iter().chain(&some) {
                    let mut l = [0.0; 2];
                    for (l, e) in l.iter_mut().zip([1e-3, -1e-3]) {
                        let old = st.t[t].w[at];
                        st.t[t].w[at] += e;
                        *l = loss(&p);
                        st.t[t].w[at] = old;
                    }
                    let num = (l[0] - l[1]) / 2e-3;
                    off.push((num - g[t][at] as f64).abs() / (num.abs() + 3e-3));
                }
                off.sort_by(f64::total_cmp);
                // A number whose step crosses a clip is off; most are not.
                assert!(off[off.len() * 9 / 10] < 0.05, "{}: {off:?}", NAMES[t]);
                worst[t] = off[off.len() * 9 / 10];
            }
            println!("loss {base:.6}, listed {f:.6}, matrices zero {none:.6}; {:.1}% clipped; nine in ten slopes at most this far off: {worst:.4?}", 100.0 * clipped);
            // Rounded, written, read again: the same numbers; and the whole-number form near the unrounded one.
            let file = std::env::temp_dir().join(format!("dyn-test-{}.bin", std::process::id()));
            NAIVE.store(false, Relaxed);
            export(Some(&file));
            let t = WHOLE.write().unwrap().take();
            let q = fwd(&p, true);
            load(&file, false);
            assert_eq!(t, *WHOLE.read().unwrap());
            let again = fwd(&p, true);
            assert!(opt().r == 0 || q != again, "nothing was taken away");
            assert!((again - base).abs() < 1e-2 * base, "{again} {base}");
            load(&file, true);
            let back = loss(&p);
            assert!((again - back).abs() < 1e-2 * base, "{again} {back}");
            std::fs::remove_file(path(&file)).unwrap();
            println!("rounded {again:.6}");
            // Steps lower the loss.
            let first = loss(&p);
            for _ in 0..5 {
                finish(pool, recs.len(), 2e-4);
                loss(&p);
            }
            let after = loss(&p);
            assert!(after < first, "{after} {first}");
            println!("five steps: {first:.6} -> {after:.6}");
        });
        // The same numbers with one thread and with four, through whole steps of the trainer: many output units at once.
        NO_QAT.with(|c| c.set(false)); // it holds for this thread only
        let many: Vec<Rec> = recs.iter().cycle().take(3000).copied().collect();
        let flags: Vec<bool> = (0..many.len()).map(|i| i % 3 == 0).collect();
        let w: Vec<Vec<u32>> = [1, 4].iter().map(|&n| {
            unsafe { *STATE.0.get() = None };
            let (mut p, mut bt) = (p.clone(), BatchTrainer::new(sh, 64, false, 0, false));
            let mut ad = Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 };
            batch::Pool::with(n, |pool| (0..4).for_each(|_| { bt.step(pool, &mut p, &mut ad, &many, &flags, 0.5, kl, 1e-3, 0.0); }));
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
            let file = std::env::temp_dir().join(format!("dyn-twice-{}.bin", std::process::id()));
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
