//! `NetOnline`: a linear correction of the net learned from the searches of the game being played.
//!
//! The head sees 768 pairwise products per side. The correction is one weight per product, counted for the side to
//! move and equally against the opponent, so it stays one score seen from two sides. It is a term of its own next to
//! the net's output, computed in integers by the same plain code on every CPU.
//!
//! Labels are free: at a node of depth 2-4 whose best move is quiet, the search result says how far the corrected
//! static eval was off (the cases correction history learns from: a bound counts only where the eval breaks it). A
//! fair sample of them is kept during a search; before the next one a ridge fit over the game's samples, older ones
//! fading, gives new weights. So the evaluation is constant within a search. The side to move's average bonus is
//! fitted along and thrown away.
//!
//! Modes: 0 off, 1 learned in the game, 2 fixed weights fitted on other games (`net/online_general.bin`).
use crate::nnue::{head, H};
use crate::Board;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const F: usize = H / 2;
const D: usize = F + 1;
/// Weights are in 1/4096 cp per input unit.
const ONE: f32 = 4096.0;
/// Bound of a weight, 4 cp: |sum| <= 768 * 127 * 16384 < 2^31.
const W_MAX: f32 = 16384.0;
const _: () = assert!(F * 127 * (W_MAX as usize) < i32::MAX as usize);
/// Net output units per centipawn, as a shift.
const _: () = assert!(crate::eval::NNUE_EVAL_DIV == 2);
const SHIFT: u32 = 11;

/// Samples kept of one search, and the fewest worth a fit.
const KEEP: usize = 4000;
const FEWEST: usize = 100;
/// Weight of a game's older samples at each further search.
const FADE: f32 = 0.8;
const RIDGE: f32 = 1e7;
/// Errors beyond this are tactics, not evaluation.
const ERR_MAX: f32 = 300.0;
const SCORE_MAX: i32 = 1500;

static GENERAL: &[u8; 2 * F] = include_bytes!("../net/online_general.bin");

/// One set of weights, in the order of the head's input bytes (`head::slot`).
#[derive(Debug)]
pub(crate) struct Weights([i16; F]);

impl Weights {
    fn new(cp: &[f32]) -> Self {
        let mut w = [0i16; F];
        for (i, &v) in cp[..F].iter().enumerate() {
            // A NaN would become 0.
            w[head::slot(i)] = (v * ONE).round().clamp(-W_MAX, W_MAX) as i16;
        }
        Self(w)
    }

    fn general() -> Self {
        let cp: Vec<f32> = GENERAL.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / ONE).collect();
        Self::new(&cp)
    }

    /// The correction for a head input (side to move's half first), in net output units.
    #[inline]
    pub(crate) fn term(&self, x: &[u8; H]) -> i32 {
        let (us, them) = x.split_at(F);
        let mut sum = 0i32;
        for ((&u, &t), &w) in us.iter().zip(them).zip(&self.0) {
            sum += (u as i16 - t as i16) as i32 * w as i32;
        }
        (sum + (1 << (SHIFT - 1))) >> SHIFT
    }
}

/// A label: the inputs and the centipawns the correction should have added.
struct Sample {
    f: [i8; F],
    target: f32,
}

pub(crate) struct Online {
    pub(crate) mode: u8,
    pub(crate) weights: Option<Arc<Weights>>,
    samples: Vec<Sample>,
    /// Labels met in this search, kept or not.
    seen: u64,
    rng: u64,
    /// Normal equations of the game so far (lower triangle).
    a: Vec<f32>,
    b: Vec<f32>,
    /// What a fit may take: the longest lately (a guess before the first).
    slowest: Duration,
}

impl Online {
    pub(crate) fn new() -> Self {
        Self { mode: 0, weights: None, samples: vec![], seen: 0, rng: 1, a: vec![], b: vec![], slowest: Duration::from_millis(40) }
    }

    pub(crate) fn set_mode(&mut self, mode: u8) {
        self.mode = mode;
        self.new_game();
    }

    /// Forget the game.
    pub(crate) fn new_game(&mut self) {
        self.samples.clear();
        self.a.fill(0.0);
        self.b.fill(0.0);
        self.weights = (self.mode == 2).then(|| Arc::new(Weights::general()));
    }

