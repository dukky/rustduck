//! NNUE inference: (768 -> H) x 2 -> 1 with SCReLU, as specified in the
//! shared spec (see `docs`/build brief):
//!
//! - feature for perspective p, piece (colour c, type t) on square s:
//!   `kb*768 + (c == p ? 0 : 384) + t*64 + (o(s) ^ m)` with
//!   `o(s) = (p == White ? s : s ^ 56)` (the perspective's own orientation),
//!   `kb = KING_LAYOUT.buckets[o(king_p)]` (king bucket of p's own king) and
//!   `m = 7` when the layout mirrors and p's king is on files e-h, else 0.
//!   With the default layout (`LAYOUT_NONE`: one bucket, no mirror) this is
//!   the original `(c == p ? 0 : 384) + t*64 + o(s)`.
//! - net file: little-endian i16, feature weights [KB][768][H], feature
//!   biases [H], output weights [B][2H] (stm half first), output biases [B];
//!   no header. Or the compact 8-bit form of the same file (`unpack_i8`,
//!   `scripts/net_pack.py`): feature weights as i8 << shift behind an 8-byte
//!   header; `net/nnue.bin` is committed that way when the weights fit.
//!   Relation rows are in a file of their own or follow the net (`crate::rel`).
//! - `eval = ((Σ screlu(us)·w[i] + Σ screlu(them)·w[H+i]) / QA · k + b) · SCALE / (QA·QB)`
//!   (`k` = the output bucket's `out_scale`, 1 for plain files)
//!   with `screlu(x) = clamp(x, 0, QA)²`, integer division truncating to zero.
//!
//! Accumulators are updated incrementally and lazily: `Board::make_move`
//! records the move's feature delta through `NnueState::push_move` (one stack
//! entry per ply), `undo_move` pops it, and `evaluate` materialises pending
//! entries (copy-and-update fused in one pass) only when an eval is needed.
//! A king move that changes its own perspective's bucket (or crosses the
//! mirror line) marks that perspective for a refresh instead, done at
//! materialisation from a per-(perspective, bucket) accumulator cache
//! ("finny table") with the post-move piece bitboards saved in the slot;
//! with one unmirrored bucket that path compiles away.
//! Every SIMD kernel has a scalar twin and both are exact (wrapping i16 adds;
//! output sums proven not to overflow i32, otherwise the i64 scalar path is
//! used), so results never depend on the target.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::sync::Arc;

use crate::hugemem::HugeBuf;
use crate::rel::{pairs, Adds};
use crate::{cold_path, Board, Color, Move, Piece, PieceType};

pub(crate) const INPUTS: usize = 768;
pub(crate) const H: usize = 1024;
pub(crate) const QA: i32 = 255;
pub(crate) const QB: i32 = 64;
pub(crate) const SCALE: i32 = 400;
/// Output buckets, selected by piece count: `(pieces - 2) * BUCKETS / 32`.
pub(crate) const BUCKETS: usize = 8;
/// Pairwise head (`src/nnue_head.rs`, docs/nnue-deeper-head.md): `true`
/// (the shipped setting) expects nets from `nnue-trainer --head pairwise`
/// (H pairwise products -> H1 -> H2 -> 1 per output bucket, sizes in
/// `nnue_head.rs`, added to the linear output; with `head::SKIP`,
/// `--head pairwise-skip` nets without a linear output). `false` reads the
/// older single-layer format.
pub(crate) const HEAD: bool = true;

#[path = "nnue_head.rs"]
pub(crate) mod head;

// ------------------------------------------------------------ king buckets

/// Input (king) buckets: each perspective picks its feature-transformer
/// block from its own king square, seen in its own orientation (a Black
/// perspective flips ranks first). With `mirror`, a king on files e-h also
/// flips every square's file (`sq ^ 7`) for that perspective, so the table
/// only needs to distinguish files a-d and must be left-right symmetric.
/// The layouts (names and tables) match `tools/nnue-trainer --king-buckets`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct KingLayout {
    /// Bucket of each king square (a1 = 0, h8 = 63, perspective-relative).
    pub(crate) buckets: [u8; 64],
    pub(crate) mirror: bool,
    /// Material experts: the king-bucket blocks repeated per piece-count
    /// band (`(pieces - 2) * experts / 32`), one band active. 1 = off.
    pub(crate) experts: u8,
    /// Per-side material experts: each perspective picks its band from the
    /// non-pawn material it faces (the opponent's), `side_band`, instead of
    /// one band by total piece count.
    pub(crate) per_side: bool,
    /// Routed layouts: the block of each (band, king square) from a table
    /// instead of `band * king buckets + bucket`, so the bands can have
    /// different king buckets. `buckets` and `experts` are then unused.
    pub(crate) route: Option<&'static Route>,
    /// Routed layouts split by a faced queen: the table for perspectives that
    /// face at least one, `route` then serves those that face none.
    pub(crate) queen_route: Option<&'static Route>,
}

/// Feature blocks by faced non-pawn material and king square.
#[derive(PartialEq, Eq, Debug)]
pub(crate) struct Route {
    /// Band of each faced non-pawn material value (more counts as the last).
    pub(crate) bands: [u8; ROUTE_NPM],
    /// Block of each band and king square, laid out like `KingLayout::buckets`.
    pub(crate) blocks: [[u8; 64]; ROUTE_BANDS],
}
pub(crate) const ROUTE_NPM: usize = 41;
pub(crate) const ROUTE_BANDS: usize = 5;

impl Route {
    #[inline(always)]
    fn block(&self, npm: u32, ksq_rel: u8) -> usize {
        self.blocks[self.bands[(npm as usize).min(ROUTE_NPM - 1)] as usize][ksq_rel as usize] as usize
    }
}

/// Rank-major half-board (files a-d, rank 1 first) -> left-right symmetric table.
const fn mirrored(half: [u8; 32]) -> [u8; 64] {
    let mut t = [0u8; 64];
    let mut i = 0;
    while i < 32 {
        let (r, f) = (i / 4, i % 4);
        t[r * 8 + f] = half[i];
        t[r * 8 + 7 - f] = half[i];
        i += 1;
    }
    t
}

/// One bucket, no mirroring: the original 768-input net.
#[allow(dead_code)]
pub(crate) const LAYOUT_NONE: KingLayout = KingLayout { buckets: [0; 64], mirror: false, experts: 1, per_side: false, route: None, queen_route: None };
/// One bucket with horizontal mirroring (`m1`).
#[allow(dead_code)]
pub(crate) const LAYOUT_M1: KingLayout = KingLayout { buckets: [0; 64], mirror: true, experts: 1, per_side: false, route: None, queen_route: None };
/// Four buckets, no mirroring (`kb4`): back rank queenside / kingside,
/// second rank, everything further up.
#[allow(dead_code)]
#[rustfmt::skip]
pub(crate) const LAYOUT_KB4: KingLayout = KingLayout {
    buckets: [
        0, 0, 0, 0, 1, 1, 1, 1,
        2, 2, 2, 2, 2, 2, 2, 2,
        3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3,
    ],
    mirror: false,
    experts: 1,
    per_side: false,
    route: None,
    queen_route: None,
};
/// Four buckets with mirroring (`kb4m`): back rank a-b / c-d, second rank, rest.
#[allow(dead_code)]
#[rustfmt::skip]
pub(crate) const LAYOUT_KB4M: KingLayout = KingLayout {
    buckets: mirrored([
        0, 0, 1, 1,
        2, 2, 2, 2,
        3, 3, 3, 3,
        3, 3, 3, 3,
        3, 3, 3, 3,
        3, 3, 3, 3,
        3, 3, 3, 3,
        3, 3, 3, 3,
    ]),
    mirror: true,
    experts: 1,
    per_side: false,
    route: None,
    queen_route: None,
};
/// Eight buckets with mirroring (`kb8m`), the common half-board layout:
/// every back-rank file on its own, second rank in pairs, ranks 3-4, 5-8.
#[allow(dead_code)]
#[rustfmt::skip]
pub(crate) const LAYOUT_KB8M: KingLayout = KingLayout {
    buckets: mirrored([
        0, 1, 2, 3,
        4, 4, 5, 5,
        6, 6, 6, 6,
        6, 6, 6, 6,
        7, 7, 7, 7,
        7, 7, 7, 7,
        7, 7, 7, 7,
        7, 7, 7, 7,
    ]),
    mirror: true,
    experts: 1,
    per_side: false,
    route: None,
    queen_route: None,
};

/// Sixteen buckets with mirroring (`kb16m`): kb8m refined where kings
/// spend their time: back and second rank one bucket per file, ranks 3, 4
/// and 5 split into edge (a-b) and centre (c-d), rank 6, ranks 7-8.
#[allow(dead_code)]
#[rustfmt::skip]
pub(crate) const LAYOUT_KB16M: KingLayout = KingLayout {
    buckets: mirrored([
         0,  1,  2,  3,
         4,  5,  6,  7,
         8,  8,  9,  9,
        10, 10, 11, 11,
        12, 12, 13, 13,
        14, 14, 14, 14,
        15, 15, 15, 15,
        15, 15, 15, 15,
    ]),
    mirror: true,
    experts: 1,
    per_side: false,
    route: None,
    queen_route: None,
};

/// `kb16m` repeated for four material bands by total piece count (2-9,
/// 10-17, 18-25, 26-32): 64 feature blocks, one band active per position.
/// Matches `tools/nnue-trainer --king-buckets kb16m-e4`.
#[allow(dead_code)]
pub(crate) const LAYOUT_KB16M_E4: KingLayout = KingLayout { experts: 4, ..LAYOUT_KB16M };
/// `kb16m` with two material bands (2-17, 18-32 pieces); `tools/nnue-trainer
/// --king-buckets kb16m-e2`. Same row count as `kb32m`.
#[allow(dead_code)]
pub(crate) const LAYOUT_KB16M_E2: KingLayout = KingLayout { experts: 2, ..LAYOUT_KB16M };
/// `kb16m` repeated for four bands of the non-pawn material each perspective
/// faces (`side_band`): 64 blocks, and the two perspectives of a position can
/// sit in different bands. `tools/nnue-trainer --king-buckets kb16m-s4`.
#[allow(dead_code)]
pub(crate) const LAYOUT_KB16M_S4: KingLayout = KingLayout { experts: 4, per_side: true, ..LAYOUT_KB16M };

/// Non-pawn material of one side for the per-side bands (N = B = 3, R = 5,
/// Q = 9); matches `SIDE_NPM` in `tools/nnue-trainer`.
#[inline(always)]
pub(crate) fn side_npm_value(kind: PieceType) -> u32 {
    match kind {
        PieceType::Knight | PieceType::Bishop => 3,
        PieceType::Rook => 5,
        PieceType::Queen => 9,
        PieceType::Pawn | PieceType::King => 0,
    }
}

/// Non-pawn material of `color` on `bb` (per-side bands).
#[inline(always)]
fn side_npm(bb: &PieceBBs, color: Color) -> u32 {
    let b = &bb[color as usize];
    3 * (b[PieceType::Knight as usize] | b[PieceType::Bishop as usize]).count_ones()
        + 5 * b[PieceType::Rook as usize].count_ones()
        + 9 * b[PieceType::Queen as usize].count_ones()
}

/// Lower edges of per-side bands 1..3 (faced non-pawn material); matches
/// `SIDE_BAND_EDGES` in `tools/nnue-trainer`.
pub(crate) const SIDE_BAND_EDGES: [u32; 3] = [7, 16, 28];

/// Band (0..4) of a perspective facing `npm` non-pawn material.
#[inline(always)]
pub(crate) fn side_band(npm: u32) -> usize {
    (npm >= SIDE_BAND_EDGES[0]) as usize + (npm >= SIDE_BAND_EDGES[1]) as usize + (npm >= SIDE_BAND_EDGES[2]) as usize
}
/// Five bands of the faced non-pawn material, 64 blocks as in `kb16m-s4`, king
/// buckets by where kings are seen: 0-4 (16), 5-6 (15), 7-9 (13), 10-15 (11),
/// 16+ (9: the back two ranks by file, one block for the rest).
#[allow(dead_code)]
#[rustfmt::skip]
const ROUTE_KB64_L5: Route = Route {
    bands: [
        0, 0, 0, 0, 0, 1, 1, 2, 2, 2,
        3, 3, 3, 3, 3, 3, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4,
    ],
    blocks: [
        mirrored([
             0,  1,  2,  3,
             4,  5,  6,  7,
             8,  8,  9,  9,
            10, 10, 11, 11,
            12, 12, 13, 13,
            14, 14, 14, 14,
            15, 15, 15, 15,
            15, 15, 15, 15,
        ]),
        mirrored([
            16, 17, 18, 19,
            20, 21, 22, 23,
            24, 24, 25, 25,
            26, 26, 27, 27,
            28, 28, 29, 29,
            30, 30, 30, 30,
            30, 30, 30, 30,
            30, 30, 30, 30,
        ]),
        mirrored([
            31, 32, 33, 34,
            35, 36, 37, 38,
            39, 39, 40, 40,
            41, 41, 42, 42,
            43, 43, 43, 43,
            43, 43, 43, 43,
            43, 43, 43, 43,
            43, 43, 43, 43,
        ]),
        mirrored([
            44, 45, 46, 47,
            48, 49, 50, 51,
            52, 52, 53, 53,
            54, 54, 54, 54,
            54, 54, 54, 54,
            54, 54, 54, 54,
            54, 54, 54, 54,
            54, 54, 54, 54,
        ]),
        mirrored([
            55, 56, 57, 58,
            59, 60, 61, 62,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
        ]),
    ],
};
/// The `ROUTE_KB64_L5` layout; `tools/nnue-trainer --king-buckets kb64-l5`.
#[allow(dead_code)]
pub(crate) const LAYOUT_KB64_L5: KingLayout = KingLayout { route: Some(&ROUTE_KB64_L5), ..LAYOUT_KB16M };
const KB16M_BUCKETS: [u8; 64] = LAYOUT_KB16M.buckets;
/// Two bands split at `edge`, each with the `kb16m` king buckets, from block `first` on.
const fn kb16m_pair(edge: usize, first: u8) -> Route {
    let mut r = Route { bands: [0; ROUTE_NPM], blocks: [[0; 64]; ROUTE_BANDS] };
    let mut n = 0;
    while n < ROUTE_NPM {
        r.bands[n] = (n >= edge) as u8;
        n += 1;
    }
    let mut i = 0;
    while i < ROUTE_BANDS * 64 {
        // Rows past the second are never looked up; they repeat it.
        r.blocks[i / 64][i % 64] = first + if i >= 64 { 16 } else { 0 } + KB16M_BUCKETS[i % 64];
        i += 1;
    }
    r
}
const ROUTE_Q4_NO_QUEEN: Route = kb16m_pair(8, 0);
const ROUTE_Q4_QUEEN: Route = kb16m_pair(28, 32);
/// Four bands by the faced non-pawn material, queens included: no faced queen
/// 0-7 / 8+, a faced queen 9-27 / 28+. `tools/nnue-trainer --king-buckets
/// kb16m-q4`.
#[allow(dead_code)]
pub(crate) const LAYOUT_KB16M_Q4: KingLayout =
    KingLayout { route: Some(&ROUTE_Q4_NO_QUEEN), queen_route: Some(&ROUTE_Q4_QUEEN), ..LAYOUT_KB16M };
/// `kb64-a`, 64 blocks by faced non-pawn material: no faced queen 0-4 (16 king
/// buckets), 5-7 (15), 8+ (15); a faced queen 9-27 (9), 28+ (9). King buckets
/// from 2M perspectives of training games: neighbouring blocks merged, least
/// used first. Rows of bands that do not exist are zero and never looked up.
#[allow(dead_code)]
#[rustfmt::skip]
const ROUTE_A_NO_QUEEN: Route = Route {
    bands: [
        0, 0, 0, 0, 0, 1, 1, 1, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2,
    ],
    blocks: [
        mirrored([
             0,  1,  2,  2,
             0,  3,  4,  5,
             6,  7,  8,  9,
             6, 10, 11, 12,
             6, 10, 13, 13,
             6, 14, 14, 14,
            15, 15, 15, 15,
            15, 15, 15, 15,
        ]),
        mirrored([
            16, 17, 18, 18,
            16, 19, 20, 21,
            22, 23, 24, 25,
            22, 26, 26, 27,
            22, 28, 28, 27,
            29, 29, 29, 29,
            30, 30, 30, 30,
            30, 30, 30, 30,
        ]),
        mirrored([
            31, 32, 33, 34,
            35, 36, 37, 38,
            39, 40, 41, 42,
            43, 43, 44, 44,
            45, 45, 45, 45,
            45, 45, 45, 45,
            45, 45, 45, 45,
            45, 45, 45, 45,
        ]),
        [0; 64],
        [0; 64],
    ],
};
#[allow(dead_code)]
#[rustfmt::skip]
const ROUTE_A_QUEEN: Route = Route {
    bands: [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
        1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
        1,
    ],
    blocks: [
        mirrored([
            46, 47, 48, 49,
            50, 51, 52, 52,
            53, 53, 53, 53,
            54, 54, 54, 54,
            54, 54, 54, 54,
            54, 54, 54, 54,
            54, 54, 54, 54,
            54, 54, 54, 54,
        ]),
        mirrored([
            55, 56, 57, 58,
            59, 60, 61, 62,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
            63, 63, 63, 63,
        ]),
        [0; 64],
        [0; 64],
        [0; 64],
    ],
};
/// The `ROUTE_A_*` layout; `tools/nnue-trainer --king-buckets kb64-a`.
#[allow(dead_code)]
pub(crate) const LAYOUT_KB64_A: KingLayout =
    KingLayout { route: Some(&ROUTE_A_NO_QUEEN), queen_route: Some(&ROUTE_A_QUEEN), ..LAYOUT_KB16M };
/// Thirty-two buckets with mirroring (`kb32m`): one per a-d half-board square.
#[allow(dead_code)]
#[rustfmt::skip]
pub(crate) const LAYOUT_KB32M: KingLayout = KingLayout {
    buckets: mirrored([
         0,  1,  2,  3,
         4,  5,  6,  7,
         8,  9, 10, 11,
        12, 13, 14, 15,
        16, 17, 18, 19,
        20, 21, 22, 23,
        24, 25, 26, 27,
        28, 29, 30, 31,
    ]),
    mirror: true,
    experts: 1,
    per_side: false,
    route: None,
    queen_route: None,
};

/// The layout the engine runs. Switching it changes the net format (KB
/// blocks of 768 feature rows): embed a net trained with the same layout.
pub(crate) const KING_LAYOUT: KingLayout = LAYOUT_KB64_A;

/// Datagen label scale, in 1/1024: multiplies this net's search scores (net
/// units) so training labels sit on one fixed scale across nets. Reference:
/// the gen-15 net (main dd3eac5) = 1024; the datagen engines in the 15 Dec
/// training mix all lie within ~4% of it. Measured per net by scoring the same
/// 1,500 gen-15 datagen positions at 5,000 nodes and fitting the score ratio in
/// win-probability space (18 Dec: this H1536 net 0.903). Re-measure whenever
/// the embedded net changes. Search and eval never read it. 19 Dec: experts s4 net 0.921 -> 910.
/// 20 Dec: that fit was wrong for labels. Scored against one fixed net (trainer `scalecheck`,
/// slope of label on net eval, 400k records each), raw experts-net datagen reads 1.045-1.049,
/// the gen-15 reference D2073 1.030 and the 910-scaled batches 0.929: raw labels are already
/// on the reference scale (within 1.5%) and 910 put them 10% low (the 19 Dec game test agreed:
/// rescaled -14 +- 10 vs raw -3 +- 10). Neutral until a label-space measurement says otherwise.
pub(crate) const LABEL_SCALE_1024: i32 = 1024;

/// Feature blocks of 768 rows: king buckets x material bands.
pub(crate) const fn layout_buckets(l: &KingLayout) -> usize {
    match l.route {
        None => layout_king_buckets(l) * l.experts as usize,
        Some(r) => {
            let mut m = 0;
            let mut i = 0;
            while i < 64 * ROUTE_BANDS {
                if r.blocks[i / 64][i % 64] as usize > m {
                    m = r.blocks[i / 64][i % 64] as usize;
                }
                if let Some(q) = l.queen_route {
                    if q.blocks[i / 64][i % 64] as usize > m {
                        m = q.blocks[i / 64][i % 64] as usize;
                    }
                }
                i += 1;
            }
            m + 1
        }
    }
}

/// King buckets alone (one material band's blocks).
pub(crate) const fn layout_king_buckets(l: &KingLayout) -> usize {
    let mut m = 0;
    let mut i = 0;
    while i < 64 {
        if l.buckets[i] as usize > m {
            m = l.buckets[i] as usize;
        }
        i += 1;
    }
    m + 1
}

/// A king layout as a type, so the accumulator code is monomorphised per
/// layout: the active one compiles to exactly the old code when it has one
/// unmirrored bucket, and tests can drive other layouts side by side.
pub(crate) trait Layout: Clone {
    const L: KingLayout;
    const KB: usize = layout_buckets(&Self::L);
    /// Whether a king move can change its perspective's feature block.
    const REFRESH: bool = Self::KB > 1 || Self::L.mirror;
    /// Material bands (1 = no experts).
    const EXPERTS: usize = Self::L.experts as usize;
    /// Feature offset of one material band.
    const BAND_SPAN: usize = layout_king_buckets(&Self::L) * INPUTS;
    /// Bands chosen per perspective by the material it faces.
    const PER_SIDE: bool = Self::L.per_side;
    /// Blocks from a (faced material, king square) table.
    const ROUTED: bool = Self::L.route.is_some();
    /// The faced queens choose the table (`queen_route`).
    const QUEEN: bool = Self::L.queen_route.is_some();
}

/// Feature offset of the material band of a position with `pieces` pieces.
#[inline(always)]
pub(crate) fn band_base<L: Layout>(pieces: u32) -> usize {
    if L::EXPERTS <= 1 || L::PER_SIDE {
        return 0;
    }
    (pieces.saturating_sub(2) as usize * L::EXPERTS / 32).min(L::EXPERTS - 1) * L::BAND_SPAN
}

/// Feature offset of the band of a perspective facing `npm` non-pawn
/// material (per-side layouts).
#[inline(always)]
pub(crate) fn side_band_base<L: Layout>(npm: u32) -> usize {
    side_band(npm) * L::BAND_SPAN
}

#[derive(Clone, Copy)]
pub(crate) struct Active;
impl Layout for Active {
    const L: KingLayout = KING_LAYOUT;
}

/// Input buckets of the active layout.
pub(crate) const KB: usize = layout_buckets(&KING_LAYOUT);

/// Bytes in a net file with `kb` king buckets:
/// (kb*768*H + H + BUCKETS*2H + BUCKETS) little-endian i16.
pub(crate) const fn net_bytes(kb: usize) -> usize {
    (kb * INPUTS * H + H + BUCKETS * (2 * H + 1) + if HEAD { head::HEAD_WORDS } else { 0 }) * 2
}

/// Bytes in a net file for the active layout.
#[allow(dead_code)]
pub(crate) const NET_BYTES: usize = net_bytes(KB);

// `H` is a constant (the accumulator is `[i16; H]` throughout, so the
// kernels unroll for it); a net of another width needs `H` changed with it,
// which `netloop.py embed` does. A mismatch fails the build, not startup.
const _: () = {
    let n = split_joined(crate::lanes::split(crate::EMBEDDED_NET_FILE).0).0.len();
    assert!(n == NET_BYTES || n == packed_i8_bytes(KB), "net/nnue.bin does not match H / KING_LAYOUT / HEAD in src/nnue.rs")
};

/// Compact net file: `PACK_MAGIC`, one byte `shift`, the output shifts (a
/// little-endian u16, 2 bits per output bucket: `Network::out_scale`), one
/// zero byte, the feature weights as i8 (weight = byte << shift: 0 for nets trained with
/// `--ft-clip`, 2 for i8x4 nets), then everything after the feature weights
/// exactly as in the plain file. Half the bytes for the same weights;
/// `scripts/net_pack.py` writes it.
pub(crate) const PACK_MAGIC: [u8; 4] = *b"RDN8";
const PACK_HEADER: usize = 8;

/// Bytes in a compact 8-bit net file with `kb` king buckets.
pub(crate) const fn packed_i8_bytes(kb: usize) -> usize {
    PACK_HEADER + net_bytes(kb) - kb * INPUTS * H
}

/// A net file of either form for `kb` king buckets, and the file of relation rows (`crate::rel`) if one follows it.
pub(crate) const fn split_joined_kb(bytes: &[u8], kb: usize) -> (&[u8], Option<&[u8]>) {
    let sizes = [net_bytes(kb), packed_i8_bytes(kb)];
    let mut i = 0;
    while i < 2 {
        if bytes.len() > sizes[i] {
            let (net, rows) = bytes.split_at(sizes[i]);
            if crate::rel::is_rows(rows) {
                return (net, Some(rows));
            }
        }
        i += 1;
    }
    (bytes, None)
}

pub(crate) const fn split_joined(bytes: &[u8]) -> (&[u8], Option<&[u8]>) {
    split_joined_kb(bytes, KB)
}

/// `None` if `bytes` is not a compact 8-bit net; else the plain i16 file
/// bytes, or an error for a malformed one. The plain form has no place for
/// the output shifts: read those with `pack_header`.
pub(crate) fn unpack_i8(bytes: &[u8]) -> Option<Result<Vec<u8>, String>> {
    let header = pack_header(bytes)?;
    Some((|| {
        let (shift, kb, _) = header?;
        let body = bytes.len() - PACK_HEADER;
        let n = kb * INPUTS * H;
        let mut out = Vec::with_capacity(net_bytes(kb));
        for &b in &bytes[PACK_HEADER..PACK_HEADER + n] {
            out.extend_from_slice(&(((b as i8) as i16) << shift).to_le_bytes());
        }
        out.extend_from_slice(&bytes[PACK_HEADER + n..PACK_HEADER + body]);
        debug_assert_eq!(out.len(), net_bytes(kb));
        Ok(out)
    })())
}

/// `None` if `bytes` is not a compact 8-bit net; else its (shift, king
/// buckets, output shifts), or an error for a malformed one.
#[allow(clippy::type_complexity)]
fn pack_header(bytes: &[u8]) -> Option<Result<(u8, usize, [u8; BUCKETS]), String>> {
    if bytes.len() < PACK_HEADER || bytes[..4] != PACK_MAGIC {
        return None;
    }
    let shift = bytes[4];
    let bits = u16::from_le_bytes([bytes[5], bytes[6]]) as u32;
    if shift > 7 || bytes[7] != 0 || bits >> (2 * BUCKETS.min(8)) != 0 {
        return Some(Err(format!("8-bit net: bad header (shift {shift})")));
    }
    let out_shift = std::array::from_fn(|b| if b < 8 { (bits >> (2 * b)) as u8 & 3 } else { 0 });
    Some(
        (1..=256)
            .find(|&kb| packed_i8_bytes(kb) == bytes.len())
            .map(|kb| (shift, kb, out_shift))
            .ok_or_else(|| format!("8-bit net is {} bytes, no king-bucket count fits (H={H})", bytes.len())),
    )
}

/// The compact 8-bit form of a plain net file, if every feature weight is
/// `byte << shift` for an i8 byte (shift 0 tried first, then 2).
#[cfg(test)]
pub(crate) fn pack_i8(plain: &[u8], kb: usize) -> Option<Vec<u8>> {
    let n = kb * INPUTS * H;
    let ft: Vec<i16> = plain[..2 * n].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    for shift in [0u8, 2] {
        let fits = ft.iter().all(|&w| w % (1 << shift) == 0 && (-128..=127).contains(&(w >> shift)));
        if fits {
            let mut out = PACK_MAGIC.to_vec();
            out.extend_from_slice(&[shift, 0, 0, 0]);
            out.extend(ft.iter().map(|&w| (w >> shift) as i8 as u8));
            out.extend_from_slice(&plain[2 * n..]);
            return Some(out);
        }
    }
    None
}

