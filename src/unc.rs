//! How far the static eval is likely to be from the search score, from three cheap facts: its own
//! size, the number of pieces and the hanging pieces of each side. Scales the reverse futility and
//! move futility margins by clamp(sqrt(error / median), 1/2, 2): wider where the eval is unreliable.
//!
//! The cells are mean |search score - static eval| in centipawns over the first half of the g19
//! validation set (branch `ideas-a1-continue-cheap`, tools/unc-fit), fitted once, before any game.

use crate::bitboard::BoardBB;
use crate::movegen::{threat_maps, ThreatMaps};
use crate::{color_index, Board, Color};

/// Median cell value over that sample: margins there stay as they are.
const MEDIAN: f32 = 61.058;

/// Rows: |eval| band (8) x piece-count band (4). Columns: own x opponent's hanging pieces, 0-2 each.
#[rustfmt::skip]
const ERROR_CP: [[f32; 9]; 32] = [
    [16.3, 25.1, 67.1, 18.0, 25.1, 62.1, 33.5, 57.0, 63.3],
    [27.8, 42.2, 70.4, 35.7, 47.6, 77.6, 50.4, 63.7, 78.6],
    [42.7, 69.4, 79.4, 59.3, 68.9, 91.2, 82.7, 89.4, 71.8],
    [33.8, 46.0, 76.2, 46.4, 57.2, 70.2, 62.1, 74.4, 73.7],
    [20.4, 37.3, 61.2, 26.1, 41.6, 61.1, 53.7, 68.6, 64.8],
    [33.2, 52.9, 60.9, 44.9, 53.8, 68.0, 62.1, 84.3, 71.4],
    [46.8, 66.6, 89.6, 61.3, 77.4, 85.3, 74.9, 87.1, 82.4],
    [33.7, 52.3, 63.1, 45.8, 60.8, 72.9, 62.2, 76.3, 74.9],
    [38.1, 62.6, 65.7, 45.6, 67.1, 71.4, 69.6, 66.0, 65.9],
    [46.7, 76.4, 87.0, 63.1, 84.2, 102.7, 73.5, 86.9, 74.1],
    [51.2, 72.6, 96.6, 65.6, 83.4, 110.2, 87.4, 99.0, 107.2],
    [35.8, 49.3, 64.7, 47.6, 62.2, 74.9, 67.4, 71.7, 84.8],
    [72.5, 113.6, 74.8, 87.2, 90.7, 68.4, 102.0, 69.5, 67.2],
    [65.0, 94.7, 99.3, 84.1, 104.0, 101.4, 101.0, 114.4, 100.7],
    [61.1, 81.4, 93.7, 76.5, 99.6, 109.5, 106.2, 118.6, 125.1],
    [39.3, 50.2, 72.9, 50.5, 64.9, 73.4, 65.6, 76.3, 74.8],
    [104.0, 121.8, 69.4, 118.4, 120.1, 76.8, 119.6, 87.4, 65.3],
    [84.9, 118.2, 115.7, 104.7, 128.8, 127.6, 122.5, 137.8, 117.5],
    [68.7, 91.6, 107.1, 86.0, 107.5, 122.4, 108.9, 126.7, 122.3],
    [41.2, 58.1, 69.1, 53.7, 69.1, 72.3, 68.0, 72.9, 81.2],
    [112.7, 148.5, 91.9, 124.8, 132.4, 74.2, 126.2, 95.6, 65.9],
    [90.4, 115.5, 131.6, 102.4, 124.2, 133.5, 122.9, 144.4, 116.3],
    [68.9, 96.2, 94.3, 85.7, 103.2, 121.8, 108.6, 122.4, 123.6],
    [43.7, 54.2, 62.8, 55.5, 67.1, 75.5, 63.8, 74.8, 74.1],
    [104.9, 105.2, 87.4, 103.7, 118.8, 93.8, 109.2, 89.5, 68.1],
    [85.5, 108.8, 121.7, 98.7, 120.6, 131.2, 115.4, 132.3, 129.8],
    [65.9, 91.5, 99.3, 84.7, 97.5, 106.6, 102.3, 116.0, 115.2],
    [58.5, 77.2, 68.2, 62.9, 85.7, 73.9, 82.6, 79.2, 64.8],
    [168.9, 88.6, 67.6, 86.1, 70.6, 66.0, 70.2, 62.7, 65.9],
    [58.8, 65.0, 70.3, 57.4, 73.6, 65.9, 66.4, 66.7, 69.1],
    [72.0, 81.5, 68.6, 70.3, 67.9, 65.9, 69.0, 66.7, 69.1],
    [65.9, 65.9, 65.9, 65.3, 65.9, 65.9, 65.9, 65.9, 65.9],
];

