//! CUDA backend for `tools/nnue-trainer`: the same command line, data feed,
//! RNG streams, init, validation, export and checkpoints (it is the CPU
//! trainer's `cli` with a GPU `Backend`); forward, backward and AdamW run
//! on the GPU (`src/kernels.cu`). Deterministic (fixed summation orders),
//! but in a different order from the CPU kernels, so nets match the CPU
//! trainer's closely, not bit for bit. Decode and the king-bucket sort run
//! on the CPU pool (`--threads`). Std only: the driver API is called
//! through the small FFI below.

use nnue_trainer::batch::{par_units, BatchTrainer, Pool};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
mod shared;
use nnue_trainer::{decode, pairs, rel, threats_on, Adam, Backend, BackendCfg, KingLayout, Rec, Shape, CLIP, H1, HS, INPUTS, MAX_THREATS, THREAT_FEATURES};
use std::ffi::{c_void, CStr, CString};
use std::sync::atomic::{AtomicU8, Ordering};

// ---------------------------------------------------------------- driver FFI

type CuResult = i32;
type CuDevice = i32;
type CuPtr = u64;
/// CUDA's limit on a grid's size in y.
const MAX_GRID: usize = 65_535;
type Handle = *mut c_void;

#[link(name = "cuda")]
extern "C" {
    fn cuInit(flags: u32) -> CuResult;
    fn cuDeviceGet(dev: *mut CuDevice, ordinal: i32) -> CuResult;
    fn cuDeviceGetName(name: *mut i8, len: i32, dev: CuDevice) -> CuResult;
    fn cuCtxCreate_v2(ctx: *mut Handle, flags: u32, dev: CuDevice) -> CuResult;
    fn cuModuleLoadData(module: *mut Handle, image: *const c_void) -> CuResult;
    fn cuModuleGetFunction(f: *mut Handle, module: Handle, name: *const i8) -> CuResult;
    fn cuMemAlloc_v2(p: *mut CuPtr, bytes: usize) -> CuResult;
    fn cuMemsetD8_v2(p: CuPtr, v: u8, n: usize) -> CuResult;
    fn cuMemsetD8Async(p: CuPtr, v: u8, n: usize, stream: Handle) -> CuResult;
    fn cuMemcpyHtoD_v2(dst: CuPtr, src: *const c_void, bytes: usize) -> CuResult;
    fn cuMemcpyDtoH_v2(dst: *mut c_void, src: CuPtr, bytes: usize) -> CuResult;
    #[allow(clippy::too_many_arguments)]
    fn cuLaunchKernel(
        f: Handle,
        gx: u32,
        gy: u32,
        gz: u32,
        bx: u32,
        by: u32,
        bz: u32,
        shmem: u32,
        stream: Handle,
        params: *mut *mut c_void,
        extra: *mut *mut c_void,
    ) -> CuResult;
    fn cuStreamCreate(stream: *mut Handle, flags: u32) -> CuResult;
    fn cuStreamCreateWithPriority(stream: *mut Handle, flags: u32, priority: i32) -> CuResult;
    fn cuStreamSynchronize(stream: Handle) -> CuResult;
    fn cuMemcpyHtoDAsync_v2(dst: CuPtr, src: *const c_void, bytes: usize, stream: Handle) -> CuResult;
    fn cuMemcpyDtoHAsync_v2(dst: *mut c_void, src: CuPtr, bytes: usize, stream: Handle) -> CuResult;
    fn cuMemAllocHost_v2(p: *mut *mut c_void, bytes: usize) -> CuResult;
    fn cuEventCreate(ev: *mut Handle, flags: u32) -> CuResult;
    fn cuEventRecord(ev: Handle, stream: Handle) -> CuResult;
    fn cuEventSynchronize(ev: Handle) -> CuResult;
    fn cuStreamWaitEvent(stream: Handle, ev: Handle, flags: u32) -> CuResult;
    fn cuGetErrorString(e: CuResult, s: *mut *const i8) -> CuResult;
    fn cuEventElapsedTime(ms: *mut f32, start: Handle, end: Handle) -> CuResult;
}

/// `NNUE_CUDA_PROF=1`: timing events between the kernels of every batch;
/// per-stage averages printed at every `flush` (epoch end).
struct Prof {
    /// Per slot: events recorded on the compute stream before each stage.
    ev: Vec<Vec<Handle>>,
    names: Vec<&'static str>,
    ms: Vec<f64>,
    host_ms: f64,
    wait_ms: f64,
    n: u64,
    /// Wall clock of the first and the last batch collected (steady-state
    /// wall time per batch, without the loader fill or epoch-end work).
    first: Option<std::time::Instant>,
    last: Option<std::time::Instant>,
}

impl Prof {
    const STAGES: [&'static str; 14] = [
        "catchup", "quant_w1", "forward", "head_forward", "plan_csr", "backward_ft", "backward_rest", "reduce_rest", "head_w1", "head_small", "reduce_head", "adam_ft", "adam_flat", "loss copy",
    ];
    fn new(slots: usize) -> Self {
        let mk = |_| {
            (0..=Self::STAGES.len())
                .map(|_| {
                    let mut e = std::ptr::null_mut();
                    ck(unsafe { cuEventCreate(&mut e, 0) }, "event");
                    e
                })
                .collect::<Vec<_>>()
        };
        Prof { ev: (0..slots).map(mk).collect(), names: Self::STAGES.to_vec(), ms: vec![0.0; Self::STAGES.len()], host_ms: 0.0, wait_ms: 0.0, n: 0, first: None, last: None }
    }
    fn mark(&self, slot: usize, i: usize, st: Handle) {
        ck(unsafe { cuEventRecord(self.ev[slot][i], st) }, "event record");
    }
    /// After slot's batch finished.
    fn collect(&mut self, slot: usize) {
        for i in 0..self.names.len() {
            let mut t = 0.0f32;
            ck(unsafe { cuEventElapsedTime(&mut t, self.ev[slot][i], self.ev[slot][i + 1]) }, "elapsed");
            self.ms[i] += t as f64;
        }
        self.n += 1;
        let now = std::time::Instant::now();
        self.first.get_or_insert(now);
        self.last = Some(now);
    }
    fn report(&mut self) {
        if self.n == 0 {
            return;
        }
        let n = self.n as f64;
        let tot: f64 = self.ms.iter().sum::<f64>() / n;
        let mut line = format!("prof {} batches: gpu {tot:.3} ms/batch =", self.n);
        for (name, ms) in self.names.iter().zip(&self.ms) {
            line += &format!(" {name} {:.3}", ms / n);
        }
        line += &format!("; host prep {:.3} ms, host wait {:.3} ms", self.host_ms / n, self.wait_ms / n);
        if let (Some(a), Some(b)) = (self.first, self.last) {
            if self.n > 1 {
                let w = (b - a).as_secs_f64() * 1e3 / (self.n - 1) as f64;
                line += &format!("; wall {w:.3} ms/batch");
            }
        }
        eprintln!("{line}");
        self.ms.iter_mut().for_each(|x| *x = 0.0);
        (self.host_ms, self.wait_ms, self.n) = (0.0, 0.0, 0);
        (self.first, self.last) = (None, None);
    }
}

fn ck(r: CuResult, what: &str) {
    if r != 0 {
        let mut s: *const i8 = std::ptr::null();
        unsafe { cuGetErrorString(r, &mut s) };
        let msg = if s.is_null() { String::new() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned() };
        panic!("CUDA {what}: error {r} {msg}");
    }
}

/// FNV-1a of `v`'s bytes, added to `h`.
fn eat<T: Copy>(h: &mut u64, v: &[T]) {
    // SAFETY: plain integers and floats, no padding.
    for &b in unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) } {
        *h = (*h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
}

/// `NNUE_CUDA_HOSTONLY=1`: everything the host does for a batch, and nothing on
/// the card: no context, no kernels, no uploads, no waits. A measurement of how
/// fast batches can be prepared; the net it writes is the one it started from.
fn host_only() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("NNUE_CUDA_HOSTONLY").is_ok_and(|v| v == "1"))
}

/// Host time by part of a batch (`NNUE_CUDA_HOSTONLY`, `NNUE_CUDA_PROF`).
/// `pool` parts run on the --threads workers, the others on the main thread
/// alone. The first `WARM` batches are left out.
#[derive(Default)]
struct HostTime {
    ms: [f64; NPARTS],
    /// Between the end of one step and the start of the next: the wait for the loader.
    between: f64,
    /// From the start of the first counted step to the end of the last.
    first: Option<std::time::Instant>,
    last: Option<std::time::Instant>,
    mark: Option<std::time::Instant>,
    batches: u64,
    counted: u64,
    positions: u64,
}

const WARM: u64 = 20;
const NPARTS: usize = 5;
const PARTS: [&str; NPARTS] = ["decode + relations (pool)", "relation plan (pool)", "shared-row groups (serial)", "threat lists (serial)", "sample lists, sort, work items, lazy rows (pool, 3 jobs)"];

impl HostTime {
    fn start(&mut self) {
        let now = std::time::Instant::now();
        self.batches += 1;
        if self.batches > WARM {
            self.first.get_or_insert(now);
            if let Some(l) = self.last {
                self.between += (now - l).as_secs_f64() * 1e3;
            }
        }
        self.mark = Some(now);
    }
    fn part(&mut self, i: usize) {
        let now = std::time::Instant::now();
        if self.batches > WARM {
            self.ms[i] += (now - self.mark.unwrap()).as_secs_f64() * 1e3;
        }
        self.mark = Some(now);
    }
    fn end(&mut self, n: usize) {
        if self.batches > WARM {
            self.counted += 1;
            self.positions += n as u64;
            self.last = Some(std::time::Instant::now());
        }
    }
    fn report(&self) {
        let (Some(a), Some(b)) = (self.first, self.last) else { return };
        let (k, wall) = (self.counted as f64, (b - a).as_secs_f64() * 1e3);
        println!("host: {} batches, {:.3} ms each, {:.2}M pos/s", self.counted, wall / k, self.positions as f64 / wall / 1e3);
        for (name, ms) in PARTS.iter().zip(self.ms) {
            println!("host:   {:6.3} ms  {name}", ms / k);
        }
        println!("host:   {:6.3} ms  rest of the step (launch calls, waits for the card)", (wall - self.between - self.ms.iter().sum::<f64>()) / k);
        println!("host:   {:6.3} ms  between steps (waiting for the loader)", self.between / k);
    }
}

/// A device buffer of `n` elements of `T`.
struct DBuf<T> {
    ptr: CuPtr,
    n: usize,
    _t: std::marker::PhantomData<T>,
}

impl<T: Copy> DBuf<T> {
    fn new(n: usize) -> Self {
        let mut ptr = 0;
        let bytes = (n * std::mem::size_of::<T>()).max(16);
        if host_only() {
            return DBuf { ptr, n, _t: std::marker::PhantomData };
        }
        ck(unsafe { cuMemAlloc_v2(&mut ptr, bytes) }, "alloc");
        ck(unsafe { cuMemsetD8_v2(ptr, 0, bytes) }, "memset");
        DBuf { ptr, n, _t: std::marker::PhantomData }
    }
    fn up(&self, src: &[T]) {
        assert!(src.len() <= self.n);
        if host_only() {
            return;
        }
        ck(unsafe { cuMemcpyHtoD_v2(self.ptr, src.as_ptr() as *const c_void, std::mem::size_of_val(src)) }, "upload");
    }
    fn down_at(&self, off: usize, dst: &mut [T]) {
        assert!(off + dst.len() <= self.n);
        assert!(!host_only(), "NNUE_CUDA_HOSTONLY: nothing to download");
        let at = self.ptr + (off * std::mem::size_of::<T>()) as u64;
        ck(unsafe { cuMemcpyDtoH_v2(dst.as_mut_ptr() as *mut c_void, at, std::mem::size_of_val(dst)) }, "download");
    }
}

impl<T: Copy> DBuf<T> {
    /// Async upload from pinned memory on `stream`.
    fn up_async(&self, src: &HBuf<T>, n: usize, stream: Handle) {
        assert!(n <= self.n && n <= src.n);
        if host_only() {
            return;
        }
        let bytes = n * std::mem::size_of::<T>();
        ck(unsafe { cuMemcpyHtoDAsync_v2(self.ptr, src.ptr as *const c_void, bytes, stream) }, "async upload");
    }
}

