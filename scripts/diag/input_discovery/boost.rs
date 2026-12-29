//! Trees over single relations, their leaf values summed over a position's relations: the data choose the products.
//! A relation is an ordered pair of pieces (s, t), described from the view of s's owner; it counts + for the
//! side to move's pieces and - for the other side's. `resid=FILE`: the target, a value a line (fit dump=base).
use super::*;

const A: [(&str, usize, bool); 22] = [
    ("s", 6, false), ("t", 12, false), ("rel", 8, false), ("via", 13, false), ("|dx|", 8, true), ("dy", 15, true),
    ("s.rank", 8, true), ("t.rank", 8, true), ("s.edge", 4, true), ("t.edge", 4, true), ("t.att", 8, true), ("t.def", 8, true),
    ("s.att", 8, true), ("s.def", 8, true), ("s.mob", 6, true), ("t.mob", 6, true), ("t~king t", 8, true), ("t~king s", 8, true),
    ("s~king t", 8, true), ("phase", 9, true), ("to move", 2, false), ("t.n", 6, true),
];
const REL: [&str; 8] = ["none", "attacks", "through own", "through enemy", "next move, safe", "next move, unsafe", "same line", "after a push"];
type E = [u8; 22];

fn entities(p: &Pos, out: &mut Vec<E>) {
    for side in 0..2 {
        let c = if p.raw.white { side } else { 1 - side };
        let (v, _) = view(&p.raw, c);
        let mut mob = [0u8; 64];
        for s in Bits(v.occ) {
            let us = v.b[s] as usize / 6;
            mob[s] = Bits(v.att[s] & !v.side[us]).filter(|&t| v.least[1 - us][t] >= (v.b[s] % 6).max(1)).count().min(5) as u8;
        }
        for s in Bits(v.side[0]) {
            let mut rel = [(0u8, 12u8); 64];
            let code = v.b[s];
            if code != 0 && code != 5 {
                let mut b = v.b;
                b[s] = EMPTY;
                for m in Bits(v.att[s] & !v.side[0]) {
                    let l = v.least[1][m] as usize;
                    if l == 0 { continue; }
                    for t in Bits(attacks(&b, m, code) & v.occ & !(1 << s)) {
                        if l == NOKIND || rel[t].0 == 0 { rel[t] = (if l == NOKIND { 4 } else { 5 }, 12); }
                    }
                }
            }
            if code == 0 && v.b[s + 8] == EMPTY && s < 48 {
                for t in Bits(attacks(&v.b, s + 8, 0) & v.occ) { rel[t] = (7, 12); }
            }
            for &(x, y) in dirs(code) {
                if let (_, Some(f)) = ray(&v.b, s, x, y) {
                    if let (_, Some(g)) = ray(&v.b, f, x, y) {
                        rel[g] = (if v.b[f] < 6 { 2 } else { 3 }, v.b[f]);
                        if let (_, Some(h)) = ray(&v.b, g, x, y) { rel[h] = (6, v.b[f]); }
                    }
                }
            }
            for t in Bits(v.att[s] & v.occ) { rel[t] = (1, 12); }
            for t in Bits(v.occ & !(1 << s)) {
                let us = v.b[t] as usize / 6;
                let edge = |q: usize| (q % 8).min(7 - q % 8) as u8;
                out.push([
                    code, v.b[t], rel[t].0, rel[t].1, (s % 8).abs_diff(t % 8) as u8, (t / 8 + 7 - s / 8) as u8, (s / 8) as u8, (t / 8) as u8, edge(s), edge(t),
                    v.least[1 - us][t], v.least[us][t], v.least[1][s], v.least[0][s], mob[s], mob[t], dist(t, v.k[us]) as u8, dist(t, v.k[0]) as u8,
                    dist(s, v.k[1]) as u8, v.phase as u8, v.stm as u8, v.n[1 - us][t].min(5),
                ]);
            }
        }
    }
}

struct Split { leaf: usize, attr: usize, val: u8, le: bool }
fn hits(s: &Split, e: &E) -> bool {
    if s.le { e[s.attr] <= s.val } else { e[s.attr] == s.val }
}
fn say(s: &Split, yes: bool) -> String {
    let v = match (A[s.attr].0, s.val) {
        ("rel", v) => REL[v as usize].into(),
        ("s" | "t" | "via" | "t.att" | "t.def" | "s.att" | "s.def", v) => ["pawn", "knight", "bishop", "rook", "queen", "king", "PAWN", "KNIGHT", "BISHOP", "ROOK", "QUEEN", "KING", "-"][v as usize].to_string(),
        ("dy", v) => format!("{}", v as i32 - 7),
        (_, v) => v.to_string(),
    };
    format!("{}{}{}", A[s.attr].0, match (s.le, yes) { (true, true) => "<=", (true, false) => ">", (false, true) => "=", _ => "!=" }, v)
}

