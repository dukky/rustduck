//! `--ahead-blend b --ahead-decay d [--ahead-end scores|result]`: labels that
//! look a few moves ahead (temporal-difference style). The score part of a
//! position's target, `p = sigmoid(score / 400)`, becomes `(1-b) p + b G`:
//! `G` is a blend of the `p` of the later kept positions of the same game,
//! the k-th next one weighted `d^(k-1)`. With `scores` the weights add to 1
//! over what is left of the game (its last position keeps `p`); with `result`
//! the blend runs into the game's result: `G = (1-d) p' + d G'`, and `G` of
//! the last position is the result. `--lambda` still weighs the result.
//!
//! Games are found in the records themselves: see `follows`. Only files in
//! game order can be relabelled (a shuffled pool keeps `p`), and only
//! within a chunk, which the packer ends at a game boundary. Scores and
//! results are White's in every record, so no side needs turning. The new
//! `p` goes into two padding bytes, `score` stays: `--wdl-skip`, the shuffle
//! and the order are the same as without the option.

use crate::stream::ChunkSource;
use crate::{sigmoid, Rec, SCALE};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ahead {
    pub blend: f32,
    pub decay: f32,
    pub to_result: bool,
}

/// Most squares that may differ between neighbours of one game: 2 per
/// ply plus a few dropped plies. Neighbours from two games differ in 25 or more.
const MAX_CHANGED: u32 = 16;

struct Board {
    sq: [u8; 64],
    n: u32,
}

fn board(r: &Rec) -> Board {
    let (mut o, mut n) = (u64::from_le_bytes(r[..8].try_into().unwrap()), 0);
    let mut sq = [0xFFu8; 64];
    while o != 0 {
        sq[o.trailing_zeros() as usize] = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        o &= o - 1;
        n += 1;
    }
    Board { sq, n: n as u32 }
}

/// Can `b` follow `a` in one game: same result, no piece more, few squares changed.
fn follows(ra: &Rec, a: &Board, rb: &Rec, b: &Board) -> bool {
    ra[26] == rb[26] && b.n <= a.n && a.sq.iter().zip(&b.sq).map(|(x, y)| (x != y) as u8).sum::<u8>() as u32 <= MAX_CHANGED
}

/// The stored target (White's view) of a relabelled record, if it has one.
#[inline]
pub fn target(r: &Rec) -> Option<f32> {
    let t = u16::from_le_bytes([r[28], r[29]]);
    (t != 0).then(|| (t - 1) as f32 / 65534.0)
}

/// Stores `t` (0 to 1, White's view) as the record's score target.
#[inline]
pub fn set_target(r: &mut Rec, t: f32) {
    r[28..30].copy_from_slice(&(1 + (t * 65534.0).round() as u16).to_le_bytes());
}

impl Ahead {
    pub const OFF: Ahead = Ahead { blend: 0.0, decay: 0.8, to_result: false };

    pub fn option(&mut self, name: &str, v: &str) {
        match (name, v) {
            ("--ahead-blend", _) => self.blend = v.parse().unwrap(),
            ("--ahead-decay", _) => self.decay = v.parse().unwrap(),
            (_, "scores" | "result") => self.to_result = v == "result",
            _ => panic!("--ahead-end scores|result, not {v}"),
        }
    }

    fn check(&self) {
        assert!(self.blend > 0.0 && self.blend <= 1.0, "--ahead-blend must be in (0, 1]");
        assert!((0.0..=1.0).contains(&self.decay), "--ahead-decay must be in [0, 1]");
        assert!(!self.to_result || self.decay < 1.0, "--ahead-end result needs --ahead-decay below 1");
    }

    /// Relabels a run of records in game order.
    pub fn relabel(&self, recs: &mut [Rec]) {
        static P: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
        let table = P.get_or_init(|| (0..=u16::MAX).map(|s| sigmoid(s as i16 as f32 / SCALE)).collect());
        let p = |r: &Rec| table[u16::from_le_bytes([r[24], r[25]]) as usize];
        // Backwards: x = weighted sum of the later p, n = its weights.
        let (mut x, mut n) = (0.0f32, 0.0f32);
        let mut later: Option<Board> = None;
        for i in (0..recs.len()).rev() {
            let b = board(&recs[i]);
            if !later.is_some_and(|l| follows(&recs[i], &b, &recs[i + 1], &l)) {
                (x, n) = if self.to_result { (recs[i][26] as f32 / 2.0, 1.0) } else { (0.0, 0.0) };
            }
            let own = p(&recs[i]);
            let g = if n > 0.0 { x / n } else { own };
            let t = (1.0 - self.blend) * own + self.blend * g;
            set_target(&mut recs[i], t);
            if self.to_result {
                x = (1.0 - self.decay) * own + self.decay * x;
            } else {
                (x, n) = (own + self.decay * x, 1.0 + self.decay * n);
            }
            later = Some(b);
        }
    }
}

