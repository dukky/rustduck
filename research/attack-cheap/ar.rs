//! ar RELIN.rel OUT.rel RECS SKIP STEP LO HI LAMBDA SWEEPS: rounds relation rows to multiples of STEP (LO..=HI of them) so that the
//! error of the SUMS over real positions is small, not that of each row. Rows never seen are rounded plainly.
use std::io::{Read, Seek, SeekFrom};
const W: usize = 512; const ROWS: usize = 75040;
fn reach(kind: usize, s: usize) -> u64 { let mut m = 0; let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    for t in 0..64 { let (df, dr) = ((t % 8) as i32 - f, (t / 8) as i32 - r); let (af, ar) = (df.abs(), dr.abs()); let diag = af == ar && af > 0; let line = (af == 0) != (ar == 0);
        if match kind { 0 => af == 1 && dr == 1 && r > 0 && r < 7, 6 => af == 1 && dr == -1 && r > 0 && r < 7, 1 => af * ar == 2, 2 => diag, 3 => line, 4 => diag || line, _ => (diag || line) && af <= 1 && ar <= 1 } { m |= 1u64 << t } } m }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let num = |i: usize| a[i].parse::<f32>().unwrap();
    let raw = std::fs::read(&a[1]).unwrap(); let w: Vec<i16> = raw.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(); assert!(w.len() == ROWS * W);
    let mut f = std::fs::File::open(&a[3]).unwrap(); let n = f.metadata().unwrap().len() as usize / 32; let (skip, step, lo, hi, lam, sweeps) = (num(4) as usize, num(5), num(6), num(7), num(8), num(9) as usize);
    let mut b = Vec::new(); f.seek(SeekFrom::Start(0)).unwrap(); f.read_to_end(&mut b).unwrap();
    let mut from = vec![[(0u64, 0usize); 64]; 16]; for c in 0..2 { let mut k0 = 0; for k in 0..6 { for s in 0..64 { let m = reach(if c == 1 && k == 0 { 6 } else { k }, s); from[c * 8 + k][s] = (m, (c * 3752 + k0) * 10); k0 += m.count_ones() as usize; } } }
    let mut views: Vec<Vec<u32>> = vec![];
    for i in (0..n).step_by(skip) { let r = &b[32 * i..32 * i + 32]; let occ = u64::from_le_bytes(r[..8].try_into().unwrap()); let mut sq = [255u8; 64]; let mut x = occ; let mut j = 0; let mut king = [0usize; 2];
        while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1; let c = r[8 + j / 2] >> (4 * (j & 1)) & 15; sq[s] = c; if c & 7 == 5 { king[(c >> 3) as usize] = s } j += 1; }
        for p in 0..2 { let fl = (if p == 1 { 56 } else { 0 }) ^ (if king[p] & 7 >= 4 { 7 } else { 0 }); let mut v = vec![];
            for s in 0..64 { if sq[s] == 255 { continue } let c = sq[s] as usize; let kind = if c == 8 { 6 } else { c & 7 }; let mut t = reach_c(kind, s) & occ;
                while t != 0 { let q = t.trailing_zeros() as usize; t &= t - 1; if sq[q] & 7 == 5 || !clear(s, q, occ, kind) { continue }
                    let (ac, vc) = (c ^ 8 * p, sq[q] as usize ^ 8 * p); let (m, row) = from[ac][s ^ fl]; let nth = (m & ((1u64 << (q ^ fl)) - 1)).count_ones() as usize; assert!(m >> (q ^ fl) & 1 == 1);
                    v.push((row + nth * 10 + (vc >> 3) * 5 + (vc & 7)) as u32); } }
            views.push(v); } }
    let mut inv: Vec<Vec<u32>> = vec![vec![]; ROWS]; for (i, v) in views.iter().enumerate() { for &r in v { inv[r as usize].push(i as u32) } }
    println!("{} views, {:.1} rows each, {} rows seen", views.len(), views.iter().map(|v| v.len()).sum::<usize>() as f64 / views.len() as f64, inv.iter().filter(|v| !v.is_empty()).count());
    let q = |x: f32| (x / step).round().clamp(lo, hi) * step; let mut e: Vec<f32> = w.iter().map(|&x| q(x as f32) - x as f32).collect();
    let mut res = vec![0f32; views.len() * W]; for (i, v) in views.iter().enumerate() { let d = &mut res[i * W..][..W]; for &r in v { for (d, x) in d.iter_mut().zip(&e[r as usize * W..][..W]) { *d += x } } }
    let rms = |res: &[f32]| (res.iter().map(|x| (x * x) as f64).sum::<f64>() / res.len() as f64).sqrt(); println!("plain: rms error of the sums {:.3}", rms(&res));
    let mut order: Vec<usize> = (0..ROWS).filter(|&r| !inv[r].is_empty()).collect(); order.sort_by_key(|&r| std::cmp::Reverse(inv[r].len()));
    for k in 0..sweeps { for &r in &order { let mut g = [0f32; W]; for &i in &inv[r] { for (g, x) in g.iter_mut().zip(&res[i as usize * W..][..W]) { *g += x } }
            let m = inv[r].len() as f32; let mut d = [0f32; W]; for c in 0..W { let old = e[r * W + c]; let others = (g[c] - m * old) / (m + lam); let x = w[r * W + c] as f32; let new = q(x - others) - x; d[c] = new - old; e[r * W + c] = new; }
            for &i in &inv[r] { for (x, d) in res[i as usize * W..][..W].iter_mut().zip(&d) { *x += d } } }
        println!("sweep {}: {:.3}", k + 1, rms(&res)); }
    let out: Vec<u8> = w.iter().zip(&e).flat_map(|(&x, &e)| ((x as f32 + e).round() as i16).to_le_bytes()).collect(); std::fs::write(&a[2], out).unwrap();
}
fn reach_c(k: usize, s: usize) -> u64 { reach(k, s) }
fn clear(s: usize, q: usize, occ: u64, kind: usize) -> bool { if !(2..=4).contains(&kind) { return true } let (df, dr) = (((q % 8) as i32 - (s % 8) as i32).signum(), ((q / 8) as i32 - (s / 8) as i32).signum()); let d = df + 8 * dr; let mut t = s as i32 + d; while t != q as i32 { if occ >> t & 1 == 1 { return false } t += d } true }
