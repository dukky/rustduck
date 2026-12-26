//! Search by a budget shared out by probability (docs/budget-search.md); off
//! unless `Budget` is 1. One number per move, the log odds that it beats alpha
//! when searched to full depth, sets how much depth the move costs and whether
//! it is searched at all. Weights: `scripts/diag/budget_fit.py`, fitted on our
//! own search trees. Searching by the probability of a move is a published
//! idea (realization probability search; RankCut); the design is ours.
use crate::budget_weights::Weights;
use crate::tunables as t;

/// What is known about a move, in the units the weights use.
pub(crate) struct Late {
    /// 0 PV, 1 expected cut node, 2 expected all node.
    pub(crate) node: usize,
    pub(crate) depth: i32,
    /// Place of the move in the node's order, 1 = first.
    pub(crate) seen: usize,
    /// 0 plain quiet, 1 killer or counter move, 2 good capture, 3 bad capture.
    pub(crate) class: usize,
    /// Static eval - alpha, exchange value, best score so far - alpha (cp).
    pub(crate) eval: i32,
    pub(crate) see: i32,
    pub(crate) near: i32,
    pub(crate) history: i32,
    pub(crate) continuation: i32,
    pub(crate) capture_history: i32,
    pub(crate) check: bool,
    pub(crate) improving: bool,
    pub(crate) was_pv: bool,
    pub(crate) no_hash_move: bool,
    /// 0 nothing, 1 the table says at most alpha, 2 above it, 3 undecided.
    pub(crate) table: usize,
    pub(crate) child_table: usize,
    pub(crate) child_depth: i32,
    /// The piece leaves an attacked square for one that is not.
    pub(crate) escape: bool,
    pub(crate) full: i32,
}

/// log2(i) in 1/1024.
const LOG2: [i32; 256] = {
    let mut a = [0i32; 256];
    let mut i = 1;
    while i < 256 {
        // Square the mantissa ten times: one bit of the logarithm each.
        let e = 31 - (i as u32).leading_zeros();
        let mut m = ((i as u64) << 32) >> e;
        let mut r = e as i32;
        let mut k = 0;
        while k < 10 {
            m = ((m as u128 * m as u128) >> 32) as u64;
            r <<= 1;
            if m >= 2 << 32 {
                m >>= 1;
                r |= 1;
            }
            k += 1;
        }
        a[i] = r;
        i += 1;
    }
    a
};

/// Band of the depth for the eval and exchange weights.
const BAND: [u8; 9] = [0, 0, 1, 2, 2, 3, 3, 3, 4];

impl Late {
    /// log2 of the odds that the move beats alpha, in 1/1024; `child` is the
    /// static result after the move against alpha, once it is known.
    #[inline(always)]
    pub(crate) fn odds(&self, w: &Weights, child: Option<i32>) -> i32 {
        let when = |on: bool, x: i32| if on { x } else { 0 };
        let band = BAND[self.depth.clamp(0, 8) as usize] as usize;
        let mut z = w.node[self.node] + w.class[self.class];
        z += w.seen[self.node] * LOG2[self.seen.min(255)] / 1024;
        z += w.depth * LOG2[self.depth.clamp(1, 255) as usize] / 1024;
        z += w.eval[band] * self.eval.clamp(-600, 600) / 100;
        z += w.loss[band] * self.see.clamp(-900, 0) / 100 + w.gain * self.see.clamp(0, 900) / 100;
        if let Some(c) = child {
            z += w.child[band] * c.clamp(-600, 600) / 100;
        }
        z += w.near * self.near.clamp(-300, 0) / 100;
        z += (w.history * self.history + w.continuation * self.continuation + w.capture_history * self.capture_history) / 16384;
        z += when(self.check, w.check) + when(self.improving, w.improving) + when(self.was_pv, w.was_pv);
        z += when(self.no_hash_move, w.no_hash_move) + when(self.escape, w.escape);
        z += w.table[self.table] + w.child_table[self.child_table];
        z += w.child_gap[self.child_table] * (self.depth - 1 - self.child_depth).clamp(0, 8);
        z + w.full * self.full / 22
    }

    /// -log2 of the probability, in 1/1024 bit: log2(1 + 2^-odds) to 0.06 bits.
    #[inline(always)]
    pub(crate) fn bits(odds: i32) -> i32 {
        if odds < -4096 { -odds } else { (-odds).max(0) + (1024 - odds.abs() / 4).max(0) }
    }

    /// Too unlikely to be searched at this depth.
    #[inline(always)]
    pub(crate) fn hopeless(&self, odds: i32) -> bool {
        Self::bits(odds) > t::bg_skip() + t::bg_skip_step() * (self.depth - 1)
    }

    /// The depth the move costs beyond the usual ply, in 1/1024.
    #[inline(always)]
    pub(crate) fn cost(&self, odds: i32, first: bool) -> i32 {
        let from8 = LOG2[self.depth.clamp(1, 255) as usize] - 3072;
        let slope = t::bg_slope() + (t::bg_shallow() * from8.min(0) + t::bg_deep() * from8.max(0)) / 1024;
        let slope = if self.class >= 2 { slope * t::bg_capture_pct() / 100 } else { slope };
        let node = [-t::bg_pv(), t::bg_cut(), 0][self.node];
        let node = node - if first { t::bg_first() } else { 0 } - if self.class == 1 { t::bg_killer() } else { 0 };
        (t::bg_base() + node + (Self::bits(odds).min(t::bg_most()) as i64 * slope as i64 / 1024) as i32).max(0)
    }
}
