//! Factored pairs (`--fac K`, docs/factored-pairs-2027-01-01.md): all pairs of men, pawn with pawn left out, through products of sums.
//! Each man (own or enemy, kind, square, as the side sees the board, its king on files a-d: `hot::seen`) has for each of `2C`
//! lanes (`C` columns of each half, `--fac-cols`, default 32, from the first column that relations do not feed) and each of `K`
//! products two signed numbers a and b; b is zero for pawns. With A = sum a, B = sum b, D = sum a b over the men of a side
//!     P = A B - D = sum over pairs i < j of (a_i b_j + a_j b_i),
//! summed over the K products, goes into the accumulators before they are clipped.
//! `--fac-rate R` (default 1): the step of these numbers is R times the net's.
//! `--fac-plain`: the control, the same numbers in the same place without the product: P = A + B.
//!
//! What an engine would hold, and what `value` computes, in whole numbers: a, b in +-127; for each man and lane one number
//! d = round(sum over K of a b / (16 K)); sums A, B, D of at most 32 men, which fit 16 bits; (sum A B - 16 K D + 128) >> 8 in
//! 32 bits, cut to 16. The accumulators count in 1/255, so a pair moves a lane by up to 2 * 127 * 127 / 256 = 126, as much as
//! a row of `allpairs.rs` can. Training uses the same formula on unrounded a and b.
//! Files: `<net>.fac`, one signed byte a number: man, product, a then b, lane.

use super::allpairs::{adam, Hyper, P};
use super::batch::{par_units, Pool};
use super::{Rec, Rng, QA};
use std::cell::UnsafeCell;
use std::path::Path;
use std::sync::OnceLock;

const MEN: usize = 768;
/// 1/256 of the product of two numbers in units of 1/QA, in units of 1/QA.
const SCALE: f32 = QA / 256.0;
/// Most of 2 K times the lanes.
const MAX: usize = 1024;

#[derive(Default)]
pub struct Opt {
    pub k: usize,
    pub c: usize,
    pub at: usize,
    pub plain: bool,
    pub rate: f32,
}
static OPT: OnceLock<Opt> = OnceLock::new();
static OFF: Opt = Opt { k: 0, c: 0, at: 0, plain: false, rate: 1.0 };
pub fn opt() -> &'static Opt {
    OPT.get().unwrap_or(&OFF)
}
#[inline(always)]
pub fn on() -> bool {
    opt().k > 0
}
/// `--fast-rows R`: no numbers of its own; the shared piece rows F of `--factorise` move R + R times further on the lanes that `--fac 1
/// --fac-plain --fac-rate R` would feed (pawns R), on top of their own step: as far as F and the two parts of that control together, whose
/// slopes are the same. But in F, so under the ordinary clip, and with a step in every batch.
static FAST: OnceLock<(f32, usize)> = OnceLock::new();
/// The step of F's row of man `f` on the 16 columns from `col` of `h`, in units of the net's.
#[inline(always)]
pub fn fast(f: usize, col: usize, h: usize) -> f32 {
    let Some(&(r, at)) = FAST.get() else { return 1.0 };
    let c = col % (h / 2);
    if c < at || c >= at + 32 { 1.0 } else if pawn(f) { 1.0 + r } else { 1.0 + 2.0 * r }
}
/// Takes the switches out of the command line. `free`: first column of a half that relations do not feed.
pub fn take(rest: &mut Vec<String>, free: usize) {
    if let Some(i) = rest.iter().position(|a| a == "--fast-rows") {
        assert!(free % 16 == 0 && rest.iter().any(|a| a == "--factorise"), "--fast-rows needs --factorise and --rel-width");
        let _ = FAST.set((rest.drain(i..i + 2).nth(1).unwrap().parse().expect("--fast-rows R"), free));
    }
    let rate = rest.iter().position(|a| a == "--fac-rate").map(|i| rest.drain(i..i + 2).nth(1).unwrap().parse::<f32>().expect("--fac-rate"));
    let mut val = |name: &str| rest.iter().position(|a| a == name).map(|i| rest.drain(i..i + 2).nth(1).unwrap().parse::<usize>().expect(name));
    let (k, c) = (val("--fac").unwrap_or(0), val("--fac-cols"));
    let plain = rest.iter().position(|a| a == "--fac-plain").map(|i| rest.remove(i)).is_some();
    assert!(k > 0 || c.is_none() && !plain && rate.is_none(), "--fac-cols, --fac-rate and --fac-plain go with --fac K");
    let c = c.unwrap_or(32);
    assert!(c > 0 && c % 8 == 0 && 4 * k * c <= MAX, "--fac-cols: a multiple of 8, and 4 K C at most {MAX}");
    let _ = OPT.set(Opt { k, c, at: free, plain, rate: rate.unwrap_or(1.0) });
}

