//! The choice of three-input gates one by one. A gate = three inputs and a table of eight bits (VPTERNLOG).
use crate::board::*; use crate::learn::*;

/// An input: literal (or, from L up, an earlier gate), a step, and for moves the place: 0 target square, 1 square of origin, 2 mover's kind (lit = kind).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct In { pub lit: u8, pub step: u8, pub place: u8 }
#[derive(Clone, Debug, Default)]
pub struct Gate { pub i: [In; 3], pub tab: u8, pub view: u8, pub region: u8, pub fam: u8, pub gain: f64, pub layer: u8 }
fn nm(i: In, gates: usize) -> String { let l = i.lit as usize; let b = if i.place == 2 { ["P", "N", "B", "R", "Q", "K"][l].to_string() } else if l < L { NAMES[l].into() } else { format!("g{}", l - L) }; let _ = gates; format!("{}{}{}", ["", "from:", "is:"][i.place as usize], STEPS[i.step as usize], b) }
impl Gate { pub fn show(&self) -> String { format!("[{} | {} | {}] {:08b} view{} reg{} fam{} layer{}", nm(self.i[0], 0), nm(self.i[1], 0), nm(self.i[2], 0), self.tab, self.view, self.region, self.fam, self.layer) } }

/// Best table from the eight cells' gradient and curvature sums (disjoint cells): (gain, table).
fn best_cut(c: &[[f64; 2]; 8]) -> (f64, u8) {
    let mut o: Vec<usize> = (0..8).filter(|&i| c[i][1] > 0.0).collect(); o.sort_by(|&a, &b| (c[a][0] / c[a][1]).total_cmp(&(c[b][0] / c[b][1])));
    let t = c.iter().fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]); let (mut s, mut tab, mut best) = ([0.0; 2], 0u8, (0.0, 0u8));
    for &i in &o { s = [s[0] + c[i][0], s[1] + c[i][1]]; tab |= 1 << i; let r = [t[0] - s[0], t[1] - s[1]]; if s[1] < 20.0 || r[1] < 20.0 { continue }
        let v = s[0] * s[0] / s[1] + r[0] * r[0] / r[1] - t[0] * t[0] / t[1]; if v > best.0 { best = (v, tab) } }
    best
}
/// One table for all lanes: the subset with the largest summed gain.
fn best_family(c: &[[[f64; 2]; 8]]) -> (f64, u8) {
    let mut b = (0.0, 0u8);
    for tab in 1..=254u8 { let mut v = 0.0; for l in c { let (mut s, mut t) = ([0.0; 2], [0.0; 2]); for i in 0..8 { t = [t[0] + l[i][0], t[1] + l[i][1]]; if tab >> i & 1 == 1 { s = [s[0] + l[i][0], s[1] + l[i][1]] } }
        let r = [t[0] - s[0], t[1] - s[1]]; if s[1] < 20.0 || r[1] < 20.0 { continue } v += s[0] * s[0] / s[1] + r[0] * r[0] / r[1] - t[0] * t[0] / t[1] }
        if v > b.0 { b = (v, tab) } }
    b
}

/// Where the gates read: moves = bits at two squares; positions = counts over squares.
pub enum Src { Moves { t: Vec<Vec<u8>>, f: Vec<Vec<u8>>, k: Vec<Vec<u8>> }, Boards { m: Vec<[Vec<u64>; 2]>, reg: Vec<[[u64; 3]; 2]> } }
/// `apart`: a gate reads the target square or the square of origin, never both, and no earlier gate.
pub struct Pool { pub src: Src, pub lits: Vec<u8>, pub steps: bool, pub apart: bool }
impl Src {
    fn col(&self, i: In) -> &Vec<u8> { if let Src::Moves { t, f, k } = self { match i.place { 0 => &t[i.lit as usize], 1 => &f[i.lit as usize], _ => &k[i.lit as usize] } } else { unreachable!() } }
    fn mask(&self, i: In, v: u8, r: usize) -> u64 { if let Src::Boards { m, .. } = self { step(i.step, m[i.lit as usize][v as usize][r]) } else { unreachable!() } }
}
fn cells(m: [u64; 3], reg: u64) -> [u32; 8] { let mut c = [0; 8]; for (i, c) in c.iter_mut().enumerate() { let p = |j: usize| if i >> j & 1 == 1 { m[j] } else { !m[j] }; *c = (p(0) & p(1) & p(2) & reg).count_ones() } c }
fn lane(i: In, l: u8) -> In { if i.place != 2 && i.lit < 32 && i.step < 100 { In { lit: i.lit / 8 * 8 + l, ..i } } else { i } }