struct Source {
    inner: Arc<dyn ChunkSource>,
    ahead: Ahead,
}

impl ChunkSource for Source {
    fn name(&self) -> String {
        self.inner.name()
    }
    fn chunks(&self) -> usize {
        self.inner.chunks()
    }
    fn chunk_len(&self, i: usize) -> u64 {
        self.inner.chunk_len(i)
    }
    fn read_chunk(&self, i: usize, out: &mut Vec<Rec>) -> Result<(), String> {
        let n = out.len();
        self.inner.read_chunk(i, out)?;
        self.ahead.relabel(&mut out[n..]);
        Ok(())
    }
    fn positions(&self) -> u64 {
        self.inner.positions()
    }
}

/// The same sources, those in game order with new labels. Says which.
pub fn wrap(sources: Vec<Arc<dyn ChunkSource>>, ahead: Ahead) -> Vec<Arc<dyn ChunkSource>> {
    if ahead == Ahead::OFF {
        return sources;
    }
    ahead.check();
    let all: u64 = sources.iter().map(|s| s.positions()).sum();
    let mut new = 0;
    let out = sources
        .into_iter()
        .map(|s| -> Arc<dyn ChunkSource> {
            if s.in_game_order() {
                new += s.positions();
                Arc::new(Source { inner: s, ahead })
            } else {
                eprintln!("ahead: {} is not in game order, it keeps its own labels", s.name());
                s
            }
        })
        .collect();
    assert!(new > 0, "--ahead-blend: no source is in game order");
    eprintln!("{ahead:?}: {:.1}% of {all} positions relabelled", 100.0 * new as f64 / all as f64);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode, NO_BUCKETS};

    const GAME: [&str; 4] = [
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1 | 40 | 1.0",
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2 | -80 | 1.0",
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2 | 120 | 1.0",
        // Another game with the same result.
        "8/5k2/8/3P4/8/2K5/8/8 w - - 0 1 | 200 | 1.0",
    ];
    fn game() -> Vec<Rec> {
        GAME.iter().map(|l| encode(l).unwrap()).collect()
    }
    fn s(x: f32) -> f32 {
        1.0 / (1.0 + (-x / 400.0).exp())
    }

    #[test]
    fn blends_the_later_scores_of_one_game() {
        let mut v = game();
        Ahead { blend: 0.5, decay: 0.8, to_result: false }.relabel(&mut v);
        let g0 = (s(-80.0) + 0.8 * s(120.0)) / 1.8;
        let want = [0.5 * s(40.0) + 0.5 * g0, 0.5 * s(-80.0) + 0.5 * s(120.0), s(120.0), s(200.0)];
        for (r, w) in v.iter().zip(want) {
            assert!((target(r).unwrap() - w).abs() < 2e-5);
        }
        // From the side to move; the result half is untouched.
        let d = |r: &Rec, l| decode(r, l, 8, false, NO_BUCKETS).target;
        assert!((d(&v[0], 0.0) - (1.0 - want[0])).abs() < 2e-5);
        assert!((d(&v[1], 0.5) - (0.5 * want[1] + 0.5)).abs() < 2e-5);
        // Only the padding changed.
        v.iter().zip(game()).for_each(|(a, b)| assert_eq!(a[..28], b[..28]));
        assert_eq!(target(&game()[0]), None);
    }

    #[test]
    fn runs_into_the_result() {
        let mut v = game();
        Ahead { blend: 1.0, decay: 0.75, to_result: true }.relabel(&mut v);
        let g1 = 0.25 * s(120.0) + 0.75;
        let want = [0.25 * s(-80.0) + 0.75 * g1, g1, 1.0, 1.0];
        for (r, w) in v.iter().zip(want) {
            assert!((target(r).unwrap() - w).abs() < 2e-5);
        }
    }

    #[test]
    fn a_new_game_starts_where_the_board_or_the_result_jumps() {
        let v = game();
        let f = |a: &Rec, b: &Rec| follows(a, &board(a), b, &board(b));
        assert!(f(&v[0], &v[1]) && f(&v[1], &v[2]));
        assert!(!f(&v[2], &v[3])); // far fewer pieces
        assert!(!f(&v[3], &v[0])); // more pieces
        let mut w = v[1];
        w[26] = 1;
        assert!(!f(&v[0], &w));
    }
}
