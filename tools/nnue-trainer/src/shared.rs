//! Shared rows for the attack relations (`--rel-shared`, with `--rel full`; docs/rel-shared-cuda-2027-01-02.md).
//!
//! Relations of the same attacker, victim (kind and side of both) and step between their squares form a group. A group has
//! a row of its own, and what the forward pass reads for a relation is `clamp(own row + group row)`. So a rare relation
//! starts from what its group knows. The net file holds the sums: neither the engine nor `eval` sees any of this.
//!
//! The rules are those of the pool of relations in `allpairs.rs` on branch net-pairs-0101 (`--ap-rel --ap-shared
//! --ap-ridge K`), whose nets gained 0.45 and 0.61%:
//! - a row takes an Adam step only when it occurs in the batch, with its own count of steps (no weight decay);
//! - the group's slope is the sum of its rows' slopes, and its row takes one step a batch, after theirs, at the same rate;
//! - both stay within `--rel-clip`, and the own row is cut so that the sum does too;
//! - a relation that never occurred is exported without its group row;
//! - `--rel-ridge K` (0: off) draws a row to its group's, and the group's to zero, as if each had been seen K times there:
//!   the slope's curvature is taken as its mean square over twice the mean squared error `ERR2`.
//!
//! Own rows and their moments are where they always were in the training vector. Group rows and the counts are in `State`,
//! and next to a checkpoint in `<checkpoint>.shared`.

use super::batch::{par_units, Pool};
use super::rel::{self, FULL};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

static ON: AtomicBool = AtomicBool::new(false);
static RIDGE: AtomicU32 = AtomicU32::new(0);
/// Positions of the whole training, for `--rel-ridge`.
pub static TOTAL: AtomicU64 = AtomicU64::new(0);
const ERR2: f32 = 0.0225;

pub fn set(on: bool, ridge: f32) {
    assert!(ridge >= 0.0, "--rel-ridge");
    ON.store(on, Relaxed);
    RIDGE.store(ridge.to_bits(), Relaxed);
}
#[inline(always)]
pub fn on() -> bool {
    ON.load(Relaxed)
}
pub fn ridge() -> f32 {
    f32::from_bits(RIDGE.load(Relaxed))
}
/// The pull of `--rel-ridge` for a mean squared slope of 1.
pub fn pull_by() -> f32 {
    if ridge() == 0.0 {
        return 0.0;
    }
    ridge() / (2.0 * ERR2) / TOTAL.load(Relaxed) as f32
}

