//! A small net for late move reductions (LmrForm 4). Input: what the search
//! knows about a late quiet and its node. Output: the log of the nodes a
//! full-depth search is expected to cost, minus the log of the chance that it
//! beats alpha, i.e. how good a deal a deeper reduction is. Trained on our own
//! searches only (scripts/diag/lmr_signals_*.py). Integer arithmetic in units
//! of 1/1024, so every build reduces alike.

include!("lmr_net_weights.rs");

pub(crate) struct Inputs {
    /// Static eval after and before the move, alpha, the best score so far.
    pub(crate) child: i32,
    pub(crate) node: i32,
    pub(crate) alpha: i32,
    pub(crate) best: i32,
    pub(crate) cut_node: bool,
    pub(crate) pv_node: bool,
    pub(crate) was_pv: bool,
    pub(crate) improving: bool,
    pub(crate) gives_check: bool,
    /// Main plus continuation history.
    pub(crate) history: i32,
    pub(crate) hash_none: bool,
    pub(crate) hash_capture: bool,
    /// The exchange on the target square loses something, or 300 and more.
    pub(crate) loses: bool,
    pub(crate) loses_piece: bool,
    /// The child's table score from the mover's side, unless it is only a
    /// lower bound there above alpha, and which side of alpha it is on.
    pub(crate) table_low: bool,
    pub(crate) table_high: bool,
    pub(crate) table_score: Option<i32>,
    /// Correction history's share of the node's static eval.
    pub(crate) correction: i32,
}

/// The net's part of the reduction in 1/1024 ply; `ln_d`, `ln_m` in 1/1024.
pub(crate) fn output(i: &Inputs, ln_d: i32, ln_m: i32) -> i32 {
    let on = |b: bool| if b { 1024 } else { 0 };
    let margin = |v: i32, lo: i32, hi: i32| (v - i.alpha).clamp(lo, hi) * 1024 / 100;
    let x: [i32; INPUTS] = [
        ln_d / 2,
        ln_m / 2,
        margin(i.child, -300, 200),
        margin(i.node, -300, 200),
        on(i.cut_node),
        on(i.pv_node),
        on(i.was_pv),
        on(i.improving),
        on(i.gives_check),
        i.history.clamp(-16384, 16384) / 8,
        on(i.hash_none),
        on(i.hash_capture),
        margin(i.best, -200, 0),
        on(i.loses),
        on(i.loses_piece),
        on(i.table_low),
        on(i.table_high),
        i.table_score.map_or(0, |s| margin(s, -200, 200)),
        i.correction.clamp(-80, 80) * 1024 / 40,
    ];
    let mut out = OUT_BIAS;
    for (row, (bias, w)) in HIDDEN.iter().zip(HIDDEN_BIAS.iter().zip(&OUT)) {
        let sum: i32 = row.iter().zip(&x).map(|(a, b)| a * b).sum();
        out += ((sum >> 10) + bias).max(0) * w >> 10;
    }
    out * PLIES_PER_NAT
}
