//! `remap`: a net of one mirrored layout as the start of another
//! (`kb16m-s4` -> `kb64-a`). Every new row is the mean of the old rows of the
//! same feature that it replaces, weighted by how often each old block
//! supplied that feature on a sample of training positions. The king buckets
//! may differ, also between bands. Everything else is copied.
use super::*;

/// Sample positions the shares of the whole block count for when a row is
/// rare in the sample.
const PRIOR: f64 = 8.0;

/// `[new block * from.kb() + old block]`: perspectives of `recs` that read
/// the first in layout `to` and the second in `from`; and the same for every
/// new row, `[new row * from.kb() + old block]`.
fn counts(from: &KingLayout, to: &KingLayout, recs: &[Rec]) -> (Vec<f64>, Vec<f64>) {
    let nf = from.kb();
    let (mut blocks, mut rows) = (vec![0.0f64; to.kb() * nf], vec![0.0f64; to.kb() * INPUTS * nf]);
    for r in recs {
        let (a, b) = (decode(r, 0.5, 1, false, from), decode(r, 0.5, 1, false, to));
        for side in 0..2 {
            let old = a.f[side][0] as usize / INPUTS;
            blocks[b.f[side][0] as usize / INPUTS * nf + old] += 1.0;
            for (&x, &y) in a.f[side][..a.n].iter().zip(&b.f[side][..b.n]) {
                assert_eq!((x as usize / INPUTS, x as usize % INPUTS), (old, y as usize % INPUTS));
                rows[y as usize * nf + old] += 1.0;
            }
        }
    }
    (blocks, rows)
}

/// The FT rows (`ft`, `h` weights each) of layout `from`, remapped to `to`.
/// Every block of `to` must occur in `recs`.
pub fn remap_rows(ft: &[f32], h: usize, from: &KingLayout, to: &KingLayout, recs: &[Rec]) -> Vec<f32> {
    assert!(from.mirror == to.mirror, "one layout is mirrored, the other not");
    let nf = from.kb();
    assert_eq!(ft.len(), nf * INPUTS * h);
    let (blocks, rows) = counts(from, to, recs);
    let mut out = vec![0.0f32; to.kb() * INPUTS * h];
    for (row, dst) in out.chunks_exact_mut(h).enumerate() {
        let (block, feature) = (row / INPUTS, row % INPUTS);
        let prior = &blocks[block * nf..][..nf];
        let seen: f64 = prior.iter().sum();
        if seen == 0.0 {
            continue; // rows of zeros: no position of the sample is there
        }
        let c = &rows[row * nf..][..nf];
        let n = c.iter().sum::<f64>() + PRIOR;
        for old in 0..nf {
            let w = ((c[old] + PRIOR * prior[old] / seen) / n) as f32;
            if w > 0.0 {
                let src = &ft[(old * INPUTS + feature) * h..][..h];
                dst.iter_mut().zip(src).for_each(|(d, s)| *d += w * s);
            }
        }
    }
    for block in 0..to.kb() {
        let c = &blocks[block * nf..][..nf];
        let n: f64 = c.iter().sum();
        let mut s: Vec<(usize, f64)> = c.iter().map(|x| 100.0 * x / n).enumerate().filter(|x| x.1 > 0.0).collect();
        s.sort_by(|a, b| b.1.total_cmp(&a.1));
        let s: Vec<String> = s.iter().map(|(b, x)| format!("{b}:{x:.1}%")).collect();
        println!("block {block:2} ({n:.0} perspectives) from old blocks {}", s.join(" "));
    }
    out
}

