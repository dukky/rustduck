//! `--ap` on the card (kernels.cu, "all pairs"; what the rows mean: nnue_trainer::allpairs, whose state this fills at `export`).
//! `NNUE_CUDA_AP_CHECK=N`: every N-th batch is done again on the host, each stage from the card's own inputs, and the
//! largest differences are printed.
use super::*;
use nnue_trainer::allpairs::{self as ap, GROUPS, IDS};

struct Fns {
    list: Handle,
    scan: [Handle; 3],
    scatter: Handle,
    merge: Handle,
    forward: Handle,
    step: Handle,
    group: Handle,
    square: Handle,
    pull: Handle,
}
pub struct Ap {
    f: Fns,
    c: usize,
    at: usize,
    rows: usize,
    /// Own rows and moments, the slope and the step it is from, and how often each row occurred.
    p: DBuf<f32>,
    m: DBuf<f32>,
    v: DBuf<f32>,
    g: DBuf<f32>,
    n: DBuf<u32>,
    stamp: DBuf<u32>,
    /// Group rows, likewise; each row's group; groups with their members.
    gp: DBuf<f32>,
    gm: DBuf<f32>,
    gv: DBuf<f32>,
    gn: DBuf<u32>,
    /// Step that each group row last took.
    glast: DBuf<u32>,
    grp: DBuf<u32>,
    gl: DBuf<[u32; 2]>,
    ml: DBuf<u32>,
    ng: usize,
    /// Rows as the forward pass reads them.
    w: DBuf<u16>,
    between: DBuf<u64>,
    rowof: DBuf<u32>,
    list: DBuf<u32>,
    occ: DBuf<u32>,
    cnt: DBuf<u32>,
    start: DBuf<u32>,
    bs: DBuf<u32>,
    used: DBuf<[u32; 2]>,
    hoff: [HBuf<u32>; 2],
    off: [DBuf<u32>; 2],
    total: [usize; 2],
    step: u32,
    /// Rate of the last step.
    lr: f32,
    every: u32,
    /// `--ap-ridge`: sums of squared slopes, and the running mean with the pull (`ap_pull`).
    sq: DBuf<f32>,
    ridge: DBuf<f32>,
    /// The host's own account for the checks, if every batch is checked: running mean, last steps of rows and groups.
    own: Option<(f64, Vec<u32>, Vec<u32>)>,
}
/// What a check needs from before the step.
struct Before {
    acc: Vec<f32>,
    p: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    n: Vec<u32>,
    gp: Vec<f32>,
    gm: Vec<f32>,
    gv: Vec<f32>,
    gn: Vec<u32>,
    stamp: Vec<u32>,
    glast: Vec<u32>,
    ridge: Vec<f32>,
}
fn sync(st: Handle) {
    ck(unsafe { cuStreamSynchronize(st) }, "sync");
}
fn all<T: Copy + Default>(b: &DBuf<T>) -> Vec<T> {
    let mut v = vec![T::default(); b.n];
    b.down_at(0, &mut v);
    v
}
fn null(b: u64, on: bool) -> Arg {
    Arg::P(if on { b } else { 0 })
}