/// A perspective's king context: feature block offset (`bucket * 768`) and
/// the square xor (7 when mirrored).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct KingCtx {
    base: usize,
    flip: u8,
}

impl KingCtx {
    const ZERO: Self = Self { base: 0, flip: 0 };

    /// Finny-table slot within one perspective: bucket * 2 + mirrored.
    fn slot(self) -> usize {
        self.base / INPUTS * 2 + (self.flip != 0) as usize
    }
}

#[inline(always)]
pub(crate) fn king_ctx<L: Layout>(persp: Color, ksq: u8) -> KingCtx {
    if !L::REFRESH {
        return KingCtx::ZERO;
    }
    let s = if persp == Color::White { ksq } else { ksq ^ 56 };
    let flip = if L::L.mirror && s & 7 >= 4 { 7 } else { 0 };
    KingCtx { base: L::L.buckets[s as usize] as usize * INPUTS, flip }
}

/// Added per queen to the faced material of `QUEEN` layouts, so one sum
/// carries the material (at most 107) and the queen count.
const QUEEN_UNIT: u32 = 256;

/// What the block of a perspective facing `color` depends on besides its king.
#[inline(always)]
fn faced_npm<L: Layout>(bb: &PieceBBs, color: Color) -> u32 {
    let queens = if L::QUEEN { bb[color as usize][PieceType::Queen as usize].count_ones() } else { 0 };
    side_npm(bb, color) + QUEEN_UNIT * queens
}

/// King context of a routed layout: `ksq` is the perspective's own king,
/// `npm` the non-pawn material it faces (`faced_npm`).
#[inline(always)]
fn routed_ctx<L: Layout>(persp: Color, ksq: u8, npm: u32) -> KingCtx {
    let s = if persp == Color::White { ksq } else { ksq ^ 56 };
    let base = match (L::L.route, L::L.queen_route) {
        (_, Some(q)) if npm >= QUEEN_UNIT => q.block(npm % QUEEN_UNIT, s) * INPUTS,
        (Some(r), _) => r.block(npm, s) * INPUTS,
        _ => 0,
    };
    KingCtx { base, flip: if L::L.mirror && s & 7 >= 4 { 7 } else { 0 } }
}

#[inline(always)]
fn board_ctx<L: Layout>(board: &Board, persp: Color) -> KingCtx {
    if !L::REFRESH {
        return KingCtx::ZERO;
    }
    if L::ROUTED {
        return routed_ctx::<L>(persp, board.king_square(persp).unwrap_or(0), faced_npm::<L>(&board.bb.pieces, persp.opposite()));
    }
    let k = king_ctx::<L>(persp, board.king_square(persp).unwrap_or(0));
    let band = if L::EXPERTS > 1 && L::PER_SIDE {
        side_band_base::<L>(side_npm(&board.bb.pieces, persp.opposite()))
    } else {
        band_base::<L>(board.bb.occ_all().count_ones())
    };
    KingCtx { base: k.base + band, ..k }
}

/// NNUE scores are clamped well inside the mate range.
const EVAL_LIMIT: i32 = 20_000;

/// One 64-byte cache line of i16 weights.
#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct Line([i16; 32]);

/// i16 weights stored 64-byte aligned, so every H-row (H * 2 bytes, a
/// multiple of 64) starts on a cache line and no SIMD load of a row splits
/// one. A plain `Vec<i16>` of this size is mmapped by glibc 16 bytes past a
/// page boundary, which made half of the 256-bit row loads on Linux x86
/// straddle two lines (macOS happens to page-align it).
/// Big ones (the feature weights) go on 2 MB pages where the OS allows it
/// (`hugemem`): the update reads 4-8 rows per eval at random.
#[derive(Clone)]
struct AlignedI16 {
    lines: crate::hugemem::HugeBuf<Line>,
    len: usize,
}

impl AlignedI16 {
    fn new(v: &[i16]) -> Self {
        // SAFETY: all-zero is a valid `Line`.
        let mut lines = unsafe { crate::hugemem::HugeBuf::<Line>::zeroed(v.len().div_ceil(32)) };
        for (l, c) in lines.iter_mut().zip(v.chunks(32)) {
            l.0[..c.len()].copy_from_slice(c);
        }
        Self { lines, len: v.len() }
    }
}

impl std::ops::Deref for AlignedI16 {
    type Target = [i16];
    #[inline(always)]
    fn deref(&self) -> &[i16] {
        // SAFETY: `Line` is repr(C) [i16; 32] with no padding, so `lines` is
        // `32 * lines.len() >= len` contiguous, initialised i16s.
        unsafe { std::slice::from_raw_parts(self.lines.as_ptr() as *const i16, self.len) }
    }
}

/// i8 feature rows (`FtI8`), each H bytes, 64-byte aligned (H % 64 == 0);
/// empty when off. Only for nets whose weights all fit i8, or (`ROW_I8X4`)
/// are all multiples of 4 whose quarters fit i8 (exact either way).
#[derive(Clone)]
struct I8Rows {
    lines: crate::hugemem::HugeBuf<Line>,
    rows: usize,
    /// Bytes per row: H (`ROW_I8`, `ROW_I8X4`) or `I10::BYTES` (`ROW_I10`).
    stride: usize,
}

impl I8Rows {
    fn empty() -> Self {
        // SAFETY: all-zero is a valid `Line`.
        Self { lines: unsafe { crate::hugemem::HugeBuf::<Line>::zeroed(0) }, rows: 0, stride: H }
    }

    /// Rows of `w >> shift` (shift 0 or 2); `None` unless every weight
    /// is a multiple of `1 << shift` and `w >> shift` fits [-128, 127].
    fn new(ft_w: &[i16], shift: u32) -> Option<Self> {
        if !fits_i8(ft_w, shift) {
            return None;
        }
        // SAFETY: all-zero is a valid `Line`.
        let mut lines = unsafe { crate::hugemem::HugeBuf::<Line>::zeroed(ft_w.len() / 64) };
        // SAFETY: the buffer holds ft_w.len() bytes.
        let b = unsafe { std::slice::from_raw_parts_mut(lines.as_mut_ptr() as *mut i8, ft_w.len()) };
        b.iter_mut().zip(ft_w).for_each(|(b, &w)| *b = (w >> shift) as i8);
        Some(Self { lines, rows: ft_w.len() / H, stride: H })
    }

    /// Rows straight from the packed file's i8 feature bytes, each stored
    /// as `byte << shl` (exact: the caller checked it fits i8).
    fn from_packed(bytes: &[u8], shl: u32) -> Self {
        // SAFETY: all-zero is a valid `Line`.
        let mut lines = unsafe { crate::hugemem::HugeBuf::<Line>::zeroed(bytes.len() / 64) };
        // SAFETY: the buffer holds bytes.len() bytes.
        let b = unsafe { std::slice::from_raw_parts_mut(lines.as_mut_ptr() as *mut i8, bytes.len()) };
        b.iter_mut().zip(bytes).for_each(|(b, &x)| *b = (x as i8) << shl);
        Self { lines, rows: bytes.len() / H, stride: H }
    }

    /// Turn `ROW_I8X4` rows into paired rows of block width `w` in
    /// place: every byte + 128, in `pair_pos` order.
    fn pair(&mut self, w: usize) {
        debug_assert!(self.stride == H);
        let mut old = [0i8; 64];
        for block in self.bytes_mut().chunks_exact_mut(w) {
            old[..w].copy_from_slice(block);
            for (i, &b) in old[..w].iter().enumerate() {
                block[pair_pos(w, i)] = (b as u8 ^ 0x80) as i8;
            }
        }
    }

    /// The rows' bytes, row-major (`rows * stride`).
    fn bytes_mut(&mut self) -> &mut [i8] {
        // SAFETY: rows * stride bytes were allocated.
        unsafe { std::slice::from_raw_parts_mut(self.lines.as_mut_ptr() as *mut i8, self.rows * self.stride) }
    }

    /// The i16 weights these rows hold for `kind` (exact inverse of the
    /// constructors).
    fn to_i16(&self, kind: u8) -> Vec<i16> {
        let mut w = Vec::with_capacity(self.rows * H);
        for f in 0..self.rows {
            let row = self.row(f);
            match kind {
                ROW_I8 => w.extend(row.iter().map(|&b| b as i16)),
                ROW_I8X4 => w.extend(row.iter().map(|&b| (b as i16) << 2)),
                ROW_PAIR32 => {
                    w.extend((0..H).map(|i| ((row[pair_pos(32, i)] as u8 ^ 0x80) as i8 as i16) << 2));
                }
                _ => {
                    // SAFETY: ROW_I10 rows are I10::BYTES long.
                    let r = unsafe { std::slice::from_raw_parts(row.as_ptr() as *const u8, I10::BYTES) };
                    let (hi, lo) = r.split_at(H);
                    w.extend((0..H).map(|i| {
                        let (byte, shift) = I10::lo_pos(i);
                        ((hi[i] as i8 as i16) << 2) | ((lo[byte] >> shift) & 3) as i16
                    }));
                }
            }
        }
        w
    }

    /// `ROW_I10` rows (`I10`); `None` unless every `w >> 2` fits i8.
    fn new_i10(ft_w: &[i16]) -> Option<Self> {
        if !fits_i10(ft_w) {
            return None;
        }
        let rows = ft_w.len() / H;
        let bytes = rows * I10::BYTES;
        // SAFETY: all-zero is a valid `Line`; I10::BYTES % 64 == 0.
        let mut lines = unsafe { crate::hugemem::HugeBuf::<Line>::zeroed(bytes / 64) };
        // SAFETY: the buffer holds `bytes` bytes.
        let b = unsafe { std::slice::from_raw_parts_mut(lines.as_mut_ptr() as *mut u8, bytes) };
        for (r, row) in b.chunks_exact_mut(I10::BYTES).zip(ft_w.chunks_exact(H)) {
            let (hi, lo) = r.split_at_mut(H);
            for (i, &w) in row.iter().enumerate() {
                hi[i] = (w >> 2) as i8 as u8;
                let (byte, shift) = I10::lo_pos(i);
                lo[byte] |= ((w & 3) as u8) << shift;
            }
        }
        Some(Self { lines, rows, stride: I10::BYTES })
    }

    #[inline(always)]
    fn row(&self, f: usize) -> &[i8; H] {
        assert!(f < self.rows);
        // SAFETY: rows * stride >= rows * H bytes were allocated and f < rows.
        unsafe { &*((self.lines.as_ptr() as *const i8).add(f * self.stride) as *const [i8; H]) }
    }
}

/// Whether every `w >> 2` fits i8 (`ROW_I10`: weights in [-512, 511]).
fn fits_i10(ft_w: &[i16]) -> bool {
    ft_w.iter().all(|&w| (-512..=511).contains(&w))
}

/// Whether every weight is a multiple of `1 << shift` with `w >> shift`
/// in [-128, 127].
fn fits_i8(ft_w: &[i16], shift: u32) -> bool {
    let m = (1i16 << shift) - 1;
    ft_w.iter().all(|&w| w & m == 0 && (-128..=127).contains(&(w >> shift)))
}

/// Feature-row storage kinds (`FtRow::KIND`), and `FtStore`'s default
/// `FT_AUTO` (i8 when every feature weight fits, else i8x4 when every
/// weight is a multiple of 4 whose quarter fits, else i10 when every
/// weight is in [-512, 511] and `i10_auto` says so, else i16).
pub(crate) const ROW_I16: u8 = 0;
pub(crate) const ROW_I8: u8 = 2;
pub(crate) const ROW_I8X4: u8 = 3;
pub(crate) const ROW_I10: u8 = 4;
/// `ROW_I8X4` weights in the layout the 256-bit x86 update kernels read
/// fastest (`I8x4Pair`).
pub(crate) const ROW_PAIR32: u8 = 5;

/// The row kind for nets that fit `ROW_I8X4` on this CPU: the paired layout
/// where the 256-bit fused update runs (x86 with AVX2), else plain i8x4.
fn i8x4_auto() -> u8 {
    #[cfg(target_arch = "x86_64")]
    if HEAD && head::kernels::avx2() && head::kernels::pw512() == 0 {
        return ROW_PAIR32;
    }
    ROW_I8X4
}
/// What auto picks for nets in i10 range (not i8/i8x4): i10 only where the
/// 512-bit fused update runs (`pw512`, AMD Zen 5 by default), where the
/// update is bound by feature-row traffic and the decode is cheap (CI
/// runners, H1536, bench 16: EPYC 9V45 +1.6% / +2.2%). Elsewhere i16: the
/// decode cost more than the bytes saved (256-bit x86 kernels -4..-14%,
/// Apple M3 -12%).
fn i10_auto() -> u8 {
    #[cfg(target_arch = "x86_64")]
    if HEAD && head::kernels::pw512() != 0 {
        return ROW_I10;
    }
    ROW_I16
}
pub(crate) const FT_AUTO: u8 = 255;

/// `FtStore` name of a row kind.
pub(crate) fn ft_kind_name(kind: u8) -> &'static str {
    match kind {
        ROW_I8 => "i8",
        ROW_I8X4 => "i8x4",
        ROW_I10 => "i10",
        ROW_PAIR32 => "i8x4-pair32",
        _ => "i16",
    }
}

/// The narrowest exact row kind for these feature weights.
fn auto_kind(ft_w: &[i16]) -> u8 {
    if fits_i8(ft_w, 0) {
        ROW_I8
    } else if fits_i8(ft_w, 2) {
        i8x4_auto()
    } else if fits_i10(ft_w) && i10_auto() == ROW_I10 {
        ROW_I10
    } else {
        ROW_I16
    }
}

/// A feature row as the update kernels read it: `[i16; H]` (the net file's
/// weights) or `[i8; H]` (nets whose feature weights all fit i8). Kernels
/// branch on the constant `KIND`, so the i16 instances are the original
/// code; i8 rows are sign-extended to i16 by `ftp`'s helpers.
pub(crate) trait FtRow: Sync + 'static {
    const KIND: u8;
    const NARROW: bool = Self::KIND != ROW_I16;
    /// Narrow rows hold `w >> 2` (`ROW_I8X4`): kernels shift the summed
    /// delta left by 2, which equals summing the weights (wrapping i16).
    const SHL2: bool = false;
    /// `ROW_I10`: the row also carries the low 2 bits of each weight
    /// (`I10`), added after the shift.
    const LO2: bool = Self::KIND == ROW_I10;
    /// Paired rows (`I8x4Pair`): their block width in weights, else 0.
    const PAIR: usize = 0;
    /// A row of zero weights (paired rows only).
    fn zero_row() -> &'static Self {
        unreachable!("only paired rows have a zero row")
    }
    fn get(net: &Network, f: usize) -> &Self;
    /// Weight `i` of the row.
    fn val(&self, i: usize) -> i16;
}

impl FtRow for [i16; H] {
    const KIND: u8 = ROW_I16;
    #[inline(always)]
    fn get(net: &Network, f: usize) -> &Self {
        net.row(f)
    }
    #[inline(always)]
    fn val(&self, i: usize) -> i16 {
        self[i]
    }
}

impl FtRow for [i8; H] {
    const KIND: u8 = ROW_I8;
    #[inline(always)]
    fn get(net: &Network, f: usize) -> &Self {
        net.ft8.row(f)
    }
    #[inline(always)]
    fn val(&self, i: usize) -> i16 {
        self[i] as i16
    }
}

/// An i8 row holding each weight divided by 4 (`ROW_I8X4`), same layout
/// as `[i8; H]`.
#[repr(transparent)]
pub(crate) struct I8x4(pub(crate) [i8; H]);

impl FtRow for I8x4 {
    const KIND: u8 = ROW_I8X4;
    const SHL2: bool = true;
    #[inline(always)]
    fn get(net: &Network, f: usize) -> &Self {
        // SAFETY: `I8x4` is a transparent `[i8; H]`.
        unsafe { &*(net.ft8.row(f) as *const [i8; H] as *const I8x4) }
    }
    #[inline(always)]
    fn val(&self, i: usize) -> i16 {
        (self.0[i] as i16) << 2
    }
}

/// An i8x4 row for the kernels that take feature rows in (add, sub) pairs:
/// each byte is `w / 4 + 128` as u8, and every block of `W` weights is stored
/// in `pair_pos` order. Interleaving the bytes of an added and a subtracted
/// row (`unpacklo` / `unpackhi`) and one `maddubs` by (4, -4) then gives
/// `4 * (a + 128) - 4 * (s + 128)`, the i16 weight difference, for `W`
/// lanes in lane order: four instructions where sign-extending both rows,
/// subtracting and shifting takes eight. The bias cancels, and
/// |4 * 255| cannot saturate. A row without a partner is paired with weight 0
/// (byte 128).
#[repr(C, align(64))]
pub(crate) struct I8x4Pair<const W: usize>([u8; H]);

const _: () = assert!(std::mem::size_of::<I8x4Pair<32>>() == H);

/// Byte position of weight `i` in a paired row of block width `w`:
/// `unpacklo` takes the low 8 bytes of each 128-bit lane (weights 0..w/2 of
/// the block), `unpackhi` the high 8 (the rest).
#[inline(always)]
const fn pair_pos(w: usize, i: usize) -> usize {
    let (j, h) = (i % w, w / 2);
    let (half, q) = (j / h, j % h);
    i - j + q / 8 * 16 + half * 8 + q % 8
}

impl<const W: usize> FtRow for I8x4Pair<W> {
    const KIND: u8 = ROW_PAIR32;
    const PAIR: usize = W;
    #[inline(always)]
    fn get(net: &Network, f: usize) -> &Self {
        debug_assert!(net.ft_kind == Self::KIND && net.ft8.stride == H);
        // SAFETY: rows of stride H = size_of::<Self>() start on 64-byte
        // `Line`s, and every byte pattern is a valid u8.
        unsafe { &*(net.ft8.row(f) as *const [i8; H] as *const Self) }
    }
    #[inline(always)]
    fn val(&self, i: usize) -> i16 {
        (self.0[pair_pos(W, i)] as i16 - 128) << 2
    }
    fn zero_row() -> &'static Self {
        const { &Self([128; H]) }
    }
}

/// A 10-bit row (`ROW_I10`, for weights in [-512, 511]): `hi` holds
/// `w >> 2` (same layout as `[i8; H]`, so the narrow kernels read it as
/// one), `lo` holds `w & 3` packed four per byte, so `w = 4 * hi + lo`
/// exactly. 1.25 bytes per weight instead of 2. Lo layout, per block of 64
/// weights: byte `16 * block + j` holds the weights `64 * block + 16 * g + j`
/// (g = 0..3) at bits `2g..2g+2`, so one 16-byte load serves four 16-lane
/// groups, each a shift and a mask.
#[repr(C)]
pub(crate) struct I10 {
    pub(crate) hi: [i8; H],
    pub(crate) lo: [u8; H / 4],
}

const _: () = assert!(H % 64 == 0 && I10::BYTES % 64 == 0);

impl I10 {
    pub(crate) const BYTES: usize = std::mem::size_of::<I10>();

    /// (byte in `lo`, bit shift) of weight `i`.
    #[inline(always)]
    pub(crate) const fn lo_pos(i: usize) -> (usize, u32) {
        (16 * (i / 64) + i % 16, 2 * ((i % 64) / 16) as u32)
    }
}

impl FtRow for I10 {
    const KIND: u8 = ROW_I10;
    const SHL2: bool = true;
    #[inline(always)]
    fn get(net: &Network, f: usize) -> &Self {
        debug_assert!(net.ft8.stride == I10::BYTES);
        // SAFETY: `ft8` holds I10 rows (stride I10::BYTES) when the kind is
        // ROW_I10; the row starts with `hi`.
        unsafe { &*(net.ft8.row(f) as *const [i8; H] as *const I10) }
    }
    #[inline(always)]
    fn val(&self, i: usize) -> i16 {
        let (b, s) = I10::lo_pos(i);
        ((self.hi[i] as i16) << 2) + ((self.lo[b] >> s) & 3) as i16
    }
}

/// Reinterpret rows of `R` as rows of `U`; only for `R` and `U` the same
/// type (callers branch on the constant `KIND` first).
#[inline(always)]
pub(crate) fn cast_rows<'a, 'b, R: FtRow, U: FtRow>(r: &'b [&'a R]) -> &'b [&'a U] {
    assert!(R::KIND == U::KIND);
    // SAFETY: R and U are the same type (each FtRow impl has its own KIND).
    unsafe { std::mem::transmute::<&'b [&'a R], &'b [&'a U]>(r) }
}

#[derive(Clone)]
pub(crate) struct Network {
    /// Feature-major: weights of feature f are `ft_w[f*H .. (f+1)*H]`,
    /// `kb * 768` features. Held only while the kernels read i16 rows
    /// (`ft_kind == ROW_I16`); empty when `ft8` holds the weights
    /// (`ft_i16` rebuilds them exactly), so a net is stored once.
    ft_w: AlignedI16,
    kb: usize,
    ft_b: [i16; H],
    /// Bucket b's weights are `out_w[2b]` (stm half) and `out_w[2b + 1]`.
    out_w: crate::hugemem::HugeBuf<head::OutW>,
    out_b: [i16; BUCKETS],
    /// The value of one step of bucket b's `out_w`, in steps of 1 / `QB`:
    /// `2^-shift`, from the compact file's header (1 for a plain file).
    /// Applied to the finished sum, so the kernels and their bounds, which
    /// rest on |w| <= 127 alone, are the same for every scale.
    out_scale: [f64; BUCKETS],
    /// All |out_w| <= 127: the SIMD output kernel's i16 products and i32
    /// per-perspective sums cannot overflow (256 * 255^2 * 127 < 2^31).
    small_out: bool,
    /// `HEAD`: the deeper head (None otherwise).
    head: Option<Box<head::HeadNet>>,
    /// The relation rows of a net trained with `--rel`.
    rel: Option<crate::rel::Rows>,
    /// Plain extra lanes into the head (`crate::lanes`), for nets that have them.
    lanes: Option<crate::lanes::Lanes>,
    /// The feature weights as narrow rows: filled at load when every
    /// weight fits (`auto_kind`), else empty unless `FtStore` asks for it.
    ft8: I8Rows,
    /// Which rows the update kernels read: `ROW_I16` (`ft_w`) or a narrow
    /// kind (`ft8`).
    ft_kind: u8,
    /// `auto_kind` of the feature weights, found at load.
    auto: u8,
}

/// Rows of `H` values from the file's neuron order to `head::lane` order.
fn to_lanes<T: Copy + Default>(rows: &mut [T]) {
    let mut old = [T::default(); H];
    for row in rows.chunks_exact_mut(H) {
        old.copy_from_slice(row);
        for (i, &v) in old.iter().enumerate() {
            row[head::lane(i)] = v;
        }
    }
}

#[path = "nnue_layout.rs"]
mod layout;
#[cfg(test)]
#[path = "net_points.rs"]
mod net_points;

impl Network {
    /// Only the built-in net uses the calibrated order. External files
    /// and trainer round trips retain their original order.
    pub(crate) fn embedded() -> Self {
        let reorder = HEAD && H == 2 * layout::ORDER.len();
        let file = split_joined(crate::lanes::split(crate::EMBEDDED_NET_FILE).0).0;
        Self::decode(file, KB, reorder)
            .and_then(|mut net| net.with_lanes((!crate::lanes::EMBEDDED.is_empty()).then_some(crate::lanes::EMBEDDED)).map(|()| net))
            .and_then(|net| if crate::rel::EMBEDDED.is_empty() { Ok(net) } else { net.with_rows(crate::rel::EMBEDDED, file, reorder) })
            .expect("embedded NNUE net")
    }

    /// The embedded net in the order of its file, as an external one is.
    #[cfg(test)]
    pub(crate) fn embedded_as_file() -> Self {
        Self::from_bytes(&Self::embedded_joined()).unwrap()
    }

    /// The embedded net and its relation rows, if any, as one file.
    #[cfg(test)]
    pub(crate) fn embedded_joined() -> Vec<u8> {
        [split_joined(crate::EMBEDDED_NET_FILE).0, crate::rel::EMBEDDED].concat()
    }

