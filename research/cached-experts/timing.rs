// Hash and run three small networks with one joint pair-product readout.
// Pseudo-weights exercise the kernels, with no chess training or Elo claim.
include!("reuse.rs");
use std::{hint::black_box, time::Instant};
type V = [f32; 32];
type Matrix = [V; 32];
struct Net {
    features: Vec<V>,
    hidden: [Matrix; 2],
}
fn dots(x: &V, w: &Matrix) -> V {
    let mut y = [0.0; 32];
    for i in 0..32 {
        for j in 0..32 {
            y[j] += x[i] * w[i][j];
        }
    }
    for z in &mut y {
        *z = z.clamp(0., 1.);
    }
    y
}
#[inline(never)]
fn evaluate(b: &Board, mask: usize, net: &Net) -> V {
    let mut x = [0.; 32];
    let right = 0xf0f0f0f0f0f0f0f0;
    let m = (b[5] & right != 0) as usize + 2 * (b[11] & right != 0) as usize;
    for i in 0..12 {
        let cat = if i % 6 == 0 {
            0
        } else {
            1 + (i % 6 > 2) as usize
        };
        if mask & (1 << cat) == 0 {
            continue;
        }
        let mut bb = b[i];
        while bb != 0 {
            let sq = bb.trailing_zeros() as usize;
            bb &= bb - 1;
            let row = &net.features[(m * 12 + i) * 64 + sq];
            for j in 0..32 {
                x[j] += row[j];
            }
        }
    }
    dots(&dots(&x, &net.hidden[0]), &net.hidden[1])
}
#[derive(Clone, Copy)]
struct Slot {
    tag: u64,
    v: V,
}
fn replay<const CACHED: bool, const PAIRS: bool>(
    data: &[Vec<Board>],
    models: &[Net],
    cap: usize,
) -> (f64, f64) {
    let mut cache = vec![
        Slot {
            tag: 0,
            v: [0.; 32]
        };
        cap * 3
    ];
    let mut sum = 0f64;
    let start = Instant::now();
    for (r, game) in data.iter().enumerate() {
        let epoch = hash(r as u64 + 1000);
        for b in game {
            let k = key(b, true);
            let mut y = [0f32; 32];
            for g in 0..3 {
                let mask = if PAIRS { 7 ^ (1 << g) } else { 1 << g };
                let tag = (if PAIRS {
                    k.part[(g + 1) % 3] ^ k.part[(g + 2) % 3]
                } else {
                    k.part[g]
                }) ^ k.mirror
                    ^ epoch;
                let v = if CACHED {
                    let slot = &mut cache[g * cap + (tag as usize & (cap - 1))];
                    if slot.tag != tag {
                        slot.v = evaluate(b, mask, &models[g]);
                        slot.tag = tag;
                    }
                    slot.v
                } else {
                    evaluate(b, mask, &models[g])
                };
                for j in 0..32 {
                    y[j] += v[j];
                }
            }
            let mut s = 0f32;
            for i in 0..16 {
                s += (y[i] - 0.5) * (y[i + 16] - 0.5);
            }
            sum += s as f64;
        }
    }
    let n = data.iter().map(Vec::len).sum::<usize>();
    (
        black_box(sum),
        start.elapsed().as_secs_f64() * 1e9 / n as f64,
    )
}
fn main() {
    let data = read();
    rates(&data);
    let mut seed = 19;
    let mut row = || {
        std::array::from_fn(|_| {
            seed = hash(seed);
            (seed as i32 as f32) * 1.0e-10
        })
    };
    let models: Vec<_> = (0..3)
        .map(|_| Net {
            features: (0..3072).map(|_| row()).collect(),
            hidden: std::array::from_fn(|_| std::array::from_fn(|_| row())),
        })
        .collect();
    let mut times = vec![vec![]; 6];
    for it in 0..6 {
        let mut sums = [0.; 6];
        for j in 0..6 {
            let m = (j + it) % 6;
            let (s, ns) = match m {
                0 => replay::<false, false>(&data, &models, 1),
                1 => replay::<true, false>(&data, &models, 256),
                2 => replay::<true, false>(&data, &models, 2048),
                3 => replay::<false, true>(&data, &models, 1),
                4 => replay::<true, true>(&data, &models, 256),
                _ => replay::<true, true>(&data, &models, 2048),
            };
            sums[m] = s;
            if it != 0 {
                times[m].push(ns);
            }
        }
        assert_eq!(sums, [sums[0], sums[0], sums[0], sums[3], sums[3], sums[3]]);
    }
    for (i, row) in times.iter_mut().enumerate() {
        row.sort_by(f64::total_cmp);
        println!("mode {i}, ns/eval {:.1?}", row);
    }
}
