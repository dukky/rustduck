//! Skip some of the late moves that the rules let through (docs/skip-guide-2027-01-01.md): four small tables, fitted on the
//! engine's own searches, add up to the log odds that a move matters and that the engine's search of it would say so.
use super::*;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

#[rustfmt::skip]
#[path = "late_tables.rs"]
mod tables;

/// A move marked under -this (1/64 nat) is skipped; 0 = off.
pub(crate) static SKIP: AtomicI32 = AtomicI32::new(0);
/// Control: marks dealt out at random among moves of the same depth, kind and place in the list.
pub(crate) static DEAL: AtomicI32 = AtomicI32::new(0);
pub(super) const MAX_DEPTH: i32 = 8;

/// What the moves of a node share.
pub(super) struct Late {
    base: i32,
    place: &'static [[i16; 5]; 12],
    lesser: [u64; 8],
    all: u64,
}

fn step<const N: usize>(x: i32, e: [i32; N]) -> usize {
    e.iter().map(|&a| (x >= a) as usize).sum()
}

impl Late {
    /// `value`: static value minus alpha; `tt`: depth and score minus alpha of the table's entry.
    pub(super) fn new(maps: &ThreatMaps, depth: i32, value: i32, cut: bool, tt: Option<(i32, i32)>) -> Self {
        let d = depth.clamp(0, 8) as usize;
        let m = step(value, [-180, -110, -65, -37, -25, -15, -6, 0, 6, 15, 30, 60]);
        let (age, score) = tt.map_or((0, 0), |(t, s)| (step(t - depth, [-90, -3, 0]), s));
        let h = step(score, [-150, -60, -20, 0, 20, 60, 150]);
        Late {
            base: tables::BIAS + tables::MARGIN[d][m][cut as usize] as i32 + tables::HASH[age][h] as i32 + SKIP.load(Relaxed),
            place: &tables::PLACE[d],
            lesser: [0, maps.pawn, maps.pawn, maps.minor, maps.rook, 0, 0, 0],
            all: maps.all,
        }
    }
    /// Under 0: skip. `place`: moves looked at before this one; `class`: 0 good capture, 1 bad capture, 2 killer or counter move, 3 quiet of good history, 4 other quiet.
    #[inline(always)]
    pub(super) fn mark(&self, board: &Board, mv: Move, place: usize, class: usize) -> i32 {
        let k = mover_kind(board, mv);
        let state = |s: u8| if self.lesser[k & 7] >> s & 1 != 0 { 3 } else { (self.all >> s & 1) as usize };
        let p = step(place as i32, [1, 2, 3, 4, 6, 8, 10, 13, 17, 22, 30]);
        self.base + self.place[p][class] as i32 + (tables::STATE[k][state(mv.from())][state(mv.to())] as i32)
    }
}