#[inline(always)]
fn pawn(f: usize) -> bool {
    f % 384 < 64
}
/// The men of side `p` of a record.
#[inline(always)]
fn men(r: &Rec, p: usize, out: &mut [u16; 32]) -> usize {
    let mut n = 0;
    for (c, kinds) in super::hot::seen(r, p).iter().enumerate() {
        for (k, &b) in kinds.iter().enumerate() {
            let mut b = b;
            while b != 0 && n < 32 {
                out[n] = (c * 384 + k * 64 + b.trailing_zeros() as usize) as u16;
                b &= b - 1;
                n += 1;
            }
        }
    }
    n
}

struct State {
    w: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    n: Vec<u32>,
    last: Vec<u32>,
    step: u32,
    /// Men of every (sample, side) of the batch, and how many.
    men: Vec<[u16; 32]>,
    cnt: Vec<u8>,
    /// For every (sample, side): the sums A, B of each product (training only), and the slopes of its lanes.
    sum: Vec<f32>,
    d: Vec<f32>,
    /// Slopes of the numbers, a table for each part of the batch.
    g: Vec<Vec<f32>>,
}
/// What the workers between `begin` and `finish` use: plain pointers, taken once while `begin` runs alone. They never touch `State` itself.
#[derive(Clone, Copy)]
struct View {
    w: *const f32,
    men: *const [u16; 32],
    cnt: *const u8,
    sum: *mut f32,
    d: *mut f32,
}
struct ViewCell(UnsafeCell<View>);
// SAFETY: written by `begin` alone, only read until `finish`.
unsafe impl Sync for ViewCell {}
static VIEW: ViewCell = ViewCell(UnsafeCell::new(View { w: std::ptr::null(), men: std::ptr::null(), cnt: std::ptr::null(), sum: std::ptr::null_mut(), d: std::ptr::null_mut() }));
struct Cell(UnsafeCell<Option<State>>);
// SAFETY: see `state`.
unsafe impl Sync for Cell {}
static STATE: Cell = Cell(UnsafeCell::new(None));
/// The rounded numbers that `value` reads (validation, `eval`), and d.
static TABLE: std::sync::RwLock<(Vec<i32>, Vec<i32>)> = std::sync::RwLock::new((Vec::new(), Vec::new()));

/// Numbers of a man.
fn width() -> usize {
    4 * opt().k * opt().c
}
/// SAFETY of all uses: one trainer a process; only `begin`, `finish` and the file functions call this, alone on it. Between them `add`
/// and `keep` go through `VIEW`, and write places of their own sample only.
#[allow(clippy::mut_from_ref)]
unsafe fn state() -> &'static mut State {
    (*STATE.0.get()).get_or_insert_with(|| {
        let n = MEN * width();
        // A stream of its own, so that the rest of the net starts as without the switch. About +-8 of 127: the sum over
        // thirty men is near 25, and P near 2 of 255.
        let mut rng = Rng::new(0xFAC7_0123);
        let mut w: Vec<f32> = (0..n).map(|_| rng.uniform(0.03)).collect();
        for f in (0..MEN).filter(|&f| pawn(f)) {
            no_b(&mut w[f * width()..(f + 1) * width()]);
        }
        State { w, m: vec![0.0; n], v: vec![0.0; n], n: vec![0; MEN], last: vec![0; MEN], step: 0, men: Vec::new(), cnt: Vec::new(), sum: Vec::new(), d: Vec::new(), g: Vec::new() }
    })
}
/// Zeroes every b of a man.
fn no_b(row: &mut [f32]) {
    row.chunks_exact_mut(2 * opt().c).skip(1).step_by(2).for_each(|b| b.fill(0.0));
}

