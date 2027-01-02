//! A package of small search rules, each a switch, all off by default (plan
//! and reasons: docs/small-ideas-2026-12-31.md, section b; how they are
//! tested: tune/rules-1231/rules_tune.py). A rule that is off costs nothing: it reads
//! and writes no table of its own, and in a normal build it is compiled out.
//!
//! What acts on the same decision, and in which order:
//!
//! Order of quiets (`MovePicker::score_quiets_with`)
//!   main + continuation + refutation and piece bonus (today)
//!   + follow-up history [OnFollowup] + history of this ply [OnLowPly];
//!   then quiets no table favours are raised to their main history, unless
//!   [OnQuietSum]; then the escape bonus. Which quiets are favoured (tried
//!   first, reduced less) is decided by main and continuation history alone.
//!   Main history also learns from [OnEvalHist], main and continuation history
//!   from [OnTtCutCredit].
//! Move count (`lmp_limit`)
//!   LmpLimitD1..D3, beyond depth 3 LmpLimitD3 + steps [OnLmpDeep]; then the
//!   percentage of [OnLmpImproving], on the deep limits too.
//! Reduction of late quiets (`LateQuiet::reduction`, a sum in 1/1024 ply that
//!   is rounded once, so the order does not matter)
//!   + table move is a capture [OnLmrTtCapture] - slow refutation
//!   [OnLmrSlowRefute]; [OnLmrChildCorr] changes when the near-alpha term
//!   applies, [OnLmrPvNode] is the PV term. In check only [OnLmrEvasion] acts.
//! Reverse futility margin (`rfp_margin`)
//!   by depth, less a quarter if improving, by fullness (today); then the
//!   percentage of [OnRfpOppWorse]; then the cp of [OnRfpHist]; never below 0.
//! Static value (`CorrectionHistory::correction`)
//!   the last two moves together [OnCorrPair] are one more term of the sum.
//!   [OnLmrChildCorr] reads the same correction for the child.
//! Null move: the plies of [OnNmpGap] come on top of the rounded reduction.
//! Order of good captures: [OnCaptureWin] is today's extra history weight.

use super::*;
use crate::tunables as t;

/// Whether each switch is on.
#[rustfmt::skip]
pub(crate) mod on {
    use crate::tunables as t;
    /// Half of the option's range: the tuner may add a little to either end.
    const ON: i32 = 500;
    macro_rules! on { ($($name:ident = $setting:ident,)*) => {
        $(#[inline(always)] pub(crate) fn $name() -> bool { t::$setting() >= ON })*
    }; }
    on! {
        lmp_deep = on_lmp_deep, lmr_evasion = on_lmr_evasion, followup = on_followup, eval_hist = on_eval_hist,
        nmp_gap = on_nmp_gap, lmr_tt_capture = on_lmr_tt_capture, lmp_improving = on_lmp_improving,
        lmr_slow_refute = on_lmr_slow_refute, tt_cut_credit = on_tt_cut_credit, corr_pair = on_corr_pair,
        rfp_hist = on_rfp_hist, lmr_child_corr = on_lmr_child_corr, quiet_sum = on_quiet_sum,
        rfp_opp_worse = on_rfp_opp_worse, low_ply = on_low_ply, lmr_pv_node = on_lmr_pv_node,
        capture_win = on_capture_win, half_speed = on_half_speed,
    }
}

/// Whether any rule with a table of its own is on.
#[inline(always)]
pub(crate) fn need_tables() -> bool {
    on::followup() || on::corr_pair() || on::low_ply()
}

/// Whether nodes must be told about the move that led to them (`Arrival`).
#[inline(always)]
pub(super) fn need_arrivals() -> bool {
    on::followup() || on::eval_hist() || on::rfp_hist()
}

/// Plies below the root whose quiets are ranked with a history of their own.
/// The root's moves are ordered by other means.
pub(super) const LOW_PLIES: usize = 4;
/// Entries of the table of the last two moves (64 KB).
const PAIR_BITS: u32 = 15;

/// The tables of the rules, allocated when the first rule that has one is on.
#[derive(Clone, Copy)]
pub(crate) struct RuleTables {
    /// As the continuation history, by the side to move's own previous move.
    pub(super) followup: ContinuationHistoryTable,
    /// Correction by the last two moves (`pair_slot`); the pieces' colours say who is to move.
    pub(super) pair: [i16; 1 << PAIR_BITS],
    /// [ply - 1][from][to], forgotten at every `go`.
    pub(super) low_ply: [[[i16; 64]; 64]; LOW_PLIES],
}

impl RuleTables {
    pub(crate) fn new_boxed() -> crate::hugebox::HugeBox<Self> {
        // SAFETY: all-zero is a valid table of integers.
        unsafe { crate::hugebox::HugeBox::zeroed() }
    }

