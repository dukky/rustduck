//! `--rel-shared` on the card (kernels.cu, "shared rows of the relations"; what the rows mean: nnue_trainer::shared, whose
//! `State` this takes over at `up` and gives back at `down`). Own rows and moments are in `RelState`.
//! `NNUE_CUDA_REL_CHECK=N` also checks these: the merged rows, then the whole step against `shared::step` from the card's
//! own inputs.
use super::*;
use nnue_trainer::shared::{self, State};

/// Kernels.cu `SHARED_BIAS`.
const BIAS: usize = 32768;

struct Fns {
    merge: Handle,
    square: Handle,
    pull: Handle,
    own: Handle,
    group: Handle,
    forward: Handle,
    forward_t: Handle,
}
pub struct Shared {
    f: Fns,
    /// Row width, and the relations' rows, which come first.
    s: usize,
    half: bool,
    of: DBuf<u32>,
    bias: DBuf<[f32; 2]>,
    /// The rows that the forward pass reads: f32, or fp16 with `--half`.
    w: DBuf<f32>,
    wh: DBuf<u16>,
    /// Group rows and moments; steps taken and the last one, of groups and relations.
    gp: DBuf<f32>,
    gm: DBuf<f32>,
    gv: DBuf<f32>,
    gn: DBuf<u32>,
    glast: DBuf<u32>,
    n: DBuf<u32>,
    last: DBuf<u32>,
    /// `--rel-ridge`: sums of squared slopes; running mean and pull.
    sq: DBuf<f32>,
    pull: DBuf<f32>,
    step: u32,
    lr: f32,
}
/// What the host needs to do a step again: the training state before it.
pub struct Before {
    p: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    st: State,
}
fn all<T: Copy + Default>(b: &DBuf<T>, n: usize) -> Vec<T> {
    let mut v = vec![T::default(); n];
    b.down_at(0, &mut v);
    v
}
fn half_to_f32(x: u16) -> f32 {
    let (s, e, f) = (if x >> 15 == 1 { -1.0 } else { 1.0 }, (x >> 10 & 31) as i32, (x & 1023) as f32);
    s * if e == 0 { f * 2f32.powi(-24) } else { (1.0 + f / 1024.0) * 2f32.powi(e - 15) }
}

/// One batch's groups: gl[i] = (group, its first place in gm), gm = places in `RelSlot::rows`.
pub struct Groups {
    hgl: HBuf<[u32; 2]>,
    hgm: HBuf<u32>,
    gl: DBuf<[u32; 2]>,
    gm: DBuf<u32>,
    count: Vec<u32>,
    pub ng: usize,
    /// Relations of the batch; the rows behind them are pawn pairs.
    pub own: usize,
}
impl Groups {
    pub fn new() -> Self {
        let g = shared::groups().len();
        Groups { hgl: HBuf::new(g + 1), hgm: HBuf::new(rel::FULL), gl: DBuf::new(g + 1), gm: DBuf::new(rel::FULL), count: vec![0; g], ng: 0, own: 0 }
    }
    /// `rows`: the batch's rows in rising order.
    pub fn prepare(&mut self, rows: &[[u32; 2]]) {
        self.own = rows.partition_point(|r| (r[0] as usize) < rel::FULL);
        let (of, rows) = (&shared::groups().of, &rows[..self.own]);
        self.count.fill(0);
        rows.iter().for_each(|r| self.count[of[r[0] as usize] as usize] += 1);
        let (gl, gm) = (self.hgl.slice(), self.hgm.slice());
        let mut at = 0;
        self.ng = 0;
        for (g, c) in self.count.iter_mut().enumerate().filter(|x| *x.1 > 0) {
            gl[self.ng] = [g as u32, at];
            self.ng += 1;
            at += std::mem::replace(c, at);
        }
        gl[self.ng] = [0, at];
        for (i, r) in rows.iter().enumerate() {
            let c = &mut self.count[of[r[0] as usize] as usize];
            gm[*c as usize] = i as u32;
            *c += 1;
        }
    }
    /// This batch's lists, into the HOSTHASH digest.
    pub fn eat(&mut self, h: &mut u64) {
        crate::eat(h, &self.hgl.slice()[..self.ng + 1]);
        crate::eat(h, &self.hgm.slice()[..self.own]);
    }
    pub fn up(&self, cs: Handle) {
        self.gl.up_async(&self.hgl, self.ng + 1, cs);
        if self.own > 0 {
            self.gm.up_async(&self.hgm, self.own, cs);
        }
    }
}