const PARTS: usize = 16;
fn part(n: usize, k: usize) -> usize {
    n * k / PARTS
}

/// The men of the batch.
pub fn begin(pool: &Pool, recs: &[Rec]) {
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let n = 2 * recs.len();
    st.men.resize(n, [0; 32]);
    st.cnt.resize(n, 0);
    st.sum.resize(n * width(), 0.0);
    st.d.resize(n * 2 * opt().c, 0.0);
    let (m, c) = (P(st.men.as_mut_ptr()), P(st.cnt.as_mut_ptr()));
    par_units(pool, PARTS, &|k| {
        for i in part(recs.len(), k)..part(recs.len(), k + 1) {
            for p in 0..2 {
                // SAFETY: each place once.
                unsafe { *c.at(2 * i + p) = men(&recs[i], p, &mut *m.at(2 * i + p)) as u8 };
            }
        }
    });
    // SAFETY: no worker runs.
    unsafe { *VIEW.0.get() = View { w: st.w.as_ptr(), men: st.men.as_ptr(), cnt: st.cnt.as_ptr(), sum: st.sum.as_mut_ptr(), d: st.d.as_mut_ptr() } };
}

/// P of every lane, from the sums and the sum of products.
#[inline(always)]
fn product(sum: &[f32], dd: &[f32], out: &mut [f32]) {
    let wd = out.len();
    if opt().plain {
        out.fill(0.0);
        for s in sum.chunks_exact(wd) {
            out.iter_mut().zip(s).for_each(|(o, s)| *o += *s);
        }
        return;
    }
    out.iter_mut().zip(dd).for_each(|(o, d)| *o = -*d);
    for s in sum.chunks_exact(2 * wd) {
        let (a, b) = s.split_at(wd);
        for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
            *o += *a * *b;
        }
    }
    out.iter_mut().for_each(|o| *o *= SCALE);
}
/// Adds P of sample `i` of the batch to its accumulators (2H).
#[inline]
pub fn add(i: usize, h: usize, acc: &mut [f32]) {
    let (wd, wid) = (2 * opt().c, width());
    // SAFETY: see `state`.
    let st = unsafe { *VIEW.0.get() };
    for side in 0..2 {
        let q = 2 * i + side;
        // SAFETY: this sample's own places, `begin` made room.
        let sum = unsafe { std::slice::from_raw_parts_mut(st.sum.add(q * wid), wid) };
        let (mut dd, mut out) = ([0.0f32; MAX], [0.0f32; MAX]);
        let (dd, out) = (&mut dd[..wd], &mut out[..wd]);
        sum.fill(0.0);
        // SAFETY: inside the lists and the numbers, which nobody writes now.
        for &f in unsafe { &(&*st.men.add(q))[..*st.cnt.add(q) as usize] } {
            let row = unsafe { std::slice::from_raw_parts(st.w.add(f as usize * wid), wid) };
            sum.iter_mut().zip(row).for_each(|(s, w)| *s += *w);
            for r in row.chunks_exact(2 * wd) {
                let (a, b) = r.split_at(wd);
                for ((d, a), b) in dd.iter_mut().zip(a).zip(b) {
                    *d += *a * *b;
                }
            }
        }
        product(sum, dd, out);
        spread(out, h, &mut acc[side * h..(side + 1) * h]);
    }
}
#[inline(always)]
fn spread(s: &[f32], h: usize, acc: &mut [f32]) {
    let (c, at) = (opt().c, opt().at);
    for half in 0..2 {
        acc[half * h / 2 + at..][..c].iter_mut().zip(&s[half * c..][..c]).for_each(|(x, y)| *x += *y);
    }
}
/// Keeps the slopes (2H) of sample `i`.
#[inline]
pub fn keep(i: usize, h: usize, dacc: &[f32]) {
    let (c, at) = (opt().c, opt().at);
    // SAFETY: see `state`.
    let d = P(unsafe { *VIEW.0.get() }.d);
    for side in 0..2 {
        for half in 0..2 {
            // SAFETY: this sample's own places, `begin` made room.
            unsafe { d.s(((2 * i + side) * 2 + half) * c, c) }.copy_from_slice(&dacc[side * h + half * h / 2 + at..][..c]);
        }
    }
}

