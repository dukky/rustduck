//! Threat inputs into the head's first layer (experimental, off unless a
//! threat file is loaded with `setoption name ThreatFile value <path|zero>`).
//!
//! Feature set "en prise", stm-relative: for every non-king piece of either
//! side, one bit if it is attacked by a lower-value enemy piece
//! (P < N = B < R < Q) or attacked by any enemy piece and defended by none.
//! Plain attack sets on the current occupancy (no x-rays, no pins).
//! Index: `rel * 384 + kind * 64 + (sq ^ flip)`, rel 0 = the side to move's
//! pieces, flip = 56 when Black is to move. 768 rows, of which 640 can fire.
//!
//! Each active feature adds one row of `H1` i32 values to the head's L1
//! pre-activations (z1, in z1 integer units), so the cost per eval is the
//! mask plus a few vector adds; the main accumulator is untouched.
//!
//! Threat file: 768 * H1 little-endian i16 words in trainer units at
//! `HEAD_Q` (8192 = 1.0 of z1), row-major by feature. `zero` = all-zero
//! rows (speed measurements: identical tree, full cost).

use crate::bitboard::{bishop_attacks, rook_attacks, BoardBB, KING_ATTACKS, KNIGHT_ATTACKS};
use crate::nnue::head::H1;
use std::sync::atomic::{AtomicPtr, Ordering};

pub(crate) const FEATURES: usize = 768;
pub(crate) type Rows = Vec<[i32; H1]>;

static ROWS: AtomicPtr<Rows> = AtomicPtr::new(std::ptr::null_mut());

/// The loaded threat rows, if any.
#[inline(always)]
pub(crate) fn rows() -> Option<&'static Rows> {
    let p = ROWS.load(Ordering::Acquire);
    // SAFETY: set only by `install`, from a leaked Box that is never freed.
    if p.is_null() { None } else { Some(unsafe { &*p }) }
}

/// Replace the threat rows (None = threats off). Old rows are leaked on
/// purpose: a search thread may still hold a reference (a few hundred KB
/// per load, loads are rare).
pub(crate) fn install(rows: Option<Rows>) {
    let p = rows.map(|r| Box::into_raw(Box::new(r))).unwrap_or(std::ptr::null_mut());
    ROWS.store(p, Ordering::Release);
}

/// `zero` or a path to a threat file.
pub(crate) fn load(spec: &str) -> Result<Rows, String> {
    if spec.eq_ignore_ascii_case("zero") {
        return Ok(vec![[0; H1]; FEATURES]);
    }
    let bytes = std::fs::read(spec).map_err(|e| format!("cannot read {spec}: {e}"))?;
    load_bytes(&bytes)
}

/// Threat rows built into the binary (`net/threats.bin`, the rows of the embedded net).
pub(crate) const EMBEDDED_THREATS: &[u8] = include_bytes!("../net/threats.bin");

/// Threat rows from file contents (the `load` format).
pub(crate) fn load_bytes(bytes: &[u8]) -> Result<Rows, String> {
    if bytes.len() != FEATURES * H1 * 2 {
        return Err(format!("threat file is {} bytes, expected {}", bytes.len(), FEATURES * H1 * 2));
    }
    let mut out = vec![[0i32; H1]; FEATURES];
    for (i, c) in bytes.chunks_exact(2).enumerate() {
        let w = i16::from_le_bytes([c[0], c[1]]) as f64 / crate::nnue::head::HEAD_Q as f64;
        out[i / H1][i % H1] = (w * crate::nnue::head::Z1_DIV as f64).round() as i32;
    }
    Ok(out)
}

#[inline(always)]
fn attack_maps(p: &[u64; 6], white: bool, occ: u64) -> [u64; 4] {
    const NOT_A: u64 = 0xfefe_fefe_fefe_fefe;
    const NOT_H: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    let pawn = if white { ((p[0] << 7) & NOT_H) | ((p[0] << 9) & NOT_A) } else { ((p[0] >> 9) & NOT_H) | ((p[0] >> 7) & NOT_A) };
    let mut minor = pawn;
    let mut b = p[1];
    while b != 0 {
        minor |= KNIGHT_ATTACKS[b.trailing_zeros() as usize];
        b &= b - 1;
    }
    let mut b = p[2];
    while b != 0 {
        minor |= bishop_attacks(b.trailing_zeros() as usize, occ);
        b &= b - 1;
    }
    let mut rook = minor;
    let mut b = p[3];
    while b != 0 {
        rook |= rook_attacks(b.trailing_zeros() as usize, occ);
        b &= b - 1;
    }
    let mut all = rook;
    let mut b = p[4];
    while b != 0 {
        let s = b.trailing_zeros() as usize;
        all |= bishop_attacks(s, occ) | rook_attacks(s, occ);
        b &= b - 1;
    }
    if p[5] != 0 {
        all |= KING_ATTACKS[p[5].trailing_zeros() as usize];
    }
    // [pawn, pawn|minor, pawn|minor|rook, everything]
    [pawn, minor, rook, all]
}

/// En-prise pieces of White (`[0]`) and Black (`[1]`), kings excluded.
#[inline(always)]
pub(crate) fn en_prise(bb: &BoardBB) -> [u64; 2] {
    let occ = bb.occ_all();
    let a = [attack_maps(&bb.pieces[0], true, occ), attack_maps(&bb.pieces[1], false, occ)];
    let mut out = [0u64; 2];
    for c in 0..2 {
        let e = &a[1 - c];
        let own = &bb.pieces[c];
        let lower = ((own[1] | own[2]) & e[0]) | (own[3] & e[1]) | (own[4] & e[2]);
        let loose = bb.occ[c] & !own[5] & e[3] & !a[c][3];
        out[c] = lower | loose;
    }
    out
}