impl Shared {
    pub fn new(get: &dyn Fn(&str) -> Handle, b: usize, s: usize, half: bool) -> Self {
        assert!(s % 128 == 0 && s <= 4096, "--rel-shared on the card needs --rel-width of a multiple of 128");
        let (g, full) = (shared::groups().len(), rel::FULL);
        let (of, bias) = (DBuf::new(full), DBuf::new(BIAS));
        of.up(&shared::groups().of);
        bias.up(&(1..=BIAS as u32).map(|n| shared::bias(n).into()).collect::<Vec<[f32; 2]>>());
        assert!(shared::bias(BIAS as u32) == (1.0, 1.0));
        eprintln!("nnue-trainer-cuda: shared rows: {g} groups, {} rows read as {}, ridge {}", full, if half { "fp16" } else { "f32" }, shared::ridge());
        Shared {
            f: Fns { merge: get(if half { "shared_merge_h" } else { "shared_merge" }), square: get("shared_square"), pull: get("shared_pull"), own: get("shared_own"), group: get("shared_group"), forward: get(if half { "rel_forward_h" } else { "rel_forward" }), forward_t: get(if half { "rel_forward_th" } else { "rel_forward_t" }) },
            s,
            half,
            of,
            bias,
            w: DBuf::new(if half { 0 } else { full * s }),
            wh: DBuf::new(if half { full * s } else { 0 }),
            gp: DBuf::new(g * s),
            gm: DBuf::new(g * s),
            gv: DBuf::new(g * s),
            gn: DBuf::new(g),
            glast: DBuf::new(g),
            n: DBuf::new(full),
            last: DBuf::new(full),
            sq: DBuf::new((2 * b).div_ceil(256)),
            pull: DBuf::new(2),
            step: 0,
            lr: 0.0,
        }
    }
    /// From the host's state.
    pub fn up(&mut self) {
        shared::with(self.s, |st| {
            for (d, s) in [(&self.gp, &st.w), (&self.gm, &st.m), (&self.gv, &st.v)] {
                d.up(s);
            }
            for (d, s) in [(&self.gn, &st.gn), (&self.glast, &st.glast), (&self.n, &st.n), (&self.last, &st.last)] {
                d.up(s);
            }
            self.pull.up(&[st.mean as f32, st.pull]);
            (self.step, self.lr) = (st.step, st.lr);
        });
    }
    /// The state as it is on the card; the stream must be idle.
    fn state(&self) -> State {
        let [mean, pull] = all(&self.pull, 2)[..] else { unreachable!() };
        let (g, f) = (self.gn.n, self.n.n);
        State { w: all(&self.gp, g * self.s), m: all(&self.gm, g * self.s), v: all(&self.gv, g * self.s), gn: all(&self.gn, g), glast: all(&self.glast, g), n: all(&self.n, f), last: all(&self.last, f), step: self.step, lr: self.lr, mean: mean as f64, pull }
    }
    pub fn down(&self) {
        shared::put(self.state());
    }

    /// The merged rows of a batch; before the forward pass.
    pub fn merge(&self, p: CuPtr, rows: CuPtr, g: &Groups, st: Handle) {
        use Arg::*;
        if g.own > 0 {
            launch(self.f.merge, (g.own as u32, 1), self.s as u32 / 4, st, &[P(rows), P(self.of.ptr), P(p), P(self.gp.ptr), P(self.weights()), I(self.s as i32), F(rel::clip())]);
        }
    }
    /// What `rel_forward` (or `rel_forward_t`) reads, and that kernel for it.
    pub fn weights(&self) -> CuPtr {
        if self.half { self.wh.ptr } else { self.w.ptr }
    }
    pub fn forward(&self, tiles: bool) -> Handle {
        if tiles { self.f.forward_t } else { self.f.forward }
    }

    /// The steps of a batch of `n` samples, after `rel_backward` has left the slopes of the segments in `part`.
    #[allow(clippy::too_many_arguments)]
    pub fn steps(&mut self, r: [CuPtr; 4], rows: CuPtr, g: &Groups, dacc: CuPtr, n: usize, h: usize, lr: f32, st: Handle) {
        use Arg::*;
        self.step += 1;
        self.lr = lr;
        let ([p, m, v, part], s, ridge) = (r, self.s as i32, shared::ridge() > 0.0);
        if ridge {
            let blocks = (2 * n).div_ceil(256);
            launch(self.f.square, (blocks as u32, 1), s as u32 / 4, st, &[P(dacc), I(2 * n as i32), P(self.sq.ptr), I(h as i32), I(s)]);
            launch(self.f.pull, (1, 1), 1, st, &[P(self.sq.ptr), I(blocks as i32), I(2 * n as i32 * s), I(self.step as i32), F(shared::pull_by()), P(self.pull.ptr)]);
        }
        if g.own == 0 {
            return;
        }
        let tail = || [P(self.bias.ptr), I(self.step as i32), F(lr), F(1.0 / n as f32), F(rel::clip()), I(s), P(if ridge { self.pull.ptr } else { 0 })];
        let mut a = vec![P(rows), P(self.of.ptr), P(part), P(p), P(m), P(v), P(self.n.ptr), P(self.last.ptr), P(self.gp.ptr)];
        a.extend(tail());
        launch(self.f.own, (g.own as u32, 1), s as u32 / 4, st, &a);
        let mut a = vec![P(g.gl.ptr), P(g.gm.ptr), P(rows), P(part), P(self.gp.ptr), P(self.gm.ptr), P(self.gv.ptr), P(self.gn.ptr), P(self.glast.ptr)];
        a.extend(tail());
        launch(self.f.group, (g.ng as u32, 1), s as u32 / 4, st, &a);
    }

