//! What the engine makes of positions, stage by stage, for `scripts/netref.py compare` to check against the net's
//! description (`net/desc`). Not a test by itself:
//!
//! `RUSTDUCK_POINTS=out.txt [RUSTDUCK_POINTS_N=2500] cargo test --release net_points -- --ignored`
//!
//! `RUSTDUCK_POINTS_ONE=1`: one state goes through all games, as in play, so that its tables fill up and entries are replaced.
//!
//! Games of random moves from the bench positions and some extreme ones, evaluated on the way as the search does, so by
//! updates from plies before. A line a position: the FEN, then after bars White's and Black's rows of the net (relation
//! rows with an r), the first small layer's sums, the linear output's sum, the score before rounding, the score,
//! the static score the search gets.

use super::{board_ctx, bucket, feature, head, output_sum, Active, Network, HEAD, QA, QB, SCALE};
use crate::bitboard::{bishop_attacks, king_attacks, knight_attacks, pawn_attackers, rook_attacks};
use crate::{Board, Color, PieceType};
use std::fmt::Write;
use std::sync::Arc;

fn rows(net: &Network, b: &Board, persp: Color) -> String {
    let (p, ctx) = (persp as usize, board_ctx::<Active>(b, persp));
    let flip = ctx.flip as usize ^ if p == 1 { 56 } else { 0 };
    let on = |s: usize| b.squares[s];
    let mut piece: Vec<usize> = (0..64).filter_map(|s| on(s).map(|x| feature(persp, x, s as u8, ctx))).collect();
    let mut rel = Vec::new();
    for a in (0..64).filter(|_| net.rel.is_some()) {
        let Some(x) = on(a) else { continue };
        let occ = b.bb.occ_all();
        let set = match x.kind {
            PieceType::Pawn => (0..64).filter(|&v| pawn_attackers(x.color as usize, v) >> a & 1 == 1).fold(0, |m, v| m | 1u64 << v),
            PieceType::Knight => knight_attacks(a),
            PieceType::Bishop => bishop_attacks(a, occ),
            PieceType::Rook => rook_attacks(a, occ),
            PieceType::Queen => bishop_attacks(a, occ) | rook_attacks(a, occ),
            PieceType::King => king_attacks(a),
        };
        for v in (0..64).filter(|v| set >> v & 1 == 1) {
            let Some(y) = on(v).filter(|y| y.kind != PieceType::King) else { continue };
            let code = |x: crate::Piece| (x.color as usize ^ p) * 8 + x.kind as usize;
            rel.push(crate::rel::file_row(code(x), a ^ flip, code(y), v ^ flip));
        }
    }
    piece.sort_unstable();
    if let Some(pairs) = net.pairs() {
        rel.extend(pairs.rows_of(b, p, ctx.flip).into_iter().map(|r| crate::rel::ROWS + r));
    }
    rel.sort_unstable();
    let mut s = String::new();
    piece.iter().for_each(|r| write!(s, " {r}").unwrap());
    rel.iter().for_each(|r| write!(s, " r{r}").unwrap());
    s
}

fn point(net: &Network, b: &Board) -> String {
    let st = b.nnue.as_ref().unwrap();
    let score = st.evaluate_board(b);
    // What that left behind: accumulators by updates, and the relations' sums; the pawn pairs' ones once more.
    let mut acc = st.current();
    if net.rel.is_some() {
        let r = st.rel.borrow();
        let more = crate::rel::men::with(super::pairs::from_scratch(net.pairs(), b), net.rel.as_ref().unwrap(), b);
        acc.v = [0, 1].map(|p| super::Adds::of(&r.sums(st.top)[p], &more[p]).plus(&acc.v[p]));
    }
    let stm = b.side_to_move as usize;
    let (us, them, k) = (&acc.v[stm], &acc.v[1 - stm], bucket(b.bb.occ_all().count_ones()));
    let mut x = head::Input::new([0; super::H]);
    let mut nnz = [0u16; head::NNZ_BUF];
    let n = head::kernels::activate(us, &mut x.0[..super::H / 2], 0, &mut nnz, 0);
    let n = head::kernels::activate(them, &mut x.0[super::H / 2..], super::H / 8, &mut nnz, n);
    let head = net.head.as_ref().unwrap();
    let z1 = head::kernels::l1(head, k, &x, &nnz[..n]);
    let sum = if head::SKIP { 0 } else { output_sum(net, k, us, them) };
    let lin = ((sum / QA as i64) as f64 * net.out_scale[k] + net.out_b[k] as f64) / (QA * QB) as f64;
    let exact = (lin + head.forward(k, us, them) as f64) * SCALE as f64;
    let z1: Vec<_> = z1.iter().map(|z| z.to_string()).collect();
    format!("{} |{} |{} | {} | {sum} | {exact:?} | {score} | {}\n", crate::tune::board_to_fen(b), rows(net, b, Color::White), rows(net, b, Color::Black), z1.join(" "), crate::eval::nnue_for_side(b, st))
}

