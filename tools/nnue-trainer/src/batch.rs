//! Fast batch gradient + AdamW for `train`.
//!
//! The v2 loop gave every thread a full private gradient (zeroed and summed
//! over threads every batch) and scattered each sample's 2H-wide dacc into
//! rows 2 KB apart, i.e. L2/L3 traffic of ~3x the FT per sample. Here:
//!
//! - **Decode** runs first for the whole batch; each sub-batch's
//!   `(sample, side)` pairs are also counting-sorted (stably) by the side's
//!   king bucket.
//! - **Forward** runs over blocks of `FB` sorted pairs: each pair's
//!   accumulators are built 64 floats at a time in registers (bias + active
//!   rows, in feature order, exactly as `forward`). A block reads the rows
//!   of one or two buckets, so with king buckets that slice of the column
//!   tile stays in L2. The **output layer** (dot product, sigmoid, loss,
//!   output gradient) then runs over blocks of samples.
//! - **Backward** is split by *columns*: unit `c` owns columns
//!   `16c..16c+16` (one cache line) of every gradient row, for every sample
//!   of the sub-batch, in sample order. One gradient buffer, no reduction,
//!   no false sharing; its FT part is stored tile-major
//!   (`[tile][row][16]`), so a unit's gradient is one contiguous
//!   `rows * 64` B block that stays in L1/L2.
//! - The batch runs in sub-batches of `sb` samples so the stored
//!   accumulators stay in cache, as one stream of units without barriers:
//!   the forward of sub-batch k, the output layer of k-1 and the backward
//!   of k-2 run side by side, and each unit waits only for the units whose
//!   results it reads (see `run`).
//! - AdamW reads the one gradient, updates and re-zeroes it, in parallel.
//!   It writes the FT's params and moments with non-temporal stores, so
//!   that (on AMD's victim-cache L3) the weights and gradient the next
//!   batch reads are still in L3 (kb8m H 512 does not fit otherwise).
//!
//! Every gradient element is summed in batch order, so results do not
//! depend on the thread count, the scheduling, or the ISA (all SIMD
//! implementations are lane-wise exact). With `exact` the output dot product
//! is the sequential sum of `forward`, and a batch is bit-identical to the
//! v2 trainer run with `--threads 1`; without it the dot product uses 16
//! interleaved partial sums (float reassociation only).

use crate::simd::{Isa, Portable, Simd};
use crate::{decode, ft_l1, head_backward, head_fwd_acc, head_offs, q_w1, sq01, dsq01, head_small_grads, head_w1t, pw_dacc, pw_in, pw_qat, PW_HALF, PW_QX, sigmoid, Adam, KingLayout, Rec, Sample, Shape, CLIP, H1, H2, HS, INPUTS};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::thread::Thread;


/// Backward column tile (floats): one 64-byte cache line.
pub const TB: usize = 16;
/// Pairwise heads: floats per small-gradient slot (`gsm`), a whole number
/// of cache lines holding an H1 row plus two scalars.
const SL: usize = (H1 + 2).div_ceil(16) * 16;
/// Forward register tile (floats).
const TF: usize = 64;
/// Samples per forward unit.
const FB: usize = 32;
/// FT rows per AdamW unit (unfused `adam`).
#[cfg_attr(not(test), allow(dead_code))]
const AB: usize = 16;
/// Fused AdamW units per column tile.
const ADAM_SPLIT: usize = 8;
/// Accumulator buffers (sub-batches in flight).
const NACC: usize = 3;
/// Largest king-bucket count (one bucket per square).
const MAX_KB: usize = 64;

/// Writes FT-copy line `w` (`TB` floats) at element `idx` of the copy:
/// f32, or with `half` packed fp16 (round to nearest even).
#[inline(always)]
unsafe fn put_wt<V: Simd>(wt: *mut f32, half: bool, idx: usize, w: &[f32; TB]) {
    if half {
        let d = (wt as *mut u16).add(idx);
        for k in (0..TB).step_by(V::W) {
            V::load(w.as_ptr().add(k)).store_h(d.add(k));
        }
    } else {
        std::ptr::copy_nonoverlapping(w.as_ptr(), wt.add(idx), TB);
    }
}

/// King bucket of a sample's perspective (every feature of a side lies in
/// its bucket's block of rows).
#[inline(always)]
fn king_bucket(s: &Sample, side: usize) -> usize {
    if s.n == 0 {
        0
    } else {
        s.f[side][0] as usize / INPUTS
    }
}

// ---------------------------------------------------------------- pool

/// Persistent workers that all run one job per `run`; the caller is worker 0.
/// Idle workers spin briefly, then park.
pub struct Pool {
    n: usize,
    gen: AtomicUsize,
    done: AtomicUsize,
    stop: AtomicBool,
    job: std::cell::UnsafeCell<Option<*const (dyn Fn(usize) + Sync)>>,
    threads: std::sync::Mutex<Vec<Thread>>,
}

unsafe impl Sync for Pool {}

impl Pool {
    /// Runs `body(&pool)` with `n - 1` worker threads alive.
    pub fn with<R>(n: usize, body: impl FnOnce(&Pool) -> R) -> R {
        let pool = Pool {
            n: n.max(1),
            gen: AtomicUsize::new(0),
            done: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            job: std::cell::UnsafeCell::new(None),
            threads: std::sync::Mutex::new(Vec::new()),
        };
        std::thread::scope(|sc| {
            let hs: Vec<_> = (1..pool.n).map(|i| sc.spawn({
                let pool = &pool;
                move || pool.worker(i)
            })).collect();
            *pool.threads.lock().unwrap() = hs.iter().map(|h| h.thread().clone()).collect();
            let r = body(&pool);
            pool.stop.store(true, Ordering::Release);
            pool.gen.fetch_add(1, Ordering::Release);
            for t in pool.threads.lock().unwrap().iter() {
                t.unpark();
            }
            r
        })
    }

    fn worker(&self, id: usize) {
        let mut seen = 0usize;
        loop {
            let mut spins = 0u32;
            loop {
                let g = self.gen.load(Ordering::Acquire);
                if g != seen {
                    seen = g;
                    break;
                }
                spins += 1;
                if spins < 4096 {
                    std::hint::spin_loop();
                } else {
                    std::thread::park();
                }
            }
            if self.stop.load(Ordering::Acquire) {
                return;
            }
            // SAFETY: `run` stored the job before bumping `gen` and keeps it
            // alive until every worker has bumped `done`.
            let job = unsafe { (*self.job.get()).unwrap() };
            unsafe { (*job)(id) };
            self.done.fetch_add(1, Ordering::Release);
        }
    }

    /// Runs `f(worker_id)` on every worker (ids `0..n`) and waits for all.
    pub fn run(&self, f: &(dyn Fn(usize) + Sync)) {
        if self.n == 1 {
            f(0);
            return;
        }
        // SAFETY: only the lifetime is erased; `f` outlives this call, and
        // no worker touches it after the `done` count completes.
        let ptr: *const (dyn Fn(usize) + Sync) = unsafe { std::mem::transmute(f) };
        unsafe { *self.job.get() = Some(ptr) };
        self.done.store(0, Ordering::Relaxed);
        self.gen.fetch_add(1, Ordering::Release);
        for t in self.threads.lock().unwrap().iter() {
            t.unpark();
        }
        f(0);
        let mut spins = 0u32;
        while self.done.load(Ordering::Acquire) < self.n - 1 {
            spins += 1;
            if spins < 1 << 16 {
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        }
    }
}

/// `units` work items pulled dynamically by every worker.
pub fn par_units(pool: &Pool, units: usize, f: &(dyn Fn(usize) + Sync)) {
    let next = AtomicUsize::new(0);
    pool.run(&|_| loop {
        let u = next.fetch_add(1, Ordering::Relaxed);
        if u >= units {
            break;
        }
        f(u);
    });
}

// ---------------------------------------------------------------- buffers

/// 64-byte aligned, zeroed f32 buffer.
pub struct ABuf {
    v: Vec<f32>,
    off: usize,
    len: usize,
}

impl ABuf {
    pub fn new(len: usize) -> Self {
        let v = vec![0.0f32; len + 16];
        let off = (16 - (v.as_ptr() as usize / 4) % 16) % 16;
        ABuf { v, off, len }
    }
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn as_slice(&self) -> &[f32] {
        &self.v[self.off..self.off + self.len]
    }
    fn ptr(&mut self) -> Ptr {
        Ptr(self.v[self.off..].as_mut_ptr())
    }
}

#[derive(Clone, Copy)]
struct Ptr(*mut f32);
unsafe impl Send for Ptr {}
unsafe impl Sync for Ptr {}
impl Ptr {
    #[inline(always)]
    fn get(self) -> *mut f32 {
        self.0
    }
}

#[derive(Clone, Copy)]
struct APtr(*const AtomicU32);
unsafe impl Send for APtr {}
unsafe impl Sync for APtr {}
impl APtr {
    #[inline(always)]
    fn get(self) -> *const AtomicU32 {
        self.0
    }
}

#[derive(Clone, Copy)]
struct UPtr(*mut u32);
unsafe impl Send for UPtr {}
unsafe impl Sync for UPtr {}
impl UPtr {
    #[inline(always)]
    fn get(self) -> *mut u32 {
        self.0
    }
}

#[derive(Clone, Copy)]
struct SPtr(*mut Sample);
unsafe impl Send for SPtr {}
unsafe impl Sync for SPtr {}
impl SPtr {
    #[inline(always)]
    fn get(self) -> *mut Sample {
        self.0
    }
}

// ---------------------------------------------------------------- trainer

pub struct BatchTrainer {
    pub sh: Shape,
    rows: usize,
    tiles: usize,
    sb: usize,
    pub isa: Isa,
    pub exact: bool,
    /// FT weight gradient, `[tile][row][TB]`.
    gft: ABuf,
    /// Forward tile width (64, or 16 if H is no multiple of 64) and a copy
    /// of the FT weights in `[tile][row][tf]` order, so that a forward tile
    /// pass reads one contiguous block (row-major rows 2 KB apart alias in
    /// the caches). Kept in sync by `adam`.
    tf: usize,
    wt: ABuf,
    wt_ok: bool,
    /// `--half`: `wt` holds fp16 values (packed, same element indices).
    pub half: bool,
    /// Gradient of params `ft_b()..len()` (FT bias, output weights, output
    /// bias), standard layout.
    grest: ABuf,
    acc: [ABuf; NACC],
    /// `--head`: per accumulator slot, each sample's head scratch (`HS`).
    hsc: [ABuf; NACC],
    /// Pairwise heads: per accumulator slot, each sample's dLoss/dacc (2H).
    dac: [ABuf; NACC],
    /// `--head`: W1 of every output bucket transposed to `[2H][H1]` (rebuilt
    /// from `p` each batch; layout only, see `head_forward`).
    w1t: Vec<f32>,
    /// Pairwise heads: per accumulator slot, each sample's pairwise inputs (H),
    /// computed once by the output layer and reused by the W1 gradient.
    pwx: [ABuf; NACC],
    /// Pairwise heads: W1 of every output bucket, quantised, tile-major
    /// `[H / TB][H1][TB]` (the dLoss/dinput product runs along H; a tile's
    /// H1 rows contiguous so they don't alias in L1).
    w1q: Vec<f32>,
    /// Pairwise heads: this batch's head gradients in cache-line-owned
    /// slots, so that column tiles running at once never write the same
    /// line (the head's own params are not 64-byte aligned in `grest`).
    /// `gw1`: W1 gradient tile-major, `[bucket][H / TB][H1][TB]` (a tile's
    /// rows contiguous: rows H floats apart alias in L1); `gsm`: per bucket `H2 + 1`
    /// slots of `SL` floats, slot m = [W2 row m, b2[m], W3[m]], the last
    /// slot = [b1, b3]. Folded into `grest` at the end of `run`.
    gw1: ABuf,
    gsm: ABuf,
    /// Pairwise heads: W2 of every bucket transposed to `[H1][H2]` (the L2
    /// forward runs along H2).
    w2t: Vec<f32>,
    /// The batch's decoded samples.
    samples: Vec<Sample>,
    /// Per sub-batch, its `(sample << 1) | side` pairs stably sorted by the
    /// side's king bucket (`2 * sb` slots per sub-batch).
    pairs: Vec<u32>,
    grad: Vec<f32>,
    loss: Vec<f32>,
    /// `--factorise`: length of the shared block `F` (768 x H) stored after
    /// the net's params in the training vector, 0 without it. The forward
    /// pass then reads the merged rows `clamp(W + F)` from `wt`.
    fl: usize,
    /// `--wd-active-only`: per FT row, the last batch (`gen`) it occurred
    /// in (empty if off).
    active: Vec<AtomicU32>,
    gen: u32,
    /// `step`: the FT's training state, tile-major (`[tile][row][TB]`, the
    /// `rows` FT rows then, with the factoriser, F's 768 rows), so that the
    /// AdamW of a column tile is one sequential stream. It is the master
    /// copy while `ft_live`; `export` writes it back to `p` and the moments.
    ftp: ABuf,
    ftm: ABuf,
    ftv: ABuf,
    ft_live: bool,
}

impl BatchTrainer {
    /// `sb` = sub-batch size (0 = automatic: ~2 MB of accumulators).
    pub fn new(sh: Shape, sb: usize, exact: bool, fl: usize, wd_active: bool) -> Self {
        Self::with_half(sh, sb, exact, fl, wd_active, false)
    }