impl Ap {
    pub fn new(get: &dyn Fn(&str) -> Handle, b: usize) -> Self {
        let o = ap::opt();
        let (rows, wd) = (o.ids.len(), 2 * o.c);
        assert!(o.lambda == 0.0, "--ap-lambda: the CPU trainer only");
        assert!(!o.pool, "--ap-rel: the CPU trainer only");
        assert!(!o.flat, "--ap-flat: the CPU trainer only");
        assert!(!o.twin(), "--ap-twin: the CPU trainer only");
        assert!(256 % wd == 0, "--ap 16|32|64 on the card");
        let gr = if o.shared { GROUPS } else { 0 };
        let (mut grp, mut gl, mut ml) = (Vec::new(), Vec::new(), Vec::new());
        if o.shared {
            grp = o.ids.iter().map(|&i| ap::groups()[i as usize]).collect();
            let mut by: Vec<Vec<u32>> = vec![Vec::new(); GROUPS];
            grp.iter().enumerate().for_each(|(r, &g)| by[g as usize].push(r as u32));
            for (g, l) in by.iter().enumerate().filter(|x| !x.1.is_empty()) {
                gl.push([g as u32, ml.len() as u32]);
                ml.extend(l);
            }
            gl.push([0, ml.len() as u32]);
        }
        fn up<T: Copy>(v: &[T]) -> DBuf<T> {
            let d = DBuf::new(v.len());
            d.up(v);
            d
        }
        let most = 2 * b * 496;
        let blocks = rows.div_ceil(1024);
        let s = Ap {
            f: Fns { list: get("ap_list"), scan: [get("ap_scan1"), get("ap_scan2"), get("ap_scan3")], scatter: get("ap_scatter"), merge: get("ap_merge"), forward: get("ap_forward"), step: get("ap_step"), group: get("ap_group"), square: get("ap_square"), pull: get("ap_pull") },
            c: o.c,
            at: o.at,
            rows,
            p: up(ap::start_rows()),
            m: DBuf::new(rows * wd),
            v: DBuf::new(rows * wd),
            g: DBuf::new(if o.shared { rows * wd } else { 0 }),
            n: DBuf::new(rows),
            stamp: DBuf::new(rows),
            gp: DBuf::new(gr * wd),
            gm: DBuf::new(gr * wd),
            gv: DBuf::new(gr * wd),
            gn: DBuf::new(gr),
            glast: DBuf::new(gr),
            ng: gl.len().saturating_sub(1),
            grp: up(&grp),
            gl: up(&gl),
            ml: up(&ml),
            w: DBuf::new(rows * wd),
            between: up(ap::BETWEEN.as_flattened()),
            rowof: if rows == IDS { DBuf::new(0) } else { up(o.rows()) },
            list: DBuf::new(most),
            occ: DBuf::new(most),
            cnt: DBuf::new(rows),
            start: DBuf::new(rows),
            bs: DBuf::new(2 * blocks + 2),
            used: DBuf::new(rows + 1),
            hoff: [HBuf::new(2 * b + 1), HBuf::new(2 * b + 1)],
            off: [DBuf::new(2 * b + 1), DBuf::new(2 * b + 1)],
            total: [0; 2],
            step: 0,
            lr: 0.0,
            sq: DBuf::new((2 * b).div_ceil(256)),
            ridge: DBuf::new(2),
            own: (std::env::var("NNUE_CUDA_AP_CHECK").is_ok_and(|v| v == "1")).then(|| (0.0, vec![0; rows], vec![0; gr])),
            every: std::env::var("NNUE_CUDA_AP_CHECK").ok().and_then(|v| v.parse().ok()).unwrap_or(0),
        };
        eprintln!("nnue-trainer-cuda: all pairs: {rows} rows of {wd}, {} groups", s.ng);
        s
    }

    /// Where each pair's facts go (host), and its upload.
    pub fn prepare(&mut self, si: usize, ss: &[GSample], cs: Handle) {
        let off = self.hoff[si].slice();
        let mut at = 0usize;
        for (j, s) in ss.iter().enumerate() {
            let n = s.n as usize;
            for side in 0..2 {
                off[2 * j + side] = at as u32;
                // Men that are no pawns, each with every man after it.
                let q = s.f[side][..n].iter().filter(|&&f| f as usize % 384 >= 64).count();
                at += q * n - q * (q + 1) / 2;
            }
        }
        off[2 * ss.len()] = at as u32;
        assert!(at <= self.list.n);
        self.total[si] = at;
        self.off[si].up_async(&self.hoff[si], 2 * ss.len() + 1, cs);
    }
    fn check(&self) -> bool {
        self.every > 0 && (self.every == 1 || self.step % self.every == 1)
    }