/// The groups: `of[row]`, and each group's rows `rows[first[g]..first[g + 1]]` in rising order.
pub struct Groups {
    pub of: Vec<u32>,
    pub first: Vec<u32>,
    pub rows: Vec<u32>,
}
impl Groups {
    pub fn len(&self) -> usize {
        self.first.len() - 1
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
pub fn groups() -> &'static Groups {
    static G: OnceLock<Groups> = OnceLock::new();
    G.get_or_init(|| {
        let mut by: std::collections::BTreeMap<usize, Vec<u32>> = Default::default();
        rel::each_full(|(ca, ka, a), (cv, kv, v), row| {
            let step = (v / 8 + 7 - a / 8) * 15 + v % 8 + 7 - a % 8;
            by.entry(((ca * 6 + ka) * 10 + cv * 5 + kv) * 225 + step).or_default().push(row as u32);
        });
        let mut g = Groups { of: vec![u32::MAX; FULL], first: vec![0], rows: Vec::with_capacity(FULL) };
        for (k, mut l) in by.into_values().enumerate() {
            l.sort_unstable();
            l.iter().for_each(|&r| g.of[r as usize] = k as u32);
            g.rows.extend(l);
            g.first.push(g.rows.len() as u32);
        }
        assert!(g.rows.len() == FULL && g.of.iter().all(|&x| x != u32::MAX));
        g
    })
}

/// What the training vector does not hold.
#[derive(Clone, PartialEq, Debug)]
pub struct State {
    /// Group rows and their moments.
    pub w: Vec<f32>,
    pub m: Vec<f32>,
    pub v: Vec<f32>,
    /// For each group and each relation: steps taken, and the batch of the last one.
    pub gn: Vec<u32>,
    pub glast: Vec<u32>,
    pub n: Vec<u32>,
    pub last: Vec<u32>,
    /// Batches so far, and the rate of the last.
    pub step: u32,
    pub lr: f32,
    /// `--rel-ridge`: running mean of the squared slopes, and the pull that follows.
    pub mean: f64,
    pub pull: f32,
}
impl State {
    pub fn new(wd: usize) -> Self {
        let g = groups().len();
        let z = || vec![0.0; g * wd];
        State { w: z(), m: z(), v: z(), gn: vec![0; g], glast: vec![0; g], n: vec![0; FULL], last: vec![0; FULL], step: 0, lr: 0.0, mean: 0.0, pull: 0.0 }
    }
    /// The next batch's step number and pull; `square`: its mean squared slope (any value without `--rel-ridge`).
    pub fn begin(&mut self, lr: f32, square: f64) {
        self.step += 1;
        self.lr = lr;
        if ridge() > 0.0 {
            self.mean = if self.step == 1 { square } else { 0.99 * self.mean + 0.01 * square };
            self.pull = self.mean as f32 * pull_by();
        }
    }
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
/// The one state of this process; `wd`: the relation rows' width.
pub fn with<T>(wd: usize, f: impl FnOnce(&mut State) -> T) -> T {
    let mut s: MutexGuard<Option<State>> = STATE.lock().unwrap();
    let s = s.get_or_insert_with(|| State::new(wd));
    assert_eq!(s.w.len(), groups().len() * wd);
    f(s)
}
pub fn put(s: State) {
    *STATE.lock().unwrap() = Some(s);
}

#[derive(Clone, Copy)]
struct Out(*mut f32);
unsafe impl Send for Out {}
unsafe impl Sync for Out {}
impl Out {
    /// SAFETY: the caller's units use disjoint rows inside the allocation.
    #[allow(clippy::mut_from_ref)]
    unsafe fn row(&self, r: usize, wd: usize) -> &mut [f32] {
        std::slice::from_raw_parts_mut(self.0.add(r * wd), wd)
    }
}
#[derive(Clone, Copy)]
struct OutN(*mut u32);
unsafe impl Send for OutN {}
unsafe impl Sync for OutN {}
impl OutN {
    fn at(self, i: usize) -> *mut u32 {
        self.0.wrapping_add(i)
    }
}

/// `1 - b^n` for Adam's means.
pub fn bias(n: u32) -> (f32, f32) {
    let n = n.min(1 << 20) as i32;
    (1.0 - 0.9f32.powi(n), 1.0 - 0.999f32.powi(n))
}
/// What `--rel-ridge` leaves of a row with second moments `v` after `n` steps; `by`: rate x pull x batches since its last step.
fn keep(v: &[f32], n: u32, by: f32) -> f32 {
    let all: f32 = v.iter().sum();
    (-by / ((all / bias(n).1 / v.len() as f32).sqrt() + 1e-8)).exp()
}

struct Row<'a> {
    w: &'a mut [f32],
    m: &'a mut [f32],
    v: &'a mut [f32],
    n: &'a mut u32,
    last: &'a mut u32,
}
/// One Adam step of a row with slope `g` of the mean loss; `with`: the group row that is added to it.
fn adam(r: Row, g: &[f32], with: Option<&[f32]>, c: f32, lr: f32, pull: f32, step: u32) {
    *r.n += 1;
    let (c1, c2) = bias(*r.n);
    let (ic1, ic2) = (1.0 / c1, 1.0 / c2);
    for k in 0..g.len() {
        r.m[k] = 0.9 * r.m[k] + 0.1 * g[k];
        r.v[k] = 0.999 * r.v[k] + 0.001 * g[k] * g[k];
        r.w[k] = (r.w[k] - lr * (r.m[k] * ic1) / ((r.v[k] * ic2).sqrt() + 1e-8)).clamp(-c, c);
    }
    if let Some(s) = with {
        r.w.iter_mut().zip(s).for_each(|(w, s)| *w = (*w + s).clamp(-c, c) - s);
    }
    if pull > 0.0 {
        let f = keep(r.v, *r.n, lr * pull * (step - *r.last) as f32);
        r.w.iter_mut().for_each(|x| *x *= f);
    }
    *r.last = step;
}

/// The step of a batch, after `State::begin`: of every relation that `seen` marks, then of their groups. `p`, `m`, `v`, `g`:
/// the relations' part of the training vector, its moments and the summed slopes; `inv`: 1 / positions.
#[allow(clippy::too_many_arguments)]
pub fn step(pool: &Pool, st: &mut State, wd: usize, p: &mut [f32], m: &mut [f32], v: &mut [f32], g: &[f32], seen: &[bool], inv: f32) {
    let gr = groups();
    assert!(p.len() == FULL * wd && m.len() == p.len() && v.len() == p.len() && g.len() == p.len() && seen.len() == FULL);
    let (c, lr, pull, now) = (rel::clip(), st.lr, st.pull, st.step);
    let (p, m, v) = (Out(p.as_mut_ptr()), Out(m.as_mut_ptr()), Out(v.as_mut_ptr()));
    let (gw, gm, gv) = (Out(st.w.as_mut_ptr()), Out(st.m.as_mut_ptr()), Out(st.v.as_mut_ptr()));
    let (n, last, gn, glast) = (OutN(st.n.as_mut_ptr()), OutN(st.last.as_mut_ptr()), OutN(st.gn.as_mut_ptr()), OutN(st.glast.as_mut_ptr()));
    par_units(pool, gr.len(), &|k| {
        let rows = &gr.rows[gr.first[k] as usize..gr.first[k + 1] as usize];
        if !rows.iter().any(|&r| seen[r as usize]) {
            return;
        }
        // SAFETY: a unit has its group's row and the rows of its members, which are in no other group.
        unsafe {
            let (mut sum, mut mine) = (vec![0.0f32; wd], vec![0.0f32; wd]);
            for r in rows.iter().map(|&r| r as usize).filter(|&r| seen[r]) {
                mine.iter_mut().zip(&g[r * wd..(r + 1) * wd]).for_each(|(a, b)| *a = b * inv);
                sum.iter_mut().zip(&mine).for_each(|(a, b)| *a += b);
                adam(Row { w: p.row(r, wd), m: m.row(r, wd), v: v.row(r, wd), n: &mut *n.at(r), last: &mut *last.at(r) }, &mine, Some(gw.row(k, wd)), c, lr, pull, now);
            }
            adam(Row { w: gw.row(k, wd), m: gm.row(k, wd), v: gv.row(k, wd), n: &mut *gn.at(k), last: &mut *glast.at(k) }, &sum, None, c, lr, pull, now);
        }
    });
}

/// The rows that the forward pass reads, for all relations; `p`: the whole row block, whose rows behind the relations are copied.
pub fn merge(pool: &Pool, p: &[f32], wd: usize, st: &State, out: &mut Vec<f32>) {
    out.resize(p.len(), 0.0);
    out[FULL * wd..].copy_from_slice(&p[FULL * wd..]);
    let (c, g, o) = (rel::clip(), groups(), Out(out.as_mut_ptr()));
    par_units(pool, FULL.div_ceil(512), &|u| {
        for r in u * 512..((u + 1) * 512).min(FULL) {
            let k = g.of[r] as usize;
            // SAFETY: a unit's own rows.
            let o = unsafe { o.row(r, wd) };
            for ((o, w), s) in o.iter_mut().zip(&p[r * wd..]).zip(&st.w[k * wd..]) {
                *o = (w + s).clamp(-c, c);
            }
        }
    });
}

/// The export: turns the own rows `rows` into the net's (`v`: their second moments). Nothing of the training changes.
pub fn fold(rows: &mut [f32], v: &[f32], wd: usize) {
    with(wd, |st| {
        let (c, g) = (rel::clip(), groups());
        for r in (0..FULL).filter(|&r| st.n[r] > 0) {
            let (at, k) = (r * wd..(r + 1) * wd, g.of[r] as usize);
            // What the row still owes since it last occurred.
            let f = if st.pull > 0.0 { keep(&v[at.clone()], st.n[r], st.lr * st.pull * (st.step - st.last[r]) as f32) } else { 1.0 };
            rows[at].iter_mut().zip(&st.w[k * wd..]).for_each(|(w, s)| *w = (*w * f + s).clamp(-c, c));
        }
    })
}

// ---------------------------------------------------------------- checkpoints

const MAGIC: &[u8; 8] = b"RELSHR01";
fn path(ckpt: &Path) -> Option<PathBuf> {
    if ckpt == Path::new("/dev/null") {
        return None;
    }
    let mut s = ckpt.as_os_str().to_owned();
    s.push(".shared");
    Some(s.into())
}
/// Writes `<ckpt>.shared`; `seen`: positions trained on, as in the checkpoint.
pub fn save(ckpt: &Path, wd: usize, seen: u64) {
    let Some(path) = path(ckpt) else { return };
    with(wd, |s| {
        let mut b = MAGIC.to_vec();
        for x in [seen, wd as u64, FULL as u64, groups().len() as u64, s.step as u64, s.lr.to_bits() as u64, s.mean.to_bits(), s.pull.to_bits() as u64] {
            b.extend(x.to_le_bytes());
        }
        [&s.w, &s.m, &s.v].into_iter().for_each(|a| b.extend(a.iter().flat_map(|x| x.to_le_bytes())));
        [&s.gn, &s.glast, &s.n, &s.last].into_iter().for_each(|a| b.extend(a.iter().flat_map(|x| x.to_le_bytes())));
        std::fs::write(&path, b).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    })
}
/// Reads it back into the state.
pub fn load(ckpt: &Path, wd: usize, seen: u64) {
    let path = path(ckpt).expect("--resume /dev/null");
    let b = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e} (--rel-shared)", path.display()));
    let word = |i: usize| u64::from_le_bytes(b[8 + 8 * i..16 + 8 * i].try_into().unwrap());
    let (g, body) = (groups().len(), 72);
    assert!(b.len() == body + 4 * (3 * g * wd + 2 * g + 2 * FULL) && &b[..8] == MAGIC, "{}: {} bytes, not this shape's group rows", path.display(), b.len());
    assert!([word(1), word(2), word(3)] == [wd as u64, FULL as u64, g as u64], "{}: another shape", path.display());
    assert!(word(0) == seen, "{}: after {} positions, the checkpoint after {seen}", path.display(), word(0));
    let mut at = body;
    let mut take = |n: usize| -> Vec<u32> {
        let v = b[at..at + 4 * n].chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        at += 4 * n;
        v
    };
    let [w, m, v] = [(); 3].map(|_| take(g * wd).into_iter().map(f32::from_bits).collect::<Vec<f32>>());
    let [gn, glast] = [(); 2].map(|_| take(g));
    let [n, last] = [(); 2].map(|_| take(FULL));
    put(State { w, m, v, gn, glast, n, last, step: word(4) as u32, lr: f32::from_bits(word(5) as u32), mean: f64::from_bits(word(6)), pull: f32::from_bits(word(7) as u32) });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Groups against a definition by hand: a relation moved over the board stays in its group, and nothing else is there.
    #[test]
    fn groups_are_moves_of_one_relation() {
        let g = groups();
        let mut facts = vec![((0, 0, 0), (0, 0, 0)); FULL];
        rel::each_full(|a, v, row| facts[row] = (a, v));
        let step = |r: u32| {
            let (a, v) = facts[r as usize];
            (a.0, a.1, v.0, v.1, v.2 as i32 % 8 - a.2 as i32 % 8, v.2 as i32 / 8 - a.2 as i32 / 8)
        };
        let mut all = std::collections::BTreeSet::new();
        for k in 0..g.len() {
            let l = &g.rows[g.first[k] as usize..g.first[k + 1] as usize];
            assert!(!l.is_empty() && l.iter().all(|&r| step(r) == step(l[0]) && g.of[r as usize] as usize == k));
            assert!(all.insert(step(l[0])), "one group for each step");
        }
        // King and knight 8 steps, pawn 2, bishop and rook 28, queen 56; two sides, ten victims.
        assert_eq!(g.len(), 2 * 10 * (8 + 8 + 2 + 28 + 28 + 56));
    }