impl Pool {
    fn draw(&self, r: &mut Rng, gates: usize, hot: &[In]) -> In {
        let mv = matches!(self.src, Src::Moves { .. });
        if !hot.is_empty() && r.n(3) == 0 { return hot[r.n(hot.len())] }
        if mv && r.n(8) == 0 { return In { lit: r.n(6) as u8, step: 0, place: 2 } }
        if gates > 0 && r.n(6) == 0 { return In { lit: (L + r.n(gates)) as u8, step: 0, place: 0 } }
        In { lit: self.lits[r.n(self.lits.len())], step: if self.steps && r.n(5) == 0 { 1 + r.n(5) as u8 } else { 0 }, place: if mv && r.n(3) == 0 { 1 } else { 0 } }
    }
    /// Gain of the best table on the given rows.
    fn score(&self, c: &Gate, rows: &[u32], g: &[f32], h: &[f32]) -> (f64, u8) {
        let lanes: Vec<[In; 3]> = if c.fam == 0 { vec![c.i] } else { (0..8).map(|l| c.i.map(|i| if c.fam == 1 { lane(i, l) } else { i })).collect() };
        match &self.src {
            Src::Moves { .. } => {
                let mut st = vec![[[0f64; 2]; 8]; lanes.len()];
                for (l, i) in lanes.iter().enumerate() { let (a, b, d) = (self.src.col(i[0]), self.src.col(i[1]), self.src.col(i[2])); let s = &mut st[l]; for &r in rows { let r = r as usize; let e = &mut s[(a[r] | b[r] << 1 | d[r] << 2) as usize]; e[0] += g[r] as f64; e[1] += h[r] as f64 } }
                if c.fam == 0 { best_cut(&st[0]) } else { best_family(&st) }
            }
            Src::Boards { reg, .. } => {
                // Counts: gain of subset S = (sum g)^2 / (S'CS), columns centred.
                let mut tot = vec![0f64; 256];
                for i in &lanes {
                    let (mut b, mut m, mut q, mut w, mut gt) = ([0f64; 8], [0f64; 8], [[0f64; 8]; 8], 0.0, 0.0);
                    for &r in rows { let r = r as usize; let k = cells([self.src.mask(i[0], c.view, r), self.src.mask(i[1], c.view, r), self.src.mask(i[2], c.view, r)], reg[r][c.view as usize][c.region as usize]); let (gg, hh) = (g[r] as f64, h[r] as f64); w += hh; gt += gg;
                        for a in 0..8 { let ka = k[a] as f64; if ka == 0.0 { continue } b[a] += gg * ka; m[a] += hh * ka; for d in 0..=a { q[a][d] += hh * ka * k[d] as f64 } } }
                    for (tab, t) in tot.iter_mut().enumerate().skip(1).take(254) { let (mut x, mut y, mut z) = (0.0, 0.0, 0.0); for a in 0..8 { if tab >> a & 1 == 1 { x += b[a]; y += m[a]; z += q[a][a]; for d in 0..a { if tab >> d & 1 == 1 { z += 2.0 * q[a][d] } } } } let v = z - y * y / w; if v > 1e-3 * w { let x = x - y * gt / w; *t += x * x / v } }
                }
                (0..256).map(|t| (tot[t], t as u8)).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
            }
        }
    }
    pub fn outputs(&self, c: &Gate, n: usize) -> Vec<Vec<f32>> {
        let lanes: Vec<[In; 3]> = if c.fam == 0 { vec![c.i] } else { (0..8).map(|l| c.i.map(|i| lane(i, l))).collect() };
        lanes.iter().map(|i| match &self.src {
            Src::Moves { .. } => { let (a, b, d) = (self.src.col(i[0]), self.src.col(i[1]), self.src.col(i[2])); (0..n).map(|r| (c.tab >> (a[r] | b[r] << 1 | d[r] << 2) & 1) as f32).collect() }
            Src::Boards { reg, .. } => par(n, |r| { let k = cells([self.src.mask(i[0], c.view, r), self.src.mask(i[1], c.view, r), self.src.mask(i[2], c.view, r)], reg[r][c.view as usize][c.region as usize]); (0..8).filter(|t| c.tab >> t & 1 == 1).map(|t| k[t]).sum::<u32>() as f32 }),
        }).collect()
    }
    fn keep(&mut self, c: &Gate, n: usize) {
        let o = if let Src::Moves { .. } = self.src { Some(self.outputs(c, n).swap_remove(0).iter().map(|v| *v as u8).collect::<Vec<u8>>()) } else { None };
        let two = if let Src::Boards { .. } = self.src { let f = |v: u8| par(n, |r| { let m: Vec<u64> = c.i.iter().map(|&i| self.src.mask(i, v, r)).collect(); (0..8).filter(|t| c.tab >> t & 1 == 1).fold(0u64, |o, t| o | (0..3).fold(!0u64, |a, j| a & if t >> j & 1 == 1 { m[j] } else { !m[j] })) }); Some([f(0), f(1)]) } else { None };
        match &mut self.src { Src::Moves { t, .. } => t.push(o.unwrap()), Src::Boards { m, .. } => m.push(two.unwrap()) }
    }
    /// Choose `want` gates (families: `want` instructions of eight answers) on top of `off`. Calls `at` with the scores after each count in `marks`.
    pub fn grow(&mut self, y: &Y, off: &[f32], want: usize, fam: bool, marks: &[usize], seed: u64, mut at: impl FnMut(usize, &[f32])) -> (Vec<Gate>, Vec<f64>) {
        let n = y.n(); let mut r = Rng(seed); let fit: Vec<u32> = (0..n as u32).filter(|&i| y.part[i as usize] == 0).collect();
        let boards = matches!(self.src, Src::Boards { .. });
        let k = threads().max(2) / 2; let small = if boards { 15_000 * k } else { 40_000 * k }; let big = if boards { 60_000 * k } else { 300_000 * k }; let tries = if fam { 250 } else { 700 };
        let mut s = off.to_vec(); let mut out: Vec<Gate> = vec![]; let mut cols: Vec<Vec<f32>> = vec![]; let mut hot: Vec<In> = vec![]; let mut w = vec![];
        while out.len() < want {
            let (mut g, mut h, _) = y.grad(&s);
            let a = r.n(fit.len()); let sub = |k: usize| -> Vec<u32> { if fit.len() <= k { fit.clone() } else { let st = (fit.len() / k).max(1); fit.iter().skip(a % st).step_by(st).cloned().collect() } }; // rows apart from one another
            // Boards: rows drawn by the size of their gradient and weighted back, so that the few surprising ones are nearly all seen.
            let mut draw = |k: usize, g: &mut Vec<f32>, h: &mut Vec<f32>| -> Vec<u32> { if fit.len() <= k { return fit.clone() } let m = fit.iter().map(|&i| g[i as usize].abs() as f64).sum::<f64>(); let (g0, h0) = (g.clone(), h.clone());
                fit.iter().filter(|&&i| { let i = i as usize; let q = (k as f64 * (0.5 * g0[i].abs() as f64 / m + 0.5 / fit.len() as f64)).min(1.0); let on = r.f() < q; if on { g[i] = (g0[i] as f64 / q) as f32; h[i] = (h0[i] as f64 / q) as f32 } on }).cloned().collect() };
            let (gb, hb); let (rs, rb) = if boards { let (mut g2, mut h2) = (g.clone(), h.clone()); let rb = draw(big, &mut g2, &mut h2); let rs = draw(small, &mut g, &mut h); (gb, hb) = (g2, h2); (rs, rb) } else { (gb, hb) = (g.clone(), h.clone()); (sub(small), sub(big)) };
            let ng = if fam { 0 } else { out.iter().take_while(|g| g.layer < 9).count() };
            let layer = |c: &Gate, out: &Vec<Gate>| 1 + c.i.iter().map(|i| if i.place != 2 && i.lit as usize >= L { out[i.lit as usize - L].layer } else { 0 }).max().unwrap();
            let mut mk = |r: &mut Rng| { loop { let mut c = Gate { i: [self.draw(r, ng, &hot), self.draw(r, ng, &hot), self.draw(r, ng, &hot)], view: if boards { r.n(2) as u8 } else { 0 }, region: if boards { r.n(3) as u8 } else { 0 }, fam: fam as u8, ..Default::default() };
                if fam && !c.i.iter().any(|i| i.place != 2 && i.lit < 32) { continue } if self.apart { let p = c.i[0].place; if p == 2 || c.i.iter().any(|i| i.place == 2 && (p == 1 || fam) || i.lit as usize >= L) { continue } for i in &mut c.i { if i.place != 2 { i.place = p } } } if c.i[0] == c.i[1] || c.i[1] == c.i[2] || c.i[0] == c.i[2] { continue } c.layer = layer(&c, &out); if c.layer <= 3 { return c } } };
            let mut cand: Vec<Gate> = (0..tries).map(|_| mk(&mut r)).collect();
            if boards && !fam { // a beam: every literal alone, then with every other, then a third
                let all: Vec<In> = self.lits.iter().map(|&l| In { lit: l, step: 0, place: 0 }).collect(); let mut beam: Vec<Gate> = vec![];
                for v in 0..2 { for g in 0..3 { for &a in &all { beam.push(Gate { i: [a, a, a], view: v, region: g, layer: 1, ..Default::default() }) } } }
                for (level, keep) in [(1, 12), (2, 12), (3, 40)] {
                    let sc = par(beam.len(), |i| self.score(&beam[i], &rs, &g, &h)); for (c, s) in beam.iter_mut().zip(sc) { (c.gain, c.tab) = s }
                    beam.sort_by(|a, b| b.gain.total_cmp(&a.gain)); beam.truncate(keep); if level == 3 { break }
                    beam = beam.iter().flat_map(|c| all.iter().map(|&a| { let mut d = c.clone(); if level == 1 { d.i[1] = a } d.i[2] = a; d })).collect();
                }
                cand.extend(beam);
            }
            for round in 0..3 {
                let sc = par(cand.len(), |i| self.score(&cand[i], &rs, &g, &h)); for (c, s) in cand.iter_mut().zip(sc) { (c.gain, c.tab) = s }
                cand.sort_by(|a, b| b.gain.total_cmp(&a.gain)); cand.truncate(8); if round == 2 { break }
                let base = cand.clone(); for b in &base { for j in 0..3 { for _ in 0..if fam { 6 } else { 14 } { let mut c = b.clone(); c.i[j] = mk(&mut r).i[j]; if self.apart && c.i[j].place != 2 { c.i[j].place = b.i[(j + 1) % 3].place.min(b.i[(j + 2) % 3].place) } if self.apart && (c.i.iter().filter(|i| i.place == 2).count() > 1 || c.i.iter().any(|i| i.place == 1) && c.i.iter().any(|i| i.place != 1)) { continue } if c.i[0] == c.i[1] || c.i[1] == c.i[2] || c.i[0] == c.i[2] || fam && !c.i.iter().any(|i| i.place != 2 && i.lit < 32) { continue } if boards && r.n(4) == 0 { c.region = r.n(3) as u8 } c.layer = layer(&c, &out); if c.layer <= 3 { cand.push(c) } } } }
            }
            let sc = par(cand.len(), |i| self.score(&cand[i], &rb, &gb, &hb)); for (c, s) in cand.iter_mut().zip(sc) { (c.gain, c.tab) = s }
            let c = cand.into_iter().max_by(|a, b| a.gain.total_cmp(&b.gain)).unwrap();
            cols.extend(self.outputs(&c, n)); if !fam { self.keep(&c, n) } for i in c.i { hot.push(i) } if hot.len() > 40 { hot.drain(..3); }
            out.push(c);
            let k = out.len();
            if k % 4 == 0 || marks.contains(&k) || k < 4 { let l = linear(y, &cols, off, 1.0); s = l.0; w = l.1 } else { let nw = if fam { 8 } else { 1 }; let l = linear(y, &cols[cols.len() - nw..], &s.clone(), 1.0); s = l.0 }
            if marks.contains(&k) { at(k, &s) }
        }
        (out, w)
    }
}
