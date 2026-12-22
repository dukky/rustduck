//! Candidate measures from the outputs of dump.rs, one line per net and measure, for scripts/net_screen.py. std only:
//!     metrics <set dir> <eval dir> <net>...
//! Line: net, measure, then <BLOCKS> pairs "sum:weight" over consecutive blocks of positions (lower = better, except where said).
use std::collections::HashMap;
const BLOCKS: usize = 100;

struct Set { score: Vec<f64>, res: Vec<f64>, n: Vec<u8>, id: Vec<u32>, a: Vec<i32>, b: Vec<i32> }

fn sg(x: f64) -> f64 { 1.0 / (1.0 + (-x).exp()) }

fn set(dir: &str, name: &str) -> Set {
    let d = std::fs::read(format!("{dir}/{name}.bin")).unwrap_or_default();
    let mut s = Set { score: vec![], res: vec![], n: vec![], id: vec![], a: vec![], b: vec![] };
    for r in d.chunks_exact(32) {
        let (sc, w) = (i16::from_le_bytes([r[24], r[25]]) as f64, r[26] as f64 / 2.0);
        let black = r[27] == 1;
        s.score.push(if black { -sc } else { sc });
        s.res.push(if black { 1.0 - w } else { w });
        s.n.push(u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones() as u8);
    }
    for l in std::fs::read_to_string(format!("{dir}/{name}.tsv")).unwrap_or_default().lines() {
        let f: Vec<i64> = l.split('\t').map(|x| x.parse().unwrap()).collect();
        s.id.push(f[0] as u32); s.a.push(f[1] as i32); s.b.push(*f.get(2).unwrap_or(&0) as i32);
    }
    s
}

fn evals(dir: &str, net: &str, name: &str) -> Vec<f64> {
    let d = std::fs::read(format!("{dir}/{net}.{name}.f32")).unwrap_or_default();
    d.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect()
}

/// Output scale with the lowest loss (golden section), so that nets of different scale compare fairly.
fn best(o: &[f64], t: &[f64], w: &[f64]) -> f64 {
    let step = (o.len() / 200_000).max(1);
    let f = |k: f64| (0..o.len()).step_by(step).map(|i| w[i] * (sg(o[i] * k) - t[i]).powi(2)).sum::<f64>();
    let (mut a, mut b) = (0.4, 2.5);
    while b - a > 1e-3 {
        let (x, y) = (b - 0.618 * (b - a), a + 0.618 * (b - a));
        if f(x) < f(y) { b = y } else { a = x }
    }
    (a + b) / 2.0
}

fn put(net: &str, m: &str, it: impl Iterator<Item = (usize, f64, f64)>, n: usize) {
    let mut s = vec![(0.0, 0.0); BLOCKS];
    for (i, v, w) in it { let b = &mut s[i * BLOCKS / n]; b.0 += v * w; b.1 += w; }
    let o: Vec<String> = s.iter().map(|x| format!("{:.6e}:{:.6e}", x.0, x.1)).collect();
    println!("{net}\t{m}\t{}", o.join(" "));
}

