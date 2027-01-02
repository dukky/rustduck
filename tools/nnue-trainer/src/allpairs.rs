//! All pairs of men as inputs (`--ap C`, docs/net-pairs-2027-01-01.md). A fact: man `a`, man `b` (own or enemy, kind, square,
//! as the side sees the board: its first rank at the bottom, its king on files a-d), and 0, 1 or 2 and more men between
//! them on a common line. Ids as in the discovery study: `3 * pair + class`, 883,584 of them. Pawn with pawn is left out
//! (`pairs.rs` has those).
//!
//! Each row feeds `C` columns of each half of an accumulator, from column `AT` of the half on (`--ap-at`, default: behind the
//! relations' columns). The rows and their training state live here, not in the net's vector: a batch touches some
//! hundred thousand of them, and only those are read and written.
//!
//! - `begin`: lists the batch's facts, sorts them by row, and puts the rows that occur into one dense table (own + group row).
//! - `add` / `keep`: the forward pass adds them to an accumulator; the backward pass leaves its slopes here.
//! - `finish`: each row sums its slopes and takes an Adam step of its own.
//!
//! `--ap-shared`: a row for every group too (kinds, step between the squares, class). `--ap-price FILE --ap-lambda L`: every
//! row pays `L * price` per step of training (proximal step of the group lasso), paid up when it next occurs.
//! Without a file every price is 1. With `--ap-shared` the charge draws a row to its group's row instead of to zero.
//! `--ap-ridge K`: a row is held to zero (or to its group) as if it had been seen `K` times there. A fact seen `n` times keeps
//! about `n / (n + K)` of what the data say. The curvature for it: 2 (p (1 - p) do/da)^2 is the squared slope over twice the
//! squared error, whose mean is taken as `ERR2`.
//! Files: `<net>.ap`, one signed byte a weight, rows in the order of the ids (of `--ap-list`, if there is one).

use super::batch::{par_units, Pool};
use super::{Rec, QA};
use std::cell::UnsafeCell;
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;

pub const MEN: usize = 768;
pub const IDS: usize = 3 * (MEN * (MEN - 1) / 2);
/// `--ap-rel`: the attack relations are facts of the same pool, numbered behind the pairs as `rel::index` numbers them. With `--ap-mute-rel` the
/// ordinary relation rows are empty, so that relations live only here and pay and learn like any pair.
pub const ALL: usize = IDS + super::rel::FULL;
/// Groups of pairs, and behind them those of relations: attacker, victim, step.
/// Groups: both men's colour and kind, the step between them, the class.
pub const PAIR_GROUPS: usize = 12 * 12 * 225 * 3;
pub const GROUPS: usize = PAIR_GROUPS + 12 * 12 * 225;
/// Most facts of a position for one side.
pub const MOST: usize = 496 + super::rel::MOST;
const ERR2: f32 = 0.0225;
/// Positions of the whole training, for `--ap-ridge`.
pub static TOTAL: AtomicU64 = AtomicU64::new(0);
pub const BOX: f32 = 127.0 / QA;
const NONE: u32 = u32::MAX;

#[inline(always)]
pub fn pair_id(a: usize, b: usize) -> usize {
    a * (2 * MEN - 1 - a) / 2 + b - a - 1
}
/// Both men and the class of a fact.
pub fn unpair(id: usize) -> (usize, usize, usize) {
    let (mut a, mut left) = (0, id / 3);
    while left >= MEN - 1 - a {
        left -= MEN - 1 - a;
        a += 1;
    }
    (a, a + 1 + left, id % 3)
}
fn pawn(a: usize) -> bool {
    a % 384 < 64
}
fn group(a: usize, b: usize, class: usize) -> usize {
    let (x, y) = (a % 64, b % 64);
    let (df, dr) = (y % 8 + 7 - x % 8, y / 8 + 7 - x / 8);
    (((a / 64) * 12 + b / 64) * 225 + dr * 15 + df) * 3 + class
}
/// Strictly between two squares of a line, or nothing.
pub static BETWEEN: [[u64; 64]; 64] = {
    let mut t = [[0u64; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            let (df, dr) = ((b % 8) as i32 - (a % 8) as i32, (b / 8) as i32 - (a / 8) as i32);
            if a != b && (df == 0 || dr == 0 || df == dr || df == -dr) {
                let step = 8 * dr.signum() + df.signum();
                let mut s = a as i32 + step;
                while s != b as i32 {
                    t[a][b] |= 1 << s;
                    s += step;
                }
            }
            b += 1;
        }
        a += 1;
    }
    t
};

/// Calls `f(id)` for every fact of a board, pawn with pawn left out.
#[inline(always)]
pub fn each(bb: &[[u64; 6]; 2], mut f: impl FnMut(usize)) {
    let (mut m, mut n, mut occ) = ([0u16; 32], 0, 0u64);
    for c in 0..2 {
        for k in 0..6 {
            let mut x = bb[c][k];
            occ |= x;
            while x != 0 && n < 32 {
                m[n] = (c * 384 + k * 64 + x.trailing_zeros() as usize) as u16;
                x &= x - 1;
                n += 1;
            }
        }
    }
    for i in 0..n {
        let a = m[i] as usize;
        let (base, line) = (a * (2 * MEN - 1 - a) / 2, &BETWEEN[a & 63]);
        let p = pawn(a);
        for &b in &m[i + 1..n] {
            let b = b as usize;
            if p && pawn(b) {
                continue;
            }
            f(3 * (base + b - a - 1) + (line[b & 63] & occ).count_ones().min(2) as usize);
        }
    }
}

/// What the command line asked for.
#[derive(Default)]
pub struct Opt {
    /// Columns in each half; 0: off.
    pub c: usize,
    pub at: usize,
    pub shared: bool,
    /// Keeps the relation rows out, so that the pairs stand alone.
    pub mute: bool,
    /// `--ap-flat`: a pair counts whatever stands between its men: always class 0.
    pub flat: bool,
    /// `--ap-rel`: see `ALL`.
    pub pool: bool,
    pub lambda: f32,
    pub ridge: f32,
    /// `--ap-score FILE` (with `train --init NET --lr 0`): nothing is trained; for each row what leaving it out would add to the
    /// loss: by its occurrences, minus slope times row, plus the squared change of the output times its curvature. FILE: for
    /// each row its occurrences (f64), the first sum, the second; then the number of positions.
    pub score: Option<String>,
    price: Vec<f32>,
    /// Id -> row (NONE: no such row), and back.
    row: Vec<u32>,
    pub ids: Vec<u32>,
    twin: Option<Twin>,
    plant: Vec<(u32, f32)>,
}
static OPT: OnceLock<Opt> = OnceLock::new();
static OFF: Opt = Opt { c: 0, at: 0, shared: false, mute: false, flat: false, pool: false, lambda: 0.0, ridge: 0.0, score: None, price: Vec::new(), row: Vec::new(), ids: Vec::new(), twin: None, plant: Vec::new() };
impl Opt {
    pub fn twin(&self) -> bool {
        self.twin.is_some()
    }
    /// Id -> row, `u32::MAX` for none.
    pub fn rows(&self) -> &[u32] {
        &self.row
    }
}
pub fn opt() -> &'static Opt {
    OPT.get().unwrap_or(&OFF)
}
#[inline(always)]
pub fn on() -> bool {
    opt().c > 0
}
pub fn mute() -> bool {
    #[cfg(test)]
    if MUTE_OFF.with(|c| c.get()) {
        return false;
    }
    opt().mute
}
#[cfg(test)]
thread_local! {
    /// Tests: the ordinary relations although the command line mutes them.
    static MUTE_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn read<T>(path: &str, f: impl Fn([u8; 4]) -> T) -> Vec<T> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}")).chunks_exact(4).map(|c| f(c.try_into().unwrap())).collect()
}