    /// `new`; with `half` the forward reads an fp16 copy of the FT rows.
    pub fn with_half(sh: Shape, sb: usize, exact: bool, fl: usize, wd_active: bool, half: bool) -> Self {
        assert!(fl == 0 || (fl == INPUTS * sh.h && sh.kb > 1), "factoriser needs KB > 1");
        assert!(sh.h % TB == 0 && sh.h > 0, "--hidden must be a multiple of {TB}");
        // Automatic: ~2 MB of accumulators per slot; a pairwise head keeps
        // 2.5x as much per sample (dLoss/dacc 2H, pairwise inputs H), so
        // its slots get proportionally fewer samples (H1536: 192 -> 128,
        // +8-10% pos/s on the 9600X, whose L3 the H1536 FT already exceeds).
        let per = if sh.pw() { 20 } else { 8 };
        let sb = if sb == 0 { ((2 << 20) / (per * sh.h)).clamp(128, 2048) } else { sb };
        let sb = sb.div_ceil(FB) * FB;
        let rows = sh.kb * INPUTS;
        let tiles = sh.h / TB;
        let blank = Sample { f: [[0; 32]; 2], n: 0, bucket: 0, target: 0.0 };
        assert!(sh.kb <= MAX_KB);
        BatchTrainer {
            sh,
            rows,
            tiles,
            sb,
            isa: Isa::detect(),
            exact,
            gft: ABuf::new(rows * sh.h),
            tf: if sh.h % TF == 0 { TF } else { TB },
            wt: ABuf::new(rows * sh.h),
            wt_ok: false,
            half,
            grest: ABuf::new(sh.len() - sh.ft_b()),
            acc: std::array::from_fn(|_| ABuf::new(sb * 2 * sh.h)),
            hsc: std::array::from_fn(|_| ABuf::new(if sh.hd > 0 { sb * HS } else { 0 })),
            dac: std::array::from_fn(|_| ABuf::new(if sh.pw() { sb * 2 * sh.h } else { 0 })),
            w1t: vec![0.0; sh.buckets * if sh.hd > 0 { sh.head_in() * H1 } else { 0 }],
            pwx: std::array::from_fn(|_| ABuf::new(if sh.pw() { sb * sh.h } else { 0 })),
            w1q: vec![0.0; if sh.pw() { sh.buckets * H1 * sh.h } else { 0 }],
            gw1: ABuf::new(if sh.pw() { sh.buckets * H1 * sh.h } else { 0 }),
            gsm: ABuf::new(if sh.pw() { sh.buckets * (H2 + 1) * SL } else { 0 }),
            w2t: vec![0.0; if sh.pw() { sh.buckets * H1 * H2 } else { 0 }],
            samples: vec![blank; sb],
            pairs: Vec::new(),
            grad: Vec::new(),
            loss: Vec::new(),
            fl,
            active: if wd_active { (0..rows).map(|_| AtomicU32::new(0)).collect() } else { Vec::new() },
            gen: 0,
            ftp: ABuf::new(0),
            ftm: ABuf::new(0),
            ftv: ABuf::new(0),
            ft_live: false,
        }
    }

    pub fn sub_batch(&self) -> usize {
        self.sb
    }

    /// Accumulates the gradient of the summed loss over `recs` (record `i`
    /// mirrored iff `mirror[i]`) into the internal buffers; returns the
    /// summed loss. Call `adam` to apply and clear it. Training uses `step`
    /// (the same results); these two are its reference in the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn batch(&mut self, pool: &Pool, p: &[f32], recs: &[Rec], mirror: &[bool], lambda: f32, kl: &KingLayout) -> f64 {
        assert!(!self.ft_live, "batch/adam after step: export first");
        self.run(pool, p, recs, mirror, lambda, kl, None)
    }

