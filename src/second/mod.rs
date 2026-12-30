//! Research only (docs/mcts-lessons-2026-12-30.md): a second net's opinion mixed into the evaluation, its time not counted.
//! Never merged. Off by default (`Mix` 0). The mixing is that of the Monte Carlo engine:
//! expected score v = tanh(cp / 297); mixed = (1 - w) v + w v2, and back to centipawns.
//! `RUSTDUCK_NET2=<file>` is a 512-wide value net of the Monte Carlo engine (`MixKind` 1; scale tanh(out / 800)),
//! `RUSTDUCK_NET3=<file>` the net of Rustduck before the threat net (`MixKind` 2).
//! `MixScalePct` multiplies the mixed value, so that the mean size of the evaluation stays the same.
#![allow(dead_code, unused_imports, clippy::all)]

pub(crate) const H_OWN: usize = 512;
#[path = "own/nnue.rs"]
mod own;
#[path = "prev/nnue.rs"]
pub(crate) mod prev;

use crate::Board;
use std::cell::RefCell;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

static MIX: AtomicI32 = AtomicI32::new(0);
static KIND: AtomicI32 = AtomicI32::new(1);
/// Quiet checks are not dropped by the move count or by the exchange test (test D).
static KEEP: AtomicI32 = AtomicI32::new(0);
static SCALE: AtomicI32 = AtomicI32::new(1000);

#[inline(always)]
pub(crate) fn keep_checks() -> bool {
    KEEP.load(Relaxed) != 0
}

pub(crate) fn set_option(name: &str, value: &str) -> bool {
    let at = match name {
        "mix" => &MIX,
        "mixkind" => &KIND,
        "mixscale" => &SCALE,
        "keepchecks" => &KEEP,
        _ => return false,
    };
    at.store(value.trim().parse().expect("a number"), Relaxed);
    true
}

fn file(var: &str) -> Vec<u8> {
    std::fs::read(crate::env_var(var).expect(var)).expect(var)
}

fn own_net() -> Arc<own::Network> {
    static N: OnceLock<Arc<own::Network>> = OnceLock::new();
    N.get_or_init(|| Arc::new(own::Network::from_bytes(&file("NET2")).expect("NET2"))).clone()
}
fn prev_net() -> Arc<prev::Network> {
    static N: OnceLock<Arc<prev::Network>> = OnceLock::new();
    N.get_or_init(|| Arc::new(prev::Network::from_bytes(&file("NET3")).expect("NET3"))).clone()
}

thread_local! {
    static OWN: RefCell<Option<Box<own::NnueState>>> = const { RefCell::new(None) };
    static PREV: RefCell<Option<Box<prev::NnueState>>> = const { RefCell::new(None) };
}

/// The second net's expected score (win minus loss) for the side to move.
pub(crate) fn opinion(board: &Board, kind: i32) -> f32 {
    if kind == 1 {
        OWN.with_borrow_mut(|s| {
            let st = s.get_or_insert_with(|| Box::new(own::NnueState::new(own_net(), board)));
            (st.evaluate_board(board) as f32 / 800.0).tanh()
        })
    } else {
        // the search carries the old net's accumulators move by move, as its own
        if let Some(st) = board.second.as_deref() {
            return (st.evaluate(board.side_to_move, board.bb.occ_all().count_ones()) as f32 / 2.0 / 297.0).tanh();
        }
        PREV.with_borrow_mut(|s| {
            let st = s.get_or_insert_with(|| Box::new(prev::NnueState::new(prev_net(), board)));
            st.refresh(board);
            (st.evaluate(board.side_to_move, board.bb.occ_all().count_ones()) as f32 / 2.0 / 297.0).tanh()
        })
    }
}

/// `eval` (engine units) with the second net's part.
#[inline(always)]
pub(crate) fn mixed(board: &Board, eval: i32) -> i32 {
    let w = MIX.load(Relaxed);
    if w == 0 { eval } else { mix(board, eval, w) }
}

#[inline(never)]
fn mix(board: &Board, eval: i32, w: i32) -> i32 {
    // Beyond 9 pawns both say "won"; the difference carries nothing.
    if eval.abs() >= 900 {
        return eval;
    }
    let (w, v) = (w as f32 / 100.0, (eval as f32 / 297.0).tanh());
    let m = ((1.0 - w) * v + w * opinion(board, KIND.load(Relaxed))).clamp(-0.9975, 0.9975);
    (m.atanh() * 297.0 * SCALE.load(Relaxed) as f32 / 1000.0).round() as i32
}

/// `opinion`: FEN | value of the net, second net and old net (win minus loss, side to move), engine units of the net.
pub(crate) fn print_opinion(board: &mut Board, net: Option<Arc<crate::nnue::Network>>) {
    board.attach_nnue(net);
    let e = board.nnue.as_ref().map_or(0, |st| crate::eval::nnue_for_side(board, st));
    let get = |var: &str, k: i32| if crate::env_var(var).is_ok() { opinion(board, k) } else { f32::NAN };
    println!("{}|{} {:.5} {:.5}", crate::tune::board_to_fen(board), e, get("NET2", 1), get("NET3", 2));
}

/// Attach the old net's accumulators when it is mixed in, detach them otherwise.
pub(crate) fn attach(board: &mut Board) {
    let had = board.second.take();
    if MIX.load(Relaxed) != 0 && KIND.load(Relaxed) == 2 {
        let net = prev_net();
        board.second = Some(match had {
            Some(mut st) if st.uses(&net) => {
                st.refresh(board);
                st
            }
            _ => Box::new(prev::NnueState::new(net, board)),
        });
    }
}