/// Takes the switches out of the command line. `free`: first column of a half that relations do not feed.
pub fn take(rest: &mut Vec<String>, free: usize) {
    let mut val = |name: &str| rest.iter().position(|a| a == name).map(|i| rest.drain(i..i + 2).nth(1).unwrap());
    let mut o = Opt { at: free, ..Default::default() };
    o.c = val("--ap").map_or(0, |v| v.parse().expect("--ap C"));
    assert!(o.c % 8 == 0, "--ap takes a multiple of 8");
    if let Some(a) = val("--ap-at") {
        o.at = a.parse().expect("--ap-at");
    }
    let list = val("--ap-list");
    let price = val("--ap-price");
    o.lambda = val("--ap-lambda").map_or(0.0, |v| v.parse().expect("--ap-lambda"));
    o.ridge = val("--ap-ridge").map_or(0.0, |v| v.parse().expect("--ap-ridge"));
    o.score = val("--ap-score");
    o.twin = val("--ap-twin").map(|f| Twin::new(&f));
    if let Some(s) = val("--ap-plant") {
        o.plant = s.split(',').map(|x| x.split_once(':').expect("--ap-plant GROUP:SIZE,...")).map(|(g, z)| (g.parse().unwrap(), z.parse().unwrap())).collect();
    }
    let mut flag = |name: &str| rest.iter().position(|a| a == name).map(|i| rest.remove(i)).is_some();
    (o.shared, o.mute, o.flat) = (flag("--ap-shared"), flag("--ap-mute-rel"), flag("--ap-flat"));
    o.pool = flag("--ap-rel");
    assert!(!o.pool || o.mute, "--ap-rel goes with --ap-mute-rel: a relation has one row");
    let space = if o.pool { ALL } else { IDS };
    o.ids = list.map_or_else(|| (0..space as u32).collect(), |f| read(&f, u32::from_le_bytes));
    o.row = vec![NONE; space];
    for (i, &x) in o.ids.iter().enumerate() {
        assert!((x as usize) < space && o.row[x as usize] == NONE, "--ap-list: id {x} twice, or a relation without --ap-rel");
        o.row[x as usize] = i as u32;
    }
    if let Some(f) = price {
        // By id, so that one file serves every list.
        let p = read(&f, f32::from_le_bytes);
        assert_eq!(p.len(), space, "--ap-price");
        o.price = o.ids.iter().map(|&i| p[i as usize]).collect();
    } else if o.lambda > 0.0 {
        o.price = vec![1.0; o.ids.len()];
    }
    let _ = OPT.set(o);
}

/// `--ap-twin FILE`: the facts come from another position of the file, with the same material and king zones as the side to
/// move sees them, else the same material, else as many men; never one that shares most squares (that is the same game).
/// From the discovery study.
struct Twin {
    recs: Vec<Rec>,
    by: [std::collections::HashMap<u64, Vec<u32>>; 3],
}
static TWINS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
fn twin_keys(r: &Rec) -> [u64; 3] {
    let (a, b) = (super::hot::seen(r, 0), super::hot::seen(r, 1));
    let men = a.iter().flatten().fold(0u64, |k, b| k * 11 + b.count_ones() as u64);
    let zone = |b: u64| {
        let s = b.trailing_zeros() as u64 & 63;
        (s / 8).min(3) * 2 + (s % 8) / 2
    };
    let mix = |x: u64| (x ^ x >> 31).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    [mix(men) ^ mix(1 + zone(a[0][5]) * 8 + zone(b[0][5])).rotate_left(23), mix(men), a.iter().flatten().map(|b| b.count_ones() as u64).sum()]
}
impl Twin {
    fn new(file: &str) -> Self {
        let recs: Vec<Rec> = std::fs::read(file).expect("--ap-twin").chunks_exact(32).map(|r| r.try_into().unwrap()).collect();
        let mut by: [std::collections::HashMap<u64, Vec<u32>>; 3] = Default::default();
        for (i, r) in recs.iter().enumerate() {
            for (m, k) in by.iter_mut().zip(twin_keys(r)) {
                m.entry(k).or_default().push(i as u32);
            }
        }
        Twin { recs, by }
    }
    fn of(&self, r: &Rec) -> &Rec {
        let me = super::hot::seen(r, 0);
        let n = me.iter().flatten().map(|b| b.count_ones()).sum::<u32>();
        let w = |i: usize| u64::from_le_bytes(r[i..i + 8].try_into().unwrap());
        let occ = w(0) ^ w(8).rotate_left(23);
        let h = (occ ^ occ >> 32).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        for (l, k) in twin_keys(r).into_iter().enumerate() {
            let Some(v) = self.by[l].get(&k) else { continue };
            for j in 0..6u64 {
                let d = &self.recs[v[((h ^ h >> 29).wrapping_add(j * 0x9E37_79B9) % v.len() as u64) as usize] as usize];
                let same: u32 = me.iter().flatten().zip(super::hot::seen(d, 0).iter().flatten()).map(|(a, b)| (a & b).count_ones()).sum();
                // In the opening most men stand where they stood; later, more than two thirds means the same game.
                if same * 3 <= n * 2 || n >= 28 && same + 4 <= n {
                    TWINS[l].fetch_add(1, Relaxed);
                    return d;
                }
            }
        }
        TWINS[3].fetch_add(1, Relaxed);
        &self.recs[h as usize % self.recs.len()]
    }
}

pub fn plants() -> bool {
    !opt().plant.is_empty()
}
/// What `--ap-plant` adds to the target's logit, seen from the side to move.
pub fn planted(r: &Rec) -> f32 {
    let o = opt();
    if o.plant.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    each(&super::hot::seen(r, 0), |id| {
        let g = groups()[id];
        sum += o.plant.iter().filter(|p| p.0 == g).map(|p| p.1).sum::<f32>();
    });
    sum
}
/// The group of each id.
pub fn groups() -> &'static [u32] {
    static G: OnceLock<Vec<u32>> = OnceLock::new();
    G.get_or_init(|| {
        let mut g = vec![0; ALL];
        for (i, x) in g[IDS..].iter_mut().enumerate() {
            let ((a, v), step) = (unrel()[i], |a: usize, v: usize| (v / 8 % 8 + 7 - a / 8 % 8) * 15 + v % 8 + 7 - a % 8);
            *x = (PAIR_GROUPS + (a as usize / 64 * 12 + v as usize / 64) * 225 + step(a as usize % 64, v as usize % 64)) as u32;
        }
        for a in 0..MEN {
            for b in a + 1..MEN {
                for c in 0..3 {
                    g[3 * pair_id(a, b) + c] = group(a, b, c) as u32;
                }
            }
        }
        g
    })
}