    pub(crate) fn clear(&mut self) {
        self.followup.as_flattened_mut().as_flattened_mut().fill(0);
        self.pair.fill(0);
        self.new_search();
    }

    pub(crate) fn decay(&mut self) {
        for e in self.followup.as_flattened_mut().as_flattened_mut() {
            *e /= 2;
        }
    }

    pub(crate) fn new_search(&mut self) {
        self.low_ply.as_flattened_mut().as_flattened_mut().fill(0);
    }

    /// This node's quiet `mv` cut (`+`) or failed (`-`): the tables of the
    /// rules that are on learn it as the continuation and main history do.
    pub(super) fn learn(&mut self, board: &Board, own: Option<usize>, ply: usize, mv: Move, main: i32, cont: i32) {
        if let (true, Some(row)) = (on::followup(), own) {
            let h = &mut self.followup[row][mover_kind(board, mv)][mv.to() as usize];
            apply_gravity(h, cont * t::followup_update_pct() / 100);
        }
        if on::low_ply() && (1..=LOW_PLIES).contains(&ply) {
            apply_gravity(&mut self.low_ply[ply - 1][mv.from() as usize][mv.to() as usize], main);
        }
    }

    /// What the rules add to the scores of a node's quiets.
    pub(super) fn more(&self, own: Option<usize>, ply: usize) -> crate::picklist::MoreQuiet<'_> {
        static NO_PLY: [[i16; 64]; 64] = [[0; 64]; 64];
        let low = on::low_ply() && (1..=LOW_PLIES).contains(&ply);
        crate::picklist::MoreQuiet {
            follow: own.filter(|_| on::followup()).map_or(&crate::picklist::NO_ROW, |row| &self.followup[row]),
            follow_weight: t::followup_order_pct() * 1024 / 100,
            low: if low { &self.low_ply[ply - 1] } else { &NO_PLY },
            low_weight: t::low_ply_pct() * 1024 / 100,
            plain_sum: on::quiet_sum(),
        }
    }
}

/// `RuleTables::more` when no rule with a table is on.
pub(super) fn sum_only() -> crate::picklist::MoreQuiet<'static> {
    static NO_PLY: [[i16; 64]; 64] = [[0; 64]; 64];
    crate::picklist::MoreQuiet { follow: &crate::picklist::NO_ROW, follow_weight: 0, low: &NO_PLY, low_weight: 0, plain_sum: on::quiet_sum() }
}

/// What the parent knew of the move that led to a node, written by the parent
/// before each move and by no one else.
#[derive(Copy, Clone)]
pub(super) struct Arrival {
    /// A quiet move, with the opponent's attacks that its history was read with.
    pub(super) quiet: bool,
    pub(super) threats: u64,
    /// Row (`cont_row`) of the move before it, which is this node's side's own.
    pub(super) own: Option<usize>,
    /// Main and continuation history of a quiet move out of check.
    pub(super) history: Option<i32>,
}

impl Arrival {
    /// After a null move, a ProbCut capture or a root move.
    pub(super) const UNKNOWN: Self = Self { quiet: false, threats: 0, own: None, history: None };
}

/// Late move pruning applies up to this depth with OnLmpDeep: where move
/// futility and the exchange test of quiets also stop.
const LMP_DEEP_MAX_DEPTH: i32 = 8;

#[inline(always)]
pub(super) fn lmp_max_depth() -> i32 {
    if on::lmp_deep() { LMP_DEEP_MAX_DEPTH } else { 3 }
}

