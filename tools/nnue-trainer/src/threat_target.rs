//! Threat labels and `--threat-target`: the en-prise mask as a training-only
//! target (docs/archive/threat-target-2026-12-21.md).
//!
//! Label ("en prise", the definition and code of the threat-input branches):
//! a non-king piece attacked by a lower-value enemy piece (P < N = B < R < Q),
//! or attacked by any enemy piece (king included) and defended by none (king
//! included). Plain attack sets on the current occupancy (no x-rays, no pins).

use super::*;

const fn leaper_table(d: [(i32, i32); 8]) -> [u64; 64] {
    let mut t = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        let (f, r) = ((sq % 8) as i32, (sq / 8) as i32);
        let mut i = 0;
        while i < 8 {
            let (nf, nr) = (f + d[i].0, r + d[i].1);
            if nf >= 0 && nf < 8 && nr >= 0 && nr < 8 {
                t[sq] |= 1 << (nr * 8 + nf);
            }
            i += 1;
        }
        sq += 1;
    }
    t
}

static KNIGHT_ATT: [u64; 64] = leaper_table([(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)]);
static KING_ATT: [u64; 64] = leaper_table([(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)]);
const DIAG: [(i32, i32); 4] = [(1, 1), (-1, 1), (1, -1), (-1, -1)];
const ORTHO: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

/// Sliding attacks by ray walks (the first blocker is attacked).
fn slide(sq: usize, occ: u64, dirs: &[(i32, i32); 4]) -> u64 {
    let (f0, r0) = ((sq % 8) as i32, (sq / 8) as i32);
    let mut a = 0u64;
    for &(df, dr) in dirs {
        let (mut f, mut r) = (f0 + df, r0 + dr);
        while (0..8).contains(&f) && (0..8).contains(&r) {
            let b = 1u64 << (r * 8 + f);
            a |= b;
            if occ & b != 0 {
                break;
            }
            f += df;
            r += dr;
        }
    }
    a
}

/// Squares attacked by colour `c`'s pieces, per attacker kind.
fn attacks_by_kind(bb: &[[u64; 6]; 2], c: usize, occ: u64) -> [u64; 6] {
    const FILE_A: u64 = 0x0101_0101_0101_0101;
    const FILE_H: u64 = FILE_A << 7;
    let p = &bb[c];
    let pawns = if c == 0 { ((p[0] & !FILE_A) << 7) | ((p[0] & !FILE_H) << 9) } else { ((p[0] & !FILE_A) >> 9) | ((p[0] & !FILE_H) >> 7) };
    let mut a = [pawns, 0, 0, 0, 0, 0];
    for k in 1..6 {
        let mut x = p[k];
        while x != 0 {
            let s = x.trailing_zeros() as usize;
            x &= x - 1;
            a[k] |= match k {
                1 => KNIGHT_ATT[s],
                2 => slide(s, occ, &DIAG),
                3 => slide(s, occ, &ORTHO),
                4 => slide(s, occ, &DIAG) | slide(s, occ, &ORTHO),
                _ => KING_ATT[s],
            };
        }
    }
    a
}

/// En-prise bits of a record's pieces: bit `n` = the record's `n`-th piece
/// (square order, as the nibbles). A property of the position, unchanged by
/// `--mirror` (mirroring maps attacks to attacks).
pub fn en_prise_mask(r: &Rec) -> u32 {
    let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
    let mut bb = [[0u64; 6]; 2];
    let (mut sqs, mut nibs) = ([0u8; 32], [0u8; 32]);
    let (mut o, mut n) = (occ, 0usize);
    while o != 0 && n < 32 {
        let sq = o.trailing_zeros() as u8;
        o &= o - 1;
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        bb[(nib >> 3) as usize & 1][((nib & 7) as usize).min(5)] |= 1 << sq;
        sqs[n] = sq;
        nibs[n] = nib;
        n += 1;
    }
    let att = [attacks_by_kind(&bb, 0, occ), attacks_by_kind(&bb, 1, occ)];
    let all = |a: &[u64; 6]| a[0] | a[1] | a[2] | a[3] | a[4] | a[5];
    let any = [all(&att[0]), all(&att[1])];
    let mut m = 0u32;
    for i in 0..n {
        let (c, k) = ((nibs[i] >> 3) as usize & 1, (nibs[i] & 7) as usize);
        if k >= 5 {
            continue;
        }
        let b = 1u64 << sqs[i];
        let e = &att[1 - c];
        let lower = [0, e[0], e[0], e[0] | e[1] | e[2], e[0] | e[1] | e[2] | e[3]][k];
        if b & (lower | (any[1 - c] & !any[c])) != 0 {
            m |= 1 << i;
        }
    }
    m
}

