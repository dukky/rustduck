//! Lazy evaluation (`LazyRule`, off by default): a child's value is foretold from its parent's and running means of what
//! moves of its kind did to the value (the predictor of `lazy-eval`, a4c2c668). Where even the foretold value less a
//! margin stands pat or prunes by reverse futility, the net does not run. The margins are not one number, as they were
//! on 22 December: they were set per rule and kind of the last capture so that a fixed share of the skips is wrong
//! (docs/cheap-net-2026-12-30.md, branch cheap-trainer-1230).

use crate::{Move, Undo, MAX_PLY};

/// No value: in check, not evaluated, or no parent's.
pub(crate) const UNKNOWN: i32 = i32::MIN;

/// The move into a ply, as the means are indexed by it.
#[derive(Clone, Copy)]
struct Step {
    kind: u8,
    /// 0 for a quiet move, 1 + the kind taken, 7 for a promotion.
    cap: u8,
    /// From the mover's side.
    to: u8,
    side: u8,
    from_to: u16,
    /// False for a null move.
    known: bool,
}

#[derive(Clone, Copy)]
struct At {
    step: Step,
    /// The net's value of the position.
    raw: i32,
    /// Sum and number of what the means left unexplained for the moves made from here so far.
    rest: (i32, i32),
}

#[derive(Clone)]
pub(crate) struct Lazy {
    at: [At; MAX_PLY + 2],
    /// 1/16 points: by kind, captured kind and square, and what that leaves by side, from and to.
    step: [[[i16; 64]; 8]; 8],
    from_to: [[i16; 4096]; 2],
}

const ONE: i32 = 16;
/// Weights (1/64) of the two means and of the siblings' mean: least squares on our own searches (22 December).
const WEIGHTS: [i32; 3] = [54, 38, 48];

/// Which rule a foretold value is for.
#[derive(Clone, Copy)]
pub(crate) enum For {
    StandPat,
    ReverseFutility,
    /// The look at a late quiet's child before it is searched.
    Look,
}
const NEVER: i32 = 1 << 20;
/// Points a foretold value must be beyond the bound, by rule (`For`) and `Step::cap`, for 0.1%, 0.3% and 1% of the skips
/// to be wrong: 2.3M evaluations of 57 searches of 400,000 nodes, positions from all of a game. (Margins from openings
/// were a third smaller and wrong twice as often as meant in the rest of a game.)
const MARGINS: [[[i32; 8]; 3]; 3] = [
    [[440, 516, 778, 819, 1162, NEVER, NEVER, NEVER], [344, 422, 704, 707, 766, NEVER, NEVER, NEVER], [297, NEVER, NEVER, NEVER, NEVER, NEVER, NEVER, NEVER]],
    [[371, 378, 678, 750, 1162, NEVER, NEVER, NEVER], [253, 314, 656, 551, 766, NEVER, NEVER, NEVER], [210, NEVER, NEVER, NEVER, NEVER, NEVER, NEVER, NEVER]],
    [[253, 256, 551, 664, 1093, NEVER, NEVER, NEVER], [145, 231, 459, 465, 738, NEVER, NEVER, NEVER], [107, NEVER, NEVER, NEVER, NEVER, NEVER, NEVER, NEVER]],
];

/// Whether any of this is in use.
#[inline(always)]
pub(crate) fn on() -> bool {
    crate::tunables::lazy_rule() != 0
}

impl Lazy {
    pub(crate) fn new_boxed() -> Box<Self> {
        let step = Step { kind: 0, cap: 0, to: 0, side: 0, from_to: 0, known: false };
        Box::new(Lazy { at: [At { step, raw: UNKNOWN, rest: (0, 0) }; MAX_PLY + 2], step: [[[0; 64]; 8]; 8], from_to: [[0; 4096]; 2] })
    }

    pub(crate) fn clear(&mut self) {
        *self = *Self::new_boxed();
    }