/// Quiet moves searched before late move pruning stops the rest; `usize::MAX`
/// beyond `lmp_max_depth`. The percentage by `improving` is twice as large
/// upwards, because about a third of the quiets judged are at improving nodes
/// (29 to 40% on 31 December), so that the mean limit stays.
#[inline(always)]
pub(super) fn lmp_limit(params: &SearchParams, depth: i32, improving: bool) -> usize {
    let limit = match depth {
        ..=1 => params.lmp_limit_d1,
        2 => params.lmp_limit_d2,
        3 => params.lmp_limit_d3,
        d if d <= lmp_max_depth() => params.lmp_limit_d3 + (d - 3) as usize * t::lmp_deep_step() as usize,
        _ => return usize::MAX,
    };
    if on::lmp_improving() {
        let pct = t::lmp_improving_pct();
        (limit as i32 * (100 + if improving { 2 * pct } else { -pct }) / 100) as usize
    } else {
        limit
    }
}

/// Plies taken off a quiet evasion at move index `idx`. The check extension
/// assumes a forced reply; once several evasions have been searched without a
/// cutoff it was not forced, so later quiet ones do without the extra ply. One
/// that still beats alpha is searched again at full depth.
#[inline(always)]
pub(super) fn evasion_reduction(depth: i32, idx: usize, params: &SearchParams) -> i32 {
    if !on::lmr_evasion() || depth < params.lmr_min_depth || idx < params.lmr_min_move_index {
        return 0;
    }
    t::lmr_evasion().min((depth - 2).max(0))
}

/// Most plies OnNmpGap adds. Both numbers of the rule are from our own searches
/// (31 Dec, 75,690 null moves probed; tune/rules-1231/null-lead): from a lead of
/// 150 cp on, a shallower null move makes no more wrong cuts (2 in 10,000, against
/// 18 to 22 at a lead of 100 to 150), so the first ply comes at 150. It saves 13%
/// of the nodes spent there; a second one, from 300, another 3%; a third under 1%.
const NMP_GAP_MAX: i32 = 2;

/// Plies the null move is searched shallower by the static eval's lead over beta.
#[inline(always)]
pub(super) fn null_gap_plies(lead: i32) -> i32 {
    if on::nmp_gap() { (lead / t::nmp_gap_div()).clamp(0, NMP_GAP_MAX) } else { 0 }
}

/// Part (/1024) of LmrTtCapture1024 taken off quiets without a capturing table
/// move, so that the mean reduction stays (16% of late quiets have one).
const LMR_TT_CAPTURE_REST_1024: i32 = 170;

/// Extra reduction of a late quiet by whether the table move is a capture.
#[inline(always)]
pub(super) fn tt_capture_term(tt_capture: bool) -> i32 {
    if !on::lmr_tt_capture() {
        return 0;
    }
    let amount = t::lmr_tt_capture_1024();
    let rest = amount * LMR_TT_CAPTURE_REST_1024 / 1024;
    if tt_capture { amount - rest } else { -rest }
}

/// Whether the opponent's last move lowered his own static eval by more than
/// moves usually do. `parent`: his eval before it (NO_EVAL in check), `se`: ours
/// after it. The usual drop has to be taken off: the net thinks less of a side
/// that has just moved, so 82% of all moves lower the mover's eval. With 100 cp
/// taken off it is still true at 48% of the nodes that ask, so the rule is partly
/// a plain cut of the margin: a gain may come from that alone.
#[inline(always)]
pub(super) fn opponent_worse(se: i32, parent: i32) -> bool {
    parent != NO_EVAL && -se < parent - t::rfp_opp_worse_drop()
}

/// The reverse futility margin. `history`: that of the opponent's last move if
/// it was quiet. A quiet with a good record refutes "we are far enough ahead"
/// several times as often as one with a poor record; the margin follows it
/// around its mean. (Idea of a margin by history: Chess Programming Wiki,
/// Reverse Futility Pruning; form and numbers are ours.)
#[inline(always)]
pub(super) fn rfp_margin(params: &SearchParams, depth: i32, improving: bool, full: i32, opp_worse: bool, history: Option<i32>) -> i32 {
    let mut margin = match depth {
        1 => params.reverse_futility_margin_d1,
        2 => params.reverse_futility_margin_d2,
        d => params.reverse_futility_margin_d3 + (d - 3) * t::rfp_deep_step(),
    };
    if improving {
        margin -= margin / 4;
    }
    margin = by_fullness(margin, full);
    if on::rfp_opp_worse() && opp_worse {
        margin -= margin * t::rfp_opp_worse_pct() / 100;
    }
    if let (true, Some(h)) = (on::rfp_hist(), history) {
        margin = (margin + (h.clamp(-HIST_UNIT, HIST_UNIT) - t::rfp_hist_centre()) * t::rfp_hist_mul() / HIST_UNIT).max(0);
    }
    margin
}

