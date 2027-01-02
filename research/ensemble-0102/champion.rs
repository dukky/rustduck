// Frozen first layer from the shipped network. Only W2, b2, W3, b3 vary.
const N: usize = 578;
type X = [f32; 19];
type W = [f32; N];
type Model = [W; 8];
fn read<const D: usize>(file: &str) -> Vec<[f32; D]> {
    let raw = std::fs::read(file).unwrap();
    assert_eq!(raw.len() % (D * 4), 0);
    raw.chunks_exact(D * 4)
        .map(|r| {
            std::array::from_fn(|i| f32::from_le_bytes(r[4 * i..4 * i + 4].try_into().unwrap()))
        })
        .collect()
}
fn prob(x: f32) -> f32 {
    1. / (1. + (-x).exp())
}
fn sq(x: f32) -> f32 {
    x.clamp(0., 1.).powi(2)
}
fn grad(x: f32, t: f32) -> f32 {
    let y = prob(x);
    2. * (y - t) * y * (1. - y)
}
fn forward(x: &X, p: &W) -> (f32, f32, [f32; 32]) {
    let mut z = [0.; 32];
    let mut y = p[576];
    let mut d = 0.;
    for i in 0..32 {
        let mut a = p[512 + i];
        for k in 0..15 {
            a += p[i * 16 + k] * sq(x[k]);
        }
        z[i] = a;
        let v = p[544 + i] * sq(a);
        y += v;
        d += if i % 2 == 0 { v } else { -v };
    }
    (y + x[15] + p[577], d, z)
}
fn score(data: &[X], p: &Model, verify: bool) -> f64 {
    data.iter()
        .map(|x| {
            let w = &p[x[16] as usize];
            let (y, _, _) = forward(x, w);
            if verify {
                assert!(
                    (y - w[577] - x[18]).abs() < 0.00003,
                    "mismatch {y} {} {}",
                    w[577],
                    x[18]
                );
            }
            ((prob(y) - x[17]) as f64).powi(2)
        })
        .sum::<f64>()
        / data.len() as f64
}
fn fit(data: &[X], mut p: Model, alpha: f32, center: bool) -> Model {
    let mut offsets = [0.; 8];
    if center {
        let mut count = [0usize; 8];
        for x in data.iter().take(32768) {
            let b = x[16] as usize;
            offsets[b] += forward(x, &p[b]).1;
            count[b] += 1;
        }
        for b in 0..8 {
            offsets[b] /= count[b].max(1) as f32;
        }
    }
    let mut m = [[0.; N]; 8];
    let mut v = m;
    for (i, batch) in data.chunks_exact(2048).enumerate() {
        let mut g = [[0.; N]; 8];
        for x in batch {
            let b = x[16] as usize;
            let w = &p[b];
            let (y, raw, z) = forward(x, w);
            let d = raw - offsets[b];
            let t = x[17];
            let full = (1. - alpha) * grad(y, t);
            let a = alpha * grad(y + d, t);
            let c = alpha * grad(y - d, t);
            g[b][576] += full + 0.5 * (a + c);
            for j in 0..32 {
                let h = full + if j % 2 == 0 { a } else { c };
                g[b][544 + j] += h * sq(z[j]);
                if z[j] > 0. && z[j] < 1. {
                    let dz = 2. * h * w[544 + j] * z[j];
                    g[b][512 + j] += dz;
                    for k in 0..15 {
                        g[b][j * 16 + k] += dz * sq(x[k]);
                    }
                }
            }
        }
        let t = (i + 1) as i32;
        let lr = 0.0003 * (1. - 0.9 * i as f32 / (data.len() / 2048) as f32);
        for b in 0..8 {
            for j in 0..577 {
                let u = g[b][j] / 2048.;
                m[b][j] = 0.9 * m[b][j] + 0.1 * u;
                v[b][j] = 0.999 * v[b][j] + 0.001 * u * u;
                let step = lr * (m[b][j] / (1. - 0.9f32.powi(t)))
                    / ((v[b][j] / (1. - 0.999f32.powi(t))).sqrt() + 1e-8);
                p[b][j] -= step;
            }
        }
    }
    for w in &mut p {
        for x in &mut w[..577] {
            *x = (*x * 8192.).round().clamp(-32768., 32767.) / 8192.;
        }
    }
    p
}
fn main() {
    let p: Model = read("params").try_into().unwrap();
    let train = read::<19>("train.z");
    let g = read::<19>("g19.z");
    let mar = read::<19>("march.z");
    println!("arm,part,g19,march");
    println!(
        "start,0,{:.10},{:.10}",
        score(&g, &p, true),
        score(&mar, &p, true)
    );
    for (i, data) in train.chunks_exact(524288).enumerate() {
        for (label, a, c) in [
            ("base", 0., false),
            ("fixed", 0.25, false),
            ("weak", 0.025, false),
            ("centered", 0.25, true),
        ] {
            let q = fit(data, p, a, c);
            println!(
                "{label},{i},{:.10},{:.10}",
                score(&g, &q, false),
                score(&mar, &q, false)
            );
        }
    }
}
