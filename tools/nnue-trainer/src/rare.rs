//! `rel-rare --net A --net B --data F... --total T [--per 200000] --val F... [--king-buckets kb64-a] [--lambda 0.5]
//! [--threads 2] [--out F]` with the nets' switches: where net B gains over net A, by how often training has shown the
//! rarest attack relation of a position. What shared rows promise is a gain for relations that are seldom seen.
//!
//! How often: counted in `--per` positions spread evenly over every training file, each file with the share it has in a
//! run of T positions. A position belongs to the class of its rarest relation, of both sides' views. Losses at each net's
//! best scale; ranges from blocks of 4,096 neighbouring positions drawn again. "men alone": the gain a class would have if
//! only the number of men mattered (the gain of every eighth of the men, taken over all positions). `--out`: per position
//! the count (f32) and both losses (f32).
use super::*;

const EDGES: [f64; 6] = [1e4, 1e5, 1e6, 1e7, 1e8, f64::INFINITY];

fn rows(r: &Rec, kl: &KingLayout, mut f: impl FnMut(usize)) {
    let mut x = rel::Rels::NONE;
    rel::fill(&decode(r, 0.5, 8, false, kl), &mut x);
    x.f.iter().flat_map(|s| &s[..x.n]).map(|&i| i as usize).filter(|&i| i < rel::FULL).for_each(&mut f);
}

