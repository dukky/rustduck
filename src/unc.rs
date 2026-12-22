//! How far the static eval is likely to be from the search score, from three cheap facts: its own
//! size, the number of pieces and the hanging pieces of each side. Scales the reverse futility and
//! move futility margins by clamp(sqrt(error / median), 1/2, 2): wider where the eval is unreliable.
//!
//! The cells are mean |search score - static eval| in centipawns, each error capped at 400, over
//! 2 million training positions (self-play at 5,000 nodes, 20 Dec 2026), shrunk to the overall mean
//! by 50 positions. The validation set was only used to score them (R2 0.195 on its second half).

use crate::bitboard::BoardBB;
use crate::movegen::{threat_maps, ThreatMaps};
use crate::{color_index, Board, Color};

/// Median cell value over that sample: margins there stay as they are.
const MEDIAN: f32 = 59.5;

/// Rows: |eval| band (8) x piece-count band (4). Columns: own x opponent's hanging pieces, 0-2 each.
#[rustfmt::skip]
const ERROR_CP: [[f32; 9]; 32] = [
    [16.7, 18.6, 46.3, 17.9, 21.2, 51.3, 22.1, 39.1, 60.8],
    [25.1, 43.5, 70.3, 33.4, 47.1, 56.7, 45.1, 57.2, 80.0],
    [42.2, 64.5, 87.0, 56.3, 75.0, 95.2, 78.6, 106.4, 98.5],
    [32.3, 48.0, 65.5, 44.9, 58.9, 86.6, 65.7, 82.0, 87.6],
    [19.7, 28.2, 65.2, 23.4, 36.7, 60.1, 33.3, 56.2, 68.9],
    [32.3, 52.1, 74.3, 42.9, 60.5, 73.0, 60.8, 67.7, 74.6],
    [46.4, 69.8, 87.6, 59.4, 78.5, 105.4, 85.0, 102.2, 119.2],
    [33.3, 49.4, 70.2, 46.0, 63.0, 77.0, 66.3, 71.9, 81.5],
    [35.3, 56.0, 72.3, 42.0, 64.5, 66.3, 63.6, 71.3, 63.2],
    [47.1, 73.7, 101.0, 61.8, 80.6, 96.7, 79.6, 93.0, 92.0],
    [51.9, 72.2, 91.8, 68.1, 88.8, 109.2, 87.6, 107.1, 116.3],
    [35.5, 50.1, 70.6, 46.8, 62.7, 85.8, 66.5, 74.8, 85.8],
    [66.4, 89.1, 88.6, 77.7, 106.3, 88.8, 101.1, 87.7, 76.7],
    [69.1, 99.3, 118.5, 85.8, 104.5, 136.8, 107.4, 125.6, 134.2],
    [59.5, 83.8, 108.0, 75.9, 99.1, 111.9, 100.6, 120.7, 118.3],
    [38.0, 52.7, 68.8, 49.6, 64.2, 76.4, 67.4, 77.5, 81.0],
    [107.8, 136.8, 91.6, 122.7, 141.1, 93.7, 122.9, 126.6, 84.3],
    [87.0, 118.9, 143.4, 103.8, 129.5, 144.9, 131.1, 150.8, 161.1],
    [66.0, 90.6, 110.3, 83.9, 108.2, 134.0, 108.4, 126.0, 138.3],
    [39.9, 54.5, 65.9, 51.8, 65.7, 80.0, 67.8, 81.1, 83.6],
    [110.9, 145.4, 132.3, 124.9, 154.4, 87.1, 147.7, 138.3, 78.8],
    [88.8, 122.5, 153.1, 106.6, 131.2, 161.5, 132.9, 150.4, 154.3],
    [66.6, 91.1, 115.2, 85.0, 107.7, 139.1, 109.1, 137.4, 150.2],
    [41.8, 52.7, 68.3, 52.9, 66.3, 69.8, 70.4, 80.5, 86.1],
    [108.1, 110.8, 119.6, 106.1, 125.3, 106.5, 118.1, 119.7, 81.6],
    [90.8, 116.1, 142.4, 104.7, 123.9, 148.0, 123.7, 144.3, 148.3],
    [70.9, 96.3, 121.5, 89.4, 111.4, 136.6, 114.8, 126.6, 135.1],
    [55.1, 73.9, 81.1, 63.3, 74.1, 83.7, 96.1, 88.4, 71.5],
    [191.7, 83.9, 69.4, 90.2, 70.2, 66.0, 67.9, 69.7, 64.5],
    [50.6, 60.9, 72.6, 60.5, 76.1, 67.9, 71.4, 84.2, 75.1],
    [80.6, 62.7, 73.1, 82.0, 69.9, 80.8, 75.5, 85.9, 74.3],
    [62.7, 67.1, 64.5, 64.5, 64.5, 64.5, 64.5, 64.5, 64.5],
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
