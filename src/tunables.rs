//! Search constants that SPSA can tune (`cargo build --features tune`).
//!
//! Every entry is a function. In a normal build it returns the constant and
//! inlines away, so play is unchanged and bench-identical. With the `tune`
//! feature each one reads a relaxed atomic that `setoption name <Uci> value <v>`
//! sets, and the `uci` command lists them as spin options, so
//! `.github/workflows/spsa.yml` can tune them like the regular options.
//!
//! LMR adjustments are in 1/1024 ply (LMR_ONE = one ply): SPSA can move them by
//! fractions of a ply, and the reduction is rounded once at the end.

/// One ply in the fractional LMR units.
pub(crate) const LMR_ONE: i32 = 1024;

macro_rules! tunables {
    ($($name:ident, $uci:literal, $default:expr, $min:expr, $max:expr;)*) => {
        #[cfg(not(feature = "tune"))]
        mod imp {
            $(
                #[inline(always)]
                pub(crate) fn $name() -> i32 {
                    $default
                }
            )*
            pub(crate) fn set(_name: &str, _value: i32) -> bool {
                false
            }
            pub(crate) fn print_uci_options() {}
        }

        #[cfg(feature = "tune")]
        mod imp {
            #[allow(non_upper_case_globals)]
            mod cell {
                use std::sync::atomic::AtomicI32;
                $(pub(crate) static $name: AtomicI32 = AtomicI32::new($default);)*
            }
            $(
                #[inline(always)]
                pub(crate) fn $name() -> i32 {
                    cell::$name.load(std::sync::atomic::Ordering::Relaxed)
                }
            )*
            /// `name` is the UCI name in lower case; returns whether it was ours.
            pub(crate) fn set(name: &str, value: i32) -> bool {
                $(
                    if name == $uci.to_ascii_lowercase() {
                        cell::$name.store(value.clamp($min, $max), std::sync::atomic::Ordering::Relaxed);
                        return true;
                    }
                )*
                false
            }
            pub(crate) fn print_uci_options() {
                $(println!("option name {} type spin default {} min {} max {}", $uci, $default, $min, $max);)*
            }
        }

        pub(crate) use imp::*;

        #[cfg(test)]
        pub(crate) const ALL: &[(&str, i32, i32, i32)] = &[$(($uci, $default, $min, $max),)*];
    };
}