#[test]
#[ignore = "writes a file"]
fn net_points() {
    assert!(HEAD);
    let out = crate::env_var("POINTS").expect("RUSTDUCK_POINTS=file");
    let want: usize = crate::env_var("POINTS_N").map_or(2500, |n| n.parse().unwrap());
    let mut starts = crate::uci::BENCH_FENS.to_vec();
    starts.extend([
        "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1",
        "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ b - - 0 1",
        "qqqqk3/qqqqq3/8/8/8/8/3QQQQQ/3KQQQQ w - - 0 1",
        "Q6Q/8/1Q3QQ1/2q1q3/k1QqQq1K/2q1q3/1Q3QQ1/Q6Q w - - 0 1",
        "nnnnk3/nnnn4/8/8/8/8/4NNNN/3KNNNN w - - 0 1",
        "k1rrrrrr/1rrr4/8/8/8/8/4RRR1/RRRRRR1K w - - 0 1",
        "r3k2r/pppqbppp/2npbn2/4p3/4P3/2NPBN2/PPPQBPPP/R3K2R w KQkq - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
        "3k4/8/2pp4/8/3K4/8/4PP2/8 w - - 0 1",
        "4k3/P6P/8/8/8/8/p6p/4K3 b - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
        "2b1k3/8/3n4/8/8/3N4/8/2B1K3 w - - 0 1",
        "4k3/2q5/8/8/8/8/5Q2/3K4 b - - 0 1",
        "3rk3/5ppp/8/8/8/8/PPP5/3RK3 w - - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "k7/8/8/3pP3/8/8/8/7K w - d6 0 1",
    ]);
    let net = Arc::new(Network::embedded());
    let (mut seed, mut moves, mut text, mut n) = (2812u64, Vec::new(), String::new(), 0);
    let mut rnd = |n: usize| (crate::tt::splitmix64(&mut seed) % n as u64) as usize;
    let one = crate::env_var("POINTS_ONE").is_ok();
    let mut b = Board::new();
    while n < want {
        if !one {
            b = Board::new();
        }
        b.set_fen(starts[rnd(starts.len())]);
        b.attach_nnue(Some(net.clone()));
        let mut undo = Vec::new();
        for _ in 0..[15, 60, 200][rnd(3)] {
            // Some are left out, so that updates go over several plies; some also with the turn passed.
            if rnd(4) == 0 && n < want {
                text += &point(&net, &b);
                n += 1;
                if rnd(3) == 0 && !b.is_in_check(b.side_to_move) {
                    b.side_to_move = b.side_to_move.opposite();
                    text += &point(&net, &b);
                    n += 1;
                    b.side_to_move = b.side_to_move.opposite();
                }
            }
            if !undo.is_empty() && rnd(8) == 0 {
                let (m, u) = undo.pop().unwrap();
                b.undo_move(m, u);
                continue;
            }
            b.generate_legal_moves(false, &mut moves);
            if moves.is_empty() {
                break;
            }
            let mut m = moves[rnd(moves.len())];
            if rnd(2) == 0 {
                m = moves.iter().copied().find(|m| m.promotion().is_some() || m.is_en_passant() || m.is_castle()).unwrap_or(m);
            }
            let u = b.make_move(m);
            undo.push((m, u));
        }
    }
    std::fs::write(out, text).unwrap();
}
