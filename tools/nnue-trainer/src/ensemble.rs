//! CPU-only experiment, no format or inference changes.
use super::*;
use std::sync::OnceLock;

pub(super) fn config() -> (f32, bool, bool) {
    static CFG: OnceLock<(f32, bool, bool)> = OnceLock::new();
    *CFG.get_or_init(|| {
        let alpha = std::env::var("RD_AUX")
            .unwrap_or_else(|_| "0".into())
            .parse()
            .unwrap();
        assert!((0.0..=1.0).contains(&alpha));
        (
            alpha,
            std::env::var_os("RD_SHUFFLE").is_some(),
            std::env::var_os("RD_SPLIT_TARGET").is_some(),
        )
    })
}

// One member of each pair goes to each group, so even shuffled groups have size 16.
fn sign(mask: u16, i: usize) -> f32 {
    if ((mask >> (i / 2)) as usize ^ i) & 1 == 0 {
        1.
    } else {
        -1.
    }
}

fn diff(p: &[f32], sh: Shape, b: usize, scr: &[f32; HS], mask: u16) -> f32 {
    let w3 = head_offs(sh, b)[4];
    (0..H2)
        .map(|i| sign(mask, i) * p[w3 + i] * sq01(scr[H1 + i]))
        .sum()
}

fn derivative(x: f32, target: f32) -> f32 {
    let v = sigmoid(x);
    2. * (v - target) * v * (1. - v)
}

pub(super) fn adjust(
    p: &[f32],
    sh: Shape,
    s: &Sample,
    out: f32,
    g: f32,
    scr: &mut [f32; HS],
) -> f32 {
    let (alpha, shuffle, split) = config();
    if alpha == 0. {
        return g;
    }
    assert!(sh.skip());
    let mask = if shuffle {
        let h = s.f[0][..s.n]
            .iter()
            .fold(2166136261u32, |h, &x| (h ^ x as u32).wrapping_mul(16777619));
        (h >> 16) as u16
    } else {
        0
    };
    gradients(
        p,
        sh,
        s,
        out,
        g,
        scr,
        alpha,
        mask,
        if split { s.contrast } else { 0. },
    )
}

fn gradients(
    p: &[f32],
    sh: Shape,
    s: &Sample,
    out: f32,
    g: f32,
    scr: &mut [f32; HS],
    alpha: f32,
    mask: u16,
    contrast: f32,
) -> f32 {
    let d = diff(p, sh, s.bucket, scr, mask);
    let (a, b) = (
        derivative(out + d, s.target + contrast),
        derivative(out - d, s.target - contrast),
    );
    scr[HS - 2] = alpha * 0.5 * (a - b);
    scr[HS - 1] = mask as f32;
    (1. - alpha) * g + alpha * 0.5 * (a + b)
}
pub(super) fn lane(g: f32, extra: f32, mask: u16, i: usize) -> f32 {
    g + sign(mask, i) * extra
}

// Probe a quantised export. Also compute the free mean with another seed.
pub(super) fn probe(args: &[String]) {
    let (p, sh) = load_net(Path::new(&args[0]), 8, 1);
    let (q, other) = load_net(Path::new(&args[1]), 8, 1);
    assert_eq!(other, sh);
    assert!(sh.skip() && p[sh.out_w()..sh.out_b()].iter().all(|x| *x == 0.));
    let pt = outfit::all_w1t(&p, sh);
    let qt = outfit::all_w1t(&q, sh);
    let recs = read_recs(Path::new(&args[2]));
    let mut acc = vec![0.; 2 * sh.h];
    let mut scr = [0.; HS];
    for block in recs.chunks(4096) {
        let mut totals = [0f64; 7];
        for r in block {
            let s = decode(r, 0.5, 8, false, NO_BUCKETS);
            let ref_out = outfit::forward_acc(&q, sh, &s, &mut acc, &qt[s.bucket]);
            let out = outfit::forward_acc(&p, sh, &s, &mut acc, &pt[s.bucket]);
            head_fwd_acc(&p, sh, s.bucket, &acc, Some(&pt[s.bucket]), &mut scr);
            let d = diff(&p, sh, s.bucket, &scr, 0);
            let common = p[sh.out_b() + s.bucket] + p[head_offs(sh, s.bucket)[5]] + scr[H1 - 1];
            for (j, x) in [
                out,
                out + d,
                out - d,
                common,
                0.5 * (out + ref_out),
                ref_out,
            ]
            .into_iter()
            .enumerate()
            {
                totals[j] += ((sigmoid(x) - s.target) as f64).powi(2);
            }
            totals[6] += (d as f64).abs() * 2. * SCALE as f64;
        }
        println!(
            "{} {}",
            block.len(),
            totals.map(|x| x.to_string()).join(" ")
        );
    }
}

#[test]
fn correct_gradients() {
    let sh = Shape {
        h: 128,
        kb: 1,
        buckets: 1,
        hd: 3,
    };
    let mut p = init_params(sh, &mut Rng(123));
    let s = Sample {
        f: [[0; 32]; 2],
        n: 0,
        bucket: 0,
        target: 0.14,
        contrast: 0.1,
    };
    let [_, b1, w2, b2, w3, b3] = head_offs(sh, 0);
    p[b1..b1 + H1].fill(0.43);
    p[b2..b2 + H2].fill(0.51);
    for (mask, contrast) in [(0, 0.), (0xabcd, 0.), (0, 0.1)] {
        let calc = |v: &[f32]| {
            let mut scr = [0.; HS];
            let out = v[sh.out_b()] + head_forward(v, sh, 0, |_| 0., None, &mut scr);
            let d = diff(v, sh, 0, &scr, mask);
            let loss = |x| (sigmoid(x) - s.target).powi(2);
            (
                0.75 * loss(out)
                    + 0.125
                        * ((sigmoid(out + d) - s.target - contrast).powi(2)
                            + (sigmoid(out - d) - s.target + contrast).powi(2)),
                out,
                scr,
            )
        };
        let (_, out, mut scr) = calc(&p);
        let g = gradients(
            &p,
            sh,
            &s,
            out,
            derivative(out, s.target),
            &mut scr,
            0.25,
            mask,
            contrast,
        );
        head_backward(&p, sh, 0, g, &mut scr);
        let mut gr = vec![0.; sh.len()];
        head_small_grads(sh, 0, g, &scr, &mut gr, 0, 0, 1);
        gr[sh.out_b()] = g;
        for i in [
            sh.out_b(),
            b1,
            b1 + H1 - 1,
            w2,
            w2 + H1,
            b2,
            b2 + 1,
            w3,
            w3 + 1,
            b3,
        ] {
            let initial = p[i];
            p[i] = initial + 0.002;
            let hi = calc(&p).0;
            p[i] = initial - 0.002;
            let lo = calc(&p).0;
            p[i] = initial;
            assert!(
                ((hi - lo) / 0.004 - gr[i]).abs() < 4e-5,
                "{i} {} {}",
                (hi - lo) / 0.004,
                gr[i]
            );
        }
    }
}

// Applied before the first step and after every CPU update. Adam's
// disconnected coordinates are never used, including during export.
pub(super) fn separate(p: &mut [f32], sh: Shape) {
    assert!(sh.skip());
    for b in 0..sh.buckets {
        let w2 = head_offs(sh, b)[2];
        for m in 0..H2 {
            for k in 0..sh.h1_act() {
                if (k ^ m) & 1 == 1 {
                    p[w2 + m * H1 + k] = 0.;
                }
            }
        }
    }
}