    /// `mv` was just made, into `ply`.
    #[inline(always)]
    pub(crate) fn moved(&mut self, ply: usize, mv: Move, undo: &Undo) {
        if !on() {
            return;
        }
        let side = undo.moved_piece.color as u8;
        // Quiescence can go deeper than there are places.
        let Some(at) = self.at.get_mut(ply) else { return };
        at.step = Step {
            kind: undo.moved_piece.kind as u8,
            cap: if mv.promotion().is_some() { 7 } else { undo.captured.map_or(0, |p| p.kind as u8 + 1) },
            to: if side == 0 { mv.to() } else { mv.to() ^ 56 },
            side,
            from_to: mv.from() as u16 * 64 + mv.to() as u16,
            known: true,
        };
    }

    #[inline(always)]
    pub(crate) fn null_moved(&mut self, ply: usize) {
        if on() {
            self.at[ply].step.known = false;
        }
    }

    /// The means a step belongs to.
    #[inline(always)]
    fn means(&mut self, s: Step) -> (&mut i16, &mut i16) {
        (
            &mut self.step[s.kind as usize & 7][s.cap as usize & 7][s.to as usize & 63],
            &mut self.from_to[s.side as usize & 1][s.from_to as usize & 4095],
        )
    }

    /// What the net should say of the position at `ply`, for its side to move, and how far that has to be beyond a
    /// bound of rule `f`.
    #[inline(always)]
    pub(crate) fn foretell(&mut self, ply: usize, f: For) -> Option<(i32, i32)> {
        let (step, parent) = (self.at.get(ply)?.step, self.at[ply - 1]);
        if !step.known || parent.raw == UNKNOWN {
            return None;
        }
        let margin = MARGINS[(crate::tunables::lazy_rule() - 1).clamp(0, 2) as usize][f as usize][step.cap as usize & 7];
        if margin == NEVER {
            return None;
        }
        let (a, b) = self.means(step);
        let gain = *a as i32 * WEIGHTS[0] + *b as i32 * WEIGHTS[1] + parent.rest.0 / (parent.rest.1 + 1) * WEIGHTS[2];
        Some((-parent.raw - gain / (64 * ONE), margin))
    }

    /// The net's value of the position at `ply`, `UNKNOWN` in check: the means learn from it.
    #[inline(always)]
    pub(crate) fn note(&mut self, ply: usize, raw: Option<i32>) {
        if !on() || ply >= self.at.len() {
            return;
        }
        self.at[ply].raw = raw.unwrap_or(UNKNOWN);
        self.at[ply].rest = (0, 0);
        let Some(raw) = raw else { return };
        if ply == 0 || !self.at[ply].step.known || self.at[ply - 1].raw == UNKNOWN {
            return;
        }
        let gain = (-raw - self.at[ply - 1].raw).clamp(-600, 600) * ONE;
        let (a, b) = self.means(self.at[ply].step);
        let rest = gain - *a as i32;
        *a += (rest / 32) as i16;
        *b += ((rest - *b as i32) / 16) as i16;
        let r = &mut self.at[ply - 1].rest;
        *r = (r.0 + rest, r.1 + 1);
    }
}

/// The score a node that ends on a foretold value hands up: at `LazyScorePct` 100 what the value exceeds with the
/// rule's certainty, at 0 the foretold value itself; at least `least`.
#[inline(always)]
pub(crate) fn score(foretold: i32, margin: i32, least: i32) -> i32 {
    (foretold - margin * crate::tunables::lazy_score_pct() / 100).max(least)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foretells_a_repeated_move() {
        let mut l = Lazy::new_boxed();
        let step = Step { kind: 1, cap: 0, to: 21, side: 0, from_to: 6 * 64 + 21, known: true };
        l.at[1].step = step;
        let to_learn = |l: &mut Lazy, raw: i32| {
            // `note` does nothing while the rule is off.
            let gain = (-raw - l.at[0].raw).clamp(-600, 600) * ONE;
            let (a, b) = l.means(step);
            let rest = gain - *a as i32;
            *a += (rest / 32) as i16;
            *b += ((rest - *b as i32) / 16) as i16;
        };
        assert!(l.foretell(1, For::StandPat).is_none());
        l.at[0].raw = 100;
        assert_eq!(l.foretell(1, For::StandPat), Some((-100, 440)));
        for _ in 0..400 {
            to_learn(&mut l, -180);
        }
        let (v, _) = l.foretell(1, For::StandPat).unwrap();
        assert!((-180..=-160).contains(&v), "{v}");
        l.at[1].step.known = false;
        assert!(l.foretell(1, For::StandPat).is_none());
    }
}