    /// `batch` + `adam` in one pass, bit-identical to them: each column
    /// unit of the last sub-batch's backward runs the AdamW of its tile
    /// while the tile's gradient is in L2, on the trainer's tile-major copy
    /// of the FT state (`p`'s and `opt`'s FT parts are stale until
    /// `export`; the FT bias and output layer are updated in `p` and `opt`).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, pool: &Pool, p: &mut [f32], opt: &mut Adam, recs: &[Rec], mirror: &[bool], lambda: f32, kl: &KingLayout, lr: f32, wd: f32) -> f64 {
        if !self.ft_live {
            self.import(p, opt);
        }
        let c = adam_consts(opt, lr, wd, 1.0 / recs.len() as f32);
        let loss = self.run(pool, p, recs, mirror, lambda, kl, Some(&c));
        // FT bias and output layer (all of their gradient is in by now).
        let ftb = self.sh.ft_b();
        let rest = self.sh.len() - ftb;
        unsafe {
            let a = AdamArgs {
                p: p.as_mut_ptr().add(ftb),
                m: opt.m.as_mut_ptr().add(ftb),
                v: opt.v.as_mut_ptr().add(ftb),
                g: self.grest.ptr().get(),
                wt: std::ptr::null_mut(),
                tf: self.tf,
                h: self.sh.h,
                rows: self.rows,
                tiles: self.tiles,
                f0: 0,
                f1: 0,
                flat: rest,
                n: self.sh.len(),
                fl: self.fl,
                kb: self.sh.kb,
                active: std::ptr::null(),
                gen: 0,
                half: false,
            };
            adam_dispatch(self.isa, &c, &a);
        }
        loss
    }

    fn ft_rows(&self) -> usize {
        self.rows + if self.fl > 0 { INPUTS } else { 0 }
    }

    /// Index in `p` (and the moments) of FT-state row `r`, column `j`.
    fn ft_src(&self, r: usize, j: usize) -> usize {
        let h = self.sh.h;
        if r < self.rows {
            r * h + j
        } else {
            self.sh.len() + (r - self.rows) * h + j
        }
    }

    /// Loads the tile-major FT state from `p` and `opt`.
    fn import(&mut self, p: &[f32], opt: &Adam) {
        let (rows, len) = (self.ft_rows(), self.ft_rows() * self.sh.h);
        if self.ftp.len != len {
            (self.ftp, self.ftm, self.ftv) = (ABuf::new(len), ABuf::new(len), ABuf::new(len));
        }
        let (dp, dm, dv) = (self.ftp.ptr().get(), self.ftm.ptr().get(), self.ftv.ptr().get());
        for t in 0..self.tiles {
            for r in 0..rows {
                let (src, dst) = (self.ft_src(r, t * TB), (t * rows + r) * TB);
                unsafe {
                    std::ptr::copy_nonoverlapping(p.as_ptr().add(src), dp.add(dst), TB);
                    std::ptr::copy_nonoverlapping(opt.m.as_ptr().add(src), dm.add(dst), TB);
                    std::ptr::copy_nonoverlapping(opt.v.as_ptr().add(src), dv.add(dst), TB);
                }
            }
        }
        self.sync_weights(p);
        self.ft_live = true;
    }

    /// Forgets the FT state of `step` (and the forward's FT copy): the next
    /// `step` re-imports `p` and `opt` (after they were changed outside,
    /// e.g. averaged with another trainer's).
    pub fn invalidate(&mut self) {
        self.ft_live = false;
        self.wt_ok = false;
    }

    /// Writes the FT state of `step` back to `p` and `opt` (call before
    /// reading `p`'s FT, e.g. to validate or checkpoint). `step` can go on.
    pub fn export(&mut self, p: &mut [f32], opt: &mut Adam) {
        if !self.ft_live {
            return;
        }
        let rows = self.ft_rows();
        let (sp, sm, sv) = (self.ftp.ptr().get(), self.ftm.ptr().get(), self.ftv.ptr().get());
        for t in 0..self.tiles {
            for r in 0..rows {
                let (dst, src) = (self.ft_src(r, t * TB), (t * rows + r) * TB);
                unsafe {
                    std::ptr::copy_nonoverlapping(sp.add(src), p.as_mut_ptr().add(dst), TB);
                    std::ptr::copy_nonoverlapping(sm.add(src), opt.m.as_mut_ptr().add(dst), TB);
                    std::ptr::copy_nonoverlapping(sv.add(src), opt.v.as_mut_ptr().add(dst), TB);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, pool: &Pool, p: &[f32], recs: &[Rec], mirror: &[bool], lambda: f32, kl: &KingLayout, fused: Option<&AdamC>) -> f64 {
        let n = recs.len();
        self.gen += 1;
        let gen = self.gen;
        assert_eq!(mirror.len(), n);
        assert_eq!(p.len(), self.sh.len() + self.fl);
        self.grad.resize(n, 0.0);
        self.loss.resize(n, 0.0);
        let blank = Sample { f: [[0; 32]; 2], n: 0, bucket: 0, target: 0.0 };
        self.samples.resize(n, blank);
        if !self.wt_ok {
            self.sync_weights(p);
        }
        let (sh, rows, tiles, sb, isa, exact, tf) = (self.sh, self.rows, self.tiles, self.sb, self.isa, self.exact, self.tf);
        let half = self.half;
        let nsb = n.div_ceil(sb);
        self.pairs.resize(2 * nsb * sb, 0);
        let wt = self.wt.ptr();
        let gft = self.gft.ptr();
        let grest = self.grest.ptr();
        let accs: [Ptr; NACC] = std::array::from_fn(|i| self.acc[i].ptr());
        let hscs: [Ptr; NACC] = std::array::from_fn(|i| self.hsc[i].ptr());
        let dacs: [Ptr; NACC] = std::array::from_fn(|i| self.dac[i].ptr());
        if self.sh.hd > 0 {
            let n2 = self.sh.head_in();
            for b in 0..self.sh.buckets {
                head_w1t(p, self.sh, b, &mut self.w1t[b * n2 * H1..(b + 1) * n2 * H1]);
            }
        }
        if self.sh.pw() {
            let hn = H1 * self.sh.h;
            for b in 0..self.sh.buckets {
                let w1 = head_offs(self.sh, b)[0];
                let h = self.sh.h;
                let dst = &mut self.w1q[b * hn..(b + 1) * hn];
                for k in 0..H1 {
                    for i in 0..h {
                        dst[(i / TB * H1 + k) * TB + i % TB] = q_w1(p[w1 + k * h + i]);
                    }
                }
                let w2 = head_offs(self.sh, b)[2];
                for m in 0..H2 {
                    for k in 0..H1 {
                        self.w2t[b * H1 * H2 + k * H2 + m] = p[w2 + m * H1 + k];
                    }
                }
            }
        }
        let w1t = &self.w1t[..];
        let w1q = &self.w1q[..];
        let w2t = &self.w2t[..];
        let pwxs: [Ptr; NACC] = std::array::from_fn(|i| self.pwx[i].ptr());
        let (gw1, gsm) = (self.gw1.ptr(), self.gsm.ptr());
        let samples = SPtr(self.samples.as_mut_ptr());
        let pairs = UPtr(self.pairs.as_mut_ptr());
        let grad = Ptr(self.grad.as_mut_ptr());
        let loss = Ptr(self.loss.as_mut_ptr());
        let active = &self.active[..];
        let sb_len = |k: usize| sb.min(n - k * sb);
        let ftr = self.ft_rows();
        let ft = [self.ftp.ptr(), self.ftm.ptr(), self.ftv.ptr()];
        let (fl, kb) = (self.fl > 0, sh.kb);
        let act = APtr(if active.is_empty() { std::ptr::null() } else { active.as_ptr() });
        let decode_one = |r: usize, s: &mut Sample| {
            *s = decode(&recs[r], lambda, sh.buckets, mirror[r], kl);
            if !active.is_empty() {
                // Store only if unset: every thread writing the same hot
                // flags makes their lines bounce between cores.
                for side in 0..2 {
                    for &f in &s.f[side][..s.n] {
                        let a = &active[f as usize];
                        if a.load(Ordering::Relaxed) != gen {
                            a.store(gen, Ordering::Relaxed);
                        }
                    }
                }
            }
        };
        // KB = 1: the sorted order is the identity, so the forward units
        // decode their own samples (no extra phase).
        let sorted = sh.kb > 1;
        // Decode every sub-batch and bucket-sort its pairs (counting sort,
        // stable: within a bucket the pairs keep sample-then-side order).
        par_units(pool, if sorted { nsb } else { 0 }, &|k| unsafe {
            let (base, len) = (k * sb, sb_len(k));
            let ss = std::slice::from_raw_parts_mut(samples.get().add(base), len);
            let mut start = [0u32; MAX_KB + 1];
            for (i, s) in ss.iter_mut().enumerate() {
                decode_one(base + i, s);
                for side in 0..2 {
                    start[king_bucket(s, side) + 1] += 1;
                }
            }
            for b in 1..=MAX_KB {
                start[b] += start[b - 1];
            }
            let out = pairs.get().add(2 * base);
            for (i, s) in ss.iter().enumerate() {
                for side in 0..2 {
                    let b = &mut start[king_bucket(s, side)];
                    *out.add(*b as usize) = (i as u32) << 1 | side as u32;
                    *b += 1;
                }
            }
        });
        // One stream of units, no barriers. "Phase" q lists the backward
        // of sub-batch q - 2 (one unit per column tile), the accumulators of
        // q and the output layer of q - 1 (then, with `fused`, AdamW in
        // `ADAM_SPLIT` row ranges per tile). Units are claimed in list
        // order and wait only for what they read; every wait is on an
        // earlier unit, so all of them have owners and finish.
        //   backward (k, c): output layer of k, and backward (k - 1, c)
        //   accumulators (k): backward of k - NACC (frees acc buffer k % NACC)
        //   output layer (k): accumulators of k
        //   AdamW (c): backward (nsb - 1, c)
        let fwd_units = |k: usize| (2 * sb_len(k)).div_ceil(FB);
        let out_units = |k: usize| sb_len(k).div_ceil(FB);
        let phase = |q: usize| {
            let back = if (2..nsb + 2).contains(&q) { tiles } else { 0 };
            let fwd = if q < nsb { fwd_units(q) } else { 0 };
            let out = if (1..nsb + 1).contains(&q) { out_units(q - 1) } else { 0 };
            let adam = if q == nsb + 1 && fused.is_some() { tiles * ADAM_SPLIT } else { 0 };
            (back, fwd, out, adam)
        };
        let mut starts = vec![0usize; nsb + 3];
        for q in 0..nsb + 2 {
            let (b, f, o, a) = phase(q);
            starts[q + 1] = starts[q] + b + f + o + a;
        }
        let counter = |n: usize| (0..n).map(|_| AtomicUsize::new(0)).collect::<Vec<_>>();
        let (acc_done, out_done, bwd_done, tile_k) = (counter(nsb), counter(nsb), counter(nsb), counter(tiles));
        let wait = |ready: &dyn Fn() -> bool| {
            let mut spins = 0u32;
            while !ready() {
                spins += 1;
                if spins < 1 << 12 {
                    std::hint::spin_loop();
                } else {
                    std::thread::yield_now();
                }
            }
        };
        let ft_lines = if fl { INPUTS } else { rows };
        {
            par_units(pool, starts[nsb + 2], &|g| unsafe {
                let q = starts.partition_point(|&x| x <= g) - 1;
                let u = g - starts[q];
                let (back, fwd, out, _) = phase(q);
                if u >= back + fwd + out {
                    let (t, part) = ((u - back - fwd - out) / ADAM_SPLIT, (u - back - fwd - out) % ADAM_SPLIT);
                    wait(&|| tile_k[t].load(Ordering::Acquire) == nsb);
                    let o = t * ftr * TB;
                    let a = TileAdamArgs {
                        p: ft[0].get().add(o),
                        m: ft[1].get().add(o),
                        v: ft[2].get().add(o),
                        g: gft.get().add(t * rows * TB),
                        wt: wt.get(),
                        tf,
                        rows,
                        c: t,
                        r0: ft_lines * part / ADAM_SPLIT,
                        r1: ft_lines * (part + 1) / ADAM_SPLIT,
                        fl,
                        kb,
                        active: act.get(),
                        gen,
                        half,
                    };
                    tile_adam_dispatch(isa, fused.unwrap(), &a);
                    return;
                }
                if u < back {
                    let k = q - 2;
                    wait(&|| out_done[k].load(Ordering::Acquire) == out_units(k) && tile_k[u].load(Ordering::Acquire) == k);
                    let len = sb_len(k);
                    let ss = std::slice::from_raw_parts(samples.get().add(k * sb), len);
                    let gr = std::slice::from_raw_parts(grad.get().add(k * sb), len);
                    let a = BwdArgs { sh, rows, p, ss, acc: accs[k % NACC].get(), hs: hscs[k % NACC].get(), dacc: dacs[k % NACC].get(), pwx: pwxs[k % NACC].get(), gw1: gw1.get(), gsm: gsm.get(), grad: gr, gft: gft.get(), grest: grest.get(), c: u };
                    bwd_dispatch(isa, &a);
                    tile_k[u].store(k + 1, Ordering::Release);
                    bwd_done[k].fetch_add(1, Ordering::AcqRel);
                } else if u < back + fwd {
                    let k = q;
                    let j = u - back;
                    if k >= NACC {
                        wait(&|| bwd_done[k - NACC].load(Ordering::Acquire) == tiles);
                    }
                    let len = sb_len(k);
                    let (p0, p1) = (j * FB, ((j + 1) * FB).min(2 * len));
                    if !sorted {
                        // Identity order: pairs p0..p1 are samples p0/2..p1/2.
                        let ss = std::slice::from_raw_parts_mut(samples.get().add(k * sb), len);
                        for i in p0 / 2..p1 / 2 {
                            decode_one(k * sb + i, &mut ss[i]);
                            for side in 0..2 {
                                *pairs.get().add(2 * k * sb + 2 * i + side) = (i as u32) << 1 | side as u32;
                            }
                        }
                    }
                    let ss = std::slice::from_raw_parts(samples.get().add(k * sb), len);
                    let pr = std::slice::from_raw_parts(pairs.get().add(2 * k * sb + p0), p1 - p0);
                    let a = AccArgs { sh, rows, tf, p, wt: wt.get(), half, ss, pairs: pr, acc: accs[k % NACC].get() };
                    acc_dispatch(isa, &a);
                    acc_done[k].fetch_add(1, Ordering::AcqRel);
                } else {
                    let k = q - 1;
                    let j = u - back - fwd;
                    wait(&|| acc_done[k].load(Ordering::Acquire) == fwd_units(k));
                    let len = sb_len(k);
                    let (s0, s1) = (j * FB, ((j + 1) * FB).min(len));
                    let base = k * sb;
                    let ss = std::slice::from_raw_parts(samples.get().add(base + s0), s1 - s0);
                    let a = OutArgs {
                        sh,
                        tf,
                        p,
                        ss,
                        acc: accs[k % NACC].get().add(s0 * 2 * sh.h),
                        grad: grad.get().add(base + s0),
                        loss: loss.get().add(base + s0),
                        hs: hscs[k % NACC].get().add(s0 * HS),
                        dacc: if sh.pw() { dacs[k % NACC].get().add(s0 * 2 * sh.h) } else { std::ptr::null_mut() },
                        pwx: if sh.pw() { pwxs[k % NACC].get().add(s0 * sh.h) } else { std::ptr::null_mut() },
                        w1t,
                        w1q,
                        w2t,
                    };
                    out_dispatch(isa, exact, &a);
                    out_done[k].fetch_add(1, Ordering::AcqRel);
                }
            });
        }
        if self.sh.pw() {
            self.fold_head_grads();
        }
        self.loss.iter().map(|&l| l as f64).sum()
    }

    /// Pairwise heads: adds the batch's slot gradients (`gw1`, `gsm`) into
    /// `grest` and clears them. `grest` is zero there before (AdamW clears
    /// it), and each slot summed its samples in order, so the values equal
    /// those of summing straight into `grest`.
    fn fold_head_grads(&mut self) {
        let sh = self.sh;
        let (h, fb) = (sh.h, sh.ft_b());
        let gr = self.grest.ptr().get();
        let (gw1, gsm) = (self.gw1.ptr().get(), self.gsm.ptr().get());
        unsafe {
            for b in 0..sh.buckets {
                let [w1, b1, w2, b2, w3, b3] = head_offs(sh, b);
                let add = |dst: usize, src: *mut f32| {
                    *gr.add(dst - fb) += *src;
                    *src = 0.0;
                };
                for c in 0..h / TB {
                    for k in 0..H1 {
                        for r in 0..TB {
                            add(w1 + k * h + c * TB + r, gw1.add(((b * (h / TB) + c) * H1 + k) * TB + r));
                        }
                    }
                }
                let sl = gsm.add(b * (H2 + 1) * SL);
                for m in 0..H2 {
                    let r = sl.add(m * SL);
                    for k in 0..H1 {
                        add(w2 + m * H1 + k, r.add(k));
                    }
                    add(b2 + m, r.add(H1));
                    add(w3 + m, r.add(H1 + 1));
                }
                let r = sl.add(H2 * SL);
                for k in 0..H1 {
                    add(b1 + k, r.add(k));
                }
                add(b3, r.add(H1));
            }
        }
    }

    /// Rebuilds the tile-major FT copy (merged rows with the factoriser)
    /// from the training vector `p` (call after changing `p` other than
    /// through `adam`).
    pub fn sync_weights(&mut self, p: &[f32]) {
        let (h, rows, tf, n) = (self.sh.h, self.rows, self.tf, self.sh.len());
        let wt = self.wt.ptr().get();
        for r in 0..rows {
            for j in 0..h {
                let mut x = p[r * h + j];
                if self.fl > 0 {
                    x = (x + p[n + (r % INPUTS) * h + j]).clamp(-CLIP, CLIP);
                }
                let at = (j / tf * rows + r) * tf + j % tf;
                if self.half {
                    unsafe { *(wt as *mut u16).add(at) = crate::simd::f32_to_f16(x) };
                } else {
                    unsafe { *wt.add(at) = x };
                }
            }
        }
        self.wt_ok = true;
    }

    /// One AdamW step (same maths and constants as v2) from the accumulated
    /// gradient times `inv_batch`, with clipping; clears the gradient.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn adam(&mut self, pool: &Pool, p: &mut [f32], opt: &mut Adam, lr: f32, wd: f32, inv_batch: f32) {
        assert!(!self.ft_live, "batch/adam after step: export first");
        let c = adam_consts(opt, lr, wd, inv_batch);
        let (gen, half) = (self.gen, self.half);
        let (h, rows, tiles, ftb) = (self.sh.h, self.rows, self.tiles, self.sh.ft_b());
        let (pp, mp, vp) = (Ptr(p.as_mut_ptr()), Ptr(opt.m.as_mut_ptr()), Ptr(opt.v.as_mut_ptr()));
        if !self.wt_ok {
            self.sync_weights(p);
        }
        let (wt, tf) = (self.wt.ptr(), self.tf);
        let gft = self.gft.ptr();
        let grest = self.grest.ptr();
        let n = self.sh.len();
        assert_eq!(p.len(), n + self.fl);
        let rest = n - ftb;
        let (fl, kb) = (self.fl, self.sh.kb);
        // With the factoriser a unit takes features (all buckets' rows of
        // each, plus its F row); without it, plain FT rows.
        let units_rows = if fl > 0 { INPUTS } else { rows };
        let ft_units = units_rows.div_ceil(AB);
        let isa = self.isa;
        let active = if self.active.is_empty() { std::ptr::null() } else { self.active.as_ptr() };
        let active = APtr(active);
        par_units(pool, ft_units + 1, &|u| unsafe {
            let a = if u < ft_units {
                let (f0, f1) = (u * AB, ((u + 1) * AB).min(units_rows));
                let (p, m, v, g, wt, active) = (pp.get(), mp.get(), vp.get(), gft.get(), wt.get(), active.get());
                AdamArgs { p, m, v, g, wt, tf, h, rows, tiles, f0, f1, flat: 0, n, fl, kb, active, gen, half }
            } else {
                let (p, m, v) = (pp.get().add(ftb), mp.get().add(ftb), vp.get().add(ftb));
                let (g, wt, active) = (grest.get(), wt.get(), std::ptr::null());
                AdamArgs { p, m, v, g, wt, tf, h, rows, tiles, f0: 0, f1: 0, flat: rest, n, fl, kb, active, gen: 0, half }
            };
            adam_dispatch(isa, &c, &a);
        });
    }

    /// The accumulated gradient in the standard parameter layout (tests).
    #[cfg(test)]
    pub fn gradient(&self) -> Vec<f32> {
        let (h, rows) = (self.sh.h, self.rows);
        let mut g = vec![0.0; self.sh.len()];
        let gft = self.gft.as_slice();
        for f in 0..rows {
            for t in 0..self.tiles {
                g[f * h + t * TB..f * h + t * TB + TB].copy_from_slice(&gft[(t * rows + f) * TB..][..TB]);
            }
        }
        g[self.sh.ft_b()..].copy_from_slice(self.grest.as_slice());
        g
    }
}

// ---------------------------------------------------------------- kernels

struct AccArgs<'a> {
    sh: Shape,
    rows: usize,
    tf: usize,
    p: &'a [f32],
    /// Tile-major FT weights (`BatchTrainer::wt`; fp16 if `half`).
    wt: *const f32,
    half: bool,
    /// The sub-batch's samples, and the block of its bucket-sorted pairs.
    ss: &'a [Sample],
    pairs: &'a [u32],
    /// The sub-batch's accumulators (`ss.len() * 2h`).
    acc: *mut f32,
}