/// Smallest and largest cell of each row.
const ROW_RANGE: [(f32, f32); 32] = {
    let mut out = [(0.0, 0.0); 32];
    let mut r = 0;
    while r < 32 {
        let (mut lo, mut hi, mut c) = (ERROR_CP[r][0], ERROR_CP[r][0], 1);
        while c < 9 {
            let v = ERROR_CP[r][c];
            if v < lo {
                lo = v;
            }
            if v > hi {
                hi = v;
            }
            c += 1;
        }
        out[r] = (lo, hi);
        r += 1;
    }
    out
};

fn scaled(margin: i32, error: f32) -> i32 {
    (margin as f32 * (error / MEDIAN).sqrt().clamp(0.5, 2.0)) as i32
}

/// Pieces of `c` (no king) attacked by a lesser enemy piece, or attacked and undefended.
fn hanging(bb: &BoardBB, c: Color, us: &ThreatMaps, them: &ThreatMaps) -> usize {
    let p = &bb.pieces[color_index(c)];
    let own = p[0] | p[1] | p[2] | p[3] | p[4];
    let hung =
        ((p[1] | p[2]) & them.pawn) | (p[3] & them.minor) | (p[4] & them.rook) | (own & them.all & !us.all);
    hung.count_ones() as usize
}

/// One node's margin scale. Nothing is worked out until a decision needs it, and then once.
pub(crate) struct MarginScale {
    eval: i32,
    row: Option<usize>,
    error: Option<f32>,
}

impl MarginScale {
    /// `eval` = the net's static eval, side to move.
    pub(crate) fn new(eval: i32) -> Self {
        Self { eval, row: None, error: None }
    }

    fn row(&mut self, board: &Board) -> usize {
        let eval = self.eval;
        *self.row.get_or_insert_with(|| {
            let band = [25, 50, 100, 175, 300, 500, 1000].iter().filter(|&&x| eval.abs() >= x).count();
            let pieces = board.bb.occ_all().count_ones() as usize;
            band * 4 + (pieces.saturating_sub(2) * 4 / 31).min(3)
        })
    }

    fn exact(&mut self, board: &Board, margin: i32, enemy: Option<&ThreatMaps>) -> i32 {
        let row = self.row(board);
        let error = *self.error.get_or_insert_with(|| {
            let (us, them) = (board.side_to_move, board.side_to_move.opposite());
            let ours = threat_maps(board, us);
            let theirs = enemy.copied().unwrap_or_else(|| threat_maps(board, them));
            let own = hanging(&board.bb, us, &ours, &theirs).min(2);
            let opp = hanging(&board.bb, them, &theirs, &ours).min(2);
            ERROR_CP[row][own * 3 + opp]
        });
        scaled(margin, error)
    }

    /// `margin` scaled for this node, or its lower bound if even that is above `room` (the
    /// caller then only needs to know that). `enemy` = the opponent's threat maps if known.
    pub(crate) fn apply(&mut self, board: &Board, margin: i32, room: i32, enemy: Option<&ThreatMaps>) -> i32 {
        let low = scaled(margin, ROW_RANGE[self.row(board)].0);
        if low > room {
            return low;
        }
        self.exact(board, margin, enemy)
    }

    /// Whether the scaled `margin` is at most `room`, without the threat maps when the row settles it.
    pub(crate) fn fits(&mut self, board: &Board, margin: i32, room: i32) -> bool {
        let (lo, hi) = ROW_RANGE[self.row(board)];
        scaled(margin, hi) <= room || (scaled(margin, lo) <= room && self.exact(board, margin, None) <= room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_shortcut_never_changes_the_answer() {
        let mut board = Board::new();
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ] {
            board.set_fen(fen);
            for eval in [-1200, -300, -60, 0, 30, 180, 700] {
                for margin in [0, 43, 82, 257, 700] {
                    let scaled = MarginScale::new(eval).exact(&board, margin, None);
                    assert!((margin / 2..=margin * 2).contains(&scaled), "{fen} {eval} {margin}: {scaled}");
                    for room in -5..1500 {
                        let fits = MarginScale::new(eval).fits(&board, margin, room);
                        assert_eq!(fits, scaled <= room, "{fen} {eval} {margin} {room}");
                        let applied = MarginScale::new(eval).apply(&board, margin, room, None);
                        assert!(applied == scaled || (applied > room && scaled > room));
                    }
                }
            }
        }
    }

    #[test]
    fn hanging_counts_undefended_and_outvalued_pieces() {
        // The e5 knight is defended but a pawn attacks it; the bishop attacks the undefended rook.
        let mut board = Board::new();
        board.set_fen("r5k1/8/3p4/4N3/3P4/8/6B1/6K1 w - - 0 1");
        let (w, b) = (threat_maps(&board, Color::White), threat_maps(&board, Color::Black));
        assert_eq!(hanging(&board.bb, Color::White, &w, &b), 1);
        assert_eq!(hanging(&board.bb, Color::Black, &b, &w), 1);
    }
}