/// Attacker and victim, as men, of each relation.
fn unrel() -> &'static [(u16, u16)] {
    static U: OnceLock<Vec<(u16, u16)>> = OnceLock::new();
    U.get_or_init(|| {
        let mut u = vec![(0, 0); super::rel::FULL];
        for a in 0..MEN {
            let (ca, ka, sa) = (a / 384, a % 384 / 64, a % 64);
            let on = if ka == 0 { if sa / 8 % 7 == 0 { 0 } else { super::attacks::pawn_attacks(1 << sa, ca == 1) } } else { super::attacks::attacks(ka, sa, 0) };
            for v in (0..64).filter(|v| on >> v & 1 == 1) {
                for (cv, kv) in (0..2).flat_map(|c| (0..5).map(move |k| (c, k))) {
                    u[super::rel::index(true, ca, ka, sa, cv, kv, v)] = (a as u16, (cv * 384 + kv * 64 + v) as u16);
                }
            }
        }
        u
    })
}
/// Calls `f(number)` for every attack relation of a board as `super::hot::seen` gives it: who attacks or guards whom (no king is a victim).
#[inline]
pub fn each_rel(bb: &[[u64; 6]; 2], mut f: impl FnMut(usize)) {
    let occ = bb.iter().flatten().fold(0, |a, b| a | b);
    for ca in 0..2 {
        for ka in 0..6 {
            let mut x = bb[ca][ka];
            while x != 0 {
                let a = x.trailing_zeros() as usize;
                x &= x - 1;
                let hit = if ka == 0 { super::attacks::pawn_attacks(1 << a, ca == 1) } else { super::attacks::attacks(ka, a, occ) };
                for cv in 0..2 {
                    for kv in 0..5 {
                        let mut t = hit & bb[cv][kv];
                        while t != 0 {
                            f(super::rel::index(true, ca, ka, a, cv, kv, t.trailing_zeros() as usize));
                            t &= t - 1;
                        }
                    }
                }
            }
        }
    }
}

/// Rows of both sides of a record.
pub fn rows_of(r: &Rec, out: &mut [[u32; MOST]; 2]) -> [usize; 2] {
    let o = opt();
    let r = o.twin.as_ref().map_or(r, |t| t.of(r));
    let mut n = [0; 2];
    for p in 0..2 {
        each(&super::hot::seen(r, p), |id| {
            let x = o.row[if o.flat { id - id % 3 } else { id }];
            out[p][n[p]] = x;
            n[p] += (x != NONE) as usize;
        });
        if o.pool {
            each_rel(&super::hot::seen(r, p), |i| {
                let x = o.row[IDS + i];
                if x != NONE && n[p] < MOST {
                    out[p][n[p]] = x;
                    n[p] += 1;
                }
            });
        }
    }
    n
}

// ---------------------------------------------------------------- state

/// Rows with their AdamW state. `n`: how often each row has occurred; `last`: the step when it last did.
struct Rows {
    w: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    n: Vec<u32>,
    last: Vec<u32>,
}
impl Rows {
    fn new(rows: usize, width: usize) -> Self {
        let z = || big(rows * width);
        Rows { w: z(), m: z(), v: z(), n: vec![0; rows], last: vec![0; rows] }
    }
}
/// Zeros, in huge pages where Linux gives them on request.
fn big(n: usize) -> Vec<f32> {
    let v = vec![0.0f32; n];
    #[cfg(target_os = "linux")]
    if n > 1 << 20 {
        extern "C" {
            fn madvise(p: *mut u8, n: usize, a: i32) -> i32;
        }
        let a = (v.as_ptr() as usize + 4095) & !4095;
        // SAFETY: whole pages inside the allocation; a hint only (MADV_HUGEPAGE).
        unsafe { madvise(a as *mut u8, (n * 4 - 4096) & !4095, 14) };
    }
    v
}

pub struct State {
    own: Rows,
    grp: Option<Rows>,
    step: u32,
    lr: f32,
    /// Running mean of the squared slopes, and the pull of `--ap-ridge` that follows from it.
    d2: f64,
    pull: f32,
    /// Per (sample, side) the first of its facts in `list`, and the facts (after `begin`: numbers in `dense`).
    off: Vec<u32>,
    list: Vec<u32>,
    /// Rows that occur, in rising order; first of each row's `occ`; the (sample, side)s by row.
    used: Vec<u32>,
    first: Vec<u32>,
    occ: Vec<u32>,
    dense: Vec<f32>,
    /// Row -> its number in `used`.
    num: Vec<u32>,
    hist: Vec<Vec<u32>>,
    /// `--ap-score`: for each row its three sums, and the positions.
    sums: Vec<[f64; 3]>,
    seen: u64,
    /// Slopes of every (sample, side).
    d: Vec<f32>,
}
struct Cell(UnsafeCell<Option<State>>);
unsafe impl Sync for Cell {}
static STATE: Cell = Cell(UnsafeCell::new(None));
/// The rounded rows that `value` reads (validation, `eval`).
static TABLE: std::sync::RwLock<Vec<f32>> = std::sync::RwLock::new(Vec::new());

/// SAFETY of all uses: one trainer a process; `begin` and `finish` run alone on it; between them `add` reads and `keep`
/// writes places of its own sample only.
#[allow(clippy::mut_from_ref)]
unsafe fn state() -> &'static mut State {
    (*STATE.0.get()).get_or_insert_with(|| {
        let (o, r) = (opt(), opt().ids.len());
        State { own: Rows::new(r, 2 * o.c), grp: o.shared.then(|| Rows::new(GROUPS, 2 * o.c)), step: 0, lr: 0.0, d2: 0.0, pull: 0.0, off: Vec::new(), list: Vec::new(), used: Vec::new(), first: Vec::new(), occ: Vec::new(), dense: Vec::new(), num: vec![NONE; r], hist: Vec::new(), sums: Vec::new(), seen: 0, d: Vec::new() }
    })
}