struct OutArgs<'a> {
    sh: Shape,
    tf: usize,
    p: &'a [f32],
    /// A block of samples and its accumulators, output gradients and losses.
    ss: &'a [Sample],
    acc: *const f32,
    grad: *mut f32,
    loss: *mut f32,
    /// `--head`: the block's head scratch out (`ss.len() * HS`), and the
    /// transposed W1 of every bucket.
    hs: *mut f32,
    /// Pairwise heads: the block's dLoss/dacc out (`ss.len() * 2H`).
    dacc: *mut f32,
    /// Pairwise heads: the block's pairwise inputs out (`ss.len() * H`), and
    /// the quantised W1 of every bucket in `[H1][H]` layout.
    pwx: *mut f32,
    w1t: &'a [f32],
    w1q: &'a [f32],
    /// Pairwise heads: W2 of every bucket, `[H1][H2]`.
    w2t: &'a [f32],
}

struct BwdArgs<'a> {
    sh: Shape,
    rows: usize,
    p: &'a [f32],
    ss: &'a [Sample],
    acc: *const f32,
    /// `--head`: the sub-batch's head scratch.
    hs: *const f32,
    /// Pairwise heads: the sub-batch's dLoss/dacc and pairwise inputs.
    dacc: *const f32,
    pwx: *const f32,
    /// Pairwise heads: the batch's slot gradients (`BatchTrainer::gw1`, `gsm`).
    gw1: *mut f32,
    gsm: *mut f32,
    grad: &'a [f32],
    gft: *mut f32,
    grest: *mut f32,
    /// Column tile.
    c: usize,
}

