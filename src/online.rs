//! Research only (`--features lab`): a linear correction of the evaluation learned from the searches of the game
//! being played, as a separate term on the head's input (side to move minus opponent). For matches at fixed nodes.
use crate::search::{handle_go, LAST_SEARCH_SCORE, QUIET_SEARCH};
use crate::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) const F: usize = 768;
const D: usize = F + 1;

/// Read by the search thread only (these builds run one thread), written between searches.
struct Weights(std::cell::UnsafeCell<[f32; F]>);
// SAFETY: one search thread, see above.
unsafe impl Sync for Weights {}
static W: Weights = Weights(std::cell::UnsafeCell::new([0.0; F]));
static ON: AtomicBool = AtomicBool::new(false);

/// The correction in units of 400 cp for a head input.
#[inline]
pub(crate) fn term(x: &[u8; 2 * F]) -> f32 {
    if !ON.load(Ordering::Relaxed) {
        return 0.0;
    }
    // SAFETY: no writer during a search.
    let w = unsafe { &*W.0.get() };
    let mut acc = [0f32; 16];
    for i in (0..F).step_by(16) {
        for k in 0..16 {
            acc[k] += w[i + k] * (x[i + k] as i32 - x[F + i + k] as i32) as f32;
        }
    }
    acc.iter().sum::<f32>() * (crate::eval::NNUE_EVAL_DIV as f32 / 400.0)
}

pub(crate) struct Item {
    pub(crate) f: Box<[i8; F]>,
    /// What the correction must add to the uncorrected eval (net + correction history).
    pub(crate) t: f32,
}

pub(crate) struct Online {
    /// 0 off, 1 the search's own results, 2 small searches, 3 fixed weights.
    pub(crate) mode: i32,
    pub(crate) lambda: f32,
    pub(crate) labels: usize,
    pub(crate) label_nodes: u32,
    a: Vec<f32>,
    b: Vec<f32>,
    fitted: usize,
    pub(crate) fixed: Vec<f32>,
    label_engine: Option<Box<EngineState>>,
    label_board: Board,
}

fn cap(v: f32) -> f32 {
    v.clamp(-300.0, 300.0)
}

pub(crate) fn dot(f: &[i8; F]) -> f32 {
    let w = unsafe { &*W.0.get() };
    if !ON.load(Ordering::Relaxed) {
        return 0.0;
    }
    w.iter().zip(f).map(|(w, &x)| w * x as f32).sum()
}

impl Online {
    pub(crate) fn new() -> Self {
        Self { mode: 0, lambda: 3e6, labels: 600, label_nodes: 300, a: vec![], b: vec![], fitted: 0, fixed: vec![], label_engine: None, label_board: Board::new() }
    }

    pub(crate) fn reset(&mut self) {
        self.a = vec![0.0; D * D];
        self.b = vec![0.0; D];
        self.fitted = 0;
        ON.store(false, Ordering::Relaxed);
    }

    /// Before a search of the game.
    pub(crate) fn begin(&mut self) {
        if self.mode == 3 && !ON.load(Ordering::Relaxed) {
            unsafe { (*W.0.get()).copy_from_slice(&self.fixed) };
            ON.store(true, Ordering::Relaxed);
        }
        match self.mode {
            1 => crate::lab::start([0, 0, 4000, 0]),
            2 => crate::lab::start([0, self.labels, 0, 0]),
            _ => {}
        }
    }