    /// The switches are process-wide, so each case runs in a child.
    #[test]
    fn training() {
        for mode in ["0:127", "3000:127", "3000:20", "0:0"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "shared::tests::child", "--ignored", "--test-threads", "1"]).env("NNUE_SHARED_CHILD", mode).output().unwrap();
            assert!(o.status.success(), "{mode}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        }
    }

    #[test]
    #[ignore = "run by training in a child process"]
    fn child() {
        use crate::{batch::BatchTrainer, *};
        let Ok(mode) = std::env::var("NNUE_SHARED_CHILD") else { return };
        let (k, c) = mode.split_once(':').unwrap();
        // Relations on half the columns, pawn pairs on the others.
        let (h, wd) = (64, 32);
        rel::set(2, wd);
        pairs::set(1);
        if c != "0" {
            rel::set_clip(c.parse().unwrap());
        }
        set(true, k.parse().unwrap());
        TOTAL.store(2000, Relaxed);
        let kl = KingLayout::by_name("kb8m");
        let sh = Shape { h, buckets: 8, kb: kl.kb(), hd: 3 };
        let (ro, of) = (sh.rel_off(), &groups().of);
        let mut rng = Rng::new(7);
        let mut p = AVec::from(init_params(sh, &mut rng));
        p[sh.ft_b()..sh.out_w()].fill(0.3);
        p[ro..sh.len()].iter_mut().for_each(|x| *x = rng.uniform(0.02));
        let mut st = State::new(wd);
        st.w.iter_mut().for_each(|x| *x = rng.uniform(0.02));
        put(st.clone());
        let (recs, mirror) = crate::tests::test_recs(150);
        let part = |i: usize| (&recs[i * 50..i * 50 + 50], &mirror[i * 50..i * 50 + 50]);
        let new = || BatchTrainer::new(sh, 64, true, 0, false);
        let opt0 = Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 };
        batch::Pool::with(3, |pool| {
            // The batch's loss is `forward`'s on rows added up here; slopes of own and group rows against differences.
            NO_QAT.with(|c| c.set(true));
            let by_hand = |p: &[f32], st: &State, rs: &[Rec], ms: &[bool]| {
                let mut q = p.to_vec();
                for r in 0..FULL {
                    for i in 0..wd {
                        q[ro + r * wd + i] = (p[ro + r * wd + i] + st.w[of[r] as usize * wd + i]).clamp(-rel::clip(), rel::clip());
                    }
                }
                rs.iter().zip(ms).map(|(r, &m)| {
                    let s = decode(r, 0.5, 8, m, kl);
                    ((sigmoid(forward(&q, sh, &s, &mut vec![0.0; 2 * h])) - s.target) as f64).powi(2)
                }).sum::<f64>()
            };
            let (rs, ms) = part(0);
            let mut bt = new();
            batch::Pool::with(1, |one| {
                let base = bt.batch(one, &p, rs, ms, 0.5, kl);
                assert!((base - by_hand(&p, &st, rs, ms)).abs() < 1e-4 * base, "{base}");
            });
            let g = bt.gradient()[ro..sh.len()].to_vec();
            let mut top: Vec<usize> = (0..FULL * wd).collect();
            top.sort_by(|a, b| g[*b].abs().total_cmp(&g[*a].abs()));
            for &i in &top[..12] {
                let (k, c) = (of[i / wd] as usize, i % wd);
                let sum: f32 = groups().rows[groups().first[k] as usize..groups().first[k + 1] as usize].iter().map(|&r| g[r as usize * wd + c]).sum();
                let num = |own: bool| {
                    let l = [4e-3, -4e-3].map(|e| {
                        let (mut p, mut st) = (p.to_vec(), st.clone());
                        if own { p[ro + i] += e } else { st.w[k * wd + c] += e }
                        by_hand(&p, &st, rs, ms)
                    });
                    (l[0] - l[1]) / 8e-3
                };
                for (own, g) in [(true, g[i] as f64), (false, sum as f64)] {
                    assert!((num(own) - g).abs() < 2e-3 + 4e-2 * g.abs(), "own {own}, row {}: {} {g}", i / wd, num(own));
                }
            }
            NO_QAT.with(|c| c.set(false));
            // Three steps against the rules in double precision, each from the trainer's own start.
            let (mut p1, mut opt, mut bt) = (p.clone(), opt0, new());
            let start = |p: &AVec| (p.clone(), with(wd, |s| s.clone()));
            let mut after = Vec::new();
            for b in 0..3 {
                let (rs, ms) = part(b);
                let ((p0, s0), m0, v0) = (start(&p1), opt.m.clone(), opt.v.clone());
                let mut rb = new();
                rb.batch(pool, &p1, rs, ms, 0.5, kl);
                let g = rb.gradient()[ro..ro + FULL * wd].to_vec();
                bt.step(pool, &mut p1, &mut opt, rs, ms, 0.5, kl, 2e-2, 0.0);
                bt.export(&mut p1, &mut opt);
                let s1 = with(wd, |s| s.clone());
                let mut occurs = vec![false; FULL];
                let mut x = rel::Rels::NONE;
                for (r, &m) in rs.iter().zip(ms) {
                    rel::fill(&decode(r, 0.5, 8, m, kl), &mut x);
                    x.f.iter().for_each(|f| f[..x.cut].iter().for_each(|&f| occurs[f as usize] = true));
                }
                let c = rel::clip() as f64;
                assert!(s1.step == b as u32 + 1 && (s1.pull > 0.0) == (ridge() > 0.0));
                let mut slopes = vec![0.0f64; groups().len() * wd];
                let mut moved = 0;
                let check = |w0: &[f32], m0: &[f32], v0: &[f32], n0: u32, last0: u32, g: &[f64], with: Option<&[f32]>, w1: &[f32]| {
                    let n = n0 as i32 + 1;
                    let (m, v): (Vec<f64>, Vec<f64>) = (0..wd).map(|i| (0.9 * m0[i] as f64 + 0.1 * g[i], 0.999 * v0[i] as f64 + 0.001 * g[i] * g[i])).unzip();
                    let hat = v.iter().sum::<f64>() / wd as f64 / (1.0 - 0.999f64.powi(n));
                    let f = (-2e-2 * s1.pull as f64 * (s1.step - last0) as f64 / (hat.sqrt() + 1e-8)).exp();
                    for i in 0..wd {
                        let mut w = (w0[i] as f64 - 2e-2 * m[i] / (1.0 - 0.9f64.powi(n)) / ((v[i] / (1.0 - 0.999f64.powi(n))).sqrt() + 1e-8)).clamp(-c, c);
                        if let Some(s) = with {
                            w = (w + s[i] as f64).clamp(-c, c) - s[i] as f64;
                        }
                        assert!((w * f - w1[i] as f64).abs() < 2e-5, "step {b}: {} {}", w * f, w1[i]);
                    }
                };
                for r in 0..FULL {
                    let (at, k) = (r * wd, of[r] as usize);
                    let q = ro + at..ro + at + wd;
                    if !occurs[r] {
                        assert!(p1[q.clone()] == p0[q.clone()] && opt.m[q.clone()] == m0[q.clone()] && s1.n[r] == s0.n[r] && s1.last[r] == s0.last[r]);
                        continue;
                    }
                    moved += 1;
                    assert!(s1.n[r] == s0.n[r] + 1 && s1.last[r] == s1.step);
                    let g: Vec<f64> = g[at..at + wd].iter().map(|x| *x as f64 / 50.0).collect();
                    (0..wd).for_each(|i| slopes[k * wd + i] += g[i]);
                    check(&p0[q.clone()], &m0[q.clone()], &v0[q.clone()], s0.n[r], s0.last[r], &g, Some(&s0.w[k * wd..(k + 1) * wd]), &p1[q]);
                }
                assert!(moved > 50);
                for k in 0..groups().len() {
                    let (at, l) = (k * wd..(k + 1) * wd, &groups().rows[groups().first[k] as usize..groups().first[k + 1] as usize]);
                    if l.iter().any(|&r| occurs[r as usize]) {
                        assert!(s1.gn[k] == s0.gn[k] + 1 && s1.glast[k] == s1.step);
                        check(&s0.w[at.clone()], &s0.m[at.clone()], &s0.v[at.clone()], s0.gn[k], s0.glast[k], &slopes[at.clone()], None, &s1.w[at]);
                    } else {
                        assert!(s1.w[at.clone()] == s0.w[at] && s1.gn[k] == s0.gn[k]);
                    }
                }
                after.push((p1.clone(), s1));
            }
            bt.export(&mut p1, &mut opt);
            // The file: own and group row added up, within a byte; relations never seen stay what they were.
            let s1 = with(wd, |s| s.clone());
            let mut q = p1[..sh.len()].to_vec();
            fold(&mut q[ro..], &opt.v[ro..], wd);
            assert!(q[..ro] == p1[..ro] && q[ro + FULL * wd..] == p1[ro + FULL * wd..]);
            let file: Vec<i16> = quantize(&q, sh)[2 * ro..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
            let mut new_rows = 0;
            for r in 0..FULL {
                let v = &opt.v[ro + r * wd..ro + (r + 1) * wd];
                let owes = if s1.n[r] > 0 && s1.pull > 0.0 {
                    let hat = v.iter().map(|x| *x as f64).sum::<f64>() / wd as f64 / (1.0 - 0.999f64.powi(s1.n[r] as i32));
                    (-(s1.lr * s1.pull) as f64 * (s1.step - s1.last[r]) as f64 / (hat.sqrt() + 1e-8)).exp()
                } else { 1.0 };
                new_rows += (s1.n[r] == 0) as usize;
                for i in 0..wd {
                    let s = if s1.n[r] > 0 { s1.w[of[r] as usize * wd + i] as f64 } else { 0.0 };
                    let want = ((p1[ro + r * wd + i] as f64 * owes + s).clamp(-rel::clip() as f64, rel::clip() as f64) * 255.0).round();
                    let got = file[r * wd + i] as f64;
                    assert!((want - got).abs() <= 1.0 && (c == "0" || got.abs() <= c.parse::<f64>().unwrap()), "row {r}: {want} {got}");
                }
            }
            assert!(new_rows > 1000);
            // Checkpoint after the first step: the other two then give the same bytes. Any number of threads does.
            let path = std::env::temp_dir().join(format!("shared-{}.ckpt", std::process::id()));
            put(st.clone());
            let (mut p2, mut o2, mut bt) = (p.clone(), Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 }, new());
            batch::Pool::with(1, |one| {
                let (rs, ms) = part(0);
                bt.step(one, &mut p2, &mut o2, rs, ms, 0.5, kl, 2e-2, 0.0);
            });
            bt.export(&mut p2, &mut o2);
            save_ckpt(&path, sh, kl, Fac::new(sh, false), &p2, &o2, 50);
            save(&path, wd, 50);
            put(State::new(wd));
            let (q, mut o3, seen) = load_ckpt(&path, sh, kl, Fac::new(sh, false), None);
            load(&path, wd, seen);
            let (mut p3, mut bt) = (AVec::from(q), new());
            for b in 1..3 {
                let (rs, ms) = part(b);
                bt.step(pool, &mut p3, &mut o3, rs, ms, 0.5, kl, 2e-2, 0.0);
            }
            bt.export(&mut p3, &mut o3);
            assert!(p3.iter().zip(&p1[..]).all(|(a, b)| a.to_bits() == b.to_bits()) && o3.v[..] == opt.v[..] && with(wd, |s| *s == s1), "after the checkpoint");
            set(false, 0.0);
            assert!(ckpt_header_fits(1u64 << 41 | ckpt_word1(sh, kl, Fac::new(sh, false)), sh, kl, Fac::new(sh, false), None, true, |_| false).is_err(), "a trainer without the switch must refuse it");
            for f in [path.clone(), super::path(&path).unwrap()] {
                std::fs::remove_file(f).unwrap();
            }
        });
    }
}