    /// A net for the active king layout.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Self::from_bytes_kb(bytes, KB)
    }

    pub(crate) fn from_bytes_kb(bytes: &[u8], kb: usize) -> Result<Self, String> {
        let (bytes, lanes) = crate::lanes::split(bytes);
        let (net, rows) = split_joined_kb(bytes, kb);
        let mut decoded = Self::decode(net, kb, false)?;
        decoded.with_lanes(lanes)?;
        match rows {
            Some(rows) => decoded.with_rows(rows, net, false),
            None => Ok(decoded),
        }
    }

    fn with_lanes(&mut self, block: Option<&[u8]>) -> Result<(), String> {
        if let Some(b) = block {
            if !crate::lanes::ON {
                return Err("this engine was built without lanes, which the net has: build it with this net (make EVALFILE=...)".into());
            }
            self.lanes = Some(crate::lanes::Lanes::from_bytes(b)?);
        }
        Ok(())
    }

    /// With the relation rows of `file`, this net's file.
    fn with_rows(mut self, rows: &[u8], file: &[u8], reorder: bool) -> Result<Self, String> {
        self.rel = Some(crate::rel::Rows::from_bytes(rows, file, |q| if reorder { layout::slot(q) } else { q })?);
        Ok(self)
    }

    fn decode(bytes: &[u8], kb: usize, reorder: bool) -> Result<Self, String> {
        let n = kb * INPUTS * H;
        // A compact 8-bit file with shift 0 or 2 becomes narrow rows straight
        // from its bytes (no i16 copy of the feature weights is ever made);
        // other shifts go through the plain i16 file.
        let header = pack_header(bytes).transpose()?;
        let packed = match header {
            Some((shift @ (0 | 2), pkb, _)) if pkb == kb => Some(shift),
            _ => None,
        };
        let out_shift = header.map_or([0; BUCKETS], |h| h.2);
        let unpacked = if packed.is_some() { None } else { unpack_i8(bytes).transpose()? };
        let (ft_src, tail): (&[u8], &[u8]) = match packed {
            Some(_) => (&bytes[PACK_HEADER..PACK_HEADER + n], &bytes[PACK_HEADER + n..]),
            None => {
                let bytes = unpacked.as_deref().unwrap_or(bytes);
                if bytes.len() != net_bytes(kb) {
                    return Err(format!(
                        "net is {} bytes, expected {} (H={H}, {kb} king bucket(s), {BUCKETS} output bucket(s))",
                        bytes.len(),
                        net_bytes(kb)
                    ));
                }
                bytes.split_at(2 * n)
            }
        };
        let mut words = tail.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]));
        let mut ft_b = [0i16; H];
        for v in ft_b.iter_mut() {
            *v = words.next().unwrap();
        }
        let mut out_w: Vec<i16> = words.by_ref().take(BUCKETS * 2 * H).collect();
        let mut out_b = [0i16; BUCKETS];
        for v in out_b.iter_mut() {
            *v = words.next().unwrap();
        }
        if reorder {
            layout::reorder(&mut ft_b);
            layout::reorder(&mut out_w);
        }
        to_lanes(&mut ft_b);
        to_lanes(&mut out_w);
        let mut net = match packed {
            Some(shift) => {
                // auto_kind of the weights `byte << shift`: i8 when they all
                // fit [-128, 127] (always for shift 0), else i8x4 (the bytes).
                let wide = shift == 2 && !ft_src.iter().all(|&b| (-32..=31).contains(&(b as i8)));
                let (kind, shl) = if wide { (i8x4_auto(), 0) } else { (ROW_I8, shift as u32) };
                let mut ft8 = I8Rows::from_packed(ft_src, shl);
                if reorder {
                    layout::reorder(ft8.bytes_mut());
                }
                to_lanes(ft8.bytes_mut());
                if kind == ROW_PAIR32 {
                    ft8.pair(32);
                }
                let mut net = Self::from_parts_kb(AlignedI16::new(&[]), kb, ft_b, out_w, out_b);
                (net.ft8, net.ft_kind, net.auto) = (ft8, kind, kind);
                net
            }
            None => {
                let mut ft_w: Vec<i16> = ft_src.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
                if reorder {
                    layout::reorder(&mut ft_w);
                }
                to_lanes(&mut ft_w);
                // FtStore auto: narrow rows when every feature weight fits
                // (exact, fewer bytes per row); other nets keep the i16 kernels.
                let mut net = Self::from_parts(ft_w, ft_b, out_w, out_b);
                if net.auto != ROW_I16 {
                    net = net.with_ft_kind(net.auto)?;
                }
                net
            }
        };
        net.out_scale = out_shift.map(|s| 1.0 / (1u32 << s) as f64);
        if HEAD {
            let mut raw: Vec<_> = words.collect();
            if reorder {
                for bucket in raw.chunks_exact_mut(head::HEAD_WORDS / BUCKETS) {
                    layout::reorder(&mut bucket[..head::H1 * H]);
                }
            }
            net.head = Some(Box::new(head::HeadNet::from_words(raw)));
        }
        Ok(net)
    }

    fn from_parts(ft_w: Vec<i16>, ft_b: [i16; H], out_w: Vec<i16>, out_b: [i16; BUCKETS]) -> Self {
        assert!(!ft_w.is_empty() && ft_w.len() % (INPUTS * H) == 0);
        let kb = ft_w.len() / (INPUTS * H);
        let auto = auto_kind(&ft_w);
        let mut net = Self::from_parts_kb(AlignedI16::new(&ft_w), kb, ft_b, out_w, out_b);
        net.auto = auto;
        net
    }

    /// The net with i16 feature weights `ft_w` (empty: the caller fills `ft8`).
    fn from_parts_kb(ft_w: AlignedI16, kb: usize, ft_b: [i16; H], out_w: Vec<i16>, out_b: [i16; BUCKETS]) -> Self {
        assert_eq!(out_w.len(), BUCKETS * 2 * H);
        let small_out = out_w.iter().all(|w| (-127..=127).contains(w));
        // SAFETY: all-zero is a valid `OutW` (integer arrays).
        let mut hot_w = unsafe { head::hot_table::<head::OutW>(2 * BUCKETS) };
        for (o, w) in hot_w.iter_mut().zip(out_w.chunks_exact(H)) {
            *o = head::OutW::new(w);
        }
        // HEAD: a zero head (output 0) until the caller supplies one.
        let head = HEAD.then(|| Box::new(head::HeadNet::from_words(vec![0; head::HEAD_WORDS])));
        Self {
            ft_w,
            kb,
            ft_b,
            out_w: hot_w,
            out_b,
            out_scale: [1.0; BUCKETS],
            small_out,
            head,
            rel: None,
            lanes: None,
            ft8: I8Rows::empty(),
            ft_kind: ROW_I16,
            auto: ROW_I16,
        }
    }

    /// The feature weights as i16, whichever storage holds them (exact).
    pub(crate) fn ft_i16(&self) -> std::borrow::Cow<'_, [i16]> {
        if self.ft_kind == ROW_I16 {
            std::borrow::Cow::Borrowed(&self.ft_w)
        } else {
            std::borrow::Cow::Owned(self.ft8.to_i16(self.ft_kind))
        }
    }

    /// The feature-row storage the update kernels read (`ROW_*`).
    #[inline(always)]
    pub(crate) fn ft_kind(&self) -> u8 {
        self.ft_kind
    }

    /// The storage `FtStore` setting `store` (`ROW_I16`, `ROW_I8`,
    /// `ROW_I8X4` or `FT_AUTO`) picks for this net: auto is the narrowest
    /// exact kind (`auto_kind`).
    pub(crate) fn ft_kind_for(&self, store: u8) -> u8 {
        match store {
            FT_AUTO if self.ft_kind == ROW_I16 => auto_kind(&self.ft_w),
            FT_AUTO => self.auto,
            k => k,
        }
    }

    /// This net with its feature rows stored as `kind` (`ROW_*`): `Err` if
    /// a weight does not fit (8 bits for `ROW_I8`). Evaluation is
    /// identical for every kind.
    pub(crate) fn with_ft_kind(&self, kind: u8) -> Result<Self, String> {
        let w = self.ft_i16();
        let mut ft8 = match kind {
            ROW_I8 => I8Rows::new(&w, 0).ok_or("a feature weight is outside [-128, 127]")?,
            ROW_I8X4 | ROW_PAIR32 => I8Rows::new(&w, 2).ok_or("a feature weight is not a multiple of 4 in [-512, 508]")?,
            ROW_I10 => I8Rows::new_i10(&w).ok_or("a feature weight is outside [-512, 511]")?,
            _ => I8Rows::empty(),
        };
        if kind == ROW_PAIR32 {
            ft8.pair(32);
        }
        let narrow = ft8.rows > 0;
        let ft_w = if narrow { AlignedI16::new(&[]) } else { AlignedI16::new(&w) };
        drop(w);
        let mut n = Self { ft_w, ft8: I8Rows::empty(), ..self.clone_without_ft() };
        (n.ft8, n.ft_kind) = (ft8, if narrow { kind } else { ROW_I16 });
        Ok(n)
    }

    /// A copy with empty feature storage (the caller fills it), so a kind
    /// switch never holds two copies of the big tables.
    fn clone_without_ft(&self) -> Self {
        Self {
            ft_w: AlignedI16::new(&[]),
            kb: self.kb,
            ft_b: self.ft_b,
            out_w: self.out_w.clone(),
            out_b: self.out_b,
            out_scale: self.out_scale,
            small_out: self.small_out,
            head: self.head.clone(),
            rel: self.rel.clone(),
            lanes: self.lanes.clone(),
            ft8: I8Rows::empty(),
            ft_kind: self.ft_kind,
            auto: self.auto,
        }
    }

    /// Bytes of the feature weights the update kernels read.
    pub(crate) fn ft_bytes(&self) -> usize {
        match self.ft_kind {
            ROW_I8 | ROW_I8X4 | ROW_I10 | ROW_PAIR32 => self.ft8.rows * self.ft8.stride,
            _ => self.ft_w.len() * 2,
        }
    }

    pub(crate) fn load(path: &str) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        Self::from_bytes(&bytes)
    }

    #[cfg(test)]
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(net_bytes(self.kb));
        let ft = self.ft_i16();
        let out_w = self.out_w[..2 * BUCKETS].iter().flat_map(|o| o.w);
        let mut all: Vec<i16> = ft.iter().copied().chain(self.ft_b).chain(out_w).collect();
        // Back from `head::lane` order to the file's.
        for row in all.chunks_exact_mut(H) {
            let old = row.to_vec();
            for (i, v) in row.iter_mut().enumerate() {
                *v = old[head::lane(i)];
            }
        }
        let head = self.head.as_ref().map(|h| h.words()).unwrap_or(&[]);
        for w in all.iter().chain(self.out_b.iter()).chain(head.iter()) {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out
    }

    /// Deterministic pseudo-random net (xorshift) for tests and benchmarks.
    /// `out_range` bounds |out_w|; > 127 exercises the wide (i64) output path.
    #[cfg(test)]
    pub(crate) fn random(seed: u64, ft_range: i16, out_range: i16) -> Self {
        Self::random_kb(seed, ft_range, out_range, KB)
    }

    #[cfg(test)]
    pub(crate) fn random_kb(seed: u64, ft_range: i16, out_range: i16, kb: usize) -> Self {
        let mut s = seed | 1;
        let mut next = move |range: i16| -> i16 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let span = 2 * range as i64 + 1;
            ((s % span as u64) as i64 - range as i64) as i16
        };
        let ft_w = (0..kb * INPUTS * H).map(|_| next(ft_range)).collect();
        let mut ft_b = [0i16; H];
        ft_b.iter_mut().for_each(|v| *v = next(ft_range));
        let out_w = (0..BUCKETS * 2 * H).map(|_| next(out_range)).collect();
        let mut out_b = [0i16; BUCKETS];
        out_b.iter_mut().for_each(|v| *v = next(out_range));
        let mut net = Self::from_parts(ft_w, ft_b, out_w, out_b);
        if HEAD {
            net.head = Some(Box::new(head::HeadNet::from_words(head::random_words(seed))));
        }
        net
    }

    /// The most (`sign` 1) or the negated least (-1) the feature of piece `code` (colour * 8 + kind) on `sq` adds to each
    /// neuron, in king bucket `kb` of `king_buckets`; and the bias of neuron `i`. In the file's order. `ft`: `ft_i16`.
    #[cfg(test)]
    pub(crate) fn most_of_piece(&self, ft: &[i16], kb: usize, code: usize, sq: usize, sign: i32) -> Vec<i32> {
        let row = &ft[(kb * INPUTS + code / 8 * 384 + code % 8 * 64 + sq) * H..][..H];
        (0..H).map(|i| sign * row[head::lane(i)] as i32).collect()
    }

    #[cfg(test)]
    pub(crate) fn king_buckets(&self) -> usize {
        self.kb
    }

    #[cfg(test)]
    pub(crate) fn bias(&self, i: usize) -> i16 {
        self.ft_b[head::lane(i)]
    }

    /// Start of the feature rows and the bytes from one to the next.
    #[inline(always)]
    fn row_layout(&self) -> (*const u8, usize) {
        if self.ft_kind == ROW_I16 {
            (self.ft_w.as_ptr() as *const u8, 2 * H)
        } else {
            (self.ft8.lines.as_ptr() as *const u8, self.ft8.stride)
        }
    }

    /// The rows of the pawn pairs, of a net trained with them (`crate::rel::pairs`).
    #[inline(always)]
    pub(crate) fn pairs(&self) -> Option<&pairs::Pairs> {
        self.rel.as_ref()?.pairs.as_ref()
    }

    /// Both accumulators from scratch, with what the relations and the pawn pairs add.
    #[cfg(test)]
    pub(crate) fn refresh_with_relations(&self, board: &Board) -> Accumulator {
        let mut acc = Accumulator::refresh(self, board);
        if let Some(rows) = &self.rel {
            let r = crate::rel::from_scratch(rows, board);
            let more = pairs::from_scratch(self.pairs(), board);
            acc.v = [0, 1].map(|p| Adds::of(&r[p], &more[p]).plus(&acc.v[p]));
        }
        acc
    }

    #[inline(always)]
    fn row(&self, f: usize) -> &[i16; H] {
        self.ft_w[f * H..(f + 1) * H].try_into().unwrap()
    }
}

/// Feature of piece `p` on `sq` for perspective `persp`, whose king context is `k`.
#[inline(always)]
pub(crate) fn feature(persp: Color, p: Piece, sq: u8, k: KingCtx) -> usize {
    feature_ck(persp, p.color as usize, p.kind as usize, sq, k)
}

/// `feature` with the piece as (colour index, kind index).
#[inline(always)]
fn feature_ck(persp: Color, color: usize, kind: usize, sq: u8, k: KingCtx) -> usize {
    let side = if color == persp as usize { 0 } else { 384 };
    let s = if persp == Color::White { sq } else { sq ^ 56 };
    k.base + side + kind * 64 + (s ^ k.flip) as usize
}

#[derive(Clone, Copy)]
#[repr(C, align(64))]
pub(crate) struct Accumulator {
    /// Indexed by perspective: 0 = White, 1 = Black.
    pub(crate) v: [[i16; H]; 2],
}

impl Accumulator {
    /// From scratch, for the active layout.
    #[cfg(test)]
    pub(crate) fn refresh(net: &Network, board: &Board) -> Self {
        Self::refresh_with::<Active>(net, board)
    }

    pub(crate) fn refresh_with<L: Layout>(net: &Network, board: &Board) -> Self {
        match net.ft_kind() {
            ROW_I8 => Self::refresh_t::<L, [i8; H]>(net, board),
            ROW_I8X4 => Self::refresh_t::<L, I8x4>(net, board),
            ROW_I10 => Self::refresh_t::<L, I10>(net, board),
            ROW_PAIR32 => Self::refresh_t::<L, I8x4Pair<32>>(net, board),
            _ => Self::refresh_t::<L, [i16; H]>(net, board),
        }
    }

    fn refresh_t<L: Layout, R: FtRow>(net: &Network, board: &Board) -> Self {
        debug_assert_eq!(net.kb, L::KB);
        let ctx = [board_ctx::<L>(board, Color::White), board_ctx::<L>(board, Color::Black)];
        let mut acc = Self { v: [net.ft_b; 2] };
        for sq in 0..64u8 {
            if let Some(p) = board.squares[sq as usize] {
                for (pi, persp) in [Color::White, Color::Black].into_iter().enumerate() {
                    let row = R::get(net, feature(persp, p, sq, ctx[pi]));
                    for (i, a) in acc.v[pi].iter_mut().enumerate() {
                        *a = a.wrapping_add(row.val(i));
                    }
                }
            }
        }
        acc
    }
}

/// Piece bitboards, `[colour][kind]` (as `BoardBB::pieces`).
type PieceBBs = [[u64; 6]; 2];

/// Finny-table entry: the accumulator of one perspective in one king
/// context for the pieces in `bb`. Refreshing applies only the difference
/// between `bb` and the new position, then stores the result back.
#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct CacheEntry {
    acc: [i16; H],
    bb: PieceBBs,
}

/// Refresh perspective `persp` in king context `k` for the position `bb`
/// through its cache entry; the result goes to `out` and the entry.
/// Exact: wrapping i16 sums do not depend on the order of the rows.
fn refresh_cached<R: FtRow>(net: &Network, e: &mut CacheEntry, persp: Color, k: KingCtx, bb: &PieceBBs, out: &mut [i16; H]) {
    let mut adds = [0usize; 32];
    let mut subs = [0usize; 32];
    let (mut na, mut ns) = (0, 0);
    for c in 0..2 {
        for t in 0..6 {
            let (new, old) = (bb[c][t], e.bb[c][t]);
            let (mut a, mut s) = (new & !old, old & !new);
            while a != 0 && na < 32 {
                adds[na] = feature_ck(persp, c, t, a.trailing_zeros() as u8, k);
                na += 1;
                a &= a - 1;
            }
            while s != 0 && ns < 32 {
                subs[ns] = feature_ck(persp, c, t, s.trailing_zeros() as u8, k);
                ns += 1;
                s &= s - 1;
            }
            debug_assert!(a == 0 && s == 0, "more than 32 pieces");
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < na || j < ns {
        let ka = (na - i).min(4);
        let ks = (ns - j).min(4);
        let ar: [&R; 4] = std::array::from_fn(|x| R::get(net, adds[(i + x.min(ka.saturating_sub(1))).min(31)]));
        let sr: [&R; 4] = std::array::from_fn(|x| R::get(net, subs[(j + x.min(ks.saturating_sub(1))).min(31)]));
        // In place on the entry, every chunk also stored to `out` (the last
        // one's stores leave it final), so neither side needs a copy.
        let acc = e.acc.as_mut_ptr();
        // SAFETY: both outputs and the source cover H i16s; the kernel
        // reads each lane of `acc` before storing it.
        unsafe {
            if R::NARROW {
                ftp::update_dual(acc, out.as_mut_ptr(), acc, &ar[..ka], &sr[..ks])
            } else {
                simd::update_dual(acc, out.as_mut_ptr(), acc, cast_rows(&ar[..ka]), cast_rows(&sr[..ks]))
            }
        };
        i += ka;
        j += ks;
    }
    if na == 0 && ns == 0 {
        *out = e.acc;
    }
    e.bb = *bb;
}

/// Room for the rows to add and to subtract in a refresh (`diff_rows`): not
/// initialised, as zeroing it cost more than filling it.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
type RowBuf<'a, R> = [[std::mem::MaybeUninit<&'a R>; 64]; 2];

/// The rows that turn `old` into `new` for perspective `persp` in king
/// context `k`, in `buf`: (rows to add, rows to subtract).
/// Piece kinds are read from four bit planes over the changed squares, so
/// the only data-dependent branches are the ends of the two loops.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline(always)]
fn diff_rows<'a, 'b, R: FtRow>(
    net: &'a Network,
    persp: Color,
    k: KingCtx,
    new: &PieceBBs,
    old: &PieceBBs,
    buf: &'b mut RowBuf<'a, R>,
) -> (&'b [&'a R], &'b [&'a R]) {
    let (mut a, mut s) = (0u64, 0u64);
    let mut plane = [[0u64; 4]; 2]; // [add/sub][bit of side * 6 + kind]
    for side in 0..2 {
        let c = side ^ persp as usize;
        for t in 0..6 {
            let (add, sub) = (new[c][t] & !old[c][t], old[c][t] & !new[c][t]);
            a |= add;
            s |= sub;
            for bit in 0..4 {
                if (side * 6 + t) >> bit & 1 != 0 {
                    plane[0][bit] |= add;
                    plane[1][bit] |= sub;
                }
            }
        }
    }
    let flip = k.flip as usize ^ if persp == Color::White { 0 } else { 56 };
    let mut n = [0usize; 2];
    for (x, mut m) in [a, s].into_iter().enumerate() {
        while m != 0 {
            let sq = m.trailing_zeros() as usize;
            let code: usize = (0..4).map(|bit| ((plane[x][bit] >> sq & 1) as usize) << bit).sum();
            buf[x][n[x]].write(R::get(net, k.base + code * 64 + (sq ^ flip)));
            n[x] += 1;
            m &= m - 1;
        }
    }
    // SAFETY: the first n[x] entries of buf[x] were written above, and a
    // `MaybeUninit<&R>` is laid out as a `&R`.
    unsafe { (std::slice::from_raw_parts(buf[0].as_ptr().cast(), n[0]), std::slice::from_raw_parts(buf[1].as_ptr().cast(), n[1])) }
}

/// A refresh that applied at most this many rows leaves the finny entry as it
/// was: 3 KB written to lines that soon leave the near caches cost more than
/// the rows it saves the next refresh (5.87 a refresh instead of 5.74, 44%
/// fewer entries written).
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
const NEAR_ROWS: usize = 4;

/// Whether refreshes near their entry leave it: not timed on AArch64.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline(always)]
fn spares_entries() -> bool {
    #[cfg(target_arch = "x86_64")]
    return head::kernels::fewer_lines();
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// `refresh_cached` by the one-pass kernel; with `act` also the head's
/// L1 input and (`EVAL`) output sum of the result. `None` (nothing done)
/// when the row type or the CPU has no such kernel. Without `store` the result
/// may be left out of `out` (only with `act`); returns the sum and whether `out` has it.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn refresh_fused<const EVAL: bool, R: FtRow>(
    net: &Network,
    e: &mut CacheEntry,
    persp: Color,
    k: KingCtx,
    bb: &PieceBBs,
    out: &mut [i16; H],
    w: &head::OutW,
    half: usize,
    act: Option<&mut head::Scratch>,
    store: bool,
) -> Option<(i64, bool)> {
    let mut buf = [[const { std::mem::MaybeUninit::uninit() }; 64]; 2];
    let (adds, subs) = diff_rows::<R>(net, persp, k, bb, &e.bb, &mut buf);
    let keep = !spares_entries() || adds.len() + subs.len() > NEAR_ROWS;
    let to = match (keep, store) {
        (false, _) => head::Dest::Ply,
        (true, false) => head::Dest::Entry,
        (true, true) => head::Dest::Both,
    };
    let sum = if let Some(a) = act {
        let hx = head::CHUNKS * 2;
        let x = &mut a.x.0[half * hx..(half + 1) * hx];
        let (sum, n) = head::kernels::refresh_pw_t::<EVAL, true, R>(&mut e.acc, out, to, adds, subs, w, a.rel[half], x, half * hx / 4, &mut a.nnz, a.n)?;
        a.n = n;
        sum
    } else {
        head::kernels::refresh_pw_t::<false, false, R>(&mut e.acc, out, to, adds, subs, w, Adds::ZERO, &mut [], 0, &mut [0; head::NNZ_BUF], 0)?;
        if EVAL { simd::screlu_dot(out, &w.w) } else { 0 }
    };
    if keep {
        e.bb = *bb;
    }
    Some((sum, to != head::Dest::Entry))
}

/// Feature changes of one move, packed: per perspective four u16 feature
/// offsets (`feature` without its king context) in one u64, lane 0 added,
/// lanes 1 and 2 removed, lane 3 added. `n` counts the lanes in use: 2 for a
/// plain move, 3 with a capture (also a promotion), 4 for castling (king and
/// rook). Whole words are written and read back, so the reads that follow a
/// move at once can be forwarded from the store buffer.
#[derive(Clone, Copy, Default)]
struct Delta {
    feats: [u64; 2],
    n: usize,
}
const _: () = assert!(INPUTS <= 1 << 16, "a feature offset must fit a u16 lane of Delta");

impl Delta {
    const EMPTY: Self = Self { feats: [0; 2], n: 0 };

    /// Both perspectives' offsets of piece `p` on `sq`, in lane `lane`.
    #[inline(always)]
    fn lane(p: Piece, sq: u8, lane: u32) -> [u64; 2] {
        let (side, kind) = (p.color as u64 * 384, p.kind as u64 * 64);
        [(side + kind + sq as u64) << (16 * lane), (384 - side + kind + (sq ^ 56) as u64) << (16 * lane)]
    }

    /// Lane `i` for perspective `pi` in king context `k`: a feature row.
    #[inline(always)]
    fn row(&self, pi: usize, i: usize, k: KingCtx) -> usize {
        // `base` is a multiple of 8 and `flip` below 8.
        k.base + ((self.feats[pi] >> (16 * i) & 0xffff) as usize ^ k.flip as usize)
    }
}

/// The feature changes of `mv` on `board` (before it is made).
#[inline(always)]
fn move_delta(board: &Board, mv: Move) -> Delta {
    let moving = board.squares[mv.from() as usize].expect("nnue: no piece on from square");
    let mut placed = moving;
    if let Some(promo) = mv.promotion() {
        cold_path();
        placed.kind = promo;
    }
    let (to, from) = (Delta::lane(placed, mv.to(), 0), Delta::lane(moving, mv.from(), 1));
    let mut d = Delta { feats: [to[0] | from[0], to[1] | from[1]], n: 2 };
    let cap_sq = if mv.is_en_passant() { mv.to() ^ 8 } else { mv.to() };
    if let Some(cp) = board.squares[cap_sq as usize] {
        let cap = Delta::lane(cp, cap_sq, 2);
        d = Delta { feats: [d.feats[0] | cap[0], d.feats[1] | cap[1]], n: 3 };
    } else if mv.is_castle() {
        let (rook_from, rook_to) = match mv.to() {
            6 => (7u8, 5u8),
            2 => (0, 3),
            62 => (63, 61),
            _ => (56, 59),
        };
        let rook = Piece { color: moving.color, kind: PieceType::Rook };
        let (off, on) = (Delta::lane(rook, rook_from, 2), Delta::lane(rook, rook_to, 3));
        d = Delta { feats: [d.feats[0] | off[0] | on[0], d.feats[1] | off[1] | on[1]], n: 4 };
    }
    d
}

/// Piece bitboards after `d` is applied to `board`, written in place.
fn bb_after(board: &Board, d: &Delta, bb: &mut PieceBBs) {
    *bb = board.bb.pieces;
    let flat = bb.as_flattened_mut();
    for i in 0..d.n {
        // White's offsets are `piece_index * 64 + sq`.
        let x = (d.feats[0] >> (16 * i) & 0xffff) as usize;
        flat[x >> 6] ^= 1u64 << (x & 63);
    }
}

/// Change of each colour's non-pawn material by `mv` on `board` (before it is made).
#[inline(always)]
fn npm_change<L: Layout>(board: &Board, mv: Move, mover: Color) -> [i32; 2] {
    let value = |kind| (side_npm_value(kind) + if L::QUEEN && kind == PieceType::Queen { QUEEN_UNIT } else { 0 }) as i32;
    let mut d = [0i32; 2];
    d[mover as usize] = mv.promotion().map_or(0, value);
    d[mover.opposite() as usize] = -board.squares[mv.to() as usize].map_or(0, |p| value(p.kind));
    d
}

/// One ply of the accumulator stack: the move's feature delta from the
/// entry below (its accumulator lives in `NnueState::accs`). With king
/// buckets (`L::REFRESH`) also each perspective's king context after the
/// move and whether it needs a refresh; `bb` (the post-move pieces) is only
/// written when one does.
#[derive(Clone)]
struct Slot {
    delta: Delta,
    ctx: [KingCtx; 2],
    refresh: [bool; 2],
    /// Which perspectives of this ply's accumulator are computed (bit `pi`).
    valid: Cell<u8>,
    /// Whether an update started from the last accumulator evaluated at this
    /// ply (kept when the slot is reused): a guess whether the next one will
    /// be needed. Right for five in six of those it calls unneeded.
    wanted: Cell<bool>,
    /// Whether the relation sums of this ply are known (`rel`), and with them both sides' attacks.
    related: Cell<bool>,
    /// The last ply below this one whose sums are known.
    known: Option<usize>,
    /// How many of the positions one move on were evaluated while this one's sums were not known (`relate_for_more`).
    strangers: Cell<u8>,
    /// Which perspectives' lane sums of this ply are worked out (bit `pi`).
    lanes: Cell<u8>,
    bb: PieceBBs,
}

impl Slot {
    const EMPTY: Self = Self {
        delta: Delta::EMPTY,
        ctx: [KingCtx::ZERO; 2],
        refresh: [false; 2],
        valid: Cell::new(0),
        wanted: Cell::new(true),
        related: Cell::new(false),
        known: None,
        strangers: Cell::new(0),
        lanes: Cell::new(0),
        bb: [[0; 6]; 2],
    };

    #[inline(always)]
    fn has(&self, pi: usize) -> bool {
        self.valid.get() >> pi & 1 != 0
    }
}

/// Per-board NNUE state: the net and one accumulator per ply, for king
/// layout `L` (the active one unless a test picks another).
///
/// Updates are lazy: `push_move` only records the move's feature delta, and
/// `evaluate` fills in what the position needs, each perspective on its own:
/// from the nearest ply below that has it, or from the last ply that
/// refreshes it (what lies below that ply is then not needed). Nodes that
/// never evaluate (TT cutoffs, eval-cache hits, checks, repetitions) cost no
/// accumulator work at all. The values are identical to eager updating:
/// wrapping sums over the same pieces.
#[derive(Clone)]
pub(crate) struct NnueState<L: Layout = Active> {
    net: Arc<Network>,
    /// One record per ply, `stack[0]` always with a valid accumulator.
    /// `accs` is behind a RefCell so `evaluate(&self)` can fill it in.
    stack: RefCell<Vec<Slot>>,
    /// The accumulator of each ply of `stack`, kept apart so the small
    /// per-ply records that `push_move` writes on every move stay dense
    /// (and cache-resident) instead of one per 6 KB accumulator.
    /// In huge pages, like the finny table: both are read and written by
    /// every evaluation. `accs.len() >= stack.len()`.
    accs: RefCell<HugeBuf<Accumulator>>,
    top: usize,
    /// Finny table, `[perspective][bucket * 2 + mirrored]`; empty unless
    /// `L::REFRESH`.
    cache: RefCell<HugeBuf<CacheEntry>>,
    rel: RefCell<crate::rel::State>,
    pub(crate) pairs: RefCell<pairs::Cache>,
    /// The lanes' sums of each ply of `stack`, by colour (`Slot::lanes` says which are worked out), and what a side
    /// whose king crossed the middle starts from. Empty for a net without lanes.
    lanes: RefCell<(Vec<[crate::lanes::Sums; 2]>, crate::lanes::Cache)>,
    _layout: PhantomData<L>,
}

