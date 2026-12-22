// Lazy-eval predictor study. rustc -O lazy_eval_study.rs; ./lazy_eval_study d.bin
// Replays online tables over a dump (RDDUMP, 20 x i32 rows); weights by least squares on the first
// half, coverage and wrong share on the second. Coverage = decisions settled / net evals run.
use std::io::Read;
const NO: i32 = i32::MIN;
const NF: usize = 9;
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n { a[i][i] += 1e-3;
        for j in 0..n { if i != j { let f = a[j][i] / a[i][i]; for k in 0..n { let x = a[i][k]; a[j][k] -= f * x; } b[j] -= f * b[i]; } } }
    (0..n).map(|i| b[i] / a[i][i]).collect()
}
struct Row { site: u8, cap: bool, x: [f32; NF], y: f32, spread: f32, base: f32, hi: f32, se: f32, bar: f32, first: bool, fresh: bool, elig: bool, half: bool }
fn main() {
    let mut f = std::fs::File::open(std::env::args().nth(1).unwrap()).unwrap();
    let mut buf = Vec::new(); f.read_to_end(&mut buf).unwrap();
    let n = buf.len() / 80;
    let g = |i: usize, k: usize| i32::from_le_bytes(buf[(i * 20 + k) * 4..][..4].try_into().unwrap());
    let mut a = vec![0f32; 1 << 13]; let mut ft = vec![0f32; 1 << 13]; let mut c = vec![0f32; 1 << 12]; let mut at = vec![0f32; 1 << 15];
    let mut th = vec![0f32; 1 << 13]; let mut pw = vec![0f32; 1 << 19]; let mut last = vec![0f32; 1 << 13]; let mut sp = vec![60f32; 1 << 12];
    let (mut s, mut cn, mut inn) = (vec![0f32; 600], vec![0f32; 600], vec![0f32; 600]);
    let mut rows = Vec::new(); let mut evals = 0u64;
    for i in 0..n {
        let r: Vec<i32> = (0..20).map(|k| g(i, k)).collect();
        let (site, pr, raw, src, ply) = (r[0], r[3], r[4], r[8], (r[9] >> 8) as usize);
        let half = i >= n / 2;
        if src == 2 && half { evals += 1; }
        let mut rest = 0.0;
        if pr != NO && r[10] != 15 && ply > 0 {
            let (cap, mk, fr, to, stm) = (r[10] as usize, r[11] as usize, r[12] as usize, r[13] as usize, r[15] as usize);
            let rel = if stm == 1 { to } else { to ^ 56 };
            let (kind, capx) = (mk & 7, if mk >= 8 { 7 } else { cap });
            let cls = r[16] as usize * 4 + r[17] as usize; // 0..31
            let ka = (kind * 8 + capx) * 64 + rel; let kf = (stm * 64 + fr) * 64 + to; let kc = (kind * 8 + capx) * 32 + cls;
            let kat = (kind * 8 + (r[16] as usize & 7)) * 64 + rel; let kth = (kind * 16 + r[18] as usize) * 8 + capx; let kp = ((r[19] as usize & 1023) * 8 + kind) * 64 + rel;
            let y = ((-raw - pr) as f32).clamp(-600.0, 600.0);
            let x = [1.0, a[ka], ft[kf], s[ply] / (cn[ply] + 1.0), c[kc], at[kat], th[kth], pw[kp], last[kf]];
            rows.push(Row { site: site as u8, cap: capx != 0, x, y, spread: sp[kc], base: -pr as f32 + if site == 2 { 0.0 } else { (r[5] - raw) as f32 }, hi: r[6] as f32, se: r[5] as f32, bar: -raw as f32,
                first: src != 3, fresh: src == 2 || src == 3, elig: site == 1 || r[2] & 2 != 0, half });
            rest = y - a[ka];
            if src != 3 {
                sp[kc] += ((rest - ft[kf] - c[kc]).abs() - sp[kc]) / 64.0;
                let q = rest;
                a[ka] += rest / 32.0; ft[kf] += (q - ft[kf]) / 16.0; c[kc] += (q - c[kc]) / 64.0; at[kat] += (q - at[kat]) / 32.0; th[kth] += (q - th[kth]) / 64.0;
                pw[kp] += (q - pw[kp]) / 6.0; last[kf] += (q - last[kf]) / 3.0;
                s[ply] += rest; cn[ply] += 1.0;
            }
        }
        if site != 2 { inn[ply] = rest; s[ply + 1] = 0.0; cn[ply + 1] = 0.0; }
    }
    let sets: [(&str, &[usize]); 9] = [("table only", &[0, 1]), ("current (a, from-to, siblings)", &[0, 1, 2, 3]), ("+threat class", &[0, 1, 2, 3, 4]), ("+class by square", &[0, 1, 2, 3, 5]), ("+attacks", &[0, 1, 2, 3, 6]),
        ("+pawn slot", &[0, 1, 2, 3, 7]), ("+fast from-to", &[0, 1, 2, 3, 8]), ("+class +attacks", &[0, 1, 2, 3, 4, 6]), ("all", &[0, 1, 2, 3, 4, 5, 6, 7, 8])];
    println!("rows {} evals(2nd half) {}", rows.len(), evals);
    for (name, fs) in sets {
        let mut w = vec![];
        for cap in [false, true] {
            let k = fs.len(); let mut m = vec![vec![0f64; k]; k]; let mut v = vec![0f64; k];
            for r in rows.iter().filter(|r| !r.half && r.first && r.cap == cap) { let y = r.y.clamp(-400.0, 400.0) as f64;
                for p in 0..k { let xp = r.x[fs[p]] as f64; v[p] += xp * y; for q in 0..k { m[p][q] += xp * r.x[fs[q]] as f64; } } }
            w.push(solve(m, v));
        }
        let pred = |r: &Row| -> f32 { fs.iter().zip(&w[r.cap as usize]).map(|(&j, c)| r.x[j] * *c as f32).sum() };
        let mut sd = [0f64; 2]; let mut ct = [0f64; 2];
        for r in rows.iter().filter(|r| r.half && r.first) { let e = (r.y - pred(r)) as f64; sd[r.cap as usize] += e * e; ct[r.cap as usize] += 1.0; }
        print!("{name:32} sd quiet {:.1} capture {:.1} |", (sd[0] / ct[0]).sqrt(), (sd[1] / ct[1]).sqrt());
        // Coverage at a fixed wrong share, for a constant margin and one scaled by the class spread.
        for (scaled, tag) in [(false, "K"), (true, "K*spread")] { for cap in [false, true] {
            let mut d: Vec<(f32, bool, bool)> = rows.iter().filter(|r| r.half && r.site != 2 && r.fresh && r.elig && r.cap == cap)
                .map(|r| { let z = r.base - pred(r) - r.hi; (if scaled { z / r.spread.max(5.0) } else { z }, r.se < r.hi, r.se < r.hi - 50.0) }).collect();
            d.sort_by(|a, b| b.0.total_cmp(&a.0));
            for goal in [0.03f64] { let (mut wr, mut big, mut best) = (0u64, 0u64, (0usize, 0f32, 0u64));
                for (i, x) in d.iter().enumerate() { wr += x.1 as u64; big += x.2 as u64; if wr as f64 <= goal * (i + 1) as f64 && i > 200 { best = (i + 1, x.0, big); } }
                print!(" {tag} {}@{:.0}%: {:.1}% (K {:.1}, big {:.1}%)", if cap { "cap" } else { "quiet" }, goal * 100.0, 100.0 * best.0 as f64 / evals as f64, best.1, 100.0 * best.2 as f64 / best.0.max(1) as f64); }
        } }
        println!("\n    weights quiet {:?} capture {:?}", w[0].iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>(), w[1].iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>());
    }
}
