//! Studies of a finished net without training (docs/net-pairs-2027-01-01.md, section 6).
//!
//! `fit-groups --net N --king-buckets K --val F [--val F2] [--pair-labels FILE:NAMES]... [--threads 2] [--only NAME,NAME]`: what rows for a group of facts could take off the loss of the
//! frozen net, each group alone: least squares in 64 directions of the free columns, fitted on four fifths of the positions of `--fit F` (each from another game), held back
//! like K cases (K chosen on the last fifth). `--val` is split by game: on one half the groups are ranked;
//! with `--confirm NAMES` the named groups are fitted again and read on the other half, which nothing else looks at. Errors from whole games. `shuffled`: the same with the facts of another position with as many men.
//!
//! `rel-groups --net N --king-buckets K --val F [--val F2] --labels L --sets S [--every 8] [--threads 2]`: L: for each relation row a small number
//! (u16); S: lines `name n n n ...`. What the net loses when the sums of these rows are replaced by their mean over all positions of the same side and output bucket.
use crate::{allpairs, hot, pairs, *};
use std::path::{Path, PathBuf};

struct Args<'a>(&'a [String]);
impl Args<'_> {
    fn all(&self, n: &str) -> Vec<String> {
        self.0.iter().enumerate().filter(|a| a.1 == n).map(|(i, _)| self.0[i + 1].clone()).collect()
    }
    fn get(&self, n: &str) -> Option<String> {
        self.all(n).pop()
    }
    fn num(&self, n: &str, d: usize) -> usize {
        self.get(n).map_or(d, |x| x.parse().unwrap())
    }
}
fn threads<T: Send, R: Send>(v: Vec<T>, n: usize, f: impl Fn(Vec<T>) -> R + Sync) -> Vec<R> {
    let (mut parts, size, mut it) = (Vec::new(), v.len().div_ceil(n).max(1), v.into_iter());
    loop {
        let p: Vec<T> = it.by_ref().take(size).collect();
        if p.is_empty() {
            break;
        }
        parts.push(p);
    }
    std::thread::scope(|s| {
        let h: Vec<_> = parts.into_iter().map(|p| s.spawn(|| f(p))).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    })
}
fn err(o: f32, t: f32, f: f32) -> f64 {
    ((sigmoid(o * f) - t) as f64).powi(2)
}
/// The output scale that is best for (output, target).
fn scale(x: &[(f32, f32)]) -> f32 {
    (70..130).map(|k| k as f32 / 100.0).min_by(|a, b| x.iter().map(|p| err(p.0, p.1, *a)).sum::<f64>().total_cmp(&x.iter().map(|p| err(p.0, p.1, *b)).sum::<f64>())).unwrap()
}