impl<L: Layout> PartialEq for NnueState<L> {
    /// Board equality is about the position; the accumulator is derived data.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl<L: Layout> Eq for NnueState<L> {}

impl<L: Layout> NnueState<L> {
    pub(crate) fn new(net: Arc<Network>, board: &Board) -> Self {
        assert_eq!(net.kb, L::KB, "net has {} king buckets, layout needs {}", net.kb, L::KB);
        // SAFETY (both): all-zero is a valid `CacheEntry` / `Accumulator`.
        let mut cache = unsafe { if L::REFRESH { head::hot_table::<CacheEntry>(2 * L::KB * 2) } else { HugeBuf::zeroed(0) } };
        cache.iter_mut().take(2 * L::KB * 2).for_each(|e| e.acc = net.ft_b);
        let accs = unsafe { head::hot_table::<Accumulator>(1) };
        let mut v = Vec::with_capacity(256);
        v.push(Slot::EMPTY);
        let mut s = Self {
            rel: RefCell::new(crate::rel::State::new(net.rel.is_some())),
            pairs: RefCell::new(pairs::Cache::new(net.pairs().is_some())),
            lanes: RefCell::new((Vec::new(), crate::lanes::Cache::new(net.lanes.as_ref()))),
            net,
            stack: RefCell::new(v),
            accs: RefCell::new(accs),
            top: 0,
            cache: RefCell::new(cache),
            _layout: PhantomData,
        };
        s.refresh(board);
        s
    }

    /// Whether this state evaluates with `net`.
    pub(crate) fn uses(&self, net: &Arc<Network>) -> bool {
        Arc::ptr_eq(&self.net, net)
    }

    /// Whether both states evaluate with the same net.
    pub(crate) fn same_net(&self, other: &Self) -> bool {
        self.uses(&other.net)
    }

    /// Rebuild from scratch and reset the stack to one entry. The finny table
    /// stays: its entries hold for the net, whatever the position.
    pub(crate) fn refresh(&mut self, board: &Board) {
        self.top = 0;
        let stack = self.stack.get_mut();
        stack[0].valid.set(BOTH);
        stack[0].related.set(false);
        self.accs.get_mut()[0] = Accumulator::refresh_with::<L>(&self.net, board);
        if L::REFRESH {
            stack[0].ctx = [board_ctx::<L>(board, Color::White), board_ctx::<L>(board, Color::Black)];
        }
        if let (true, Some(net)) = (crate::lanes::ON, &self.net.lanes) {
            assert!(L::REFRESH && L::L.mirror, "lanes follow the mirroring of the king layout");
            let (plies, cache) = self.lanes.get_mut();
            plies.clear();
            plies.push([0, 1].map(|p| *cache.side(net, &board.bb.pieces, p)));
            stack[0].lanes.set(BOTH);
        }
    }

    /// Bring the lane sums of the current ply up to date, each side from the nearest ply below that has them or on which
    /// its king crossed the middle, and give what they add to the head's sums.
    #[inline(always)]
    fn lanes_head(&self, net: &crate::lanes::Lanes, stm: usize, bucket: usize) -> [i32; head::H1] {
        let stack = self.stack.borrow();
        let (plies, cache) = &mut *self.lanes.borrow_mut();
        if plies.len() <= self.top {
            cold_path();
            plies.resize(stack.len(), plies[0]);
        }
        for pi in 0..2 {
            let crossed = |k: usize| stack[k].ctx[pi].flip != stack[k - 1].ctx[pi].flip;
            let mut k = self.top;
            while stack[k].lanes.get() >> pi & 1 == 0 && !crossed(k) {
                k -= 1;
            }
            if stack[k].lanes.get() >> pi & 1 == 0 {
                cold_path();
                // A crossing is a change of king context, so the ply has its pieces.
                plies[k][pi] = *cache.side(net, &stack[k].bb, pi);
                stack[k].lanes.set(stack[k].lanes.get() | 1 << pi);
            }
            for k in k + 1..=self.top {
                let (below, above) = plies.split_at_mut(k);
                let d = &stack[k].delta;
                net.step(&below[k - 1][pi], &mut above[0][pi], d.feats[pi], d.n, stack[k].ctx[pi].flip as usize);
                stack[k].lanes.set(stack[k].lanes.get() | 1 << pi);
            }
        }
        net.head(&plies[self.top], stm, bucket)
    }

    #[cfg(test)]
    pub(crate) fn lanes_add(&self, board: &Board) -> [i32; head::H1] {
        let net = self.net.lanes.as_ref().unwrap();
        self.lanes_head(net, board.side_to_move as usize, bucket(board.bb.occ_all().count_ones()))
    }

    /// The (materialised) accumulator of the current position.
    #[cfg(test)]
    pub(crate) fn current(&self) -> Accumulator {
        self.materialise();
        self.accs.borrow()[self.top]
    }

    /// Relation sums of the current position, `board`, which was not evaluated itself (in check, or its value was in a
    /// table): positions one move on have been, and each of them had to start from one further away. The next ones will
    /// start from here.
    #[inline(never)]
    fn relate_for_more(&mut self, board: &Board) {
        let m = &self.stack.get_mut()[self.top];
        m.strangers.set(0);
        if let (Some(rows), false) = (&self.net.rel, m.related.get()) {
            self.rel.get_mut().update(rows, &board.bb, &board.squares, self.top, m.known, [0, 1].map(|p| m.ctx[p].flip != 0));
            m.related.set(true);
        }
    }

    /// Called by `make_move` before the board changes.
    #[inline]
    pub(crate) fn push_move(&mut self, board: &Board, mv: Move) {
        if crate::rel::ON && self.stack.get_mut()[self.top].strangers.get() >= 2 {
            self.relate_for_more(board);
        }
        let stack = self.stack.get_mut();
        self.top += 1;
        if self.top == stack.len() {
            cold_path();
            stack.push(Slot::EMPTY);
            let accs = self.accs.get_mut();
            if self.top == accs.len() {
                // SAFETY: all-zero is a valid `Accumulator`.
                let mut more = unsafe { HugeBuf::zeroed(2 * accs.len()) };
                more[..accs.len()].copy_from_slice(accs);
                *accs = more;
            }
        }
        let (below, above) = stack.split_at_mut(self.top);
        let slot = &mut above[0];
        slot.delta = move_delta(board, mv);
        slot.valid.set(0);
        if crate::lanes::ON {
            slot.lanes.set(0);
        }
        if crate::rel::ON {
            slot.related.set(false);
            slot.strangers.set(0);
            let last = &below[self.top - 1];
            slot.known = if last.related.get() { Some(self.top - 1) } else { last.known };
        }
        if L::REFRESH {
            let delta = &slot.delta;
            slot.ctx = below[self.top - 1].ctx;
            slot.refresh = [false; 2];
            let moving = board.squares[mv.from() as usize].expect("nnue: no piece on from square");
            if L::ROUTED {
                // Own king moved, or the material this perspective faces
                // changed: look its block up again.
                let d = npm_change::<L>(board, mv, moving.color);
                let king = moving.kind == PieceType::King;
                for (pi, persp) in [Color::White, Color::Black].into_iter().enumerate() {
                    let faced = persp.opposite();
                    let own_king = king && moving.color == persp;
                    if d[faced as usize] == 0 && !own_king {
                        continue;
                    }
                    let ksq = if own_king { mv.to() } else { board.king_square(persp).unwrap_or(0) };
                    let npm = (faced_npm::<L>(&board.bb.pieces, faced) as i32 + d[faced as usize]) as u32;
                    let k = routed_ctx::<L>(persp, ksq, npm);
                    if k != slot.ctx[pi] {
                        slot.ctx[pi] = k;
                        slot.refresh[pi] = true;
                        bb_after(board, delta, &mut slot.bb);
                    }
                }
                return;
            }
            let span = L::BAND_SPAN;
            if L::EXPERTS > 1 && L::PER_SIDE {
                // Per-side experts: a perspective's band follows the
                // non-pawn material it faces, which changes on a capture of
                // the opponent's piece or the opponent's promotion; only
                // that perspective is refreshed.
                let taken = board.squares[mv.to() as usize].map_or(0, |p| side_npm_value(p.kind) as i32);
                let gained = mv.promotion().map_or(0, |k| side_npm_value(k) as i32);
                for (persp, change) in [(moving.color, -taken), (moving.color.opposite(), gained)] {
                    if change == 0 {
                        continue;
                    }
                    let after = (side_npm(&board.bb.pieces, persp.opposite()) as i32 + change) as u32;
                    let pi = persp as usize;
                    let base = side_band_base::<L>(after) + slot.ctx[pi].base % span;
                    if base != slot.ctx[pi].base {
                        slot.ctx[pi].base = base;
                        slot.refresh[pi] = true;
                        bb_after(board, delta, &mut slot.bb);
                    }
                }
            } else if L::EXPERTS > 1 {
                // Material experts by piece count: a capture can move the
                // position into another band, which changes both
                // perspectives' feature blocks.
                let after = board.bb.occ_all().count_ones() - (delta.n == 3) as u32;
                let band = band_base::<L>(after);
                if band != slot.ctx[0].base / span * span {
                    for k in slot.ctx.iter_mut() {
                        k.base = band + k.base % span;
                    }
                    slot.refresh = [true; 2];
                    bb_after(board, delta, &mut slot.bb);
                }
            }
            if moving.kind == PieceType::King {
                cold_path();
                let pi = moving.color as usize;
                let k = king_ctx::<L>(moving.color, mv.to());
                let k = KingCtx { base: k.base + slot.ctx[pi].base / span * span, ..k };
                if k != slot.ctx[pi] {
                    slot.ctx[pi] = k;
                    slot.refresh[pi] = true;
                    bb_after(board, delta, &mut slot.bb);
                }
            }
        }
    }

    /// Start loading the feature rows the current ply's own update will read
    /// (a refresh finds its rows later). A pure hint.
    #[inline]
    pub(crate) fn prefetch_pending(&self) {
        let stack = self.stack.borrow();
        let slot = &stack[self.top];
        let (rows, stride) = self.net.row_layout();
        let d = &slot.delta;
        for pi in 0..2 {
            if L::REFRESH && slot.refresh[pi] {
                cold_path();
                // The refresh finds its rows from the board in its finny
                // entry, usually long gone from the near caches: without
                // this it waits for that first, then for the rows.
                #[cfg(target_arch = "x86_64")]
                if head::kernels::fewer_lines() {
                    let e = self.cache.borrow().as_ptr().wrapping_add(pi * 2 * L::KB + slot.ctx[pi].slot()) as *const u8;
                    prefetch_row(e.wrapping_add(std::mem::offset_of!(CacheEntry, bb)));
                    prefetch_row(e);
                }
                continue;
            }
            let k = if L::REFRESH { slot.ctx[pi] } else { KingCtx::ZERO };
            if let (true, Some(net)) = (crate::lanes::ON, &self.net.lanes) {
                net.prefetch(d.feats[pi], d.n, k.flip as usize);
            }
            for i in 0..d.n {
                let row = rows.wrapping_add(d.row(pi, i, k) * stride);
                prefetch_row(row);
                #[cfg(target_arch = "x86_64")]
                if ROWS_LATE {
                    prefetch_row_tail(row, 512);
                }
            }
        }
    }

    /// Called by `undo_move`.
    #[inline]
    pub(crate) fn pop(&mut self) {
        self.top -= 1;
    }

    /// Compute the accumulator of the current ply where it is missing.
    #[inline]
    fn materialise(&self) {
        let stack = self.stack.borrow();
        let need = BOTH & !stack[self.top].valid.get();
        if need != 0 {
            self.materialise_at(&stack, self.top, need);
        }
    }

    /// Compute the perspectives `need` (bits, not valid yet) of ply `target`,
    /// and of the plies they follow from: each up from the nearest ply that
    /// has it or refreshes it.
    #[inline(never)]
    fn materialise_at(&self, stack: &[Slot], target: usize, need: u8) {
        // Down to the first ply to compute, noting who starts where.
        let mut first = [target + 1; 2];
        for (pi, first) in first.iter_mut().enumerate() {
            if need >> pi & 1 != 0 {
                *first = target;
                while !(L::REFRESH && stack[*first].refresh[pi]) && !stack[*first - 1].has(pi) {
                    *first -= 1;
                }
            }
        }
        let mut accs = self.accs.borrow_mut();
        for k in first[0].min(first[1])..=target {
            let pis = (first[0] <= k) as u8 | ((first[1] <= k) as u8) << 1;
            let (lo, hi) = accs.split_at_mut(k);
            apply_delta::<L>(&self.net, &lo[k - 1], &mut Dst { m: &stack[k], acc: &mut hi[0], store: true }, &self.cache, pis);
            stack[k - 1].wanted.set(true);
            stack[k].valid.set(stack[k].valid.get() | pis);
        }
    }

    /// Score from the side to move's point of view, in centipawns, for a
    /// position with `pieces` pieces on the board (selects the output bucket).
    #[inline]
    pub(crate) fn evaluate_board(&self, board: &Board) -> i32 {
        let (stm, pieces) = (board.side_to_move, board.bb.occ_all().count_ones());
        // What the lanes add to the head's sums.
        let lanes = match &self.net.lanes {
            Some(net) if crate::lanes::ON => self.lanes_head(net, stm as usize, bucket(pieces)),
            _ => [0; head::H1],
        };
        let rows = if crate::rel::ON { self.net.rel.as_ref() } else { None };
        let Some(rows) = rows else { return self.evaluate_with(stm, pieces, None, &lanes) };
        let mut rel = self.rel.borrow_mut();
        let more = match self.net.pairs() {
            Some(rows) if pairs::ON => {
                let flips = self.stack.borrow()[self.top].ctx.map(|k| k.flip);
                self.pairs.borrow_mut().sums(rows, &pairs::pawns(&board.bb), flips)
            }
            _ => [&crate::rel::Extra::ZERO as *const _; 2],
        };
        {
            let stack = self.stack.borrow();
            let m = &stack[self.top];
            if !m.related.get() {
                if ROWS_LATE {
                    self.prefetch_pending();
                }
                rel.update(rows, &board.bb, &board.squares, self.top, m.known, [0, 1].map(|p| m.ctx[p].flip != 0));
                m.related.set(true);
                if self.top > 0 && m.known != Some(self.top - 1) {
                    let below = &stack[self.top - 1].strangers;
                    below.set(below.get().saturating_add(1));
                }
            }
        }
        let rel = rel.sums(self.top);
        self.evaluate_with(stm, pieces, Some([0, 1].map(|p| Adds { rel: &rel[p], pairs: more[p] })), &lanes)
    }

    /// `movegen::threat_maps` of `board`, the current position, for colour `by`, if its evaluation left them.
    #[inline(always)]
    pub(crate) fn known_maps(&self, board: &Board, by: Color) -> Option<crate::movegen::ThreatMaps> {
        if !crate::rel::ON || !self.stack.borrow()[self.top].related.get() {
            return None;
        }
        Some(self.rel.borrow().maps(&board.bb, self.top, by as usize))
    }

    /// `evaluate_board` for a net without relations.
    #[cfg(test)]
    pub(crate) fn evaluate(&self, stm: Color, pieces: u32) -> i32 {
        self.evaluate_with(stm, pieces, None, &[0; head::H1])
    }

    /// `rel`: what relations and pawn pairs add to both perspectives, by colour.
    #[inline(always)]
    fn evaluate_with(&self, stm: Color, pieces: u32, rel: Option<[Adds; 2]>, lanes: &[i32; head::H1]) -> i32 {
        let net = &*self.net;
        let stack = self.stack.borrow();
        let m = &stack[self.top];
        if m.valid.get() == 0 && net.small_out {
            // Bring the ply below up to date where this one builds on it,
            // then update both perspectives for this ply and take their
            // output sums in the same pass over the lanes.
            let k = self.top - 1;
            let mut need = BOTH & !stack[k].valid.get();
            if need != 0 {
                if L::REFRESH {
                    need &= !(m.refresh[0] as u8 | (m.refresh[1] as u8) << 1);
                }
                if need != 0 {
                    self.materialise_at(&stack, k, need);
                }
            }
            // Three in four of the accumulators evaluated are never built upon.
            // One that looks like it is not stored: 6 KB less to write, and
            // `materialise_at` computes it if it is needed after all.
            stack[k].wanted.set(true);
            let store = m.wanted.replace(false) || !(HEAD && unstored_kind(net.ft_kind()));
            m.valid.set(if store { BOTH } else { 0 });
            let b = bucket(pieces);
            let mut accs = self.accs.borrow_mut();
            let (lo, hi) = accs.split_at_mut(self.top);
            let mut dst = Dst { m, acc: &mut hi[0], store };
            if HEAD {
                // The update also writes the head's L1 input (and, unless
                // SKIP, the linear output sum) in the same pass.
                return head::with_scratch(|sc| {
                    sc.n = 0;
                    if crate::lanes::ON {
                        sc.lanes = *lanes;
                    }
                    if crate::rel::ON {
                        sc.rel = rel.map_or([Adds::ZERO; 2], |r| [r[stm as usize], r[1 - stm as usize]]);
                    }
                    let sum = if head::SKIP {
                        apply_delta_with::<L, false>(net, &lo[k], &mut dst, &self.cache, stm, b, Some(&mut *sc), BOTH)
                    } else {
                        apply_delta_with::<L, true>(net, &lo[k], &mut dst, &self.cache, stm, b, Some(&mut *sc), BOTH)
                    };
                    let h = net.head.as_ref().expect("HEAD net without head").forward_scratch(b, sc);
                    head::finish(net.out_b[b], net.out_scale[b], sum, h, EVAL_LIMIT)
                });
            }
            let sum = apply_delta_with::<L, true>(net, &lo[k], &mut dst, &self.cache, stm, b, None, BOTH);
            return finish(net, b, sum);
        }
        drop(stack);
        self.materialise();
        let accs = &mut *self.accs.borrow_mut();
        match rel {
            None => evaluate_acc_with(net, &accs[self.top], stm, pieces, lanes),
            Some(r) => {
                let acc = &mut accs[self.top];
                [0, 1].map(|p| r[p].to(&mut acc.v[p], false));
                let e = evaluate_acc_with(net, acc, stm, pieces, lanes);
                [0, 1].map(|p| r[p].to(&mut acc.v[p], true));
                e
            }
        }
    }
}

/// Both perspectives, as bits (`Slot::valid`, `pis` of `apply_delta_with`).
const BOTH: u8 = 3;

/// Where a pending ply's update reads its record and writes its accumulator.
struct Dst<'a> {
    m: &'a Slot,
    acc: &'a mut Accumulator,
    /// Whether an evaluation must store the accumulator. If not, a refresh
    /// that stores one anyway marks it valid.
    store: bool,
}

/// Whether evaluations with this kind of rows can leave the accumulator out.
#[inline(always)]
fn unstored_kind(kind: u8) -> bool {
    #[cfg(target_arch = "x86_64")]
    return head::SKIP && head::kernels::fewer_lines() && kind == ROW_PAIR32 && head::kernels::has_unstored::<I8x4Pair<32>>();
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = kind;
        false
    }
}

/// `dst.acc = src + dst.delta`, both perspectives in one copy-and-update
/// pass; a perspective marked for refresh is rebuilt from the finny table.
#[inline(always)]
fn apply_delta<L: Layout>(net: &Network, src: &Accumulator, dst: &mut Dst, cache: &RefCell<HugeBuf<CacheEntry>>, pis: u8) {
    apply_delta_with::<L, false>(net, src, dst, cache, Color::White, 0, None, pis);
}

/// `apply_delta`, and with `EVAL` also the output sum of the result for
/// side to move `stm` and output bucket `b` (requires `net.small_out`),
/// fused into the update pass. Without `EVAL` it returns 0. With `act`
/// (`HEAD`), also the head's pairwise L1 input of the result (stm half
/// first; `act.n` counts the nonzero chunks, start it at 0). Only the
/// perspectives in `pis` are updated; with `EVAL` it must be `BOTH`.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn apply_delta_with<L: Layout, const EVAL: bool>(
    net: &Network,
    src: &Accumulator,
    dst: &mut Dst,
    cache: &RefCell<HugeBuf<CacheEntry>>,
    stm: Color,
    b: usize,
    act: Option<&mut head::Scratch>,
    pis: u8,
) -> i64 {
    match net.ft_kind() {
        ROW_I16 => apply_delta_i16::<L, EVAL>(net, src, dst, cache, stm, b, act, pis),
        ROW_I8 => apply_delta_i8::<L, EVAL>(net, src, dst, cache, stm, b, act, pis),
        ROW_I10 => apply_delta_i10::<L, EVAL>(net, src, dst, cache, stm, b, act, pis),
        ROW_PAIR32 => apply_delta_pair::<L, EVAL>(net, src, dst, cache, stm, b, act, pis),
        _ => apply_delta_i8x4::<L, EVAL>(net, src, dst, cache, stm, b, act, pis),
    }
}

/// The i16-row instance (nets without narrow rows only), out of line like
/// `apply_delta_i8`: inlined, it gave every eval its large stack frame.
#[inline(never)]
fn apply_delta_i16<L: Layout, const EVAL: bool>(
    net: &Network,
    src: &Accumulator,
    dst: &mut Dst,
    cache: &RefCell<HugeBuf<CacheEntry>>,
    stm: Color,
    b: usize,
    act: Option<&mut head::Scratch>,
    pis: u8,
) -> i64 {
    apply_delta_t::<L, EVAL, [i16; H]>(net, src, dst, cache, stm, b, act, pis)
}

/// The i10-row instance, out of line like `apply_delta_i8`.
#[inline(never)]
fn apply_delta_i10<L: Layout, const EVAL: bool>(
    net: &Network,
    src: &Accumulator,
    dst: &mut Dst,
    cache: &RefCell<HugeBuf<CacheEntry>>,
    stm: Color,
    b: usize,
    act: Option<&mut head::Scratch>,
    pis: u8,
) -> i64 {
    apply_delta_t::<L, EVAL, I10>(net, src, dst, cache, stm, b, act, pis)
}

/// The paired-row instance, out of line like `apply_delta_i8`.
#[inline(never)]
fn apply_delta_pair<L: Layout, const EVAL: bool>(
    net: &Network,
    src: &Accumulator,
    dst: &mut Dst,
    cache: &RefCell<HugeBuf<CacheEntry>>,
    stm: Color,
    b: usize,
    act: Option<&mut head::Scratch>,
    pis: u8,
) -> i64 {
    apply_delta_t::<L, EVAL, I8x4Pair<32>>(net, src, dst, cache, stm, b, act, pis)
}

/// The i8x4-row instance, out of line like `apply_delta_i8`.
#[inline(never)]
fn apply_delta_i8x4<L: Layout, const EVAL: bool>(
    net: &Network,
    src: &Accumulator,
    dst: &mut Dst,
    cache: &RefCell<HugeBuf<CacheEntry>>,
    stm: Color,
    b: usize,
    act: Option<&mut head::Scratch>,
    pis: u8,
) -> i64 {
    apply_delta_t::<L, EVAL, I8x4>(net, src, dst, cache, stm, b, act, pis)
}

/// The i8-row instance, out of line: one of five, and only one is used.
#[inline(never)]
fn apply_delta_i8<L: Layout, const EVAL: bool>(
    net: &Network,
    src: &Accumulator,
    dst: &mut Dst,
    cache: &RefCell<HugeBuf<CacheEntry>>,
    stm: Color,
    b: usize,
    act: Option<&mut head::Scratch>,
    pis: u8,
) -> i64 {
    apply_delta_t::<L, EVAL, [i8; H]>(net, src, dst, cache, stm, b, act, pis)
}

/// `apply_delta_with` for feature rows of type `R`.
#[inline(always)]
fn apply_delta_t<L: Layout, const EVAL: bool, R: FtRow>(
    net: &Network,
    src: &Accumulator,
    dst: &mut Dst,
    cache: &RefCell<HugeBuf<CacheEntry>>,
    stm: Color,
    b: usize,
    mut act: Option<&mut head::Scratch>,
    pis: u8,
) -> i64 {
    let m = dst.m;
    let d = &m.delta;
    #[cfg(target_arch = "x86_64")]
    let store = dst.store;
    let mut sum = 0i64;
    #[cfg(target_arch = "x86_64")]
    if pis == BOTH && !(L::REFRESH && m.refresh[1]) && head::kernels::pw512() != 0 {
        // The second perspective's rows load while the first is updated. Only
        // on Zen 5: Broadwell, with far fewer loads under way, lost 0.5%.
        let k = if L::REFRESH { m.ctx[1] } else { KingCtx::ZERO };
        for i in 0..d.n {
            prefetch_row_tail(R::get(net, d.row(1, i, k)) as *const R as *const u8, std::mem::size_of::<R>());
        }
    }
    for (pi, persp) in [Color::White, Color::Black].into_iter().enumerate() {
        if !EVAL && pis >> pi & 1 == 0 {
            continue;
        }
        let w = if EVAL { out_half(net, b, persp == stm) } else { &head::OutW::ZERO };
        let k = if L::REFRESH { dst.m.ctx[pi] } else { KingCtx::ZERO };
        let half = if persp == stm { 0 } else { 1 };
        if L::REFRESH && dst.m.refresh[pi] {
            let mut c = cache.borrow_mut();
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
            if const { R::NARROW && !R::LO2 } {
                let e = &mut c[pi * 2 * L::KB + k.slot()];
                let store = dst.store || EVAL;
                if let Some((x, stored)) = refresh_fused::<EVAL, R>(net, e, persp, k, &m.bb, &mut dst.acc.v[pi], w, half, act.as_deref_mut(), store) {
                    if !store && stored {
                        m.valid.set(m.valid.get() | 1 << pi);
                    }
                    sum += x;
                    continue;
                }
            }
            refresh_cached::<R>(net, &mut c[pi * 2 * L::KB + k.slot()], persp, k, &m.bb, &mut dst.acc.v[pi]);
            if let Some(a) = act.as_deref_mut() {
                let rel = a.rel[half];
                let hx = head::CHUNKS * 2;
                let v = &mut dst.acc.v[pi];
                rel.to(v, false);
                if EVAL {
                    sum += simd::screlu_dot(v, &w.w);
                }
                a.n = head::kernels::activate(v, &mut a.x.0[half * hx..(half + 1) * hx], half * hx / 4, &mut a.nnz, a.n);
                rel.to(v, true);
            } else if EVAL {
                sum += simd::screlu_dot(&dst.acc.v[pi], &w.w);
            }
            continue;
        }
        let f = |lane: usize| R::get(net, d.row(pi, lane, k));
        let (a0, s0) = (f(0), f(1));
        let (s, o) = (&src.v[pi], &mut dst.acc.v[pi]);
        let mut run = |o: &mut [i16; H], adds: &[&R], subs: &[&R]| -> i64 {
            if let Some(a) = act.as_deref_mut() {
                let hx = head::CHUNKS * 2;
                let rel = a.rel[half];
                let (x, nnz) = (&mut a.x.0[half * hx..(half + 1) * hx], &mut a.nnz);
                #[cfg(target_arch = "x86_64")]
                if !EVAL && !store {
                    a.n = head::kernels::update_unstored::<R>(s, adds, subs, rel, x, half * hx / 4, nnz, a.n);
                    return 0;
                }
                let (sum, n) = head::kernels::update_pw_t::<EVAL, R>(o, s, adds, subs, w, rel, x, half * hx / 4, nnz, a.n);
                a.n = n;
                return sum;
            }
            if R::NARROW {
                ftp::update(o, s, adds, subs);
                return if EVAL { simd::screlu_dot(o, &w.w) } else { 0 };
            }
            if EVAL {
                simd::update_dot(o, s, cast_rows(adds), cast_rows(subs), &w.w)
            } else {
                update(o, s, cast_rows(adds), cast_rows(subs));
                0
            }
        };
        sum += match d.n {
            2 => run(o, &[a0], &[s0]),
            3 => run(o, &[a0], &[s0, f(2)]),
            _ => run(o, &[a0, f(3)], &[s0, f(2)]),
        };
    }
    sum
}

/// Cache-line stride of `prefetch_row`, in bytes (Apple cores have
/// 128-byte lines).
const PREFETCH_STRIDE: usize = if cfg!(target_arch = "aarch64") { 128 } else { 64 };

