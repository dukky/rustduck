//! Tests of `--factorise-levels` (F + K[king] + M[band] + W[block]).
use super::tests::{isas, reference_step, test_recs};
use super::*;

const LAYOUTS_UNDER_TEST: [&str; 3] = ["kb16m-s4", "kb16m-e4", "kb16m-e2"];

const OFF: [f32; 4] = [1.0; 4];

/// A training vector with every level non-zero and live accumulators.
fn random_start(sh: Shape, fac: Fac, a: f32, seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let mut p = init_factor(sh, &mut rng);
    p.resize(sh.len() + fac.total(), 0.0);
    let (n, ftb) = (sh.len(), sh.ft_b());
    for (i, x) in p.iter_mut().enumerate() {
        if i < ftb || i >= n {
            *x += rng.uniform(a);
        } else if i < sh.out_w() {
            *x = 0.2;
        }
    }
    p
}

fn zeros(n: usize) -> Adam {
    Adam { m: AVec::zeros(n), v: AVec::zeros(n), step: 0 }
}

fn bits(x: &[f32]) -> Vec<u32> {
    x.iter().map(|v| v.to_bits()).collect()
}

/// The layout's block numbering really is band * kings + king, so a level
/// block collects exactly the blocks of one king bucket / one band.
#[test]
fn blocks_are_band_major() {
    for name in LAYOUTS_UNDER_TEST {
        let kl = KingLayout::by_name(name);
        let kings = kl.king_kb();
        let mut seen = std::collections::HashSet::new();
        for r in test_recs(40).0 {
            let s = decode(&r, 0.5, 8, false, kl);
            let own_king = |side: usize| *s.f[side][..s.n].iter().find(|&&f| f as usize % INPUTS / 64 == 5).unwrap();
            for side in 0..2 {
                let (b, ksq) = (own_king(side) as usize / INPUTS, own_king(side) as usize % 64);
                assert!(s.f[side][..s.n].iter().all(|&f| f as usize / INPUTS == b));
                let [g, k, m] = level_blocks(b, kings);
                assert_eq!((g, k), (0, 1 + kl.buckets[ksq] as usize), "{name}");
                assert!(m > kings && m <= kings + kl.experts as usize);
                seen.insert(m);
            }
        }
        assert!(seen.len() > 1, "{name}: test positions in one band only");
    }
}

/// Finite differences on an F, a K, an M and a W element, on the folded net.
#[test]
fn gradient_of_every_level() {
    let kl = KingLayout::by_name("kb16m-s4");
    let sh = Shape { h: 16, buckets: 2, kb: kl.kb(), hd: 0 };
    let fac = Fac::levels(sh, kl.king_kb());
    let p = random_start(sh, fac, 0.03, 3);
    let (recs, mirror) = test_recs(12);
    let (g, _, _) = reference_step(&p, sh, kl, fac, true, &recs, &mirror, &mut zeros(p.len()));
    let samples: Vec<Sample> = recs.iter().zip(&mirror).map(|(r, &m)| decode(r, 0.5, 2, m, kl)).collect();
    let loss = |q: &[f32]| {
        let mut mm = vec![0.0f32; sh.len()];
        merge_factor(q, sh, fac, &mut mm);
        let mut acc = vec![0.0; 2 * sh.h];
        samples.iter().map(|s| (sigmoid(forward(&mm, sh, s, &mut acc)) - s.target).powi(2) as f64).sum::<f64>()
    };
    for s in &samples[..4] {
        let row = s.f[0][1] as usize;
        let (b, at) = (row / INPUTS, row % INPUTS * sh.h + 3);
        for (what, l) in ["F", "K", "M"].iter().zip(level_blocks(b, fac.kings)) {
            let want: f32 = (0..sh.kb).filter(|&x| level_blocks(x, fac.kings).contains(&l)).map(|x| g[x * fac.fl + at]).sum();
            check(&p, sh.len() + l * fac.fl + at, want, &loss, what);
        }
        check(&p, b * fac.fl + at, g[b * fac.fl + at], &loss, "W");
    }
    fn check(p: &[f32], i: usize, want: f32, loss: &dyn Fn(&[f32]) -> f64, what: &str) {
        let (mut a, mut b) = (p.to_vec(), p.to_vec());
        a[i] += 1e-3;
        b[i] -= 1e-3;
        let num = (loss(&a) - loss(&b)) / 2e-3;
        assert!((num - want as f64).abs() < 1e-4 + 2e-2 * num.abs(), "{what}: numeric {num} vs {want}");
    }
}