    /// The batch's rows, and their sums added to `acc`. Before `forward2`, after `rel_forward`.
    pub fn forward(&mut self, si: usize, ss: CuPtr, n: usize, acc: &DBuf<f32>, h: usize, st: Handle) -> Option<Box<dyn std::any::Any>> {
        use Arg::*;
        self.step += 1;
        let (np, wd, off) = (2 * n as i32, 2 * self.c, self.off[si].ptr);
        let (rows, blocks) = (self.rows as i32, self.rows.div_ceil(1024));
        let quarter = (2 * n as u32).div_ceil(4);
        let shared = self.grp.n > 0;
        launch(self.f.list, (quarter, 1), 128, st, &[P(ss), P(off), I(np), P(self.between.ptr), null(self.rowof.ptr, self.rowof.n > 0), P(self.list.ptr), P(self.cnt.ptr)]);
        launch(self.f.scan[0], (blocks as u32, 1), 256, st, &[P(self.cnt.ptr), I(rows), P(self.bs.ptr)]);
        launch(self.f.scan[1], (1, 1), 1, st, &[P(self.bs.ptr), I(blocks as i32), P(self.used.ptr)]);
        launch(self.f.scan[2], (blocks as u32, 1), 256, st, &[P(self.cnt.ptr), I(rows), P(self.bs.ptr), P(self.start.ptr), P(self.used.ptr)]);
        launch(self.f.scatter, (quarter, 1), 128, st, &[P(off), I(np), P(self.list.ptr), P(self.cnt.ptr), P(self.start.ptr), P(self.occ.ptr)]);
        let nu = self.bs.ptr + 8 * blocks as u64;
        // At most as many rows occur as there are facts.
        let most = self.rows.min(self.total[si].max(1));
        launch(self.f.merge, ((most * wd).div_ceil(256) as u32, 1), 256, st, &[P(nu), P(self.used.ptr), P(self.p.ptr), null(self.grp.ptr, shared), P(self.gp.ptr), P(self.w.ptr), I(wd as i32)]);
        let before = self.check().then(|| {
            sync(st);
            Box::new(Before { acc: all(acc), p: all(&self.p), m: all(&self.m), v: all(&self.v), n: all(&self.n), gp: all(&self.gp), gm: all(&self.gm), gv: all(&self.gv), gn: all(&self.gn), stamp: all(&self.stamp), glast: all(&self.glast), ridge: all(&self.ridge) }) as Box<dyn std::any::Any>
        });
        launch(self.f.forward, ((2 * n * wd / 4).div_ceil(256) as u32, 1), 256, st, &[P(off), I(np), P(self.list.ptr), P(self.w.ptr), P(acc.ptr), I(h as i32), I(self.c as i32), I(self.at as i32)]);
        before
    }

    /// Slopes and steps, after the head's backward pass has left `dacc`.
    pub fn back(&mut self, si: usize, n: usize, dacc: &DBuf<f32>, h: usize, lr: f32, st: Handle) {
        use Arg::*;
        self.lr = lr;
        let wd = 2 * self.c;
        let nu = self.bs.ptr + 8 * self.rows.div_ceil(1024) as u64;
        let most = self.rows.min(self.total[si].max(1));
        let shared = self.grp.n > 0;
        let ridge = ap::opt().ridge > 0.0;
        if ridge {
            let blocks = (2 * n).div_ceil(256);
            launch(self.f.square, (blocks as u32, 1), 256, st, &[P(dacc.ptr), I(2 * n as i32), P(self.sq.ptr), I(h as i32), I(self.c as i32), I(self.at as i32)]);
            launch(self.f.pull, (1, 1), 1, st, &[P(self.sq.ptr), I(blocks as i32), I((2 * n * wd) as i32), I(self.step as i32), F(ap::pull_by()), P(self.ridge.ptr)]);
        }
        launch(
            self.f.step,
            ((most * wd).div_ceil(256) as u32, 1),
            256,
            st,
            &[P(nu), P(self.used.ptr), P(self.occ.ptr), P(dacc.ptr), P(self.p.ptr), P(self.m.ptr), P(self.v.ptr), P(self.n.ptr), null(self.grp.ptr, shared), P(self.gp.ptr), P(self.g.ptr), P(self.stamp.ptr), I(self.step as i32), F(lr), F(1.0 / n as f32), I(h as i32), I(self.c as i32), I(self.at as i32), null(self.ridge.ptr, ridge)],
        );
        if shared {
            launch(self.f.group, ((self.ng * wd).div_ceil(256) as u32, 1), 256, st, &[P(self.gl.ptr), I(self.ng as i32), P(self.ml.ptr), P(self.stamp.ptr), I(self.step as i32), P(self.g.ptr), P(self.gp.ptr), P(self.gm.ptr), P(self.gv.ptr), P(self.gn.ptr), F(lr), I(wd as i32), P(self.glast.ptr), null(self.ridge.ptr, ridge)]);
        }
    }

