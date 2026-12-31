//! Research only, never merged: every static evaluation the mean of two nets, the second one's time not counted
//! (ceiling test, `research/net-mean-1231`). `nnue.rs`, `nnue_head.rs`, `nnue_head_neon.rs`, `nnue_layout.rs` and
//! `rel.rs` here are main's own, copied by `research/net-mean-1231/copy.py` with another shape: 1,536 columns, a first
//! layer of 32 and a linear output (the 1/10-scale net `rel512c`). Feature `second-as-main`: main's shape, for controls.
//!
//! Options: `MixFile` the second net (net and relation rows in one file), `Mix` its weight in percent (0: main alone),
//! `MixScale` a factor in thousandths on the mean. Expected score of either net: `1 / (1 + exp(-net units / 288))`, the
//! scale fitted to both alike; the mean of the two goes back to engine units the same way.
#![allow(dead_code, unused_imports, unused_macros, clippy::all)]

pub(crate) mod nnue;
pub(crate) mod rel;

use crate::{eval::NNUE_EVAL_DIV, Board};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Net units (hundredths of a pawn before `NNUE_EVAL_DIV`) of one step of the logistic curve.
const UNITS: f64 = 288.0;

static MIX: AtomicI32 = AtomicI32::new(0);
static SCALE: AtomicI32 = AtomicI32::new(1000);
static NET: Mutex<Option<Arc<nnue::Network>>> = Mutex::new(None);

/// Whether this was one of our options. A bad value ends the program: a match must not go on without the mean.
pub(crate) fn set_option(name: &str, value: &str) -> bool {
    let number = |lo: i32, hi: i32| {
        let v: i32 = value.trim().parse().unwrap_or_else(|_| panic!("{name}: not a number: {value}"));
        assert!((lo..=hi).contains(&v), "{name}: {v} is not from {lo} to {hi}");
        v
    };
    match name {
        "mix" => MIX.store(number(0, 100), Relaxed),
        "mixscale" => SCALE.store(number(1, 4000), Relaxed),
        "mixfile" => {
            let path = value.trim();
            *NET.lock().unwrap() = if path.is_empty() || path == "<empty>" {
                None
            } else {
                let net = nnue::Network::load(path).unwrap_or_else(|e| panic!("MixFile {path}: {e}"));
                println!("info string second net {path}, feature weights {}", nnue::ft_kind_name(net.ft_kind()));
                Some(Arc::new(net))
            };
        }
        _ => return false,
    }
    true
}

/// Attaches the second net's accumulators for `board` if it has a weight, detaches them otherwise. `with`: whether the
/// first net is attached.
pub(crate) fn attach(board: &mut Board, with: bool) {
    let old = board.second.take();
    if !with || MIX.load(Relaxed) == 0 {
        return;
    }
    let net = NET.lock().unwrap().clone().expect("Mix is set, but there is no MixFile");
    board.second = Some(match old {
        Some(mut st) if st.uses(&net) => {
            st.refresh(board);
            st
        }
        _ => Box::new(nnue::NnueState::new(net, board)),
    });
}

/// The second net's static value for the side to move, in engine units, as `eval::nnue_for_side` gives the first one's.
pub(crate) fn alone(board: &Board) -> i32 {
    board.second.as_ref().expect("the second net is not attached").evaluate_board(board) / NNUE_EVAL_DIV
}

/// `eval`, the first net's value of `board` in engine units, with the second net's part.
#[inline(always)]
pub(crate) fn mixed(board: &Board, eval: i32) -> i32 {
    let w = MIX.load(Relaxed);
    if w == 0 { eval } else { mean(eval, alone(board), w, SCALE.load(Relaxed)) }
}

/// The mean in expected score, `w` percent of it `b`'s, in engine units. Won and lost chances are summed apart, so
/// nothing is lost near 0 and 1.
#[inline(never)]
fn mean(a: i32, b: i32, w: i32, scale: i32) -> i32 {
    let k = UNITS / NNUE_EVAL_DIV as f64;
    let (a, b, w) = (a as f64 / k, b as f64 / k, w as f64 / 100.0);
    let won = |x: f64| 1.0 / (1.0 + (-x).exp());
    let (p, q) = ((1.0 - w) * won(a) + w * won(b), (1.0 - w) * won(-a) + w * won(-b));
    ((p / q).ln() * k * scale as f64 / 1000.0).round() as i32
}

