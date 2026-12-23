//! On/off switches for the major parts of the search, to measure what each is
//! worth in games (one part off against all on). A measuring tool: every switch
//! is on by default, and the default search is identical to one without them.
//!
//! The options are listed in every build's `uci` output, because match runners
//! drop options an engine does not list.

macro_rules! parts {
    ($($id:ident, $uci:literal, $max:expr, $what:literal;)*) => {
        #[allow(dead_code)] // ThreatOrder is applied by `setoption` itself
        #[derive(Clone, Copy)]
        pub(crate) enum Part { $($id,)* }
        /// UCI name, highest value, what 0 does.
        pub(crate) const PARTS: &[(&str, u8, &str)] = &[$(($uci, $max, $what),)*];
    };
}

// Values: 1 = on (default), 0 = off. The Lmr* terms: 0 = the term is given out at
// random as often as normal, so that the reductions keep about the same size and
// only the information is lost; 2 = the term is removed.
parts! {
    NullMove, "PartNullMove", 1, "no null-move search";
    Lmr, "PartLmr", 1, "no late move reductions below the root";
    RootLmr, "PartRootLmr", 1, "no reductions at the root";
    LmrHistory, "PartLmrHistory", 2, "LMR ignores quiet and continuation history";
    LmrRefutation, "PartLmrRefutation", 2, "LMR treats killers and the counter move as ordinary";
    LmrCutNode, "PartLmrCutNode", 2, "LMR ignores the expected cut node";
    LmrImproving, "PartLmrImproving", 2, "LMR ignores improving";
    LmrChildEval, "PartLmrChildEval", 2, "LMR ignores the child's static eval";
    LmrTtPv, "PartLmrTtPv", 2, "LMR ignores the was-on-the-PV bit";
    RevFutility, "PartRevFutility", 1, "no reverse futility pruning";
    Futility, "PartFutility", 1, "no futility pruning of quiets";
    MoveCount, "PartMoveCount", 1, "no late move (move count) pruning";
    SeeQuiet, "PartSeeQuiet", 1, "no exchange pruning of quiets";
    SeeCapture, "PartSeeCapture", 1, "no exchange pruning of captures";
    ProbCut, "PartProbCut", 1, "no ProbCut";
    Razoring, "PartRazoring", 1, "no razoring";
    Singular, "PartSingular", 1, "no singular search at all";
    SingularExt, "PartSingularExt", 1, "a singular move is not extended";
    MultiCut, "PartMultiCut", 1, "no multi-cut return (falls through to the negative extension)";
    NegativeExt, "PartNegativeExt", 1, "no negative extension";
    Iir, "PartIir", 1, "no internal iterative reduction";
    CheckExt, "PartCheckExt", 1, "no check extension";
    Aspiration, "PartAspiration", 1, "every iteration uses the full window";
    History, "PartHistory", 1, "quiet history stays empty";
    ContHistory, "PartContHistory", 1, "continuation history stays empty";
    CaptureHistory, "PartCaptureHistory", 1, "capture history stays empty";
    Killers, "PartKillers", 1, "no killer moves";
    CounterMove, "PartCounterMove", 1, "no counter moves";
    ThreatOrder, "PartThreatOrder", 1, "history not split by threats, no escape bonus";
    Correction, "PartCorrection", 1, "correction history stays empty";
    TtCutoff, "PartTtCutoff", 1, "no table cutoffs in the main search (moves and evals still used)";
    TtEval, "PartTtEval", 1, "table scores do not tighten the static eval";
    QsTt, "PartQsTt", 1, "no table cutoffs in quiescence";
    QsSee, "PartQsSee", 1, "quiescence also searches losing captures";
    TtReplace, "PartTtReplace", 1, "always replace: no preference for deep or recent entries";
}

#[derive(Clone, Copy)]
pub(crate) struct Parts([u8; PARTS.len()]);

impl Default for Parts {
    fn default() -> Self {
        Self([1; PARTS.len()])
    }
}

impl Parts {
    /// The part is not switched off (0).
    #[inline(always)]
    pub(crate) fn on(&self, p: Part) -> bool {
        self.0[p as usize] != 0
    }

    /// An LMR term that applies when `cond` holds: `term` then, else 0. Off (0):
    /// `term` for a random `freq` / 1024 of the moves, drawn from the child's
    /// key and the part (so the same position always draws the same). 2: never.
    #[inline(always)]
    pub(crate) fn term(&self, key: u64, p: Part, cond: bool, term: i32, freq: u64) -> i32 {
        let applies = match self.0[p as usize] {
            1 => cond,
            0 => (key ^ ((p as u64 + 1) << 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 54 < freq,
            _ => false,
        };
        if applies {
            term
        } else {
            0
        }
    }

    /// `name` in lower case; returns whether it is one of ours.
    pub(crate) fn set(&mut self, name: &str, value: i32) -> bool {
        for (i, (uci, max, _)) in PARTS.iter().enumerate() {
            if name == uci.to_ascii_lowercase() {
                self.0[i] = value.clamp(0, *max as i32) as u8;
                return true;
            }
        }
        false
    }

    pub(crate) fn print_uci_options() {
        for (uci, max, _) in PARTS {
            println!("option name {uci} type spin default 1 min 0 max {max}");
        }
    }
}

/// How often each LMR term applies, out of 1024 reduced quiets: measured on
/// 88 positions from fast self-play at 100k nodes each and 11 at 1M nodes
/// (between the two). A refutation move counts as an ordinary one with history.
pub(crate) mod lmr_freq {
    pub(crate) const REFUTATION: u64 = 160;
    pub(crate) const HISTORY: u64 = 160;
    pub(crate) const CUT_NODE: u64 = 276;
    pub(crate) const TT_PV: u64 = 82;
    pub(crate) const IMPROVING: u64 = 763;
    pub(crate) const CHILD_EVAL: u64 = 118;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_on_and_options_reach_their_part() {
        let mut p = Parts::default();
        assert!(p.0.iter().all(|&v| v == 1));
        for (i, (uci, max, _)) in PARTS.iter().enumerate() {
            assert!(uci.starts_with("Part"));
            assert!(p.set(&uci.to_ascii_lowercase(), 9));
            assert_eq!(p.0[i], *max);
            assert!(p.set(&uci.to_ascii_lowercase(), 0));
            assert_eq!(p.0.iter().filter(|&&v| v == 0).count(), 1);
            assert!(p.set(&uci.to_ascii_lowercase(), 1));
        }
        assert!(!p.set("partnothing", 0));
    }

    #[test]
    fn random_terms_keep_their_frequency() {
        let mut p = Parts::default();
        p.set("partlmrcutnode", 0);
        let hits = (0..100_000u64)
            .filter(|&k| p.term(k.wrapping_mul(0xD6E8_FEB8_6659_FD93), Part::LmrCutNode, false, 1, 276) == 1)
            .count();
        assert!((26_000..28_000).contains(&hits), "{hits}");
        assert_eq!(p.term(1, Part::LmrHistory, true, 7, 0), 7);
        assert_eq!(p.term(1, Part::LmrHistory, false, 7, 1024), 0);
    }
}
