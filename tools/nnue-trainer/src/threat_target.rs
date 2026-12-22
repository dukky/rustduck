//! Threat labels and `--threat-target`: the en-prise mask as a training-only
//! target (docs/archive/threat-target-2026-12-21.md).
//!
//! Label ("en prise", the definition and code of the threat-input branches):
//! a non-king piece attacked by a lower-value enemy piece (P < N = B < R < Q),
//! or attacked by any enemy piece (king included) and defended by none (king
//! included). Plain attack sets on the current occupancy (no x-rays, no pins).

//!
//! Training (`--threat-target W`, pairwise heads, default off): a linear head
//! `z_f = LOGIT * (b_f + sum_i U[f][i] x_i)` on the pairwise head inputs x
//! predicts, for the non-king pieces f on the board of one sample in `EVERY`,
//! whether f is en prise. The training loss gains
//! `W * mean over samples (sum over pieces of binary cross-entropy)`
//! (labelled samples count `EVERY` times); its gradient reaches the feature
//! transformer through x. Loss and val figures printed by `train` stay the
//! eval loss. U and b sit after the net's params in the training vector and
//! in checkpoints; exports never contain them, so the net file is unchanged.

use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

pub const THREAT_FEATURES: usize = 768;
/// One sample in `EVERY` (by its index in the batch) is labelled: the head
/// costs 2-3 passes over `pieces x H` weights per labelled sample.
pub const EVERY: usize = 4;
/// Logit scale: the trainer's weight clip (+-1.98) then allows +-7.9.
pub const LOGIT: f32 = 4.0;
/// Start bias: the base rate of an en-prise piece (2.6%), `ln(p / (1 - p)) / LOGIT`.
pub const BIAS_INIT: f32 = -0.905;

static WEIGHT: AtomicU32 = AtomicU32::new(0);

#[inline(always)]
pub fn weight() -> f32 {
    f32::from_bits(WEIGHT.load(Ordering::Relaxed))
}

#[inline(always)]
pub fn on() -> bool {
    weight() > 0.0
}

pub fn set_weight(w: f32) {
    assert!(w >= 0.0 && w.is_finite(), "--threat-target must be >= 0");
    WEIGHT.store(w.to_bits(), Ordering::Relaxed);
}

/// Feature of a label entry (`Sample::t`).
#[inline(always)]
pub fn feat(t: u16) -> usize {
    (t & 0x7fff) as usize
}

/// Labels sample `i` of a batch, if it is one of the labelled ones.
#[inline]
pub fn label(i: usize, r: &Rec, mirror: bool, s: &mut Sample) {
    if on() && i % EVERY == 0 {
        label_all(r, mirror, s);
    }
}

fn label_all(r: &Rec, mirror: bool, s: &mut Sample) {
    let m = en_prise_mask(r);
    let stm_black = r[27] == 1;
    let (mut o, mut n) = (u64::from_le_bytes(r[..8].try_into().unwrap()), 0usize);
    s.nt = 0;
    while o != 0 && n < 32 {
        let sq = o.trailing_zeros() as u16 ^ if mirror { 7 } else { 0 };
        o &= o - 1;
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        let kind = (nib & 7) as u16;
        if kind < 5 {
            s.t[s.nt] = threat_feature((nib >> 3 == 1) == stm_black, kind, sq, stm_black) | ((m >> n & 1) as u16) << 15;
            s.nt += 1;
        }
        n += 1;
    }
}

/// Logits of the labelled pieces from the head inputs `x(i)`; `dz` gets
/// dLoss/d(logit / LOGIT). Returns the pieces' summed cross-entropy.
pub fn forward(p: &[f32], sh: Shape, s: &Sample, x: impl Fn(usize) -> f32, dz: &mut [f32; 32]) -> f32 {
    let (h, t0) = (sh.h, sh.file_len());
    let mut z = [0.0f32; 32];
    for (z, &t) in z.iter_mut().zip(&s.t[..s.nt]) {
        *z = p[t0 + THREAT_FEATURES * h + feat(t)];
    }
    for i in 0..h {
        let xi = x(i);
        if xi != 0.0 {
            for (z, &t) in z.iter_mut().zip(&s.t[..s.nt]) {
                *z += xi * p[t0 + feat(t) * h + i];
            }
        }
    }
    let g = weight() * EVERY as f32 * LOGIT;
    let mut l = 0.0;
    for ((z, d), &t) in z.iter().zip(dz.iter_mut()).zip(&s.t[..s.nt]) {
        let (y, z) = ((t >> 15) as f32, LOGIT * z);
        *d = g * (sigmoid(z) - y);
        l += z.max(0.0) - z * y + (-z.abs()).exp().ln_1p();
    }
    l
}