    /// The row block that the forward pass read, for the check of its sums: the batch's relations from the merged rows, which
    /// are checked here, the others as they are. `p`: the card's own rows.
    pub fn check_merge(&self, p: &mut [f32], rows: &[[u32; 2]]) {
        let (g, s, c) = (all(&self.gp, self.gp.n), self.s, rel::clip());
        let w: Vec<f32> = if self.half { all(&self.wh, self.wh.n).into_iter().map(half_to_f32).collect() } else { all(&self.w, self.w.n) };
        let (mut worst, mut shared_in, mut at_box) = (0.0f32, 0, 0);
        for &[r, _] in rows {
            let (r, k) = (r as usize, shared::groups().of[r as usize] as usize);
            for i in 0..s {
                let x = (p[r * s + i] + g[k * s + i]).clamp(-c, c);
                worst = worst.max((x - w[r * s + i]).abs());
                at_box += (x.abs() >= c) as usize;
                shared_in += ((x - p[r * s + i]).abs() > 1e-4) as usize;
                p[r * s + i] = w[r * s + i];
            }
        }
        eprintln!("rel-check merged: {} rows, max diff {worst:.2e}; {shared_in} values differ from the own rows, {at_box} at the limit", rows.len());
        // Half a unit of the last place of fp16 at the box of +-0.5 (more with a wider box), nothing with f32.
        assert!(worst <= if self.half { c.max(0.5) / 2048.0 } else { 0.0 }, "rel-check: merged rows");
    }
    pub fn before(&self, r: &RelState) -> Before {
        let n = rel::FULL * self.s;
        Before { p: all(&r.p, n), m: all(&r.m, n), v: all(&r.v, n), st: self.state() }
    }
    /// The same step by `shared::step`, from the same start and slopes.
    #[allow(clippy::too_many_arguments)]
    pub fn check_step(&self, mut b: Before, r: &RelState, rows: &[[u32; 2]], dacc: &DBuf<f32>, n: usize, h: usize, pool: &Pool) {
        let (s, len) = (self.s, rel::FULL * self.s);
        let (g, d) = (all(&r.g, len), all(dacc, n * 2 * h));
        let square = d.chunks(h / 2).flat_map(|q| &q[..s / 2]).map(|x| (*x as f64).powi(2)).sum::<f64>() / (2 * n * s) as f64;
        let mut seen = vec![false; rel::FULL];
        rows.iter().for_each(|r| seen[r[0] as usize] = true);
        b.st.begin(self.lr, square);
        // Without the pull, to see that the check could tell; the shared rows are seen by `check_merge`.
        let (mut free, mut q) = (b.st.clone(), (b.p.clone(), b.m.clone(), b.v.clone()));
        free.pull = 0.0;
        shared::step(pool, &mut free, s, &mut q.0, &mut q.1, &mut q.2, &g, &seen, 1.0 / n as f32);
        shared::step(pool, &mut b.st, s, &mut b.p, &mut b.m, &mut b.v, &g, &seen, 1.0 / n as f32);
        let now = self.state();
        assert!(now.n == b.st.n && now.gn == b.st.gn && now.last == b.st.last && now.glast == b.st.glast && now.step == b.st.step, "rel-check: who took a step");
        assert!((now.pull - b.st.pull).abs() <= 1e-4 * b.st.pull, "rel-check: pull {} and {}", now.pull, b.st.pull);
        let far = |a: &[f32], b: &[f32], by: f32| a.iter().zip(b).filter(|(x, y)| (**x - **y).abs() > by).count();
        let top = |a: &[f32]| a.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let lr = 0.02 * self.lr;
        for (name, steps, a, w) in [("own", rows.len() * s, [all(&r.p, len), all(&r.m, len), all(&r.v, len)], [&b.p, &b.m, &b.v]), ("group", seen_groups(&seen) * s, [now.w, now.m, now.v], [&b.st.w, &b.st.m, &b.st.v])] {
            let (f, m, v) = (far(&a[0], w[0], lr), far(&a[1], w[1], 1e-5 * top(w[1])), far(&a[2], w[2], 1e-5 * top(w[2])));
            eprintln!("rel-check step {}: {name}: {steps} values, {f} beyond 2% of a step, moments {m} and {v} beyond 1e-5 of the largest", self.step);
            // A slope that is zero but for rounding may take either sign, and Adam's first steps make a whole step of it.
            assert!(f <= steps / 10_000 && m == 0 && v == 0, "rel-check: steps of the {name} rows");
        }
        eprintln!("rel-check step {}: pull {:.3e}; without it {} own and {} group values would lie beyond", self.step, now.pull, far(&q.0, &b.p, lr), far(&free.w, &b.st.w, lr));
    }
}
fn seen_groups(seen: &[bool]) -> usize {
    let mut g: Vec<u32> = shared::groups().of.iter().zip(seen).filter(|x| *x.1).map(|x| *x.0).collect();
    g.sort_unstable();
    g.dedup();
    g.len()
}