/// Bias + active rows for one `TW`-column tile, in registers. `tile` is
/// row 0 of the tile in the tile-major FT copy, `bias` the tile's bias.
#[inline(always)]
unsafe fn fwd_tile<V: Simd, const TW: usize, const HALF: bool>(tile: *const f32, bias: *const f32, feats: &[u16], out: *mut f32) {
    let n = TW / V::W;
    let mut r = [V::zero(); 16];
    for (k, x) in r[..n].iter_mut().enumerate() {
        *x = V::load(bias.add(k * V::W));
    }
    for &f in feats {
        if HALF {
            let row = (tile as *const u16).add(f as usize * TW);
            for (k, x) in r[..n].iter_mut().enumerate() {
                *x = x.add(V::load_h(row.add(k * V::W)));
            }
        } else {
            let row = tile.add(f as usize * TW);
            for (k, x) in r[..n].iter_mut().enumerate() {
                *x = x.add(V::load(row.add(k * V::W)));
            }
        }
    }
    for (k, x) in r[..n].iter().enumerate() {
        x.store(out.add(k * V::W));
    }
}

/// Adds `sum(clamp(a)^2 * w)` over `TW` floats into 16 interleaved lanes
/// (`lanes[j]` sums the elements with index = j mod 16).
#[inline(always)]
unsafe fn dot_tile<V: Simd, const TW: usize>(a: *const f32, w: *const f32, lanes: *mut f32) {
    let per16 = 16 / V::W;
    let mut l = [V::zero(); 16];
    for (k, x) in l[..per16].iter_mut().enumerate() {
        *x = V::load(lanes.add(k * V::W));
    }
    for k in 0..TW / V::W {
        let x = V::load(a.add(k * V::W)).clamp01();
        let l = &mut l[k % per16];
        *l = l.add(x.mul(x).mul(V::load(w.add(k * V::W))));
    }
    for (k, x) in l[..per16].iter().enumerate() {
        x.store(lanes.add(k * V::W));
    }
}

/// One column tile of every pair in the block. The pairs are sorted by
/// king bucket, so a block reads the rows of one or two buckets: that part
/// of the tile stays in L1/L2 while the block reuses it.
#[inline(always)]
unsafe fn acc_cols<V: Simd, const TW: usize, const HALF: bool>(a: &AccArgs, col: usize) {
    let h = a.sh.h;
    let bias = a.p.as_ptr().add(a.sh.ft_b() + col);
    // Element offset of the tile (fp16 elements are packed the same way).
    let off = col / TW * a.rows * TW;
    let tile = if HALF { (a.wt as *const u16).add(off) as *const f32 } else { a.wt.add(off) };
    for &pr in a.pairs {
        let (j, side) = ((pr >> 1) as usize, (pr & 1) as usize);
        let s = &a.ss[j];
        fwd_tile::<V, TW, HALF>(tile, bias, &s.f[side][..s.n], a.acc.add(j * 2 * h + side * h + col));
    }
}

#[inline(always)]
unsafe fn acc_impl<V: Simd>(a: &AccArgs) {
    for col in (0..a.sh.h).step_by(a.tf) {
        match (a.tf == TF, a.half) {
            (true, false) => acc_cols::<V, TF, false>(a, col),
            (true, true) => acc_cols::<V, TF, true>(a, col),
            (false, false) => acc_cols::<V, TB, false>(a, col),
            (false, true) => acc_cols::<V, TB, true>(a, col),
        }
    }
}

/// Output layer, loss and output gradient of a block of samples.
#[inline(always)]
unsafe fn out_impl<V: Simd, const EXACT: bool>(a: &OutArgs) {
    let sh = a.sh;
    let h = sh.h;
    let mut e: Vec<f32> = Vec::new();
    // Pairwise heads: every sample's pairwise inputs, then z1 two samples
    // at a time (two independent sum chains; each sums in the reference's
    // order).
    let mut z1s = [[0.0f32; H1]; FB];
    if sh.pw() {
        assert!(a.ss.len() <= FB);
        for j in 0..a.ss.len() {
            pw_inputs::<V>(std::slice::from_raw_parts(a.acc.add(j * 2 * h), 2 * h), std::slice::from_raw_parts_mut(a.pwx.add(j * h), h));
        }
        let mut j = 0;
        while j < a.ss.len() {
            let j2 = (j + 1).min(a.ss.len() - 1);
            let (b0, b1) = (a.ss[j].bucket, a.ss[j2].bucket);
            let (za, zb) = pw_z1_pair::<V>(
                a.p,
                sh,
                [b0, b1],
                [a.pwx.add(j * h), a.pwx.add(j2 * h)],
                [a.w1t.as_ptr().add(b0 * h * H1), a.w1t.as_ptr().add(b1 * h * H1)],
            );
            z1s[j] = za;
            z1s[j2] = zb;
            j += 2;
        }
    }
    for (j, s) in a.ss.iter().enumerate() {
        let acc = a.acc.add(j * 2 * h);
        let ow = a.p.as_ptr().add(sh.out_w() + s.bucket * 2 * h);
        let sum = if EXACT {
            // `forward`'s sequential sum.
            let mut sum = 0.0f32;
            for i in 0..2 * h {
                let x = (*acc.add(i)).clamp(0.0, 1.0);
                sum += x * x * *ow.add(i);
            }
            sum
        } else {
            // 16 interleaved lanes, filled tile by tile (side 0 then 1).
            let mut l = [0.0f32; 16];
            for side in 0..2 {
                for col in (0..h).step_by(a.tf) {
                    let (x, w) = (acc.add(side * h + col), ow.add(side * h + col));
                    if a.tf == TF {
                        dot_tile::<V, TF>(x, w, l.as_mut_ptr());
                    } else {
                        dot_tile::<V, TB>(x, w, l.as_mut_ptr());
                    }
                }
            }
            let mut w = 8;
            while w > 0 {
                for i in 0..w {
                    l[i] += l[i + w];
                }
                w /= 2;
            }
            l[0]
        };
        let mut out = a.p[sh.out_b() + s.bucket];
        out += sum;
        let mut scr = [0.0f32; HS];
        if sh.pw() {
            out += pw_head_fwd::<V>(a.p, sh, s.bucket, &z1s[j], a.w2t.as_ptr().add(s.bucket * H1 * H2), &mut scr);
        } else if sh.hd > 0 {
            let n_in = sh.head_in();
            let t = &a.w1t[s.bucket * n_in * H1..(s.bucket + 1) * n_in * H1];
            out += head_fwd_acc(a.p, sh, s.bucket, std::slice::from_raw_parts(acc, 2 * h), Some(t), &mut scr);
        }
        let pred = sigmoid(out);
        let err = pred - s.target;
        let g = 2.0 * err * pred * (1.0 - pred);
        *a.grad.add(j) = g;
        *a.loss.add(j) = err * err;
        if sh.pw() {
            pw_head_bwd::<V>(a.p, sh, s.bucket, g, &mut scr);
            std::ptr::copy_nonoverlapping(scr.as_ptr(), a.hs.add(j * HS), HS);
        } else if sh.hd > 0 {
            head_backward(a.p, sh, s.bucket, g, &mut scr);
            std::ptr::copy_nonoverlapping(scr.as_ptr(), a.hs.add(j * HS), HS);
        }
        if sh.pw() {
            // dLoss/dacc of every lane, as `train_sample` (same expressions
            // and order; W1 from the quantised transposed copy).
            let acc = std::slice::from_raw_parts(acc, 2 * h);
            let ow = std::slice::from_raw_parts(ow, 2 * h);
            let dz = &scr[H1 + H2..2 * H1 + H2];
            let l1 = ft_l1();
            let d = a.dacc.add(j * 2 * h);
            // dLoss/d(pairwise input) for all H inputs: sum_k dz[k] W1[k][i],
            // vectorised along i, summed over k in order (as the reference).
            e.resize(h, 0.0);
            let w1 = a.w1q.as_ptr().add(s.bucket * H1 * h);
            let ep = e.as_mut_ptr();
            for c in 0..h / TB {
                let wc = w1.add(c * H1 * TB);
                let mut v = [V::zero(); 16];
                for (k, &dzk) in dz.iter().enumerate() {
                    let dk = V::splat(dzk);
                    for (r, x) in v[..TB / V::W].iter_mut().enumerate() {
                        *x = x.add(dk.mul(V::load(wc.add(k * TB + r * V::W))));
                    }
                }
                for (r, x) in v[..TB / V::W].iter().enumerate() {
                    x.store(ep.add(c * TB + r * V::W));
                }
            }
            // dLoss/dacc of every lane (`pw_lane`/`pw_dacc` as vectors): lane
            // side * h + q pairs with lane q ^ half and uses input
            // side * half + q % half; outside (0, 1) it is +0.
            let half = h / 2;
            let (gv, two, l1v) = (V::splat(g), V::splat(2.0), V::splat(l1));
            for side in 0..2 {
                let base = side * h;
                if half % V::W != 0 {
                    // A vector would straddle the halves: scalar.
                    for q in 0..h {
                        let i = base + q;
                        let (pi, partner) = if q < half { (side * half + q, i + half) } else { (side * half + q - half, i - half) };
                        let x = acc[i];
                        let c = x.clamp(0.0, 1.0);
                        *d.add(i) = pw_dacc(x, g * ow[i] * 2.0 * c, e[pi] + l1, acc[partner].clamp(0.0, 1.0));
                    }
                    continue;
                }
                for q in (0..h).step_by(V::W) {
                    let i = base + q;
                    let partner = if q < half { i + half } else { i - half };
                    let pi = side * half + if q < half { q } else { q - half };
                    let x = V::load(acc.as_ptr().add(i));
                    let c = x.clamp01();
                    let lin = gv.mul(V::load(ow.as_ptr().add(i))).mul(two).mul(c);
                    let dp = V::load(ep.add(pi)).add(l1v);
                    let cp = V::load(acc.as_ptr().add(partner)).clamp01();
                    V::select_in01(x, lin.add(dp.mul(cp))).store(d.add(i));
                }
            }
        }
    }
}