pub fn run(a: &[String]) {
    let max: usize = opt(a, "max", "120000").parse().unwrap();
    let every = opt(a, "every", "1").parse::<usize>().unwrap();
    let pos: Vec<Pos> = read(&a[0], usize::MAX);
    let res: Vec<f32> = std::fs::read_to_string(opt(a, "resid", "dump.txt")).unwrap().lines().map(|l| l.parse().unwrap()).collect();
    assert_eq!(pos.len(), res.len());
    let pick: Vec<usize> = (0..pos.len()).step_by(every).take(max).collect();
    let (rounds, leaves, lam, rate): (usize, usize, f64, f32) = (
        opt(a, "rounds", "200").parse().unwrap(), opt(a, "leaves", "12").parse().unwrap(), opt(a, "lambda", "300").parse().unwrap(), opt(a, "rate", "0.2").parse().unwrap());
    let ban: Vec<usize> = opt(a, "ban", "").split(',').filter_map(|n| A.iter().position(|x| x.0 == n)).collect();
    let mut es: Vec<E> = vec![];
    let mut off = vec![0usize];
    let mut half = vec![];
    for &i in &pick {
        let p = &pos[i];
        entities(p, &mut es);
        off.push(es.len());
        half.push(p.raw.white);
    }
    let y: Vec<f32> = pick.iter().map(|&i| res[i]).collect();
    let train: Vec<bool> = pick.iter().map(|&i| fold_of(pos[i].game, 5) != 0).collect();
    let mut pred = vec![0f32; y.len()];
    let mut credit: HashMap<String, (f64, f64, usize)> = HashMap::new();
    let nt = threads();
    let step = y.len().div_ceil(nt);
    println!("# {} positions, {} relations", y.len(), es.len());
    // Bins: one per value (equal) or per threshold (at most).
    let mut at = vec![0usize];
    for x in A { at.push(at.last().unwrap() + x.1); }
    let bins = *at.last().unwrap();
    for round in 0..rounds {
        let inbag: Vec<bool> = (0..y.len()).map(|i| train[i] && mix(i as u64 * 1000 + round as u64) % 4 == 0).collect();
        let mut leaf = vec![0u8; es.len()];
        let mut splits: Vec<Split> = vec![];
        // Per leaf: its best split, found when the leaf was made.
        let mut open: Vec<(f64, Split)> = vec![];
        let find = |l: usize, leaf: &[u8]| -> (f64, Split) {
            let parts: Vec<(Vec<[f64; 3]>, [f64; 2])> = std::thread::scope(|s| {
                let h: Vec<_> = (0..nt).map(|c| {
                    let (es, off, y, pred, inbag, at) = (&es, &off, &y, &pred, &inbag, &at);
                    s.spawn(move || {
                        let mut h = vec![[0f64; 3]; bins];
                        let mut tot = [0f64; 2];
                        let mut x = vec![0f32; bins];
                        for i in (c * step).min(y.len())..((c + 1) * step).min(y.len()) {
                            if !inbag[i] { continue; }
                            let mut xl = 0f32;
                            for k in off[i]..off[i + 1] {
                                if leaf[k] as usize != l { continue; }
                                let e = &es[k];
                                let sg = if e[20] == 1 { 1. } else { -1. };
                                xl += sg;
                                for (q, w) in e.iter().enumerate() { x[at[q] + *w as usize] += sg; }
                            }
                            let r = (y[i] - pred[i]) as f64;
                            tot[0] += r * xl as f64;
                            tot[1] += (xl * xl) as f64;
                            for q in 0..A.len() {
                                let mut run = 0f32;
                                for b in at[q]..at[q + 1] {
                                    let mut v = x[b];
                                    x[b] = 0.;
                                    if A[q].2 { run += v; v = run; }
                                    if v != 0. {
                                        h[b][0] += r * v as f64;
                                        h[b][1] += (v * v) as f64;
                                        h[b][2] += (v * xl) as f64;
                                    }
                                }
                            }
                        }
                        (h, tot)
                    })
                }).collect();
                h.into_iter().map(|h| h.join().unwrap()).collect()
            });
            let mut h = vec![[0f64; 3]; bins];
            let mut tot = [0f64; 2];
            for (g, t) in &parts {
                for (a, b) in h.iter_mut().zip(g) { for k in 0..3 { a[k] += b[k]; } }
                tot[0] += t[0];
                tot[1] += t[1];
            }
            let mut best = (0f64, Split { leaf: l, attr: 0, val: 0, le: false });
            for q in (0..A.len()).filter(|q| !ban.contains(q)) {
                for b in at[q]..at[q + 1] - A[q].2 as usize {
                    let (g, hh) = (h[b][0], h[b][1]);
                    let rest = tot[1] - 2. * h[b][2] + hh;
                    if hh < 200. || rest < 200. { continue; }
                    let gain = g * g / (hh + lam) + (tot[0] - g).powi(2) / (rest + lam) - tot[0] * tot[0] / (tot[1] + lam);
                    if gain > best.0 { best = (gain, Split { leaf: l, attr: q, val: (b - at[q]) as u8, le: A[q].2 }); }
                }
            }
            best
        };
        open.push(find(0, &leaf));
        while splits.len() + 1 < leaves {
            let Some(b) = (0..open.len()).max_by(|&a, &b| open[a].0.total_cmp(&open[b].0)).filter(|&b| open[b].0 > 0.) else { break };
            let l = open[b].1.leaf;
            let new = splits.len() as u8 + 1;
            let s = std::mem::replace(&mut open[b], (0., Split { leaf: l, attr: 0, val: 0, le: false })).1;
            std::thread::scope(|sc| {
                let step = es.len().div_ceil(nt);
                for (c, part) in leaf.chunks_mut(step).enumerate() {
                    let (es, s) = (&es, &s);
                    sc.spawn(move || for (k, x) in part.iter_mut().enumerate() {
                        if *x as usize == s.leaf && hits(s, &es[c * step + k]) { *x = new; }
                    });
                }
            });
            splits.push(s);
            open[b] = find(l, &leaf);
            open.push(find(new as usize, &leaf));
        }
        // Leaf values together, by ridge.
        let n = splits.len() + 1;
        let row = |i: usize| -> Vec<f64> {
            let mut x = vec![0f64; n];
            for k in off[i]..off[i + 1] { x[leaf[k] as usize] += if es[k][20] == 1 { 1. } else { -1. }; }
            x
        };
        let mut m = vec![vec![0f64; n + 1]; n];
        for i in (0..y.len()).filter(|&i| inbag[i]) {
            let x = row(i);
            for p in 0..n { for q in 0..n { m[p][q] += x[p] * x[q]; } m[p][n] += x[p] * (y[i] - pred[i]) as f64; }
        }
        let rhs: Vec<f64> = m.iter().map(|r| r[n]).collect();
        for p in 0..n { m[p][p] += lam; }
        for p in 0..n {
            let d = m[p][p];
            for q in p..=n { m[p][q] /= d; }
            for r in 0..n { if r != p { let f = m[r][p]; if f != 0. { for q in p..=n { m[r][q] -= f * m[p][q]; } } } }
        }
        let w: Vec<f64> = m.iter().map(|r| r[n]).collect();
        for i in 0..y.len() { pred[i] += rate * row(i).iter().zip(&w).map(|(a, b)| a * b).sum::<f64>() as f32; }
        // Who earned it: each leaf's path.
        for l in 0..n {
            let mut path = vec![];
            let mut cur = l;
            for (k, s) in splits.iter().enumerate().rev() {
                if k + 1 == cur { path.push(say(s, true)); cur = s.leaf; } else if s.leaf == cur { path.push(say(s, false)); }
            }
            path.sort();
            let e = credit.entry(path.join(" & ")).or_default();
            e.0 += w[l] * rhs[l] * rate as f64;
            e.1 += w[l] * rate as f64;
            e.2 += 1;
        }
        if round % 10 == 9 || round + 1 == rounds {
            let sc = |t: bool| {
                let (mut a, mut b) = (0f64, 0f64);
                for i in (0..y.len()).filter(|&i| train[i] == t) { a += (y[i] as f64).powi(2); b += (y[i] as f64).powi(2) - ((y[i] - pred[i]) as f64).powi(2); }
                100. * b / a
            };
            println!("round {} trained {:.2}% held out {:.2}%", round + 1, sc(true), sc(false));
        }
    }
    let mut c: Vec<_> = credit.into_iter().collect();
    c.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
    let mut attr: HashMap<&str, f64> = HashMap::new();
    for (p, v) in &c { for x in A { if p.split(" & ").any(|q| q.starts_with(x.0) && q[x.0.len()..].starts_with(['<', '>', '=', '!'])) { *attr.entry(x.0).or_default() += v.0; } } }
    let mut t: Vec<_> = attr.into_iter().collect();
    t.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("credit by attribute: {}", t.iter().map(|(n, v)| format!("{n} {v:.1}")).collect::<Vec<_>>().join(", "));
    for (p, v) in c.iter().take(40) { println!("{:8.2} {:+.4} x{} {p}", v.0, v.1, v.2); }
}
