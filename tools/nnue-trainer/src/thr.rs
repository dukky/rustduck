//! Research only (thresholds-0101): records that carry the threshold their value was held against in a search.
//!
//! A record's padding: bytes 28..30 the threshold where the net's output meets it (side to move's view, net units, never 0),
//! 30..32 what cutting there is worth, sigmoid(deep value) - sigmoid(threshold), times 20,000. Such a record is taught its score alone (no game result).
//!
//! `--thr real|weight|only,MU,S`: besides the squared error of the value, MU times the expected regret of the decision "at or over the
//! threshold", with a spread of S net units: -gain * Phi((o - threshold) / S). `weight`: no regret, but the squared error counts
//! 1 + k bell times, k chosen so that it pulls as hard as `real` at the threshold. `only`: the regret without the squared error.
//! Without the option the thresholds are ignored (the value control).

use crate::{sigmoid, Rec, SCALE};
use std::sync::OnceLock;

pub struct Opt {
    mode: u8,
    mu: f32,
    s: f32,
}
pub static OPT: OnceLock<Opt> = OnceLock::new();

pub fn option(v: &str) {
    let f: Vec<&str> = v.split(',').collect();
    let mode = 1 + ["real", "weight", "only"].iter().position(|m| *m == f[0]).expect("--thr real|weight|only,MU,S") as u8;
    OPT.set(Opt { mode, mu: f[1].parse().unwrap(), s: f[2].parse::<f32>().unwrap() / SCALE }).ok().unwrap();
}

/// (threshold in units of the net's output, gain of cutting)
#[inline]
pub fn of(r: &Rec) -> Option<(f32, f32)> {
    let t = i16::from_le_bytes([r[28], r[29]]);
    (t != 0).then(|| (t as f32 / SCALE, i16::from_le_bytes([r[30], r[31]]) as f32 / 20000.0))
}

/// dLoss/d(net output)
#[inline]
pub fn grad(out: f32, pred: f32, err: f32, r: &Rec) -> f32 {
    let g = 2.0 * err * pred * (1.0 - pred);
    let (Some(o), Some((t, gain))) = (OPT.get(), of(r)) else { return g };
    let z = (out - t) / o.s;
    let bell = (-0.5 * z * z).exp();
    let pull = o.mu * 0.398_942_3 / o.s;
    match o.mode {
        1 => g - pull * gain * bell,
        2 => g * (1.0 + 2.0 * pull * bell),
        _ => -pull * gain * bell,
    }
}

/// `rec-eval --net N --data F --out O [--skip BYTES]`: the net's output for every record (side to move, net units, f32); SKIP bytes follow each record in F.
pub fn cmd(args: &[String]) {
    let v = |n: &str| args.iter().position(|a| a == n).map(|i| args[i + 1].clone());
    let kl = crate::KingLayout::by_name(&v("--king-buckets").unwrap_or("kb64-a".into()));
    let (p, sh) = crate::load_net(std::path::Path::new(&v("--net").unwrap()), v("--buckets").map_or(8, |b| b.parse().unwrap()), kl.kb());
    let b = std::fs::read(v("--data").unwrap()).unwrap();
    let size = 32 + v("--skip").map_or(0, |s| s.parse::<usize>().unwrap());
    let recs: Vec<Rec> = b.chunks_exact(size).map(|c| c[..32].try_into().unwrap()).collect();
    let e = crate::score_eval_pairs(&p, sh, kl, &recs, v("--threads").map_or(2, |t| t.parse().unwrap()));
    let out: Vec<u8> = e.iter().zip(&recs).flat_map(|(e, r)| ((if r[27] == 1 { -e.1 } else { e.1 }) as f32).to_le_bytes()).collect();
    std::fs::write(v("--out").unwrap(), out).unwrap();
}

#[test]
fn regret_gradient_matches_finite_difference() {
    let mut r: Rec = [0; 32];
    r[28..30].copy_from_slice(&120i16.to_le_bytes());
    r[30..32].copy_from_slice(&(-3000i16).to_le_bytes());
    let (t, gain) = of(&r).unwrap();
    OPT.set(Opt { mode: 1, mu: 0.3, s: 50.0 / SCALE }).ok();
    let phi = |x: f64| (0..20000).map(|i| -8.0 + (i as f64 + 0.5) * (x + 8.0) / 20000.0).map(|u| (-0.5 * u * u).exp()).sum::<f64>() * (x + 8.0) / 20000.0 / (2.0 * std::f64::consts::PI).sqrt();
    let y = 0.45f64;
    let loss = |o: f64| (1.0 / (1.0 + (-o).exp()) - y).powi(2) - 0.3 * gain as f64 * phi((o - t as f64) / (50.0 / 400.0));
    for o in [0.1f64, 0.3, 0.42] {
        let p = sigmoid(o as f32);
        let g = grad(o as f32, p, p - y as f32, &r) as f64;
        let d = (loss(o + 1e-4) - loss(o - 1e-4)) / 2e-4;
        assert!((g - d).abs() < 1e-4, "{g} {d}");
    }
}
