//! `NetOnline`: a linear correction of the net learned from the searches of the game being played.
//!
//! The head sees 768 pairwise products per side. The correction is one weight per product, counted for the side to
//! move and equally against the opponent, so it stays one score seen from two sides. It goes into the
//! weights of the head's neuron that leads straight to the output (`HeadNet::corrected`), so an evaluation costs what
//! it always did.
//!
//! Labels are free: at a node of depth 2-4 whose best move is quiet, the search result says how far the corrected
//! static eval was off (the cases correction history learns from: a bound counts only where the eval breaks it). A
//! fair sample of them is kept during a search; before the next one a gradient step on each moves the weights. So the
//! evaluation is constant within a search. The side to move's average bonus is learned along and thrown away.
//!
//! Modes: 0 off, 1 learned in the game, 2 fixed weights fitted on other games (`net/online_general.bin`).
use crate::nnue::{head, H, SCALE};
use crate::Board;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const F: usize = H / 2;
/// Centipawns per input unit of one step of the weights in use.
const STEP: f32 = SCALE as f32 / crate::eval::NNUE_EVAL_DIV as f32 / head::Z1_DIV / head::FINE as f32;
/// Bound of a weight in steps (about 3 cp).
const W_MAX: f32 = 500.0;

/// Samples kept of one search, and the fewest worth learning from.
const KEEP: usize = 4000;
const FEWEST: usize = 100;
/// Gradient step (the squared length of an input is at most 768 * 127^2 = 1.2e7), and what is left of the weights
/// after each search.
const RATE: f32 = 1e-7;
const FADE: f32 = 0.9;
/// The part of what was learned that the evaluation gets: half did no worse in games than all of it.
const USED: f32 = 0.5;
/// Errors beyond this are tactics, not evaluation.
const ERR_MAX: f32 = 300.0;
const SCORE_MAX: i32 = 1500;

/// Weights in 1/4096 cp, for the neuron order of `net/nnue.bin` and `nnue_layout.rs`: to be fitted again with either.
static GENERAL: &[u8; 2 * F] = include_bytes!("../net/online_general.bin");

/// A label: the inputs (side to move minus opponent) and the centipawns the correction should have added.
struct Sample {
    f: [i8; F],
    target: f32,
}

pub(crate) struct Online {
    pub(crate) mode: u8,
    /// The net's head with the correction in it.
    pub(crate) head: Option<Arc<head::HeadNet>>,
    /// Centipawns per input unit, all that was learned and what is used of it (in `STEP`s).
    w: [f32; F],
    used: [i32; F],
    /// The side to move's bonus.
    bonus: f32,
    samples: Vec<Sample>,
    /// Labels met in this search, kept or not.
    seen: u64,
    rng: u64,
    /// What learning may take: the longest lately (a guess before the first).
    slowest: Duration,
}

impl Online {
    pub(crate) fn new() -> Self {
        Self {
            mode: 0,
            head: None,
            w: [0.0; F],
            used: [0; F],
            bonus: 0.0,
            samples: vec![],
            seen: 0,
            rng: 1,
            slowest: Duration::from_millis(5),
        }
    }

    pub(crate) fn set_mode(&mut self, mode: u8) {
        self.mode = mode;
        self.new_game();
    }

    /// Forget the game.
    pub(crate) fn new_game(&mut self) {
        self.samples.clear();
        (self.w, self.used, self.bonus, self.head) = ([0.0; F], [0; F], 0.0, None);
    }

    /// Called before each search: learn from the last one and start recording. `hard` is the time this move may take
    /// at most; learning is left out where it would be a good part of it. Returns whether the evaluation changed.
    pub(crate) fn before_search(&mut self, net: Option<&head::HeadNet>, hard: Option<Duration>) -> bool {
        let Some(net) = net.filter(|_| self.mode != 0) else { return false };
        let mut changed = false;
        if self.mode == 2 {
            if self.head.is_none() {
                for (w, b) in self.w.iter_mut().zip(GENERAL.chunks_exact(2)) {
                    *w = i16::from_le_bytes([b[0], b[1]]) as f32 / 4096.0;
                }
                self.install(net);
                changed = true;
            }
            return changed;
        }
        if self.samples.len() >= FEWEST && hard.is_none_or(|h| h >= 8 * self.slowest) {
            let start = Instant::now();
            self.learn();
            self.install(net);
            self.slowest = start.elapsed().max(self.slowest * 3 / 4);
            changed = true;
        }
        self.samples.clear();
        self.samples.reserve(KEEP);
        self.seen = 0;
        self.rng = 0x9E37_79B9_7F4A_7C15;
        changed
    }

    fn install(&mut self, net: &head::HeadNet) {
        let scale = if self.mode == 1 { USED } else { 1.0 };
        for (u, w) in self.used.iter_mut().zip(&self.w) {
            *u = (w * scale / STEP).round().clamp(-W_MAX, W_MAX) as i32;
        }
        self.head = Some(Arc::new(net.corrected(&self.used)));
    }

    /// A finished node of the search: its result against its corrected static eval.
    #[inline]
    pub(crate) fn note(&mut self, board: &Board, depth: i32, best: i32, eval: i32) {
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
        st.with_head_input(board.side_to_move, |x| {
            for (i, f) in s.f.iter_mut().enumerate() {
                let k = head::slot(i);
                *f = (x[k] as i16 - x[F + k] as i16) as i8;
            }
        });
        // What the eval already holds of the correction stays part of the target.
        let now: i32 = s.f.iter().zip(&self.used).map(|(&f, &u)| f as i32 * u).sum();
        s.target = ((best - eval) as f32 + now as f32 * STEP).clamp(-ERR_MAX, ERR_MAX);
        if at == self.samples.len() {
            self.samples.push(s);
        } else {
            self.samples[at] = s;
        }
    }

