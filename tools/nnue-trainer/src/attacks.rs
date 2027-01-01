//! Attack sets for the inputs that need them (`--wide`).

use super::{Rec, KING_ATT, KNIGHT_ATT};

const FILE_A: u64 = 0x0101_0101_0101_0101;

/// Pawn attacks; `down`: the pawns move south.
pub fn pawn_attacks(p: u64, down: bool) -> u64 {
    let (l, r) = (p & !FILE_A, p & !(FILE_A << 7));
    if down { l >> 9 | r >> 7 } else { l << 7 | r << 9 }
}

/// The four lines through a square, itself excluded: file, rank, the diagonals.
const LINES: [[u64; 4]; 64] = {
    let mut t = [[0u64; 4]; 64];
    let mut s = 0;
    while s < 64 {
        let mut x = 0;
        while x < 64 {
            let (df, dr) = ((x % 8) as i32 - (s % 8) as i32, (x / 8) as i32 - (s / 8) as i32);
            if x != s {
                if df == 0 { t[s][0] |= 1 << x }
                if dr == 0 { t[s][1] |= 1 << x }
                if df == dr { t[s][2] |= 1 << x }
                if df == -dr { t[s][3] |= 1 << x }
            }
            x += 1;
        }
        s += 1;
    }
    t
};

/// Attacks of a slider on `s` along one line: subtracting the piece's bit
/// twice from the occupancy flips everything up to the first blocker.
#[inline(always)]
fn line(s: usize, m: u64, occ: u64) -> u64 {
    let (o, b) = (occ & m, 1u64 << s);
    (o.wrapping_sub(b << 1) ^ o.reverse_bits().wrapping_sub(b.reverse_bits() << 1).reverse_bits()) & m
}

/// Attacks of a piece of `kind` 1..=5 (knight .. king) on `s`.
#[inline(always)]
pub fn attacks(kind: usize, s: usize, occ: u64) -> u64 {
    let l = &LINES[s];
    let rook = |o| line(s, l[0], o) | line(s, l[1], o);
    let bishop = |o| line(s, l[2], o) | line(s, l[3], o);
    match kind {
        1 => KNIGHT_ATT[s],
        2 => bishop(occ),
        3 => rook(occ),
        4 => bishop(occ) | rook(occ),
        _ => KING_ATT[s],
    }
}

/// A record's pieces, `[colour][kind]`.
pub fn boards(r: &Rec) -> [[u64; 6]; 2] {
    let (mut o, mut n, mut bb) = (u64::from_le_bytes(r[..8].try_into().unwrap()), 0, [[0u64; 6]; 2]);
    while o != 0 && n < 32 {
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        bb[(nib >> 3) as usize][((nib & 7) as usize).min(5)] |= o & o.wrapping_neg();
        o &= o - 1;
        n += 1;
    }
    bb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_match_ray_walks() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for i in 0..20_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let (s, occ) = (i % 64, x & x.rotate_left(17) | 1 << (i % 64));
            assert_eq!(attacks(2, s, occ), crate::slide(s, occ, &crate::DIAG));
            assert_eq!(attacks(3, s, occ), crate::slide(s, occ, &crate::ORTHO));
        }
    }
}
