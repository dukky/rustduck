//! Small nets trained together with the masks: `cot OUT LC0.bin ARM...`. ARM joins `pst` (pieces, always there), `rel` (75,040 relation rows, numbered as in src/rel.rs), `mob`, `fixed`,
//! `file=X` (OUT/X.combos), `broken=X` (the same with every literal's squares shuffled within regions). Environment: T threads, H columns, EP passes, KEEP one position in so many, SEED, CHOOSE=1: choose `deep` and `wide` on what the net leaves.
use crate::{board::*, fit::*};
use std::io::{Read, Write};
const SCALE: f32 = 294.0;
pub fn to_pos(r: &[u8; 32]) -> Pos {
    let mut p = Pos::default(); let (mut x, mut i) = (u64::from_le_bytes(r[..8].try_into().unwrap()), 0);
    while x != 0 { let c = r[8 + i / 2] >> (4 * (i % 2)) & 15; p.bb[(c >> 3) as usize][(c & 7) as usize] |= x & x.wrapping_neg(); x &= x - 1; i += 1 }
    p.stm = r[27]; p
}
pub fn score(r: &[u8; 32]) -> f32 { let s = i16::from_le_bytes([r[24], r[25]]) as f32; if r[27] == 1 { -s } else { s } }
const PAIRS: usize = 3752;
const PIECE: usize = 768 * 9; // shared, then 8 king blocks
const REL: usize = PIECE + 2 * PAIRS * 10;
const ROWS: usize = REL + 12 * 10 * 64; // and rows without the attacker's square, which like relations share
struct Tables { reach: [[u64; 64]; 12], first: [[u32; 64]; 12] }
fn tables() -> Tables {
    let mut t = Tables { reach: [[0; 64]; 12], first: [[0; 64]; 12] };
    for c in 0..2 { let mut n = 0; for k in 0..6 { for s in 0..64u32 {
        let b = 1u64 << s; let r = s / 8;
        let m = match k { 0 if r == 0 || r == 7 => 0, 0 => { let u = if c == 0 { b << 8 } else { b >> 8 }; king(b) & ((u & !0x0101010101010101) >> 1 | (u & !0x8080808080808080) << 1) } 1 => knight(b), 2 => bishop(s, 0), 3 => rook(s, 0), 4 => bishop(s, 0) | rook(s, 0), _ => king(b) };
        t.reach[c * 6 + k][s as usize] = m; t.first[c * 6 + k][s as usize] = ((c * PAIRS) as u32 + n) * 10; n += m.count_ones();
    } } assert_eq!(n as usize, PAIRS); }
    t
}
/// Rows that are on, from both sides, side to move first.
fn rows(p: &Pos, t: &Tables, rel: bool, out: &mut [Vec<u32>; 2]) {
    let occ = p.bb.iter().flatten().fold(0, |m, b| m | b); let men = occ & !(p.bb[0][5] | p.bb[1][5]);
    let mut kind = [0u8; 64]; for c in 0..2 { for k in 0..6 { let mut x = p.bb[c][k]; while x != 0 { kind[x.trailing_zeros() as usize] = (c * 6 + k) as u8; x &= x - 1 } } }
    let mut flip = [0usize; 2]; let mut me = [0usize; 2];
    for s in 0..2 {
        me[s] = p.stm as usize ^ s; let k = p.bb[me[s]][5].trailing_zeros() as usize & 63; flip[s] = if me[s] == 1 { 56 } else { 0 } ^ if k & 7 > 3 { 7 } else { 0 };
        let k = k ^ flip[s]; let block = (k / 8).min(3) * 2 + (k % 8 > 1) as usize; out[s].clear();
        let mut x = occ; while x != 0 { let q = x.trailing_zeros() as usize; x &= x - 1; let c = kind[q] as usize; let f = ((c / 6) ^ me[s]) * 384 + c % 6 * 64 + (q ^ flip[s]); out[s].push(f as u32); out[s].push((768 * (1 + block) + f) as u32) }
    }
    if !rel { return }
    let mut x = occ;
    while x != 0 {
        let q = x.trailing_zeros() as usize; x &= x - 1; let c = kind[q] as usize;
        let a = match c % 6 { 2 => bishop(q as u32, occ), 3 => rook(q as u32, occ), 4 => bishop(q as u32, occ) | rook(q as u32, occ), _ => t.reach[c][q] };
        let mut v = a & men;
        while v != 0 { let w = v.trailing_zeros() as usize; v &= v - 1; let vc = kind[w] as usize;
            for s in 0..2 { let (ac, vk) = (((c / 6) ^ me[s]) * 6 + c % 6, ((vc / 6) ^ me[s]) * 5 + vc % 6); let (a, w) = (q ^ flip[s], w ^ flip[s]);
                out[s].push((PIECE + t.first[ac][a] as usize + (t.reach[ac][a] & !(!0u64 << w)).count_ones() as usize * 10 + vk) as u32); out[s].push((REL + (ac * 10 + vk) * 64 + w) as u32) } }
    }
}
const H1: usize = 16; const H2: usize = 32; const B8: usize = 8;
#[derive(Clone)]
struct Net { h: usize, nc: usize, w: Vec<f32> } // rows, bias, then per bucket: W1 [16][h + nc], b1, W2 [32][15], b2, W3, b3
struct Work { a: [Vec<f32>; 2], x: Vec<f32>, f: [Vec<u32>; 2], d: Vec<f32> }
impl Net {
    fn work(&self) -> Work { Work { a: [vec![0.0; self.h], vec![0.0; self.h]], x: vec![0.0; self.h + self.nc], f: [vec![], vec![]], d: vec![0.0; self.h + self.nc] } }
    fn small(&self) -> usize { H1 * (self.h + self.nc) + H1 + H2 * 15 + H2 + H2 + 1 }
    fn base(&self, p: &Pos) -> usize { let n = p.bb.iter().flatten().map(|b| b.count_ones()).sum::<u32>() as usize; (ROWS + 1) * self.h + ((n - 1) / 4).min(7) * self.small() }
    fn new(h: usize, nc: usize, seed: u64) -> Net {
        let mut n = Net { h, nc, w: vec![] }; let len = (ROWS + 1) * h + B8 * n.small(); n.w = vec![0.0; len]; let mut r = mix(seed); let mut u = || { r = mix(r); (r >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0 };
        for w in &mut n.w[..768 * h] { *w = u() * 0.1 } for w in &mut n.w[ROWS * h..][..h] { *w = 0.4 }
        let s = n.small(); let first: Vec<f32> = { let mut v = vec![0.0; s]; for k in 0..H1 { for i in 0..h { v[k * (h + nc) + i] = u() * 0.3 } } let o = H1 * (h + nc); for b in &mut v[o..o + 15] { *b = 0.4 } for w in &mut v[o + H1..o + H1 + H2 * 15] { *w = u() * 0.3 } let o = o + H1 + H2 * 15; for w in &mut v[o..o + H2] { *w = 0.3 } for w in &mut v[o + H2..o + 2 * H2] { *w = u() * 0.2 } v };
        for b in 0..B8 { n.w[(ROWS + 1) * h + b * s..][..s].copy_from_slice(&first) } n
    }
    /// Starts from another net of the same width; what it has not (its counts) starts at zero.
    fn from(&mut self, o: &Net) {
        assert_eq!(self.h, o.h); let h = self.h; let ft = (ROWS + 1) * h; self.w[..ft].copy_from_slice(&o.w[..ft]); let (a, b, n, m) = (self.small(), o.small(), h + self.nc, h + o.nc);
        for q in 0..B8 { let (d, s) = (&mut self.w[ft + q * a..][..a], &o.w[ft + q * b..][..b]); for k in 0..H1 { d[k * n..][..n].fill(0.0); let c = h + self.nc.min(o.nc); d[k * n..][..c].copy_from_slice(&s[k * m..][..c]) } d[H1 * n..].copy_from_slice(&s[H1 * m..]) }
    }
    /// Output in logits; with `g`, adds the gradient of (sigmoid(out) - t)^2 to it.
    fn pass(&self, p: &Pos, c: &[f32], t: f32, k: &mut Work, g: Option<&mut [f32]>) -> f32 {
        let (h, half, n) = (self.h, self.h / 2, self.h + self.nc);
        for s in 0..2 { let a = &mut k.a[s][..h]; a.copy_from_slice(&self.w[ROWS * h..][..h]); for &r in &k.f[s] { for (a, w) in a.iter_mut().zip(&self.w[r as usize * h..][..h]) { *a += w } } for i in 0..half { k.x[s * half + i] = a[i].clamp(0.0, 1.0) * a[i + half].clamp(0.0, 1.0) } }
        k.x[h..n].copy_from_slice(c); let o = self.base(p); let w = &self.w[o..o + self.small()];
        let (w1, w) = w.split_at(H1 * n); let (b1, w) = w.split_at(H1); let (w2, w) = w.split_at(H2 * 15); let (b2, w) = w.split_at(H2); let (w3, b3) = w.split_at(H2);
        let mut z = [0f32; H1]; for q in 0..H1 { z[q] = b1[q] + dot(&w1[q * n..][..n], &k.x) }
        let mut u = [0f32; 15]; for q in 0..15 { let c = z[q].clamp(0.0, 1.0); u[q] = c * c }
        let mut y = [0f32; H2]; for m in 0..H2 { y[m] = b2[m] + (0..15).map(|q| w2[m * 15 + q] * u[q]).sum::<f32>() }
        let out = b3[0] + z[15] + (0..H2).map(|m| { let c = y[m].clamp(0.0, 1.0); w3[m] * c * c }).sum::<f32>();
        let Some(g) = g else { return out };
        let e = sg(out); let d = 2.0 * (e - t) * e * (1.0 - e); let (gf, gs) = g.split_at_mut((ROWS + 1) * h); let gs = &mut gs[o - (ROWS + 1) * h..][..self.small()];
        let (g1, r) = gs.split_at_mut(H1 * n); let (gb1, r) = r.split_at_mut(H1); let (g2, r) = r.split_at_mut(H2 * 15); let (gb2, r) = r.split_at_mut(H2); let (g3, gb3) = r.split_at_mut(H2);
        gb3[0] += d; let mut dz = [0f32; H1]; dz[15] = d; let mut du = [0f32; 15];
        for m in 0..H2 { let c = y[m].clamp(0.0, 1.0); g3[m] += d * c * c; if y[m] > 0.0 && y[m] < 1.0 { let dy = d * w3[m] * 2.0 * c; gb2[m] += dy; for q in 0..15 { g2[m * 15 + q] += dy * u[q]; du[q] += dy * w2[m * 15 + q] } } }
        for q in 0..15 { if z[q] > 0.0 && z[q] < 1.0 { dz[q] = du[q] * 2.0 * z[q] } }
        k.d[..n].fill(0.0);
        for q in 0..H1 { if dz[q] != 0.0 { gb1[q] += dz[q]; for ((g, x), (d, w)) in g1[q * n..][..n].iter_mut().zip(&k.x).zip(k.d.iter_mut().zip(&w1[q * n..][..n])) { *g += dz[q] * x; *d += dz[q] * w } } }
        for s in 0..2 {
            let a = &mut k.a[s]; for i in 0..half { let (l, r) = (a[i], a[i + half]); let d = k.d[s * half + i]; a[i] = if l > 0.0 && l < 1.0 { d * r.clamp(0.0, 1.0) } else { 0.0 }; a[i + half] = if r > 0.0 && r < 1.0 { d * l.clamp(0.0, 1.0) } else { 0.0 } }
            for r in k.f[s].iter().copied().chain([ROWS as u32]) { for (g, a) in gf[r as usize * h..][..h].iter_mut().zip(a.iter()) { *g += a } }
        }
        out
    }
}
pub struct Arm { rel: bool, cs: Vec<Combo>, broken: Vec<Combo> }
impl Arm {
    pub fn nc(&self) -> usize { 12 * (self.cs.len() + self.broken.len()) }
    pub fn extra(&self, p: &Pos, out: &mut [f32]) {
        let n = self.cs.len();
        for (cs, br, at) in [(&self.cs, false, 0), (&self.broken, true, n)] { if cs.is_empty() { continue } let o = lits(p, br); for (c, x) in cs.iter().zip(out[at * 12..].chunks_exact_mut(12)) { for (x, n) in x.iter_mut().zip(counts(c, &o)) { *x = n as f32 * 0.25 } } }
    }
}
pub struct Data { pub jj: Vec<(f32, Pos)>, pub nn: Vec<(f32, Pos)>, pub fit: Vec<[u8; 32]>, pub test: Vec<([u8; 32], u32)>, pub ix: Vec<u32> }
/// Lc0's records for fitting, one in `keep`, their order for this seed, and the test sets.
pub fn load(dir: &str, from: &str, keep: u64, seed: u64) -> Data {
    let read = |n: &str| -> Vec<(f32, Pos)> { std::fs::read_to_string(format!("{dir}/{n}.tsv")).unwrap().lines().map(|l| { let (t, f) = l.split_once('\t').unwrap(); (t.parse().unwrap(), from_fen(f)) }).collect() };
    let (jj, nn) = (read("J"), read("N")); let judged: std::collections::HashSet<u64> = jj.iter().chain(&nn).map(|x| hash(&x.1)).collect();
    // Blocks of 100,000 records: one in ten is the test, another one is left out (it was `tune` before).
    let mut fit: Vec<[u8; 32]> = vec![]; let mut test: Vec<([u8; 32], u32)> = vec![]; let mut seen = judged.clone();
    for pass in 0..2 {
        let mut f = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(from).unwrap()); let mut r = [0u8; 32]; let mut at = 0u64;
        while f.read_exact(&mut r).is_ok() {
            let part = mix(at / 100_000 ^ 77 ^ 1 << 40) % 10; at += 1; let dice = mix(at ^ 0x5EED);
            if pass == 0 && part == 9 && dice % 14 == 0 || pass == 1 && part < 8 && dice % keep == 0 {
                if score(&r).abs() > 2500.0 { continue } let p = to_pos(&r); let hs = hash(&p); if if pass == 0 { !seen.insert(hs) } else { seen.contains(&hs) } { continue }
                let l = p.bb[p.stm as usize][5].trailing_zeros(); let _ = l; if tactical(&p).0 { continue }
                if pass == 0 { test.push((r, (at / 400) as u32)) } else { fit.push(r) }
            }
        }
    }
    let mut ix: Vec<u32> = (0..fit.len() as u32).collect(); { let mut s = mix(seed ^ 0xABCD); for i in (1..ix.len()).rev() { s = mix(s); ix.swap(i, (s % (i as u64 + 1)) as usize) } }
    Data { jj, nn, fit, test, ix }
}
/// An arm from its name.
pub fn arm(dir: &str, spec: &str) -> Arm {
    let mut arm = Arm { rel: false, cs: vec![], broken: vec![] }; let file = |n: &str| std::fs::read_to_string(format!("{dir}/{n}.combos")).unwrap().lines().map(parse).collect::<Vec<_>>();
    for w in spec.split('+') { match w { "pst" => (), "rel" => arm.rel = true, "mob" => arm.cs.extend((0..9).filter(|&i| i != 6).map(single)), "fixed" => arm.cs.extend(std::fs::read_to_string("fixed.txt").unwrap().lines().filter(|l| !l.starts_with('#')).map(parse)),
        w => match w.split_once('=') { Some(("file", n)) => arm.cs.extend(file(n)), Some(("broken", n)) => arm.broken.extend(file(n)),
            Some((m @ ("many" | "brokenmany"), n)) => { // literals, the library and n random combinations of up to three layers that are not nearly always empty
                let mut v: Vec<Combo> = (0..LITS as u8).map(single).collect(); v.extend(std::fs::read_to_string("fixed.txt").unwrap().lines().filter(|l| !l.starts_with('#')).map(parse));
                let some: Vec<Pos> = std::fs::read_to_string(format!("{dir}/J.tsv")).unwrap().lines().take(1000).map(|l| from_fen(l.split_once('\t').unwrap().1)).collect(); let some: Vec<Lits> = some.iter().map(|p| lits(p, false)).collect();
                let mut r = 99; let n = v.len() + n.parse::<usize>().unwrap(); while v.len() < n { let c = random(&mut r, 3, false); if some.iter().filter(|o| counts(&c, o).iter().any(|&x| x > 0)).count() > 200 { v.push(c) } }
                if m == "many" { arm.cs.extend(v) } else { arm.broken.extend(v) } } _ => panic!("{w}") } } }
    arm
}
pub fn run(a: &[String]) {
    let env = |k: &str, d: usize| std::env::var(k).map_or(d, |v| v.parse().unwrap());
    let (dir, th, h, ep, keep, seed) = (&a[0], env("T", 1), env("H", 128), env("EP", 2), env("KEEP", 2) as u64, env("SEED", 1) as u64);
    let Data { jj, nn, fit, test, ix } = load(dir, &a[1], keep, seed);
    println!("fit {} test {}", fit.len(), test.len()); let t = tables();
    { let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{dir}/held.txt")).unwrap()); for (r, g) in &test { writeln!(f, "2 1 {g} 0 {} {}", sg(score(r) / SCALE), tactical(&to_pos(r)).1 as u8).unwrap() } }
    const B: usize = 8192;
    for spec in &a[2..] {
        let t0 = std::time::Instant::now(); let arm = arm(dir, spec);
        let nc = arm.nc(); let mut net = Net::new(h, nc, seed); let warm = std::env::var("WARM").ok();
        if let Some(f) = &warm { let b = std::fs::read(format!("{dir}/{f}.net")).unwrap(); let w: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect(); let mut o = Net { h, nc: 0, w: vec![] }; while (ROWS + 1) * h + B8 * o.small() < w.len() { o.nc += 12 } assert_eq!((ROWS + 1) * h + B8 * o.small(), w.len()); o.w = w; net.from(&o) }
        let len = net.w.len(); let (mut m1, mut m2) = (vec![0f32; len], vec![0f32; len]); let mut gs: Vec<Vec<f32>> = (0..th).map(|_| vec![0f32; len]).collect();
        let steps = fit.len() / B * ep; let used = if arm.rel { len } else { 0 };
        let test_loss = |net: &Net| -> f64 { let mut k = net.work(); let mut c = vec![0f32; nc]; test.iter().step_by(8).map(|(r, _)| { let p = to_pos(r); rows(&p, &t, arm.rel, &mut k.f); arm.extra(&p, &mut c); ((sg(net.pass(&p, &c, 0.0, &mut k, None)) - sg(score(r) / SCALE)) as f64).powi(2) }).sum::<f64>() / test.len().div_ceil(8) as f64 };
        for step in 0..steps {
            let b0 = step % (fit.len() / B) * B;
            std::thread::scope(|sc| for (q, g) in gs.iter_mut().enumerate() { let (net, arm, t, fit, ix) = (&net, &arm, &t, &fit, &ix); sc.spawn(move || {
                let mut k = net.work(); let mut c = vec![0f32; nc];
                for &i in &ix[b0 + B * q / th..b0 + B * (q + 1) / th] { let r = &fit[i as usize]; let p = to_pos(r); rows(&p, t, arm.rel, &mut k.f); arm.extra(&p, &mut c); net.pass(&p, &c, sg(score(r) / SCALE), &mut k, Some(g)); }
            }); });
            let x = step as f32 / steps as f32; let lr = env("LR", 1500) as f32 * 1e-6 * (0.5 + 0.5 * (std::f32::consts::PI * x).cos()).max(0.01) * (step as f32 / 100.0).min(1.0); let (c1, c2) = (1.0 / (1.0 - 0.9f32.powi(step as i32 + 1)), 1.0 / (1.0 - 0.999f32.powi(step as i32 + 1)));
            // Rows of relations stay zero in nets without them: skipped.
            let skip = PIECE * h..ROWS * h; let (g0, more) = gs.split_first_mut().unwrap();
            // FREEZE: only the small layers learn; the rows' gradients are thrown away.
            let frozen = env("FREEZE", 0) > 0; if frozen { g0[..(ROWS + 1) * h].fill(0.0); for o in more.iter_mut() { o[..(ROWS + 1) * h].fill(0.0) } }
            for r in if frozen { vec![(ROWS + 1) * h..len] } else if used == 0 { vec![0..skip.start, skip.end..len] } else { vec![0..len] } {
                for o in more.iter_mut() { for (a, b) in g0[r.clone()].iter_mut().zip(&mut o[r.clone()]) { *a += *b; *b = 0.0 } }
                for (((w, g), m), v) in net.w[r.clone()].iter_mut().zip(&mut g0[r.clone()]).zip(&mut m1[r.clone()]).zip(&mut m2[r.clone()]) { let d = *g / B as f32; *g = 0.0; *m = 0.9 * *m + 0.1 * d; *v = 0.999 * *v + 0.001 * d * d; *w -= lr * *m * c1 / ((*v * c2).sqrt() + 1e-8) }
            }
            if (step + 1) % (steps / 4) == 0 { println!("  {spec} {}/4: test x1e4 {:.4}, {} s", (step + 1) / (steps / 4), 1e4 * test_loss(&net), t0.elapsed().as_secs()); let _ = std::io::stdout().flush(); }
        }
        let name_ = format!("{spec}.h{h}.s{seed}{}", std::env::var("TAG").unwrap_or_default());
        if std::env::var("SAVE").is_ok() { std::fs::write(format!("{dir}/{name_}.net"), net.w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap() }
        let out = |n: &str, it: &mut dyn Iterator<Item = Pos>| { let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{name_}.{n}")).unwrap()); let mut k = net.work(); let mut c = vec![0f32; nc]; for p in it { rows(&p, &t, arm.rel, &mut k.f); arm.extra(&p, &mut c); writeln!(f, "{:.2}", net.pass(&p, &c, 0.0, &mut k, None) * SCALE).unwrap() } };
        out("J", &mut jj.iter().map(|x| x.1)); out("N", &mut nn.iter().map(|x| x.1)); out("T", &mut test.iter().map(|x| to_pos(&x.0)));
        if std::env::var("CHOOSE").is_ok() {
            let few = 400_000.min(fit.len()); let mut k = net.work(); let p: Vec<Pos> = ix[..few].iter().map(|&i| to_pos(&fit[i as usize])).collect(); let c = vec![0f32; nc];
            let v: Vec<f32> = p.iter().map(|p| { rows(p, &t, arm.rel, &mut k.f); net.pass(p, &c, 0.0, &mut k, None) * SCALE }).collect(); drop((m1, m2)); gs.clear();
            let s = Set { t: ix[..few].iter().map(|&i| sg(score(&fit[i as usize]) / SCALE)).collect(), k: vec![1.0 / SCALE; few], b: vec![0.0; few], p, v };
            for (n, size, fam) in [("wide", 6, true), ("deep", 24, false)] { let cs = expand(&choose(&s, size, false, 1, 3, fam)); std::fs::write(format!("{dir}/{n}.combos"), cs.iter().map(|c| name(c) + "\n").collect::<String>()).unwrap() }
        }
    }
}
/// The gradient against differences, on a few positions.
pub fn check() {
    let t = tables(); let p = from_fen("r1bq1rk1/pp2bppp/2n1pn2/3p4/3P4/2NB1N2/PP3PPP/R1BQ1RK1 b - - 0 1"); let arm = Arm { rel: true, cs: (0..9).map(single).collect(), broken: vec![] }; let mut net = Net::new(32, arm.nc(), 3); let mut r = 5; for w in &mut net.w[PIECE * 32..] { r = mix(r); *w += ((r % 1000) as f32 / 1000.0 - 0.5) * 0.04 }
    let mut k = net.work(); let mut c = vec![0f32; arm.nc()]; rows(&p, &t, true, &mut k.f); arm.extra(&p, &mut c); println!("rows on {} {}, highest {}", k.f[0].len(), k.f[1].len(), k.f[0].iter().max().unwrap());
    let mut u = k.f[0].clone(); u.sort(); u.dedup(); assert_eq!(u.len(), k.f[0].len()); let mut g = vec![0f32; net.w.len()]; net.pass(&p, &c, 0.9, &mut k, Some(&mut g));
    let on: Vec<usize> = (0..g.len()).filter(|&i| g[i].abs() > 1e-4).collect(); println!("{} gradients", on.len());
    for q in 0..14 { r = mix(r); let i = if q < 6 { on[r as usize % on.len()] } else { *on.iter().rev().nth(r as usize % 900.min(on.len())).unwrap() }; let w = net.w[i]; let e = 2e-3; let mut l = |x: f32| { net.w[i] = x; let o = sg(net.pass(&p, &c, 0.9, &mut k, None)) as f64; (o - 0.9).powi(2) }; let d = (l(w + e) - l(w - e)) / (2.0 * e as f64); net.w[i] = w; println!("{i} {:.5} {:.5}", g[i], d) }
}