pub fn cmd_rel_groups(args: &[String]) {
    let a = Args(args);
    let kl = KingLayout::by_name(&a.get("--king-buckets").unwrap());
    let net = PathBuf::from(a.get("--net").unwrap());
    let (p, sh) = load_net(&net, 8, kl.kb());
    let (h, wd, every, nt) = (sh.h, rel::width(sh.h), a.num("--every", 8), a.num("--threads", 2));
    let label: Vec<u16> = std::fs::read(a.get("--labels").unwrap()).unwrap().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    assert_eq!(label.len(), rel::FULL);
    let g = *label.iter().max().unwrap() as usize + 1;
    let sets: Vec<(String, Vec<usize>)> = std::fs::read_to_string(a.get("--sets").unwrap()).unwrap().lines().map(|l| l.split_once('\t').unwrap()).map(|(n, v)| (n.into(), v.split(' ').map(|x| x.parse().unwrap()).collect())).collect();
    let recs: Vec<Rec> = a.all("--val").iter().flat_map(|f| read_recs(Path::new(f)).into_iter().step_by(every)).collect();
    println!("{} positions, {g} groups, {} sets, H {h}, rows of {wd}", recs.len(), sets.len());
    let w = &p[sh.rel_off()..sh.len()];
    // Sums of each group for both sides: [group][side][wd].
    let sums = |s: &Sample, out: &mut [f32]| {
        out.fill(0.0);
        let mut r = rel::Rels::NONE;
        rel::fill(s, &mut r);
        for side in 0..2 {
            for &f in &r.f[side][..r.tri] {
                let at = (label[f as usize] as usize * 2 + side) * wd;
                out[at..at + wd].iter_mut().zip(&w[f as usize * wd..]).for_each(|(a, b)| *a += *b);
            }
        }
    };
    let parts = threads(recs.clone(), nt, |rs| {
        let (mut m, mut n, mut x) = (vec![0.0f64; 8 * g * 2 * wd], [0u64; 8], vec![0.0f32; g * 2 * wd]);
        for r in &rs {
            let s = decode(r, 0.5, 8, false, kl);
            sums(&s, &mut x);
            m[s.bucket * g * 2 * wd..][..x.len()].iter_mut().zip(&x).for_each(|(a, b)| *a += *b as f64);
            n[s.bucket] += 1;
        }
        (m, n)
    });
    let mut mean = vec![0.0f64; 8 * g * 2 * wd];
    let mut n = [0u64; 8];
    for (m, k) in parts {
        mean.iter_mut().zip(m).for_each(|(a, b)| *a += b);
        n.iter_mut().zip(k).for_each(|(a, b)| *a += b);
    }
    for b in 0..8 {
        mean[b * g * 2 * wd..(b + 1) * g * 2 * wd].iter_mut().for_each(|x| *x /= n[b].max(1) as f64);
    }
    let out: Vec<(f32, f32, Vec<f32>)> = threads(recs, nt, |rs| {
        let (mut acc, mut x, mut o) = (vec![0.0f32; 2 * h], vec![0.0f32; g * 2 * wd], Vec::new());
        for r in &rs {
            let s = decode(r, 0.5, 8, false, kl);
            let all = forward(&p, sh, &s, &mut acc);
            sums(&s, &mut x);
            let m = &mean[s.bucket * g * 2 * wd..][..g * 2 * wd];
            let v = sets.iter().map(|(_, q)| {
                let mut c = acc.clone();
                for &k in q {
                    for side in 0..2 {
                        for j in 0..wd {
                            let i = (k * 2 + side) * wd + j;
                            c[side * h + j / (wd / 2) * (h / 2) + j % (wd / 2)] += m[i] as f32 - x[i];
                        }
                    }
                }
                after_acc(&p, sh, &s, &c)
            }).collect();
            o.push((s.target, all, v));
        }
        o
    }).into_iter().flatten().collect();
    let f = scale(&out.iter().map(|x| (x.1, x.0)).collect::<Vec<_>>());
    let base = out.iter().map(|x| err(x.1, x.0, f)).sum::<f64>();
    println!("loss {:.6} at scale {f}", base / out.len() as f64);
    for (k, (name, _)) in sets.iter().enumerate() {
        // At its own best scale too: a net without the group would have one.
        let fk = scale(&out.iter().map(|x| (x.2[k], x.0)).collect::<Vec<_>>());
        let d: Vec<f64> = out.chunks(512).map(|c| c.iter().map(|x| err(x.2[k], x.0, fk) - err(x.1, x.0, f)).sum()).collect();
        let (s, m) = (d.iter().sum::<f64>(), d.iter().sum::<f64>() / d.len() as f64);
        let e = d.iter().map(|x| (x - m).powi(2)).sum::<f64>().sqrt();
        println!("{name}\t{:.3}\t{:.3}", 100.0 * s / base, 196.0 * e / base);
    }
}