/// Threat feature of a piece of kind `kind` (0..5, no king) at square `sq`
/// (after `--mirror`): `own` = it belongs to the side to move.
#[inline(always)]
pub fn threat_feature(own: bool, kind: u16, sq: u16, stm_black: bool) -> u16 {
    (if own { 0 } else { 384 }) + kind * 64 + (sq ^ if stm_black { 56 } else { 0 })
}

/// Piece bitboards of a record, by colour and kind, plus the pieces' squares
/// and nibbles in record order.
fn boards(r: &Rec) -> (u64, [[u64; 6]; 2], [u8; 32], [u8; 32], usize) {
    let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
    let mut bb = [[0u64; 6]; 2];
    let (mut sqs, mut nibs) = ([0u8; 32], [0u8; 32]);
    let (mut o, mut n) = (occ, 0usize);
    while o != 0 && n < 32 {
        let sq = o.trailing_zeros() as u8;
        o &= o - 1;
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        bb[(nib >> 3) as usize & 1][((nib & 7) as usize).min(5)] |= 1 << sq;
        sqs[n] = sq;
        nibs[n] = nib;
        n += 1;
    }
    (occ, bb, sqs, nibs, n)
}

/// Probe diagnostics, "line set": pieces that are not en prise through
/// pawns, knights, kings and adjacent sliders alone, but would be if every
/// slider line at distance 2 or more were open. Whether such a piece is en
/// prise is exactly whether something stands in the way.
fn line_set(r: &Rec) -> u32 {
    let (occ, bb, sqs, nibs, n) = boards(r);
    let full = [attacks_by_kind(&bb, 0, occ), attacks_by_kind(&bb, 1, occ)];
    let any = |a: &[u64; 6]| a.iter().fold(0, |x, y| x | y);
    let mut m = 0u32;
    for c in 0..2 {
        // Slider attacks cut to distance 1 (every square blocks) / lines all open.
        let (mut near, mut open) = (full[c], full[c]);
        for k in 2..5 {
            let (mut a, mut b, mut x) = (0u64, 0u64, bb[c][k]);
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                for (dirs, on) in [(&DIAG, k != 3), (&ORTHO, k != 2)] {
                    if on {
                        a |= slide(s, !0, dirs);
                        b |= slide(s, 0, dirs);
                    }
                }
            }
            near[k] = a;
            open[k] = b;
        }
        for i in 0..n {
            let (pc, k) = ((nibs[i] >> 3) as usize & 1, (nibs[i] & 7) as usize);
            if pc == c || k >= 5 {
                continue;
            }
            let b = 1u64 << sqs[i];
            let hit = |e: &[u64; 6]| {
                let lower = [0, e[0], e[0], e[0] | e[1] | e[2], e[0] | e[1] | e[2] | e[3]][k];
                b & (lower | (any(e) & !any(&full[pc]))) != 0
            };
            if !hit(&near) && hit(&open) {
                m |= 1 << i;
            }
        }
    }
    m
}