/// Bytes of a feature row `prefetch_row` touches: the first lines only.
/// The update reads each row front to back, so the hardware stream
/// prefetcher picks up the rest; issuing a prefetch for every line of every
/// row (up to 8 rows x 32 lines per eval) cost more in load slots than the
/// tail lines saved.
const PREFETCH_BYTES: usize = PF_LINES * PREFETCH_STRIDE;
/// Two on x86, where rows are read as one stream (`head::lane`): eight gained
/// nothing on Zen 5 and cost 0.7% on Broadwell.
const PF_LINES: usize = if cfg!(target_arch = "aarch64") { 8 } else { 2 };
const _: () = assert!(PREFETCH_BYTES <= H);

/// Whether the pieces' rows are requested when a position is evaluated, not when its move is made: a third of the
/// positions made are never evaluated, and finding the relations hides the loads, so eight lines of each row instead of
/// two. Not timed on Apple's CPUs, which are left as they were.
pub(crate) const ROWS_LATE: bool = crate::rel::ON && cfg!(target_arch = "x86_64");

/// Hint the CPU to start loading the feature row at `p`. No architectural effect.
#[inline(always)]
fn prefetch_row(p: *const u8) {
    for i in (0..PREFETCH_BYTES).step_by(PREFETCH_STRIDE) {
        let line = p.wrapping_add(i);
        // SAFETY: prefetches are hints that never fault or write memory.
        unsafe {
            #[cfg(target_arch = "aarch64")]
            std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) line, options(nostack, readonly, preserves_flags));
            #[cfg(target_arch = "x86_64")]
            std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(line as *const i8);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _ = line;
    }
}

/// Request the lines of a feature row that `prefetch_row` left out.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn prefetch_row_tail(p: *const u8, bytes: usize) {
    for i in (PREFETCH_BYTES..bytes).step_by(PREFETCH_STRIDE) {
        // SAFETY: a prefetch is a hint that never faults or writes memory.
        unsafe { std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p.wrapping_add(i) as *const i8) };
    }
}

/// Output weights of bucket `b` for the side to move's half (`us`) or the other.
#[inline(always)]
fn out_half(net: &Network, b: usize, us: bool) -> &head::OutW {
    &net.out_w[2 * b + !us as usize]
}

/// Output sum -> clamped centipawn score for output bucket `b`.
#[inline(always)]
fn finish(net: &Network, b: usize, sum: i64) -> i32 {
    let lin = ((sum / QA as i64) as f64 * net.out_scale[b]) as i64;
    let raw = (lin + net.out_b[b] as i64) * SCALE as i64 / (QA as i64 * QB as i64);
    raw.clamp(-EVAL_LIMIT as i64, EVAL_LIMIT as i64) as i32
}

#[inline(always)]
pub(crate) fn bucket(pieces: u32) -> usize {
    if BUCKETS == 1 {
        0
    } else {
        (pieces.saturating_sub(2) as usize * BUCKETS / 32).min(BUCKETS - 1)
    }
}

#[inline(never)]
#[cfg(test)]
pub(crate) fn evaluate_acc(net: &Network, acc: &Accumulator, stm: Color, pieces: u32) -> i32 {
    evaluate_acc_with(net, acc, stm, pieces, &[0; head::H1])
}

/// `lanes`: what the lanes add to the head's sums (`crate::lanes`).
#[inline(always)]
fn evaluate_acc_with(net: &Network, acc: &Accumulator, stm: Color, pieces: u32, lanes: &[i32; head::H1]) -> i32 {
    let (us, them) = match stm {
        Color::White => (&acc.v[0], &acc.v[1]),
        Color::Black => (&acc.v[1], &acc.v[0]),
    };
    let b = bucket(pieces);
    if HEAD {
        let sum = if head::SKIP { 0 } else { output_sum(net, b, us, them) };
        return finish_head(net, b, sum, acc, stm, lanes);
    }
    finish(net, b, output_sum(net, b, us, them))
}

/// `HEAD`: `finish` plus the deeper head on the accumulators (the one hook
/// into `src/nnue_head.rs`).
#[inline(always)]
fn finish_head(net: &Network, b: usize, sum: i64, acc: &Accumulator, stm: Color, lanes: &[i32; head::H1]) -> i32 {
    let (us, them) = match stm {
        Color::White => (&acc.v[0], &acc.v[1]),
        Color::Black => (&acc.v[1], &acc.v[0]),
    };
    let h = net.head.as_ref().expect("HEAD net without head").forward_with(b, us, them, lanes);
    head::finish(net.out_b[b], net.out_scale[b], sum, h, EVAL_LIMIT)
}

#[inline(always)]
fn output_sum(net: &Network, b: usize, us: &[i16; H], them: &[i16; H]) -> i64 {
    let (w_us, w_them) = (&out_half(net, b, true).w, &out_half(net, b, false).w);
    if net.small_out {
        simd::screlu_dot(us, w_us) + simd::screlu_dot(them, w_them)
    } else {
        simd::screlu_dot_wide(us, w_us) + simd::screlu_dot_wide(them, w_them)
    }
}

/// `out = src + Σ adds - Σ subs` (wrapping i16, so lane order is irrelevant).
#[inline(always)]
fn update(out: &mut [i16; H], src: &[i16; H], adds: &[&[i16; H]], subs: &[&[i16; H]]) {
    simd::update(out, src, adds, subs)
}

/// Update kernels for narrow feature rows (`FtRow::NARROW`, i.e.
/// `[i8; H]` or `I8x4`): `out = src + Σ adds - Σ subs` with every row
/// sign-extended to i16 (and the summed delta shifted left by 2 for
/// `I8x4`, exact in wrapping i16), so the results equal the i16 kernels'
/// bit for bit. The `delta*` helpers are shared with the fused head update
/// (`nnue_head.rs`).
pub(crate) mod ftp {
    use super::{FtRow, H};

    #[inline(always)]
    pub(crate) fn update<R: FtRow>(out: &mut [i16; H], src: &[i16; H], adds: &[&R], subs: &[&R]) {
        let o = out.as_mut_ptr();
        // SAFETY: both pointers cover H i16s.
        unsafe { run::<false, R>(o, o, src.as_ptr(), adds, subs) }
    }

    /// `out = out2 = ...`; `src` may alias either output.
    ///
    /// # Safety
    /// `out`, `out2` and `src` must each cover H i16s.
    #[inline(always)]
    pub(crate) unsafe fn update_dual<R: FtRow>(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&R], subs: &[&R]) {
        // SAFETY: per the caller.
        unsafe { run::<true, R>(out, out2, src, adds, subs) }
    }

    /// Narrow rows as `[i8; H]`s (for `R::NARROW` only).
    #[inline(always)]
    fn bytes<'a, 'b, R: FtRow>(r: &'b [&'a R]) -> &'b [&'a [i8; H]] {
        assert!(R::NARROW);
        // SAFETY: both narrow row types are (transparent) `[i8; H]`s.
        unsafe { std::mem::transmute::<&'b [&'a R], &'b [&'a [i8; H]]>(r) }
    }

    #[inline(always)]
    unsafe fn run<const DUAL: bool, R: FtRow>(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&R], subs: &[&R]) {
        // SAFETY (all arms): features checked; pointers per the callers.
        unsafe {
            #[cfg(target_arch = "x86_64")]
            {
                if R::PAIR != 0 {
                    let n = adds.len().max(subs.len());
                    if !is_x86_feature_detected!("avx2") || !(1..=4).contains(&n) {
                        return scalar::<DUAL, R>(out, out2, src, adds, subs);
                    }
                    // Rows without a partner are paired with zero weights.
                    let a: [&R; 4] = std::array::from_fn(|i| if i < adds.len() { adds[i] } else { R::zero_row() });
                    let s: [&R; 4] = std::array::from_fn(|i| if i < subs.len() { subs[i] } else { R::zero_row() });
                    match n {
                        1 => x86::pairs_run256::<DUAL, R, 1>(out, out2, src, &a, &s),
                        2 => x86::pairs_run256::<DUAL, R, 2>(out, out2, src, &a, &s),
                        3 => x86::pairs_run256::<DUAL, R, 3>(out, out2, src, &a, &s),
                        _ => x86::pairs_run256::<DUAL, R, 4>(out, out2, src, &a, &s),
                    }
                } else if super::avx512::enabled() {
                    x86::run512::<DUAL, R>(out, out2, src, adds, subs)
                } else if is_x86_feature_detected!("avx2") {
                    x86::run256::<DUAL, R>(out, out2, src, adds, subs)
                } else {
                    scalar::<DUAL, R>(out, out2, src, adds, subs)
                }
            }
            #[cfg(target_arch = "aarch64")]
            {
                use std::arch::aarch64::*;
                if R::PAIR != 0 {
                    // An x86 layout; never picked here (tests only).
                    return scalar::<DUAL, R>(out, out2, src, adds, subs);
                }
                let mut i = 0;
                while i < H {
                    let v = neon::delta16(adds, subs, i);
                    let v0 = vaddq_s16(vld1q_s16(src.add(i)), v[0]);
                    let v1 = vaddq_s16(vld1q_s16(src.add(i + 8)), v[1]);
                    vst1q_s16(out.add(i), v0);
                    vst1q_s16(out.add(i + 8), v1);
                    if DUAL {
                        vst1q_s16(out2.add(i), v0);
                        vst1q_s16(out2.add(i + 8), v1);
                    }
                    i += 16;
                }
            }
            #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
            {
                scalar::<DUAL, R>(out, out2, src, adds, subs)
            }
        }
    }

    /// Reference (and the fallback without SIMD kernels).
    #[allow(dead_code)]
    pub(crate) unsafe fn scalar<const DUAL: bool, R: FtRow>(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&R], subs: &[&R]) {
        for i in 0..H {
            let mut d = 0i16;
            for a in adds {
                d = d.wrapping_add(a.val(i));
            }
            for s in subs {
                d = d.wrapping_sub(s.val(i));
            }
            // SAFETY: per the caller.
            unsafe {
                let v = (*src.add(i)).wrapping_add(d);
                *out.add(i) = v;
                if DUAL {
                    *out2.add(i) = v;
                }
            }
        }
    }

    #[cfg(target_arch = "aarch64")]
    pub(crate) mod neon {
        use super::super::FtRow;
        use super::bytes;
        use std::arch::aarch64::*;

        /// `Σ adds - Σ subs` over lanes `o..o + 16` (`o % 16 == 0`), as two vectors.
        ///
        /// # Safety
        /// `o + 16 <= H`.
        #[inline(always)]
        pub(crate) unsafe fn delta16<R: FtRow>(adds: &[&R], subs: &[&R], o: usize) -> [int16x8_t; 2] {
            // SAFETY: in bounds per the caller; NEON is baseline.
            unsafe {
                let z = vdupq_n_s16(0);
                let (mut d0, mut d1) = (z, z);
                for r in bytes(adds) {
                    let b = vld1q_s8(r.as_ptr().add(o));
                    (d0, d1) = (vaddq_s16(d0, vmovl_s8(vget_low_s8(b))), vaddq_s16(d1, vmovl_high_s8(b)));
                }
                for r in bytes(subs) {
                    let b = vld1q_s8(r.as_ptr().add(o));
                    (d0, d1) = (vsubq_s16(d0, vmovl_s8(vget_low_s8(b))), vsubq_s16(d1, vmovl_high_s8(b)));
                }
                if R::SHL2 {
                    (d0, d1) = (vshlq_n_s16::<2>(d0), vshlq_n_s16::<2>(d1));
                }
                if R::LO2 {
                    // Low bits: lanes o..o+16 are group g of their 64-lane
                    // block. Fields are summed as bytes (|sum| <= 12), then
                    // widened once.
                    let (at, sh) = (16 * (o / 64), -2 * ((o % 64) / 16) as i8);
                    let (sh, m) = (vdupq_n_s8(sh), vdupq_n_u8(3));
                    let mut l = vdupq_n_s8(0);
                    for r in bytes(adds) {
                        let b = vld1q_u8((r.as_ptr() as *const u8).add(super::super::H + at));
                        l = vaddq_s8(l, vreinterpretq_s8_u8(vandq_u8(vshlq_u8(b, sh), m)));
                    }
                    for r in bytes(subs) {
                        let b = vld1q_u8((r.as_ptr() as *const u8).add(super::super::H + at));
                        l = vsubq_s8(l, vreinterpretq_s8_u8(vandq_u8(vshlq_u8(b, sh), m)));
                    }
                    (d0, d1) = (vaddw_s8(d0, vget_low_s8(l)), vaddw_high_s8(d1, l));
                }
                [d0, d1]
            }
        }
    }

    #[cfg(target_arch = "x86_64")]
    pub(crate) mod x86 {
        use super::super::{FtRow, H};
        use super::bytes;
        use std::arch::x86_64::*;

        /// `Σ adds - Σ subs` over lanes `o..o + 16` (`o % 16 == 0`).
        ///
        /// # Safety
        /// AVX2 (callers are `#[target_feature]` functions); `o + 16 <= H`.
        #[inline(always)]
        pub(crate) unsafe fn delta256<R: FtRow>(adds: &[&R], subs: &[&R], o: usize) -> __m256i {
            // SAFETY: per the caller.
            unsafe {
                let z = _mm256_setzero_si256();
                let mut d = z;
                for r in bytes(adds) {
                    d = _mm256_add_epi16(d, _mm256_cvtepi8_epi16(_mm_loadu_si128(r.as_ptr().add(o) as *const __m128i)));
                }
                for r in bytes(subs) {
                    d = _mm256_sub_epi16(d, _mm256_cvtepi8_epi16(_mm_loadu_si128(r.as_ptr().add(o) as *const __m128i)));
                }
                if R::SHL2 {
                    d = _mm256_slli_epi16::<2>(d);
                }
                if R::LO2 {
                    // Low bits: lanes o..o+16 are group g of their 64-lane
                    // block. Fields are summed as bytes (|sum| <= 12), then
                    // widened once.
                    let (at, sh) = (16 * (o / 64), _mm_cvtsi32_si128(2 * ((o % 64) / 16) as i32));
                    let m = _mm_set1_epi8(3);
                    let mut l = _mm_setzero_si128();
                    for r in bytes(adds) {
                        let b = _mm_loadu_si128((r.as_ptr() as *const u8).add(H + at) as *const __m128i);
                        l = _mm_add_epi8(l, _mm_and_si128(_mm_srl_epi64(b, sh), m));
                    }
                    for r in bytes(subs) {
                        let b = _mm_loadu_si128((r.as_ptr() as *const u8).add(H + at) as *const __m128i);
                        l = _mm_sub_epi8(l, _mm_and_si128(_mm_srl_epi64(b, sh), m));
                    }
                    d = _mm256_add_epi16(d, _mm256_cvtepi8_epi16(l));
                }
                d
            }
        }

        /// `Σ adds - Σ subs` over lanes `o..o + 32` (`o % 32 == 0`).
        ///
        /// # Safety
        /// AVX-512F/BW (callers are `#[target_feature]` functions); `o + 32 <= H`.
        #[inline(always)]
        pub(crate) unsafe fn delta512<R: FtRow>(adds: &[&R], subs: &[&R], o: usize) -> __m512i {
            // SAFETY: per the caller.
            unsafe {
                let z = _mm512_setzero_si512();
                let mut d = z;
                for r in bytes(adds) {
                    d = _mm512_add_epi16(d, _mm512_cvtepi8_epi16(_mm256_loadu_si256(r.as_ptr().add(o) as *const __m256i)));
                }
                for r in bytes(subs) {
                    d = _mm512_sub_epi16(d, _mm512_cvtepi8_epi16(_mm256_loadu_si256(r.as_ptr().add(o) as *const __m256i)));
                }
                if R::SHL2 {
                    d = _mm512_slli_epi16::<2>(d);
                }
                if R::LO2 {
                    // Low bits: lanes o..o+32 are groups g, g+1 of their
                    // 64-lane block (one 16-byte load, shifted per half).
                    // Fields are summed as bytes, then widened once.
                    let at = 16 * (o / 64);
                    let g = 2 * ((o % 64) / 16) as i64;
                    let sh = _mm256_set_epi64x(g + 2, g + 2, g, g);
                    let m = _mm256_set1_epi8(3);
                    let mut l = _mm256_setzero_si256();
                    for r in bytes(adds) {
                        let b = _mm256_broadcastsi128_si256(_mm_loadu_si128((r.as_ptr() as *const u8).add(H + at) as *const __m128i));
                        l = _mm256_add_epi8(l, _mm256_and_si256(_mm256_srlv_epi64(b, sh), m));
                    }
                    for r in bytes(subs) {
                        let b = _mm256_broadcastsi128_si256(_mm_loadu_si128((r.as_ptr() as *const u8).add(H + at) as *const __m128i));
                        l = _mm256_sub_epi8(l, _mm256_and_si256(_mm256_srlv_epi64(b, sh), m));
                    }
                    d = _mm512_add_epi16(d, _mm512_cvtepi8_epi16(l));
                }
                d
            }
        }

        /// `Σ adds - Σ subs` over lanes `o..o + 32` (`o % 32 == 0`) of paired
        /// rows (`I8x4Pair<32>`), as the vectors of lanes 0..16 and 16..32.
        ///
        /// # Safety
        /// AVX2 (callers are `#[target_feature]` functions); `o + 32 <= H`.
        #[inline(always)]
        pub(crate) unsafe fn pairs256<R: FtRow>(adds: &[&R], subs: &[&R], o: usize) -> [__m256i; 2] {
            debug_assert!(R::PAIR == 32);
            // SAFETY: per the caller; the rows are H bytes.
            unsafe {
                let none = _mm256_set1_epi8(-128);
                let k = _mm256_set1_epi16(i16::from_le_bytes([4, -4i8 as u8]));
                let mut d = [_mm256_setzero_si256(); 2];
                for p in 0..adds.len().max(subs.len()) {
                    let a = if p < adds.len() { _mm256_loadu_si256((adds[p] as *const R as *const u8).add(o) as *const __m256i) } else { none };
                    let s = if p < subs.len() { _mm256_loadu_si256((subs[p] as *const R as *const u8).add(o) as *const __m256i) } else { none };
                    d[0] = _mm256_add_epi16(d[0], _mm256_maddubs_epi16(_mm256_unpacklo_epi8(a, s), k));
                    d[1] = _mm256_add_epi16(d[1], _mm256_maddubs_epi16(_mm256_unpackhi_epi8(a, s), k));
                }
                d
            }
        }

        /// `run256` for the first `P` (add, sub) pairs of paired rows.
        ///
        /// # Safety
        /// AVX2; pointers cover H i16s; `R::PAIR == 32`.
        #[target_feature(enable = "avx2")]
        pub(crate) unsafe fn pairs_run256<const DUAL: bool, R: FtRow, const P: usize>(
            out: *mut i16,
            out2: *mut i16,
            src: *const i16,
            adds: &[&R; 4],
            subs: &[&R; 4],
        ) {
            // SAFETY: offsets i + 32 <= H.
            unsafe {
                for i in (0..H).step_by(32) {
                    let d = pairs256(&adds[..P], &subs[..P], i);
                    for (q, d) in d.into_iter().enumerate() {
                        let o = i + 16 * q;
                        let v = _mm256_add_epi16(_mm256_loadu_si256(src.add(o) as *const __m256i), d);
                        _mm256_storeu_si256(out.add(o) as *mut __m256i, v);
                        if DUAL {
                            _mm256_storeu_si256(out2.add(o) as *mut __m256i, v);
                        }
                    }
                }
            }
        }

        /// # Safety
        /// AVX2; pointers cover H i16s.
        #[target_feature(enable = "avx2")]
        pub(crate) unsafe fn run256<const DUAL: bool, R: FtRow>(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&R], subs: &[&R]) {
            // SAFETY: offsets i + 16 <= H.
            unsafe {
                let mut i = 0;
                while i < H {
                    let v = _mm256_add_epi16(_mm256_loadu_si256(src.add(i) as *const __m256i), delta256(adds, subs, i));
                    _mm256_storeu_si256(out.add(i) as *mut __m256i, v);
                    if DUAL {
                        _mm256_storeu_si256(out2.add(i) as *mut __m256i, v);
                    }
                    i += 16;
                }
            }
        }

        /// # Safety
        /// AVX-512F/BW; pointers cover H i16s.
        #[target_feature(enable = "avx2,avx512f,avx512bw")]
        pub(crate) unsafe fn run512<const DUAL: bool, R: FtRow>(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&R], subs: &[&R]) {
            // SAFETY: offsets i + 32 <= H.
            unsafe {
                let mut i = 0;
                while i < H {
                    let v = _mm512_add_epi16(_mm512_loadu_si512(src.add(i) as *const __m512i), delta512(adds, subs, i));
                    _mm512_storeu_si512(out.add(i) as *mut __m512i, v);
                    if DUAL {
                        _mm512_storeu_si512(out2.add(i) as *mut __m512i, v);
                    }
                    i += 32;
                }
            }
        }
    }
}

pub(crate) mod scalar {
    use super::{H, QA};

    // Reference for the SIMD kernels; the live path on non-SIMD targets.
    #[allow(dead_code)]
    pub(crate) fn update(out: &mut [i16; H], src: &[i16; H], adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        for i in 0..H {
            let mut v = src[i];
            for a in adds {
                v = v.wrapping_add(a[i]);
            }
            for s in subs {
                v = v.wrapping_sub(s[i]);
            }
            out[i] = v;
        }
    }

    /// Exact for any i16 weights.
    pub(crate) fn screlu_dot_wide(acc: &[i16; H], w: &[i16; H]) -> i64 {
        let mut sum = 0i64;
        for i in 0..H {
            let c = (acc[i] as i32).clamp(0, QA) as i64;
            sum += c * c * w[i] as i64;
        }
        sum
    }

    /// `out = out2 = src + Σ adds - Σ subs`; `src` may alias either output.
    ///
    /// # Safety
    /// `out`, `out2` and `src` must each cover H i16s.
    #[allow(dead_code)]
    pub(crate) unsafe fn update_dual(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        for i in 0..H {
            let mut v = *src.add(i);
            for a in adds {
                v = v.wrapping_add(a[i]);
            }
            for s in subs {
                v = v.wrapping_sub(s[i]);
            }
            *out.add(i) = v;
            *out2.add(i) = v;
        }
    }

    /// `update` followed by `screlu_dot(out, w)`; requires |w| <= 127.
    #[allow(dead_code)]
    pub(crate) fn update_dot(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        update(out, src, adds, subs);
        screlu_dot(out, w)
    }

    /// Requires |w| <= 127 (see `Network::small_out`): each product fits i32.
    #[allow(dead_code)]
    pub(crate) fn screlu_dot(acc: &[i16; H], w: &[i16; H]) -> i64 {
        let mut sum = 0i64;
        for i in 0..H {
            let c = (acc[i] as i32).clamp(0, QA);
            sum += (c * w[i] as i32 * c) as i64;
        }
        sum
    }
}

#[cfg(target_arch = "aarch64")]
pub(crate) mod simd {
    use super::{H, QA};
    use std::arch::aarch64::*;
    pub(crate) use super::scalar::screlu_dot_wide;

    // The kernels move 32 lanes (64 bytes) per step with the multi-register
    // ld1/st1 forms: fewer load/store instructions than one q register at a
    // time, measured ~8% faster on the update kernel alone (M3).
    const _: () = assert!(H % 32 == 0);

    #[inline(always)]
    unsafe fn ld4(p: *const i16) -> [int16x8_t; 4] {
        let v = vld1q_s16_x4(p);
        [v.0, v.1, v.2, v.3]
    }

    #[inline(always)]
    unsafe fn st4(p: *mut i16, v: [int16x8_t; 4]) {
        vst1q_s16_x4(p, int16x8x4_t(v[0], v[1], v[2], v[3]))
    }