/// `e` plus the head's dLoss/dx of head input `i`.
#[inline(always)]
pub fn add_dinput(p: &[f32], sh: Shape, s: &Sample, dz: &[f32; 32], i: usize, mut e: f32) -> f32 {
    let t0 = sh.file_len();
    for (&t, &d) in s.t[..s.nt].iter().zip(dz) {
        e += d * p[t0 + feat(t) * sh.h + i];
    }
    e
}

/// The temporary head's fit on (at most 200k positions of) the validation
/// set: log loss per piece, and against the constant base rate.
pub fn report(p: &[f32], sh: Shape, kl: &KingLayout, val: &[Rec], threads: usize) -> String {
    let val = &val[..val.len().min(200_000)];
    if val.is_empty() {
        return "threat-target: no validation set".into();
    }
    let parts: Vec<(f64, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = val
            .chunks(val.len().div_ceil(threads))
            .map(|part| {
                sc.spawn(move || {
                    let (mut acc, mut dz) = (vec![0.0f32; 2 * sh.h], [0.0f32; 32]);
                    let (mut l, mut n, mut y) = (0.0f64, 0.0f64, 0.0f64);
                    for r in part {
                        let mut s = decode(r, 0.5, sh.buckets, false, kl);
                        label_all(r, false, &mut s);
                        super::forward(p, sh, &s, &mut acc);
                        l += forward(p, sh, &s, |i| pw_at(&acc, sh.h, i), &mut dz) as f64;
                        n += s.nt as f64;
                        y += s.t[..s.nt].iter().filter(|&&t| t >> 15 == 1).count() as f64;
                    }
                    (l, n, y)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let (l, n, y) = parts.iter().fold((0.0, 0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
    let (l, q) = (l / n, y / n);
    let l0 = -(q * q.ln() + (1.0 - q) * (1.0 - q).ln());
    format!("threat-target: val log loss {l:.5} per piece (constant rate {l0:.5}, R2 {:.3})", 1.0 - l / l0)
}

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
            let o = super::forward(p, sh, &s, &mut acc);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        let kl = NO_BUCKETS;
        let lab = |fen: &str, mirror: bool| {
            let r = encode(&format!("{fen} | 0 | 0.5")).unwrap();
            let mut s = decode(&r, 0.0, 8, mirror, kl);
            label_all(&r, mirror, &mut s);
            (s.t[..s.nt].iter().filter(|&&t| t >> 15 == 1).map(|&t| feat(t)).collect::<Vec<_>>(), s.nt)
        };
        // White knight e5 hit by the pawn d6.
        assert_eq!(lab("4k3/8/3p4/4N3/8/8/8/4K3 w - - 0 1", false), (vec![64 + 36], 2));
        assert_eq!(lab("4k3/8/3p4/4N3/8/8/8/4K3 b - - 0 1", false).0, [384 + 64 + (36 ^ 56)]);
        assert_eq!(lab("4k3/8/3p4/4N3/8/8/8/4K3 w - - 0 1", true).0, [64 + (36 ^ 7)]);
        // Rook c3 hit by the knight d5; bishop e3, attacked by nothing, is not.
        assert_eq!(lab("4k3/8/8/3n4/8/2R1B3/3P4/4K3 w - - 0 1", false).0, [192 + 18]);
        // Rook a8 hits the undefended bishop a1 through empty squares; a pawn on a4 blocks it.
        assert_eq!(lab("r3k3/8/8/8/8/8/8/B3K3 w - - 0 1", false).0, [128]);
        assert_eq!(lab("r3k3/8/8/8/P7/8/8/B3K3 w - - 0 1", false).0, [24]);
        // The line set marks exactly the pieces the line decides.
        let ls = |fen: &str| line_set(&encode(&format!("{fen} | 0 | 0.5")).unwrap());
        assert_eq!(ls("r3k3/8/8/8/8/8/8/B3K3 w - - 0 1"), 1);
        assert_eq!(ls("r3k3/8/8/8/P7/8/8/B3K3 w - - 0 1") & 1, 1);
        assert_eq!(ls("4k3/8/3p4/4N3/8/8/8/4K3 w - - 0 1"), 0);
    }

    /// The weight is process-wide, so its tests run in a child process.
    #[test]
    fn head_gradients_batch_and_export() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "threat_target::tests::child", "--ignored", "--test-threads", "1"])
            .env("NNUE_TT_CHILD", "1")
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success() && log.contains("1 passed"), "child failed:\n{log}");
    }

    #[test]
    #[ignore = "run by head_gradients_batch_and_export in a child process"]
    fn child() {
        if std::env::var_os("NNUE_TT_CHILD").is_none() {
            return;
        }
        super::super::tests::threat_target_child();
    }
}