/// Column tile `c` of the sub-batch's gradient, in sample order.
#[inline(always)]
unsafe fn bwd_impl<V: Simd>(a: &BwdArgs) {
    let sh = a.sh;
    let h = sh.h;
    let n = TB / V::W;
    let col = a.c * TB;
    let gtile = a.gft.add(a.c * a.rows * TB);
    let gb = a.grest.add(col);
    let gow0 = a.grest.add(sh.out_w() - sh.ft_b());
    let gob = a.grest.add(sh.out_b() - sh.ft_b());
    let ow0 = a.p.as_ptr().add(sh.out_w());
    let two = V::splat(2.0);
    let head = sh.hd > 0;
    if sh.pw() {
        bwd_pw::<V>(a);
        return;
    }
    if head {
        bwd_head_batch::<V>(a);
        return;
    }
    for (j, s) in a.ss.iter().enumerate() {
        let g = a.grad[j];
        if a.c == 0 {
            *gob.add(s.bucket) += g;
        }
        let gs = V::splat(g);
        for side in 0..2 {
            let off = s.bucket * 2 * h + side * h + col;
            let x0 = a.acc.add(j * 2 * h + side * h + col);
            let mut d = [V::zero(); 16];
            for k in 0..n {
                let x = V::load(x0.add(k * V::W));
                let c = x.clamp01();
                let go = gow0.add(off + k * V::W);
                V::load(go).add(gs.mul(c).mul(c)).store(go);
                let w = V::load(ow0.add(off + k * V::W));
                d[k] = V::select_in01(x, gs.mul(w).mul(two).mul(c));
                let b = gb.add(k * V::W);
                V::load(b).add(d[k]).store(b);
            }
            for &f in &s.f[side][..s.n] {
                let row = gtile.add(f as usize * TB);
                for k in 0..n {
                    let q = row.add(k * V::W);
                    V::load(q).add(d[k]).store(q);
                }
            }
        }
    }
}

/// Pairwise heads: column tile `c` of the sub-batch's gradient from the
/// cached dLoss/dacc, in sample order. Tiles of the first half of the
/// columns (`col < H/2`) also do the W1 gradient of the pairwise inputs
/// they start (both perspectives).
#[inline(always)]
unsafe fn bwd_pw<V: Simd>(a: &BwdArgs) {
    pw_w1_grad::<V>(a);
    let sh = a.sh;
    let h = sh.h;
    let n = TB / V::W;
    let col = a.c * TB;
    let gtile = a.gft.add(a.c * a.rows * TB);
    let gb = a.grest.add(col);
    let gob = a.grest.add(sh.out_b() - sh.ft_b());
    let gow0 = a.grest.add(sh.out_w() - sh.ft_b());
    for (j, s) in a.ss.iter().enumerate() {
        let g = a.grad[j];
        let gs = V::splat(g);
        if a.c == 0 {
            *gob.add(s.bucket) += g;
        }
        let scr = &*(a.hs.add(j * HS) as *const [f32; HS]);
        head_small_slots(sh, g, scr, a.gsm.add(s.bucket * (H2 + 1) * SL), a.c, sh.h / TB);
        for side in 0..2 {
            let off = s.bucket * 2 * h + side * h + col;
            let x0 = a.acc.add(j * 2 * h + side * h + col);
            let d0 = a.dacc.add(j * 2 * h + side * h + col);
            let mut d = [V::zero(); 16];
            for k in 0..n {
                if !sh.skip() {
                    let c = V::load(x0.add(k * V::W)).clamp01();
                    let go = gow0.add(off + k * V::W);
                    V::load(go).add(gs.mul(c).mul(c)).store(go);
                }
                d[k] = V::load(d0.add(k * V::W));
                let b = gb.add(k * V::W);
                V::load(b).add(d[k]).store(b);
            }
            for &f in &s.f[side][..s.n] {
                let row = gtile.add(f as usize * TB);
                for k in 0..n {
                    let q = row.add(k * V::W);
                    V::load(q).add(d[k]).store(q);
                }
            }
        }
    }
}

/// Pairwise heads: the W1 gradient of pairwise inputs `col..col + TB`
/// (column tile `c` owns TB of the H inputs), gW1[k][i] += dz[k] * x[i].
/// Samples are taken bucket by bucket (sample order within a bucket, the
/// only order an element sees), with KG rows of the gradient in registers.
#[inline(always)]
unsafe fn pw_w1_grad<V: Simd>(a: &BwdArgs) {
    const KG: usize = 8;
    let (sh, h) = (a.sh, a.sh.h);
    let n = TB / V::W;
    let col = a.c * TB;
    let mut start = [0usize; 65];
    assert!(sh.buckets <= 64);
    for s in a.ss {
        start[s.bucket + 1] += 1;
    }
    for b in 0..sh.buckets {
        start[b + 1] += start[b];
    }
    let mut order = vec![0u32; a.ss.len()];
    let mut fill = start;
    for (j, s) in a.ss.iter().enumerate() {
        order[fill[s.bucket]] = j as u32;
        fill[s.bucket] += 1;
    }
    for b in 0..sh.buckets {
        let group = &order[start[b]..start[b + 1]];
        if group.is_empty() {
            continue;
        }
        let g0 = a.gw1.add((b * (h / TB) + a.c) * H1 * TB);
        for k0 in (0..H1).step_by(KG) {
            let mut acc = [[V::zero(); 4]; KG];
            for (kk, r) in acc.iter_mut().enumerate() {
                for (q, v) in r[..n].iter_mut().enumerate() {
                    *v = V::load(g0.add((k0 + kk) * TB + q * V::W));
                }
            }
            for &j in group {
                let j = j as usize;
                let x0 = a.pwx.add(j * h + col);
                let mut xv = [V::zero(); 4];
                for (q, x) in xv[..n].iter_mut().enumerate() {
                    *x = V::load(x0.add(q * V::W));
                }
                let dz = a.hs.add(j * HS + H1 + H2 + k0);
                for (kk, r) in acc.iter_mut().enumerate() {
                    let d = V::splat(*dz.add(kk));
                    for (q, v) in r[..n].iter_mut().enumerate() {
                        *v = v.add(d.mul(xv[q]));
                    }
                }
            }
            for (kk, r) in acc.iter().enumerate() {
                for (q, v) in r[..n].iter().enumerate() {
                    v.store(g0.add((k0 + kk) * TB + q * V::W));
                }
            }
        }
    }
}

/// Pairwise inputs of one sample (`pw_at` for i in 0..H) into `x`.
#[inline(always)]
unsafe fn pw_inputs<V: Simd>(accs: &[f32], x: &mut [f32]) {
    let h = accs.len() / 2;
    let half = h / 2;
    // With QAT (always, outside diagnostics) as vectors: the vector clamp's
    // +0 for -0 is absorbed by the floor, so the values are the scalar ones
    // bit for bit.
    let vec = pw_qat() && half % V::W == 0;
    for side in 0..2 {
        let (a0, x0) = (&accs[side * h..side * h + h], &mut x[side * half..side * half + half]);
        if vec {
            let (qx, hf) = (V::splat(PW_QX), V::splat(PW_HALF));
            for q in (0..half).step_by(V::W) {
                let pr = V::load(a0.as_ptr().add(q)).clamp01().mul(V::load(a0.as_ptr().add(q + half)).clamp01());
                pr.mul(qx).add(hf).floor().div(qx).store(x0.as_mut_ptr().add(q));
            }
        } else {
            for (q, v) in x0.iter_mut().enumerate() {
                *v = pw_in(a0[q], a0[q + half]);
            }
        }
    }
}

/// z1 (`head_forward`'s first layer) of two samples at once: buckets `b`,
/// pairwise inputs `x` (H each), transposed quantised W1 `t` (`[H][H1]`).
/// Two independent chains; each sums over i in the reference's order.
#[inline(always)]
unsafe fn pw_z1_pair<V: Simd>(p: &[f32], sh: Shape, b: [usize; 2], x: [*const f32; 2], t: [*const f32; 2]) -> ([f32; H1], [f32; H1]) {
    let n1 = H1 / V::W;
    let mut z = [[V::zero(); 8]; 2];
    for s in 0..2 {
        let b1 = head_offs(sh, b[s])[1];
        for (r, v) in z[s][..n1].iter_mut().enumerate() {
            *v = V::load(p.as_ptr().add(b1 + r * V::W));
        }
    }
    for i in 0..sh.h {
        let (a0, a1) = (V::splat(*x[0].add(i)), V::splat(*x[1].add(i)));
        let (r0, r1) = (t[0].add(i * H1), t[1].add(i * H1));
        for r in 0..n1 {
            z[0][r] = z[0][r].add(a0.mul(V::load(r0.add(r * V::W))));
            z[1][r] = z[1][r].add(a1.mul(V::load(r1.add(r * V::W))));
        }
    }
    let mut out = ([0.0f32; H1], [0.0f32; H1]);
    for r in 0..n1 {
        z[0][r].store(out.0.as_mut_ptr().add(r * V::W));
        z[1][r].store(out.1.as_mut_ptr().add(r * V::W));
    }
    out
}

/// `head_forward` for a pairwise head with vectors along H1 (z1) and H2
/// (z2): every z sums its terms in the reference's order, so the result is
/// bit-identical. `x` = the H pairwise inputs, `t` = this bucket's
/// quantised `[H][H1]` W1, `w2t` its `[H1][H2]` W2.
#[inline(always)]
unsafe fn pw_head_fwd<V: Simd>(p: &[f32], sh: Shape, b: usize, z1: &[f32; H1], w2t: *const f32, scr: &mut [f32; HS]) -> f32 {
    let [_, _, _, b2, w3, b3] = head_offs(sh, b);
    let n2 = H2 / V::W;
    scr[..H1].copy_from_slice(z1);
    let mut zz = [V::zero(); 8];
    for (r, v) in zz[..n2].iter_mut().enumerate() {
        *v = V::load(p.as_ptr().add(b2 + r * V::W));
    }
    for k in 0..sh.h1_act() {
        let c = V::splat(sq01(scr[k]));
        let row = w2t.add(k * H2);
        for (r, v) in zz[..n2].iter_mut().enumerate() {
            *v = v.add(c.mul(V::load(row.add(r * V::W))));
        }
    }
    for (r, v) in zz[..n2].iter().enumerate() {
        v.store(scr.as_mut_ptr().add(H1 + r * V::W));
    }
    let mut out = p[b3];
    for m in 0..H2 {
        out += sq01(scr[H1 + m]) * p[w3 + m];
    }
    if sh.skip() {
        out += scr[H1 - 1];
    }
    out
}