    /// `src[i..i+32] + Σ adds - Σ subs` as four vectors.
    #[inline(always)]
    unsafe fn delta4(src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]], i: usize) -> [int16x8_t; 4] {
        let mut v = ld4(src.add(i));
        for a in adds {
            let x = ld4(a.as_ptr().add(i));
            for j in 0..4 {
                v[j] = vaddq_s16(v[j], x[j]);
            }
        }
        for s in subs {
            let x = ld4(s.as_ptr().add(i));
            for j in 0..4 {
                v[j] = vsubq_s16(v[j], x[j]);
            }
        }
        v
    }

    #[inline(always)]
    pub(crate) fn update(out: &mut [i16; H], src: &[i16; H], adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        // SAFETY: NEON is baseline on aarch64; all pointers cover H i16s and
        // the loop reads/writes 32 lanes at offsets i with i + 32 <= H.
        unsafe {
            let mut i = 0;
            while i < H {
                st4(out.as_mut_ptr().add(i), delta4(src.as_ptr(), adds, subs, i));
                i += 32;
            }
        }
    }

    /// `out = out2 = src + Σ adds - Σ subs`; `src` may alias either output.
    ///
    /// # Safety
    /// `out`, `out2` and `src` must each cover H i16s.
    #[inline(always)]
    pub(crate) unsafe fn update_dual(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        let mut i = 0;
        while i < H {
            let v = delta4(src, adds, subs, i);
            st4(out.add(i), v);
            st4(out2.add(i), v);
            i += 32;
        }
    }

    /// `update` and `screlu_dot(out, w)` in one pass (|w| <= 127): the
    /// output arithmetic overlaps the update's loads and stores.
    #[inline(always)]
    pub(crate) fn update_dot(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        // SAFETY: as in `update` and `screlu_dot`.
        unsafe {
            let zero = vdupq_n_s16(0);
            let qa = vdupq_n_s16(QA as i16);
            let mut s = [vdupq_n_s32(0); 8];
            let mut i = 0;
            while i < H {
                let v = delta4(src.as_ptr(), adds, subs, i);
                st4(out.as_mut_ptr().add(i), v);
                let wv = ld4(w.as_ptr().add(i));
                for j in 0..4 {
                    let c = vminq_s16(vmaxq_s16(v[j], zero), qa);
                    let cw = vmulq_s16(c, wv[j]);
                    s[2 * j] = vmlal_s16(s[2 * j], vget_low_s16(cw), vget_low_s16(c));
                    s[2 * j + 1] = vmlal_high_s16(s[2 * j + 1], cw, c);
                }
                i += 32;
            }
            s.iter().map(|&x| vaddlvq_s32(x)).sum()
        }
    }

    #[inline(always)]
    pub(crate) fn screlu_dot(acc: &[i16; H], w: &[i16; H]) -> i64 {
        // SAFETY: as above. c in [0,255], |w| <= 127 so c*w fits i16; each
        // i32 lane sums H/32 products of at most 255^2*127 (exact for H <= 8192)
        // and the lanes are reduced in i64. Eight independent accumulators
        // keep the multiply-accumulate chains from bounding throughput.
        const { assert!(H % 32 == 0) };
        unsafe {
            let zero = vdupq_n_s16(0);
            let qa = vdupq_n_s16(QA as i16);
            let mut s = [vdupq_n_s32(0); 8];
            let mut i = 0;
            while i < H {
                for j in 0..4 {
                    let c = vminq_s16(vmaxq_s16(vld1q_s16(acc.as_ptr().add(i + 8 * j)), zero), qa);
                    let cw = vmulq_s16(c, vld1q_s16(w.as_ptr().add(i + 8 * j)));
                    s[2 * j] = vmlal_s16(s[2 * j], vget_low_s16(cw), vget_low_s16(c));
                    s[2 * j + 1] = vmlal_high_s16(s[2 * j + 1], cw, c);
                }
                i += 32;
            }
            s.iter().map(|&x| vaddlvq_s32(x)).sum()
        }
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
pub(crate) mod simd {
    use super::{H, QA};
    use std::arch::x86_64::*;

    #[inline(always)]
    pub(crate) fn update(out: &mut [i16; H], src: &[i16; H], adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::update(out, src, adds, subs) };
        }
        // SAFETY: AVX2 is enabled at compile time (cfg); unaligned 256-bit
        // loads/stores at offsets < H.
        unsafe {
            let mut i = 0;
            while i < H {
                let mut v = _mm256_loadu_si256(src.as_ptr().add(i) as *const __m256i);
                for a in adds {
                    v = _mm256_add_epi16(v, _mm256_loadu_si256(a.as_ptr().add(i) as *const __m256i));
                }
                for s in subs {
                    v = _mm256_sub_epi16(v, _mm256_loadu_si256(s.as_ptr().add(i) as *const __m256i));
                }
                _mm256_storeu_si256(out.as_mut_ptr().add(i) as *mut __m256i, v);
                i += 16;
            }
        }
    }

    /// `out = out2 = src + Σ adds - Σ subs`; `src` may alias either output.
    ///
    /// # Safety
    /// `out`, `out2` and `src` must each cover H i16s.
    #[inline(always)]
    pub(crate) unsafe fn update_dual(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::update_dual(out, out2, src, adds, subs) };
        }
        super::avx2_kernels::update_dual(out, out2, src, adds, subs)
    }

    /// `update` and `screlu_dot(out, w)` in one pass (|w| <= 127).
    #[inline(always)]
    pub(crate) fn update_dot(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::update_dot(out, src, adds, subs, w) };
        }
        // SAFETY: AVX2 is enabled at compile time (cfg).
        unsafe { super::avx2_kernels::update_dot(out, src, adds, subs, w) }
    }

    #[inline(always)]
    pub(crate) fn screlu_dot(acc: &[i16; H], w: &[i16; H]) -> i64 {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::screlu_dot(acc, w) };
        }
        // SAFETY: as above. c*w fits i16 (|w| <= 127), madd(c*w, c) sums two
        // exact i32 products; total bounded by `Network::small_out`.
        unsafe {
            let zero = _mm256_setzero_si256();
            let qa = _mm256_set1_epi16(QA as i16);
            let mut sum = _mm256_setzero_si256();
            let mut i = 0;
            while i < H {
                let a = _mm256_loadu_si256(acc.as_ptr().add(i) as *const __m256i);
                let c = _mm256_min_epi16(_mm256_max_epi16(a, zero), qa);
                let wv = _mm256_loadu_si256(w.as_ptr().add(i) as *const __m256i);
                let cw = _mm256_mullo_epi16(c, wv);
                sum = _mm256_add_epi32(sum, _mm256_madd_epi16(cw, c));
                i += 16;
            }
            // Each i32 lane holds H/8 products (exact for H <= 2048); reduce in i64.
            let mut lanes = [0i32; 8];
            _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, sum);
            lanes.iter().map(|&x| x as i64).sum()
        }
    }

    /// Exact i64 screlu dot for any i16 weights (the `!small_out` path).
    /// c^2 <= 65025 and |w| <= 32767, so each 32-bit product fits signed
    /// i32; it is widened to i64 by `_mm256_mul_epi32` before accumulating.
    #[inline(always)]
    pub(crate) fn screlu_dot_wide(acc: &[i16; H], w: &[i16; H]) -> i64 {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::screlu_dot_wide(acc, w) };
        }
        // SAFETY: AVX2 is enabled at compile time (cfg); unaligned loads at
        // offsets < H, and the accumulator is 4 i64 lanes.
        unsafe {
            let zero = _mm256_setzero_si256();
            let qa = _mm256_set1_epi16(QA as i16);
            let mut sum = _mm256_setzero_si256();
            let mut i = 0;
            while i < H {
                let a = _mm256_loadu_si256(acc.as_ptr().add(i) as *const __m256i);
                let c16 = _mm256_min_epi16(_mm256_max_epi16(a, zero), qa);
                let w16 = _mm256_loadu_si256(w.as_ptr().add(i) as *const __m256i);
                let c_lo = _mm256_cvtepi16_epi32(_mm256_castsi256_si128(c16));
                let c_hi = _mm256_cvtepi16_epi32(_mm256_extracti128_si256(c16, 1));
                let w_lo = _mm256_cvtepi16_epi32(_mm256_castsi256_si128(w16));
                let w_hi = _mm256_cvtepi16_epi32(_mm256_extracti128_si256(w16, 1));
                let cc_lo = _mm256_mullo_epi32(c_lo, c_lo);
                let cc_hi = _mm256_mullo_epi32(c_hi, c_hi);
                // Even/odd 32-bit lanes -> 64-bit products, two vectors each.
                let p_lo = _mm256_add_epi64(
                    _mm256_mul_epi32(cc_lo, w_lo),
                    _mm256_mul_epi32(_mm256_srli_epi64(cc_lo, 32), _mm256_srli_epi64(w_lo, 32)),
                );
                let p_hi = _mm256_add_epi64(
                    _mm256_mul_epi32(cc_hi, w_hi),
                    _mm256_mul_epi32(_mm256_srli_epi64(cc_hi, 32), _mm256_srli_epi64(w_hi, 32)),
                );
                sum = _mm256_add_epi64(sum, _mm256_add_epi64(p_lo, p_hi));
                i += 16;
            }
            let lo = _mm256_castsi256_si128(sum);
            let hi = _mm256_extracti128_si256(sum, 1);
            let s = _mm_add_epi64(lo, hi);
            let s = _mm_add_epi64(s, _mm_unpackhi_epi64(s, s));
            _mm_cvtsi128_si64(s)
        }
    }
}

/// AVX-512 (F + BW) kernels, chosen at runtime on top of either x86-64
/// `simd` module (CI builds x86-64-v3, which has no AVX-512). Same integer
/// arithmetic as the AVX2/scalar kernels, so results are bit-identical:
/// wrapping i16 adds/subs, exact i32 products and an i64 final reduction.
/// `RUSTDUCK_NO_AVX512=1` (read once) forces the AVX2 path, for A/B checks
/// on the same machine. The (adds, subs) counts of the incremental update
/// are dispatched to fixed-size instances so the row loops unroll.
#[cfg(target_arch = "x86_64")]
pub(crate) mod avx512 {
    use super::{H, QA};
    use std::arch::x86_64::*;
    use std::sync::OnceLock;

    const _: () = assert!(H % 64 == 0);

    /// AVX-512F and AVX-512BW both present (and not disabled by env var).
    #[inline]
    pub(crate) fn enabled() -> bool {
        static HAVE: OnceLock<bool> = OnceLock::new();
        *HAVE.get_or_init(|| {
            let off = crate::env_var("NO_AVX512").is_ok_and(|v| !v.is_empty() && v != "0");
            !off && supported()
        })
    }

    pub(crate) fn supported() -> bool {
        is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512bw")
    }

    #[inline(always)]
    unsafe fn delta<const NA: usize, const NS: usize>(v: __m512i, adds: &[&[i16; H]], subs: &[&[i16; H]], i: usize) -> __m512i {
        let mut v = v;
        for a in &adds[..NA] {
            v = _mm512_add_epi16(v, _mm512_loadu_si512(a.as_ptr().add(i) as *const __m512i));
        }
        for s in &subs[..NS] {
            v = _mm512_sub_epi16(v, _mm512_loadu_si512(s.as_ptr().add(i) as *const __m512i));
        }
        v
    }

    #[inline(always)]
    unsafe fn delta_dyn(v: __m512i, adds: &[&[i16; H]], subs: &[&[i16; H]], i: usize) -> __m512i {
        let mut v = v;
        for a in adds {
            v = _mm512_add_epi16(v, _mm512_loadu_si512(a.as_ptr().add(i) as *const __m512i));
        }
        for s in subs {
            v = _mm512_sub_epi16(v, _mm512_loadu_si512(s.as_ptr().add(i) as *const __m512i));
        }
        v
    }

    #[inline(always)]
    unsafe fn update_n<const NA: usize, const NS: usize>(out: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        let mut i = 0;
        while i < H {
            let v = delta::<NA, NS>(_mm512_loadu_si512(src.add(i) as *const __m512i), adds, subs, i);
            _mm512_storeu_si512(out.add(i) as *mut __m512i, v);
            i += 32;
        }
    }

    /// # Safety
    /// The CPU must support AVX-512F and AVX-512BW.
    #[target_feature(enable = "avx512f,avx512bw")]
    pub(crate) unsafe fn update(out: &mut [i16; H], src: &[i16; H], adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        let (o, sp) = (out.as_mut_ptr(), src.as_ptr());
        match (adds.len(), subs.len()) {
            (1, 1) => update_n::<1, 1>(o, sp, adds, subs),
            (1, 2) => update_n::<1, 2>(o, sp, adds, subs),
            (2, 2) => update_n::<2, 2>(o, sp, adds, subs),
            _ => {
                let mut i = 0;
                while i < H {
                    let v = delta_dyn(_mm512_loadu_si512(sp.add(i) as *const __m512i), adds, subs, i);
                    _mm512_storeu_si512(o.add(i) as *mut __m512i, v);
                    i += 32;
                }
            }
        }
    }

    /// `out = out2 = src + Σ adds - Σ subs`; `src` may alias either output.
    /// # Safety
    /// The CPU must support AVX-512F and AVX-512BW; all pointers cover H i16s.
    #[target_feature(enable = "avx512f,avx512bw")]
    pub(crate) unsafe fn update_dual(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        let mut i = 0;
        while i < H {
            let v = delta_dyn(_mm512_loadu_si512(src.add(i) as *const __m512i), adds, subs, i);
            _mm512_storeu_si512(out.add(i) as *mut __m512i, v);
            _mm512_storeu_si512(out2.add(i) as *mut __m512i, v);
            i += 32;
        }
    }

    #[inline(always)]
    unsafe fn update_dot_n<const NA: usize, const NS: usize>(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        // c in [0,255], |w| <= 127 so c*w fits i16; madd(c*w, c) sums two
        // exact i32 products. Each i32 lane collects 2*H/64 products of at
        // most 255^2*127 (exact for H <= 8192); reduced in i64.
        let zero = _mm512_setzero_si512();
        let qa = _mm512_set1_epi16(QA as i16);
        let mut s = [_mm512_setzero_si512(); 2];
        let mut i = 0;
        while i < H {
            for j in 0..2 {
                let o = i + 32 * j;
                let v = _mm512_loadu_si512(src.as_ptr().add(o) as *const __m512i);
                let v = if NA == 0 && NS == 0 { delta_dyn(v, adds, subs, o) } else { delta::<NA, NS>(v, adds, subs, o) };
                _mm512_storeu_si512(out.as_mut_ptr().add(o) as *mut __m512i, v);
                let c = _mm512_min_epi16(_mm512_max_epi16(v, zero), qa);
                let wv = _mm512_loadu_si512(w.as_ptr().add(o) as *const __m512i);
                s[j] = _mm512_add_epi32(s[j], _mm512_madd_epi16(_mm512_mullo_epi16(c, wv), c));
            }
            i += 64;
        }
        reduce2(s[0], s[1])
    }

    /// `update` then `screlu_dot(out, w)` in one pass; |w| <= 127.
    /// # Safety
    /// The CPU must support AVX-512F and AVX-512BW.
    #[target_feature(enable = "avx512f,avx512bw")]
    pub(crate) unsafe fn update_dot(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        match (adds.len(), subs.len()) {
            (1, 1) => update_dot_n::<1, 1>(out, src, adds, subs, w),
            (1, 2) => update_dot_n::<1, 2>(out, src, adds, subs, w),
            (2, 2) => update_dot_n::<2, 2>(out, src, adds, subs, w),
            _ => update_dot_n::<0, 0>(out, src, adds, subs, w),
        }
    }

    #[inline(always)]
    unsafe fn reduce2(a: __m512i, b: __m512i) -> i64 {
        let wide = |v: __m512i| {
            _mm512_add_epi64(
                _mm512_cvtepi32_epi64(_mm512_castsi512_si256(v)),
                _mm512_cvtepi32_epi64(_mm512_extracti64x4_epi64::<1>(v)),
            )
        };
        _mm512_reduce_add_epi64(_mm512_add_epi64(wide(a), wide(b)))
    }

    /// Requires |w| <= 127 (see `Network::small_out`).
    /// # Safety
    /// The CPU must support AVX-512F and AVX-512BW.
    #[target_feature(enable = "avx512f,avx512bw")]
    pub(crate) unsafe fn screlu_dot(acc: &[i16; H], w: &[i16; H]) -> i64 {
        // Bounds as in `update_dot_n`.
        let zero = _mm512_setzero_si512();
        let qa = _mm512_set1_epi16(QA as i16);
        let mut s0 = _mm512_setzero_si512();
        let mut s1 = _mm512_setzero_si512();
        let mut i = 0;
        while i < H {
            let a0 = _mm512_loadu_si512(acc.as_ptr().add(i) as *const __m512i);
            let a1 = _mm512_loadu_si512(acc.as_ptr().add(i + 32) as *const __m512i);
            let c0 = _mm512_min_epi16(_mm512_max_epi16(a0, zero), qa);
            let c1 = _mm512_min_epi16(_mm512_max_epi16(a1, zero), qa);
            let w0 = _mm512_loadu_si512(w.as_ptr().add(i) as *const __m512i);
            let w1 = _mm512_loadu_si512(w.as_ptr().add(i + 32) as *const __m512i);
            s0 = _mm512_add_epi32(s0, _mm512_madd_epi16(_mm512_mullo_epi16(c0, w0), c0));
            s1 = _mm512_add_epi32(s1, _mm512_madd_epi16(_mm512_mullo_epi16(c1, w1), c1));
            i += 64;
        }
        reduce2(s0, s1)
    }

    /// Exact i64 screlu dot for any i16 weights (the `!small_out` path).
    /// # Safety
    /// The CPU must support AVX-512F and AVX-512BW.
    #[target_feature(enable = "avx512f,avx512bw")]
    pub(crate) unsafe fn screlu_dot_wide(acc: &[i16; H], w: &[i16; H]) -> i64 {
        // c^2 <= 65025 and |w| <= 32767: each product fits signed i32 before
        // being widened to i64 by `_mm512_mul_epi32` (even lanes; odd via shift).
        let zero = _mm512_setzero_si512();
        let qa = _mm512_set1_epi16(QA as i16);
        let mut sum = _mm512_setzero_si512();
        let mut i = 0;
        while i < H {
            let a = _mm512_loadu_si512(acc.as_ptr().add(i) as *const __m512i);
            let c16 = _mm512_min_epi16(_mm512_max_epi16(a, zero), qa);
            let w16 = _mm512_loadu_si512(w.as_ptr().add(i) as *const __m512i);
            let c_lo = _mm512_cvtepi16_epi32(_mm512_castsi512_si256(c16));
            let c_hi = _mm512_cvtepi16_epi32(_mm512_extracti64x4_epi64::<1>(c16));
            let w_lo = _mm512_cvtepi16_epi32(_mm512_castsi512_si256(w16));
            let w_hi = _mm512_cvtepi16_epi32(_mm512_extracti64x4_epi64::<1>(w16));
            let cc_lo = _mm512_mullo_epi32(c_lo, c_lo);
            let cc_hi = _mm512_mullo_epi32(c_hi, c_hi);
            let p_lo = _mm512_add_epi64(
                _mm512_mul_epi32(cc_lo, w_lo),
                _mm512_mul_epi32(_mm512_srli_epi64::<32>(cc_lo), _mm512_srli_epi64::<32>(w_lo)),
            );
            let p_hi = _mm512_add_epi64(
                _mm512_mul_epi32(cc_hi, w_hi),
                _mm512_mul_epi32(_mm512_srli_epi64::<32>(cc_hi), _mm512_srli_epi64::<32>(w_hi)),
            );
            sum = _mm512_add_epi64(sum, _mm512_add_epi64(p_lo, p_hi));
            i += 32;
        }
        _mm512_reduce_add_epi64(sum)
    }
}

/// Which NNUE kernel set this process uses (for logs / CI).
pub(crate) fn simd_name() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        if avx512::enabled() {
            "avx512"
        } else if is_x86_feature_detected!("avx2") {
            "avx2"
        } else {
            "scalar"
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        "neon"
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        "scalar"
    }
}

/// AVX2 kernels shared by the compile-time and the runtime-detected x86 paths.
#[cfg(target_arch = "x86_64")]
mod avx2_kernels {
    use super::{H, QA};
    use std::arch::x86_64::*;

    /// `out = out2 = src + Σ adds - Σ subs`; `src` may alias either output.
    ///
    /// # Safety
    /// The CPU must support AVX2; `out`, `out2` and `src` must each cover H i16s.
    #[inline(always)]
    pub(super) unsafe fn update_dual(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        let mut i = 0;
        while i < H {
            let mut v = _mm256_loadu_si256(src.add(i) as *const __m256i);
            for a in adds {
                v = _mm256_add_epi16(v, _mm256_loadu_si256(a.as_ptr().add(i) as *const __m256i));
            }
            for s in subs {
                v = _mm256_sub_epi16(v, _mm256_loadu_si256(s.as_ptr().add(i) as *const __m256i));
            }
            _mm256_storeu_si256(out.add(i) as *mut __m256i, v);
            _mm256_storeu_si256(out2.add(i) as *mut __m256i, v);
            i += 16;
        }
    }

    /// `update` then `screlu_dot(out, w)` in one pass; |w| <= 127.
    ///
    /// # Safety
    /// The CPU must support AVX2.
    #[inline(always)]
    pub(super) unsafe fn update_dot(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        const { assert!(H % 32 == 0) };
        let zero = _mm256_setzero_si256();
        let qa = _mm256_set1_epi16(QA as i16);
        let mut sum = [_mm256_setzero_si256(); 2];
        let mut i = 0;
        while i < H {
            for j in 0..2 {
                let o = i + 16 * j;
                let mut v = _mm256_loadu_si256(src.as_ptr().add(o) as *const __m256i);
                for a in adds {
                    v = _mm256_add_epi16(v, _mm256_loadu_si256(a.as_ptr().add(o) as *const __m256i));
                }
                for s in subs {
                    v = _mm256_sub_epi16(v, _mm256_loadu_si256(s.as_ptr().add(o) as *const __m256i));
                }
                _mm256_storeu_si256(out.as_mut_ptr().add(o) as *mut __m256i, v);
                let c = _mm256_min_epi16(_mm256_max_epi16(v, zero), qa);
                let wv = _mm256_loadu_si256(w.as_ptr().add(o) as *const __m256i);
                let cw = _mm256_mullo_epi16(c, wv);
                sum[j] = _mm256_add_epi32(sum[j], _mm256_madd_epi16(cw, c));
            }
            i += 32;
        }
        // Each i32 lane holds H/16 products (exact for H <= 4096); reduce in i64.
        let mut lanes = [0i32; 16];
        _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, sum[0]);
        _mm256_storeu_si256(lanes.as_mut_ptr().add(8) as *mut __m256i, sum[1]);
        lanes.iter().map(|&x| x as i64).sum()
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
pub(crate) mod simd {
    pub(crate) use super::scalar::{screlu_dot, screlu_dot_wide, update, update_dot, update_dual};
}

/// x86-64 builds without AVX2 enabled at compile time (the default
/// `cargo build`): detect AVX2 once and use the same kernels at runtime,
/// falling back to scalar on pre-Haswell CPUs.
#[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
pub(crate) mod simd {
    use super::{H, QA};
    use std::arch::x86_64::*;
    use std::sync::OnceLock;

    #[inline]
    fn avx2() -> bool {
        static HAVE: OnceLock<bool> = OnceLock::new();
        *HAVE.get_or_init(|| is_x86_feature_detected!("avx2"))
    }

    #[target_feature(enable = "avx2")]
    unsafe fn update_avx2(out: &mut [i16; H], src: &[i16; H], adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        let mut i = 0;
        while i < H {
            let mut v = _mm256_loadu_si256(src.as_ptr().add(i) as *const __m256i);
            for a in adds {
                v = _mm256_add_epi16(v, _mm256_loadu_si256(a.as_ptr().add(i) as *const __m256i));
            }
            for s in subs {
                v = _mm256_sub_epi16(v, _mm256_loadu_si256(s.as_ptr().add(i) as *const __m256i));
            }
            _mm256_storeu_si256(out.as_mut_ptr().add(i) as *mut __m256i, v);
            i += 16;
        }
    }