    fn learn(&mut self) {
        for s in &self.samples {
            let err = s.target - dot(&self.w, &s.f) - self.bonus;
            for (w, &f) in self.w.iter_mut().zip(&s.f) {
                *w += RATE * err * f as f32;
            }
            self.bonus += 0.01 * err;
        }
        for w in &mut self.w {
            *w *= FADE;
        }
    }
}

/// Sum of products in a fixed order, so every CPU gets the same bits.
fn dot(w: &[f32; F], f: &[i8; F]) -> f32 {
    let mut acc = [0f32; 16];
    for (w, f) in w.chunks_exact(16).zip(f.chunks_exact(16)) {
        for t in 0..16 {
            acc[t] += w[t] * f[t] as f32;
        }
    }
    acc.iter().sum()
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

    /// The eval with a correction is the net's own plus the correction times the inputs, up to rounding, and that of
    /// the scalar twin exactly, whichever way the head's input was made (fused update, kept, refreshed).
    #[test]
    fn eval_is_the_net_plus_the_correction() {
        let net = EngineState::new().active_net().unwrap();
        let mut o = Online::new();
        o.w = std::array::from_fn(|i| if i % 97 == 5 { 9.0 } else { (i * 7919 % 801) as f32 / 4000.0 - 0.1 });
        o.install(net.head().unwrap());
        assert_eq!(o.used[5], W_MAX as i32);
        let h = o.head.clone().unwrap();
        let mut b = Board::new();
        let (mut rng, mut moves, mut differ) = (0x1234_5678_9ABC_DEF1u64, Vec::new(), 0);
        for _ in 0..12 {
            b.set_startpos();
            b.attach_nnue(Some(net.clone()));
            b.nnue.as_mut().unwrap().set_head(o.head.clone());
            for ply in 0..120 {
                b.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                b.make_move(moves[(rng % moves.len() as u64) as usize]);
                if ply % 3 == 1 {
                    continue; // leaves plies to catch up on
                }
                let n = b.bb.occ_all().count_ones();
                let stm = b.side_to_move;
                let acc = crate::nnue::Accumulator::refresh(&net, &b);
                let (us, them) = (&acc.v[stm as usize], &acc.v[stm.opposite() as usize]);
                let bucket = crate::nnue::bucket(n);
                let twin = h.forward_scalar(bucket, us, them);
                assert_eq!(h.forward(bucket, us, them).to_bits(), twin.to_bits());
                let x = head::input_scalar(us, them);
                let sum: i32 = (0..F).map(|i| (x[head::slot(i)] as i32 - x[F + head::slot(i)] as i32) * o.used[i]).sum();
                let st = b.nnue.as_ref().unwrap();
                let got = st.evaluate(stm, n);
                assert_eq!(got, st.evaluate(stm, n)); // from the kept accumulator
                let want = crate::nnue::evaluate_acc(&net, &acc, stm, n) as f32 + 2.0 * STEP * sum as f32;
                assert!((got as f32 - want).abs() < 1.1, "{got} {want}");
                st.with_head_input(stm, |y| assert!(*y == x));
                differ += (sum as f32 * STEP > 5.0) as i32;
            }
        }
        assert!(differ > 50);
    }

    #[test]
    fn learns_repeats_and_forgets() {
        let mut e = engine(1);
        let mut b = Board::new();
        let mut game = |e: &mut EngineState| {
            e.clear_for_new_game();
            assert!(e.online.head.is_none());
            b.set_fen("r2q1rk1/pp2bppp/2n1bn2/3p4/3N4/1BN1B3/PPP2PPP/R2Q1RK1 w - - 0 11");
            let mut nodes = vec![];
            for _ in 0..4 {
                e.position_history.clear();
                let mv = handle_go("go depth 12", &mut b, e).unwrap();
                nodes.push(e.last_search_nodes);
                println!("{} nodes, {} labels, sum of |w| {}", e.last_search_nodes, e.online.seen, e.online.used.iter().map(|u| u.abs()).sum::<i32>());
                let mut moves = Vec::new();
                b.generate_legal_moves(false, &mut moves);
                b.make_move(*moves.iter().find(|&&m| move_to_uci(m) == mv).unwrap());
            }
            let w = e.online.used;
            assert!(e.online.head.is_some());
            assert!(w.iter().any(|&w| w != 0));
            (nodes, w)
        };
        let first = game(&mut e);
        assert_eq!(first, game(&mut e));
        e.clear_for_new_game();
        assert!(e.online.head.is_none() && e.online.samples.is_empty() && e.online.w == [0.0; F]);
        e.online.set_mode(0);
        assert!(e.online.head.is_none());
    }

    #[test]
    fn short_of_time_leaves_learning_out() {
        let mut e = engine(1);
        let mut b = Board::new();
        handle_go("go depth 11", &mut b, &mut e).unwrap();
        assert!(e.online.samples.len() >= FEWEST);
        let net = e.active_net().unwrap();
        assert!(!e.online.before_search(net.head(), Some(Duration::from_millis(20))));
        assert!(e.online.head.is_none());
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
            assert!(e.online.head.is_some());
        }
    }
}