/// The slope of the batch's summed loss in every number; leaves it in `g[0]`, and says which men occurred.
fn slopes(pool: &Pool, st: &mut State, n: usize) -> Vec<bool> {
    let (wd, wid) = (2 * opt().c, width());
    st.g.resize_with(PARTS, Vec::new);
    let mut seen = vec![[false; MEN]; PARTS];
    {
        let (g, seen) = (P(st.g.as_mut_ptr()), P(seen.as_mut_ptr()));
        let (w, sums, ds, lists, cnt) = (&st.w, &st.sum, &st.d, &st.men, &st.cnt);
        par_units(pool, PARTS, &|k| {
            // SAFETY: each part its own table.
            let (g, seen) = unsafe { (&mut *g.at(k), &mut *seen.at(k)) };
            g.clear();
            g.resize(MEN * wid, 0.0);
            for q in 2 * part(n, k)..2 * part(n, k + 1) {
                let (sum, d) = (&sums[q * wid..(q + 1) * wid], &ds[q * wd..(q + 1) * wd]);
                for &f in &lists[q][..cnt[q] as usize] {
                    let f = f as usize;
                    seen[f] = true;
                    let (row, g) = (&w[f * wid..(f + 1) * wid], &mut g[f * wid..(f + 1) * wid]);
                    if opt().plain {
                        g.chunks_exact_mut(wd).for_each(|g| g.iter_mut().zip(d).for_each(|(g, d)| *g += *d));
                        continue;
                    }
                    for ((g, r), s) in g.chunks_exact_mut(2 * wd).zip(row.chunks_exact(2 * wd)).zip(sum.chunks_exact(2 * wd)) {
                        let ((ga, gb), (ra, rb), (sa, sb)) = (g.split_at_mut(wd), r.split_at(wd), s.split_at(wd));
                        for l in 0..wd {
                            let d = d[l] * SCALE;
                            ga[l] += d * (sb[l] - rb[l]);
                            gb[l] += d * (sa[l] - ra[l]);
                        }
                    }
                }
            }
        });
    }
    // Parts in order: the same sums with any number of threads.
    let (g, rest) = st.g.split_at_mut(1);
    for r in rest {
        g[0].iter_mut().zip(r.iter()).for_each(|(a, b)| *a += *b);
    }
    for f in (0..MEN).filter(|&f| pawn(f)) {
        no_b(&mut g[0][f * wid..(f + 1) * wid]);
    }
    (0..MEN).map(|f| seen.iter().any(|s| s[f])).collect()
}

/// An Adam step, as the other weights', for the men that occurred.
pub fn finish(pool: &Pool, n: usize, lr: f32) {
    let wid = width();
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let seen = slopes(pool, st, n);
    st.step += 1;
    let hy = Hyper { lr: lr * opt().rate, pull: 0.0, step: st.step };
    let inv = 1.0 / n as f32;
    for f in (0..MEN).filter(|&f| seen[f]) {
        let r = f * wid..(f + 1) * wid;
        let g = &mut st.g[0][r.clone()];
        g.iter_mut().for_each(|x| *x *= inv);
        // SAFETY: slices of one length.
        unsafe { adam(&hy, &mut st.w[r.clone()], &mut st.m[r.clone()], &mut st.v[r], &mut st.n[f], &mut st.last[f], g, 0.0, None) };
    }
}