    /// Everything of this batch again on the host. `acc` must still hold what `forward` left, so this is called in two parts.
    pub fn check_forward(&self, before: &dyn std::any::Any, recs: &[Rec], acc: &DBuf<f32>, h: usize, st: Handle) {
        let b = before.downcast_ref::<Before>().unwrap();
        sync(st);
        let (now, o, wd) = (all(acc), ap::opt(), 2 * self.c);
        let (off, list) = (all(&self.off[(self.step as usize + 1) % 2]), all(&self.list));
        let (mut worst, mut top, mut facts) = (0.0f32, 0.0f32, 0);
        let mut want = [[0u32; ap::MOST]; 2];
        for (j, r) in recs.iter().enumerate() {
            let n = ap::rows_of(r, &mut want);
            for side in 0..2 {
                let k = 2 * j + side;
                let mut got: Vec<u32> = list[off[k] as usize..off[k + 1] as usize].iter().copied().filter(|&x| x != u32::MAX).collect();
                let l = &mut want[side][..n[side]];
                got.sort_unstable();
                l.sort_unstable();
                assert_eq!(got, l, "ap-check: facts of sample {j}, side {side}");
                facts += l.len();
                for c in 0..wd {
                    let col = if c < self.c { self.at + c } else { h / 2 + self.at + c - self.c };
                    let w = |r: usize| {
                        let s = if o.shared { b.gp[ap::groups()[o.ids[r] as usize] as usize * wd + c] } else { 0.0 };
                        (b.p[r * wd + c] + s).clamp(-ap::BOX, ap::BOX) as f64
                    };
                    let sum = l.iter().map(|&r| w(r as usize)).sum::<f64>() as f32;
                    let d = now[k * h + col] - b.acc[k * h + col];
                    worst = worst.max((d - sum).abs());
                    top = top.max(sum.abs());
                }
            }
        }
        assert!(all(&self.cnt).iter().all(|&x| x == 0), "ap-check: counters left behind");
        eprintln!("ap-check step {}: {facts} facts agree, forward differs by {worst:.2e} of {top:.2e}", self.step);
        assert!(worst < 2e-3, "ap-check: forward");
    }
    pub fn check_back(&mut self, before: Box<dyn std::any::Any>, recs: &[Rec], dacc: &DBuf<f32>, h: usize, lr: f32, st: Handle) {
        let mut b = *before.downcast::<Before>().unwrap();
        sync(st);
        let (d, o, wd) = (all(dacc), ap::opt(), 2 * self.c);
        let mut g: std::collections::BTreeMap<u32, Vec<f64>> = Default::default();
        let mut l = [[0u32; ap::MOST]; 2];
        for (j, r) in recs.iter().enumerate() {
            let n = ap::rows_of(r, &mut l);
            for side in 0..2 {
                for &x in &l[side][..n[side]] {
                    let g = g.entry(x).or_insert_with(|| vec![0.0; wd]);
                    for (c, g) in g.iter_mut().enumerate() {
                        let col = if c < self.c { self.at + c } else { h / 2 + self.at + c - self.c };
                        *g += d[(2 * j + side) * h + col] as f64;
                    }
                }
            }
        }
        let inv = 1.0 / recs.len() as f64;
        let mut pull = 0.0;
        if o.ridge > 0.0 {
            let mut sum = 0.0f64;
            for k in 0..2 * recs.len() {
                for c in 0..wd {
                    sum += (d[k * h + if c < self.c { self.at + c } else { h / 2 + self.at + c - self.c }] as f64).powi(2);
                }
            }
            let now = sum / (2 * recs.len() * wd) as f64;
            let before = self.own.as_ref().map_or(b.ridge[0] as f64, |o| o.0);
            let mean = if self.step == 1 { now } else { 0.99 * before + 0.01 * now };
            if let Some(o) = &mut self.own {
                o.0 = mean;
            }
            pull = (mean * ap::pull_by() as f64) as f32;
            let got = all(&self.ridge);
            eprintln!("ap-check step {}: hold-back {:.6e}, host {pull:.6e}", self.step, got[1]);
            assert!(pull > 0.0 && (got[1] - pull).abs() <= 1e-4 * pull, "ap-check: hold-back");
            assert!((got[0] as f64 - mean).abs() <= 1e-4 * mean, "ap-check: running mean {} {mean}", got[0]);
        }
        let mut gg: std::collections::BTreeMap<u32, Vec<f32>> = Default::default();
        // The same rows without the hold-back: they must lie apart, or the check could not see it.
        let mut free = (b.p.clone(), b.gp.clone());
        for (&r, g) in &g {
            let g: Vec<f32> = g.iter().map(|x| (x * inv) as f32).collect();
            let at = r as usize * wd..(r as usize + 1) * wd;
            let with = o.shared.then(|| ap::groups()[o.ids[r as usize] as usize] as usize);
            if let Some(k) = with {
                gg.entry(k as u32).or_insert_with(|| vec![0.0; wd]).iter_mut().zip(&g).for_each(|(a, b)| *a += *b);
            }
            let s = with.map(|k| &b.gp[k * wd..(k + 1) * wd]);
            let last = self.own.as_ref().map_or(b.stamp[r as usize], |o| o.1[r as usize]);
            if pull > 0.0 {
                ap::adam_once(lr, &mut free.0[at.clone()], &mut b.m[at.clone()].to_vec(), &mut b.v[at.clone()].to_vec(), &mut b.n[r as usize].clone(), &g, s, 0.0, 0);
            }
            ap::adam_once(lr, &mut b.p[at.clone()], &mut b.m[at.clone()], &mut b.v[at], &mut b.n[r as usize], &g, s, pull, self.step - last);
            if let Some(o) = &mut self.own {
                o.1[r as usize] = self.step;
            }
        }
        for (&k, g) in &gg {
            let at = k as usize * wd..(k as usize + 1) * wd;
            let last = self.own.as_ref().map_or(b.glast[k as usize], |o| o.2[k as usize]);
            if pull > 0.0 {
                ap::adam_once(lr, &mut free.1[at.clone()], &mut b.gm[at.clone()].to_vec(), &mut b.gv[at.clone()].to_vec(), &mut b.gn[k as usize].clone(), g, None, 0.0, 0);
            }
            ap::adam_once(lr, &mut b.gp[at.clone()], &mut b.gm[at.clone()], &mut b.gv[at], &mut b.gn[k as usize], g, None, pull, self.step - last);
            if let Some(o) = &mut self.own {
                o.2[k as usize] = self.step;
            }
        }
        assert!(all(&self.n) == b.n && all(&self.gn) == b.gn, "ap-check: which rows took a step");
        if let Some(o) = &self.own {
            assert!(all(&self.stamp) == o.1, "ap-check: last steps of rows");
            assert!(!ap::opt().shared || all(&self.glast) == o.2, "ap-check: last steps of groups");
        }
        if pull > 0.0 {
            let apart = |a: &[f32], b: &[f32]| a.iter().zip(b).filter(|(x, y)| (**x - **y).abs() > 0.02 * lr).count();
            eprintln!("ap-check step {}: seen: {} of {} row values and {} of {} group values would lie beyond 2% of a step without hold-back", self.step, apart(&free.0, &b.p), g.len() * wd, apart(&free.1, &b.gp), gg.len() * wd);
        }
        let diff = |a: &DBuf<f32>, b: &[f32]| {
            let a = all(a);
            let w = a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
            let far = a.iter().zip(b).filter(|(x, y)| (**x - **y).abs() > 0.02 * lr).count();
            (w, b.iter().fold(0.0f32, |m, x| m.max(x.abs())), far)
        };
        for (name, a, b) in [("m", &self.m, &b.m), ("v", &self.v, &b.v), ("p", &self.p, &b.p), ("group m", &self.gm, &b.gm), ("group v", &self.gv, &b.gv), ("group p", &self.gp, &b.gp)] {
            let (w, t, far) = diff(a, b);
            eprintln!("ap-check step {}: {} rows, {name} differs by {w:.2e} of {t:.2e}; {far} beyond 2% of a step", self.step, g.len());
        }
    }

    pub fn export(&self, st: Handle) {
        sync(st);
        ap::put(all(&self.p), all(&self.n), ap::opt().shared.then(|| all(&self.gp)));
        if ap::opt().ridge > 0.0 {
            // What the rows still owe since they last occurred.
            ap::put_ridge(all(&self.v), all(&self.stamp), self.step, self.lr, all(&self.ridge)[1]);
        }
    }
}
