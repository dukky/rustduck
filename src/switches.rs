//! Runtime on/off switches for the combined-match test branch (never merged;
//! docs/combined-match.md). Every switch is a UCI spin option, 0 (off) by
//! default, and with all of them off the search is main's, node for node.
//!
//! They must be listed by `uci` in the ordinary release build: fastchess drops
//! an option the engine does not declare, with only a warning.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

macro_rules! switches {
    ($($(#[$doc:meta])* $name:ident, $uci:literal;)*) => {
        #[allow(non_upper_case_globals)]
        mod cell {
            use std::sync::atomic::AtomicBool;
            $(pub(super) static $name: AtomicBool = AtomicBool::new(false);)*
        }
        $(
            $(#[$doc])*
            #[inline(always)]
            pub(crate) fn $name() -> bool {
                cell::$name.load(Relaxed)
            }
        )*
        const ALL: &[(&str, &AtomicBool)] = &[$(($uci, &cell::$name),)*];
    };
}

switches! {
    /// Failed-cut-node LMR (`cut-fail-1024`).
    cut_fail, "SwCutFail";
    /// Follow-up quiet history (`search-followup-hist`).
    followup, "SwFollowup";
    /// Eval-change quiet history (`search-evaldiff-hist`); with SwFollowup, `search-hist-stack`.
    eval_hist, "SwEvalHist";
    /// Singular verification off: no singular extension, multi-cut or negative extension.
    no_singular, "SwNoSingular";
    /// TT cutoffs at PV nodes below the root allowed again, as before 20 Nov (`pv-no-tt-cut` undone).
    pv_tt_cut, "SwPvTtCut";
    /// Known handicap: the search runs at 1/1.6 of its speed (`Search::handicap`).
    slow_a, "SwSlowA";
    /// The same again; with both on, 1/2.56.
    slow_b, "SwSlowB";
    /// Adaptive LMR controller, gain 1024 (`search-adaptlmr-r1`).
    adapt_lmr, "SwAdaptLmr";
    /// Deeper null-move reduction far above beta (`nmp-gap-200`).
    nmp_gap, "SwNmpGap";
    /// Capture history also orders the capture-only pickers of qsearch and ProbCut (`revisit-qs-caphist`).
    qs_caphist, "SwQsCaphist";
}

/// `name` in lower case; returns whether it was a switch.
pub(crate) fn set(name: &str, value: i32) -> bool {
    match ALL.iter().find(|(uci, _)| uci.eq_ignore_ascii_case(name)) {
        Some((_, cell)) => {
            cell.store(value != 0, Relaxed);
            true
        }
        None => false,
    }
}

pub(crate) fn print_uci_options() {
    for (uci, _) in ALL {
        println!("option name {uci} type spin default 0 min 0 max 1");
    }
}