// ---------------------------------------------------------------- files and values

fn path(net: &Path) -> std::path::PathBuf {
    let mut s = net.as_os_str().to_owned();
    s.push(".fac");
    s.into()
}
/// Fills the table of `value` from the rounded numbers.
fn set(w: Vec<i32>) {
    let (wd, k) = (2 * opt().c, opt().k as i32);
    let mut d = vec![0; MEN * wd];
    for (row, d) in w.chunks_exact(width()).zip(d.chunks_exact_mut(wd)) {
        for r in row.chunks_exact(2 * wd) {
            (0..wd).for_each(|l| d[l] += r[l] * r[l + wd]);
        }
        // To the nearest, halves up, as a shift with an offset does.
        d.iter_mut().for_each(|x| *x = (*x + 8 * k).div_euclid(16 * k));
    }
    *TABLE.write().unwrap() = (w, d);
}
/// Rounds the numbers as a file holds them, for `value`, and writes `<net>.fac` if a name is given.
pub fn export(net: Option<&Path>) {
    if !on() {
        return;
    }
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let w: Vec<i32> = st.w.iter().map(|x| (x * QA).round().clamp(-127.0, 127.0) as i32).collect();
    let wd = 2 * opt().c;
    for (name, at) in [("a", 0), ("b", 1)] {
        let x: Vec<i32> = (0..MEN).filter(|&f| st.n[f] > 0 && (at == 0 || !pawn(f))).flat_map(|f| w[f * width()..(f + 1) * width()].chunks_exact(wd).skip(at).step_by(2).flatten().map(|x| x.abs())).collect();
        let n = x.len().max(1) as f64;
        println!("factored: {name} of the men seen: mean size {:.1}, {:.2}% at 127, {:.1}% under 2", x.iter().sum::<i32>() as f64 / n, 100.0 * x.iter().filter(|&&x| x == 127).count() as f64 / n, 100.0 * x.iter().filter(|&&x| x < 2).count() as f64 / n);
    }
    if let Some(n) = net {
        std::fs::write(path(n), w.iter().map(|&x| x as i8 as u8).collect::<Vec<u8>>()).unwrap();
    }
    set(w);
}
/// Reads `<net>.fac`, for `value` and, with `start`, as the start of a training.
pub fn load(net: &Path, start: bool) {
    if !on() {
        return;
    }
    let p = path(net);
    let Ok(b) = std::fs::read(&p) else {
        // A start without the file keeps the random start of `state`; a net to be judged must have it.
        assert!(start, "--fac: no {}", p.display());
        println!("factored: no {}, random start", p.display());
        return;
    };
    assert_eq!(b.len(), MEN * width(), "{}: size", p.display());
    let w: Vec<i32> = b.iter().map(|&x| x as i8 as i32).collect();
    if start {
        // SAFETY: see `state`.
        unsafe { state() }.w = w.iter().map(|&x| x as f32 / QA).collect();
    }
    set(w);
}
/// P of one side in the accumulators' units, in the engine's whole numbers.
fn whole(men: &[u16], t: &(Vec<i32>, Vec<i32>), out: &mut [i32]) {
    let (wd, wid, k) = (out.len(), width(), opt().k as i32);
    let (mut sum, mut dd) = ([0i32; MAX], [0i32; MAX]);
    for &f in men {
        let f = f as usize;
        sum[..wid].iter_mut().zip(&t.0[f * wid..(f + 1) * wid]).for_each(|(s, w)| *s += *w);
        dd[..wd].iter_mut().zip(&t.1[f * wd..(f + 1) * wd]).for_each(|(s, w)| *s += *w);
    }
    debug_assert!(sum[..wid].iter().chain(&dd[..wd]).all(|x| x.abs() <= 32767));
    for (l, o) in out.iter_mut().enumerate() {
        let s = sum[..wid].chunks_exact(2 * wd);
        *o = if opt().plain { s.map(|s| s[l] + s[l + wd]).sum::<i32>() } else { (s.map(|s| s[l] * s[l + wd]).sum::<i32>() - 16 * k * dd[l] + 128) >> 8 }.clamp(-32768, 32767);
    }
}
/// Adds P of the rounded numbers to a record's accumulators (2H).
pub fn value(r: &Rec, h: usize, acc: &mut [f32]) {
    let wd = 2 * opt().c;
    #[cfg(test)]
    if tests::NAIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return tests::naive(r, h, acc);
    }
    let t = TABLE.read().unwrap();
    if t.0.is_empty() {
        return;
    }
    for side in 0..2 {
        let (mut m, mut p, mut f) = ([0; 32], [0i32; MAX], [0.0f32; MAX]);
        let n = men(r, side, &mut m);
        whole(&m[..n], &t, &mut p[..wd]);
        f.iter_mut().zip(&p[..wd]).for_each(|(f, p)| *f = *p as f32 / QA);
        spread(&f[..wd], h, &mut acc[side * h..(side + 1) * h]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    /// `value` by listing the pairs, from the unrounded numbers.
    pub(super) static NAIVE: AtomicBool = AtomicBool::new(false);
    pub(super) fn naive(r: &Rec, h: usize, acc: &mut [f32]) {
        let st = unsafe { &*(state() as *const State) };
        let (o, wd, wid) = (opt(), 2 * opt().c, width());
        let w = |f: u16, k: usize, b: usize, l: usize| st.w[f as usize * wid + (2 * k + b) * wd + l] as f64;
        for side in 0..2 {
            let mut m = [0; 32];
            let n = men(r, side, &mut m);
            for l in 0..wd {
                let mut s = 0.0;
                for k in 0..o.k {
                    for i in 0..n {
                        if o.plain {
                            s += w(m[i], k, 0, l) + w(m[i], k, 1, l);
                            continue;
                        }
                        for j in i + 1..n {
                            if !(pawn(m[i] as usize) && pawn(m[j] as usize)) {
                                s += 255.0 / 256.0 * (w(m[i], k, 0, l) * w(m[j], k, 1, l) + w(m[j], k, 0, l) * w(m[i], k, 1, l));
                            }
                        }
                    }
                }
                acc[side * h + (l / o.c) * h / 2 + o.at + l % o.c] += s as f32;
            }
        }
    }

    /// Process-wide state, so each case runs in a child.
    #[test]
    fn factored() {
        for mode in ["1", "2", "1p"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "factored::tests::child", "--ignored", "--nocapture", "--test-threads", "1"]).env("NNUE_FAC_CHILD", mode).output().unwrap();
            let t = String::from_utf8_lossy(&o.stdout);
            assert!(o.status.success() && t.contains("CHILD DONE"), "{mode}: {t}{}", String::from_utf8_lossy(&o.stderr));
            println!("{mode}: {t}");
        }
    }

    #[test]
    #[ignore = "run by `factored` in a child process"]
    fn child() {
        use crate::{batch::BatchTrainer, *};
        let Ok(mode) = std::env::var("NNUE_FAC_CHILD") else { return };
        rel::set(2, 32);
        let mut a: Vec<String> = ["--fac", &mode[..1], "--fac-cols", "16"].map(String::from).to_vec();
        a.extend(mode.ends_with('p').then(|| "--fac-plain".to_string()));
        take(&mut a, 16);
        assert!(a.is_empty());
        let kl = KingLayout::by_name("kb8m");
        let sh = Shape { h: 64, buckets: 8, kb: kl.kb(), hd: 3 };
        let mut rng = Rng::new(7);
        let mut p = init_params(sh, &mut rng);
        p[sh.ft_b()..sh.out_w()].fill(0.3);
        let (recs, mirror) = crate::tests::test_recs(130);
        NO_QAT.with(|c| c.set(true));
        let st = unsafe { state() };
        let (wd, wid) = (32, width());
        // Larger than the start, so that P matters; b of pawns stays zero.
        st.w.iter_mut().for_each(|x| *x *= 8.0);
        assert!((0..64).all(|f| st.w[f * wid + wd..f * wid + 2 * wd].iter().all(|&x| x == 0.0)));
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
                bt.adam(pool, &mut p.to_vec(), &mut Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 }, 0.0, 0.0, 1.0); // clears the gradient
                l
            };
            // The batch's loss is that of `forward` with the pairs listed one by one; and P matters.
            let base = loss(&p);
            let f = fwd(&p, false);
            assert!((base - f).abs() < 1e-5 * base, "{base} {f}");
            let keep_w = st.w.clone();
            st.w.fill(0.0);
            let none = loss(&p);
            st.w.copy_from_slice(&keep_w);
            assert!((none - base).abs() > 1e-3 * base, "no effect: {none} {base}");
            // Slopes against differences: the largest, and some at random.
            loss(&p);
            let seen = slopes(pool, st, recs.len());
            let g = st.g[0].clone();
            assert!((0..MEN).all(|f| seen[f] || g[f * wid..(f + 1) * wid].iter().all(|&x| x == 0.0)));
            let mut by: Vec<usize> = (0..g.len()).filter(|&i| g[i] != 0.0).collect();
            by.sort_by(|&a, &b| g[b].abs().total_cmp(&g[a].abs()));
            let some: Vec<usize> = (0..40).map(|_| by[rng.below(by.len() / 2)]).collect();
            let (mut worst, mut bs) = (0.0f64, 0);
            for &at in by[..40].iter().chain(&some) {
                let mut l = [0.0; 2];
                for (l, e) in l.iter_mut().zip([2e-3, -2e-3]) {
                    let old = st.w[at];
                    st.w[at] += e;
                    *l = loss(&p);
                    st.w[at] = old;
                }
                let num = (l[0] - l[1]) / 4e-3;
                assert!((num - g[at] as f64).abs() < 2e-3 + 4e-2 * num.abs(), "number {at}: {num} {}", g[at]);
                worst = worst.max((num - g[at] as f64).abs() / (num.abs() + 2e-3));
                bs += (at % wid / wd % 2 == 1) as usize;
            }
            assert!(bs > 10, "{bs}");
            println!("loss {base:.6}, listed {f:.6}, without {none:.6}; 80 slopes ({bs} of b), worst {worst:.4} off");
            // Rounded, written, read again: the same numbers; and the whole-number form near the unrounded one.
            let file = std::env::temp_dir().join(format!("fac-test-{}-{mode}.bin", std::process::id()));
            export(Some(&file));
            let (t, q) = (TABLE.read().unwrap().0.clone(), fwd(&p, true));
            *TABLE.write().unwrap() = Default::default();
            load(&file, false);
            assert_eq!(t, TABLE.read().unwrap().0);
            assert_eq!(q, fwd(&p, true));
            assert!((q - base).abs() < 1e-2 * (none - base).abs() + 1e-3 * base, "{q} {base}");
            std::fs::remove_file(path(&file)).unwrap();
            println!("rounded {q:.6}");
            // A step lowers the loss, and leaves b of pawns alone.
            loss(&p);
            finish(pool, recs.len(), 1e-3);
            let after = loss(&p);
            assert!(after < base, "{after} {base}");
            assert!((0..64).all(|f| st.w[f * wid + wd..f * wid + 2 * wd].iter().all(|&x| x == 0.0)));
            // The sums of 32 men with the largest numbers fit 16 bits, and P is right there.
            if !opt().plain {
                set(vec![127; MEN * wid]);
                let m: Vec<u16> = (300..332).collect();
                let mut o = [0; 32];
                whole(&m, &TABLE.read().unwrap(), &mut o);
                assert_eq!(o[0], ((opt().k * 32 * 31 * 127 * 127) as i32 >> 8).min(32767));
                let d = TABLE.read().unwrap().1[0] * 32;
                assert!(d <= 32767, "{d}");
                println!("largest sum of d {d}");
            }
        });
        println!("CHILD DONE");
    }
}