tunables! {
    // Singular extensions: minimum depth; margin below the TT score in 1/16 cp per ply.
    se_min_depth, "SeMinDepth", 7, 4, 14;
    se_margin_per_depth_16, "SeMarginPerDepth16", 29, 8, 96;
    // Singular extensions, measured one at a time (docs/provenance-review.md, item 3d): how many
    // plies shallower than the node the TT entry may be; the verification search depth is
    // (depth - SeVerifyDepthOffset) / 2; the multi-cut return moves from the singular beta
    // towards beta by SeMultiCutBlend16 / 16.
    se_tt_depth_slack, "SeTtDepthSlack", 3, 0, 8;
    se_verify_depth_offset, "SeVerifyDepthOffset", 1, -2, 6;
    se_multicut_blend_16, "SeMultiCutBlend16", 0, 0, 16;
    // Singular path budget: plies (x4) per ply of singular extension on a root path
    // (8 = one per 2 plies, the 4 Dec se-cheap-v1 setting).
    se_path_plies_x4, "SePathPliesX4", 8, 4, 24;
    // Double singular extension at non-PV nodes when the alternatives score more than this
    // below the singular beta; the maximum = off. 48 is about the median gap of non-PV
    // singular moves (16.6k of them, 40 positions at depth 15), so about half of that sample gets two plies.
    // Double extensions are common in current engines (public forum posts); node type, margin and
    // budget here come from our own counts.
    se_double_margin, "SeDoubleMargin", 44, 0, 100000;
    // ProbCut margin over beta.
    probcut_margin, "ProbcutMargin", 223, 80, 400;
    // SEE pruning: quiets below -margin * depth^2, captures below -margin * depth.
    see_quiet_margin, "SeeQuietMargin", 16, 5, 60;
    see_capture_margin, "SeeCaptureMargin", 96, 30, 250;
    // Reverse futility: growth per ply past depth 3.
    rfp_deep_step, "RfpDeepStep", 91, 40, 200;
    // Root aspiration half-window (widened by 2x this per fail).
    aspiration_window, "AspirationWindow", 20, 10, 100;
    // History bonus = min(mul * depth, max).
    history_bonus_mul, "HistoryBonusMul", 154, 64, 400;
    history_bonus_max, "HistoryBonusMax", 1132, 512, 4096;
    // LMR: table = ln d * ln m * 1000 / div + base / 1000 plies, kept in 1/1024 ply. The base
    // gives the same mean reduction (2.21 plies) as the table that was rounded to whole plies
    // with base 500, measured on the same 3.4M late quiets.
    lmr_table_div, "LmrTableDiv", 1920, 1200, 3500;
    lmr_table_base, "LmrTableBase", -250, -1500, 1000;
    // LMR adjustments, 1/1024 ply each.
    lmr_extra_1024, "LmrExtra1024", 1112, 0, 2048;
    lmr_check_1024, "LmrCheck1024", 963, 0, 2048;
    lmr_priority_1024, "LmrPriority1024", 1016, 0, 2048;
    lmr_child_eval_1024, "LmrChildEval1024", 1168, 0, 2048;
    lmr_child_eval_margin, "LmrChildEvalMargin", 13, 0, 100;
    // By how full the board is (`fullness` in search.rs), 0 = off: extra LMR in 1/1024 ply, and
    // the reverse futility and futility margins in percent, both as added on a full board and
    // taken away on an empty one.
    lmr_full_1024, "LmrFull1024", 0, -2048, 2048;
    margin_full_pct, "MarginFullPct", -8, -80, 80;
    // Rounding of the summed fractional reduction (512 = to nearest).
    lmr_round_1024, "LmrRound1024", 512, 0, 1023;
    // Razoring margins (depth 1 / 2), split from the move-futility margin they used to share:
    // razoring errs 1.6-2.2% of the time, move futility < 0.2% (search agent, 4 Dec).
    razor_margin_d1, "RazorMarginD1", 117, 0, 500;
    razor_margin_d2, "RazorMarginD2", 226, 0, 700;
    // Null move needs static eval >= beta + this.
    nmp_eval_margin, "NmpEvalMargin", 7, 0, 150;
    // Extra LMR when the static eval is not improving, 1/1024 ply (adds to LmrNotImproving).
    lmr_not_improving_1024, "LmrNotImproving1024", 304, 0, 2048;
    // Depth-scaled LMR at expected all-nodes (neither PV nor cut node): extra
    // LmrAllNodeSlope1024 / 1024 ply per ply of depth above LmrAllNodeMinDepth.
    // 0 = off (the old rule; a flat all-node term lost at LTC on 26 Nov).
    lmr_all_node_slope_1024, "LmrAllNodeSlope1024", 0, 0, 512;
    lmr_all_node_min_depth, "LmrAllNodeMinDepth", 6, 2, 16;
    // LMR reduction removed at non-PV nodes whose position was on the PV (TT bit); 0 = off.
    tt_pv_lmr_1024, "TtPvLmr1024", 1104, 0, 2048;
    // Pawn-structure history (quiet moves by piece and destination, per pawn
    // structure slot): weight in quiet ordering and in the coupled history the
    // pruning and LMR terms read, in % of the table value. Both 0 = off (the
    // table is then neither read nor written).
    pawn_hist_order_pct, "PawnHistOrderPct", 0, 0, 200;
    pawn_hist_coupled_pct, "PawnHistCoupledPct", 0, 0, 200;
    // LMR for captures (not the TT move): the quiet table scaled by
    // LmrCapture1024 / 1024, plus the cut-node term, minus the check term.
    // 0 = captures are never reduced (the old rule). LmrCaptureBadOnly = 1
    // limits it to losing captures (the BadCapture stage).
    lmr_capture_1024, "LmrCapture1024", 0, 0, 2048;
    lmr_capture_bad_only, "LmrCaptureBadOnly", 1, 0, 1;

    // ---- Search-coupling programme step 1 (plan.md, 7 Dec): the remaining
    // hard-coded search literals, defaults = the old constants (bench-identical).
    // Pruning depth limits and offsets.
    // Move futility: value = static eval + FutilityBase + FutilityMarginD1 * depth / 2, up to this depth.
    futility_base, "FutilityBase", 0, -100, 200;
    futility_max_depth, "FutilityMaxDepth", 8, 3, 12;
    // Quiet / capture SEE prunes apply up to these depths.
    see_quiet_max_depth, "SeeQuietMaxDepth", 8, 3, 12;
    see_capture_max_depth, "SeeCaptureMaxDepth", 6, 2, 10;
    probcut_min_depth, "ProbcutMinDepth", 5, 3, 9;
    // IIR from this depth (>= 4: futility/RFP/razoring decide on the true depth).
    iir_min_depth, "IirMinDepth", 4, 4, 10;
    // Aspiration: each fail widens the failing side by AspirationWindow * AspirationWidenMul,
    // and that step grows by AspirationWidenGrowthPct % per fail (0 = linear, the old rule).
    aspiration_widen_mul, "AspirationWidenMul", 2, 1, 8;
    aspiration_widen_growth_pct, "AspirationWidenGrowthPct", 0, 0, 200;
    // Time management: a score drop of more than ScoreDropMargin cp vs the last
    // iteration scales the soft target by ScoreDropExtendPct / 100.
    score_drop_margin, "ScoreDropMargin", 40, 10, 150;
    score_drop_extend_pct, "ScoreDropExtendPct", 125, 100, 250;
    // Correction history (search.rs CorrectionHistory): entry bound, bonus = residual * depth / div,
    // weights out of 1024 per table.
    corr_limit, "CorrLimit", 1105, 256, 4096;
    corr_bonus_depth_div, "CorrBonusDepthDiv", 5, 2, 32;
    corr_weight_pawn, "CorrWeightPawn", 59, 0, 256;
    corr_weight_nonpawn, "CorrWeightNonPawn", 50, 0, 256;
    corr_weight_minor, "CorrWeightMinor", 47, 0, 256;
    corr_weight_cont, "CorrWeightCont", 42, 0, 256;
    // Capture history: ordering divisor (vs 16 * SEE) and the capture SEE prune's shift divisor.
    capture_history_div, "CaptureHistoryDiv", 8, 2, 32;
    capture_history_see_div, "CaptureHistorySeeDiv", 64, 16, 256;
    // History updates, in % of history_bonus(depth): malus on the other tried quiets
    // (main + continuation), the continuation-history share of both, and capture bonus/malus.
    history_malus_pct, "HistoryMalusPct", 100, 25, 300;
    cont_history_pct, "ContHistoryPct", 100, 25, 300;
    capture_history_bonus_pct, "CaptureHistoryBonusPct", 100, 25, 300;
    capture_history_malus_pct, "CaptureHistoryMalusPct", 100, 25, 300;

    // ---- History coupling (search-coupling programme step 1, second half): the quiet
    // prunes and LMR read h = main + continuation quiet history (each within +-16384).
    // Coefficients per 16384 history units (one table's bound). Prune terms: 0 = off (the
    // default, neutral); positive = good history prunes less, bad history more.
    // Quiet SEE threshold and futility value: + h * Mul / 16384 cp; LMP limit: + h * Mul16 / 16
    // / 16384 moves.
    see_quiet_hist_mul, "SeeQuietHistMul", 0, -64, 256;
    futility_hist_mul, "FutilityHistMul", 0, -64, 256;
    lmp_hist_mul_16, "LmpHistMul16", 0, -64, 128;
    // LMR for non-killer quiets: r -= LmrHistOffset1024 + h * LmrHistMul1024 / 16384 (1/1024
    // ply), replacing the old LmrPriority1024 step for positive-history quiets; defaults fitted
    // to match that step on average (see search.rs). LmrHistContinuous = 0 restores the old step.
    lmr_hist_continuous, "LmrHistContinuous", 0, 0, 1;
    lmr_hist_mul_1024, "LmrHistMul1024", 1024, -512, 3072;
    lmr_hist_offset_1024, "LmrHistOffset1024", 288, -1024, 2048;
    // ---- Experiment help-ceiling (src/help.rs): an uncharged helper answers for deep nodes. All off by default.
    // Depth left from which nodes are asked about (0 = no helper); nodes of the helper's search; its hash in MB.
    help_min_depth, "HelpMinDepth", 0, 0, 64;
    help_nodes, "HelpNodes", 1000, 1, 100000000;
    help_hash, "HelpHash", 16, 1, 256;
    // An answer may be used once this many nodes have passed since the question (1 = from the second visit).
    help_delay, "HelpDelay", 0, 0, 100000000;
    // Uses. Eval: the answer's score is the node's static eval. Leaf: percent of (score - static eval) added to
    // every static eval below the node, quiet answers only. Move: 1 = first move where the table has none, 2 = always.
    help_eval, "HelpEval", 0, 0, 1;
    help_leaf, "HelpLeaf", 0, 0, 200;
    help_move, "HelpMove", 0, 0, 2;
    // Cut: used as an exact hash entry of the depth it reached. Rest: extra reduction of other quiets (1/1024 ply).
    help_cut, "HelpCut", 0, 0, 1;
    help_rest, "HelpRest", 0, 0, 4096;
    // Far: scores further from the window than HelpFar cp per ply lose HelpFarPlies plies (0 = off).
    help_far, "HelpFar", 0, 0, 1000;
    help_far_plies, "HelpFarPlies", 2, 1, 6;
    // Control: 1 = the error found at another node and a random legal move instead of the answer.
    help_random, "HelpRandom", 0, 0, 1;
    help_log, "HelpLog", 0, 0, 2;
    // A real helper's limits: it takes one question every HelpGap nodes (0 = any number at once) and drops those that
    // would wait for more than 64 others. HelpAgain = 1: a position whose answer was not deep enough may be asked about again.
    help_gap, "HelpGap", 0, 0, 1000000;
    // Of 100,000 reduced quiets with 6+ plies left, how many to label (written to stderr; the search is not touched).
    help_label, "HelpLabel", 0, 0, 100000;
    help_again, "HelpAgain", 0, 0, 1;
}

#[cfg(test)]
mod tests {
    #[test]
    fn defaults_inside_ranges() {
        for &(name, d, lo, hi) in super::ALL {
            assert!(lo <= d && d <= hi, "{name}");
        }
    }
}
