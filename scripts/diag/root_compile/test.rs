// Measure the pair layer only. Use all 64 channels from both halves.
use std::io::{BufReader, Read};
const D: usize = 64;
type V = [f32; D];
type BB = [[u64; 6]; 2];
type Table = Vec<V>;
fn view(b: &BB, p: usize) -> (Vec<usize>, u64) {
    let flip = if p == 1 { 56 } else { 0 }
        ^ if b[p][5] & 0xf0f0f0f0f0f0f0f0 != 0 {
            7
        } else {
            0
        };
    let mut a = vec![];
    let mut occ = 0;
    for i in 0..12 {
        let mut x = b[(i / 6) ^ p][i % 6];
        while x != 0 {
            let s = x.trailing_zeros() as usize ^ flip;
            x &= x - 1;
            a.push(i * 64 + s);
            occ |= 1 << s;
        }
    }
    (a, occ)
}
fn between(a: usize, b: usize) -> u64 {
    let (x, y) = (a as i32, b as i32);
    let (dx, dy) = (y % 8 - x % 8, y / 8 - x / 8);
    if x == y || (dx != 0 && dy != 0 && dx.abs() != dy.abs()) {
        return 0;
    }
    let s = dx.signum() + dy.signum() * 8;
    let mut t = x + s;
    let mut v = 0;
    while t != y {
        v |= 1 << t;
        t += s;
    }
    v
}
fn plus(a: &mut V, b: &V, k: f32) {
    for i in 0..D {
        a[i] += k * b[i]
    }
}
fn sub(mut a: V, b: V) -> V {
    plus(&mut a, &b, -1.);
    a
}
fn sq(a: V) -> f64 {
    a.iter().map(|x| (*x as f64).powi(2)).sum()
}
fn pair(a: usize, b: usize, o: u64, w: &[V], lines: &[u64]) -> V {
    if a == b || a % 384 < 64 && b % 384 < 64 {
        return [0.; D];
    }
    let (a, b) = (a.min(b), a.max(b));
    let k = (lines[(a % 64) * 64 + b % 64] & o).count_ones().min(2) as usize;
    w[3 * (a * (1535 - a) / 2 + b - a - 1) + k]
}
fn exact(a: &[usize], o: u64, w: &[V], lines: &[u64]) -> V {
    let mut y = [0.; D];
    for (i, &x) in a.iter().enumerate() {
        for &z in &a[..i] {
            plus(&mut y, &pair(x, z, o, w, lines), 1.);
        }
    }
    y
}
struct Sample {
    a: Vec<usize>,
    y: V,
}
fn pred(t: &Table, a: &[usize]) -> V {
    let mut y = t[768];
    for &x in a {
        plus(&mut y, &t[x], 1.)
    }
    y
}
fn fit(t: &mut Table, data: &[Sample], passes: usize) {
    for p in 0..passes {
        for j in 0..data.len() {
            let r = &data[(j * 7919 + p) % data.len()];
            let e = sub(r.y, pred(t, &r.a));
            let k = 0.7 / (1 + r.a.len()) as f32;
            plus(&mut t[768], &e, k);
            for &x in &r.a {
                plus(&mut t[x], &e, k);
            }
        }
    }
}
fn main() {
    let bytes = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    assert_eq!(bytes.len(), 883584 * 64);
    let w: Vec<V> = bytes
        .chunks_exact(64)
        .map(|r| std::array::from_fn(|k| r[k] as i8 as f32))
        .collect();
    let lines: Vec<_> = (0..4096).map(|i| between(i / 64, i % 64)).collect();
    let mut f = BufReader::new(std::fs::File::open("boards.bin").unwrap());
    let mut global = vec![[0.; D]; 769];
    for g in 0..40 {
        let mut n = [0; 4];
        f.read_exact(&mut n).unwrap();
        let n = u32::from_le_bytes(n) as usize;
        let mut boards = vec![[[0; 6]; 2]; n];
        for b in &mut boards {
            for x in b.iter_mut().flatten() {
                let mut buf = [0; 8];
                f.read_exact(&mut buf).unwrap();
                *x = u64::from_le_bytes(buf);
            }
        }
        for p in 0..2 {
            let (a, o) = view(&boards[0], p);
            let root = exact(&a, o, &w, &lines);
            let data: Vec<_> = boards[1..]
                .iter()
                .map(|b| {
                    let (a, o) = view(b, p);
                    let y = exact(&a, o, &w, &lines);
                    Sample { a, y }
                })
                .collect();
            if g < 12 {
                fit(&mut global, &data, 2);
                continue;
            }
            let mut lin = vec![[0.; D]; 769];
            for x in 0..768 {
                for &z in &a {
                    plus(&mut lin[x], &pair(x, z, o, &w, &lines), 1.)
                }
            }
            lin[768] = sub([0.; D], root);
            assert_eq!(pred(&lin, &a), root);
            let mut base = global.clone();
            base[768] = sub(base[768], sub(pred(&base, &a), root));
            let mut models = vec![base, lin.clone()];
            for count in [64, 256, 1024] {
                let mut t = lin.clone();
                fit(&mut t, &data[..count.min(data.len() / 2)], 6);
                models.push(t);
            }
            let mut cold = global.clone();
            fit(&mut cold, &data[..1024.min(data.len() / 2)], 6);
            models.push(cold);
            let early = &data[..1024.min(data.len() / 2)];
            let mut tuned = lin.clone();
            for _ in 0..6 {
                fit(&mut tuned, early, 1);
                for pair in early.windows(2) {
                    let (a, b) = (&pair[0], &pair[1]);
                    let mut edits = vec![];
                    for (u, v, k) in [(a, b, -1.), (b, a, 1.)] {
                        for &x in &u.a {
                            if !v.a.contains(&x) {
                                edits.push((x, k));
                            }
                        }
                    }
                    if !(2..=3).contains(&edits.len()) {
                        continue;
                    }
                    let error = sub(sub(b.y, a.y), sub(pred(&tuned, &b.a), pred(&tuned, &a.a)));
                    for &(x, k) in &edits {
                        plus(&mut tuned[x], &error, k * 0.7 / edits.len() as f32);
                    }
                }
            }
            for r in early {
                let e = sub(r.y, pred(&tuned, &r.a));
                plus(&mut tuned[768], &e, 1. / early.len() as f32);
            }
            models.push(tuned);
            // Costly control: evaluate all changed-pair cross terms exactly
            // with blockers frozen at the root. Equivalent to the quadratic
            // correction to the linear table. Also test first-order occupancy.
            let mut occ_table = vec![[0.; D]; 64];
            for i in 0..64 {
                occ_table[i] = sub(exact(&a, o ^ (1 << i), &w, &lines), root);
            }
            let mut sums = [0.; 30];
            let mut counts = [0usize; 5];
            let mut near = 0;
            let mut prev: Option<(&Sample, Vec<V>)> = None;
            for r in &data[data.len() / 2..] {
                let mut q: Vec<_> = models.iter().map(|t| pred(t, &r.a)).collect();
                let fixed = exact(&r.a, o, &w, &lines);
                let mut changed = r.a.iter().fold(o, |v, x| v ^ (1u64 << (x % 64)));
                let mut correction = [0.; D];
                while changed != 0 {
                    plus(
                        &mut correction,
                        &occ_table[changed.trailing_zeros() as usize],
                        1.,
                    );
                    changed &= changed - 1;
                }
                let mut first = q[1];
                plus(&mut first, &correction, 1.);
                q.push(first);
                q.push(fixed);
                let mut both = fixed;
                plus(&mut both, &correction, 1.);
                q.push(both);
                let removed: Vec<_> = a.iter().copied().filter(|x| !r.a.contains(x)).collect();
                let added: Vec<_> = r.a.iter().copied().filter(|x| !a.contains(x)).collect();
                let (d, b) = (removed.len(), added.len());
                for (v, n) in counts.iter_mut().zip([
                    d,
                    b,
                    d * d.saturating_sub(1) / 2,
                    d * b,
                    b * b.saturating_sub(1) / 2,
                ]) {
                    *v += n;
                }
                let dd = exact(&removed, o, &w, &lines);
                let aa = exact(&added, o, &w, &lines);
                q.push(sub(fixed, aa));
                q.push(sub(fixed, dd));
                let mut cross_only = sub(sub(fixed, aa), dd);
                q.push(cross_only);
                cross_only = q[1];
                plus(&mut cross_only, &dd, 1.);
                plus(&mut cross_only, &aa, 1.);
                q.push(cross_only);
                sums[0] += sq(sub(r.y, root));
                for (j, &v) in q.iter().enumerate() {
                    sums[1 + j] += sq(sub(r.y, v));
                }
                if let Some((last, old)) = prev {
                    let d = r.a.len() + last.a.len()
                        - 2 * r.a.iter().filter(|x| last.a.contains(x)).count();
                    if (2..=3).contains(&d) {
                        near += 1;
                        let y = sub(r.y, last.y);
                        sums[15] += sq(y);
                        for (j, &v) in q.iter().enumerate() {
                            sums[16 + j] += sq(sub(y, sub(v, old[j])));
                        }
                    }
                }
                prev = Some((r, q));
            }
            println!(
                "{g} {p} {} {} {near} {} {}",
                a.len(),
                data.len().div_ceil(2),
                counts.map(|x| x.to_string()).join(" "),
                sums.map(|x| x.to_string()).join(" ")
            );
        }
    }
}
