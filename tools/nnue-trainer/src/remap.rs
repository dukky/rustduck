//! `remap`: a net of one expert layout as the start of another with the same
//! king buckets (`kb16m-s4` -> `kb16m-q4`). Every new row is the mean of the
//! old bands' rows of the same king bucket and feature, weighted by how often
//! each old band supplied it on a sample of training positions. Everything
//! else is copied.
use super::*;

/// Sample positions the band shares of a whole king bucket count for when a
/// row is rare in the sample.
const PRIOR: f64 = 8.0;

/// The FT rows (`ft`, `h` weights each) of layout `from`, remapped to `to`.
pub fn remap_rows(ft: &[f32], h: usize, from: &KingLayout, to: &KingLayout, recs: &[Rec]) -> Vec<f32> {
    assert!(from.buckets == to.buckets && from.mirror == to.mirror, "the king buckets differ");
    let span = to.king_kb() * INPUTS;
    let (nf, nt) = (from.kb() / from.king_kb(), to.kb() / to.king_kb());
    assert_eq!(ft.len(), from.kb() * INPUTS * h);
    // [new row][old band], [new block][old band], [new band][old band].
    let mut rows = vec![0.0f64; nt * span * nf];
    let mut blocks = vec![0.0f64; to.kb() * nf];
    let mut bands = vec![0.0f64; nt * nf];
    for r in recs {
        let (a, b) = (decode(r, 0.5, 1, false, from), decode(r, 0.5, 1, false, to));
        for side in 0..2 {
            let old = a.f[side][0] as usize / span;
            let new = b.f[side][0] as usize;
            blocks[new / INPUTS * nf + old] += 1.0;
            bands[new / span * nf + old] += 1.0;
            for i in 0..a.n {
                assert_eq!(a.f[side][i] as usize % span, b.f[side][i] as usize % span);
                rows[b.f[side][i] as usize * nf + old] += 1.0;
            }
        }
    }
    let share = |c: &[f64]| -> Option<Vec<f64>> {
        let n: f64 = c.iter().sum();
        (n > 0.0).then(|| c.iter().map(|x| x / n).collect())
    };
    let mut out = vec![0.0f32; nt * span * h];
    for (row, dst) in out.chunks_exact_mut(h).enumerate() {
        let (band, block) = (row / span, row / INPUTS);
        let prior = share(&blocks[block * nf..][..nf])
            .or_else(|| share(&bands[band * nf..][..nf]))
            .expect("a band of the new layout has no position in the sample");
        let c = &rows[row * nf..][..nf];
        let n = c.iter().sum::<f64>() + PRIOR;
        for old in 0..nf {
            let w = ((c[old] + PRIOR * prior[old]) / n) as f32;
            if w > 0.0 {
                let src = &ft[(old * span + row % span) * h..][..h];
                dst.iter_mut().zip(src).for_each(|(d, s)| *d += w * s);
            }
        }
    }
    for b in 0..nt {
        let s = share(&bands[b * nf..][..nf]).unwrap();
        println!("band {b}: old bands {}", s.iter().map(|x| format!("{:5.1}%", 100.0 * x)).collect::<Vec<_>>().join(" "));
    }
    out
}

/// `remap --net s4.bin --from kb16m-s4 --king-buckets kb16m-q4 --data <sample> --out q4.bin [--buckets 8]`.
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
    std::fs::write(&out, &bytes).unwrap();
    println!("wrote {} ({} bytes)", out.display(), bytes.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recs() -> Vec<Rec> {
        [
            "r1bqk2r/pp3ppp/2n1pn2/3p4/1b1P4/2NB1N2/PP3PPP/R1BQK2R b KQkq - 0 1 | 30 | 0.5", // full: old 3, new 3
            "3qk3/8/8/8/8/8/8/3QK3 w - - 0 1 | 0 | 0.5",                                       // lone queen: old 1, new 2
            "4k1nr/5ppp/8/8/8/8/5PPP/4K1NR w - - 0 1 | 0 | 0.5",                               // 8, no queen: old 1, new 1
            "4k3/5ppp/8/8/8/8/5PPP/4K1R1 w - - 0 1 | 0 | 0.5",                                 // 0 and 5: old 0, new 0
        ]
        .iter()
        .map(|l| encode(l).unwrap())
        .collect()
    }

    #[test]
    fn same_layout_is_the_identity_and_new_bands_take_the_old_rows() {
        let (s4, q4) = (KingLayout::by_name("kb16m-s4"), KingLayout::by_name("kb16m-q4"));
        let (h, span) = (2, 16 * INPUTS);
        // Row value = old band * 10 + a part that depends on the feature.
        let ft: Vec<f32> = (0..64 * INPUTS * h).map(|i| (i / (span * h)) as f32 * 10.0 + (i % 97) as f32 / 128.0).collect();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let mut all = recs();
        all.push(encode("2rqk1n1/8/8/8/8/8/8/2RQK1N1 w - - 0 1 | 0 | 0.5").unwrap()); // 17: old 2
        assert!(remap_rows(&ft, h, s4, s4, &all).iter().zip(&ft).all(|(a, b)| near(*a, *b)));
        let out = remap_rows(&ft, h, s4, q4, &recs());
        for (new, old) in [0usize, 1, 1, 3].into_iter().enumerate() {
            for i in [0, 1, 12345, span * h - 1] {
                let want = ft[old * span * h + i];
                assert!(near(out[new * span * h + i], want), "band {new}: {} vs {want}", out[new * span * h + i]);
            }
        }
    }
}