#[derive(Clone, Copy)]
struct P<T>(*mut T);
unsafe impl<T> Send for P<T> {}
unsafe impl<T> Sync for P<T> {}
impl<T> P<T> {
    #[inline(always)]
    fn at(&self, i: usize) -> *mut T {
        self.0.wrapping_add(i)
    }
    #[allow(clippy::mut_from_ref)]
    #[inline(always)]
    unsafe fn s(&self, i: usize, n: usize) -> &mut [T] {
        std::slice::from_raw_parts_mut(self.0.add(i), n)
    }
}
#[inline(always)]
fn fetch(p: *const f32, n: usize) {
    #[cfg(target_arch = "x86_64")]
    for k in (0..n).step_by(16) {
        // SAFETY: a hint; never faults.
        unsafe { std::arch::x86_64::_mm_prefetch(p.wrapping_add(k) as *const i8, std::arch::x86_64::_MM_HINT_T0) };
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = (p, n);
}

/// The batch's facts, sorted, and the rows that occur.
pub fn begin(pool: &Pool, recs: &[Rec]) {
    let o = opt();
    let wd = 2 * o.c;
    // SAFETY: see `state`.
    let st = unsafe { state() };
    let rows = o.ids.len();
    const PARTS: usize = 16;
    let part = |k: usize| recs.len() * k / PARTS;
    // Facts, counted by row for each part of the batch.
    st.hist.resize_with(PARTS, Vec::new);
    let mut lists: Vec<(Vec<u32>, Vec<u32>)> = vec![Default::default(); PARTS];
    {
        let (h, l) = (P(st.hist.as_mut_ptr()), P(lists.as_mut_ptr()));
        par_units(pool, PARTS, &|k| unsafe {
            let (h, (off, list)) = (&mut *h.at(k), &mut *l.at(k));
            h.clear();
            h.resize(rows, 0);
            let mut out = [[0u32; MOST]; 2];
            for r in &recs[part(k)..part(k + 1)] {
                let n = rows_of(r, &mut out);
                for p in 0..2 {
                    off.push(list.len() as u32);
                    for &x in &out[p][..n[p]] {
                        h[x as usize] += 1;
                    }
                    list.extend_from_slice(&out[p][..n[p]]);
                }
            }
        });
    }
    let total: usize = lists.iter().map(|l| l.1.len()).sum();
    (st.used, st.first) = (Vec::with_capacity(st.used.len() + 1000), Vec::with_capacity(st.used.len() + 1001));
    let mut at = 0u32;
    for r in 0..rows {
        let a = at;
        for h in &mut st.hist {
            let n = h[r];
            h[r] = at;
            at += n;
        }
        if at > a {
            st.num[r] = st.used.len() as u32;
            st.used.push(r as u32);
            st.first.push(a);
        }
    }
    st.first.push(at);
    st.list.resize(total, 0);
    st.occ.resize(total, 0);
    st.off.resize(2 * recs.len() + 1, 0);
    let mut base = vec![0usize; PARTS + 1];
    for k in 0..PARTS {
        base[k + 1] = base[k] + lists[k].1.len();
    }
    st.off[2 * recs.len()] = total as u32;
    {
        let (off, list, occ, h, num, base, lists) = (P(st.off.as_mut_ptr()), P(st.list.as_mut_ptr()), P(st.occ.as_mut_ptr()), P(st.hist.as_mut_ptr()), &st.num, &base, &lists);
        par_units(pool, PARTS, &|k| unsafe {
            let (o, l) = &lists[k];
            let h = &mut *h.at(k);
            let s0 = 2 * part(k);
            for i in 0..o.len() {
                let (a, e) = (o[i] as usize, o.get(i + 1).map_or(l.len(), |&x| x as usize));
                *off.at(s0 + i) = (base[k] + a) as u32;
                for j in a..e {
                    let r = l[j] as usize;
                    *list.at(base[k] + j) = num[r];
                    *occ.at(h[r] as usize) = (s0 + i) as u32;
                    h[r] += 1;
                }
            }
        });
    }
    // The rows that the forward pass reads.
    if st.dense.len() < st.used.len() * wd {
        st.dense = big((st.used.len() * 5 / 4 * wd).min(rows * wd));
    }
    let (dense, used, own, grp) = (P(st.dense.as_mut_ptr()), &st.used, &st.own, &st.grp);
    par_units(pool, used.len().div_ceil(1024), &|u| unsafe {
        for i in u * 1024..((u + 1) * 1024).min(used.len()) {
            let r = used[i] as usize;
            let (d, w) = (dense.s(i * wd, wd), &own.w[r * wd..(r + 1) * wd]);
            match grp {
                Some(g) => {
                    let k = groups()[o.ids[r] as usize] as usize;
                    for ((d, w), s) in d.iter_mut().zip(w).zip(&g.w[k * wd..(k + 1) * wd]) {
                        *d = (w + s).clamp(-BOX, BOX);
                    }
                }
                None => d.copy_from_slice(w),
            }
        }
    });
    st.d.resize(2 * recs.len() * wd, 0.0);
    // SAFETY: no thread is between `add` and `keep` now.
    unsafe { *VIEW.0.get() = View { off: st.off.as_ptr(), samples: recs.len(), list: st.list.as_ptr(), facts: total, dense: st.dense.as_ptr(), rows: st.used.len(), d: st.d.as_mut_ptr() } };
}

/// The places of the batch that `add` reads and `keep` writes, from many threads at once: pointers that `begin` takes, so that no thread makes a
/// reference to the whole `State` while others use it. Good until the next `begin`; `finish` runs after the last `keep`.
#[derive(Clone, Copy)]
struct View {
    off: *const u32,
    samples: usize,
    list: *const u32,
    facts: usize,
    dense: *const f32,
    rows: usize,
    d: *mut f32,
}
struct ViewCell(UnsafeCell<View>);
unsafe impl Sync for ViewCell {}
static VIEW: ViewCell = ViewCell(UnsafeCell::new(View { off: std::ptr::null(), samples: 0, list: std::ptr::null(), facts: 0, dense: std::ptr::null(), rows: 0, d: std::ptr::null_mut() }));

/// Adds the facts of sample `i` of the batch to its accumulators (2H).
#[inline]
pub fn add(i: usize, h: usize, acc: &mut [f32]) {
    let (c, at) = (opt().c, opt().at);
    // SAFETY: written by `begin` alone, before the threads that call this start; nothing writes these three until the next `begin`.
    let v = unsafe { *VIEW.0.get() };
    assert!(i < v.samples);
    let (off, list, dense) = unsafe { (std::slice::from_raw_parts(v.off, 2 * v.samples + 1), std::slice::from_raw_parts(v.list, v.facts), std::slice::from_raw_parts(v.dense, v.rows * 2 * c)) };
    let mut sum = [0.0f32; 1024];
    for side in 0..2 {
        let s = &mut sum[..2 * c];
        s.fill(0.0);
        let l = &list[off[2 * i + side] as usize..off[2 * i + side + 1] as usize];
        for (k, &x) in l.iter().enumerate() {
            if let Some(&y) = l.get(k + 12) {
                fetch(dense.as_ptr().wrapping_add(y as usize * 2 * c), 2 * c);
            }
            let row = &dense[x as usize * 2 * c..(x as usize + 1) * 2 * c];
            for (x, y) in s.iter_mut().zip(row) {
                *x += *y;
            }
        }
        spread(s, c, at, h, &mut acc[side * h..(side + 1) * h]);
    }
}
fn spread(s: &[f32], c: usize, at: usize, h: usize, acc: &mut [f32]) {
    for half in 0..2 {
        for (x, y) in acc[half * h / 2 + at..][..c].iter_mut().zip(&s[half * c..][..c]) {
            *x += *y;
        }
    }
}
/// Keeps the slopes (2H) of sample `i`.
#[inline]
pub fn keep(i: usize, h: usize, dacc: &[f32]) {
    let (c, at) = (opt().c, opt().at);
    // SAFETY: as in `add`.
    let v = unsafe { *VIEW.0.get() };
    assert!(i < v.samples);
    let d = P(v.d);
    for side in 0..2 {
        for half in 0..2 {
            // SAFETY: this sample's own places, `begin` made room.
            unsafe { d.s(((2 * i + side) * 2 + half) * c, c) }.copy_from_slice(&dacc[side * h + half * h / 2 + at..][..c]);
        }
    }
}

/// Draws a row to zero: the ridge's step, as exact decay, for the steps since it last occurred.
#[inline(always)]
fn pull(w: &mut [f32], vs: f32, wd: usize, n: u32, by: f32) {
    let c2 = 1.0 - 0.999f32.powi(n.min(1 << 20) as i32);
    let f = (-by / ((vs / c2 / wd as f32).sqrt() + 1e-8)).exp();
    w.iter_mut().for_each(|x| *x *= f);
}
/// `bill` in units of slope times rate; `vs`: sum of the row's second moments after `n` steps.
#[inline(always)]
fn shorten(w: &mut [f32], vs: f32, wd: usize, n: u32, bill: f32) {
    let size = w.iter().map(|x| x * x).sum::<f32>().sqrt();
    let c2 = 1.0 - 0.999f32.powi(n.min(1 << 20) as i32);
    let cut = bill / ((vs / c2 / wd as f32).sqrt() + 1e-8);
    let f = if size > cut { 1.0 - cut / size } else { 0.0 };
    w.iter_mut().for_each(|x| *x *= f);
}

struct Hyper {
    lr: f32,
    pull: f32,
    step: u32,
}
/// One Adam step of row `r`, with slope `g` of the mean loss; `charge`: lambda times price. `with`: the group row that is
/// added to it (the sum stays in the box).
#[inline(always)]
unsafe fn adam(h: &Hyper, w: &mut [f32], m: &mut [f32], v: &mut [f32], n: &mut u32, last: &mut u32, g: &[f32], charge: f32, with: Option<&[f32]>) {
    *n += 1;
    let (c1, c2) = (1.0 - 0.9f32.powi((*n).min(1 << 20) as i32), 1.0 - 0.999f32.powi((*n).min(1 << 20) as i32));
    let (ic1, ic2) = (1.0 / c1, 1.0 / c2);
    let mut vs = 0.0;
    for k in 0..g.len() {
        m[k] = 0.9 * m[k] + 0.1 * g[k];
        v[k] = 0.999 * v[k] + 0.001 * g[k] * g[k];
        vs += v[k];
        w[k] = (w[k] - h.lr * (m[k] * ic1) / ((v[k] * ic2).sqrt() + 1e-8)).clamp(-BOX, BOX);
    }
    if let Some(s) = with {
        for (w, s) in w.iter_mut().zip(s) {
            *w = (*w + s).clamp(-BOX, BOX) - s;
        }
    }
    if h.pull > 0.0 {
        pull(w, vs, g.len(), *n, h.lr * h.pull * (h.step - *last) as f32);
    }
    if charge > 0.0 {
        // Group lasso: the row gets shorter by what the steps since it last occurred cost, in the units of its own steps.
        shorten(w, vs, g.len(), *n, h.lr * charge * (h.step - *last) as f32);
    }
    *last = h.step;
}

/// The step of every row that occurred.
pub fn finish(pool: &Pool, n: usize, lr: f32, loss: &[f32]) {
    let o = opt();
    let wd = 2 * o.c;
    // SAFETY: see `state`.
    let st = unsafe { state() };
    if o.score.is_some() {
        assert!(lr == 0.0 && st.grp.is_none(), "--ap-score: with --lr 0 --lr-end 0 and no --ap-shared");
        st.sums.resize(o.ids.len(), [0.0; 3]);
        st.seen += n as u64;
        let (used, first, occ, d, w, sums) = (&st.used, &st.first, &st.occ, &st.d, &st.own.w, P(st.sums.as_mut_ptr()));
        par_units(pool, used.len().div_ceil(256), &|u| unsafe {
            for i in u * 256..((u + 1) * 256).min(used.len()) {
                let r = used[i] as usize;
                let (w, s) = (&w[r * wd..(r + 1) * wd], &mut *sums.at(r));
                for &x in &occ[first[i] as usize..first[i + 1] as usize] {
                    let t = d[x as usize * wd..(x as usize + 1) * wd].iter().zip(w).map(|(a, b)| a * b).sum::<f32>() as f64;
                    // The slope is 2 err p (1 - p) times the output's, so the output's own change is t / that, and the loss gains
                    // (p (1 - p))^2 times its square: t^2 / (4 err^2).
                    let e = loss[x as usize / 2] as f64;
                    s[0] += 1.0;
                    s[1] -= t;
                    s[2] += if e > 1e-10 { t * t / (4.0 * e) } else { 0.0 };
                }
            }
        });
        return;
    }
    st.step += 1;
    st.lr = lr;
    if o.ridge > 0.0 {
        // In the samples' order, so the same with any number of threads.
        let now = st.d[..2 * n * wd].iter().map(|x| (x * x) as f64).sum::<f64>() / (2 * n * wd) as f64;
        st.d2 = if st.step == 1 { now } else { 0.99 * st.d2 + 0.01 * now };
        st.pull = st.d2 as f32 * pull_by();
    }
    let hy = Hyper { lr, pull: st.pull, step: st.step };
    let inv = 1.0 / n as f32;
    // Units of about as many facts.
    let total = st.occ.len();
    let units = 64.min(st.used.len().max(1));
    let cut: Vec<usize> = (0..=units).map(|u| if u == units { st.used.len() } else { st.first[..st.used.len()].partition_point(|&x| (x as usize) < total * u / units) }).collect();
    let mut gg: Vec<std::collections::BTreeMap<u32, Vec<f32>>> = vec![Default::default(); units];
    {
        let (used, first, occ, d, grp) = (&st.used, &st.first, &st.occ, &st.d, &st.grp);
        let (w, m, v, cn, la, gp) = (P(st.own.w.as_mut_ptr()), P(st.own.m.as_mut_ptr()), P(st.own.v.as_mut_ptr()), P(st.own.n.as_mut_ptr()), P(st.own.last.as_mut_ptr()), P(gg.as_mut_ptr()));
        par_units(pool, units, &|u| unsafe {
            let gg = &mut *gp.at(u);
            let mut g = [0.0f32; 1024];
            let g = &mut g[..wd];
            for i in cut[u]..cut[u + 1] {
                let r = used[i] as usize;
                if let Some(&y) = used.get(i + 2) {
                    for p in [w.at(y as usize * wd), m.at(y as usize * wd), v.at(y as usize * wd)] {
                        fetch(p, wd);
                    }
                }
                g.fill(0.0);
                let l = &occ[first[i] as usize..first[i + 1] as usize];
                for (k, &x) in l.iter().enumerate() {
                    if let Some(&y) = l.get(k + 8) {
                        fetch(d.as_ptr().wrapping_add(y as usize * wd), wd);
                    }
                    for (a, b) in g.iter_mut().zip(&d[x as usize * wd..(x as usize + 1) * wd]) {
                        *a += *b;
                    }
                }
                g.iter_mut().for_each(|x| *x *= inv);
                let with = grp.as_ref().map(|q| {
                    let k = groups()[o.ids[r] as usize] as usize;
                    gg.entry(k as u32).or_insert_with(|| vec![0.0; wd]).iter_mut().zip(g.iter()).for_each(|(a, b)| *a += *b);
                    &q.w[k * wd..(k + 1) * wd]
                });
                let charge = if o.lambda > 0.0 { o.lambda * o.price[r] } else { 0.0 };
                adam(&hy, w.s(r * wd, wd), m.s(r * wd, wd), v.s(r * wd, wd), &mut *cn.at(r), &mut *la.at(r), g, charge, with);
            }
        });
    }
    if let Some(q) = &mut st.grp {
        // Units in order: the same sums with any number of threads.
        let mut all: std::collections::BTreeMap<u32, Vec<f32>> = Default::default();
        for x in gg {
            for (k, g) in x {
                match all.entry(k) {
                    std::collections::btree_map::Entry::Vacant(e) => drop(e.insert(g)),
                    std::collections::btree_map::Entry::Occupied(mut e) => e.get_mut().iter_mut().zip(&g).for_each(|(a, b)| *a += *b),
                }
            }
        }
        let all: Vec<(u32, Vec<f32>)> = all.into_iter().collect();
        let (w, m, v, cn, la) = (P(q.w.as_mut_ptr()), P(q.m.as_mut_ptr()), P(q.v.as_mut_ptr()), P(q.n.as_mut_ptr()), P(q.last.as_mut_ptr()));
        par_units(pool, all.len().div_ceil(256), &|u| unsafe {
            for (k, g) in &all[u * 256..((u + 1) * 256).min(all.len())] {
                let k = *k as usize;
                adam(&hy, w.s(k * wd, wd), m.s(k * wd, wd), v.s(k * wd, wd), &mut *cn.at(k), &mut *la.at(k), g, 0.0, None);
            }
        });
    }
}

// ---------------------------------------------------------------- files and values

fn path(net: &Path) -> std::path::PathBuf {
    let mut s = net.as_os_str().to_owned();
    s.push(".ap");
    s.into()
}
/// For the CUDA trainer: the rows to start from; what it has trained; one step of a row, for its checks.
pub fn start_rows() -> &'static [f32] {
    // SAFETY: see `state`.
    unsafe { &state().own.w }
}
pub fn put(w: Vec<f32>, n: Vec<u32>, group: Option<Vec<f32>>) {
    // SAFETY: see `state`.
    let st = unsafe { state() };
    (st.own.w, st.own.n) = (w, n);
    if let (Some(g), Some(w)) = (&mut st.grp, group) {
        g.w = w;
    }
}
#[allow(clippy::too_many_arguments)]
pub fn adam_once(lr: f32, w: &mut [f32], m: &mut [f32], v: &mut [f32], n: &mut u32, g: &[f32], with: Option<&[f32]>, pull: f32, missed: u32) {
    // SAFETY: slices of one length.
    unsafe { adam(&Hyper { lr, pull, step: missed }, w, m, v, n, &mut 0, g, 0.0, with) }
}
/// The pull of `--ap-ridge` for a mean squared slope of 1.
pub fn pull_by() -> f32 {
    opt().ridge / (2.0 * ERR2) / TOTAL.load(Relaxed) as f32
}
pub fn put_ridge(v: Vec<f32>, last: Vec<u32>, step: u32, lr: f32, pull: f32) {
    // SAFETY: see `state`.
    let st = unsafe { state() };
    (st.own.v, st.own.last, st.step, st.lr, st.pull) = (v, last, step, lr, pull);
}
/// Rounds the rows as a file holds them, for `value`, and writes `<net>.ap` if a name is given.
pub fn export(net: Option<&Path>) {
    if !on() {
        return;
    }
    let o = opt();
    let wd = 2 * o.c;
    // SAFETY: see `state`.
    let st = unsafe { state() };
    if let Some(f) = &o.score {
        std::fs::write(f, st.sums.iter().flatten().copied().chain([st.seen as f64]).flat_map(f64::to_le_bytes).collect::<Vec<u8>>()).unwrap();
        println!("all pairs: scores of {} rows over {} positions", st.sums.len(), st.seen);
        return;
    }
    let mut t = TABLE.write().unwrap();
    t.resize(o.ids.len() * wd, 0.0);
    let mut zero = 0;
    for (r, t) in t.chunks_exact_mut(wd).enumerate() {
        t.copy_from_slice(&st.own.w[r * wd..(r + 1) * wd]);
        if o.lambda > 0.0 && st.own.n[r] > 0 {
            // What the row still owes since it last occurred.
            let vs = st.own.v[r * wd..(r + 1) * wd].iter().sum::<f32>();
            shorten(t, vs, wd, st.own.n[r], st.lr * o.lambda * o.price[r] * (st.step - st.own.last[r]) as f32);
        }
        if st.pull > 0.0 && st.own.n[r] > 0 {
            let vs = st.own.v[r * wd..(r + 1) * wd].iter().sum::<f32>();
            pull(t, vs, wd, st.own.n[r], st.lr * st.pull * (st.step - st.own.last[r]) as f32);
        }
        // A row that never occurred says nothing, whatever its group does.
        if let (Some(g), true) = (&st.grp, st.own.n[r] > 0) {
            let k = groups()[o.ids[r] as usize] as usize;
            t.iter_mut().zip(&g.w[k * wd..(k + 1) * wd]).for_each(|(a, b)| *a += *b);
        }
        t.iter_mut().for_each(|x| *x = (*x * QA).round().clamp(-127.0, 127.0) / QA);
        zero += t.iter().all(|&x| x == 0.0) as usize;
    }
    println!("all pairs: {} rows, {zero} of them zero, {} seen in the last batch, mean squared slope {:.3e}", o.ids.len(), st.used.len(), st.d2);
    if let Some(n) = net {
        std::fs::write(path(n), t.iter().map(|x| (x * QA).round() as i8 as u8).collect::<Vec<u8>>()).unwrap();
        if o.twin.is_some() {
            println!("twins: material and kings, material, men, none: {TWINS:?}");
        }
    }
}
/// Reads `<net>.ap`, for `value` and, with `start`, as the start of a training.
pub fn load(net: &Path, start: bool) {
    if !on() {
        return;
    }
    let want = opt().ids.len() * 2 * opt().c;
    let Ok(b) = std::fs::read(path(net)) else {
        println!("all pairs: no {}, rows at zero", path(net).display());
        *TABLE.write().unwrap() = vec![0.0; want];
        return;
    };
    let (wd, full) = (2 * opt().c, b.len() == opt().row.len() * 2 * opt().c);
    assert!(b.len() == want || full, "{}: {} bytes, not {want}", path(net).display(), b.len());
    // A file of all rows also serves a list.
    let t: Vec<f32> = if b.len() == want {
        b.iter().map(|&x| x as i8 as f32 / QA).collect()
    } else {
        opt().ids.iter().flat_map(|&i| b[i as usize * wd..(i as usize + 1) * wd].iter().map(|&x| x as i8 as f32 / QA)).collect()
    };
    println!("all pairs: {} rows from {}", t.len() / wd, path(net).display());
    if start {
        // SAFETY: see `state`.
        unsafe { state() }.own.w.copy_from_slice(&t);
    }
    *TABLE.write().unwrap() = t;
}
/// Adds the rounded rows of a record to accumulators (2H).
pub fn value(r: &Rec, h: usize, acc: &mut [f32]) {
    thread_local! {
        static SEEN: UnsafeCell<[[u32; MOST]; 2]> = const { UnsafeCell::new([[0; MOST]; 2]) };
    }
    let (c, at) = (opt().c, opt().at);
    let t = TABLE.read().unwrap();
    if t.is_empty() {
        return;
    }
    SEEN.with(|o| {
        // SAFETY: this thread's own.
        let o = unsafe { &mut *o.get() };
        let n = rows_of(r, o);
        for side in 0..2 {
            let mut s = [0.0f32; 1024];
            for &x in &o[side][..n[side]] {
                for (a, b) in s[..2 * c].iter_mut().zip(&t[x as usize * 2 * c..(x as usize + 1) * 2 * c]) {
                    *a += *b;
                }
            }
            spread(&s, c, at, h, &mut acc[side * h..(side + 1) * h]);
        }
    })
}