/// Pinned (page-locked) host buffer for async copies.
struct HBuf<T> {
    ptr: *mut T,
    n: usize,
}

impl<T: Copy> HBuf<T> {
    fn new(n: usize) -> Self {
        let mut p = std::ptr::null_mut();
        if host_only() {
            // Ordinary memory, zeroed, aligned for every T used here, never freed.
            let words = (n * std::mem::size_of::<T>()).div_ceil(8).max(2);
            return HBuf { ptr: Box::leak(vec![0u64; words].into_boxed_slice()).as_mut_ptr() as *mut T, n };
        }
        ck(unsafe { cuMemAllocHost_v2(&mut p, (n * std::mem::size_of::<T>()).max(16)) }, "pinned alloc");
        HBuf { ptr: p as *mut T, n }
    }
    fn slice(&mut self) -> &mut [T] {
        // SAFETY: allocated for n elements; pinned memory is zero-initialised
        // by nobody, so callers write before they read.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.n) }
    }
}

/// One batch's inputs: pinned host staging and the device copies. One more of
/// these than `ahead` take turns, so batch k is prepared while k-1 (and, with
/// `ahead` 2, k-2) is on the card.
struct Slot {
    hs: HBuf<GSample>,
    horder: HBuf<u32>,
    hpairs: HBuf<u32>,
    hitems: HBuf<Item>,
    hilo: HBuf<i32>,
    hrs: HBuf<i32>,
    hrb: HBuf<i32>,
    /// --head: per (output bucket, chunk) sample indices, in sample order.
    hbidx: HBuf<u32>,
    hbcnt: HBuf<u32>,
    /// Pairwise heads: samples by output bucket and head_forward_g's groups.
    hhord: HBuf<u32>,
    hgrp: HBuf<u32>,
    hact: HBuf<u8>,
    /// Lazy AdamW: (row, last update) pairs for adam_catchup.
    hcu: HBuf<u32>,
    /// --threats: per sample its threat features (MAX_THREATS slots) and
    /// count; per feature its samples (CSR: offsets, sample list).
    hthr: HBuf<u16>,
    hthrn: HBuf<u8>,
    htoff: HBuf<u32>,
    htl: HBuf<u32>,
    thr: DBuf<u16>,
    thrn: DBuf<u8>,
    toff: DBuf<u32>,
    tl: DBuf<u32>,
    /// --rel: `RelSlot`.
    rel: Option<RelSlot>,
    hloss: HBuf<f32>,
    ss: DBuf<GSample>,
    order: DBuf<u32>,
    pairs: DBuf<u32>,
    items: DBuf<Item>,
    ilo: DBuf<i32>,
    /// Ranges: first pair (and one past the last), king bucket.
    rs: DBuf<i32>,
    rb: DBuf<i32>,
    bidx: DBuf<u32>,
    bcnt: DBuf<u32>,
    hord: DBuf<u32>,
    grp: DBuf<u32>,
    active: DBuf<u8>,
    cu: DBuf<u32>,
    loss: DBuf<f32>,
    /// Recorded on the compute stream after this slot's batch (and its loss
    /// download), and on the copy stream after its inputs are uploaded.
    done: Handle,
    copied: Handle,
}

impl Slot {
    fn new(b: usize, max_items: usize, max_ranges: usize, kb: usize, buckets: usize, rows: usize, hch: usize, thr: bool, rel: bool) -> Self {
        let tb = if thr { b } else { 0 };
        let chunks = b.div_ceil(CH);
        let (mut done, mut copied) = (std::ptr::null_mut(), std::ptr::null_mut());
        // CU_EVENT_DISABLE_TIMING (2): cheaper events.
        if !host_only() {
            ck(unsafe { cuEventCreate(&mut done, 2) }, "event");
            ck(unsafe { cuEventCreate(&mut copied, 2) }, "event");
        }
        Slot {
            hs: HBuf::new(b),
            horder: HBuf::new(b),
            hpairs: HBuf::new(2 * b),
            hitems: HBuf::new(max_items),
            hilo: HBuf::new(kb + 1),
            hrs: HBuf::new(max_ranges + 1),
            hrb: HBuf::new(max_ranges),
            hbidx: HBuf::new(buckets * b.div_ceil(hch) * hch),
            hbcnt: HBuf::new(buckets * chunks),
            hhord: HBuf::new(b),
            hgrp: HBuf::new(b / HG + buckets + 1),
            hact: HBuf::new(rows),
            hcu: HBuf::new(2 * rows),
            hthr: HBuf::new(tb * MAX_THREATS),
            hthrn: HBuf::new(tb),
            htoff: HBuf::new(if thr { THREAT_FEATURES + 1 } else { 0 }),
            htl: HBuf::new(tb * MAX_THREATS),
            thr: DBuf::new(tb * MAX_THREATS),
            thrn: DBuf::new(tb),
            toff: DBuf::new(if thr { THREAT_FEATURES + 1 } else { 0 }),
            tl: DBuf::new(tb * MAX_THREATS),
            rel: rel.then(|| RelSlot::new(b)),
            hloss: HBuf::new(b),
            ss: DBuf::new(b),
            order: DBuf::new(b),
            pairs: DBuf::new(2 * b),
            items: DBuf::new(max_items),
            ilo: DBuf::new(kb + 1),
            rs: DBuf::new(max_ranges + 1),
            rb: DBuf::new(max_ranges),
            bidx: DBuf::new(buckets * b.div_ceil(hch) * hch),
            bcnt: DBuf::new(buckets * chunks),
            hord: DBuf::new(b),
            grp: DBuf::new(b / HG + buckets + 1),
            active: DBuf::new(rows),
            cu: DBuf::new(2 * rows),
            loss: DBuf::new(b),
            done,
            copied,
        }
    }
}

/// Kernel argument (passed by address to cuLaunchKernel).
enum Arg {
    P(CuPtr),
    I(i32),
    F(f32),
    C(AdamC),
}

fn launch(f: Handle, grid: (u32, u32), block: u32, stream: Handle, args: &[Arg]) {
    launch_sh(f, grid, block, 0, stream, args)
}

/// `launch` with `shmem` bytes of dynamic shared memory.
fn launch_sh(f: Handle, grid: (u32, u32), block: u32, shmem: u32, stream: Handle, args: &[Arg]) {
    let mut vals: Vec<*mut c_void> = args
        .iter()
        .map(|a| match a {
            Arg::P(p) => p as *const CuPtr as *mut c_void,
            Arg::I(i) => i as *const i32 as *mut c_void,
            Arg::F(x) => x as *const f32 as *mut c_void,
            Arg::C(c) => c as *const AdamC as *mut c_void,
        })
        .collect();
    let r = unsafe { cuLaunchKernel(f, grid.0, grid.1, 1, block, 1, 1, shmem, stream, vals.as_mut_ptr(), std::ptr::null_mut()) };
    ck(r, "launch");
}

// ---------------------------------------------------------------- GPU-side types (kernels.cu)