/// The batch trainer (unfused and fused, every ISA) against the reference:
/// loss, gradient, params and moments of every level bit for bit; and the
/// folded net gives the training forward's loss exactly.
#[test]
fn batch_trainer_matches_reference_and_fold() {
    for (name, h, hd, wd_active, lr) in [
        ("kb16m-s4", 32, 0, true, OFF),
        ("kb16m-e4", 16, 0, false, OFF),
        ("kb16m-e2", 64, 0, true, OFF),
        ("kb16m-s4", 32, 2, true, OFF),
        ("kb16m-s4", 32, 2, true, [0.7, 0.3, 0.0, 0.55]),
        ("kb16m-e2", 16, 0, false, [0.6; 4]),
    ] {
        let kl = KingLayout::by_name(name);
        let sh = Shape { h, buckets: 8, kb: kl.kb(), hd: 0 };
        let fac = Fac { lr, ..Fac::levels(sh, kl.king_kb()) };
        let mut p = random_start(sh, fac, 0.05, 5);
        let sh = Shape { hd, ..sh };
        if hd > 0 {
            let shared = p.split_off(Shape { hd: 0, ..sh }.len());
            p = add_head(&p, Shape { hd: 0, ..sh }, hd, &mut Rng::new(8));
            p.extend(shared);
        }
        let n = p.len();
        assert_eq!(n, sh.len() + (1 + kl.king_kb() + kl.experts as usize) * INPUTS * h);
        let (recs, mirror) = test_recs(301);
        let mut ropt = zeros(n);
        let (g1, l1, p1) = reference_step(&p, sh, kl, fac, wd_active, &recs, &mirror, &mut ropt);
        let (_, l2, p2) = reference_step(&p1, sh, kl, fac, wd_active, &recs[..200], &mirror[..200], &mut ropt);
        for isa in isas() {
            for (threads, fused) in [(1, false), (3, false), (1, true), (3, true)] {
                let what = format!("{name} H={h} hd={hd} lr={lr:?} {isa:?} threads={threads} fused={fused}");
                let mut bt = batch::BatchTrainer::new(sh, 64, true, fac.fl, wd_active).with_levels(fac.kings).with_levels_lr(lr);
                bt.isa = isa;
                let (mut q, mut opt) = (AVec::from(p.clone()), zeros(n));
                batch::Pool::with(threads, |pool| {
                    for (k, (len, want)) in [(301, l1), (200, l2)].into_iter().enumerate() {
                        let (r, m) = (&recs[..len], &mirror[..len]);
                        let l = if fused {
                            bt.step(pool, &mut q, &mut opt, r, m, 0.5, kl, 1e-3, 0.01)
                        } else {
                            let l = bt.batch(pool, &q, r, m, 0.5, kl);
                            if k == 0 {
                                assert_eq!(bits(&bt.gradient()), bits(&g1), "{what}: gradient");
                            }
                            bt.adam(pool, &mut q, &mut opt, 1e-3, 0.01, 1.0 / len as f32);
                            l
                        };
                        assert_eq!(l, want, "{what}: loss of step {k}");
                    }
                    bt.export(&mut q, &mut opt);
                    assert_eq!(bits(&q), bits(&p2), "{what}: params");
                    assert_eq!(bits(&opt.m), bits(&ropt.m), "{what}: m");
                    assert_eq!(bits(&opt.v), bits(&ropt.v), "{what}: v");
                    // Fold after training: a plain bucketed net without any
                    // factoriser has the same loss as the live trainer.
                    let mut folded = vec![0.0f32; sh.len()];
                    merge_factor(&q, sh, fac, &mut folded);
                    let live = bt.with_loss(pool, &q, &recs, &mirror, kl);
                    let mut plain = batch::BatchTrainer::new(sh, 64, true, 0, false);
                    plain.isa = isa;
                    assert_eq!(live, plain.batch(pool, &folded, &recs, &mirror, 0.5, kl), "{what}: folded loss");
                });
            }
        }
    }
}

impl batch::BatchTrainer {
    /// Loss of a batch on the trainer's own forward weights (no re-sync).
    fn with_loss(&mut self, pool: &batch::Pool, p: &[f32], recs: &[Rec], mirror: &[bool], kl: &KingLayout) -> f64 {
        self.forget_ft_state();
        self.batch(pool, p, recs, mirror, 0.5, kl)
    }
}

