//! Per perspective, independent encoders of pawn and minor bitboards.
//! Cache boundary is Context, before readout. Training recomputes it while
//! parameters change. The readout also receives the live piece IDs.
use super::*;
const C: usize = 16;
const D: usize = 32;
const W: usize = 2 * D;
type Context = [[f32; C]; 2];
#[derive(Clone, Copy)]
pub(super) enum Readout {
    Add,
    Interact,
}
impl Readout {
    pub(super) fn parse(name: &str) -> Option<Self> {
        match name {
            "pm-add" => Some(Self::Add),
            "pm-cross" => Some(Self::Interact),
            _ => None,
        }
    }
    fn forward(self, ctx: &Context, _pieces: &[u16], out: &mut [f32]) {
        for j in 0..C {
            let (a, b) = (ctx[0][j], ctx[1][j]);
            out[j] = (a + b) * std::f32::consts::FRAC_1_SQRT_2
                + match self {
                    Self::Add => 0.,
                    Self::Interact => a * b,
                };
        }
    }
    fn backward(self, ctx: &Context, _pieces: &[u16], dc: &[f32]) -> Context {
        std::array::from_fn(|g| {
            std::array::from_fn(|j| {
                let k = match self {
                    Self::Add => 0.,
                    Self::Interact => ctx[1 - g][j],
                };
                dc[j] * (std::f32::consts::FRAC_1_SQRT_2 + k)
            })
        })
    }
}
pub(super) fn shape() -> [(usize, usize); N] {
    [
        (384, W),
        (2, W),
        (2 * D, C),
        (2, C),
        (BUCKETS * 2 * C, H1),
        (0, 1),
        (0, 1),
    ]
}
fn id(m: u16) -> Option<(usize, usize)> {
    let m = m as usize;
    let k = (m % 384) / 64;
    (k <= 2).then_some(((k != 0) as usize, (m / 384) * 192 + m % 384))
}
fn pieces<'a>(x: Facts<'a>, i: usize) -> &'a [u16] {
    &x.men[i / 2][i % 2][..x.nm[i / 2] as usize]
}
fn context(v: &[f32]) -> Context {
    std::array::from_fn(|g| std::array::from_fn(|j| clip(v[g * C + j])))
}
pub(super) fn forward(r: Readout, t: &[&[f32]; N], x: Facts, s: &mut Scratch) {
    let n = x.men.len() * 2;
    s.u0.resize(n * 2 * W, 0.);
    s.e.resize(n * 2 * D, 0.);
    s.u.resize(n * 2 * C, 0.);
    s.c.resize(n * C, 0.);
    for i in 0..n {
        let a = &mut s.u0[i * 2 * W..][..2 * W];
        a.copy_from_slice(t[LEAF]);
        for (g, k) in pieces(x, i).iter().copied().filter_map(id) {
            for (u, w) in a[g * W..][..W].iter_mut().zip(&t[ROWS][k * W..]) {
                *u += w;
            }
        }
    }
    glu(&s.u0, &mut s.e, D);
    for i in 0..n {
        let u = &mut s.u[i * 2 * C..][..2 * C];
        u.copy_from_slice(t[BIAS]);
        for g in 0..2 {
            mul(
                &t[MATS][g * D * C..][..D * C],
                &s.e[(2 * i + g) * D..][..D],
                &mut u[g * C..][..C],
            );
        }
        r.forward(&context(u), pieces(x, i), &mut s.c[i * C..][..C]);
    }
}
pub(super) fn backward(
    r: Readout,
    t: &[&[f32]; N],
    x: Facts,
    s: &mut Scratch,
    g: &mut [Vec<f32>; N],
) {
    for i in 0..x.men.len() * 2 {
        let u = &s.u[i * 2 * C..][..2 * C];
        let mut du = r.backward(&context(u), pieces(x, i), &s.dc[i * C..][..C]);
        let mut de = [0.; 2 * D];
        for b in 0..2 {
            for j in 0..C {
                if u[b * C + j].abs() >= 1. {
                    du[b][j] = 0.;
                }
                g[BIAS][b * C + j] += du[b][j];
            }
            let e = &s.e[(2 * i + b) * D..][..D];
            for k in 0..D {
                let q = (b * D + k) * C;
                for j in 0..C {
                    g[MATS][q + j] += e[k] * du[b][j];
                    de[b * D + k] += du[b][j] * t[MATS][q + j];
                }
            }
        }
        let mut d = [0.; 2 * W];
        glu_back(&s.u0[i * 2 * W..][..2 * W], &de, &mut d, D);
        for (db, v) in g[LEAF].iter_mut().zip(d) {
            *db += v;
        }
        for (b, k) in pieces(x, i).iter().copied().filter_map(id) {
            for (dw, v) in g[ROWS][k * W..][..W].iter_mut().zip(&d[b * W..]) {
                *dw += v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_inputs_and_derivatives() {
        let mut ids = [[[0; 32]; 2]; 1];
        ids[0][0][..6].copy_from_slice(&[8, 92, 142, 300, 392, 511]);
        ids[0][1][..6].copy_from_slice(&[12, 400, 503, 557, 701, 759]);
        let facts = |men| Facts {
            men,
            nm: &[6],
            rel: &[],
            nr: &[],
        };
        let shape = shape();
        let mut weights: [Vec<f32>; N] = std::array::from_fn(|i| {
            (0..shape[i].0 * shape[i].1)
                .map(|j| ((j * 107 + i * 307) % 991) as f32 * 0.0002 - 0.099)
                .collect()
        });
        for r in [Readout::Add, Readout::Interact] {
            let mut s = Scratch::default();
            let x = facts(&ids);
            let t = weights.each_ref().map(|a| a.as_slice());
            forward(r, &t, x, &mut s);
            let mut variant = ids;
            variant[0][0][3] += 1;
            let mut b = Scratch::default();
            forward(r, &t, facts(&variant), &mut b);
            assert_eq!(b.c, s.c, "irrelevant piece");
            variant[0][0][0] += 1;
            forward(r, &t, facts(&variant), &mut b);
            assert_ne!(b.u[..C], s.u[..C]);
            assert_eq!(b.u[C..], s.u[C..], "pawn edit changed minor context");
            variant = ids;
            variant[0][0][1] += 1;
            forward(r, &t, facts(&variant), &mut b);
            assert_eq!(b.u[..C], s.u[..C], "knight edit changed pawn context");
            assert_ne!(b.u[C..2 * C], s.u[C..2 * C]);
            s.dc = (0..2 * C).map(|j| (j as f32 - 14.) / 23.).collect();
            let mut grad = weights.each_ref().map(|a| vec![0.; a.len()]);
            backward(r, &t, x, &mut s, &mut grad);
            let loss = |w: &[Vec<f32>; N]| {
                let mut v = Scratch::default();
                forward(r, &w.each_ref().map(|a| a.as_slice()), x, &mut v);
                v.c.iter()
                    .zip(&s.dc)
                    .map(|(&a, &d)| a as f64 * d as f64)
                    .sum::<f64>()
            };
            for k in [ROWS, LEAF, MATS, BIAS] {
                let mut checked = 0;
                for (j, &d) in grad[k].iter().enumerate() {
                    if d == 0. {
                        continue;
                    }
                    let old = weights[k][j];
                    weights[k][j] = old + 0.001;
                    let hi = loss(&weights);
                    weights[k][j] = old - 0.001;
                    let lo = loss(&weights);
                    weights[k][j] = old;
                    let approx = (hi - lo) / 0.002;
                    assert!(
                        (approx - d as f64).abs() < 0.00015,
                        "{k} {j} {approx} vs {d}"
                    );
                    checked += 1;
                }
                assert!(checked >= 2 * C);
            }
        }
    }
}
