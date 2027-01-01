//! Input-bucket layouts read from a file (`--king-buckets file:PATH`), for
//! studies only: no checkpoints, one such layout a process.
//! The file: `EXTRA BLOCKS`, then for every value of the extra fact, without
//! and with a faced queen, for each faced non-pawn material 0..=40, the block
//! of the king's 32 squares (files a-d, rank 1 first).
//! EXTRA, the second fact: 0 none; 1 own queen on the board; 2 the enemy king
//! on the other wing; 3 two or more pairs of pawns head to head; 4 own
//! non-pawn material of 16 or more; 5 a coin by the board (no information).
use super::*;
use std::sync::OnceLock;

/// `KingLayout::experts` of such a layout.
pub const MARK: u8 = 255;

pub struct Table {
    extra: u8,
    pub kb: usize,
    blocks: Vec<u8>,
}
static TABLE: OnceLock<Table> = OnceLock::new();
static LAYOUT: KingLayout = KingLayout { name: "file", buckets: [0; 64], mirror: true, experts: MARK, per_side: true, route: None, queen_route: None };

pub fn get() -> &'static Table {
    TABLE.get().unwrap()
}

pub fn layout(path: &Path) -> &'static KingLayout {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut v = text.split_whitespace().map(|x| x.parse::<usize>().unwrap());
    let (extra, kb) = (v.next().unwrap() as u8, v.next().unwrap());
    let blocks: Vec<u8> = v.map(|b| { assert!(b < kb); b as u8 }).collect();
    assert_eq!(blocks.len(), if extra == 0 { 1 } else { 2 } * 2 * 41 * 32);
    TABLE.get_or_init(|| Table { extra, kb, blocks });
    &LAYOUT
}

impl Table {
    /// `own`, `foe`: king squares from the side's view, mirrored; `mine`, `faced`: sums of `FACED`.
    #[inline]
    pub fn block(&self, r: &Rec, own: u16, foe: u16, mine: usize, faced: usize) -> u32 {
        let e = match self.extra {
            0 => false,
            1 => mine >= QUEEN_UNIT,
            2 => foe & 7 >= 4,
            3 => rams(r) >= 2,
            4 => mine % QUEEN_UNIT >= 16,
            _ => (u64::from_le_bytes(r[8..16].try_into().unwrap()) ^ u64::from_le_bytes(r[..8].try_into().unwrap())).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 63 != 0,
        };
        let (q, m) = (faced >= QUEEN_UNIT, (faced % QUEEN_UNIT).min(40));
        let k = (own >> 3) as usize * 4 + (own & 7) as usize;
        self.blocks[(((e as usize * 2) + q as usize) * 41 + m) * 32 + k] as u32
    }
}

/// Pairs of pawns head to head.
fn rams(r: &Rec) -> u32 {
    let (mut occ, mut n, mut p) = (u64::from_le_bytes(r[..8].try_into().unwrap()), 0, [0u64; 2]);
    while occ != 0 {
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        if nib & 7 == 0 {
            p[(nib >> 3) as usize] |= occ & occ.wrapping_neg();
        }
        occ &= occ - 1;
        n += 1;
    }
    (p[0] << 8 & p[1]).count_ones()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A file that spells out `kb64-a` decodes as the built-in layout does.
    #[test]
    fn file_of_a_known_layout() {
        let a = KingLayout::by_name("kb64-a");
        let mut t = String::from("0 64\n");
        for q in [0, QUEEN_UNIT] {
            for m in 0..41 {
                for k in 0..32u16 {
                    t += &format!("{} ", a.routed(k / 4 * 8 + k % 4, q + m).unwrap());
                }
            }
        }
        let path = std::env::temp_dir().join(format!("table-{}.txt", std::process::id()));
        std::fs::write(&path, t).unwrap();
        let f = KingLayout::by_name(&format!("file:{}", path.display()));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(f.kb(), 64);
        for fen in ["r1bq1rk1/pp2bppp/2n1pn2/3p4/3P4/2NBPN2/PP3PPP/R1BQ1RK1 b - - 0 9", "8/5pk1/6p1/8/3R4/6P1/r4PK1/8 w - - 0 1", "2kr4/ppp5/8/8/8/5N2/PPP3Q1/6K1 w - - 0 1"] {
            let r = encode(&format!("{fen} | 0 | 0.5")).unwrap();
            for m in [false, true] {
                let (x, y) = (decode(&r, 0.5, 8, m, a), decode(&r, 0.5, 8, m, f));
                assert_eq!((x.f, x.kflip), (y.f, y.kflip), "{fen} {m}");
            }
        }
    }
}