/// Features kept per position (the trainer's `MAX_THREATS`).
pub(crate) const MAX_THREATS: usize = 16;

/// Active feature indices for side to move `stm` (0 = White) into `out`,
/// in ascending square order (the trainer's record order), at most
/// `MAX_THREATS`; returns the count.
#[inline(always)]
pub(crate) fn features(bb: &BoardBB, stm: usize, out: &mut [u16; MAX_THREATS]) -> usize {
    let m = en_prise(bb);
    let mut all = m[0] | m[1];
    let flip = if stm == 0 { 0 } else { 56 };
    let mut n = 0;
    while all != 0 && n < MAX_THREATS {
        let sq = all.trailing_zeros() as usize;
        all &= all - 1;
        let c = if m[0] >> sq & 1 == 1 { 0 } else { 1 };
        let kind = (0..5).find(|&k| bb.pieces[c][k] >> sq & 1 == 1).unwrap_or(0);
        let rel = (c != stm) as usize;
        out[n] = (rel * 384 + kind * 64 + (sq ^ flip)) as u16;
        n += 1;
    }
    n
}

/// The z1 offset for this position: the sum of the active features' rows.
/// Returns false (and leaves `off` alone) when no feature is active.
#[inline(always)]
pub(crate) fn offset(rows: &Rows, bb: &BoardBB, stm: usize, off: &mut [i32; H1]) -> bool {
    let m = en_prise(bb);
    let total = (m[0] | m[1]).count_ones() as usize;
    if total == 0 {
        return false;
    }
    let add = |off: &mut [i32; H1], r: &[i32; H1]| {
        for k in 0..H1 {
            off[k] = off[k].wrapping_add(r[k]);
        }
    };
    *off = [0; H1];
    if total > MAX_THREATS {
        // Rare: keep the trainer's first MAX_THREATS in square order.
        let mut f = [0u16; MAX_THREATS];
        let n = features(bb, stm, &mut f);
        for &i in &f[..n] {
            add(off, &rows[i as usize]);
        }
        return true;
    }
    // Order is irrelevant when all are kept: walk per colour and kind.
    let flip = if stm == 0 { 0 } else { 56 };
    for c in 0..2 {
        let base = ((c != stm) as usize) * 384;
        for k in 0..5 {
            let mut x = m[c] & bb.pieces[c][k];
            while x != 0 {
                let sq = x.trailing_zeros() as usize;
                x &= x - 1;
                add(off, &rows[base + k * 64 + (sq ^ flip)]);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Naive reference: per piece, scan every enemy piece for an attack.
    fn naive(board: &crate::Board) -> [u64; 2] {
        let bb = &board.bb;
        let occ = bb.occ_all();
        let value = |k: usize| [1, 3, 3, 5, 9, 100][k];
        let attacks = |c: usize, k: usize, s: usize| -> u64 {
            let bit = 1u64 << s;
            match k {
                0 => attack_maps(&{ let mut p = [0u64; 6]; p[0] = bit; p }, c == 0, occ)[0],
                1 => KNIGHT_ATTACKS[s],
                2 => bishop_attacks(s, occ),
                3 => rook_attacks(s, occ),
                4 => bishop_attacks(s, occ) | rook_attacks(s, occ),
                _ => KING_ATTACKS[s],
            }
        };
        let mut out = [0u64; 2];
        for c in 0..2 {
            for k in 0..5 {
                let mut b = bb.pieces[c][k];
                while b != 0 {
                    let s = b.trailing_zeros() as usize;
                    let (mut lower, mut att, mut def) = (false, false, false);
                    for k2 in 0..6 {
                        let mut e = bb.pieces[1 - c][k2];
                        while e != 0 {
                            let es = e.trailing_zeros() as usize;
                            if attacks(1 - c, k2, es) >> s & 1 == 1 {
                                att = true;
                                if value(k2) < value(k) {
                                    lower = true;
                                }
                            }
                            e &= e - 1;
                        }
                        let mut d = bb.pieces[c][k2];
                        while d != 0 {
                            let ds = d.trailing_zeros() as usize;
                            if ds != s && attacks(c, k2, ds) >> s & 1 == 1 {
                                def = true;
                            }
                            d &= d - 1;
                        }
                    }
                    if lower || (att && !def) {
                        out[c] |= 1u64 << s;
                    }
                    b &= b - 1;
                }
            }
        }
        out
    }

    #[test]
    fn en_prise_matches_naive_on_random_games() {
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        for game in 0..200 {
            let mut board = crate::Board::new();
            board.set_startpos();
            let mut moves = Vec::new();
            for ply in 0..120 {
                assert_eq!(en_prise(&board.bb), naive(&board), "game {game} ply {ply}");
                board.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let mv = moves[(rng % moves.len() as u64) as usize];
                board.make_move(mv);
            }
        }
    }

    #[test]
    fn features_are_stm_relative() {
        // White knight on e5 attacked by a black pawn on d6; Black to move sees it as "theirs".
        let mut w = crate::Board::new();
        w.set_fen("4k3/8/3p4/4N3/8/8/8/4K3 w - - 0 1");
        let mut f = [0u16; MAX_THREATS];
        let n = features(&w.bb, 0, &mut f);
        assert_eq!(&f[..n], &[(64 + 36) as u16]);
        let n = features(&w.bb, 1, &mut f);
        assert_eq!(&f[..n], &[(384 + 64 + (36 ^ 56)) as u16]);
    }
}