/// d output / d accumulators (2H) of a pairwise-skip net.
fn slopes(p: &[f32], sh: Shape, s: &Sample, acc: &[f32], j: &mut [f32]) {
    let h = sh.h;
    let mut scr = [0.0f32; HS];
    head_fwd_acc(p, sh, s.bucket, acc, None, &mut scr, &s.t[..s.nt]);
    head_backward(p, sh, s.bucket, 1.0, &mut scr);
    let (ow, w1, dz) = (&p[sh.out_w() + s.bucket * 2 * h..][..2 * h], head_offs(sh, s.bucket)[0], &scr[H1 + H2..2 * H1 + H2]);
    for i in 0..2 * h {
        let x = acc[i];
        let (pi, partner) = pw_lane(h, i);
        let e: f32 = (0..H1).map(|k| dz[k] * q_w1(p[w1 + k * h + pi])).sum();
        j[i] = pw_dacc(x, ow[i] * 2.0 * x.clamp(0.0, 1.0), e, acc[partner].clamp(0.0, 1.0));
    }
}

/// A group: its name, and its facts on a board as one side sees it.
type Facts = Box<dyn Fn(&[[u64; 6]; 2], &mut Vec<u32>) + Sync>;
fn men(bb: &[[u64; 6]; 2]) -> ([u8; 64], u64) {
    let (mut k, mut occ) = ([0xFF; 64], 0);
    for c in 0..2 {
        for q in 0..6 {
            let mut x = bb[c][q];
            occ |= x;
            while x != 0 {
                k[x.trailing_zeros() as usize] = (c * 6 + q) as u8;
                x &= x - 1;
            }
        }
    }
    (k, occ)
}
fn triples(class: (bool, bool)) -> Facts {
    Box::new(move |bb, out| {
        let (k, occ) = men(bb);
        for c in 0..2 {
            for q in 2..5 {
                let mut x = bb[c][q];
                while x != 0 {
                    let a = x.trailing_zeros() as usize;
                    x &= x - 1;
                    for (df, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                        if q == 2 && df * dr == 0 || q == 3 && df * dr != 0 {
                            continue;
                        }
                        let (mut f, mut r, mut hit) = ((a % 8) as i32 + df, (a / 8) as i32 + dr, [0usize; 2]);
                        let mut n = 0;
                        while (0..8).contains(&f) && (0..8).contains(&r) && n < 2 {
                            let s = (r * 8 + f) as usize;
                            if occ >> s & 1 == 1 {
                                hit[n] = s;
                                n += 1;
                            }
                            (f, r) = (f + df, r + dr);
                        }
                        let of = |s: usize| (k[s] as usize / 6, k[s] as usize % 6);
                        if n == 2 && (of(hit[0]).0 != c, of(hit[1]).0 != c) == class {
                            out.push(rel::xray_index((c, q), of(hit[0]), of(hit[1]), hit[0]) as u32);
                        }
                    }
                }
            }
        }
    })
}
struct Row {
    /// Error t - p, slope dp/do at the best scale, output, target.
    e: f32,
    s: f32,
    o: f32,
    t: f32,
    part: u8,
    z: [[f32; D]; 2],
}
const D: usize = 64;