/// Levels at 0 with no AdamW step are the flat factoriser; the first step's
/// F and W are the flat factoriser's bits (K and M only add to the sum).
#[test]
fn first_step_of_f_and_w_is_the_flat_factorisers() {
    let kl = KingLayout::by_name("kb16m-s4");
    let sh = Shape { h: 32, buckets: 8, kb: kl.kb(), hd: 0 };
    let (flat, fac) = (Fac::new(sh, true), Fac::levels(sh, kl.king_kb()));
    let p0 = init_factor(sh, &mut Rng::new(4));
    let (recs, mirror) = test_recs(200);
    let run = |f: Fac| {
        let mut p = p0.clone();
        p.resize(sh.len() + f.total(), 0.0);
        let (mut p, n) = (AVec::from(p.clone()), p.len());
        let mut opt = zeros(n);
        let mut bt = batch::BatchTrainer::new(sh, 64, false, f.fl, true).with_levels(f.kings);
        let l = batch::Pool::with(2, |pool| bt.step(pool, &mut p, &mut opt, &recs, &mirror, 0.5, kl, 1e-3, 0.0));
        bt.export(&mut p, &mut opt);
        (l, bits(&p[..flat.total() + sh.len()]), p[flat.total() + sh.len()..].to_vec())
    };
    let (a, b) = (run(flat), run(fac));
    assert_eq!((a.0, a.1), (b.0, b.1));
    assert!(a.2.is_empty() && b.2.iter().any(|&x| x != 0.0));
}

/// `--levels-lr`: from zero moments and wd 0 a level's step is its multiplier
/// times the plain step, and K = M = 0 is the flat factoriser bit for bit.
#[test]
fn levels_lr_scales_each_level() {
    let kl = KingLayout::by_name("kb16m-s4");
    let sh = Shape { h: 32, buckets: 8, kb: kl.kb(), hd: 0 };
    let fac = Fac::levels(sh, kl.king_kb());
    let p0 = random_start(sh, fac, 0.02, 9);
    let (recs, mirror) = test_recs(200);
    let run = |f: Fac, steps: usize, p0: &[f32]| {
        let (mut p, mut opt) = (AVec::from(p0.to_vec()), zeros(p0.len()));
        let mut bt = batch::BatchTrainer::new(sh, 64, false, f.fl, true).with_levels(f.kings).with_levels_lr(f.lr);
        batch::Pool::with(2, |pool| {
            for _ in 0..steps {
                bt.step(pool, &mut p, &mut opt, &recs, &mirror, 0.5, kl, 1e-3, 0.0);
            }
        });
        bt.export(&mut p, &mut opt);
        p.to_vec()
    };
    let lr = [0.5, 0.25, 0.125, 2.0];
    let (one, scaled) = (run(fac, 1, &p0), run(Fac { lr, ..fac }, 1, &p0));
    let (n, ftb) = (sh.len(), sh.ft_b());
    let mut moved = [0usize; 4];
    for i in 0..p0.len() {
        let l = match i {
            _ if i < ftb => 3,
            _ if i < n => {
                assert_eq!(one[i].to_bits(), scaled[i].to_bits(), "bias / output {i}");
                continue;
            }
            _ => [0, 1, 2][((i - n) / fac.fl > 0) as usize + ((i - n) / fac.fl > fac.kings) as usize],
        };
        let (a, b) = (one[i] - p0[i], scaled[i] - p0[i]);
        assert!((b - lr[l] * a).abs() < 1e-6, "level {l} at {i}: {b} vs {} * {a}", lr[l]);
        moved[l] += (a != 0.0) as usize;
    }
    assert!(moved.iter().all(|&m| m > 1000), "{moved:?}");
    let flat = Fac::new(sh, true);
    let q0 = &random_start(sh, flat, 0.02, 9);
    let mut z = q0.clone();
    z.resize(n + fac.total(), 0.0);
    let (a, b) = (run(flat, 5, q0), run(Fac { lr: [1.0, 0.0, 0.0, 1.0], ..fac }, 5, &z));
    assert_eq!(bits(&a), bits(&b[..a.len()]));
    assert!(b[a.len()..].iter().all(|&x| x == 0.0));
}