/// `opinion`: FEN | the first net's value in engine units | the second's in net units | what the search is given.
pub(crate) fn print_opinion(board: &mut Board, net: Option<Arc<crate::nnue::Network>>) {
    board.attach_nnue(net);
    let first = board.nnue.as_ref().expect("UseNNUE").evaluate_board(board) / NNUE_EVAL_DIV;
    let second = board.second.as_ref().map_or("-".into(), |st| st.evaluate_board(board).to_string());
    let given = crate::evalcache::EvalCache::new().eval(board, 1);
    println!("{} | {first} | {second} | {given}", crate::tune::board_to_fen(board));
}

/// Needs a second net: `RUSTDUCK_MIX_NET=file cargo test --release second:: -- --ignored --test-threads 1`
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EngineState, Move};

    /// After searches with the mean, every static value in the hash table and in the memo of evaluations is the mean
    /// of the two nets, each from scratch; and the search made its own accumulators for both nets move by move.
    #[test]
    #[ignore = "needs a net"]
    fn stored_values_are_means() {
        std::thread::Builder::new().stack_size(64 << 20).spawn(body).unwrap().join().unwrap();
    }

    fn body() {
        let file = crate::env_var("MIX_NET").expect("RUSTDUCK_MIX_NET=file");
        let mut engine = EngineState::new();
        for (n, v) in [("MixFile", file.as_str()), ("Mix", "50"), ("MixScale", "1030"), ("Hash", "64")] {
            crate::uci::handle_setoption(&format!("setoption name {n} value {v}"), &mut engine);
        }
        let mut board = Board::new();
        let (mut table, mut memo, mut first_alone, mut second_alone) = (0, 0, 0, 0);
        for fen in crate::uci::BENCH_FENS {
            engine.clear_for_new_game();
            crate::uci::handle_position(&format!("position fen {fen}"), &mut board, &mut engine);
            crate::search::handle_go("go nodes 25000", &mut board, &mut engine);
            walk(&mut board, &mut engine, 3, &mut |b, e| {
                let key = crate::tt::board_hash(b, &e.zobrist);
                let hit = e.tt.probe(key).and_then(|t| t.static_eval());
                let kept = e.eval_cache.known(key);
                if hit.is_none() && kept.is_none() {
                    return;
                }
                b.attach_nnue(e.active_net());
                let one = b.nnue.as_ref().unwrap().evaluate_board(b) / NNUE_EVAL_DIV;
                let two = alone(b);
                let want = mean(one, two, 50, 1030);
                let place = crate::tune::board_to_fen(b);
                if let Some(v) = hit {
                    assert_eq!(v, want, "hash table, {place}");
                    table += 1;
                    first_alone += (v == one) as usize;
                    second_alone += (v == two) as usize;
                }
                if let Some(v) = kept {
                    assert_eq!(v, want, "memo, {place}");
                    memo += 1;
                }
            });
        }
        set_option("mix", "0");
        println!("hash table {table} (equal to the first net alone {first_alone}, the second {second_alone}), memo {memo}");
        assert!(table > 2000 && memo > 2000 && first_alone * 10 < table && second_alone * 10 < table);
    }

    fn walk(b: &mut Board, e: &mut EngineState, depth: usize, f: &mut dyn FnMut(&mut Board, &mut EngineState)) {
        f(b, e);
        if depth == 0 {
            return;
        }
        let mut moves: Vec<Move> = Vec::new();
        b.generate_legal_moves(false, &mut moves);
        for m in moves {
            let mut c = b.clone();
            c.make_move(m);
            // Only on through positions the search has seen.
            if e.tt.probe(crate::tt::board_hash(&c, &e.zobrist)).is_some() {
                walk(&mut c, e, depth - 1, f);
            }
        }
    }

    #[test]
    fn mean_of_equals_is_the_same() {
        for e in -10_000..=10_000 {
            for w in [1, 35, 50, 100] {
                assert_eq!(mean(e, e, w, 1000), e);
            }
            assert_eq!(mean(e, 0, 0, 1000), e);
            assert_eq!(mean(0, e, 100, 1000), e);
            assert_eq!(mean(e, 77, 50, 1000), -mean(-e, -77, 50, 1000));
        }
    }
}