pub fn cmd_fit_groups(args: &[String]) {
    let a = Args(args);
    let kl = KingLayout::by_name(&a.get("--king-buckets").unwrap());
    let (p, sh) = load_net(&PathBuf::from(a.get("--net").unwrap()), 8, kl.kb());
    let (h, nt) = (sh.h, a.num("--threads", 2));
    let (fit, mut recs) = (a.all("--fit").iter().flat_map(|f| read_recs(Path::new(f))).collect::<Vec<Rec>>(), Vec::new());
    let fits = fit.len();
    recs.extend(fit);
    recs.extend(a.all("--val").iter().flat_map(|f| read_recs(Path::new(f))));
    // Games: a new one starts where there are more men than before.
    let count = |r: &Rec| u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones();
    let (mut game, mut last, mut id) = (Vec::with_capacity(recs.len()), 0, 0u64);
    for r in &recs {
        id += (count(r) > last) as u64;
        last = count(r);
        game.push(id);
    }
    let part = |i: usize| if i >= fits { 2 + (game[i].wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as u8 % 2 } else { (i % 5 == 4) as u8 };
    let confirm: Option<Vec<String>> = a.get("--confirm").map(|x| x.split(';').map(String::from).collect());
    let read = if confirm.is_some() { 3u8 } else { 2 };
    // The columns that relations do not feed, in both halves.
    let free: Vec<usize> = (0..h).filter(|i| i % (h / 2) >= rel::width(h) / 2).collect();
    let n = free.len();
    let idx: Vec<usize> = (0..recs.len()).collect();
    let jac = |r: &Rec, acc: &mut [f32], j: &mut [f32]| {
        let s = decode(r, 0.5, 8, false, kl);
        let o = forward(&p, sh, &s, acc);
        slopes(&p, sh, &s, acc, j);
        (o, s.target)
    };
    let f = {
        let some = threads((0..fits).filter(|&i| part(i) == 0).step_by(23).collect(), nt, |v| v.into_iter().map(|i| { let s = decode(&recs[i], 0.5, 8, false, kl); (forward(&p, sh, &s, &mut vec![0.0; 2 * h]), s.target) }).collect::<Vec<_>>());
        scale(&some.concat())
    };
    // The directions in which the output reacts most: orthogonal iteration on E[s^2 J J'], from positions of the fitting part.
    let m = threads(idx.iter().copied().filter(|&i| part(i) == 0).step_by(41).collect(), nt, |v| {
        let (mut m, mut acc, mut j) = (vec![0.0f32; n * n], vec![0.0; 2 * h], vec![0.0; 2 * h]);
        for i in v {
            let (o, _) = jac(&recs[i], &mut acc, &mut j);
            let q = sigmoid(o * f);
            let s = q * (1.0 - q);
            for side in 0..2 {
                let x: Vec<f32> = free.iter().map(|&c| s * j[side * h + c]).collect();
                for (r, &u) in x.iter().enumerate().filter(|u| *u.1 != 0.0) {
                    m[r * n..(r + 1) * n].iter_mut().zip(&x).for_each(|(a, b)| *a += u * b);
                }
            }
        }
        m
    }).into_iter().reduce(|mut a, b| { a.iter_mut().zip(b).for_each(|(x, y)| *x += y); a }).unwrap();
    let mut rng = Rng::new(5);
    let mut u: Vec<Vec<f32>> = (0..D).map(|_| (0..n).map(|_| rng.uniform(1.0)).collect()).collect();
    for it in 0..40 {
        for x in &mut u {
            let y: Vec<f32> = if it == 0 { x.clone() } else { (0..n).map(|r| m[r * n..(r + 1) * n].iter().zip(x.iter()).map(|(a, b)| a * b).sum()).collect() };
            *x = y;
        }
        for i in 0..D {
            let (before, rest) = u.split_at_mut(i);
            let x = &mut rest[0];
            for y in before.iter() {
                let d: f32 = x.iter().zip(y).map(|(a, b)| a * b).sum();
                x.iter_mut().zip(y).for_each(|(a, b)| *a -= d * b);
            }
            let l = x.iter().map(|a| a * a).sum::<f32>().sqrt().max(1e-30);
            x.iter_mut().for_each(|a| *a /= l);
        }
    }
    let (kept, all) = (u.iter().map(|x| (0..n).map(|r| x[r] * m[r * n..(r + 1) * n].iter().zip(x).map(|(a, b)| a * b).sum::<f32>()).sum::<f32>()).sum::<f32>(), (0..n).map(|i| m[i * n + i]).sum::<f32>());
    // Filled in place: millions of rows, which must not exist twice.
    let mut rows: Vec<Row> = (0..recs.len()).map(|_| Row { e: 0.0, s: 0.0, o: 0.0, t: 0.0, part: 0, z: [[0.0; D]; 2] }).collect();
    let size = rows.len().div_ceil(nt);
    let (jac, u, free, part) = (&jac, &u, &free, &part);
    let (game, recs) = (&game, &recs);
    std::thread::scope(|sc| rows.chunks_mut(size).enumerate().for_each(|(c, v)| drop(sc.spawn(move || {
        let (mut acc, mut j) = (vec![0.0; 2 * h], vec![0.0; 2 * h]);
        for (q, row) in v.iter_mut().enumerate() {
            let i = c * size + q;
            let (o, t) = jac(&recs[i], &mut acc, &mut j);
            let q = sigmoid(o * f);
            let z = [0, 1].map(|side| std::array::from_fn(|k| free.iter().zip(&u[k]).map(|(&c, x)| j[side * h + c] * x).sum()));
            *row = Row { e: t - q, s: f * q * (1.0 - q), o, t, part: part(i), z };
        }
    }))));
    let judged = rows.iter().filter(|r| r.part == read).count();
    let base = [1, read].map(|k| rows.iter().filter(|r| r.part == k).map(|r| err(r.o, r.t, f)).sum::<f64>());
    println!("{} positions, {judged} of them judged, {id} games in all, {fits} positions to fit on, loss {:.6} at scale {f}; {D} of {n} directions hold {:.1}% of the slopes", rows.len(), base[1] / judged as f64, 100.0 * kept / all);
    // Another position with as many men, at least 3,000 further on.
    let donor: Vec<u32> = {
        let (mut next, mut d) = (vec![Vec::<u32>::new(); 33], vec![0; recs.len()]);
        for (i, r) in recs.iter().enumerate() {
            next[count(r) as usize].push(i as u32);
        }
        for v in &next {
            for (k, &i) in v.iter().enumerate() {
                d[i as usize] = v[(k + 3000) % v.len()];
            }
        }
        d
    };
    let mut groups: Vec<(String, Facts)> = vec![
        ("pawn pairs near".into(), Box::new(|bb, out| {
            let mut q: Vec<usize> = Vec::new();
            for c in 0..2 {
                let mut x = bb[c][0];
                while x != 0 {
                    q.push(x.trailing_zeros() as usize - 8 + 48 * c);
                    x &= x - 1;
                }
            }
            for i in 0..q.len() {
                for k in i + 1..q.len() {
                    if pairs::counts(q[i], q[k], false) {
                        out.push((q[i] * 96 + q[k]) as u32);
                    }
                }
            }
        })),
        ("through own, own behind".into(), triples((false, false))), ("through own, enemy behind".into(), triples((false, true))),
        ("through enemy, own behind".into(), triples((true, false))), ("through enemy, enemy behind".into(), triples((true, true))),
    ];
    for (name, bit) in [("file facts", 1u8), ("king zone", 2), ("mobility", 4), ("loose pieces", 8)] {
        groups.push((name.into(), Box::new(move |bb, out| hot::each(bit, bb, |x| out.push(x as u32)))));
    }
    for l in a.all("--pair-labels") {
        let (file, names) = l.split_once(':').unwrap();
        let t: std::sync::Arc<Vec<u16>> = std::sync::Arc::new(std::fs::read(file).unwrap().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect());
        for (g, name) in std::fs::read_to_string(names).unwrap().lines().enumerate() {
            let t = t.clone();
            groups.push((name.into(), Box::new(move |bb, out| allpairs::each(bb, |id| if t[id] as usize == g { out.push((id / 3) as u32) }))));
        }
    }
    let only: Option<Vec<String>> = confirm.or_else(|| a.get("--only").map(|x| x.split(';').map(String::from).collect()));
    only.iter().flatten().for_each(|n| assert!(groups.iter().any(|g| g.0 == *n), "no group {n}"));
    let shuffled = args.iter().any(|x| x == "shuffled");
    for (name, facts) in groups.iter().filter(|g| only.as_ref().is_none_or(|o| o.contains(&g.0))) {
        // Facts by position and side, numbered densely.
        let lists = threads((0..recs.len()).collect(), nt, |v: Vec<usize>| {
            let (mut off, mut l) = (Vec::with_capacity(2 * v.len()), Vec::new());
            for i in v {
                let r = &recs[if shuffled { donor[i] as usize } else { i }];
                for side in 0..2 {
                    facts(&hot::seen(r, side), &mut l);
                    off.push(l.len() as u32);
                }
            }
            (off, l)
        });
        let (mut off, mut list) = (vec![0u32], Vec::new());
        for (o, l) in lists {
            let at = list.len() as u32;
            off.extend(o.iter().map(|x| x + at));
            list.extend(l);
        }
        let mut num = vec![u32::MAX; list.iter().max().map_or(0, |&x| x as usize + 1)];
        let mut k = 0;
        for x in &mut list {
            let y = &mut num[*x as usize];
            if *y == u32::MAX {
                *y = k;
                k += 1;
            }
            *x = *y;
        }
        let k = k as usize;
        let of = |i: usize, side: usize| &list[off[2 * i + side] as usize..off[2 * i + side + 1] as usize];
        let change = |w: &[f32], i: usize, r: &Row| -> f32 {
            (0..2).map(|side| of(i, side).iter().map(|&x| w[x as usize * D..(x as usize + 1) * D].iter().zip(&r.z[side]).map(|(a, b)| a * b).sum::<f32>()).sum::<f32>()).sum()
        };
        // Sum over the fitting positions of v(i) times their facts' slopes; the thread parts are added in order.
        let back = |v: &(dyn Fn(usize, &Row) -> f32 + Sync)| -> Vec<f32> {
            threads((0..rows.len()).collect(), nt, |q: Vec<usize>| {
                let mut g = vec![0.0f32; k * D];
                for i in q {
                    let r = &rows[i];
                    if r.part != 0 || of(i, 0).is_empty() && of(i, 1).is_empty() {
                        continue;
                    }
                    let c = v(i, r);
                    for side in 0..2 {
                        for &x in of(i, side) {
                            g[x as usize * D..(x as usize + 1) * D].iter_mut().zip(&r.z[side]).for_each(|(a, b)| *a += c * b);
                        }
                    }
                }
                g
            }).into_iter().reduce(|mut a, b| { a.iter_mut().zip(b).for_each(|(x, y)| *x += y); a }).unwrap()
        };
        let mut cases = vec![0.0f32; k];
        let mut mk = [0.0f64; D];
        let mut seen = 0.0;
        for (i, r) in rows.iter().enumerate().filter(|r| r.1.part == 0) {
            (0..2).for_each(|side| of(i, side).iter().for_each(|&x| cases[x as usize] += 1.0));
            (0..D).for_each(|d| mk[d] += (r.s * r.s * (r.z[0][d].powi(2) + r.z[1][d].powi(2)) / 2.0) as f64);
            seen += 1.0;
        }
        let mk: Vec<f32> = mk.iter().map(|x| (x / seen) as f32).collect();
        let b = back(&|_, r| r.s * r.e);
        let loss = |w: &[f32], part: u8| -> Vec<(f64, f64)> {
            threads((0..rows.len()).collect(), nt, |q: Vec<usize>| q.into_iter().filter(|&i| rows[i].part == part).map(|i| { let r = &rows[i]; (err(r.o, r.t, f), err(r.o + change(w, i, r), r.t, f)) }).collect::<Vec<_>>()).concat()
        };
        let mut best: Option<(f64, f32, Vec<f32>)> = None;
        let mut w = vec![0.0f32; k * D];
        // From the strongest on, each from where the last one ended.
        for hold in [1e7f32, 1e6, 1e5, 1e4, 1e3] {
            let diag = |x: usize| (cases[x / D] + hold) * mk[x % D];
            let mut r = b.clone();
            if w.iter().any(|x| *x != 0.0) {
                let q = back(&|i, r| r.s * r.s * change(&w, i, r));
                (0..k * D).for_each(|i| r[i] -= q[i] + hold * mk[i % D] * w[i]);
            }
            let mut z: Vec<f32> = r.iter().enumerate().map(|(i, x)| x / diag(i)).collect();
            let mut d = z.clone();
            let mut rz: f64 = r.iter().zip(&z).map(|(a, b)| (a * b) as f64).sum();
            for _ in 0..6 {
                let mut q = back(&|i, r| r.s * r.s * change(&d, i, r));
                q.iter_mut().enumerate().for_each(|(i, x)| *x += hold * mk[i % D] * d[i]);
                let al = (rz / d.iter().zip(&q).map(|(a, b)| (a * b) as f64).sum::<f64>().max(1e-30)) as f32;
                w.iter_mut().zip(&d).for_each(|(a, b)| *a += al * b);
                r.iter_mut().zip(&q).for_each(|(a, b)| *a -= al * b);
                z = r.iter().enumerate().map(|(i, x)| x / diag(i)).collect();
                let new: f64 = r.iter().zip(&z).map(|(a, b)| (a * b) as f64).sum();
                let be = (new / rz.max(1e-30)) as f32;
                rz = new;
                d.iter_mut().zip(&z).for_each(|(a, b)| *a = b + be * *a);
            }
            let g: f64 = loss(&w, 1).iter().map(|x| x.0 - x.1).sum::<f64>() / base[0];
            if best.as_ref().is_none_or(|x| g > x.0) {
                best = Some((g, hold, w.clone()));
            }
            eprintln!("  {name} K {hold}: {:.3}% on the part that chooses", 100.0 * g);
        }
        let (tuned, hold, w) = best.unwrap();
        let d: Vec<f64> = {
            let mut by: std::collections::BTreeMap<u64, f64> = Default::default();
            let at = (0..rows.len()).filter(|&i| rows[i].part == read);
            at.zip(loss(&w, read)).for_each(|(i, x)| *by.entry(game[i]).or_default() += x.0 - x.1);
            by.into_values().collect()
        };
        let (s, m) = (d.iter().sum::<f64>(), d.iter().sum::<f64>() / d.len() as f64);
        let e = d.iter().map(|x| (x - m).powi(2)).sum::<f64>().sqrt();
        println!("{name}\t{:.3}\t{:.3}\t{:.3}\t{hold}\t{k}\t{:.2}", 100.0 * s / base[1], 196.0 * e / base[1], 100.0 * tuned, list.len() as f64 / 2.0 / rows.len() as f64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The slopes against differences of the output.
    #[test]
    fn slopes_are_the_outputs() {
        let sh = Shape { h: 64, buckets: 8, kb: 1, hd: 3 };
        let mut rng = Rng::new(3);
        let mut p = init_params(sh, &mut rng);
        p[sh.ft_b()..sh.out_w()].fill(0.3);
        NO_QAT.with(|c| c.set(true));
        let (recs, _) = crate::tests::test_recs(6);
        for r in &recs {
            let s = decode(r, 0.5, 8, false, NO_BUCKETS);
            let (mut acc, mut j) = (vec![0.0; 128], vec![0.0; 128]);
            forward(&p, sh, &s, &mut acc);
            slopes(&p, sh, &s, &acc, &mut j);
            for i in (0..128).step_by(5) {
                let mut o = [0.0; 2];
                for (o, e) in o.iter_mut().zip([2e-3, -2e-3]) {
                    let mut c = acc.clone();
                    c[i] += e;
                    *o = after_acc(&p, sh, &s, &c);
                }
                let num = (o[0] - o[1]) / 4e-3;
                assert!((num - j[i]).abs() < 1e-3 + 0.05 * num.abs(), "{i}: {num} {}", j[i]);
            }
        }
        NO_QAT.with(|c| c.set(false));
    }
}