pub fn cmd_rel_rare(args: &[String]) {
    let (mut nets, mut data, mut vals, mut total, mut per) = (Vec::new(), Vec::new(), Vec::new(), 0.0f64, 200_000u64);
    let (mut kl, mut lambda, mut threads, mut out) = (KingLayout::by_name("kb64-a"), 0.5f32, 2usize, None::<PathBuf>);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut v = || it.next().unwrap_or_else(|| panic!("missing value for {a}")).clone();
        match a.as_str() {
            "--net" => nets.push(PathBuf::from(v())),
            "--data" => data.push(PathBuf::from(v())),
            "--val" => vals.push(PathBuf::from(v())),
            "--total" => total = v().parse().unwrap(),
            "--per" => per = v().parse().unwrap(),
            "--king-buckets" => kl = KingLayout::by_name(&v()),
            "--lambda" => lambda = v().parse().unwrap(),
            "--threads" => threads = v().parse().unwrap(),
            "--out" => out = Some(PathBuf::from(v())),
            _ => panic!("rel-rare: {a}"),
        }
    }
    assert!(nets.len() == 2 && !data.is_empty() && !vals.is_empty() && total > 0.0 && rel::mode() == 2, "rel-rare: two --net, --data, --val, --total, --rel full");
    // Counts, file by file on a few threads.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: Vec<(f64, f64, Vec<u32>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads).map(|_| sc.spawn(|| {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(f) = data.get(i) else { return mine };
                let (mut n, mut c) = (0u64, vec![0u32; rel::FULL]);
                let size = sample_file(f, per, |r| {
                    n += 1;
                    rows(r, kl, |i| c[i] += 1);
                });
                mine.push((size as f64, n as f64, c));
            }
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let all: f64 = done.iter().map(|d| d.0).sum();
    let mut count = vec![0.0f64; rel::FULL];
    for (size, n, c) in &done {
        let by = total * size / all / n;
        count.iter_mut().zip(c).for_each(|(a, &b)| *a += by * b as f64);
    }
    println!("{} files, {:.1} million positions counted for {:.2} billion read; one sighting stands for about {:.0}", done.len(), done.iter().map(|d| d.1).sum::<f64>() / 1e6, total / 1e9, total / done.iter().map(|d| d.1).sum::<f64>());
    let class = |c: f64| EDGES.iter().position(|&e| c < e).unwrap();
    let recs: Vec<Rec> = vals.iter().flat_map(|v| read_recs(v)).collect();
    let (chunk, mut loss) = (recs.len().div_ceil(threads), Vec::new());
    for net in &nets {
        let (p, sh) = load_net(net, 8, kl.kb());
        let (f, l) = best_scale_loss(&p, sh, kl, &recs, lambda, threads);
        println!("{}: loss {l:.6} at scale {f:.4}", net.display());
        let (p, kl) = (&p, kl);
        loss.push(std::thread::scope(|sc| {
            let hs: Vec<_> = recs.chunks(chunk).map(|part| sc.spawn(move || {
                let mut acc = vec![0.0f32; 2 * sh.h];
                part.iter().map(|r| {
                    let s = decode(r, lambda, sh.buckets, false, kl);
                    (sigmoid((forward(p, sh, &s, &mut acc) as f64 * f) as f32) - s.target).powi(2)
                }).collect::<Vec<f32>>()
            })).collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect::<Vec<f32>>()
        }));
    }
    let mut seen = vec![0.0f64; EDGES.len()];
    let least: Vec<f32> = recs.iter().map(|r| {
        let mut m = f32::MAX;
        rows(r, kl, |i| {
            m = m.min(count[i] as f32);
            seen[class(count[i])] += 1.0;
        });
        m
    }).collect();
    let men = |r: &Rec| (u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones() as usize - 1) / 4;
    let (n, k, blocks) = (recs.len(), EDGES.len(), recs.len().div_ceil(4096));
    // Per block and class: positions, losses of A and B, and B's if only the men mattered.
    let mut by_men = vec![[0.0f64; 2]; 9];
    (0..n).for_each(|i| (0..2).for_each(|j| by_men[men(&recs[i])][j] += loss[j][i] as f64));
    let mut sums = vec![[0.0f64; 4]; blocks * (k + 1)];
    for i in 0..n {
        let (a, b, m) = (loss[0][i] as f64, loss[1][i] as f64, by_men[men(&recs[i])]);
        for c in [class(least[i] as f64), k] {
            let s = &mut sums[i / 4096 * (k + 1) + c];
            [1.0, a, b, a * m[1] / m[0]].iter().zip(s).for_each(|(x, s)| *s += x);
        }
    }
    let gain = |c: usize, pick: &[usize], j: usize| {
        let (a, b) = pick.iter().map(|&x| &sums[x * (k + 1) + c]).fold((0.0, 0.0), |s, x| (s.0 + x[1], s.1 + x[j]));
        100.0 * (a - b) / a
    };
    let whole: Vec<usize> = (0..blocks).collect();
    let mut rng = Rng::new(1);
    let draws: Vec<Vec<usize>> = (0..1000).map(|_| (0..blocks).map(|_| (rng.next_u64() % blocks as u64) as usize).collect()).collect();
    println!("rarest relation seen | share of positions | of relations | of A's loss | gain of B, 95% | men alone | share of the gain");
    let t: [f64; 2] = [0, 1].map(|j| loss[j].iter().map(|&x| x as f64).sum());
    for c in 0..=k {
        let s = (0..blocks).fold([0.0; 4], |mut s, b| { s.iter_mut().zip(sums[b * (k + 1) + c]).for_each(|(a, x)| *a += x); s });
        if s[0] == 0.0 {
            continue;
        }
        let mut z: Vec<f64> = draws.iter().map(|d| gain(c, d, 2)).filter(|x| x.is_finite()).collect();
        z.sort_by(f64::total_cmp);
        let name = if c == k { "all".into() } else if c + 1 == k { format!("{:.0e} or more", EDGES[c - 1]) } else { format!("under {:.0e}", EDGES[c]) };
        let rels = if c == k { 100.0 } else { 100.0 * seen[c] / seen.iter().sum::<f64>() };
        println!("{name:>14} | {:6.2}% | {rels:6.3}% | {:6.2}% | {:+.2} [{:+.2}, {:+.2}] | {:+.2} | {:5.1}%", 100.0 * s[0] / n as f64, 100.0 * s[1] / t[0], gain(c, &whole, 2), z[z.len() / 40], z[z.len() - 1 - z.len() / 40], gain(c, &whole, 3), 100.0 * (s[1] - s[2]) / (t[0] - t[1]));
    }
    if let Some(o) = out {
        std::fs::write(o, (0..n).flat_map(|i| [least[i], loss[0][i], loss[1][i]]).flat_map(f32::to_le_bytes).collect::<Vec<u8>>()).unwrap();
    }
}