/// Checkpoint and resume: 3 + 3 steps through a checkpoint file = 6 steps;
/// a checkpoint of the flat factoriser is refused.
#[test]
fn checkpoint_resume_is_exact() {
    let kl = KingLayout::by_name("kb16m-s4");
    let sh = Shape { h: 32, buckets: 8, kb: kl.kb(), hd: 0 };
    let fac = Fac::levels(sh, kl.king_kb());
    let (recs, mirror) = test_recs(300);
    let steps = |p: Vec<f32>, mut opt: Adam, from: usize, to: usize| {
        let mut p = AVec::from(p);
        let mut bt = batch::BatchTrainer::new(sh, 64, false, fac.fl, true).with_levels(fac.kings);
        batch::Pool::with(2, |pool| {
            for k in from..to {
                bt.step(pool, &mut p, &mut opt, &recs[k * 50..k * 50 + 50], &mirror[k * 50..k * 50 + 50], 0.5, kl, 1e-3, 0.01);
            }
        });
        bt.export(&mut p, &mut opt);
        (p.to_vec(), opt)
    };
    let p0 = random_start(sh, fac, 0.05, 6);
    let n = p0.len();
    let (pa, oa) = steps(p0.clone(), zeros(n), 0, 6);
    let (pb, ob) = steps(p0, zeros(n), 0, 3);
    let dir = std::env::temp_dir().join(format!("nnue-levels-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.ckpt");
    save_ckpt(&path, sh, kl, fac, &pb, &ob, 150);
    let (pc, oc, seen) = load_ckpt(&path, sh, kl, fac);
    assert_eq!((seen, oc.step), (150, 3));
    let (pd, od) = steps(pc, oc, 3, 6);
    assert_eq!(bits(&pa), bits(&pd));
    assert_eq!((bits(&oa.m), bits(&oa.v), oa.step), (bits(&od.m), bits(&od.v), od.step));
    let flat = Fac::new(sh, true);
    let refused = std::panic::catch_unwind(|| load_ckpt(&path, sh, kl, flat)).is_err();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(refused, "a levels checkpoint must not load as a flat one");
}

/// Both warm starts give the source net exactly: a one-bucket net (into F)
/// and a net of the full shape, as the shipped one (into W).
#[test]
fn warm_starts_are_exact() {
    let kl = KingLayout::by_name("kb16m-s4");
    let sh = Shape { h: 32, buckets: 8, kb: kl.kb(), hd: 0 };
    let fac = Fac::levels(sh, kl.king_kb());
    let dir = std::env::temp_dir().join(format!("nnue-levels-init-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let s1 = Shape { kb: 1, ..sh };
    let one = quantize(&init_params(s1, &mut Rng::new(2)), s1);
    let full = quantize(&init_params(sh, &mut Rng::new(3)), sh);
    for (name, bytes, want) in [
        ("one.bin", &one, expand_buckets(&dequantize(&one, s1), s1, sh.kb)),
        ("full.bin", &full, dequantize(&full, sh)),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        let mut p = load_init_factor(&path, sh, &mut Rng::new(1));
        p.resize(sh.len() + fac.total(), 0.0);
        let mut m = vec![0.0f32; sh.len()];
        merge_factor(&p, sh, fac, &mut m);
        assert_eq!(bits(&m), bits(&want), "{name}");
        assert_eq!(quantize(&m, sh), quantize(&want, sh), "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `--ft-clip` is process-wide: the body runs in a child process.
#[test]
fn ft_clip_exports_an_i8_ft_with_levels() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "levels_tests::ft_clip_child", "--ignored", "--test-threads", "1"])
        .env("NNUE_LEVELS_CLIP_CHILD", "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && log.contains("1 passed"), "child failed:\n{log}");
}

#[test]
#[ignore = "run by ft_clip_exports_an_i8_ft_with_levels in a child process"]
fn ft_clip_child() {
    if std::env::var_os("NNUE_LEVELS_CLIP_CHILD").is_none() {
        return;
    }
    FT_CLIP.store((127.0 / QA).to_bits(), std::sync::atomic::Ordering::Relaxed);
    let kl = KingLayout::by_name("kb16m-s4");
    let sh = Shape { h: 32, buckets: 8, kb: kl.kb(), hd: 0 };
    let fac = Fac::levels(sh, kl.king_kb());
    let (recs, mirror) = test_recs(300);
    let (n, ftb, c) = (sh.len(), sh.ft_b(), ft_clip());
    let mut nets = Vec::new();
    for fused in [false, true] {
        // Every level far outside the i8 box at the start.
        let mut p = random_start(sh, fac, 2.0 * CLIP, 5);
        clip_ft(&mut p, sh, fac);
        let mut p = AVec::from(p);
        let mut opt = zeros(p.len());
        let mut bt = batch::BatchTrainer::new(sh, 64, true, fac.fl, true).with_levels(fac.kings);
        batch::Pool::with(2, |pool| {
            for k in 0..6 {
                let (r, m) = (&recs[k * 50..k * 50 + 50], &mirror[k * 50..k * 50 + 50]);
                if fused {
                    bt.step(pool, &mut p, &mut opt, r, m, 0.5, kl, 0.05, 0.0);
                } else {
                    bt.batch(pool, &p, r, m, 0.5, kl);
                    bt.adam(pool, &mut p, &mut opt, 0.05, 0.0, 1.0 / 50.0);
                }
            }
            bt.export(&mut p, &mut opt);
        });
        for i in 0..ftb {
            let raw = p[i] + fac.shared(&p[n..], i / fac.fl, i % fac.fl);
            assert!(raw.abs() <= c * (1.0 + 1e-6), "W + shared = {raw} at {i}");
        }
        let mut merged = vec![0.0f32; n];
        merge_factor(&p, sh, fac, &mut merged);
        let q = quantize(&merged, sh);
        let ft: Vec<i16> = q[..2 * ftb].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(ft.iter().map(|w| w.unsigned_abs()).max(), Some(127), "the clip should bind, and hold");
        nets.push(bits(&p));
    }
    assert!(nets[0] == nets[1], "fused and unfused differ");
}