/// `head_backward` for a pairwise head, dz1 as vectors along H1 (each sums
/// over m in the reference's order).
#[inline(always)]
unsafe fn pw_head_bwd<V: Simd>(p: &[f32], sh: Shape, b: usize, g: f32, scr: &mut [f32; HS]) {
    let [_, _, w2, _, w3, _] = head_offs(sh, b);
    let (z, d) = scr.split_at_mut(H1 + H2);
    for m in 0..H2 {
        d[H1 + m] = g * p[w3 + m] * dsq01(z[H1 + m]);
    }
    let n1 = H1 / V::W;
    let mut sv = [V::zero(); 8];
    for m in 0..H2 {
        let dm = V::splat(d[H1 + m]);
        let row = p.as_ptr().add(w2 + m * H1);
        for (r, v) in sv[..n1].iter_mut().enumerate() {
            *v = v.add(dm.mul(V::load(row.add(r * V::W))));
        }
    }
    let two = V::splat(2.0);
    for (r, v) in sv[..n1].iter().enumerate() {
        let zk = V::load(z.as_ptr().add(r * V::W));
        v.mul(V::select_in01(zk, two.mul(zk))).store(d.as_mut_ptr().add(r * V::W));
    }
    if sh.skip() {
        // h1_act excludes the skip neuron: the reference leaves its dz1 at
        // 0, then sets the linear skip's gradient.
        d[H1 - 1] = g;
    }
}

/// `head_small_grads` (same per-element expressions, in sample order) into
/// one bucket's `gsm` slots: unit `part` of `parts` owns the slots of rows
/// m with `m % parts == part`, and part 0 also the [b1, b3] slot.
#[inline(always)]
unsafe fn head_small_slots(sh: Shape, g: f32, scr: &[f32; HS], sl: *mut f32, part: usize, parts: usize) {
    let (z, d) = scr.split_at(H1 + H2);
    if part == 0 {
        let r = sl.add(H2 * SL);
        *r.add(H1) += g;
        for k in 0..H1 {
            *r.add(k) += d[k];
        }
    }
    let mut m = part;
    while m < H2 {
        let r = sl.add(m * SL);
        *r.add(H1 + 1) += g * sq01(z[H1 + m]);
        *r.add(H1) += d[H1 + m];
        for k in 0..sh.h1_act() {
            *r.add(k) += d[H1 + m] * sq01(z[k]);
        }
        m += parts;
    }
}

#[inline(always)]
unsafe fn bwd_head_batch<V: Simd>(a: &BwdArgs) {
    let sh = a.sh;
    let h = sh.h;
    let n = TB / V::W;
    let col = a.c * TB;
    let gtile = a.gft.add(a.c * a.rows * TB);
    let gb = a.grest.add(col);
    let gob = a.grest.add(sh.out_b() - sh.ft_b());
    let gow0 = a.grest.add(sh.out_w() - sh.ft_b());
    let ow0 = a.p.as_ptr().add(sh.out_w());
    let two = V::splat(2.0);

    const CH: usize = 16;
    let mut x = [[[V::zero(); 16]; 2]; CH];
    let mut a2 = [[[V::zero(); 16]; 2]; CH];
    let mut groups: Vec<Vec<u16>> = vec![Vec::with_capacity(CH); sh.buckets];
    let len = a.ss.len();
    let mut s0 = 0;
    while s0 < len {
        let m = CH.min(len - s0);
        for g in &mut groups {
            g.clear();
        }
        for j in 0..m {
            let idx = s0 + j;
            let s = &a.ss[idx];
            let g = a.grad[idx];
            let gs = V::splat(g);
            groups[s.bucket].push(j as u16);
            if a.c == 0 {
                *gob.add(s.bucket) += g;
            }
            head_small_grads(sh, s.bucket, g, &*(a.hs.add(idx * HS) as *const [f32; HS]), std::slice::from_raw_parts_mut(a.grest, sh.len() - sh.ft_b()), sh.ft_b(), a.c, sh.h / TB);
            for side in 0..2 {
                let off = s.bucket * 2 * h + side * h + col;
                let x0 = a.acc.add(idx * 2 * h + side * h + col);
                for k in 0..n {
                    let xv = V::load(x0.add(k * V::W));
                    let c = xv.clamp01();
                    let av = c.mul(c);
                    x[j][side][k] = xv;
                    a2[j][side][k] = av;
                    let go = gow0.add(off + k * V::W);
                    V::load(go).add(gs.mul(c).mul(c)).store(go);
                }
            }
        }
        for b in 0..sh.buckets {
            let group = &groups[b];
            if group.is_empty() {
                continue;
            }
            let w1 = head_offs(sh, b)[0];
            for q in 0..H1 {
                let mut dzs = [0.0f32; CH];
                for &j in group {
                    dzs[j as usize] = *a.hs.add((s0 + j as usize) * HS + H1 + H2 + q);
                }
                for side in 0..2 {
                    let gq0 = a.grest.add(w1 + q * 2 * h + side * h + col - sh.ft_b());
                    let mut gacc = [V::zero(); 16];
                    for k in 0..n {
                        gacc[k] = V::load(gq0.add(k * V::W));
                    }
                    for &j in group {
                        let j = j as usize;
                        let dz = V::splat(dzs[j]);
                        for k in 0..n {
                            gacc[k] = gacc[k].add(dz.mul(a2[j][side][k]));
                        }
                    }
                    for k in 0..n {
                        gacc[k].store(gq0.add(k * V::W));
                    }
                }
            }
        }
        for j in 0..m {
            let idx = s0 + j;
            let s = &a.ss[idx];
            let g = a.grad[idx];
            let gs = V::splat(g);
            let scr = &*(a.hs.add(idx * HS) as *const [f32; HS]);
            let w1 = head_offs(sh, s.bucket)[0];
            let mut e = [[V::zero(); 16]; 2];
            for q in 0..H1 {
                let dz = V::splat(scr[H1 + H2 + q]);
                for side in 0..2 {
                    let w0 = a.p.as_ptr().add(w1 + q * 2 * h + side * h + col);
                    for k in 0..n {
                        e[side][k] = e[side][k].add(dz.mul(V::load(w0.add(k * V::W))));
                    }
                }
            }
            for side in 0..2 {
                let off = s.bucket * 2 * h + side * h + col;
                let mut d = [V::zero(); 16];
                for k in 0..n {
                    let w = V::load(ow0.add(off + k * V::W));
                    let c = x[j][side][k].clamp01();
                    d[k] = V::select_in01(x[j][side][k], gs.mul(w).add(e[side][k]).mul(two).mul(c));
                    let b = gb.add(k * V::W);
                    V::load(b).add(d[k]).store(b);
                }
                for &f in &s.f[side][..s.n] {
                    let row = gtile.add(f as usize * TB);
                    for k in 0..n {
                        let p = row.add(k * V::W);
                        V::load(p).add(d[k]).store(p);
                    }
                }
            }
        }
        s0 += m;
    }
}

struct AdamC {
    c1: f32,
    c2: f32,
    lr: f32,
    decay: f32,
    inv_batch: f32,
}

struct AdamArgs {
    p: *mut f32,
    m: *mut f32,
    v: *mut f32,
    g: *mut f32,
    wt: *mut f32,
    tf: usize,
    h: usize,
    rows: usize,
    tiles: usize,
    /// FT rows `f0..f1` (gradient tile-major), or, if `flat > 0`, `flat`
    /// consecutive params with a standard-layout gradient.
    f0: usize,
    f1: usize,
    flat: usize,
    /// Net params (the factoriser block `F` starts here), `F`'s length (0 =
    /// off; then `f0..f1` are features and every bucket's row is updated),
    /// king buckets, and the `--wd-active-only` row flags (null = off).
    n: usize,
    fl: usize,
    kb: usize,
    active: *const AtomicU32,
    /// The batch whose rows count as active.
    gen: u32,
    half: bool,
}

/// The AdamW constants of the next step (advances `opt.step`).
fn adam_consts(opt: &mut Adam, lr: f32, wd: f32, inv_batch: f32) -> AdamC {
    opt.step += 1;
    let (b1, b2) = (0.9f32, 0.999f32);
    AdamC {
        c1: 1.0 - b1.powi(opt.step.min(1 << 20) as i32),
        c2: 1.0 - b2.powi(opt.step.min(1 << 20) as i32),
        lr,
        decay: 1.0 - lr * wd,
        inv_batch,
    }
}

/// Column tile `c` of the tile-major FT state (`p`, `m`, `v` and `g` point
/// at the tile).
struct TileAdamArgs {
    p: *mut f32,
    m: *mut f32,
    v: *mut f32,
    g: *mut f32,
    wt: *mut f32,
    tf: usize,
    rows: usize,
    c: usize,
    /// Rows (features with the factoriser) `r0..r1` of the tile.
    r0: usize,
    r1: usize,
    fl: bool,
    kb: usize,
    active: *const AtomicU32,
    gen: u32,
    half: bool,
}

/// `adam_rows` for one column tile, row by row in the same per-element
/// order (factoriser: F from every bucket's gradient first, then each
/// bucket's W, then the merged rows).
#[inline(always)]
unsafe fn tile_adam<V: Simd>(c: &AdamC, a: &TileAdamArgs) {
    let col = a.c * TB;
    let wt_at = |r: usize| (col / a.tf * a.rows + r) * a.tf + col % a.tf;
    let decay = |r: usize| if !a.active.is_null() && (*a.active.add(r)).load(Ordering::Relaxed) != a.gen { 1.0 } else { c.decay };
    let line = |r: usize, d: f32, g: *mut f32| adam_line::<V>(c, d, a.p.add(r * TB), a.m.add(r * TB), a.v.add(r * TB), g);
    if !a.fl {
        for r in a.r0..a.r1 {
            let w = line(r, decay(r), a.g.add(r * TB));
            put_wt::<V>(a.wt, a.half, wt_at(r), &w);
        }
    } else {
        for f in a.r0..a.r1 {
            let mut gf = [0.0f32; TB];
            for b in 0..a.kb {
                let g = a.g.add((b * INPUTS + f) * TB);
                for (k, x) in gf.iter_mut().enumerate() {
                    *x += *g.add(k);
                }
            }
            let fp = line(a.rows + f, c.decay, gf.as_mut_ptr());
            for b in 0..a.kb {
                let r = b * INPUTS + f;
                let wp = line(r, decay(r), a.g.add(r * TB));
                let mut w = [0.0f32; TB];
                for k in 0..TB {
                    w[k] = (wp[k] + fp[k]).clamp(-CLIP, CLIP);
                }
                put_wt::<V>(a.wt, a.half, wt_at(r), &w);
            }
        }
    }
    V::fence();
}