    /// Called before each search: learn from the last one and start recording. `hard` is the time this move may take
    /// at most; the fit is left out where it would be a good part of it. Returns whether the weights changed.
    pub(crate) fn before_search(&mut self, hard: Option<Duration>) -> bool {
        if self.mode != 1 {
            return false;
        }
        let fit = self.samples.len() >= FEWEST && hard.is_none_or(|h| h >= 8 * self.slowest);
        if fit {
            let start = Instant::now();
            self.fit();
            self.slowest = start.elapsed().max(self.slowest * 3 / 4);
        }
        self.samples.clear();
        self.samples.reserve(KEEP);
        self.seen = 0;
        self.rng = 0x9E37_79B9_7F4A_7C15;
        fit
    }

    /// A finished node of the search: its result against its corrected static eval.
    #[inline]
    pub(crate) fn learn(&mut self, board: &Board, depth: i32, best: i32, eval: i32) {
        if self.mode != 1 || !(2..=4).contains(&depth) {
            return;
        }
        self.keep(board, best, eval);
    }

    #[inline(never)]
    fn keep(&mut self, board: &Board, best: i32, eval: i32) {
        let Some(st) = board.nnue.as_ref() else { return };
        if best.abs() >= SCORE_MAX || eval.abs() >= SCORE_MAX {
            return;
        }
        self.seen += 1;
        let at = if self.samples.len() < KEEP {
            self.samples.len()
        } else {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 7;
            self.rng ^= self.rng << 17;
            let at = self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) % self.seen;
            if at >= KEEP as u64 {
                return;
            }
            at as usize
        };
        let mut s = Sample { f: [0; F], target: 0.0 };
        let now = st.with_head_input(board.side_to_move, |x| {
            for (i, f) in s.f.iter_mut().enumerate() {
                let k = head::slot(i);
                *f = (x[k] as i16 - x[F + k] as i16) as i8;
            }
            self.weights.as_ref().map_or(0, |w| w.term(x))
        });
        // What the eval already holds of the correction stays part of the target.
        s.target = ((best - eval) as f32 + now as f32 / 2.0).clamp(-ERR_MAX, ERR_MAX);
        if at == self.samples.len() {
            self.samples.push(s);
        } else {
            self.samples[at] = s;
        }
    }

    fn fit(&mut self) {
        self.a.resize(D * D, 0.0);
        self.b.resize(D, 0.0);
        for v in self.a.iter_mut().chain(self.b.iter_mut()) {
            *v *= FADE;
        }
        for four in self.samples.chunks(4) {
            let mut c = [[0f32; D]; 4];
            for (c, s) in c.iter_mut().zip(four) {
                for (c, &f) in c.iter_mut().zip(&s.f) {
                    *c = f as f32;
                }
                c[F] = 30.0; // the side to move's bonus
                for (b, c) in self.b.iter_mut().zip(c.iter()) {
                    *b += c * s.target;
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
        self.weights = Some(Arc::new(Weights::new(&solve(self.a.clone(), &self.b))));
    }
}

/// Sum of products in a fixed order, so every CPU gets the same bits.
fn dot(x: &[f32], y: &[f32]) -> f32 {
    let mut acc = [0f32; 16];
    let (cx, cy) = (x.chunks_exact(16), y.chunks_exact(16));
    let rest: f32 = cx.remainder().iter().zip(cy.remainder()).map(|(p, q)| p * q).sum();
    for (p, q) in cx.zip(cy) {
        for t in 0..16 {
            acc[t] += p[t] * q[t];
        }
    }
    rest + acc.iter().sum::<f32>()
}

/// (a + ridge) w = b by Cholesky factors; `a` holds the lower triangle.
fn solve(mut a: Vec<f32>, b: &[f32]) -> Vec<f32> {
    for i in 0..D {
        a[i * D + i] += if i < F { RIDGE } else { 1.0 };
        let (up, rest) = a.split_at_mut(i * D);
        let row = &mut rest[..i + 1];
        for j in 0..i {
            let above = &up[j * D..j * D + j + 1];
            row[j] = (row[j] - dot(&row[..j], &above[..j])) / above[j];
        }
        row[i] = (row[i] - dot(&row[..i], &row[..i])).max(1e-3).sqrt();
    }
    let mut w = b.to_vec();
    for i in 0..D {
        w[i] = (w[i] - dot(&a[i * D..i * D + i], &w[..i])) / a[i * D + i];
    }
    for i in (0..D).rev() {
        w[i] /= a[i * D + i];
        let v = w[i];
        for (w, a) in w[..i].iter_mut().zip(&a[i * D..i * D + i]) {
            *w -= a * v;
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::handle_go;
    use crate::*;

    fn engine(mode: u8) -> Box<EngineState> {
        let mut e = Box::new(EngineState::new());
        e.set_hash(16);
        e.online.set_mode(mode);
        e
    }

    /// The eval with weights is the net's own plus the term worked out from scratch-built accumulators,
    /// whichever way the head's input was made (fused update, cached, refreshed).
    #[test]
    fn eval_is_the_net_plus_the_plain_term() {
        let net = EngineState::new().active_net().unwrap();
        let w = Arc::new(Weights::new(&(0..F).map(|i| ((i * 7919) % 801) as f32 / 1000.0 - 0.4).collect::<Vec<_>>()));
        let (mut with, mut without) = (Board::new(), Board::new());
        let (mut rng, mut moves, mut differ) = (0x1234_5678_9ABC_DEF1u64, Vec::new(), 0);
        for _ in 0..12 {
            for b in [&mut with, &mut without] {
                b.set_startpos();
                b.attach_nnue(Some(net.clone()));
            }
            with.nnue.as_mut().unwrap().set_online(Some(w.clone()));
            for ply in 0..120 {
                with.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let mv = moves[(rng % moves.len() as u64) as usize];
                with.make_move(mv);
                without.make_move(mv);
                if ply % 3 == 1 {
                    continue; // leaves plies to catch up on
                }
                let n = with.bb.occ_all().count_ones();
                let stm = with.side_to_move;
                let acc = crate::nnue::Accumulator::refresh(&net, &with);
                let (us, them) = (&acc.v[stm as usize], &acc.v[stm.opposite() as usize]);
                let plain = w.term(&head::input_scalar(us, them));
                let base = without.nnue.as_ref().unwrap().evaluate(stm, n);
                let st = with.nnue.as_ref().unwrap();
                assert_eq!(st.evaluate(stm, n), (base + plain).clamp(-20_000, 20_000));
                assert_eq!(st.evaluate(stm, n), (base + plain).clamp(-20_000, 20_000)); // from the kept accumulator
                assert_eq!(st.with_head_input(stm, |x| w.term(x)), plain);
                differ += (plain != 0) as i32;
            }
        }
        assert!(differ > 100);
    }

    #[test]
    fn learns_repeats_and_forgets() {
        let mut e = engine(1);
        let mut b = Board::new();
        let mut game = |e: &mut EngineState| {
            e.clear_for_new_game();
            assert!(e.online.weights.is_none());
            b.set_startpos();
            let mut nodes = vec![];
            for _ in 0..4 {
                e.position_history.clear();
                handle_go("go depth 11", &mut b, e).unwrap();
                nodes.push(e.last_search_nodes);
            }
            let w = e.online.weights.as_ref().expect("no fit").0;
            assert!(w.iter().any(|&w| w != 0));
            (nodes, w)
        };
        let first = game(&mut e);
        assert_eq!(first, game(&mut e));
        e.clear_for_new_game();
        assert!(e.online.weights.is_none() && e.online.samples.is_empty() && e.online.a.iter().all(|&v| v == 0.0));
        e.online.set_mode(0);
        assert!(e.online.weights.is_none());
    }

    #[test]
    fn short_of_time_leaves_the_fit_out() {
        let mut e = engine(1);
        let mut b = Board::new();
        handle_go("go depth 11", &mut b, &mut e).unwrap();
        assert!(e.online.samples.len() >= FEWEST);
        assert!(!e.online.before_search(Some(Duration::from_millis(100))));
        assert!(e.online.weights.is_none());
    }

    #[test]
    fn fixed_weights_and_threads() {
        for (mode, threads) in [(2, 1), (1, 3), (2, 3)] {
            let mut e = engine(mode);
            e.clear_for_new_game();
            e.threads = threads;
            let mut b = Board::new();
            for _ in 0..3 {
                e.position_history.clear();
                assert!(handle_go("go nodes 60000", &mut b, &mut e).is_some());
            }
            assert!(e.online.weights.is_some());
        }
    }

    #[test]
    fn solves_a_small_system() {
        // Rows of a diagonal matrix with one coupling.
        let (mut a, mut b) = (vec![0f32; D * D], vec![0f32; D]);
        (a[0], a[D], a[D + 1]) = (3e7, 1e7, 2e7);
        (b[0], b[1]) = (5e7, 7e7);
        let w = solve(a, &b);
        // [4 1; 1 3] w = [5 7]
        assert!((w[0] - 8.0 / 11.0).abs() < 1e-4 && (w[1] - 23.0 / 11.0).abs() < 1e-4, "{:?}", &w[..2]);
    }
}