/// OnEvalHist: the update a quiet move earns for raising its side's corrected
/// static eval by `gain`.
#[inline(always)]
pub(super) fn eval_change_update(gain: i32) -> i32 {
    let max = t::eval_hist_max();
    (gain * t::eval_hist_mul_16() / 16 + t::eval_hist_offset()).clamp(-max, max)
}

/// OnTtCutCredit: credit the move of a table cutoff, if it is a quiet of the
/// side to move (a key collision may bring any move), in the tables that rank it.
#[inline(never)]
pub(super) fn credit_table_cutoff(engine: &mut EngineState, board: &Board, prev_move: Option<Move>, mv: Move, depth: i32) {
    let ours = board.squares[mv.from() as usize].is_some_and(|p| p.color == board.side_to_move);
    if !ours || is_tactical_move(board, mv) {
        return;
    }
    hit(Rule::TtCutCredit);
    let threats = history_threats(&node_threat_maps(board, &engine.search_params), &engine.search_params);
    let bonus = history_bonus(depth) * t::tt_cut_credit_pct() / 100;
    apply_history_delta(engine, board.side_to_move, threats, mv, bonus);
    apply_continuation_history_delta(engine, board, prev_move, mv, bonus * t::cont_history_pct() / 100);
}

/// Slot of the side to move's own previous move followed by the reply (each
/// `moved_to`). An odd constant spreads neighbouring pairs over the table.
#[inline(always)]
pub(super) fn pair_slot(own: u16, reply: u16) -> u16 {
    ((own as u32 * 768 + reply as u32).wrapping_mul(0x9E37_79B9) >> (32 - PAIR_BITS)) as u16
}

/// OnHalfSpeed: waits as long as it has taken since the last call.
#[cold]
pub(super) fn wait_as_long(pace: &mut Instant) {
    let until = Instant::now() + pace.elapsed();
    while Instant::now() < until {
        std::hint::spin_loop();
    }
    *pace = Instant::now();
}

// ---- Counting how often a rule changes a decision --------------------------
//
// Only in test builds and with `--features reach` (then `bench` prints the
// counts); elsewhere `hit` is empty and `COUNTING` false.

pub(crate) const COUNTING: bool = cfg!(any(test, feature = "reach"));

macro_rules! rules { ($($name:ident,)*) => {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub(crate) enum Rule { $($name,)* }
    #[cfg(any(test, feature = "reach"))]
    pub(crate) const RULES: &[Rule] = &[$(Rule::$name,)*];
}; }
rules! {
    LmpDeep, LmrEvasion, Followup, EvalHist, NmpGap, LmrTtCapture, LmpImproving, LmrSlowRefute, TtCutCredit,
    CorrPair, RfpHist, LmrChildCorr, QuietSum, RfpOppWorse, LowPly, LmrPvNode, CaptureWin,
    // Not rules: how often the questions come up, for the share.
    RfpAsked, RfpHistKnown, RfpHistSum, OppWorseTrue, LateQuiets, LateTtCapture, QuietStages, NullMoves, EvalUpdate, TtCaptureShift,
    LmpAsked, LmpAskedImproving,
}

#[cfg(any(test, feature = "reach"))]
thread_local! {
    pub(crate) static REACH: std::cell::RefCell<[i64; 32]> = const { std::cell::RefCell::new([0; 32]) };
}

#[inline(always)]
pub(crate) fn hit(rule: Rule) {
    add(rule, 1)
}

#[inline(always)]
pub(crate) fn add(_rule: Rule, _n: i64) {
    #[cfg(any(test, feature = "reach"))]
    REACH.with_borrow_mut(|r| r[_rule as usize] += _n);
}

/// The counts since the last call, per 1,000 of `nodes`.
#[cfg(feature = "reach")]
pub(crate) fn print_reach(nodes: u64) {
    REACH.with_borrow_mut(|r| {
        for &rule in RULES {
            println!("reach {rule:?} {} {:.3}", r[rule as usize], r[rule as usize] as f64 * 1000.0 / nodes as f64);
        }
        *r = [0; 32];
    });
}