/// v2's AdamW expression, element by element (vectorised by LLVM; lane-wise
/// exact), then clears the gradient.
#[inline(always)]
unsafe fn adam_run(c: &AdamC, decay: f32, p: *mut f32, m: *mut f32, v: *mut f32, g: *mut f32, len: usize) {
    let (b1, b2, eps) = (0.9f32, 0.999f32, 1e-8f32);
    let p = std::slice::from_raw_parts_mut(p, len);
    let m = std::slice::from_raw_parts_mut(m, len);
    let v = std::slice::from_raw_parts_mut(v, len);
    let gr = std::slice::from_raw_parts_mut(g, len);
    for i in 0..len {
        let mut g = 0.0f32;
        g += gr[i];
        gr[i] = 0.0;
        g *= c.inv_batch;
        m[i] = b1 * m[i] + (1.0 - b1) * g;
        v[i] = b2 * v[i] + (1.0 - b2) * g * g;
        let upd = (m[i] / c.c1) / ((v[i] / c.c2).sqrt() + eps);
        let x = p[i] * decay - c.lr * upd;
        p[i] = x.clamp(-CLIP, CLIP);
    }
}

/// `adam_run` on one `TB`-float line of the FT; returns the new params.
/// `p`, `m`, `v` are written with non-temporal stores when 64-byte aligned:
/// AdamW streams ~3x the FT through memory, and on CPUs whose L3 is a
/// victim cache (AMD) this keeps those lines out of it, so the tile-major
/// weights and the gradient that the next batch reads stay in L3.
#[inline(always)]
unsafe fn adam_line<V: Simd>(c: &AdamC, decay: f32, p: *mut f32, m: *mut f32, v: *mut f32, g: *mut f32) -> [f32; TB] {
    let mut l = [[0.0f32; TB]; 3];
    for (k, src) in [p, m, v].into_iter().enumerate() {
        std::ptr::copy_nonoverlapping(src, l[k].as_mut_ptr(), TB);
    }
    let old = l;
    let [lp, lm, lv] = &mut l;
    adam_run(c, decay, lp.as_mut_ptr(), lm.as_mut_ptr(), lv.as_mut_ptr(), g, TB);
    // Rows no position can hit (m = v = 0, no decay) do not change: skip
    // the stores, memory writes are the limit (~31 GB/s on a 9600X).
    let same = |a: &[f32; TB], b: &[f32; TB]| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
    if (0..3).all(|k| same(&l[k], &old[k])) {
        return l[0];
    }
    for (k, dst) in [p, m, v].into_iter().enumerate() {
        if dst as usize % 64 == 0 {
            for i in (0..TB).step_by(V::W) {
                V::load(l[k].as_ptr().add(i)).stream(dst.add(i));
            }
        } else {
            std::ptr::copy_nonoverlapping(l[k].as_ptr(), dst, TB);
        }
    }
    l[0]
}

#[inline(always)]
unsafe fn adam_impl<V: Simd>(c: &AdamC, a: &AdamArgs) {
    adam_rows::<V>(c, a);
    V::fence();
}

#[inline(always)]
unsafe fn adam_rows<V: Simd>(c: &AdamC, a: &AdamArgs) {
    if a.flat > 0 {
        return adam_run(c, c.decay, a.p, a.m, a.v, a.g, a.flat);
    }
    // v2: rows that did not occur in the batch skip the decay (`* 1.0`).
    let row_decay = |r: usize| {
        if !a.active.is_null() && (*a.active.add(r)).load(Ordering::Relaxed) != a.gen {
            1.0
        } else {
            c.decay
        }
    };
    let wt_at = |r: usize, j: usize| (j / a.tf * a.rows + r) * a.tf + j % a.tf;
    if a.fl == 0 {
        for f in a.f0..a.f1 {
            let decay = row_decay(f);
            for t in 0..a.tiles {
                let i = f * a.h + t * TB;
                let w = adam_line::<V>(c, decay, a.p.add(i), a.m.add(i), a.v.add(i), a.g.add((t * a.rows + f) * TB));
                put_wt::<V>(a.wt, a.half, wt_at(f, t * TB), &w);
            }
        }
        return;
    }
    for f in a.f0..a.f1 {
        let mut decay = [0.0f32; 8];
        for (b, d) in decay[..a.kb].iter_mut().enumerate() {
            *d = row_decay(b * INPUTS + f);
        }
        for t in 0..a.tiles {
            // F first, from every bucket's gradient (bucket order, as v2),
            // before the W updates clear them.
            let mut gf = [0.0f32; TB];
            for b in 0..a.kb {
                let g = a.g.add((t * a.rows + b * INPUTS + f) * TB);
                for (k, x) in gf.iter_mut().enumerate() {
                    *x += *g.add(k);
                }
            }
            let fi = a.n + f * a.h + t * TB;
            let fp = adam_line::<V>(c, c.decay, a.p.add(fi), a.m.add(fi), a.v.add(fi), gf.as_mut_ptr());
            for (b, &d) in decay[..a.kb].iter().enumerate() {
                let r = b * INPUTS + f;
                let i = r * a.h + t * TB;
                let wp = adam_line::<V>(c, d, a.p.add(i), a.m.add(i), a.v.add(i), a.g.add((t * a.rows + r) * TB));
                let mut w = [0.0f32; TB];
                for k in 0..TB {
                    w[k] = (wp[k] + fp[k]).clamp(-CLIP, CLIP);
                }
                put_wt::<V>(a.wt, a.half, wt_at(r, t * TB), &w);
            }
        }
    }
}

// ---------------------------------------------------------------- dispatch

macro_rules! entry {
    ($name:ident, $feat:literal, $v:ty) => {
        #[allow(dead_code)]
        mod $name {
            use super::*;
            #[target_feature(enable = $feat)]
            pub unsafe fn acc(a: &AccArgs) {
                acc_impl::<$v>(a)
            }
            #[target_feature(enable = $feat)]
            pub unsafe fn out(a: &OutArgs, exact: bool) {
                if exact {
                    out_impl::<$v, true>(a)
                } else {
                    out_impl::<$v, false>(a)
                }
            }
            #[target_feature(enable = $feat)]
            pub unsafe fn bwd(a: &BwdArgs) {
                bwd_impl::<$v>(a)
            }
            #[target_feature(enable = $feat)]
            pub unsafe fn adam(c: &AdamC, a: &AdamArgs) {
                adam_impl::<$v>(c, a)
            }
            #[target_feature(enable = $feat)]
            pub unsafe fn tile_adam(c: &AdamC, a: &TileAdamArgs) {
                super::tile_adam::<$v>(c, a)
            }
        }
    };
}

mod portable {
    use super::*;
    pub unsafe fn acc(a: &AccArgs) {
        acc_impl::<Portable>(a)
    }
    pub unsafe fn out(a: &OutArgs, exact: bool) {
        if exact {
            out_impl::<Portable, true>(a)
        } else {
            out_impl::<Portable, false>(a)
        }
    }
    pub unsafe fn bwd(a: &BwdArgs) {
        bwd_impl::<Portable>(a)
    }
    pub unsafe fn adam(c: &AdamC, a: &AdamArgs) {
        adam_impl::<Portable>(c, a)
    }
    pub unsafe fn tile_adam(c: &AdamC, a: &TileAdamArgs) {
        super::tile_adam::<Portable>(c, a)
    }
}

#[cfg(target_arch = "x86_64")]
use crate::simd::{Avx2, Avx512};
#[cfg(target_arch = "x86_64")]
entry!(avx2, "avx2,fma,f16c", Avx2);
#[cfg(target_arch = "x86_64")]
entry!(avx512, "avx512f,avx512bw,avx512vl,avx2,fma", Avx512);
#[cfg(target_arch = "aarch64")]
use crate::simd::Neon;
#[cfg(target_arch = "aarch64")]
entry!(neon, "neon", Neon);

unsafe fn acc_dispatch(isa: Isa, a: &AccArgs) {
    match isa {
        Isa::Portable => portable::acc(a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx2 => avx2::acc(a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx512 => avx512::acc(a),
        #[cfg(target_arch = "aarch64")]
        Isa::Neon => neon::acc(a),
    }
}

unsafe fn out_dispatch(isa: Isa, exact: bool, a: &OutArgs) {
    match isa {
        Isa::Portable => portable::out(a, exact),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx2 => avx2::out(a, exact),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx512 => avx512::out(a, exact),
        #[cfg(target_arch = "aarch64")]
        Isa::Neon => neon::out(a, exact),
    }
}

unsafe fn bwd_dispatch(isa: Isa, a: &BwdArgs) {
    match isa {
        Isa::Portable => portable::bwd(a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx2 => avx2::bwd(a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx512 => avx512::bwd(a),
        #[cfg(target_arch = "aarch64")]
        Isa::Neon => neon::bwd(a),
    }
}

unsafe fn adam_dispatch(isa: Isa, c: &AdamC, a: &AdamArgs) {
    match isa {
        Isa::Portable => portable::adam(c, a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx2 => avx2::adam(c, a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx512 => avx512::adam(c, a),
        #[cfg(target_arch = "aarch64")]
        Isa::Neon => neon::adam(c, a),
    }
}

unsafe fn tile_adam_dispatch(isa: Isa, c: &AdamC, a: &TileAdamArgs) {
    match isa {
        Isa::Portable => portable::tile_adam(c, a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx2 => avx2::tile_adam(c, a),
        #[cfg(target_arch = "x86_64")]
        Isa::Avx512 => avx512::tile_adam(c, a),
        #[cfg(target_arch = "aarch64")]
        Isa::Neon => neon::tile_adam(c, a),
    }
}