fn cell(n: u8, sc: f64) -> usize { (n as usize / 4).min(8) * 6 + [50.0, 100.0, 200.0, 400.0, 800.0].iter().filter(|&&e| sc.abs() >= e).count() }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let names = ["val-g13", "val-g19", "val-t80-mar", "ref-games", "ref-sib", "ref-line"];
    let sets: HashMap<&str, Set> = names.iter().map(|&n| (n, set(&a[0], n))).collect();
    let (g19, rg) = (&sets["val-g19"], &sets["ref-games"]);
    // how often match-like games visit each (pieces, |score|) cell, against val-g19
    let (mut hv, mut hm) = ([0.0f64; 60], [0.0f64; 60]);
    for i in 0..g19.n.len() { hv[cell(g19.n[i], g19.score[i])] += 1.0 / g19.n.len() as f64; }
    for i in 0..rg.n.len() { hm[cell(rg.n[i], rg.score[i])] += 1.0 / rg.n.len() as f64; }
    for net in &a[2..] {
        let mut scale = 1.0;
        for (nm, short) in [("val-g19", "g19"), ("val-g13", "g13"), ("val-t80-mar", "t80"), ("ref-games", "match")] {
            let (s, o) = (&sets[nm], evals(&a[1], net, nm));
            let n = s.score.len();
            if n == 0 || o.len() != n { continue; }
            let p: Vec<f64> = s.score.iter().map(|x| sg(x / 400.0)).collect();
            let one = vec![1.0; n];
            let half: Vec<f64> = (0..n).map(|i| 0.5 * p[i] + 0.5 * s.res[i]).collect();
            let sq = |k: f64, t: &[f64], i: usize| (sg(o[i] * k) - t[i]).powi(2);
            put(net, &format!("{short}.loss"), (0..n).map(|i| (i, sq(1.0, &half, i), 1.0)), n);
            let k = best(&o, &half, &one);
            put(net, &format!("{short}.scaled"), (0..n).map(|i| (i, sq(k, &half, i), 1.0)), n);
            if short != "g19" { continue; }
            scale = k;
            let k0 = best(&o, &p, &one);
            put(net, "g19.score", (0..n).map(|i| (i, sq(k0, &p, i), 1.0)), n);
            let k1 = best(&o, &s.res, &one);
            put(net, "g19.result", (0..n).map(|i| (i, sq(k1, &s.res, i), 1.0)), n);
            let mut w = |m: &str, f: &dyn Fn(usize) -> f64| put(net, m, (0..n).map(|i| (i, sq(k, &half, i), f(i))), n);
            w("g19.end", &|i| (s.n[i] <= 12) as u8 as f64);
            w("g19.mid", &|i| (s.n[i] > 12 && s.n[i] < 24) as u8 as f64);
            w("g19.open", &|i| (s.n[i] >= 24) as u8 as f64);
            w("g19.level", &|i| 4.0 * p[i] * (1.0 - p[i]));
            w("g19.level100", &|i| (s.score[i].abs() < 100.0) as u8 as f64);
            if !rg.n.is_empty() { w("g19.asmatch", &|i| { let c = cell(s.n[i], s.score[i]); hm[c] / hv[c] }); }
        }
        // sibling moves: within each parent, how the net's order of the children compares with the deeper searches
        let (s, o) = (&sets["ref-sib"], evals(&a[1], net, "ref-sib"));
        let n = s.score.len();
        if n > 0 && o.len() == n {
            let (mut err, mut inv, mut top, mut reg) = (vec![], vec![], vec![], vec![]);
            let mut i = 0;
            while i < n {
                let mut j = i;
                while j < n && s.id[j] == s.id[i] { j += 1; }
                let m = (j - i) as f64;
                let (x, t): (Vec<f64>, Vec<f64>) = (i..j).map(|q| (sg(-o[q] * scale), sg(-s.score[q] / 400.0))).unzip();
                let (mx, mt) = (x.iter().sum::<f64>() / m, t.iter().sum::<f64>() / m);
                if j - i >= 5 {
                    for q in 0..x.len() { err.push((i, ((x[q] - mx) - (t[q] - mt)).powi(2), 1.0)); }
                    let (mut bad, mut all) = (0.0, 0.0);
                    for q in 0..x.len() { for r in 0..q { let d = (t[q] - t[r]).abs(); all += d; if (t[q] - t[r]) * (x[q] - x[r]) < 0.0 { bad += d; } } }
                    if all > 0.0 { inv.push((i, bad / all, 1.0)); }
                    let b = (0..x.len()).max_by(|&u, &v| x[u].partial_cmp(&x[v]).unwrap()).unwrap();
                    reg.push((i, t.iter().cloned().fold(0.0, f64::max) - t[b], 1.0));
                    if (i..j).any(|q| s.a[q] == 1) { top.push((i, 1.0 - s.a[i + b] as f64, 1.0)); }
                }
                i = j;
            }
            for (m, v) in [("sib.error", err), ("sib.disorder", inv), ("sib.missbest", top), ("sib.regret", reg)] { put(net, m, v.into_iter(), n); }
        }
        // the deep line: jumps between positions two plies apart, and distance from the deep score
        let (s, o) = (&sets["ref-line"], evals(&a[1], net, "ref-line"));
        let n = s.score.len();
        if n > 0 && o.len() == n {
            let q: Vec<f64> = o.iter().map(|x| sg(x * scale)).collect();
            put(net, "line.jump", (0..n.saturating_sub(2)).filter(|&i| s.id[i] == s.id[i + 2] && s.b[i] == 0 && s.b[i + 2] == 0).map(|i| (i, (q[i] - q[i + 2]).powi(2), 1.0)), n);
            put(net, "line.error", (0..n).filter(|&i| s.b[i] == 0).map(|i| (i, (q[i] - sg(s.score[i] / 400.0)).powi(2), 1.0)), n);
        }
    }
}