    #[inline(always)]
    pub(crate) fn update(out: &mut [i16; H], src: &[i16; H], adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::update(out, src, adds, subs) };
        }
        if avx2() {
            // SAFETY: the feature was detected above and all slices cover H i16s.
            unsafe { update_avx2(out, src, adds, subs) }
        } else {
            super::scalar::update(out, src, adds, subs)
        }
    }

    #[inline(always)]
    pub(crate) fn update_dot(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::update_dot(out, src, adds, subs, w) };
        }
        if avx2() {
            // SAFETY: detected above; |w| <= 127 bound as in the scalar path.
            unsafe { update_dot_avx2(out, src, adds, subs, w) }
        } else {
            super::scalar::update_dot(out, src, adds, subs, w)
        }
    }

    /// # Safety
    /// `out`, `out2` and `src` must each cover H i16s.
    #[inline(always)]
    pub(crate) unsafe fn update_dual(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::update_dual(out, out2, src, adds, subs) };
        }
        if avx2() {
            update_dual_avx2(out, out2, src, adds, subs)
        } else {
            super::scalar::update_dual(out, out2, src, adds, subs)
        }
    }

    #[target_feature(enable = "avx2")]
    unsafe fn update_dual_avx2(out: *mut i16, out2: *mut i16, src: *const i16, adds: &[&[i16; H]], subs: &[&[i16; H]]) {
        super::avx2_kernels::update_dual(out, out2, src, adds, subs)
    }

    #[target_feature(enable = "avx2")]
    unsafe fn update_dot_avx2(
        out: &mut [i16; H],
        src: &[i16; H],
        adds: &[&[i16; H]],
        subs: &[&[i16; H]],
        w: &[i16; H],
    ) -> i64 {
        super::avx2_kernels::update_dot(out, src, adds, subs, w)
    }

    #[target_feature(enable = "avx2")]
    unsafe fn screlu_dot_avx2(acc: &[i16; H], w: &[i16; H]) -> i64 {
        let zero = _mm256_setzero_si256();
        let qa = _mm256_set1_epi16(QA as i16);
        let mut sum = _mm256_setzero_si256();
        let mut i = 0;
        while i < H {
            let a = _mm256_loadu_si256(acc.as_ptr().add(i) as *const __m256i);
            let c = _mm256_min_epi16(_mm256_max_epi16(a, zero), qa);
            let wv = _mm256_loadu_si256(w.as_ptr().add(i) as *const __m256i);
            let cw = _mm256_mullo_epi16(c, wv);
            sum = _mm256_add_epi32(sum, _mm256_madd_epi16(cw, c));
            i += 16;
        }
        // Each i32 lane holds H/8 products (exact for H <= 2048); reduce in i64.
        let mut lanes = [0i32; 8];
        _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, sum);
        lanes.iter().map(|&x| x as i64).sum()
    }

    #[inline(always)]
    pub(crate) fn screlu_dot(acc: &[i16; H], w: &[i16; H]) -> i64 {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::screlu_dot(acc, w) };
        }
        if avx2() {
            // SAFETY: detected above; |w| <= 127 bound as in the scalar path.
            unsafe { screlu_dot_avx2(acc, w) }
        } else {
            super::scalar::screlu_dot(acc, w)
        }
    }

    #[target_feature(enable = "avx2")]
    unsafe fn screlu_dot_wide_avx2(acc: &[i16; H], w: &[i16; H]) -> i64 {
        let zero = _mm256_setzero_si256();
        let qa = _mm256_set1_epi16(QA as i16);
        let mut sum = _mm256_setzero_si256();
        let mut i = 0;
        while i < H {
            let a = _mm256_loadu_si256(acc.as_ptr().add(i) as *const __m256i);
            let c16 = _mm256_min_epi16(_mm256_max_epi16(a, zero), qa);
            let w16 = _mm256_loadu_si256(w.as_ptr().add(i) as *const __m256i);
            let c_lo = _mm256_cvtepi16_epi32(_mm256_castsi256_si128(c16));
            let c_hi = _mm256_cvtepi16_epi32(_mm256_extracti128_si256(c16, 1));
            let w_lo = _mm256_cvtepi16_epi32(_mm256_castsi256_si128(w16));
            let w_hi = _mm256_cvtepi16_epi32(_mm256_extracti128_si256(w16, 1));
            let cc_lo = _mm256_mullo_epi32(c_lo, c_lo);
            let cc_hi = _mm256_mullo_epi32(c_hi, c_hi);
            let p_lo = _mm256_add_epi64(
                _mm256_mul_epi32(cc_lo, w_lo),
                _mm256_mul_epi32(_mm256_srli_epi64(cc_lo, 32), _mm256_srli_epi64(w_lo, 32)),
            );
            let p_hi = _mm256_add_epi64(
                _mm256_mul_epi32(cc_hi, w_hi),
                _mm256_mul_epi32(_mm256_srli_epi64(cc_hi, 32), _mm256_srli_epi64(w_hi, 32)),
            );
            sum = _mm256_add_epi64(sum, _mm256_add_epi64(p_lo, p_hi));
            i += 16;
        }
        let lo = _mm256_castsi256_si128(sum);
        let hi = _mm256_extracti128_si256(sum, 1);
        let s = _mm_add_epi64(lo, hi);
        let s = _mm_add_epi64(s, _mm_unpackhi_epi64(s, s));
        _mm_cvtsi128_si64(s)
    }

    #[inline(always)]
    pub(crate) fn screlu_dot_wide(acc: &[i16; H], w: &[i16; H]) -> i64 {
        if super::avx512::enabled() {
            // SAFETY: AVX-512F/BW detected at runtime.
            return unsafe { super::avx512::screlu_dot_wide(acc, w) };
        }
        if avx2() {
            // SAFETY: detected above; products fit i32 as documented.
            unsafe { screlu_dot_wide_avx2(acc, w) }
        } else {
            super::scalar::screlu_dot_wide(acc, w)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::move_to_uci;

    fn rng(seed: u64) -> impl FnMut() -> u64 {
        let mut s = seed | 1;
        move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        }
    }

    const FENS: [&str; 6] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "4k3/1P6/8/2pP4/8/8/6p1/4K3 w - c6 0 1",
    ];

    /// `diff_rows` names exactly the rows `feature_ck` does, for random
    /// placements (up to 32 pieces), both perspectives, buckets and mirrors.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[test]
    fn diff_rows_matches_feature_ck() {
        let net = Network::embedded();
        assert!(net.ft_kind() != ROW_I16);
        let mut seed = 77u64;
        let mut next = || crate::tt::splitmix64(&mut seed);
        let mut place = |n: usize| {
            let mut bb: PieceBBs = Default::default();
            let mut used = 0u64;
            for _ in 0..n {
                let sq = next() % 64;
                if used >> sq & 1 == 0 {
                    used |= 1 << sq;
                    bb[(next() % 2) as usize][(next() % 6) as usize] |= 1 << sq;
                }
            }
            bb
        };
        for t in 0..400 {
            let (new, old) = (place(t % 60), place(t * 7 % 60));
            for persp in [Color::White, Color::Black] {
                let k = KingCtx { base: (t % KB) * 768, flip: if t % 2 == 0 { 0 } else { 7 } };
                let (mut adds, mut subs) = (Vec::new(), Vec::new());
                for c in 0..2 {
                    for p in 0..6 {
                        for sq in 0..64u8 {
                            let (n, o) = (new[c][p] >> sq & 1, old[c][p] >> sq & 1);
                            let row = <[i8; H]>::get(&net, feature_ck(persp, c, p, sq, k)) as *const [i8; H];
                            if n > o {
                                adds.push(row);
                            } else if o > n {
                                subs.push(row);
                            }
                        }
                    }
                }
                let mut buf = [[const { std::mem::MaybeUninit::uninit() }; 64]; 2];
                let (a, s) = diff_rows::<[i8; H]>(&net, persp, k, &new, &old, &mut buf);
                let sorted = |r: &[&[i8; H]]| {
                    let mut v: Vec<*const [i8; H]> = r.iter().map(|&x| x as *const _).collect();
                    v.sort();
                    v
                };
                adds.sort();
                subs.sort();
                assert_eq!((sorted(a), sorted(s)), (adds, subs), "case {t}");
            }
        }
    }

    /// Hand-computed: one nonzero bias, one nonzero weight, empty-ish board.
    #[test]
    fn tiny_net_matches_formula() {
        if HEAD && head::SKIP {
            return; // no linear output to check
        }
        let mut ft_w = vec![0i16; INPUTS * H];
        let mut ft_b = [0i16; H];
        let mut out_w = vec![0i16; BUCKETS * 2 * H];
        ft_b[0] = 100;
        ft_b[1] = 300; // clamps to QA
        // White king on e1 (sq 4): white persp feature 5*64+4 = 324,
        // black persp feature 384+5*64+(4^56)=764.
        ft_w[324 * H + 0] = 50; // white acc[0] = 150
        ft_w[764 * H + 0] = -200; // black acc[0] = -100 -> 0
        ft_w[764 * H + 2] = 20; // black acc[2] = 20
        out_w[0] = 3; // us[0]
        out_w[1] = -2; // us[1]
        out_w[H + 2] = 7; // them[2]
        let out_b = [11; BUCKETS];
        let net = Network::from_parts(ft_w, ft_b, out_w, out_b);
        let net2 = Network::from_bytes_kb(&net.to_bytes(), 1).unwrap();
        let mut board = Board::new();
        board.set_fen("8/8/8/8/8/8/8/4K3 w - - 0 1");
        let acc = Accumulator::refresh_with::<None1>(&net2, &board);
        assert_eq!(acc.v[0][0], 150);
        assert_eq!(acc.v[1][0], -100);
        assert_eq!(acc.v[1][2], 20);
        // White to move: us = white.
        let sum_w: i64 = 150 * 150 * 3 + 255 * 255 * -2 + 20 * 20 * 7;
        let want_w = (sum_w / 255 + 11) * 400 / (255 * 64);
        assert_eq!(evaluate_acc(&net2, &acc, Color::White, 1) as i64, want_w);
        // Black to move: us = black acc (0, 255, 20...), them = white acc.
        // us[0]=0 (clamped), us[1]=255 -> -2*255^2; them[2]=white acc[2]=0.
        let sum_b: i64 = 255 * 255 * -2;
        let want_b = (sum_b / 255 + 11) * 400 / (255 * 64);
        assert_eq!(evaluate_acc(&net2, &acc, Color::Black, 1) as i64, want_b);
        // ((22500*3 - 65025*2 + 400*7)/255 + 11)*400/16320 = (-234+11)*400/16320
        assert_eq!(want_w, -5);
        assert_eq!(want_b, -12);
    }

    /// The byte copy of the output weights (`head::OutW`) holds +-127 only, so
    /// one weight of +-128 must send the net to the i16 weights: as a byte,
    /// +128 reads as -128.
    #[test]
    fn output_weights_of_128_use_the_wide_path() {
        let base = Network::random(5, 64, 100);
        for (w, small) in [(127i16, true), (-127, true), (128, false), (-128, false)] {
            // Neuron 3 is saturated in every position and has weight `w`.
            let mut ft_b = base.ft_b;
            ft_b[3] = 3000;
            let mut out_w: Vec<i16> = base.out_w[..2 * BUCKETS].iter().flat_map(|o| o.w).collect();
            out_w.chunks_exact_mut(H).for_each(|half| half[3] = w);
            let net = Network::from_parts(base.ft_i16().into_owned(), ft_b, out_w, base.out_b);
            let net = Arc::new(net.with_ft_kind(net.auto).unwrap());
            let mut board = Board::new();
            board.set_fen(FENS[1]);
            board.attach_nnue(Some(net.clone()));
            let mut legal = Vec::new();
            board.generate_legal_moves(false, &mut legal);
            board.make_move(legal[0]);
            let (full, n) = (Accumulator::refresh(&net, &board), board.bb.occ_all().count_ones());
            for stm in [Color::White, Color::Black] {
                // The first evaluation is the fused update's, the second reads the finished accumulator.
                let st = board.nnue.as_ref().unwrap().clone();
                assert_eq!(st.evaluate(stm, n), evaluate_acc(&net, &full, stm, n), "weight {w}");
                assert_eq!(st.evaluate(stm, n), evaluate_acc(&net, &full, stm, n), "weight {w}");
            }
            assert_eq!(net.small_out, small, "weight {w}");
        }
    }

    #[test]
    fn incremental_matches_refresh() {
        for (seed, out_range) in [(7u64, 100i16), (99, 2000)] {
            let net = Arc::new(Network::random(seed, 64, out_range));
            let mut next = rng(seed * 31 + 5);
            let mut legal = Vec::new();
            let (mut caps, mut castles, mut eps, mut promos) = (0, 0, 0, 0);
            for game in 0..60 {
                let mut board = Board::new();
                board.set_fen(FENS[game % FENS.len()]);
                board.attach_nnue(Some(net.clone()));
                let mut history = Vec::new();
                for _ in 0..120 {
                    board.generate_legal_moves(false, &mut legal);
                    if legal.is_empty() {
                        break;
                    }
                    let mv = legal[(next() as usize) % legal.len()];
                    if board.squares[mv.to() as usize].is_some() || mv.is_en_passant() {
                        caps += 1;
                    }
                    castles += mv.is_castle() as usize;
                    eps += mv.is_en_passant() as usize;
                    promos += mv.promotion().is_some() as usize;
                    let undo = board.make_move(mv);
                    history.push((mv, undo));
                    let st = board.nnue.as_ref().unwrap();
                    let full = Accumulator::refresh(&net, &board);
                    assert!(st.current().v == full.v, "after {}", move_to_uci(mv));
                    for stm in [Color::White, Color::Black] {
                        let n = board.bb.occ_all().count_ones();
                        assert_eq!(st.evaluate(stm, n), evaluate_acc(&net, &full, stm, n));
                    }
                }
                // Unwind and check the root accumulator is intact.
                while let Some((mv, undo)) = history.pop() {
                    board.undo_move(mv, undo);
                    let full = Accumulator::refresh(&net, &board);
                    assert!(board.nnue.as_ref().unwrap().current().v == full.v);
                }
            }
            assert!(caps > 100 && castles > 0 && eps > 0 && promos > 0, "{caps} {castles} {eps} {promos}");
        }
    }

    macro_rules! layout {
        ($name:ident, $l:expr) => {
            #[derive(Clone, Copy)]
            struct $name;
            impl Layout for $name {
                const L: KingLayout = $l;
            }
        };
    }
    layout!(None1, LAYOUT_NONE);
    layout!(M1, LAYOUT_M1);
    layout!(Kb4, LAYOUT_KB4);
    layout!(Kb4m, LAYOUT_KB4M);
    layout!(Kb8m, LAYOUT_KB8M);
    layout!(Kb16m, LAYOUT_KB16M);
    layout!(Kb16mE4, LAYOUT_KB16M_E4);
    layout!(Kb16mE2, LAYOUT_KB16M_E2);
    layout!(Kb32m, LAYOUT_KB32M);
    layout!(Kb16mS4, LAYOUT_KB16M_S4);
    layout!(Kb64L5, LAYOUT_KB64_L5);
    layout!(Kb16mQ4, LAYOUT_KB16M_Q4);
    layout!(Kb64A, LAYOUT_KB64_A);

    #[test]
    fn per_side_bands() {
        assert_eq!((Kb16mS4::KB, Kb16mS4::EXPERTS, Kb16mS4::BAND_SPAN, Kb16mS4::PER_SIDE), (64, 4, 16 * 768, true));
        let span = 16 * 768;
        assert_eq!([0, 6, 7, 15, 16, 27, 28, 31, 40].map(side_band), [0, 0, 1, 1, 2, 2, 3, 3, 3]);
        assert_eq!(band_base::<Kb16mS4>(32), 0);
        // (fen, White perspective's band, Black's): each faces the other side's pieces.
        for (fen, bw, bb) in [
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 3, 3),
            ("4k3/r7/8/8/8/8/8/Q3K2R b - - 0 1", 0, 1),
            ("1nbqkbq1/8/8/8/8/8/8/RN2K3 w - - 0 1", 2, 1),
            ("1nbqkbqn/8/8/8/8/8/8/RN2K3 b - - 0 1", 3, 1),
        ] {
            let mut board = Board::new();
            board.set_fen(fen);
            for (persp, band) in [(Color::White, bw), (Color::Black, bb)] {
                let ksq = board.king_square(persp).unwrap();
                assert_eq!(board_ctx::<Kb16mS4>(&board, persp).base, band * span + king_ctx::<Kb16m>(persp, ksq).base, "{fen}");
            }
        }
    }

    /// Per-side bands under captures and promotions: games from material-rich
    /// positions where captures are preferred, so faced material crosses every
    /// band edge in both directions (promotions raise it again).
    fn captures_match_refresh<L: Layout>(refresh_ctx: impl Fn(KingCtx) -> usize) {
        let net = Arc::new(Network::random_kb(77, 64, 100, L::KB));
        let mut next = rng(4242);
        let mut legal = Vec::new();
        let mut crossings = [0usize; 2];
        let mut halves = 0usize;
        let fens = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r1bqk2r/pP3ppp/2n2n2/3pp3/1b1PP3/2N2N2/P1P2PPP/R1BQKB1R w KQkq - 0 1",
            "4k3/1P4P1/8/2r1n3/8/3N1R2/1p4p1/4K3 w - - 0 1",
            "r3k2r/pppq1ppp/2n1bn2/3pp3/3PP3/2N1BN2/PPPQ1PPP/R3K2R w KQkq - 0 1",
        ];
        for game in 0..200 {
            let mut board = Board::new();
            board.set_fen(fens[game % fens.len()]);
            let mut st = NnueState::<L>::new(net.clone(), &board);
            let mut history = Vec::new();
            for _ in 0..100 {
                board.generate_legal_moves(false, &mut legal);
                if legal.is_empty() {
                    break;
                }
                let caps: Vec<Move> = legal
                    .iter()
                    .copied()
                    .filter(|m| board.squares[m.to() as usize].is_some() || m.promotion().is_some() || m.is_en_passant())
                    .collect();
                let mv = if !caps.is_empty() && next() % 3 != 0 {
                    caps[(next() as usize) % caps.len()]
                } else {
                    legal[(next() as usize) % legal.len()]
                };
                let before = [board_ctx::<L>(&board, Color::White), board_ctx::<L>(&board, Color::Black)];
                st.push_move(&board, mv);
                let undo = board.make_move(mv);
                history.push((mv, undo));
                for (pi, persp) in [Color::White, Color::Black].into_iter().enumerate() {
                    let after = board_ctx::<L>(&board, persp);
                    if refresh_ctx(after) != refresh_ctx(before[pi]) {
                        crossings[pi] += 1;
                    }
                }
                if next() % 2 == 0 {
                    let full = Accumulator::refresh_with::<L>(&net, &board);
                    let (stm, n) = (board.side_to_move, board.bb.occ_all().count_ones());
                    assert_eq!(st.evaluate(stm, n), evaluate_acc(&net, &full, stm, n), "after {}", move_to_uci(mv));
                    assert!(st.current().v == full.v, "after {}", move_to_uci(mv));
                }
            }
            while let Some((mv, undo)) = history.pop() {
                board.undo_move(mv, undo);
                st.pop();
                let half = matches!(st.stack.borrow()[st.top].valid.get(), 1 | 2);
                halves += half as usize;
                if half || next() % 4 == 0 {
                    let full = Accumulator::refresh_with::<L>(&net, &board);
                    let (stm, n) = (board.side_to_move, board.bb.occ_all().count_ones());
                    assert_eq!(st.evaluate(stm, n), evaluate_acc(&net, &full, stm, n), "undo {}", move_to_uci(mv));
                    assert!(st.current().v == full.v, "undo {}", move_to_uci(mv));
                }
            }
        }
        // Plies with one perspective computed: a later ply refreshed the other.
        assert!(halves > 100, "{halves}");
        assert!(crossings[0] > 100 && crossings[1] > 100, "{crossings:?}");
    }

    /// A kept net state is right on a new position, and is not used for
    /// another net; `clone_with_net_state` leaves the board as it was.
    #[test]
    fn kept_net_state_is_rebuilt() {
        let net = Arc::new(Network::embedded());
        let mut changed = Network::embedded();
        changed.ft_b[0] += 9;
        let changed = Arc::new(changed);
        let right = |b: &Board, net: &Arc<Network>| {
            let st = b.nnue.as_ref().unwrap();
            st.uses(net) && st.current().v == Accumulator::refresh_with::<Active>(net, b).v
        };
        let mut spare = None;
        for (i, fen) in ["8/2k5/8/8/3Q4/8/5K2/8 w - - 0 1", "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1", "4k3/pppp4/8/8/8/8/4PPPP/4K3 w - - 0 1"]
            .iter()
            .cycle()
            .take(12)
            .enumerate()
        {
            let net = if i / 4 == 1 { &changed } else { &net };
            let mut board = Board::new();
            board.set_fen(fen);
            board.attach_nnue(Some(net.clone()));
            let mut copy = board.clone_with_net_state(spare.take());
            assert!(right(&board, net) && right(&copy, net), "{i}");
            let mut moves = Vec::new();
            for _ in 0..5 {
                copy.generate_legal_moves(false, &mut moves);
                copy.make_move(moves[i % moves.len()]);
                assert!(right(&copy, net), "{i}");
            }
            spare = copy.nnue.take();
            // The same through `attach_nnue`, which keeps the state too.
            board.attach_nnue(Some(changed.clone()));
            assert!(right(&board, &changed), "{i}");
        }
        let mut hce = Board::new();
        hce.attach_nnue(None);
        assert!(hce.clone_with_net_state(spare).nnue.is_none());
    }

    /// Accumulators below survive the growth of the stack (a long game).
    #[test]
    fn long_lines_keep_their_accumulators() {
        let net = Arc::new(Network::embedded());
        let mut board = Board::new();
        board.set_fen("4k2r/8/8/8/8/8/8/R3K3 w - - 0 1");
        board.attach_nnue(Some(net.clone()));
        let (mut line, mut moves) = (Vec::new(), Vec::new());
        let check = |b: &Board| assert!(b.nnue.as_ref().unwrap().current().v == Accumulator::refresh_with::<Active>(&net, b).v);
        for ply in 0..1200 {
            board.generate_legal_moves(false, &mut moves);
            // One step along a file: the pieces stand on files of their own, so nothing is captured.
            let step = |m: &&Move| m.from() % 8 == m.to() % 8 && (m.from() / 8).abs_diff(m.to() / 8) == 1;
            let mv = *moves.iter().find(step).unwrap_or(&moves[0]);
            line.push((mv, board.make_move(mv)));
            if ply % 3 != 0 {
                check(&board);
            }
        }
        while let Some((mv, undo)) = line.pop() {
            board.undo_move(mv, undo);
            check(&board);
        }
    }

    #[test]
    fn per_side_incremental_matches_refresh() {
        captures_match_refresh::<Kb16mS4>(|k| k.base / Kb16mS4::BAND_SPAN);
    }

    #[test]
    fn routed_incremental_matches_refresh() {
        let band = |k: KingCtx| ROUTE_KB64_L5.blocks.iter().position(|b| b.contains(&((k.base / INPUTS) as u8))).unwrap();
        captures_match_refresh::<Kb64L5>(band);
    }

    #[test]
    fn queen_routed_incremental_matches_refresh() {
        // Counted: moves that give a perspective its first faced queen or take the last.
        captures_match_refresh::<Kb16mQ4>(|k| k.base / INPUTS / 32);
    }

    #[test]
    fn kb64_a_incremental_matches_refresh() {
        captures_match_refresh::<Kb64A>(|k| A_FIRST.iter().filter(|&&f| k.base / INPUTS >= f).count());
    }

    /// First block of each band of `kb64-a`.
    const A_FIRST: [usize; 5] = [0, 16, 31, 46, 55];

    #[test]
    fn kb64_a_layout() {
        assert_eq!((Kb64A::KB, Kb64A::ROUTED, Kb64A::QUEEN), (64, true, true));
        let mut seen = [false; 64];
        for (npm, queens, band) in [(0, 0, 0), (4, 0, 0), (5, 0, 1), (7, 0, 1), (8, 0, 2), (50, 0, 2), (9, 1, 3), (27, 1, 3), (28, 1, 4), (103, 9, 4)] {
            let end = A_FIRST.get(band + 1).map_or(64, |&f| f);
            for s in 0..64 {
                let k = routed_ctx::<Kb64A>(Color::White, s, npm + queens * QUEEN_UNIT);
                let block = k.base / INPUTS;
                assert!((A_FIRST[band]..end).contains(&block), "{npm} {queens} {s}: {block}");
                assert_eq!(k.flip, if s & 7 >= 4 { 7 } else { 0 });
                assert_eq!(routed_ctx::<Kb64A>(Color::White, s ^ 7, npm + queens * QUEEN_UNIT).base, k.base);
                assert_eq!(routed_ctx::<Kb64A>(Color::Black, s ^ 56, npm + queens * QUEEN_UNIT), k);
                seen[block] = true;
            }
        }
        assert_eq!(seen, [true; 64]);
    }

    #[test]
    fn queen_routed_layout() {
        assert_eq!((Kb16mQ4::KB, Kb16mQ4::ROUTED, Kb16mQ4::QUEEN, Kb64L5::QUEEN), (64, true, true, false));
        for persp in [Color::White, Color::Black] {
            for ksq in 0..64 {
                let k = king_ctx::<Kb16m>(persp, ksq);
                for npm in 0..=107 {
                    let ctx = |band: usize| KingCtx { base: k.base + band * 16 * INPUTS, ..k };
                    assert_eq!(routed_ctx::<Kb16mQ4>(persp, ksq, npm), ctx((npm >= 8) as usize));
                    for queens in 1..=9 {
                        let v = npm + queens * QUEEN_UNIT;
                        assert_eq!(routed_ctx::<Kb16mQ4>(persp, ksq, v), ctx(2 + (npm >= 28) as usize));
                    }
                }
            }
        }
        // (fen, band of White's perspective, Black's): each faces the other side's pieces.
        for (fen, bw, bb) in [
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 3, 3),
            ("4k3/r7/8/8/8/8/8/Q3K2R b - - 0 1", 0, 2),
            ("1nbqkbq1/8/8/8/8/8/8/RN2K3 w - - 0 1", 2, 1),
            ("qqqqkqqq/qq6/8/8/8/8/8/R3K3 w - - 0 1", 3, 0),
        ] {
            let mut board = Board::new();
            board.set_fen(fen);
            for (persp, band) in [(Color::White, bw), (Color::Black, bb)] {
                let k = king_ctx::<Kb16m>(persp, board.king_square(persp).unwrap());
                assert_eq!(board_ctx::<Kb16mQ4>(&board, persp).base, band * 16 * INPUTS + k.base, "{fen}");
            }
        }
    }

    #[test]
    fn routed_layout() {
        assert_eq!((Kb64L5::KB, Kb64L5::ROUTED, Kb16mS4::ROUTED), (64, true, false));
        let r = &ROUTE_KB64_L5;
        // Every block belongs to one band; tables are left-right symmetric.
        let mut owner = [usize::MAX; 64];
        for (b, t) in r.blocks.iter().enumerate() {
            for s in 0..64 {
                assert_eq!(t[s], t[s ^ 7]);
                let o = &mut owner[t[s] as usize];
                assert!(*o == usize::MAX || *o == b);
                *o = b;
            }
        }
        assert!(owner.iter().all(|&b| b < ROUTE_BANDS));
        // (fen, material White faces, Black faces).
        for (fen, fw, fb) in [
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 31, 31),
            ("4k3/r7/8/8/8/8/6K1/Q6R b - - 0 1", 5, 14),
            ("1nbqkbq1/8/8/8/3K4/8/8/RN6 w - - 0 1", 27, 8),
            ("8/5k2/8/8/8/2K5/8/6qq b - - 0 1", 18, 0),
        ] {
            let mut board = Board::new();
            board.set_fen(fen);
            for (persp, npm) in [(Color::White, fw), (Color::Black, fb)] {
                let ksq = board.king_square(persp).unwrap();
                let rel = if persp == Color::White { ksq } else { ksq ^ 56 };
                let block = r.blocks[r.bands[npm] as usize][rel as usize] as usize;
                let flip = king_ctx::<Kb16m>(persp, ksq).flip;
                assert_eq!(board_ctx::<Kb64L5>(&board, persp), KingCtx { base: block * INPUTS, flip }, "{fen}");
            }
        }
    }

    #[test]
    fn material_bands() {
        assert_eq!((Kb16mE4::KB, Kb16mE4::EXPERTS, Kb16mE4::BAND_SPAN), (64, 4, 16 * 768));
        let span = 16 * 768;
        assert_eq!([2, 9, 10, 17, 18, 25, 26, 32].map(band_base::<Kb16mE4>), [0, 0, span, span, 2 * span, 2 * span, 3 * span, 3 * span]);
        assert_eq!(band_base::<Kb16m>(32), 0);
        // Start position: band 3 on top of the king bucket.
        let board = Board::new();
        assert_eq!(board_ctx::<Kb16mE4>(&board, Color::White).base, 3 * span + king_ctx::<Kb16m>(Color::White, 4).base);
    }

    #[test]
    fn layouts_are_well_formed() {
        assert_eq!((None1::KB, None1::REFRESH), (1, false));
        assert_eq!((M1::KB, M1::REFRESH), (1, true));
        assert_eq!((Kb4::KB, Kb4m::KB, Kb8m::KB, Kb16m::KB), (4, 4, 8, 16));
        for l in [LAYOUT_NONE, LAYOUT_M1, LAYOUT_KB4, LAYOUT_KB4M, LAYOUT_KB8M, LAYOUT_KB16M] {
            let kb = layout_buckets(&l);
            for b in 0..kb as u8 {
                assert!(l.buckets.contains(&b), "bucket {b} unused");
            }
            if l.mirror {
                for sq in 0..64 {
                    assert_eq!(l.buckets[sq], l.buckets[sq ^ 7], "mirrored layout must be symmetric");
                }
            }
        }
        // The kb8m table, rank 1 and 2 (files a-h).
        assert_eq!(&LAYOUT_KB8M.buckets[..16], &[0, 1, 2, 3, 3, 2, 1, 0, 4, 4, 5, 5, 5, 5, 4, 4]);
    }

    /// KB = 1 without mirroring is exactly the original 768-input net.
    #[test]
    fn kb1_matches_legacy_layout() {
        // Only meaningful while main embeds a KB=1 net; a king-bucket net on main skips it.
        if KING_LAYOUT != LAYOUT_NONE {
            return;
        }
        assert_eq!(NET_BYTES, (768 * H + H + BUCKETS * (2 * H + 1)) * 2);
        assert_eq!(net_bytes(1), NET_BYTES);
        for ksq in 0..64 {
            for persp in [Color::White, Color::Black] {
                assert_eq!(king_ctx::<Active>(persp, ksq), KingCtx::ZERO);
                assert_eq!(king_ctx::<None1>(persp, ksq), KingCtx::ZERO);
            }
        }
        for persp in [Color::White, Color::Black] {
            for color in [Color::White, Color::Black] {
                for kind in [PieceType::Pawn, PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen, PieceType::King] {
                    for sq in 0..64u8 {
                        let side = if color == persp { 0 } else { 384 };
                        let s = if persp == Color::White { sq } else { sq ^ 56 };
                        let legacy = side + kind as usize * 64 + s as usize;
                        assert_eq!(feature(persp, Piece { color, kind }, sq, KingCtx::ZERO), legacy);
                    }
                }
            }
        }
        // The embedded net still loads.
        assert!(Network::from_bytes(&Network::embedded_joined()).is_ok());
    }

    /// The compact 8-bit file decodes to the same net as the plain file.
    #[test]
    fn packed_i8_round_trip() {
        let plain: &[u8] = &crate::EMBEDDED_NET;
        let Some(packed) = pack_i8(plain, KB) else { return };
        assert_eq!(packed.len(), packed_i8_bytes(KB));
        assert_eq!(unpack_i8(&packed).unwrap().unwrap(), plain);
        let a = Network::from_bytes(plain).unwrap().to_bytes();
        let b = Network::from_bytes(&packed).unwrap().to_bytes();
        assert!(a == b);
        let mut bad = packed.clone();
        bad[7] = 1;
        assert!(Network::from_bytes(&bad).is_err());
        // Output shifts: bucket 0 at 1/2, bucket 7 at 1/8 steps.
        let mut fine = packed;
        (fine[5], fine[6]) = (1, 3 << 6);
        let fine = Network::from_bytes(&fine).unwrap();
        assert_eq!((fine.out_scale[0], fine.out_scale[1], fine.out_scale[7]), (0.5, 1.0, 0.125));
        assert_eq!(Network::from_bytes(plain).unwrap().out_scale, [1.0; BUCKETS]);
    }

    /// Hand-checked indices; `tools/nnue-trainer` has the same cases.
    #[test]
    fn bucketed_feature_indices() {
        let wp = Piece { color: Color::White, kind: PieceType::Pawn };
        let bp = Piece { color: Color::Black, kind: PieceType::Pawn };
        // White king g1 (6): kb8m, file g mirrors -> b1, bucket 1, flip 7.
        let kw = king_ctx::<Kb8m>(Color::White, 6);
        assert_eq!(kw, KingCtx { base: 768, flip: 7 });
        // a2 pawn (8) -> h2 (15).
        assert_eq!(feature(Color::White, wp, 8, kw), 768 + 15);
        // Black king e8 (60): oriented e1 (4), file e mirrors -> d1, bucket 3.
        let kb = king_ctx::<Kb8m>(Color::Black, 60);
        assert_eq!(kb, KingCtx { base: 3 * 768, flip: 7 });
        // Own h7 pawn (55): oriented h2 (15), mirrored a2 (8).
        assert_eq!(feature(Color::Black, bp, 55, kb), 3 * 768 + 8);
        // Enemy (white) a2 pawn from Black: oriented a7 (48) -> h7 (55).
        assert_eq!(feature(Color::Black, wp, 8, kb), 3 * 768 + 384 + 55);
        // Unmirrored kb4: white king e1 -> bucket 1, no flip; black king e8 -> e1 -> 1.
        assert_eq!(king_ctx::<Kb4>(Color::White, 4), KingCtx { base: 768, flip: 0 });
        assert_eq!(king_ctx::<Kb4>(Color::Black, 60), KingCtx { base: 768, flip: 0 });
        // Black king on d7 (51): oriented d2 (11) -> bucket 2.
        assert_eq!(king_ctx::<Kb4>(Color::Black, 51), KingCtx { base: 2 * 768, flip: 0 });
        // kb16m: White king g2 (14) mirrors to b2, bucket 5; Black king d6
        // (43): oriented d3 (19), centre of rank 3, bucket 9, no flip;
        // Black king on h1 (7): oriented h8 (63) -> a8, bucket 15.
        assert_eq!(king_ctx::<Kb16m>(Color::White, 14), KingCtx { base: 5 * 768, flip: 7 });
        assert_eq!(king_ctx::<Kb16m>(Color::Black, 43), KingCtx { base: 9 * 768, flip: 0 });
        assert_eq!(king_ctx::<Kb16m>(Color::Black, 7), KingCtx { base: 15 * 768, flip: 7 });
        assert_eq!(feature(Color::White, wp, 8, king_ctx::<Kb16m>(Color::White, 14)), 5 * 768 + 15);
        // m1: one bucket, only the flip.
        assert_eq!(king_ctx::<M1>(Color::White, 3), KingCtx::ZERO);
        assert_eq!(king_ctx::<M1>(Color::White, 4), KingCtx { base: 0, flip: 7 });
    }

    /// Incremental updates (including finny-table refreshes on king moves
    /// across buckets and the mirror line) match a from-scratch refresh
    /// over random games, for every layout.
    fn incremental_matches_refresh_for<L: Layout>(seed: u64) {
        let mut net = Network::random_kb(seed, 64, 100, L::KB);
        // Another scale per output bucket: every evaluation path has to apply it.
        net.out_scale = std::array::from_fn(|b| 1.0 / (1u32 << (b % 4)) as f64);
        incremental_matches_refresh_net::<L>(seed, Arc::new(net));
    }

    fn incremental_matches_refresh_net<L: Layout>(seed: u64, net: Arc<Network>) {
        let mut next = rng(seed * 31 + 5);
        let mut legal = Vec::new();
        let (mut king_moves, mut refreshes, mut flips) = (0, 0, 0);
        let fens = [
            FENS[0],
            FENS[2],
            FENS[3],
            "8/8/3k4/8/8/4K3/8/8 w - - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "4k3/pppppppp/8/8/8/8/PPPPPPPP/4K3 w - - 0 1",
        ];
        for game in 0..80 {
            let mut board = Board::new();
            board.set_fen(fens[game % fens.len()]);
            let mut st = NnueState::<L>::new(net.clone(), &board);
            let mut history = Vec::new();
            for _ in 0..120 {
                board.generate_legal_moves(false, &mut legal);
                if legal.is_empty() {
                    break;
                }
                // Prefer king moves half the time so buckets change often.
                let kings: Vec<Move> = legal
                    .iter()
                    .copied()
                    .filter(|m| board.squares[m.from() as usize].unwrap().kind == PieceType::King)
                    .collect();
                let mv = if !kings.is_empty() && next() % 2 == 0 {
                    kings[(next() as usize) % kings.len()]
                } else {
                    legal[(next() as usize) % legal.len()]
                };
                let mover = board.side_to_move;
                if board.squares[mv.from() as usize].unwrap().kind == PieceType::King {
                    king_moves += 1;
                    let (a, b) = (king_ctx::<L>(mover, mv.from()), king_ctx::<L>(mover, mv.to()));
                    refreshes += (a != b) as usize;
                    flips += (a.flip != b.flip) as usize;
                }
                st.push_move(&board, mv);
                let undo = board.make_move(mv);
                history.push((mv, undo));
                // Leave some plies pending (multi-ply materialisation), and
                // evaluate before reading the accumulator on others (the
                // fused update + output path, refreshes included).
                match next() % 3 {
                    0 => continue,
                    1 => {
                        let full = Accumulator::refresh_with::<L>(&net, &board);
                        let (stm, n) = (board.side_to_move, board.bb.occ_all().count_ones());
                        assert_eq!(st.evaluate(stm, n), evaluate_acc(&net, &full, stm, n), "after {}", move_to_uci(mv));
                        assert!(st.current().v == full.v, "after {}", move_to_uci(mv));
                    }
                    _ => {
                        let full = Accumulator::refresh_with::<L>(&net, &board);
                        assert!(st.current().v == full.v, "after {}", move_to_uci(mv));
                    }
                }
            }
            while let Some((mv, undo)) = history.pop() {
                board.undo_move(mv, undo);
                st.pop();
                assert!(st.current().v == Accumulator::refresh_with::<L>(&net, &board).v);
            }
        }
        assert!(king_moves > 1000, "{king_moves}");
        if L::REFRESH {
            assert!(refreshes > 200, "{refreshes}");
        }
        if L::L.mirror {
            assert!(flips > 100, "{flips}");
        }
    }

    /// One ply that refreshes both perspectives, for every row kind: with
    /// per-side bands only a capturing promotion that moves both sides'
    /// material over a band edge does, too rare for random games to reach.
    fn promotion_capture_refreshes_both_for<L: Layout>() {
        let base = times4(Network::random_kb(47, 31, 100, L::KB));
        for kind in [ROW_I16, ROW_I8, ROW_I8X4, ROW_PAIR32, ROW_I10] {
            let net = Arc::new(base.with_ft_kind(kind).unwrap());
            for (fen, promo) in [
                ("r3k1n1/1P3ppp/8/8/8/8/5PPP/4K3 w - - 0 1", "b7a8q"),
                ("4k3/5ppp/8/8/8/8/1p3PPP/R3K1N1 b - - 0 1", "b2a1q"),
            ] {
                let mut board = Board::new();
                board.set_fen(fen);
                let mut st = NnueState::<L>::new(net.clone(), &board);
                // Twice: from empty finny entries, then from filled ones.
                for _ in 0..2 {
                    let mv = crate::movegen::parse_uci_move(&mut board, promo).unwrap();
                    st.push_move(&board, mv);
                    let undo = board.make_move(mv);
                    let top = st.top;
                    assert_eq!(st.stack.get_mut()[top].refresh, [true; 2], "{fen}");
                    let full = Accumulator::refresh_with::<L>(&net, &board);
                    let (stm, n) = (board.side_to_move, board.bb.occ_all().count_ones());
                    assert_eq!(st.evaluate(stm, n), evaluate_acc(&net, &full, stm, n), "{} rows, {fen}", ft_kind_name(kind));
                    assert!(st.current().v == full.v, "{} rows, {fen}", ft_kind_name(kind));
                    board.undo_move(mv, undo);
                    st.pop();
                }
            }
        }
    }

    #[test]
    fn promotion_capture_refreshes_both_perspectives() {
        promotion_capture_refreshes_both_for::<Kb16mS4>();
        promotion_capture_refreshes_both_for::<Kb64L5>();
        promotion_capture_refreshes_both_for::<Kb16mQ4>();
        promotion_capture_refreshes_both_for::<Kb64A>();
    }

    #[test]
    fn incremental_matches_refresh_all_layouts() {
        incremental_matches_refresh_for::<Active>(3);
        incremental_matches_refresh_for::<None1>(4);
        incremental_matches_refresh_for::<M1>(5);
        incremental_matches_refresh_for::<Kb4>(6);
        incremental_matches_refresh_for::<Kb4m>(7);
        incremental_matches_refresh_for::<Kb8m>(8);
        incremental_matches_refresh_for::<Kb16m>(9);
        incremental_matches_refresh_for::<Kb16mE4>(10);
        incremental_matches_refresh_for::<Kb16mE4>(11);
        incremental_matches_refresh_for::<Kb16mE2>(12);
        incremental_matches_refresh_for::<Kb32m>(13);
        incremental_matches_refresh_for::<Kb16mS4>(14);
        incremental_matches_refresh_for::<Kb16mS4>(15);
        incremental_matches_refresh_for::<Kb64L5>(16);
        incremental_matches_refresh_for::<Kb64L5>(17);
        incremental_matches_refresh_for::<Kb16mQ4>(18);
        incremental_matches_refresh_for::<Kb16mQ4>(19);
        incremental_matches_refresh_for::<Kb64A>(20);
        incremental_matches_refresh_for::<Kb64A>(21);
    }

    /// `FtStore`: i8 rows decode to the exact weights, incremental updates
    /// on them (all kernels: fused, plain, finny refresh) match a refresh,
    /// and evaluation equals the i16 net's.
    #[test]
    fn ft_store_is_exact() {
        // Weights at the i8 limits, and well inside them.
        for (seed, range) in [(24u64, 127i16), (25, 60)] {
            let mut base = Network::random_kb(seed, range, 100, KB);
            let mut w = base.ft_w.to_vec();
            (w[0], w[1], w[2]) = (-128, 127, -1);
            base.ft_w = AlignedI16::new(&w);
            let net = base.with_ft_kind(ROW_I8).unwrap();
            assert!(net.ft_kind() == ROW_I8 && base.ft_kind() == ROW_I16);
            assert_eq!(net.ft_bytes() * 2, base.ft_bytes());
            for f in 0..base.ft_w.len() / H {
                let (r, p) = (base.row(f), net.ft8.row(f));
                assert!((0..H).all(|i| p.val(i) == r[i]), "row {f}");
            }
            let net = Arc::new(net);
            incremental_matches_refresh_net::<Active>(seed, net.clone());
            let base = Arc::new(base);
            for fen in FENS {
                let mut board = Board::new();
                board.set_fen(fen);
                let (a, b) = (Accumulator::refresh(&net, &board), Accumulator::refresh(&base, &board));
                assert!(a.v == b.v, "{fen}");
            }
            assert!(net.with_ft_kind(ROW_I16).unwrap().ft_kind() == ROW_I16);
        }
        let mut wide = Network::random_kb(23, 100, 100, KB);
        let mut w = wide.ft_w.to_vec();
        w[5] = 128;
        wide.ft_w = AlignedI16::new(&w);
        assert!(wide.with_ft_kind(ROW_I8).is_err());
    }

    /// `FtStore` i10: rows decode to the exact weights over the whole
    /// [-512, 511] range, and incremental updates (fused, plain, finny
    /// refresh) and evaluation match the i16 net's.
    #[test]
    fn ft_store_i10_is_exact() {
        for (seed, range) in [(27u64, 511i16), (28, 200)] {
            let mut base = Network::random_kb(seed, range, 100, KB);
            let mut w = base.ft_w.to_vec();
            (w[0], w[1], w[2], w[3], w[4]) = (-512, 511, -1, 3, -509);
            base.ft_w = AlignedI16::new(&w);
            let net = base.with_ft_kind(ROW_I10).unwrap();
            assert!(net.ft_kind() == ROW_I10);
            assert_eq!(net.ft_bytes() * 8, base.ft_bytes() * 5);
            for f in 0..base.ft_w.len() / H {
                let (r, p) = (base.row(f), I10::get(&net, f));
                assert!((0..H).all(|i| p.val(i) == r[i]), "row {f}");
            }
            let net = Arc::new(net);
            incremental_matches_refresh_net::<Active>(seed, net.clone());
            let base = Arc::new(base);
            let mut next = rng(seed);
            let mut legal = Vec::new();
            for fen in FENS {
                let mut board = Board::new();
                board.set_fen(fen);
                let (a, b) = (Accumulator::refresh(&net, &board), Accumulator::refresh(&base, &board));
                assert!(a.v == b.v, "{fen}");
                let mut sa = NnueState::<Active>::new(net.clone(), &board);
                let mut sb = NnueState::<Active>::new(base.clone(), &board);
                for ply in 0..40 {
                    let n = board.bb.occ_all().count_ones();
                    assert_eq!(sa.evaluate(board.side_to_move, n), sb.evaluate(board.side_to_move, n), "{fen} ply {ply}");
                    board.generate_legal_moves(false, &mut legal);
                    if legal.is_empty() {
                        break;
                    }
                    let mv = legal[next() as usize % legal.len()];
                    sa.push_move(&board, mv);
                    sb.push_move(&board, mv);
                    board.make_move(mv);
                }
            }
        }
        let mut wide = Network::random_kb(29, 100, 100, KB);
        let mut w = wide.ft_w.to_vec();
        w[7] = 512;
        wide.ft_w = AlignedI16::new(&w);
        assert!(wide.with_ft_kind(ROW_I10).is_err());
    }

    /// `FtStore` auto: a net file whose feature weights all fit i8 loads
    /// with i8 rows, one with a single wider weight keeps i16 rows, and
    /// the i8 load evaluates exactly like an i16 load of the same file
    /// (from scratch and along random games).
    #[test]
    fn ft_store_auto_picks_i8() {
        let bytes = Network::random_kb(26, 127, 100, KB).to_bytes();
        let auto = Network::from_bytes(&bytes).unwrap();
        assert_eq!(auto.ft_kind(), ROW_I8);
        assert_eq!((auto.ft_kind_for(FT_AUTO), auto.ft_kind_for(ROW_I16)), (ROW_I8, ROW_I16));
        let i16net = auto.with_ft_kind(ROW_I16).unwrap();
        assert_eq!((i16net.ft_kind(), i16net.ft_kind_for(FT_AUTO)), (ROW_I16, ROW_I8));
        let (auto, i16net) = (Arc::new(auto), Arc::new(i16net));
        let mut next = rng(26);
        let mut legal = Vec::new();
        for fen in FENS {
            let mut board = Board::new();
            board.set_fen(fen);
            let mut a = NnueState::<Active>::new(auto.clone(), &board);
            let mut b = NnueState::<Active>::new(i16net.clone(), &board);
            for ply in 0..40 {
                let n = board.bb.occ_all().count_ones();
                assert_eq!(a.evaluate(board.side_to_move, n), b.evaluate(board.side_to_move, n), "{fen} ply {ply}");
                board.generate_legal_moves(false, &mut legal);
                if legal.is_empty() {
                    break;
                }
                let mv = legal[next() as usize % legal.len()];
                a.push_move(&board, mv);
                b.push_move(&board, mv);
                board.make_move(mv);
            }
        }
        // One weight outside i8: auto keeps the original i16 rows.
        let mut wide = Network::random_kb(27, 127, 100, KB);
        let mut w = wide.ft_w.to_vec();
        w[KB * INPUTS * H - 1] = -129;
        wide.ft_w = AlignedI16::new(&w);
        let wide = Network::from_bytes(&wide.to_bytes()).unwrap();
        assert_eq!((wide.ft_kind(), wide.ft_kind_for(FT_AUTO)), (i10_auto(), i10_auto()));
        // Outside i10: i16. (`ft_i16`: an i10 net holds no i16 copy.)
        let mut w = wide.ft_i16().to_vec();
        w[3] = 512;
        let wide = Network::from_parts(w, wide.ft_b, wide.out_w[..2 * BUCKETS].iter().flat_map(|o| o.w).collect(), wide.out_b);
        assert_eq!((wide.ft_kind(), wide.ft_kind_for(FT_AUTO)), (ROW_I16, ROW_I16));
    }

    /// The narrow-row kernels against the scalar reference, every row
    /// count the update paths use (1-4 adds and subs) and both outputs.
    fn ft_kernels_match_scalar<R: FtRow>(net: &Network) {
        let mut next = rng(77);
        for _ in 0..200 {
            let (na, ns) = (1 + next() as usize % 4, 1 + next() as usize % 4);
            let rows = KB * INPUTS;
            let adds: Vec<&R> = (0..na).map(|_| R::get(net, next() as usize % rows)).collect();
            let subs: Vec<&R> = (0..ns).map(|_| R::get(net, next() as usize % rows)).collect();
            let src: [i16; H] = std::array::from_fn(|_| next() as i16);
            let (mut o1, mut o2, mut o3, mut o4) = ([0i16; H], [0i16; H], [0i16; H], [0i16; H]);
            ftp::update(&mut o1, &src, &adds, &subs);
            // SAFETY: all buffers cover H i16s.
            unsafe {
                ftp::scalar::<true, R>(o2.as_mut_ptr(), o3.as_mut_ptr(), src.as_ptr(), &adds, &subs);
                ftp::update_dual(o4.as_mut_ptr(), o3.as_mut_ptr(), src.as_ptr(), &adds, &subs);
            }
            assert!(o1 == o2 && o3 == o2 && o4 == o2);
        }
    }

    #[test]
    fn ft_store_kernels_match_scalar() {
        ft_kernels_match_scalar::<[i8; H]>(&Network::random_kb(32, 127, 100, KB).with_ft_kind(ROW_I8).unwrap());
        ft_kernels_match_scalar::<I8x4>(&times4(Network::random_kb(33, 127, 100, KB)).with_ft_kind(ROW_I8X4).unwrap());
        let net = times4(Network::random_kb(35, 127, 100, KB));
        ft_kernels_match_scalar::<I8x4Pair<32>>(&net.with_ft_kind(ROW_PAIR32).unwrap());
        ft_kernels_match_scalar::<I10>(&Network::random_kb(36, 511, 100, KB).with_ft_kind(ROW_I10).unwrap());
    }

    /// Narrow storage holds the weights once: switching back to i16
    /// rebuilds them exactly, and a narrow net keeps no i16 copy.
    #[test]
    fn ft_store_round_trips_without_i16_copy() {
        let cases = [
            (Network::random_kb(40, 127, 100, KB), ROW_I8),
            (times4(Network::random_kb(41, 127, 100, KB)), ROW_I8X4),
            (times4(Network::random_kb(43, 127, 100, KB)), ROW_PAIR32),
            (Network::random_kb(42, 511, 100, KB), ROW_I10),
        ];
        for (base, kind) in cases {
            let narrow = base.with_ft_kind(kind).unwrap();
            assert_eq!((narrow.ft_kind(), narrow.ft_w.len()), (kind, 0));
            let back = narrow.with_ft_kind(ROW_I16).unwrap();
            assert_eq!(back.ft_kind(), ROW_I16);
            assert!(back.ft_w[..] == base.ft_w[..], "kind {kind}");
            assert_eq!(back.ft8.rows, 0);
        }
        // The embedded net decodes straight to narrow rows when packed.
        let e = Network::embedded();
        if unpack_i8(crate::EMBEDDED_NET_FILE).is_some() {
            assert_eq!(e.ft_w.len(), 0);
            assert_ne!(e.ft_kind(), ROW_I16);
        }
    }

    /// `net` with every feature weight multiplied by 4 (wrapping).
    fn times4(mut net: Network) -> Network {
        let w: Vec<i16> = net.ft_w.iter().map(|w| w.wrapping_mul(4)).collect();
        net.ft_w = AlignedI16::new(&w);
        net
    }

    /// i8x4 rows: exact against i16 rows of the same weights (multiples of
    /// 4 up to the limits [-512, 508]), from scratch and incrementally;
    /// auto picks them only when every weight is on the grid and the
    /// narrower i8 does not fit.
    #[test]
    fn ft_store_i8x4_is_exact() {
        let mut base = times4(Network::random_kb(34, 127, 100, KB));
        let mut w = base.ft_w.to_vec();
        (w[0], w[1], w[2]) = (-512, 508, -4);
        base.ft_w = AlignedI16::new(&w);
        assert_eq!(base.ft_kind_for(FT_AUTO), i8x4_auto());
        assert!(base.with_ft_kind(ROW_I8).is_err());
        let net = base.with_ft_kind(ROW_I8X4).unwrap();
        assert_eq!(net.ft_bytes() * 2, base.ft_bytes());
        for f in 0..base.ft_w.len() / H {
            let (r, p) = (base.row(f), <I8x4 as FtRow>::get(&net, f));
            assert!((0..H).all(|i| p.val(i) == r[i]), "row {f}");
        }
        let auto = Network::from_bytes(&base.to_bytes()).unwrap();
        assert_eq!(auto.ft_kind(), i8x4_auto());
        for kind in [ROW_PAIR32] {
            incremental_matches_refresh_net::<Active>(35, Arc::new(base.with_ft_kind(kind).unwrap()));
        }
        let net = Arc::new(net);
        incremental_matches_refresh_net::<Active>(34, net.clone());
        let base = Arc::new(base);
        let mut next = rng(34);
        let mut legal = Vec::new();
        for fen in FENS {
            let mut board = Board::new();
            board.set_fen(fen);
            let (a, b) = (Accumulator::refresh(&net, &board), Accumulator::refresh(&base, &board));
            assert!(a.v == b.v, "{fen}");
            let mut sa = NnueState::<Active>::new(net.clone(), &board);
            let mut sb = NnueState::<Active>::new(base.clone(), &board);
            for ply in 0..40 {
                let n = board.bb.occ_all().count_ones();
                assert_eq!(sa.evaluate(board.side_to_move, n), sb.evaluate(board.side_to_move, n), "{fen} ply {ply}");
                board.generate_legal_moves(false, &mut legal);
                if legal.is_empty() {
                    break;
                }
                let mv = legal[next() as usize % legal.len()];
                sa.push_move(&board, mv);
                sb.push_move(&board, mv);
                board.make_move(mv);
            }
        }
        // Off the grid (one weight not a multiple of 4), or a quarter
        // outside i8: auto keeps i16 rows.
        for bad in [6i16, 512] {
            let mut off = times4(Network::random_kb(35, 127, 100, KB));
            let mut w = off.ft_w.to_vec();
            w[7] = bad;
            off.ft_w = AlignedI16::new(&w);
            assert_eq!(off.ft_kind_for(FT_AUTO), if bad == 6 { i10_auto() } else { ROW_I16 }, "{bad}");
            assert!(off.with_ft_kind(ROW_I8X4).is_err());
        }
    }

    #[test]
    fn bucketed_net_roundtrip_and_size() {
        let net = Network::random_kb(11, 64, 100, 8);
        let bytes = net.to_bytes();
        assert_eq!(bytes.len(), net_bytes(8));
        let head_words = if HEAD { head::HEAD_WORDS } else { 0 };
        assert_eq!(bytes.len(), (8 * 768 * H + H + BUCKETS * (2 * H + 1) + head_words) * 2);
        assert!(Network::from_bytes_kb(&bytes, 8).is_ok());
        assert!(Network::from_bytes_kb(&bytes, 1).is_err());
        let net16 = Network::random_kb(12, 64, 100, 16);
        let bytes16 = net16.to_bytes();
        assert_eq!(bytes16.len(), net_bytes(16));
        assert!(Network::from_bytes_kb(&bytes16, 16).is_ok());
        assert!(Network::from_bytes_kb(&bytes16, 8).is_err());
    }

    #[test]
    fn simd_matches_scalar() {
        let mut next = rng(12345);
        for _ in 0..2000 {
            let mut rand_vec = |range: i32| -> [i16; H] {
                let mut v = [0i16; H];
                for x in v.iter_mut() {
                    *x = ((next() % (2 * range as u64 + 1)) as i32 - range) as i16;
                }
                v
            };
            let src = rand_vec(32767);
            let a0 = rand_vec(32767);
            let a1 = rand_vec(32767);
            let s0 = rand_vec(32767);
            let s1 = rand_vec(32767);
            for (adds, subs) in [(vec![&a0], vec![&s0]), (vec![&a0], vec![&s0, &s1]), (vec![&a0, &a1], vec![&s0, &s1])] {
                let mut o1 = [0i16; H];
                let mut o2 = [0i16; H];
                simd::update(&mut o1, &src, &adds, &subs);
                scalar::update(&mut o2, &src, &adds, &subs);
                assert_eq!(o1, o2);
                // Fused update + output sum (output weights |w| <= 127).
                let w = rand_vec(127);
                let mut o3 = [0i16; H];
                let d = simd::update_dot(&mut o3, &src, &adds, &subs, &w);
                assert_eq!(o3, o2);
                assert_eq!(d, scalar::screlu_dot_wide(&o2, &w));
                // Dual-output update, in place on the first output.
                let (mut o4, mut o5) = (src, [0i16; H]);
                let p = o4.as_mut_ptr();
                // SAFETY: all three pointers cover H i16s.
                unsafe { simd::update_dual(p, o5.as_mut_ptr(), p, &adds, &subs) };
                assert!(o4 == o2 && o5 == o2);
            }
            // Accumulator values around and beyond the clamp range.
            let acc = rand_vec(400);
            let w = rand_vec(127);
            let s = simd::screlu_dot(&acc, &w);
            assert_eq!(s, scalar::screlu_dot(&acc, &w));
            assert_eq!(s as i64, scalar::screlu_dot_wide(&acc, &w));
        }
        // Worst case for the i32 bound: all lanes saturated, |w| = 127.
        let acc = [1000i16; H];
        for w in [[127i16; H], [-127i16; H]] {
            let s = simd::screlu_dot(&acc, &w);
            assert_eq!(s as i64, scalar::screlu_dot_wide(&acc, &w));
            assert_eq!(s, H as i64 * 255 * 255 * w[0] as i64);
        }
    }

    /// The AVX-512 kernels against scalar, called directly (so it holds even
    /// with `RUSTDUCK_NO_AVX512` set); skipped on hosts without AVX-512.
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn avx512_matches_scalar() {
        if !avx512::supported() {
            eprintln!("avx512_matches_scalar: host lacks AVX-512F/BW, skipped");
            return;
        }
        let mut next = rng(777);
        for iter in 0..4000 {
            let mut rand_vec = |range: i32| -> [i16; H] {
                let mut v = [0i16; H];
                for x in v.iter_mut() {
                    *x = ((next() % (2 * range as u64 + 1)) as i32 - range) as i16;
                }
                v
            };
            let src = rand_vec(32767);
            let a0 = rand_vec(32767);
            let a1 = rand_vec(32767);
            let s0 = rand_vec(32767);
            let s1 = rand_vec(32767);
            let w = rand_vec(127);
            for (adds, subs) in [
                (vec![], vec![]),
                (vec![&a0], vec![&s0]),
                (vec![&a0], vec![&s0, &s1]),
                (vec![&a0, &a1], vec![&s0, &s1]),
                (vec![&a0, &a1, &s0, &s1], vec![&a1, &a0, &src, &s1]),
            ] {
                let mut o1 = [0i16; H];
                let mut o2 = [0i16; H];
                let mut o3 = [0i16; H];
                let (mut o4, mut o5) = (src, [0i16; H]);
                scalar::update(&mut o2, &src, &adds, &subs);
                // SAFETY: AVX-512F/BW checked above; all pointers cover H i16s.
                unsafe {
                    avx512::update(&mut o1, &src, &adds, &subs);
                    let d = avx512::update_dot(&mut o3, &src, &adds, &subs, &w);
                    assert_eq!(d, scalar::screlu_dot_wide(&o2, &w));
                    let p = o4.as_mut_ptr();
                    avx512::update_dual(p, o5.as_mut_ptr(), p, &adds, &subs);
                }
                assert!(o1 == o2 && o3 == o2 && o4 == o2 && o5 == o2);
            }
            let acc = rand_vec(if iter % 2 == 0 { 400 } else { 32767 });
            let ww = rand_vec(32767);
            // SAFETY: as above.
            unsafe {
                assert_eq!(avx512::screlu_dot(&acc, &w), scalar::screlu_dot(&acc, &w));
                assert_eq!(avx512::screlu_dot_wide(&acc, &w), scalar::screlu_dot_wide(&acc, &w));
                assert_eq!(avx512::screlu_dot_wide(&acc, &ww), scalar::screlu_dot_wide(&acc, &ww));
            }
        }
        for v in [1000i16, -1000, 255, 0] {
            let acc = [v; H];
            for w in [[127i16; H], [-127i16; H], [32767i16; H], [-32768i16; H]] {
                // SAFETY: as above.
                let wide = unsafe { avx512::screlu_dot_wide(&acc, &w) };
                assert_eq!(wide, scalar::screlu_dot_wide(&acc, &w));
                if (w[0] as i32).abs() <= 127 {
                    assert_eq!(unsafe { avx512::screlu_dot(&acc, &w) }, scalar::screlu_dot(&acc, &w));
                }
            }
        }
    }

    #[test]
    fn rejects_wrong_size() {
        assert!(Network::from_bytes(&[0u8; 10]).is_err());
        assert!(Network::from_bytes(&vec![0u8; NET_BYTES]).is_ok());
    }

    /// Throughput report: `cargo test --release nnue_throughput -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn nnue_throughput() {
        use std::time::Instant;
        let net = Arc::new(Network::random(42, 64, 100));
        let mut board = Board::new();
        board.set_fen(FENS[1]);
        let mut st = NnueState::<Active>::new(net.clone(), &board);
        let n = 200_000;
        let t = Instant::now();
        let mut x = 0i64;
        for _ in 0..n {
            let acc = Accumulator::refresh(&net, &board);
            x += evaluate_acc(&net, std::hint::black_box(&acc), Color::White, 32) as i64;
        }
        let full = n as f64 / t.elapsed().as_secs_f64();
        let mut legal = Vec::new();
        board.generate_legal_moves(false, &mut legal);
        let n = 5_000_000;
        let t = Instant::now();
        for i in 0..n {
            let mv = legal[i % legal.len()];
            st.push_move(&board, mv);
            x += st.evaluate(std::hint::black_box(Color::Black), 32) as i64;
            st.pop();
        }
        let inc = n as f64 / t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..n {
            x += st.evaluate(std::hint::black_box(Color::White), 32) as i64;
        }
        let out_only = n as f64 / t.elapsed().as_secs_f64();
        let t = Instant::now();
        for i in 0..n {
            st.push_move(&board, legal[i % legal.len()]);
            st.materialise();
            st.pop();
        }
        let upd_only = n as f64 / t.elapsed().as_secs_f64();
        println!(
            "nnue: full refresh+eval {:.0}/s, incremental update+eval {:.0}/s, eval only {:.0}/s, update only {:.0}/s ({x})",
            full, inc, out_only, upd_only
        );
    }
}