#[repr(C)]
#[derive(Clone, Copy)]
struct GSample {
    f: [[u16; 32]; 2],
    n: u8,
    bucket: u8,
    pad: u16,
    target: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Item {
    bucket: i32,
    start: i32,
    end: i32,
    /// Index of the item's first range of `R` pairs.
    range: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AdamC {
    c1: f32,
    c2: f32,
    lr: f32,
    decay: f32,
    inv_batch: f32,
    /// `--ft-clip` (kernels.cu `AdamC`).
    ftc: f32,
    /// `--ft-step` in weight units (kernels.cu `ft_fq`).
    fts: f32,
}

/// head_forward block size (kernels.cu `HT`).
const HT: u32 = 256;
/// Samples per head_forward_g block (kernels.cu `HG`).
const HG: usize = 4;
/// Pairs per FT-backward work item (one king bucket each).
const WI: usize = 2048;
/// Pairs per incidence-list range (kernels.cu `R`).
const R: usize = 256;
/// Words per range of the incidence lists (kernels.cu `CSRW`).
const CSRW: usize = INPUTS + R * 32 / 4;
/// Samples per output-layer gradient chunk (kernels.cu `CH`).
const CH: usize = 256;

struct Kernels {
    forward: Handle,
    forward_half: Handle,
    forward2: Handle,
    forward2_half: Handle,
    to_half: Handle,
    quant_w1: Handle,
    head_forward: Handle,
    head_forward_g: Handle,
    backward_ft: Handle,
    plan_csr: Handle,
    backward_rest: Handle,
    reduce_rest: Handle,
    adam_flat: Handle,
    adam_ft: Handle,
    adam_ft_s: Handle,
    adam_ft_r: Handle,
    adam_catchup: Handle,
    backward_head_w1: Handle,
    backward_head_small: Handle,
    reduce_head: Handle,
    backward_threats: Handle,
    rel_forward: Handle,
    rel_backward: Handle,
    rel_backward_t: Handle,
    rel_forward_t: Handle,
    rel_adam: Handle,
    rel_catchup: Handle,
    rel_reduce: Handle,
}

struct GpuTrainer {
    sh: Shape,
    fl: usize,
    wd_active: bool,
    device: String,
    k: Kernels,
    live: bool,
    // Params and Adam moments: FT rows (W), factoriser F, rest.
    pw: DBuf<f32>,
    mw: DBuf<f32>,
    vw: DBuf<f32>,
    pf: DBuf<f32>,
    mf: DBuf<f32>,
    vf: DBuf<f32>,
    pr: DBuf<f32>,
    mr: DBuf<f32>,
    vr: DBuf<f32>,
    gr: DBuf<f32>,
    /// Merged FT rows read by the forward (f32, or fp16 in `wth` with --half).
    wt: DBuf<f32>,
    wth: DBuf<u16>,
    half: bool,
    part: DBuf<f32>,
    prest: DBuf<f32>,
    acc: DBuf<f32>,
    gout: DBuf<f32>,
    /// `--head`: per-sample head scratch (z1, z2, dz1, dz2; `HS` floats) and
    /// the per-chunk head gradient partials `[chunk][bucket][head_len]`.
    hsc: DBuf<f32>,
    /// `--head`: dacc[j * 2H + cc] cached once per batch, so both backward
    /// kernels can read the head term instead of recomputing it per lane.
    dacc: DBuf<f32>,
    /// `--head`: the head inputs (pw_in / sq01) per sample, written by
    /// head_forward for backward_head_w1.
    hin: DBuf<f32>,
    /// Pairwise heads (head_forward_g): the head inputs as bytes, pw_in * PW_QX.
    hin8: DBuf<u8>,
    /// Pairwise heads with H % 512 == 0: head_forward_g (groups of HG
    /// samples of one output bucket); `NNUE_CUDA_NO_HG=1` keeps head_forward.
    grouped: bool,
    /// Samples per head-gradient chunk: NNUE_CUDA_HEAD_CH (a multiple of
    /// CH; default CH). Larger = fewer W1 partials to write and sum, but a
    /// different fp32 summation order (not byte-identical to the default).
    hch: usize,
    /// Grouped heads: head_forward_g in run mode (a block per output bucket
    /// and chunk, which also sums the output-weight gradient terms);
    /// `NNUE_CUDA_NO_HR=1` keeps groups of HG across chunks.
    runs: bool,
    /// Pairwise heads: W1 as int8 (q_w1 * 64), natural and lane-major
    /// (quant_w1, every batch).
    qw: DBuf<u8>,
    /// Dense head: the same two copies of W1 in f32.
    wf: DBuf<f32>,
    phead: DBuf<f32>,
    slots: Vec<Slot>,
    /// Per range of R pairs: its (pair, feature) incidences by feature (plan_csr).
    csr: DBuf<u32>,
    slot: usize,
    /// The batches launched whose loss `step` has not returned yet, oldest
    /// first: (slot, positions). At most `ahead` between two steps.
    pending: std::collections::VecDeque<(usize, usize)>,
    /// `NNUE_CUDA_AHEAD` (1 to 4, default 1): batches queued on the card when
    /// `step` returns. More absorb a slow preparation now and then; the same
    /// work in the same order either way.
    ahead: usize,
    stream: Handle,
    /// Uploads run here, overlapping the previous batch's kernels.
    copy: Handle,
    /// The output-layer and head gradient kernels run here, next to
    /// backward_ft (shared-memory bound) on `stream`; fork / join events.
    /// `NNUE_CUDA_NO_S2=1`: everything on `stream`.
    side: Option<(Handle, Handle, Handle)>,
    /// `--wd-active-only` row flags set by the decode.
    act: Vec<AtomicU8>,
    prof: Option<Prof>,
    time: HostTime,
    digest: u64,
    /// Lazy FT AdamW (exact, kernels.cu `adam_catchup`), on with the
    /// active-row flags; `NNUE_CUDA_NO_LAZY=1` keeps the dense update.
    lazy: bool,
    /// Lazy: per FT row, the last step it was updated at (host side); the
    /// AdamW constants of the last `LAZY_CAP` steps (device) and of the last
    /// step; the step of the last full catch-up; a full catch-up's row list.
    last: Vec<u64>,
    hist: DBuf<AdamC>,
    prev_c: AdamC,
    last_full: u64,
    cu_full: DBuf<u32>,
    /// --threats: W_t's offset in `rest` (after the heads; nnue_trainer
    /// layout: THREAT_FEATURES x H1, feature-major), None = off.
    thr: Option<usize>,
    /// --rel: the relation rows and their training state, apart from `rest`.
    rel: Option<RelState>,
}

/// Lazy AdamW: steps of constants kept (kernels.cu `hist`); every row is
/// caught up at least once per LAZY_CAP - 8 steps (`NNUE_CUDA_LAZY_CAP`: other sizes, for tests).
const LAZY_CAP: usize = 4096;

unsafe impl Send for GpuTrainer {}
unsafe impl Send for Slot {}

impl GpuTrainer {
    fn new(cfg: &BackendCfg) -> Self {
        let sh = cfg.sh;
        assert!(sh.h % 64 == 0 && sh.h <= 2048, "nnue-trainer-cuda: --hidden must be a multiple of 64, at most 2048");
        assert!(sh.buckets <= 8 && sh.kb <= 64, "nnue-trainer-cuda: at most 8 output buckets, 64 king buckets");
        assert!(sh.hd <= 3, "nnue-trainer-cuda: unknown head");
        if sh.hd > 0 {
            eprintln!("nnue-trainer-cuda: --head is UNTESTED ON CUDA; validate against the CPU trainer first (README)");
        }
        let (h, rows, b) = (sh.h, sh.kb * INPUTS, cfg.batch);
        let nrest = sh.rel_off() - sh.ft_b();
        let nrel = sh.rel_len();
        let thr = threats_on().then(|| {
            assert!(sh.hd >= 2, "nnue-trainer-cuda: --threats needs a pairwise head (--head pairwise)");
            let off = sh.threat_off() - sh.ft_b();
            assert_eq!(off, sh.head_off() - sh.ft_b() + sh.buckets * sh.head_len(), "nnue-trainer-cuda: --threats: W_t is expected right after the heads");
            assert_eq!(off + sh.threat_len(), nrest, "nnue-trainer-cuda: --threats: W_t is expected at the end of the net params");
            assert_eq!(sh.threat_len(), THREAT_FEATURES * H1);
            off
        });
        let (mut device, mut module) = (String::from("host only"), std::ptr::null_mut());
        if !host_only() {
            ck(unsafe { cuInit(0) }, "init");
            let mut dev = 0;
            ck(unsafe { cuDeviceGet(&mut dev, 0) }, "device");
            let mut name = [0i8; 256];
            ck(unsafe { cuDeviceGetName(name.as_mut_ptr(), 256, dev) }, "device name");
            device = unsafe { CStr::from_ptr(name.as_ptr()) }.to_string_lossy().into_owned();
            // How the main thread waits for the card. The default (0, AUTO) spins
            // while there are fewer contexts than logical processors: a wait then
            // looks like a busy core. Same results either way.
            let flags = match std::env::var("NNUE_CUDA_SCHED").as_deref() {
                Err(_) | Ok("auto") => 0,
                Ok("spin") => 1,
                Ok("yield") => 2,
                Ok("block") => 4,
                Ok(x) => panic!("NNUE_CUDA_SCHED: auto, spin, yield or block, not {x}"),
            };
            let mut ctx = std::ptr::null_mut();
            ck(unsafe { cuCtxCreate_v2(&mut ctx, flags, dev) }, "context");
            let ptx = CString::new(include_str!(concat!(env!("OUT_DIR"), "/kernels.ptx"))).unwrap();
            ck(unsafe { cuModuleLoadData(&mut module, ptx.as_ptr() as *const c_void) }, "load PTX");
        }
        let get = |n: &str| {
            let mut f = std::ptr::null_mut();
            if !host_only() {
                let c = CString::new(n).unwrap();
                ck(unsafe { cuModuleGetFunction(&mut f, module, c.as_ptr()) }, n);
            }
            f
        };
        let k = Kernels {
            forward: get("forward"),
            forward_half: get("forward_half"),
            forward2: get("forward2"),
            forward2_half: get("forward2_half"),
            to_half: get("to_half"),
            quant_w1: get("quant_w1"),
            head_forward: get("head_forward"),
            head_forward_g: get("head_forward_g"),
            backward_ft: get("backward_ft"),
            plan_csr: get("plan_csr"),
            backward_rest: get("backward_rest"),
            reduce_rest: get("reduce_rest"),
            adam_flat: get("adam_flat"),
            adam_ft: get("adam_ft"),
            adam_ft_s: get("adam_ft_s"),
            adam_ft_r: get("adam_ft_r"),
            adam_catchup: get("adam_catchup"),
            backward_head_w1: get("backward_head_w1"),
            backward_head_small: get("backward_head_small"),
            reduce_head: get("reduce_head"),
            backward_threats: get("backward_threats"),
            rel_forward: get("rel_forward"),
            rel_backward: get("rel_backward"),
            rel_backward_t: get("rel_backward_t"),
            rel_forward_t: get("rel_forward_t"),
            rel_adam: get("rel_adam"),
            rel_catchup: get("rel_catchup"),
            rel_reduce: get("rel_reduce"),
        };
        let max_items = (2 * b).div_ceil(WI) + sh.kb;
        let max_ranges = (2 * b).div_ceil(R) + max_items;
        let chunks = b.div_ceil(CH);
        let prest_stride = sh.buckets * 2 * h + 2 * h + sh.buckets;
        let nf = INPUTS * h;
        let grouped = sh.hd >= 2 && h % 512 == 0 && std::env::var_os("NNUE_CUDA_NO_HG").is_none();
        let hch = std::env::var("NNUE_CUDA_HEAD_CH").ok().and_then(|v| v.parse().ok()).unwrap_or(CH);
        assert!(hch >= CH && hch % CH == 0, "NNUE_CUDA_HEAD_CH must be a multiple of {CH}");
        if hch != CH && sh.hd > 0 {
            eprintln!("nnue-trainer-cuda: head gradient chunks of {hch} samples (NNUE_CUDA_HEAD_CH; not byte-identical to {CH})");
        }
        // With `--ft-clip` and the factoriser, a skipped W row is projected
        // (W = clamp(W + F) - F) at its catch-up, against the F of that
        // step, not at every step as in the dense update: both keep every
        // exported weight in the box, but lazy is no longer bit-equal to
        // dense then (`NNUE_CUDA_NO_LAZY=1` gives the CPU trainer's order).
        let lazy = cfg.wd_active && std::env::var_os("NNUE_CUDA_NO_LAZY").is_none();
        let (mut stream, mut copy) = (std::ptr::null_mut(), std::ptr::null_mut());
        // CU_STREAM_NON_BLOCKING (1): no implicit sync with the null stream.
        if !host_only() {
            ck(unsafe { cuStreamCreate(&mut stream, 1) }, "stream");
            ck(unsafe { cuStreamCreate(&mut copy, 1) }, "stream");
        }
        let side = (!host_only() && std::env::var_os("NNUE_CUDA_NO_S2").is_none()).then(|| {
            // Higher priority (-1) for the side stream: measured 0.05 ms/batch better than 0.
            let prio = std::env::var("NNUE_CUDA_S2PRIO").ok().and_then(|v| v.parse().ok()).unwrap_or(-1);
            let (mut s2, mut fork, mut join) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            ck(unsafe { cuStreamCreateWithPriority(&mut s2, 1, prio) }, "stream");
            ck(unsafe { cuEventCreate(&mut fork, 2) }, "event");
            ck(unsafe { cuEventCreate(&mut join, 2) }, "event");
            (s2, fork, join)
        });
        let ahead: usize = std::env::var("NNUE_CUDA_AHEAD").ok().map_or(1, |v| v.parse().ok().filter(|a| (1..=4).contains(a)).expect("NNUE_CUDA_AHEAD: 1 to 4"));
        GpuTrainer {
            sh,
            fl: cfg.fl,
            wd_active: cfg.wd_active,
            device,
            k,
            live: false,
            pw: DBuf::new(rows * h),
            mw: DBuf::new(rows * h),
            vw: DBuf::new(rows * h),
            pf: DBuf::new(if cfg.fl > 0 { nf } else { 0 }),
            mf: DBuf::new(if cfg.fl > 0 { nf } else { 0 }),
            vf: DBuf::new(if cfg.fl > 0 { nf } else { 0 }),
            pr: DBuf::new(nrest),
            mr: DBuf::new(nrest),
            vr: DBuf::new(nrest),
            gr: DBuf::new(nrest),
            wt: DBuf::new(rows * h),
            wth: DBuf::new(if cfg.half { rows * h } else { 0 }),
            half: cfg.half,
            part: DBuf::new(max_items * nf),
            prest: DBuf::new(chunks * prest_stride),
            acc: DBuf::new(b * 2 * h),
            gout: DBuf::new(b),
            hsc: DBuf::new(if sh.hd > 0 { b * HS } else { 0 }),
            dacc: DBuf::new(b * 2 * h),
            hin: DBuf::new(if sh.hd > 0 && !grouped { b * sh.head_in() } else { 0 }),
            hin8: DBuf::new(if grouped { b * sh.head_in() } else { 0 }),
            grouped,
            hch,
            runs: grouped && b < 1 << 16 && std::env::var_os("NNUE_CUDA_NO_HR").is_none(),
            qw: DBuf::new(if sh.hd >= 2 { 2 * sh.buckets * H1 * sh.head_in() } else { 0 }),
            wf: DBuf::new(if sh.hd == 1 { 2 * sh.buckets * H1 * sh.head_in() } else { 0 }),
            phead: DBuf::new(if sh.hd > 0 { chunks * sh.buckets * sh.head_len() } else { 0 }),
            slots: (0..ahead + 1).map(|_| Slot::new(b, max_items, max_ranges, sh.kb, sh.buckets, rows, hch, thr.is_some(), nrel > 0)).collect(),
            ahead,
            csr: DBuf::new(max_ranges * CSRW),
            slot: 0,
            pending: Default::default(),
            stream,
            copy,
            side,
            act: (0..rows).map(|_| AtomicU8::new(0)).collect(),
            prof: std::env::var("NNUE_CUDA_PROF").ok().filter(|v| v != "0" && !host_only()).map(|_| Prof::new(ahead + 1)),
            time: Default::default(),
            digest: 0xcbf2_9ce4_8422_2325,
            lazy,
            last: vec![0; if lazy { rows } else { 0 }],
            prev_c: AdamC { c1: 1.0, c2: 1.0, lr: 0.0, decay: 1.0, inv_batch: 0.0, ftc: nnue_trainer::ft_clip(), fts: nnue_trainer::ft_step() },
            cu_full: DBuf::new(if lazy { 2 * rows } else { 0 }),
            hist: DBuf::new(if lazy { std::env::var("NNUE_CUDA_LAZY_CAP").ok().and_then(|v| v.parse().ok()).unwrap_or(LAZY_CAP).max(16) } else { 0 }),
            last_full: 0,
            thr,
            rel: (nrel > 0).then(|| {
                let how = RelHow::new(lazy, rel::width(h));
                eprintln!("nnue-trainer-cuda: relation kernels: tiles {}, lazy {}", how.tiles, how.lazy);
                let n = if how.lazy { rel::rows() } else { 0 };
                let shared = nnue_trainer::shared::on().then(|| shared::Shared::new(&get, b, rel::width(h), cfg.half));
                RelState { shared, p: DBuf::new(nrel), m: DBuf::new(nrel), v: DBuf::new(nrel), g: DBuf::new(nrel), part: DBuf::new(0), how, last: vec![0; n], all: DBuf::new(2 * n) }
            }),
        }
    }

    /// Forgets the device state: the next `step` re-imports `p` and `opt`
    /// (call `flush` first).
    fn invalidate(&mut self) {
        self.live = false;
    }

    /// Waits for slot `si`'s batch and sums its `n` losses (sample order).
    fn loss_of(&mut self, si: usize, n: usize) -> f64 {
        let sl = &mut self.slots[si];
        let t = std::time::Instant::now();
        ck(unsafe { cuEventSynchronize(sl.done) }, "wait");
        if let Some(p) = self.prof.as_mut() {
            p.wait_ms += t.elapsed().as_secs_f64() * 1e3;
            p.collect(si);
        }
        sl.hloss.slice()[..n].iter().map(|&l| l as f64).sum()
    }

    /// Uploads the training state from the host vectors.
    fn import(&mut self, p: &[f32], opt: &Adam) {
        if host_only() {
            return;
        }
        let (ftb, ro, n) = (self.sh.ft_b(), self.sh.rel_off(), self.sh.len());
        if let Some(r) = &mut self.rel {
            r.last.fill(opt.step);
            if let Some(s) = &mut r.shared {
                s.up();
            }
            for (dst, src) in [(&r.p, &p[ro..n]), (&r.m, &opt.m[ro..n]), (&r.v, &opt.v[ro..n])] {
                dst.up(src);
            }
        }
        for (dst, src) in [(&self.pw, &p[..ftb]), (&self.mw, &opt.m[..ftb]), (&self.vw, &opt.v[..ftb])] {
            dst.up(src);
        }
        for (dst, src) in [(&self.pr, &p[ftb..ro]), (&self.mr, &opt.m[ftb..ro]), (&self.vr, &opt.v[ftb..ro])] {
            dst.up(src);
        }
        if self.fl > 0 {
            for (dst, src) in [(&self.pf, &p[n..]), (&self.mf, &opt.m[n..]), (&self.vf, &opt.v[n..])] {
                dst.up(src);
            }
        }
        let (h, ftc) = (self.sh.h, nnue_trainer::ft_clip());
        let wt: Vec<f32> = (0..ftb)
            .map(|i| if self.fl > 0 { (p[i] + p[n + (i / h % INPUTS) * h + i % h]).clamp(-ftc, ftc) } else { p[i] })
            .map(nnue_trainer::ft_fq)
            .collect();
        self.wt.up(&wt);
        if self.half {
            let n = wt.len();
            launch(self.k.to_half, (n.div_ceil(256) as u32, 1), 256, std::ptr::null_mut(), &[Arg::P(self.wt.ptr), Arg::P(self.wth.ptr), Arg::I(n as i32)]);
            ck(unsafe { cuStreamSynchronize(std::ptr::null_mut()) }, "to_half");
        }
        if self.lazy {
            // Every row is up to date at the imported step.
            self.last.fill(opt.step);
            self.last_full = opt.step;
        }
        self.live = true;
    }

    /// NNUE_CUDA_THR_CHECK: after batch `si` (`n` samples; `rest` = the
    /// rest params it read), recomputes on the host (1) every sample's z1
    /// from its head inputs, W1, b1 and W_t (other summation order: close,
    /// not equal) and (2) the W_t gradient from dz1 and the threat lists
    /// (same order: equal), and prints the differences.
    fn check_threats(&mut self, si: usize, n: usize, rest: &[f32]) {
        let (sh, off) = (self.sh, self.thr.unwrap());
        let nin = sh.head_in();
        assert!(self.grouped, "NNUE_CUDA_THR_CHECK needs the grouped head (H % 512 == 0)");
        let mut hsv = vec![0.0f32; n * HS];
        self.hsc.down_at(0, &mut hsv);
        let mut hin8 = vec![0u8; n * nin];
        self.hin8.down_at(0, &mut hin8);
        let mut gt = vec![0.0f32; THREAT_FEATURES * H1];
        self.gr.down_at(off, &mut gt);
        let sl = &mut self.slots[si];
        let hs: Vec<GSample> = sl.hs.slice()[..n].to_vec();
        let tf = sl.hthr.slice()[..n * MAX_THREATS].to_vec();
        let tn = sl.hthrn.slice()[..n].to_vec();
        let q = |w: f32| (w * 64.0).round().clamp(-127.0, 127.0) / 64.0;
        let head0 = sh.head_off() - sh.ft_b();
        let wt = &rest[off..off + THREAT_FEATURES * H1];
        let (mut dz_max, mut dz_nothr_max, mut nthr, mut gdiff, mut gmax) = (0.0f64, 0.0f64, 0usize, 0.0f64, 0.0f64);
        for (j, s) in hs.iter().enumerate() {
            let w1 = head0 + s.bucket as usize * sh.head_len();
            let b1 = w1 + H1 * nin;
            nthr += tn[j] as usize;
            for k in 0..H1 {
                let mut z = rest[b1 + k] as f64;
                for l in 0..nin {
                    z += (hin8[j * nin + l] as f32 / nnue_trainer::PW_QX) as f64 * q(rest[w1 + k * nin + l]) as f64;
                }
                let z0 = z;
                for &f in &tf[j * MAX_THREATS..j * MAX_THREATS + tn[j] as usize] {
                    z += q(wt[f as usize * H1 + k]) as f64;
                }
                let g = hsv[j * HS + k] as f64;
                dz_max = dz_max.max((g - z).abs());
                dz_nothr_max = dz_nothr_max.max((g - z0).abs());
            }
        }
        let mut want = vec![0.0f32; THREAT_FEATURES * H1];
        // Per element in sample order, as backward_threats.
        for j in 0..n {
            for &f in &tf[j * MAX_THREATS..j * MAX_THREATS + tn[j] as usize] {
                for k in 0..H1 {
                    want[f as usize * H1 + k] += hsv[j * HS + H1 + nnue_trainer::H2 + k];
                }
            }
        }
        for (a, b) in gt.iter().zip(&want) {
            gdiff = gdiff.max((a - b).abs() as f64);
            gmax = gmax.max(b.abs() as f64);
        }
        let wmax = wt.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
        eprintln!(
            "thr-check: {n} samples, {:.2} threats/sample, max|W_t| {wmax:.5}; z1 max diff {dz_max:.2e} (ignoring W_t: {dz_nothr_max:.2e}); W_t grad max diff {gdiff:.2e} (max |grad| {gmax:.3e})",
            nthr as f64 / n as f64
        );
    }

    /// Lazy AdamW: replays the skipped steps (up to step `t`, whose constants
    /// are `prev_c`) of the `n` (row, last update) pairs at `list`, so those
    /// rows read as in a dense run.
    /// After `catch_up` for the same `t`, which stores the constants.
    fn rel_catch_up(&self, r: &RelState, list: CuPtr, n: usize, t: u64, st: Handle) {
        use Arg::*;
        let w = rel::width(self.sh.h);
        // One grid row per relation row, and a grid has at most 65,535 (more rows than that wait with --xray).
        for from in (0..n).step_by(MAX_GRID) {
            let list = list + (from * 2 * std::mem::size_of::<u32>()) as CuPtr;
            launch(self.k.rel_catchup, (w.div_ceil(128) as u32, (n - from).min(MAX_GRID) as u32), 128, st, &[P(self.hist.ptr), I(self.hist.n as i32), I(t as i32), P(list), P(r.p.ptr), P(r.m.ptr), P(r.v.ptr), I(w as i32), F(rel::clip()), F(0.0), F(1.0)]);
        }
    }

    fn catch_up(&self, list: CuPtr, n: usize, t: u64, st: Handle) {
        let h = self.sh.h;
        let bs = if h % 256 == 0 { 256 } else { 64 };
        use Arg::*;
        let args = [
            P(self.hist.ptr), I(self.hist.n as i32), C(self.prev_c), I(t as i32), P(list), I(n as i32),
            P(self.pw.ptr), P(self.mw.ptr), P(self.vw.ptr), P(self.pf.ptr), P(self.wt.ptr), P(if self.half { self.wth.ptr } else { 0 }),
            I(h as i32), I((self.fl > 0) as i32), F(0.0), F(1.0),
        ];
        launch(self.k.adam_catchup, ((h / bs) as u32, n.max(1) as u32), bs as u32, st, &args);
    }
}

/// Lazy AdamW: the rows with `want` whose last update is before step `t`
/// go to `out` as (row, last) pairs and count as up to date at `t`.
fn lazy_list(last: &mut [u64], t: u64, out: &mut [u32], want: impl Fn(usize) -> bool) -> usize {
    let mut n = 0;
    for (r, l) in last.iter_mut().enumerate() {
        if *l < t && want(r) {
            (out[2 * n], out[2 * n + 1]) = (r as u32, *l as u32);
            n += 1;
            *l = t;
        }
    }
    n
}

/// `--rel`: the rows (S floats each) with their AdamW state and gradient, and
/// the segments' partial gradients.
struct RelState {
    /// `--rel-shared`: the relations' group rows; the relations themselves are then stepped there.
    shared: Option<shared::Shared>,
    p: DBuf<f32>,
    m: DBuf<f32>,
    v: DBuf<f32>,
    g: DBuf<f32>,
    part: DBuf<f32>,
    how: RelHow,
    /// `how.lazy`: per row the step of its last update, and a list of all rows for the export.
    last: Vec<u64>,
    all: DBuf<u32>,
}

/// Which of the equivalent relation kernels run (`NNUE_CUDA_REL`, a comma list; the same bits every way):
/// `f` = the forward in column tiles,
/// `a` = only the rows of the batch are stepped, the others when they are next needed.
#[derive(Clone, Copy, Default)]
struct RelHow {
    tiles: bool,
    lazy: bool,
}

impl RelHow {
    fn new(lazy_ok: bool, w: usize) -> Self {
        let mut h = RelHow::default();
        for x in std::env::var("NNUE_CUDA_REL").unwrap_or_default().split(',').filter(|x| !x.is_empty()) {
            match x {
                "f" => h.tiles = w % 128 == 0,
                "a" => h.lazy = lazy_ok,
                _ => panic!("NNUE_CUDA_REL: f or a, not {x}"),
            }
        }
        h
    }
}

/// `NNUE_CUDA_REL_CHECK=N`: steps 1, N + 1, ... compare the relation kernels with the host.
fn rel_check(step: u64) -> bool {
    std::env::var("NNUE_CUDA_REL_CHECK").ok().and_then(|v| v.parse::<u64>().ok()).is_some_and(|n| n > 0 && step % n == 1 % n)
}

impl RelState {
    /// The first row that AdamW steps the ordinary way: with `--rel-shared` the first one behind the relations.
    fn stepped_here(&self) -> usize {
        if self.shared.is_some() { rel::FULL } else { 0 }
    }

    /// The relation sums `rel_forward` left in `acc`, against `rel::add` (same rows and order).
    fn check_forward(&self, x: &RelSlot, acc: &DBuf<f32>, n: usize, h: usize) {
        let (mut p, mut a) = (vec![0.0f32; self.p.n], vec![0.0f32; n * 2 * h]);
        self.p.down_at(0, &mut p);
        acc.down_at(0, &mut a);
        if let (Some(s), Some(g)) = (&self.shared, &x.groups) {
            // SAFETY: the slot's own pinned rows, which nothing writes now.
            s.check_merge(&mut p, unsafe { std::slice::from_raw_parts(x.hrows.ptr, g.own) });
        }
        let (half, w) = (h / 2, if pairs::on() { h / 2 } else { rel::width(h) / 2 });
        let (mut worst, mut top) = (0.0f32, 0.0f32);
        for (j, r) in x.rels[..n].iter().enumerate() {
            let mut want = vec![0.0f32; 2 * h];
            rel::add(&p, h, r, &mut want);
            for i in (0..2 * h).filter(|i| i % half < w) {
                worst = worst.max((want[i] - a[j * 2 * h + i]).abs());
                top = top.max(want[i].abs());
            }
        }
        eprintln!("rel-check forward: {n} samples, {} relations, max diff {worst:.2e} of {top:.2e}", x.total / 2);
    }

    /// The row gradients against `rel::back` on the same dacc.
    fn check_backward(&self, x: &RelSlot, dacc: &DBuf<f32>, n: usize, h: usize) {
        let (mut g, mut d) = (vec![0.0f32; self.g.n], vec![0.0f32; n * 2 * h]);
        self.g.down_at(0, &mut g);
        dacc.down_at(0, &mut d);
        let mut want = vec![0.0f32; g.len()];
        for (j, r) in x.rels[..n].iter().enumerate() {
            for c0 in [0, h / 2] {
                // SAFETY: `want` is the whole row block, dacc has 2H values a sample.
                unsafe { rel::back(want.as_mut_ptr(), h, r, d[j * 2 * h..].as_ptr(), c0, h / 2) };
            }
        }
        let worst = want.iter().zip(&g).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        let off = want.iter().zip(&g).filter(|(a, b)| (*a == &0.0) != (*b == &0.0)).count();
        eprintln!("rel-check backward: {} rows, {} segments, max diff {worst:.2e} of {:.2e}, zero on one side only {off}", x.nrow, x.nseg, want.iter().fold(0.0f32, |m, a| m.max(a.abs())));
    }
}

/// `--rel`: one batch's relations and what the kernels read of them (`rel::Plan`).
struct RelSlot {
    /// `--rel-shared`.
    groups: Option<shared::Groups>,
    rels: Vec<rel::Rels>,
    hist: Vec<u32>,
    hoff: HBuf<u32>,
    hcut: HBuf<u32>,
    hlist: HBuf<u32>,
    hpairs: HBuf<u32>,
    hsegs: HBuf<[u32; 2]>,
    hrows: HBuf<[u32; 2]>,
    off: DBuf<u32>,
    /// `--pawn-pairs`: per sample its first row on the other columns; else empty.
    cut: DBuf<u32>,
    list: DBuf<u32>,
    pairs: DBuf<u32>,
    segs: DBuf<[u32; 2]>,
    rows: DBuf<[u32; 2]>,
    /// (row, last update) of the rows to bring up to date before this batch.
    hcu: HBuf<u32>,
    cu: DBuf<u32>,
    ncu: usize,
    total: usize,
    nseg: usize,
    nrow: usize,
}

#[derive(Clone, Copy)]
struct SyncAny<T>(*mut T);
unsafe impl<T> Send for SyncAny<T> {}
unsafe impl<T> Sync for SyncAny<T> {}
impl<T> SyncAny<T> {
    fn at(&self, i: usize) -> *mut T {
        self.0.wrapping_add(i)
    }
}

impl RelSlot {
    fn new(b: usize) -> Self {
        // 64 relations a sample on average is twice what games have; and up to 60 pawn pairs go with them.
        let (inc, rows) = (2 * b * if pairs::on() { 128 } else { 64 }, rel::rows());
        let segs = rows.min(inc) + inc / rel::RSEG + 1;
        RelSlot {
            groups: nnue_trainer::shared::on().then(shared::Groups::new),
            rels: vec![rel::Rels::NONE; b],
            hist: Vec::new(),
            hoff: HBuf::new(b + 1),
            hcut: HBuf::new(b),
            hlist: HBuf::new(inc),
            hpairs: HBuf::new(inc),
            hsegs: HBuf::new(segs),
            hrows: HBuf::new(rows + 1),
            off: DBuf::new(b + 1),
            cut: DBuf::new(if pairs::on() { b } else { 0 }),
            list: DBuf::new(inc),
            pairs: DBuf::new(inc),
            segs: DBuf::new(segs),
            rows: DBuf::new(rows + 1),
            hcu: HBuf::new(2 * rows),
            cu: DBuf::new(2 * rows),
            ncu: 0,
            total: 0,
            nseg: 0,
            nrow: 0,
        }
    }

    /// The batch's plan from `rels[..n]`, which the decode filled.
    fn prepare(&mut self, pool: &Pool, n: usize, time: &mut HostTime) {
        let o = rel::Plan { off: self.hoff.slice(), cut: self.hcut.slice(), list: self.hlist.slice(), pairs: self.hpairs.slice(), segs: self.hsegs.slice(), rows: self.hrows.slice() };
        (self.total, self.nseg, self.nrow) = rel::plan(pool, &self.rels[..n], o, &mut self.hist);
        time.part(1);
        if let Some(g) = &mut self.groups {
            g.prepare(&self.hrows.slice()[..self.nrow]);
        }
        time.part(2);
    }

    fn up(&self, n: usize, cs: Handle) {
        self.off.up_async(&self.hoff, n + 1, cs);
        if self.cut.n > 0 {
            self.cut.up_async(&self.hcut, n, cs);
        }
        self.list.up_async(&self.hlist, self.total, cs);
        self.pairs.up_async(&self.hpairs, self.total, cs);
        self.segs.up_async(&self.hsegs, self.nseg, cs);
        self.rows.up_async(&self.hrows, self.nrow + 1, cs);
        if let Some(g) = &self.groups {
            g.up(cs);
        }
        if self.ncu > 0 {
            self.cu.up_async(&self.hcu, 2 * self.ncu, cs);
        }
    }
}

impl Backend for GpuTrainer {
    fn describe(&self) -> String {
        format!("kernels cuda ({}), deterministic, work items of {WI} pairs{}", self.device, if self.half { ", fp16 forward weights (--half)" } else { "" })
    }

    fn step(&mut self, pool: &Pool, p: &mut [f32], opt: &mut Adam, recs: &[Rec], mirror: &[bool], lambda: f32, kl: &KingLayout, lr: f32, wd: f32) -> f64 {
        if !self.live {
            self.import(p, opt);
        }
        let (sh, n) = (self.sh, recs.len());
        let (h, kb) = (sh.h, sh.kb);
        let si = self.slot;
        self.slot = (si + 1) % self.slots.len();
        let t_host = std::time::Instant::now();
        self.time.start();
        let wd_active = self.wd_active;
        // Prepare this batch on the CPU while the GPU runs the previous ones
        // (this slot's last batch, `ahead` + 1 steps ago, finished: the step
        // before this one waited for it).
        let sl = &mut self.slots[si];
        assert!(n <= sl.hs.n, "batch larger than --batch");
        let thr_on = self.thr.is_some();
        {
            let hs = SyncPtr(sl.hs.ptr);
            let (tp, tn) = (SyncPtr16(sl.hthr.ptr), SyncPtr8(sl.hthrn.ptr));
            let act = &self.act;
            // --rel: the relations from the same decoded sample.
            let rels = sl.rel.as_mut().map(|r| SyncAny(r.rels.as_mut_ptr()));
            const DB: usize = 512;
            par_units(pool, n.div_ceil(DB), &|u| {
                for i in u * DB..((u + 1) * DB).min(n) {
                    let s = decode(&recs[i], lambda, sh.buckets, mirror[i], kl);
                    if wd_active {
                        for side in 0..2 {
                            for &f in &s.f[side][..s.n] {
                                let a = &act[f as usize];
                                if a.load(Ordering::Relaxed) == 0 {
                                    a.store(1, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                    // SAFETY: every unit writes its own samples.
                    unsafe { *hs.get().add(i) = GSample { f: s.f, n: s.n as u8, bucket: s.bucket as u8, pad: 0, target: s.target } };
                    if let Some(rels) = rels {
                        // SAFETY: as above.
                        rel::fill(&s, unsafe { &mut *rels.at(i) });
                    }
                    if thr_on {
                        // SAFETY: as above.
                        unsafe {
                            std::ptr::copy_nonoverlapping(s.t.as_ptr(), tp.get().add(i * MAX_THREATS), MAX_THREATS);
                            *tn.get().add(i) = s.nt as u8;
                        }
                    }
                }
            });
        }
        self.time.part(0);
        if let Some(r) = sl.rel.as_mut() {
            r.prepare(pool, n, &mut self.time);
        }
        // --threats: per feature its samples, in sample order (counting sort).
        let mut ntl = 0;
        if thr_on {
            let (tf, tn) = (&sl.hthr.slice()[..n * MAX_THREATS], &sl.hthrn.slice()[..n]);
            let toff = sl.htoff.slice();
            toff.fill(0);
            for j in 0..n {
                for &f in &tf[j * MAX_THREATS..j * MAX_THREATS + tn[j] as usize] {
                    toff[f as usize + 1] += 1;
                }
            }
            for f in 0..THREAT_FEATURES {
                toff[f + 1] += toff[f];
            }
            ntl = toff[THREAT_FEATURES] as usize;
            let mut at = toff[..THREAT_FEATURES].to_vec();
            let tl = sl.htl.slice();
            for j in 0..n {
                for &f in &tf[j * MAX_THREATS..j * MAX_THREATS + tn[j] as usize] {
                    tl[at[f as usize] as usize] = j as u32;
                    at[f as usize] += 1;
                }
            }
        }
        self.time.part(3);
        let hs = &sl.hs.slice()[..n];
        let chunks = n.div_ceil(CH);
        // Three lists from the decoded samples, independent of each other: one
        // job each on the pool. Head sample lists; forward order, pairs and work
        // items; lazy AdamW rows.
        // Head gradient chunks (NNUE_CUDA_HEAD_CH samples).
        let (hch, hchunks) = (self.hch, n.div_ceil(self.hch));
        let (grouped, runs) = (self.grouped, self.runs);
        let (mut ng, mut ni, mut nr, mut ncu) = (0, 0, 0, 0);
        let mut head_lists = || {
            if sh.hd > 0 {
                let (bidx_h, bcnt_h) = (sl.hbidx.slice(), sl.hbcnt.slice());
                bcnt_h[..sh.buckets * hchunks].fill(0);
                for (j, s) in hs.iter().enumerate() {
                    let bi = s.bucket as usize * hchunks + j / hch;
                    let at = bi * hch + bcnt_h[bi] as usize;
                    bidx_h[at] = j as u32;
                    bcnt_h[bi] += 1;
                }
            }
            // Grouped head forward (pairwise, H % 512 == 0): samples by output
            // bucket (sample order within a bucket), groups of up to HG.
            if grouped {
                let mut bs = vec![0usize; sh.buckets + 1];
                for s in hs {
                    bs[s.bucket as usize + 1] += 1;
                }
                for b in 0..sh.buckets {
                    bs[b + 1] += bs[b];
                }
                let (hord, grp) = (sl.hhord.slice(), sl.hgrp.slice());
                let mut at = bs.clone();
                for (j, s) in hs.iter().enumerate() {
                    hord[at[s.bucket as usize]] = j as u32;
                    at[s.bucket as usize] += 1;
                }
                if runs {
                    // A block per (output bucket, chunk): that chunk's samples of
                    // the bucket, a contiguous run of hord (sample order).
                    for b in 0..sh.buckets {
                        let mut a = bs[b];
                        for k in 0..chunks {
                            let mut e = a;
                            while e < bs[b + 1] && (hord[e] as usize) < (k + 1) * CH {
                                e += 1;
                            }
                            grp[ng] = a as u32 | ((e - a) as u32) << 16;
                            ng += 1;
                            a = e;
                        }
                    }
                } else {
                    for b in 0..sh.buckets {
                        let mut a = bs[b];
                        while a < bs[b + 1] {
                            let c = HG.min(bs[b + 1] - a);
                            grp[ng] = a as u32 | (c as u32) << 24;
                            ng += 1;
                            a += c;
                        }
                    }
                }
            }
        };
        let mut sorts = || {
            let kbk = |s: &GSample, side: usize| if s.n == 0 { 0 } else { s.f[side][0] as usize / INPUTS };
            // Forward order: by (side-to-move bucket, other bucket); pairs and
            // work items by king bucket (stable counting sorts).
            let mut cnt = vec![0usize; kb * kb + 1];
            for s in hs {
                cnt[kbk(s, 0) * kb + kbk(s, 1) + 1] += 1;
            }
            for i in 0..kb * kb {
                cnt[i + 1] += cnt[i];
            }
            let order = sl.horder.slice();
            for (i, s) in hs.iter().enumerate() {
                let c = &mut cnt[kbk(s, 0) * kb + kbk(s, 1)];
                order[*c] = i as u32;
                *c += 1;
            }
            let mut bc = vec![0usize; kb + 1];
            for s in hs {
                for side in 0..2 {
                    bc[kbk(s, side) + 1] += 1;
                }
            }
            for b in 0..kb {
                bc[b + 1] += bc[b];
            }
            let mut pos = bc[..kb].to_vec();
            let pairs = sl.hpairs.slice();
            for (i, s) in hs.iter().enumerate() {
                for side in 0..2 {
                    let b = kbk(s, side);
                    pairs[pos[b]] = (i as u32) << 1 | side as u32;
                    pos[b] += 1;
                }
            }
            let (items, ilo, rs, rb) = (sl.hitems.slice(), sl.hilo.slice(), sl.hrs.slice(), sl.hrb.slice());
            for b in 0..kb {
                ilo[b] = ni as i32;
                let mut a = bc[b];
                while a < bc[b + 1] {
                    let e = (a + WI).min(bc[b + 1]);
                    items[ni] = Item { bucket: b as i32, start: a as i32, end: e as i32, range: nr as i32 };
                    ni += 1;
                    let mut r = a;
                    while r < e {
                        (rs[nr], rb[nr]) = (r as i32, b as i32);
                        nr += 1;
                        r = (r + R).min(e);
                    }
                    a = e;
                }
            }
            ilo[kb] = ni as i32;
            // Ranges tile 0..2n in order, so range r ends where r + 1 starts.
            rs[nr] = (2 * n) as i32;
        };
        let mut lazy_rows = || {
            // The rows the decode flagged, and the flags cleared for the next batch.
            if wd_active {
                for (d, a) in sl.hact.slice().iter_mut().zip(&self.act) {
                    *d = a.swap(0, Ordering::Relaxed);
                }
            }
            // Lazy AdamW: this batch's rows that earlier batches skipped, to be
            // replayed up to the last step (t) before the forward reads them; all
            // stale rows every hist.n - 8 steps (the replay reads hist).
            if self.lazy {
                let t = opt.step;
                let full = t - self.last_full >= (self.hist.n - 8) as u64;
                let act = sl.hact.slice();
                ncu = lazy_list(&mut self.last, t, sl.hcu.slice(), |r| full || act[r] != 0);
                if full {
                    self.last_full = t;
                }
                if let (Some(r), Some(x)) = (self.rel.as_mut().filter(|r| r.how.lazy), sl.rel.as_mut()) {
                    assert!(wd == 0.0, "NNUE_CUDA_REL=a needs --wd 0");
                    x.ncu = 0;
                    // `--rel-shared`: the relations wait for nothing, they step only when they occur.
                    let from = r.stepped_here();
                    let cu = x.hcu.slice();
                    let mut one = |row: usize, l: &mut u64| {
                        if *l < t {
                            (cu[2 * x.ncu], cu[2 * x.ncu + 1]) = (row as u32, *l as u32);
                            x.ncu += 1;
                            *l = t;
                        }
                    };
                    if full {
                        r.last.iter_mut().enumerate().skip(from).for_each(|(row, l)| one(row, l));
                    }
                    for &[row, _] in x.hrows.slice()[..x.nrow].iter().filter(|r| r[0] as usize >= from) {
                        one(row as usize, &mut r.last[row as usize]);
                        r.last[row as usize] = t + 1;
                    }
                }
                // adam_ft updates this batch's rows at step t + 1.
                for (l, &a) in self.last.iter_mut().zip(act.iter()) {
                    if a != 0 {
                        *l = t + 1;
                    }
                }
            }
        };
        side_by_side(pool, &mut [&mut sorts, &mut head_lists, &mut lazy_rows]);
        self.time.part(4);
        if host_only() {
            if std::env::var_os("NNUE_CUDA_HOSTHASH").is_some() {
                let (hch, hchunks) = (self.hch, n.div_ceil(self.hch));
                let mut h = self.digest;
                eat(&mut h, &sl.hs.slice()[..n]);
                eat(&mut h, &sl.horder.slice()[..n]);
                eat(&mut h, &sl.hpairs.slice()[..2 * n]);
                eat(&mut h, &sl.hitems.slice()[..ni]);
                eat(&mut h, &sl.hilo.slice()[..kb + 1]);
                eat(&mut h, &sl.hrs.slice()[..nr + 1]);
                eat(&mut h, &sl.hrb.slice()[..nr]);
                if sh.hd > 0 {
                    for bi in 0..sh.buckets * hchunks {
                        let c = sl.hbcnt.slice()[bi];
                        eat(&mut h, &[c]);
                        eat(&mut h, &sl.hbidx.slice()[bi * hch..bi * hch + c as usize]);
                    }
                }
                if self.grouped {
                    eat(&mut h, &sl.hhord.slice()[..n]);
                    eat(&mut h, &sl.hgrp.slice()[..ng]);
                }
                if wd_active {
                    eat(&mut h, sl.hact.slice());
                }
                eat(&mut h, &sl.hcu.slice()[..2 * ncu]);
                if let Some(x) = sl.rel.as_mut() {
                    eat(&mut h, &x.hoff.slice()[..n + 1]);
                    eat(&mut h, &x.hcut.slice()[..n]);
                    eat(&mut h, &x.hlist.slice()[..x.total]);
                    eat(&mut h, &x.hpairs.slice()[..x.total]);
                    eat(&mut h, &x.hsegs.slice()[..x.nseg]);
                    eat(&mut h, &x.hrows.slice()[..x.nrow + 1]);
                    eat(&mut h, &x.hcu.slice()[..2 * x.ncu]);
                    if let Some(g) = x.groups.as_mut() {
                        g.eat(&mut h);
                    }
                }
                self.digest = h;
            }
            opt.step += 1;
            self.time.end(n);
            return 0.0;
        }
        let (st, cs) = (self.stream, self.copy);
        // The slot's device inputs were last read by batch k-ahead-1 (done).
        ck(unsafe { cuStreamWaitEvent(cs, sl.done, 0) }, "wait event");
        sl.ss.up_async(&sl.hs, n, cs);
        sl.order.up_async(&sl.horder, n, cs);
        sl.pairs.up_async(&sl.hpairs, 2 * n, cs);
        sl.items.up_async(&sl.hitems, ni, cs);
        sl.ilo.up_async(&sl.hilo, kb + 1, cs);
        sl.rs.up_async(&sl.hrs, nr + 1, cs);
        sl.rb.up_async(&sl.hrb, nr, cs);
        if sh.hd > 0 {
            sl.bidx.up_async(&sl.hbidx, sh.buckets * hchunks * hch, cs);
            sl.bcnt.up_async(&sl.hbcnt, sh.buckets * hchunks, cs);
        }
        if grouped {
            sl.hord.up_async(&sl.hhord, n, cs);
            sl.grp.up_async(&sl.hgrp, ng, cs);
        }
        if wd_active {
            sl.active.up_async(&sl.hact, sl.hact.n, cs);
        }
        if ncu > 0 {
            sl.cu.up_async(&sl.hcu, 2 * ncu, cs);
        }
        if thr_on {
            sl.thr.up_async(&sl.hthr, n * MAX_THREATS, cs);
            sl.thrn.up_async(&sl.hthrn, n, cs);
            sl.toff.up_async(&sl.htoff, THREAT_FEATURES + 1, cs);
            if ntl > 0 {
                sl.tl.up_async(&sl.htl, ntl, cs);
            }
        }
        if let Some(r) = sl.rel.as_ref() {
            r.up(n, cs);
        }
        ck(unsafe { cuEventRecord(sl.copied, cs) }, "event record");
        ck(unsafe { cuStreamWaitEvent(st, sl.copied, 0) }, "wait event");

        opt.step += 1;
        let (b1, b2) = (0.9f32, 0.999f32);
        let c = AdamC {
            c1: 1.0 - b1.powi(opt.step.min(1 << 20) as i32),
            c2: 1.0 - b2.powi(opt.step.min(1 << 20) as i32),
            lr,
            decay: 1.0 - lr * wd,
            inv_batch: 1.0 / n as f32,
            ftc: nnue_trainer::ft_clip(),
            fts: nnue_trainer::ft_step(),
        };
        let cu = sl.cu.ptr;
        if let Some(p) = self.prof.as_ref() {
            p.mark(si, 0, st);
        }
        if self.lazy {
            // Also stores step t's constants (prev_c) in hist.
            self.catch_up(cu, ncu, opt.step - 1, st);
            if let (Some(r), Some(x)) = (&self.rel, &self.slots[si].rel) {
                if x.ncu > 0 {
                    self.rel_catch_up(r, x.cu.ptr, x.ncu, opt.step - 1, st);
                }
            }
            self.prev_c = c;
        }
        let sl = &self.slots[si];
        let (hi, bi, nn) = (h as i32, sh.buckets as i32, n as i32);
        let nrest = sh.rel_off() - sh.ft_b();
        use Arg::*;
        let k = &self.k;
        // forward2 (both sides per thread, H/4-thread blocks) unless NNUE_CUDA_NO_F2.
        // Needs whole warps per side (H/4 a multiple of 32) for forward's sums.
        let f2 = (h / 4) % 32 == 0 && std::env::var_os("NNUE_CUDA_NO_F2").is_none();
        let (fwd, wt) = match (self.half, f2) {
            (true, true) => (k.forward2_half, self.wth.ptr),
            (true, false) => (k.forward_half, self.wth.ptr),
            (false, true) => (k.forward2, self.wt.ptr),
            (false, false) => (k.forward, self.wt.ptr),
        };
        let fthreads = if f2 { h / 4 } else { h / 2 };
        // NNUE_CUDA_THR_CHECK=N (--threats): host checks of batches 1, N + 1, 2N + 1, ...
        let every: u64 = std::env::var("NNUE_CUDA_THR_CHECK").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let thr_check = self.thr.is_some() && every > 0 && opt.step % every == 1 % every;
        let rest_before = thr_check.then(|| {
            ck(unsafe { cuStreamSynchronize(st) }, "sync");
            let mut r = vec![0.0f32; nrest];
            self.pr.down_at(0, &mut r);
            r
        });
        if let Some(p) = self.prof.as_mut() {
            p.host_ms += t_host.elapsed().as_secs_f64() * 1e3;
        }
        if let (Some(r), Some(x)) = (self.rel.as_mut(), sl.rel.as_ref()) {
            // Room for this batch's segments (grows in the first batches).
            let want = x.nseg * rel::width(h);
            if r.part.n < want {
                ck(unsafe { cuStreamSynchronize(st) }, "sync");
                r.part = DBuf::new(want + want / 4);
            }
        }
        let prof = self.prof.as_ref();
        let mark = |i: usize| {
            if let Some(p) = prof {
                p.mark(si, i + 1, st)
            }
        };
        let hd = sh.hd as i32;
        // --threats: W_t in `rest` (null = off) and the per-sample lists.
        let (wthr, thr_p, thrn_p) = match self.thr {
            Some(off) => (self.pr.ptr + 4 * off as u64, sl.thr.ptr, sl.thrn.ptr),
            None => (0, 0, 0),
        };
        mark(0);
        if sh.hd > 0 {
            let nq = sh.buckets * H1 * sh.head_in();
            launch(k.quant_w1, (nq.div_ceil(256) as u32, 1), 256, st, &[P(self.pr.ptr), P(self.qw.ptr), P(self.wf.ptr), I(hi), I(bi), I(hd)]);
        }
        mark(1);
        // Grouped pairwise head: forward also writes the head input bytes.
        let fh8 = if grouped { self.hin8.ptr } else { 0 };
        let mut fargs = vec![P(sl.ss.ptr), P(sl.order.ptr), P(wt), P(self.pr.ptr), P(self.acc.ptr), P(self.gout.ptr), P(sl.loss.ptr), I(hi), I(bi), I(hd), P(self.dacc.ptr), P(fh8)];
        let rw = rel::width(h) as i32;
        if f2 {
            // The columns that hold sums before it: with pawn pairs all.
            fargs.push(I(if pairs::on() { hi } else if self.rel.is_some() { rw } else { 0 }));
        }
        if let (Some(r), Some(x)) = (&self.rel, &sl.rel) {
            assert!(f2 && rw % 32 == 0, "--rel needs forward2");
            let (cut, parts) = if pairs::on() { (x.cut.ptr, 2) } else { (0, 1) };
            if let (Some(s), Some(g)) = (&r.shared, &x.groups) {
                s.merge(r.p.ptr, x.rows.ptr, g, st);
            }
            for part in 0..parts {
                // The relations (part 0) from the merged rows, if they have group rows.
                let (wr, one, tiled) = match &r.shared {
                    Some(s) if part == 0 => (s.weights(), s.forward(false), s.forward(true)),
                    _ => (r.p.ptr, k.rel_forward, k.rel_forward_t),
                };
                if r.how.tiles {
                    launch(tiled, ((2 * n as u32).div_ceil(4), rw as u32 / 128), 128, st, &[P(wr), P(x.off.ptr), P(x.list.ptr), P(self.acc.ptr), I(hi), I(rw), I(2 * n as i32), P(cut), I(part)]);
                } else {
                    launch(one, (n as u32, 2), rw as u32 / 4, st, &[P(wr), P(x.off.ptr), P(x.list.ptr), P(self.acc.ptr), I(hi), I(rw), P(cut), I(part)]);
                }
            }
            if rel_check(opt.step) {
                ck(unsafe { cuStreamSynchronize(st) }, "sync");
                r.check_forward(x, &self.acc, n, h);
            }
        }
        launch(fwd, (n as u32, 1), fthreads as u32, st, &fargs);
        mark(2);
        if grouped {
            // Head forward + backward + dacc, a block per group of HG samples
            // of one output bucket; dynamic shared = their head inputs.
            let shmem = (4 * HG * h) as u32;
            launch_sh(
                k.head_forward_g,
                (ng as u32, 1),
                HT,
                shmem,
                st,
                &[P(sl.ss.ptr), P(self.acc.ptr), P(self.pr.ptr), P(self.qw.ptr), P(self.gout.ptr), P(sl.loss.ptr), P(self.hsc.ptr), P(self.hin8.ptr), P(self.dacc.ptr), I(hi), I(bi), I(hd), F(nnue_trainer::ft_l1()), P(sl.hord.ptr), P(sl.grp.ptr), P(if self.runs { self.prest.ptr } else { 0 }), I(chunks as i32), P(wthr), P(thr_p), P(thrn_p)],
            );
        } else if sh.hd > 0 {
            // Head forward + head backward + dacc, a block per sample; dynamic
            // shared = the sample's accumulators (2H) and head inputs.
            let shmem = (4 * (2 * h + sh.head_in())) as u32;
            launch_sh(
                k.head_forward,
                (n as u32, 1),
                HT,
                shmem,
                st,
                &[P(sl.ss.ptr), P(self.acc.ptr), P(self.pr.ptr), P(self.qw.ptr), P(self.wf.ptr), P(self.gout.ptr), P(sl.loss.ptr), P(self.hsc.ptr), P(self.hin.ptr), P(self.dacc.ptr), I(hi), I(bi), I(hd), F(nnue_trainer::ft_l1()), P(wthr), P(thr_p), P(thrn_p)],
            );
        }
        mark(3);
        // Fork: the output-layer / head gradients (DRAM bound) on the side
        // stream while plan_csr + backward_ft run here.
        let s2 = match self.side {
            Some((s2, fork, _)) => {
                ck(unsafe { cuEventRecord(fork, st) }, "event record");
                ck(unsafe { cuStreamWaitEvent(s2, fork, 0) }, "wait event");
                s2
            }
            None => st,
        };
        if let (Some(r), Some(x)) = (&self.rel, &sl.rel) {
            let tiles = (rw as u32).div_ceil(128);
            // The same sums in two orders: 32 columns of every segment, then the next 32 (the default), or all of a segment.
            if std::env::var_os("NNUE_CUDA_REL_ROWS").is_none() {
                launch(k.rel_backward_t, ((x.nseg as u32).div_ceil(4), rw as u32 / 32), 128, st, &[P(self.dacc.ptr), P(x.pairs.ptr), P(x.segs.ptr), P(r.part.ptr), I(hi), I(rw), I(x.nseg as i32)]);
            } else {
                assert!(x.nseg <= MAX_GRID, "NNUE_CUDA_REL_ROWS: {} segments, more than a grid holds", x.nseg);
                launch(k.rel_backward, (tiles, x.nseg as u32), 128, st, &[P(self.dacc.ptr), P(x.pairs.ptr), P(x.segs.ptr), P(r.part.ptr), I(hi), I(rw)]);
            }
            if !r.how.lazy || rel_check(opt.step) {
                ck(unsafe { cuMemsetD8Async(r.g.ptr, 0, 4 * r.g.n, st) }, "memset");
                launch(k.rel_reduce, (tiles, x.nrow as u32), 128, st, &[P(r.part.ptr), P(x.rows.ptr), P(r.g.ptr), I(rw)]);
            }
            if rel_check(opt.step) {
                ck(unsafe { cuStreamSynchronize(st) }, "sync");
                r.check_backward(x, &self.dacc, n, h);
            }
        }
        launch(k.plan_csr, (nr as u32, 1), 256, st, &[P(sl.ss.ptr), P(sl.pairs.ptr), P(sl.rs.ptr), P(sl.rb.ptr), P(self.csr.ptr)]);
        mark(4);
        launch(
            k.backward_ft,
            ((h / 32) as u32, ni as u32),
            1024,
            st,
            &[P(sl.ss.ptr), P(sl.pairs.ptr), P(sl.items.ptr), P(self.csr.ptr), P(self.acc.ptr), P(self.gout.ptr), P(self.pr.ptr), P(self.part.ptr), I(hi), P(self.hsc.ptr), P(self.dacc.ptr), I(hd), I(bi), P(sl.ilo.ptr), I(self.lazy as i32)],
        );
        mark(5);
        launch(k.backward_rest, ((2 * h).div_ceil(256) as u32, chunks as u32), 256, s2, &[P(sl.ss.ptr), P(self.acc.ptr), P(self.gout.ptr), P(self.pr.ptr), P(self.prest.ptr), I(hi), I(bi), I(nn), P(self.hsc.ptr), P(self.dacc.ptr), I(hd), I(self.runs as i32)]);
        mark(6);
        launch(k.reduce_rest, (nrest.div_ceil(256) as u32, 1), 256, s2, &[P(self.prest.ptr), P(self.gr.ptr), I(hi), I(bi), I(chunks as i32), I(hd)]);
        mark(7);
        if sh.hd > 0 {
            // Head gradients: W1 per (lane, bucket, chunk), the small layers
            // per (bucket, chunk), then summed in chunk order into gr.
            let (bu, ch) = (sh.buckets as u32, hchunks as u32);
            launch(k.backward_head_w1, (sh.head_in().div_ceil(256) as u32, ch * bu), 256, s2, &[P(self.hin.ptr), P(if grouped { self.hin8.ptr } else { 0 }), P(self.hsc.ptr), P(self.phead.ptr), P(sl.bidx.ptr), P(sl.bcnt.ptr), I(hi), I(bi), I(ch as i32), I(hd), I(hch as i32)]);
            mark(8);
            let small = sh.head_len() - H1 * sh.head_in();
            launch(k.backward_head_small, (bu, ch), (small.div_ceil(32) * 32).min(1024) as u32, s2, &[P(self.gout.ptr), P(self.hsc.ptr), P(self.phead.ptr), P(sl.bidx.ptr), P(sl.bcnt.ptr), I(hi), I(bi), I(ch as i32), I(hd), I(hch as i32)]);
            mark(9);
            let nh = sh.buckets * sh.head_len();
            launch(k.reduce_head, (nh.div_ceil(256) as u32, 1), 256, s2, &[P(self.phead.ptr), P(self.gr.ptr), I(hi), I(bi), I(hchunks as i32), I(hd)]);
            if let Some(off) = self.thr {
                let nt = THREAT_FEATURES * H1;
                launch(k.backward_threats, (nt.div_ceil(256) as u32, 1), 256, s2, &[P(self.hsc.ptr), P(sl.toff.ptr), P(sl.tl.ptr), P(self.gr.ptr + 4 * off as u64)]);
            }
        }
        if sh.hd == 0 {
            mark(8);
            mark(9);
        }
        let act = if wd_active { sl.active.ptr } else { 0 };
        mark(10);
        // Bucket gradients in shared memory when they fit (kb <= 32: 32 KB).
        // Larger kb: adam_ft_r (sums again instead of storing); NNUE_CUDA_ADAM=ft|r forces one (tests).
        let am = std::env::var("NNUE_CUDA_ADAM").unwrap_or_default();
        let (adam, ash) = match am.as_str() {
            "ft" => (k.adam_ft, 0),
            "r" => (k.adam_ft_r, 0),
            _ if kb <= 32 && std::env::var_os("NNUE_CUDA_NO_ADAMS").is_none() => (k.adam_ft_s, (kb * 256 * 4) as u32),
            _ => (k.adam_ft_r, 0),
        };
        launch_sh(
            adam,
            ((INPUTS * h).div_ceil(256) as u32, 1),
            256,
            ash,
            st,
            &[C(c), P(self.pw.ptr), P(self.mw.ptr), P(self.vw.ptr), P(self.pf.ptr), P(self.mf.ptr), P(self.vf.ptr), P(self.wt.ptr), P(if self.half { self.wth.ptr } else { 0 }), P(self.part.ptr), P(sl.ilo.ptr), P(act), I(hi), I(kb as i32), I((self.fl > 0) as i32), I(self.lazy as i32)],
        );
        mark(11);
        // Join: adam_flat needs the rest / head gradients.
        if let Some((s2, _, join)) = self.side {
            ck(unsafe { cuEventRecord(join, s2) }, "event record");
            ck(unsafe { cuStreamWaitEvent(st, join, 0) }, "wait event");
        }
        launch(k.adam_flat, (nrest.div_ceil(256) as u32, 1), 256, st, &[C(c), P(self.pr.ptr), P(self.mr.ptr), P(self.vr.ptr), P(self.gr.ptr), I(nrest as i32), F(CLIP)]);
        // Rows of the batch, and of all, that `--rel-shared` steps; the others follow them in both.
        let mut own = 0;
        if let (Some(r), Some(x)) = (&mut self.rel, &sl.rel) {
            if let (Some(mut s), Some(g)) = (r.shared.take(), &x.groups) {
                let before = rel_check(opt.step).then(|| {
                    ck(unsafe { cuStreamSynchronize(st) }, "sync");
                    s.before(r)
                });
                s.steps([r.p.ptr, r.m.ptr, r.v.ptr, r.part.ptr], x.rows.ptr, g, self.dacc.ptr, n, h, lr, st);
                if let Some(b) = before {
                    ck(unsafe { cuStreamSynchronize(st) }, "sync");
                    // SAFETY: the slot's own pinned rows, which nothing writes now.
                    s.check_step(b, r, unsafe { std::slice::from_raw_parts(x.hrows.ptr, g.own) }, &self.dacc, n, h, pool);
                }
                own = g.own;
                r.shared = Some(s);
            }
        }
        if let (Some(r), Some(x), true) = (&self.rel, &sl.rel, self.rel.as_ref().is_some_and(|r| r.how.lazy)) {
            if x.nrow > own {
                launch(k.rel_adam, ((rw as u32).div_ceil(128), (x.nrow - own) as u32), 128, st, &[C(c), P(r.p.ptr), P(r.m.ptr), P(r.v.ptr), P(r.part.ptr), P(x.rows.ptr + 8 * own as u64), I(rw), F(rel::clip())]);
            }
        } else if let Some(r) = &self.rel {
            let from = r.stepped_here() * rw as usize;
            let (at, left) = (4 * from as u64, r.g.n - from);
            if left > 0 {
                launch(k.adam_flat, (left.div_ceil(256) as u32, 1), 256, st, &[C(c), P(r.p.ptr + at), P(r.m.ptr + at), P(r.v.ptr + at), P(r.g.ptr + at), I(left as i32), F(rel::clip())]);
            }
        }
        mark(12);
        ck(unsafe { cuMemcpyDtoHAsync_v2(sl.hloss.ptr as *mut c_void, sl.loss.ptr, n * 4, st) }, "loss download");
        mark(13);
        ck(unsafe { cuEventRecord(sl.done, st) }, "event record");
        if let Some(rest) = rest_before {
            ck(unsafe { cuStreamSynchronize(st) }, "sync");
            self.check_threats(si, n, &rest);
        }
        // Return the loss of the batch `ahead` before this one (waits for it).
        self.pending.push_back((si, n));
        let prev = (self.pending.len() > self.ahead).then(|| self.pending.pop_front().unwrap());
        let loss = prev.map_or(0.0, |(ps, pn)| self.loss_of(ps, pn));
        self.time.end(n);
        loss
    }

    fn flush(&mut self, _p: &mut [f32], _opt: &mut Adam) -> f64 {
        let mut l = 0.0;
        while let Some((ps, pn)) = self.pending.pop_front() {
            l += self.loss_of(ps, pn);
        }
        if let Some(p) = self.prof.as_mut() {
            p.report();
        }
        if host_only() && std::env::var_os("NNUE_CUDA_HOSTHASH").is_some() {
            println!("host: digest of the upload buffers {:016x}", self.digest);
        }
        if host_only() || self.prof.is_some() {
            self.time.report();
        }
        l
    }

    fn export(&mut self, p: &mut [f32], opt: &mut Adam) {
        if !self.live {
            return;
        }
        if self.lazy {
            // Every row up to date before the host reads W, m and v.
            let t = opt.step;
            let mut list = vec![0u32; self.cu_full.n];
            let n = lazy_list(&mut self.last, t, &mut list, |_| true);
            self.last_full = t;
            self.cu_full.up(&list[..2 * n]);
            ck(unsafe { cuStreamSynchronize(std::ptr::null_mut()) }, "lazy list");
            self.catch_up(self.cu_full.ptr, n, t, self.stream);
            if let Some(r) = self.rel.as_mut().filter(|r| r.how.lazy) {
                let mut list = vec![0u32; r.all.n];
                let from = r.stepped_here();
                let n = lazy_list(&mut r.last, t, &mut list, |row| row >= from);
                r.all.up(&list[..2 * n]);
                ck(unsafe { cuStreamSynchronize(std::ptr::null_mut()) }, "lazy list");
                if n > 0 {
                    let r = self.rel.as_ref().unwrap();
                    self.rel_catch_up(r, r.all.ptr, n, t, self.stream);
                }
            }
        }
        ck(unsafe { cuStreamSynchronize(self.stream) }, "sync");
        let (ftb, ro, n) = (self.sh.ft_b(), self.sh.rel_off(), self.sh.len());
        if let Some(r) = &self.rel {
            r.p.down_at(0, &mut p[ro..n]);
            r.m.down_at(0, &mut opt.m[ro..n]);
            r.v.down_at(0, &mut opt.v[ro..n]);
            if let Some(s) = &r.shared {
                s.down();
            }
        }
        self.pw.down_at(0, &mut p[..ftb]);
        self.mw.down_at(0, &mut opt.m[..ftb]);
        self.vw.down_at(0, &mut opt.v[..ftb]);
        self.pr.down_at(0, &mut p[ftb..ro]);
        self.mr.down_at(0, &mut opt.m[ftb..ro]);
        self.vr.down_at(0, &mut opt.v[ftb..ro]);
        if self.fl > 0 {
            self.pf.down_at(0, &mut p[n..]);
            self.mf.down_at(0, &mut opt.m[n..]);
            self.vf.down_at(0, &mut opt.v[n..]);
        }
    }
}

/// Runs each job once, side by side on the pool's workers.
fn side_by_side(pool: &Pool, jobs: &mut [&mut dyn FnMut()]) {
    struct Job<'a, 'b>(std::sync::Mutex<&'a mut &'b mut dyn FnMut()>);
    // SAFETY: a job is run by the one worker that pulls its unit, once, and
    // `par_units` returns only after it: the jobs' borrows are exclusive.
    unsafe impl Sync for Job<'_, '_> {}
    let jobs: Vec<Job> = jobs.iter_mut().map(|j| Job(std::sync::Mutex::new(j))).collect();
    par_units(pool, jobs.len(), &|u| (jobs[u].0.lock().unwrap())());
}

#[derive(Clone, Copy)]
struct SyncPtr16(*mut u16);
unsafe impl Send for SyncPtr16 {}
unsafe impl Sync for SyncPtr16 {}
impl SyncPtr16 {
    fn get(self) -> *mut u16 {
        self.0
    }
}
#[derive(Clone, Copy)]
struct SyncPtr8(*mut u8);
unsafe impl Send for SyncPtr8 {}
unsafe impl Sync for SyncPtr8 {}
impl SyncPtr8 {
    fn get(self) -> *mut u8 {
        self.0
    }
}

#[derive(Clone, Copy)]
struct SyncPtr(*mut GSample);
unsafe impl Send for SyncPtr {}
unsafe impl Sync for SyncPtr {}
impl SyncPtr {
    fn get(self) -> *mut GSample {
        self.0
    }
}

// ---------------------------------------------------------------- GPU + CPU pair (experiment)

/// `NNUE_PAIR=K,cpu_threads,gpu_share`: train one net on the GPU and the CPU
/// at once (local SGD / periodic averaging). Each device keeps its own copy
/// of the net and the Adam moments; batch i of every round of K goes to the
/// GPU for a fixed `gpu_share` of them (the pattern depends only on i, so
/// runs are deterministic), the rest to a CPU worker thread with its own
/// pool. After every K batches (and at every epoch end) both wait, average
/// params and moments (equal weights), and continue from the average. Each
/// keeps its own AdamW step count.
struct PairBackend {
    gpu: GpuTrainer,
    k: usize,
    share: usize,
    n: usize,
    jobs: SyncSender<Job>,
    replies: Receiver<Reply>,
    cpu_out: usize,
    cpu_started: bool,
    rounds: u64,
    /// `sum`: merge by adding both devices' parameter changes since the
    /// last merge (`base`), instead of averaging the parameters.
    sum: bool,
    base: Vec<f32>,
}

enum Job {
    State(Vec<f32>, Adam),
    Batch { recs: Vec<Rec>, mirror: Vec<bool>, lambda: f32, kl: KingLayout, lr: f32, wd: f32 },
    Export,
}

enum Reply {
    Loss(f64),
    State(Vec<f32>, Adam),
}

unsafe impl Send for PairBackend {}

impl PairBackend {
    fn new(cfg: &BackendCfg, spec: &str) -> Self {
        let v: Vec<&str> = spec.split(',').collect();
        assert!(v.len() == 3 || v.len() == 4, "NNUE_PAIR=K,cpu_threads,gpu_share[,avg|sum] (e.g. 64,10,0.62)");
        let sum = match v.get(3).copied().unwrap_or("avg") {
            "avg" => false,
            "sum" => true,
            o => panic!("NNUE_PAIR merge mode {o}: avg or sum"),
        };
        let k: usize = v[0].parse().unwrap();
        let cpu_threads: usize = v[1].parse().unwrap();
        let g: f64 = v[2].parse().unwrap();
        let share = ((g * k as f64).round() as usize).clamp(1, k - 1);
        let (jobs, job_rx) = sync_channel::<Job>(8);
        let (reply_tx, replies) = sync_channel::<Reply>(64);
        let (sh, fl, wd_active, half) = (cfg.sh, cfg.fl, cfg.wd_active, cfg.half);
        std::thread::spawn(move || {
            Pool::with(cpu_threads, |pool| {
                let mut bt = BatchTrainer::with_half(sh, 0, false, fl, wd_active, half);
                let mut st: Option<(Vec<f32>, Adam)> = None;
                for job in job_rx {
                    match job {
                        Job::State(p, o) => {
                            st = Some((p, o));
                            bt.invalidate();
                        }
                        Job::Batch { recs, mirror, lambda, kl, lr, wd } => {
                            let (p, o) = st.as_mut().unwrap();
                            let l = bt.step(pool, p, o, &recs, &mirror, lambda, &kl, lr, wd);
                            reply_tx.send(Reply::Loss(l)).unwrap();
                        }
                        Job::Export => {
                            let (mut p, mut o) = st.take().unwrap();
                            bt.export(&mut p, &mut o);
                            reply_tx.send(Reply::State(p, o)).unwrap();
                        }
                    }
                }
            })
        });
        eprintln!("pair: rounds of {k} batches, {share} on the GPU, {} on the CPU ({cpu_threads} threads), merge {}", k - share, if sum { "sum of changes" } else { "average" });
        PairBackend { gpu: GpuTrainer::new(cfg), k, share, n: 0, jobs, replies, cpu_out: 0, cpu_started: false, rounds: 0, sum, base: Vec::new() }
    }

    fn to_gpu(&self, i: usize) -> bool {
        (i + 1) * self.share / self.k > i * self.share / self.k
    }

    fn drain(&mut self, block: bool) -> f64 {
        let mut l = 0.0;
        while self.cpu_out > 0 {
            let r = if block { self.replies.recv().ok() } else { self.replies.try_recv().ok() };
            match r {
                Some(Reply::Loss(x)) => {
                    l += x;
                    self.cpu_out -= 1;
                }
                Some(Reply::State(..)) => unreachable!(),
                None => break,
            }
        }
        l
    }

    /// Waits for both, averages into `p` / `opt` and hands both the result.
    fn sync(&mut self, p: &mut [f32], opt: &mut Adam) -> f64 {
        let mut loss = self.gpu.flush(p, opt);
        self.gpu.export(p, opt);
        loss += self.drain(true);
        if !self.cpu_started {
            return loss;
        }
        self.jobs.send(Job::Export).unwrap();
        let (mut pc, mut oc) = match self.replies.recv().unwrap() {
            Reply::State(pc, oc) => (pc, oc),
            Reply::Loss(_) => unreachable!(),
        };
        if self.sum {
            // p0 + (pg - p0) + (pc - p0), clipped as AdamW clips.
            for ((a, b), &z) in p.iter_mut().zip(pc.iter_mut()).zip(&self.base) {
                *a = (*a + *b - z).clamp(-CLIP, CLIP);
                *b = *a;
            }
            self.base.copy_from_slice(p);
        } else {
            for (a, b) in p.iter_mut().zip(pc.iter_mut()) {
                *a = 0.5 * (*a + *b);
                *b = *a;
            }
        }
        for (a, b) in opt.m.iter_mut().zip(oc.m.iter_mut()) {
            *a = 0.5 * (*a + *b);
            *b = *a;
        }
        for (a, b) in opt.v.iter_mut().zip(oc.v.iter_mut()) {
            *a = 0.5 * (*a + *b);
            *b = *a;
        }
        self.gpu.invalidate();
        self.jobs.send(Job::State(pc, oc)).unwrap();
        self.rounds += 1;
        loss
    }
}

impl Backend for PairBackend {
    fn describe(&self) -> String {
        format!("{}; pair with the CPU: average every {} batches ({} GPU / {} CPU)", self.gpu.describe(), self.k, self.share, self.k - self.share)
    }

    fn step(&mut self, pool: &Pool, p: &mut [f32], opt: &mut Adam, recs: &[Rec], mirror: &[bool], lambda: f32, kl: &KingLayout, lr: f32, wd: f32) -> f64 {
        if !self.cpu_started {
            let o = Adam { m: opt.m.clone(), v: opt.v.clone(), step: opt.step };
            self.jobs.send(Job::State(p.to_vec(), o)).unwrap();
            self.base = p.to_vec();
            self.cpu_started = true;
        }
        let i = self.n % self.k;
        self.n += 1;
        let mut loss = 0.0;
        if self.to_gpu(i) {
            loss += self.gpu.step(pool, p, opt, recs, mirror, lambda, kl, lr, wd);
        } else {
            self.jobs.send(Job::Batch { recs: recs.to_vec(), mirror: mirror.to_vec(), lambda, kl: *kl, lr, wd }).unwrap();
            self.cpu_out += 1;
        }
        loss += self.drain(false);
        if self.n % self.k == 0 {
            loss += self.sync(p, opt);
        }
        loss
    }

    fn export(&mut self, p: &mut [f32], opt: &mut Adam) {
        // After `flush` (epoch ends) p / opt hold the average already.
        self.gpu.export(p, opt);
    }

    fn flush(&mut self, p: &mut [f32], opt: &mut Adam) -> f64 {
        // Epoch end: average now, so the exported / validated net is the average.
        self.sync(p, opt)
    }
}

fn main() {
    if let Ok(spec) = std::env::var("NNUE_PAIR") {
        nnue_trainer::cli(Some(&move |cfg: &BackendCfg| Box::new(PairBackend::new(cfg, &spec)) as Box<dyn Backend>));
    } else {
        nnue_trainer::cli(Some(&|cfg: &BackendCfg| Box::new(GpuTrainer::new(cfg)) as Box<dyn Backend>));
    }
}