/// `remap --net s4.bin --from kb16m-s4 --king-buckets kb64-a --data <sample> --out a.bin [--buckets 8]`.
/// The net is an exported i16 file (`final.bin`, `cont.bin`); so is the output.
pub fn cmd_remap(args: &[String]) {
    let (mut net, mut data, mut out, mut buckets) = (PathBuf::new(), PathBuf::new(), PathBuf::new(), 8usize);
    let (mut from, mut to) = (NO_BUCKETS, NO_BUCKETS);
    assert!(args.len() % 2 == 0, "remap: options come in pairs");
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--net" => net = a[1].clone().into(),
            "--data" => data = a[1].clone().into(),
            "--out" => out = a[1].clone().into(),
            "--buckets" => buckets = a[1].parse().unwrap(),
            "--from" => from = KingLayout::by_name(&a[1]),
            "--king-buckets" => to = KingLayout::by_name(&a[1]),
            o => panic!("unknown option {o}"),
        }
    }
    let (p, sh) = load_net(&net, buckets, from.kb());
    let recs = read_recs(&data);
    println!("remap {} from {} to {}, {} positions", net.display(), from.name, to.name, recs.len());
    let mut q = remap_rows(&p[..sh.ft_b()], sh.h, from, to, &recs);
    q.extend_from_slice(&p[sh.ft_b()..]);
    let bytes = quantize(&q, Shape { kb: to.kb(), ..sh });
    write_net(&out, &bytes, Shape { kb: to.kb(), ..sh });
    println!("wrote {} ({} bytes)", out.display(), bytes.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// White pieces (their kinds by letter) against a bare black king on
    /// every square, so the black perspective faces that material.
    fn faced(pieces: &str) -> Vec<Rec> {
        (0..64usize)
            .map(|k| {
                let mut board = ['1'; 64];
                board[k] = 'k'; // FEN order: rank 8 first
                let free: Vec<usize> = (0..64).filter(|&s| s != k).collect();
                for (c, s) in format!("K{pieces}").chars().zip(free) {
                    board[s] = c;
                }
                let rows: Vec<String> = board.chunks(8).map(|r| r.iter().collect()).collect();
                encode(&format!("{} b - - 0 1 | 0 | 0.5", rows.join("/"))).unwrap()
            })
            .collect()
    }

    /// Material of each band of `kb64-a`, with two edges where it has them.
    const BANDS: [&[&str]; 5] = [&["", "N"], &["R", "NN"], &["RN", "RRBBNN"], &["Q", "QRRBN"], &["QRRBBNN", "QQRR"]];

    /// Rows that say where they come from: `[old block, feature]`.
    fn labelled(kb: usize) -> Vec<f32> {
        (0..kb * INPUTS).flat_map(|r| [(r / INPUTS) as f32, (r % INPUTS) as f32]).collect()
    }

    fn all() -> Vec<Rec> {
        BANDS.iter().flat_map(|b| b.iter().flat_map(|m| faced(m))).collect()
    }

    #[test]
    fn same_layout_is_the_identity() {
        for name in ["kb16m-s4", "kb64-a"] {
            let l = KingLayout::by_name(name);
            let ft = labelled(l.kb());
            let out = remap_rows(&ft, 2, l, l, &all());
            assert!(out.iter().zip(&ft).all(|(a, b)| (a - b).abs() < 1e-2), "{name}");
        }
    }

    /// Against a direct count: each new row is the weighted mean of the old
    /// rows, with the feature kept, whatever the king buckets do.
    #[test]
    fn kb64_a_rows_are_the_weighted_means_of_the_old_rows() {
        let (s4, a) = (KingLayout::by_name("kb16m-s4"), KingLayout::by_name("kb64-a"));
        // Uneven weights: one material of each band twice as often.
        let mut recs = all();
        BANDS.iter().for_each(|b| recs.extend(faced(b[0])));
        let out = remap_rows(&labelled(64), 2, s4, a, &recs);
        // Old block and share of every new block, by hand from the tables.
        let (mut sum, mut n) = (vec![0.0f64; 64], vec![0.0f64; 64]);
        let (mut rows, mut rn) = (vec![0.0f64; 64 * INPUTS], vec![0.0f64; 64 * INPUTS]);
        for r in &recs {
            let (x, y) = (decode(r, 0.5, 1, false, s4), decode(r, 0.5, 1, false, a));
            for side in 0..2 {
                let old = x.f[side][0] as usize / INPUTS;
                let new = y.f[side][0] as usize / INPUTS;
                sum[new] += old as f64;
                n[new] += 1.0;
                for &f in &y.f[side][..y.n] {
                    rows[f as usize] += old as f64;
                    rn[f as usize] += 1.0;
                }
            }
        }
        assert!(n.iter().all(|&x| x > 0.0), "a block without a position");
        let mut mixed = 0;
        for row in 0..64 * INPUTS {
            let b = row / INPUTS;
            let want = (rows[row] + PRIOR * sum[b] / n[b]) / (rn[row] + PRIOR);
            assert!((out[2 * row] as f64 - want).abs() < 1e-3, "row {row}: {} for {want}", out[2 * row]);
            assert!((out[2 * row + 1] - (row % INPUTS) as f32).abs() < 1e-2, "row {row} took another feature");
            mixed += (want.fract() > 0.01) as usize;
        }
        assert!(mixed > 1000, "the test mixes no old blocks");
        // Known sources, king on b1 or g1: faced by 0 or 3 and by 5 or 6 (old
        // band 0), and by a queen and at least 19 more (old band 3).
        for (new, old) in [(1, 1), (17, 1), (56, 49)] {
            assert!((out[2 * new * INPUTS] - old as f32).abs() < 1e-3, "block {new}: {}", out[2 * new * INPUTS]);
        }
    }

    /// A remapped net gives, on positions whose old block supplies the whole
    /// new block, the very evaluation of the old net.
    #[test]
    fn unmixed_positions_keep_their_evaluation() {
        let (s4, a) = (KingLayout::by_name("kb16m-s4"), KingLayout::by_name("kb64-a"));
        let sh = Shape { h: 32, buckets: 8, kb: 64, hd: 2 };
        let p = init_params(sh, &mut Rng::new(3));
        let recs = all();
        let mut q = remap_rows(&p[..sh.ft_b()], sh.h, s4, a, &recs);
        q.extend_from_slice(&p[sh.ft_b()..]);
        let (blocks, _) = counts(s4, a, &recs);
        let pure = |new: usize| blocks[new * 64..][..64].iter().filter(|&&x| x > 0.0).count() == 1;
        let (mut acc, mut same, mut other) = (vec![0.0; 2 * sh.h], 0, 0);
        for r in &recs {
            let (x, y) = (decode(r, 0.5, 8, false, s4), decode(r, 0.5, 8, false, a));
            let (u, v) = (forward(&p, sh, &x, &mut acc), forward(&q, sh, &y, &mut acc));
            if (0..2).all(|s| pure(y.f[s][0] as usize / INPUTS)) {
                assert!((u - v).abs() < 1e-5, "{u} {v}");
                same += 1;
            } else {
                other += ((u - v).abs() > 1e-4) as usize;
            }
        }
        assert!(same > 100 && other > 100, "{same} {other}");
    }
}
