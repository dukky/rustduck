import sys; sys.path.insert(0,'WORKDIR'); from var import *
def s6(d):
    p=d+'/src/main.rs'
    rep(p,"            let line = BETWEEN[k][s];\n","            let line = crate::bitboard::between(k, s);\n"); rep(p,"use crate::bitboard::{BETWEEN, empty_bishop","use crate::bitboard::{empty_bishop")
    p=d+'/src/bitboard.rs'
    rep(p,"/// The sliders among `diag` and `ortho`",'''/// `BETWEEN`, worked out.
#[inline(always)]
pub(crate) fn between(a: usize, b: usize) -> u64 {
    // By 1 for a common file, 2 for a common rank, 0 and 3 for the diagonals: the step, and the squares of such steps from a1 on.
    const LINES: [(u32, u64); 4] = [(7, 0x0102_0408_1020_4081 | 1), (8, 0x0101_0101_0101_0101), (1, !0), (9, 0x8040_2010_0804_0201)];
    let (low, high) = (a.min(b) as u32 & 63, a.max(b) as u32 & 63);
    let (file, rank) = ((low ^ high) & 7 == 0, (low ^ high) < 8);
    let (step, line) = LINES[if file { 1 } else if rank { 2 } else { (((low & 7) < (high & 7)) as usize) * 3 }];
    (line << step).wrapping_shl(low) & !(!0 << high)
}

/// The sliders among `diag` and `ortho`''')
variant('s5'); variant('s6',s6)