    /// After it: label, fit, install.
    pub(crate) fn finish(&mut self) {
        if self.mode != 1 && self.mode != 2 {
            return;
        }
        let mut items = vec![];
        let recs = crate::lab::stop();
        if self.mode == 1 {
            for r in recs {
                if r.y.abs() < 1500 && r.corr.abs() < 1500 {
                    items.push(Item { t: cap((r.y - r.corr) as f32 + dot(&r.f)), f: r.f });
                }
            }
        } else {
            let was = ON.swap(false, Ordering::Relaxed);
            let quiet = QUIET_SEARCH.with(|q| q.replace(true));
            let score = LAST_SEARCH_SCORE.with(|s| s.get());
            let e = self.label_engine.get_or_insert_with(|| {
                let mut e = Box::new(EngineState::new());
                e.set_hash(16);
                e
            });
            for mut r in recs {
                ON.store(was, Ordering::Relaxed);
                let now = dot(&r.f);
                ON.store(false, Ordering::Relaxed);
                r.tactical = false;
                let Some((y, tactical)) = crate::lab::label(&r.board, &mut self.label_board, e, self.label_nodes) else { continue };
                if tactical || y.abs() >= 1500 || r.raw.abs() >= 1500 {
                    continue;
                }
                items.push(Item { t: cap((y - r.corr) as f32 + now), f: r.f });
            }
            QUIET_SEARCH.with(|q| q.set(quiet));
            LAST_SEARCH_SCORE.with(|s| s.set(score));
            ON.store(was, Ordering::Relaxed);
        }
        if items.len() < 100 {
            return;
        }
        for v in self.a.iter_mut().chain(self.b.iter_mut()) {
            *v *= 0.8;
        }
        self.add(&items);
        self.fitted += items.len();
        let w = self.solve();
        unsafe { (*W.0.get()).copy_from_slice(&w[..F]) };
        ON.store(true, Ordering::Relaxed);
    }

    fn add(&mut self, items: &[Item]) {
        for ch in items.chunks(4) {
            let mut c = [[0f32; D]; 4];
            for (c, it) in c.iter_mut().zip(ch) {
                for i in 0..F {
                    c[i] = it.f[i] as f32;
                }
                c[F] = 30.0; // the side to move's bonus: fitted, never used
                for i in 0..D {
                    self.b[i] += c[i] * it.t;
                }
            }
            for i in 0..D {
                let q = [c[0][i], c[1][i], c[2][i], c[3][i]];
                if q == [0.0; 4] {
                    continue;
                }
                for (k, a) in self.a[i * D..i * D + i + 1].iter_mut().enumerate() {
                    *a += q[0] * c[0][k] + q[1] * c[1][k] + q[2] * c[2][k] + q[3] * c[3][k];
                }
            }
        }
    }

    fn solve(&self) -> Vec<f32> {
        let mut a = self.a.clone();
        for i in 0..F {
            a[i * D + i] += self.lambda;
        }
        a[F * D + F] += 1.0;
        for i in 0..D {
            let (up, rest) = a.split_at_mut(i * D);
            let ri = &mut rest[..D];
            for j in 0..i {
                let rj = &up[j * D..j * D + j + 1];
                let mut acc = [0f32; 16];
                let (cx, cy) = (ri[..j].chunks_exact(16), rj[..j].chunks_exact(16));
                let mut s: f32 = cx.remainder().iter().zip(cy.remainder()).map(|(p, q)| p * q).sum();
                for (p, q) in cx.zip(cy) {
                    for t in 0..16 {
                        acc[t] += p[t] * q[t];
                    }
                }
                s += acc.iter().sum::<f32>();
                ri[j] = (ri[j] - s) / rj[j];
            }
            let s: f32 = ri[..i].iter().map(|v| v * v).sum();
            ri[i] = (ri[i] - s).max(1e-3).sqrt();
        }
        let mut w = self.b.clone();
        for i in 0..D {
            let s: f32 = (0..i).map(|j| a[i * D + j] * w[j]).sum();
            w[i] = (w[i] - s) / a[i * D + i];
        }
        for i in (0..D).rev() {
            w[i] /= a[i * D + i];
            let v = w[i];
            for j in 0..i {
                w[j] -= a[i * D + j] * v;
            }
        }
        w
    }
}

/// `go` with the correction around it.
pub(crate) fn go(cmd: &str, board: &mut Board, engine: &mut EngineState) -> Option<String> {
    let mut o = engine.online.take().unwrap_or_else(|| Box::new(Online::new()));
    if o.a.is_empty() {
        o.reset();
    }
    if o.mode != 0 {
        engine.eval_cache.clear();
    }
    o.begin();
    let m = handle_go(cmd, board, engine);
    o.finish();
    engine.online = Some(o);
    m
}