/// `threat-probe-dump --net N --data F --buckets B --king-buckets L --out DIR`:
/// per position, what the probes of the shipped net need (raw little-endian
/// arrays, one file each): the head inputs (0..127), z1 before its
/// activation, the linear output, the net output, targets, pieces, the
/// en-prise mask and the line set, and a game number (a new game starts
/// where the piece count rises; datagen writes whole games in order).
/// Without `--net`: pieces, labels and game numbers only.
pub fn cmd_probe_dump(args: &[String]) {
    let (mut net, mut data, mut out, mut buckets, mut kl) = (None, None, None, 8usize, NO_BUCKETS);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = it.next().unwrap_or_else(|| panic!("missing value for {a}"));
        match a.as_str() {
            "--net" => net = Some(PathBuf::from(v)),
            "--data" => data = Some(PathBuf::from(v)),
            "--out" => out = Some(PathBuf::from(v)),
            "--buckets" => buckets = v.parse().unwrap(),
            "--king-buckets" => kl = KingLayout::by_name(v),
            other => panic!("unknown option {other}"),
        }
    }
    let net = net.map(|n: PathBuf| load_net(&n, buckets, kl.kb()));
    assert!(net.as_ref().is_none_or(|n| n.1.pw()), "a pairwise head is needed");
    let recs = read_recs(&data.expect("--data"));
    let dir = out.expect("--out");
    std::fs::create_dir_all(&dir).unwrap();
    let open = |n: &str| BufWriter::with_capacity(1 << 20, File::create(dir.join(n)).unwrap());
    let mut f: Vec<_> = ["hin.u8", "z1.f32", "out.f32", "piece.u16", "mask.u32", "meta.u32"].iter().map(|n| open(n)).collect();
    let (mut acc, mut hin) = net.as_ref().map_or((vec![], vec![]), |(_, sh)| (vec![0.0f32; 2 * sh.h], vec![0u8; sh.h]));
    let (mut game, mut last, mut loss) = (0u32, 0usize, 0.0f64);
    for r in &recs {
        let s = decode(r, 0.5, buckets, false, kl);
        if s.n > last && last > 0 {
            game += 1;
        }
        last = s.n;
        if let Some((p, sh)) = &net {
            let sh = *sh;
            let o = forward(p, sh, &s, &mut acc);
            loss += ((sigmoid(o) - s.target) as f64).powi(2);
            let mut scr = [0.0f32; HS];
            let head = head_fwd_acc(p, sh, s.bucket, &acc, None, &mut scr);
            for (i, x) in hin.iter_mut().enumerate() {
                *x = (pw_at(&acc, sh.h, i) * PW_QX).round() as u8;
            }
            f[0].write_all(&hin).unwrap();
            for z in &scr[..H1] {
                f[1].write_all(&z.to_le_bytes()).unwrap();
            }
            for x in [o, o - head, s.target, decode(r, 1.0, buckets, false, kl).target] {
                f[2].write_all(&x.to_le_bytes()).unwrap();
            }
        }
        let stm_black = r[27] == 1;
        let (_, _, sqs, nibs, n) = boards(r);
        let mut pc = [u16::MAX; 32];
        for i in 0..n {
            pc[i] = threat_feature((nibs[i] >> 3 == 1) == stm_black, (nibs[i] & 7) as u16, sqs[i] as u16, stm_black);
        }
        for x in pc {
            f[3].write_all(&x.to_le_bytes()).unwrap();
        }
        for x in [en_prise_mask(r), line_set(r)] {
            f[4].write_all(&x.to_le_bytes()).unwrap();
        }
        for x in [n as u32, s.bucket as u32, game] {
            f[5].write_all(&x.to_le_bytes()).unwrap();
        }
    }
    println!("{} positions, {} games, net loss {:.6}", recs.len(), game + 1, loss / recs.len() as f64);
    // The head's small layers, for the correction fits.
    if let Some((p, sh)) = &net {
        let mut h = open("head.f32");
        for b in 0..sh.buckets {
            let w2 = head_offs(*sh, b)[2];
            for x in &p[w2..w2 + H2 * H1 + H2 + H2 + 1] {
                h.write_all(&x.to_le_bytes()).unwrap();
            }
        }
    }
}