/// `ap-groups --net N --val F --labels L [--n 300000] [--threads 4]` with the net's switches: what whole groups of facts are worth in a finished net. L: for
/// each id its group (u16, 65535: none). For each group a line: the mean loss without its rows, and with its rows alone of all pairs; before them the loss with all and
/// with none; all at the output scale that is best with all rows. Then for each group the spread of both differences over blocks of 4,096 positions in a row (standard errors).
pub fn cmd_groups(args: &[String]) {
    use super::*;
    let get = |n: &str| args.iter().position(|a| a == n).map(|i| args[i + 1].clone());
    let kl = KingLayout::by_name("kb8m");
    let net = std::path::PathBuf::from(get("--net").unwrap());
    let (p, sh) = load_net(&net, 8, kl.kb());
    load(&net, false);
    let recs = read_recs(Path::new(&get("--val").unwrap()));
    let recs: Vec<Rec> = recs.into_iter().take(get("--n").map_or(300_000, |x| x.parse().unwrap())).collect();
    let label: Vec<u16> = std::fs::read(get("--labels").unwrap()).unwrap().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    assert_eq!(label.len(), opt().row.len(), "--labels");
    let of: Vec<u16> = opt().ids.iter().map(|&i| label[i as usize]).collect();
    let g = label.iter().filter(|&&x| x != u16::MAX).map(|&x| x as usize + 1).max().unwrap();
    let (c, at, h, wd) = (opt().c, opt().at, sh.h, 2 * opt().c);
    let table = TABLE.read().unwrap().clone();
    // For each position: target, outputs with all, with none, without each group, with each alone (the last two only where the group occurs).
    let part = |rs: &[Rec]| -> Vec<(f32, f32, f32, Vec<(u16, f32, f32)>)> {
        let (mut acc, mut rows, mut out) = (vec![0.0f32; 2 * h], Box::new([[0u32; MOST]; 2]), Vec::new());
        for r in rs {
            let s = decode(r, 0.5, 8, false, kl);
            let all = forward(&p, sh, &s, &mut acc);
            let n = rows_of(r, &mut rows);
            let mut sums: std::collections::BTreeMap<u16, Vec<f32>> = Default::default();
            let mut total = vec![0.0f32; 2 * wd];
            for side in 0..2 {
                for &x in &rows[side][..n[side]] {
                    let w = &table[x as usize * wd..(x as usize + 1) * wd];
                    total[side * wd..][..wd].iter_mut().zip(w).for_each(|(a, b)| *a += *b);
                    if of[x as usize] != u16::MAX {
                        sums.entry(of[x as usize]).or_insert_with(|| vec![0.0; 2 * wd])[side * wd..][..wd].iter_mut().zip(w).for_each(|(a, b)| *a += *b);
                    }
                }
            }
            let with = |d: &dyn Fn(usize) -> f32| {
                let mut a = acc.clone();
                for side in 0..2 {
                    for k in 0..wd {
                        a[side * h + k / c * (h / 2) + at + k % c] += d(side * wd + k);
                    }
                }
                after_acc(&p, sh, &s, &a)
            };
            let none = with(&|i| -total[i]);
            let gs = sums.iter().map(|(&g, v)| (g, with(&|i| -v[i]), with(&|i| v[i] - total[i]))).collect();
            out.push((s.target, all, none, gs));
        }
        out
    };
    let threads: usize = get("--threads").map_or(4, |x| x.parse().unwrap());
    let all: Vec<_> = std::thread::scope(|sc| {
        let hs: Vec<_> = recs.chunks(recs.len().div_ceil(threads)).map(|r| sc.spawn(|| part(r))).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let e = |o: f32, t: f32, f: f32| ((sigmoid(o * f) - t) as f64).powi(2);
    let f = (60..130).map(|k| k as f32 / 100.0).min_by(|a, b| all.iter().map(|x| e(x.1, x.0, *a)).sum::<f64>().total_cmp(&all.iter().map(|x| e(x.1, x.0, *b)).sum::<f64>())).unwrap();
    let n = all.len() as f64;
    println!("scale {f}\nall {:.7}\nnone {:.7}", all.iter().map(|x| e(x.1, x.0, f)).sum::<f64>() / n, all.iter().map(|x| e(x.2, x.0, f)).sum::<f64>() / n);
    let blocks = all.len().div_ceil(4096);
    let mut d = vec![[0.0f64; 2]; g * blocks];
    for (i, (t, a, z, gs)) in all.iter().enumerate() {
        for &(q, without, alone) in gs {
            let x = &mut d[q as usize * blocks + i / 4096];
            x[0] += e(without, *t, f) - e(*a, *t, f);
            x[1] += e(*z, *t, f) - e(alone, *t, f);
        }
    }
    for q in 0..g {
        let s = |k: usize| {
            let v: Vec<f64> = d[q * blocks..(q + 1) * blocks].iter().map(|x| x[k]).collect();
            let m = v.iter().sum::<f64>();
            (m / n, (v.iter().map(|x| (x - m / blocks as f64).powi(2)).sum::<f64>()).sqrt() / n)
        };
        let (a, b) = (s(0), s(1));
        println!("{q}\t{:.3e}\t{:.1e}\t{:.3e}\t{:.1e}", a.0, a.1, b.0, b.1);
    }
}

/// `ap-count FILE N`: how often each id and each group holds in N positions of a file (32-byte records), as text for the
/// groups with 1,000 cases or more, and the active facts a side.
pub fn cmd_count(args: &[String]) {
    let recs = super::read_recs_n(Path::new(&args[0]), args[1].parse().unwrap());
    let n = vec![0u64; GROUPS].into_iter().map(AtomicU64::new).collect::<Vec<_>>();
    let all = AtomicUsize::new(0);
    let seen = (0..IDS).map(|_| AtomicU32::new(0)).collect::<Vec<_>>();
    for r in &recs {
        for p in 0..2 {
            each(&super::hot::seen(r, p), |id| {
                n[groups()[id] as usize].fetch_add(1, Relaxed);
                seen[id].fetch_add(1, Relaxed);
                all.fetch_add(1, Relaxed);
            });
        }
    }
    for (g, x) in n.iter().enumerate() {
        if x.load(Relaxed) >= 1000 {
            println!("{g}\t{}", x.load(Relaxed));
        }
    }
    eprintln!("{} positions, {:.1} facts a side, {} ids seen", recs.len(), all.load(Relaxed) as f64 / 2.0 / recs.len() as f64, seen.iter().filter(|x| x.load(Relaxed) > 0).count());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(pair_id(766, 767) * 3 + 3, IDS);
        for (a, b) in [(0, 1), (0, 767), (5, 700), (383, 384), (766, 767)] {
            assert_eq!(unpair(3 * pair_id(a, b) + 2), (a, b, 2));
        }
        assert!(groups().iter().all(|&g| (g as usize) < GROUPS));
    }

    /// Facts of random boards against a count by walking the squares.
    #[test]
    fn facts() {
        let mut x = 88172645463325252u64;
        let mut rnd = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..300 {
            let (mut bb, mut on, n) = ([[0u64; 6]; 2], Vec::<(usize, usize)>::new(), rnd() % 31 + 2);
            while on.len() < n as usize {
                let (c, k, s) = (rnd() as usize % 2, rnd() as usize % 6, rnd() as usize % 64);
                if on.iter().all(|o| o.1 != s) {
                    on.push((c * 384 + k * 64 + s, s));
                    bb[c][k] |= 1 << s;
                }
            }
            on.sort();
            let mut want = Vec::new();
            for i in 0..on.len() {
                for j in i + 1..on.len() {
                    let (a, b) = (on[i], on[j]);
                    if (a.0 / 64) % 6 == 0 && (b.0 / 64) % 6 == 0 {
                        continue;
                    }
                    let (dx, dy) = ((b.1 % 8) as i32 - (a.1 % 8) as i32, (b.1 / 8) as i32 - (a.1 / 8) as i32);
                    let mut c = 0;
                    if dx == 0 || dy == 0 || dx.abs() == dy.abs() {
                        let (mut f, mut r) = ((a.1 % 8) as i32 + dx.signum(), (a.1 / 8) as i32 + dy.signum());
                        while (f, r) != ((b.1 % 8) as i32, (b.1 / 8) as i32) {
                            c += on.iter().any(|o| o.1 as i32 == r * 8 + f) as usize;
                            f += dx.signum();
                            r += dy.signum();
                        }
                    }
                    want.push(3 * pair_id(a.0, b.0) + c.min(2));
                }
            }
            let mut got = Vec::new();
            each(&bb, |i| got.push(i));
            got.sort();
            want.sort();
            assert_eq!(got, want);
        }
    }

    /// Process-wide state, so each case runs in a child.
    #[test]
    fn gradients() {
        for mode in ["", "--ap-shared", "--ap-shared --ap-flat --ap-rel --ap-mute-rel --ap-at 0"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "allpairs::tests::child", "--ignored", "--test-threads", "1"]).env("NNUE_AP_CHILD", mode).output().unwrap();
            assert!(o.status.success(), "{mode}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        }
    }

    #[test]
    #[ignore = "run by gradients in a child process"]
    fn child() {
        use crate::{batch::BatchTrainer, *};
        let Ok(mode) = std::env::var("NNUE_AP_CHILD") else { return };
        rel::set(2, 32);
        let mut a: Vec<String> = ["--ap", "16"].map(String::from).to_vec();
        a.extend(mode.split_whitespace().map(String::from));
        take(&mut a, 16);
        assert!(a.is_empty());
        let kl = KingLayout::by_name("kb8m");
        let sh = Shape { h: 64, buckets: 8, kb: kl.kb(), hd: 3 };
        let mut rng = Rng::new(7);
        let mut p = init_params(sh, &mut rng);
        p[sh.ft_b()..sh.out_w()].fill(0.3);
        let (recs, mirror) = crate::tests::test_recs(130);
        if opt().pool {
            // The pool's relations are those of the ordinary rows, by another path: board turned first, then attacks.
            MUTE_OFF.with(|c| c.set(true));
            let mut some = 0;
            for (r, &m) in recs.iter().zip(&mirror) {
                let mut x = rel::Rels::NONE;
                rel::fill(&decode(r, 0.5, 8, m, kl), &mut x);
                for p in 0..2 {
                    let (mut want, mut got) = (x.f[p][..x.tri].iter().map(|&f| f as usize).collect::<Vec<_>>(), Vec::new());
                    each_rel(&hot::seen(r, p), |i| got.push(i));
                    want.sort_unstable();
                    got.sort_unstable();
                    assert_eq!(got, want);
                    some += got.len();
                }
            }
            assert!(some > 1000);
            MUTE_OFF.with(|c| c.set(false));
            let mut n: Vec<usize> = (0..rel::FULL).filter(|&i| unrel()[i] == (0, 0)).collect();
            n.dedup();
            assert!(n.is_empty(), "relations without men: {n:?}");
        }
        NO_QAT.with(|c| c.set(true));
        let st = unsafe { state() };
        for x in st.own.w.iter_mut().chain(st.grp.iter_mut().flat_map(|g| g.w.iter_mut())) {
            *x = rng.uniform(0.02);
        }
        batch::Pool::with(1, |pool| {
            let mut bt = BatchTrainer::new(sh, 64, true, 0, false);
            let mut loss = |p: &[f32]| {
                begin(pool, &recs);
                let l = bt.batch(pool, p, &recs, &mirror, 0.5, kl);
                bt.adam(pool, &mut p.to_vec(), &mut Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 }, 0.0, 0.0, 1.0); // clears the gradient
                l
            };
            // The batch's loss is that of `forward` with the same rows.
            let base = loss(&p);
            let wd = 32;
            *TABLE.write().unwrap() = (0..opt().ids.len() * wd).map(|i| (st.own.w[i] + st.grp.as_ref().map_or(0.0, |g| g.w[groups()[i / wd] as usize * wd + i % wd])).clamp(-BOX, BOX)).collect();
            let fwd = || recs.iter().zip(&mirror).map(|(r, &m)| {
                let s = decode(r, 0.5, 8, m, kl);
                let e = sigmoid(forward(&p, sh, &s, &mut vec![0.0; 128])) - s.target;
                (e * e) as f64
            }).sum::<f64>();
            assert!((base - fwd()).abs() < 1e-4 * base, "{base} {}", fwd());
            // Slopes of single rows, and of a group, against differences.
            let (used, first, occ, d) = (st.used.clone(), st.first.clone(), st.occ.clone(), st.d.clone());
            let slope = |i: usize, k: usize| occ[first[i] as usize..first[i + 1] as usize].iter().map(|&x| d[x as usize * wd + k] as f64).sum::<f64>();
            let mut by: Vec<usize> = (0..used.len() * wd).collect();
            by.sort_by(|a, b| slope(b / wd, b % wd).abs().total_cmp(&slope(a / wd, a % wd).abs()));
            for &q in &by[..24] {
                let (at, g) = (used[q / wd] as usize * wd + q % wd, slope(q / wd, q % wd));
                let mut l = [0.0; 2];
                for (l, e) in l.iter_mut().zip([4e-3, -4e-3]) {
                    st.own.w[at] += e;
                    *l = loss(&p);
                    st.own.w[at] -= e;
                }
                let num = (l[0] - l[1]) / 8e-3;
                assert!((num - g).abs() < 2e-3 + 4e-2 * num.abs(), "row {}: {num} {g}", used[q / wd]);
            }
            if st.grp.is_some() {
                let g0 = groups()[used[by[0] / wd] as usize] as usize;
                let (at, g) = (g0 * wd + by[0] % wd, (0..used.len()).filter(|&i| groups()[used[i] as usize] as usize == g0).map(|i| slope(i, by[0] % wd)).sum::<f64>());
                let mut l = [0.0; 2];
                for (l, e) in l.iter_mut().zip([4e-3, -4e-3]) {
                    st.grp.as_mut().unwrap().w[at] += e;
                    *l = loss(&p);
                    st.grp.as_mut().unwrap().w[at] -= e;
                }
                assert!(((l[0] - l[1]) / 8e-3 - g).abs() < 2e-3 + 4e-2 * g.abs(), "group {g0}: {} {g}", (l[0] - l[1]) / 8e-3);
            }
            // A step lowers the loss.
            loss(&p);
            finish(pool, recs.len(), 1e-3, &[]);
            assert!(loss(&p) < base, "{} {base}", loss(&p));
        });
    }
}
