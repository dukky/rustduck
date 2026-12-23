//! Times Bullet (unmodified, through its public API as its `ataxx` and
//! `4_multi_layer` examples use it) on our net's shape and our own 32-byte
//! records: `bullet-bench <pool.bin> <warm-up s> <measured s> [factoriser: 0|1]`.
//!
//! Shape as `nnue-trainer --king-buckets kb16m-q4 --hidden 1536 --buckets 8
//! --head pairwise` with H1 = 32: 64 feature blocks chosen by king square and
//! faced material, a linear SCReLU output plus the pairwise head
//! (1536 -> 32 -> 32 -> 1), 8 output buckets, batch 16384, AdamW, f32.
use bullet_trainer::{
    model::{InitSettings, ModelDefinition, ModelInputs, ModelInputsMapper, ModelWeights, Shape},
    optimiser::adam::{AdamW, AdamWParams},
    reader::{FixedSizeData, FixedSizeDataReader, ReadMapLoader},
    run::{DefaultDevice, TrainingSchedule, TrainingSteps, train},
};
use std::time::Instant;

/// Our training record (tools/nnue-trainer, `encode`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Rec {
    occ: u64,
    pieces: [u8; 16],
    score: i16,
    result: u8,
    black_to_move: u8,
    pad: [u8; 4],
}

unsafe impl FixedSizeData for Rec {}

const BATCH: usize = 16_384;
const STEP: usize = 100; // batches between two time stamps
const BLOCKS: usize = 64;
const H: usize = 1536;
const H1: usize = 32;
const H2: usize = 32;
const OUT: usize = 8;

/// `kb16m`: king bucket by file (a-d after mirroring) and rank.
#[rustfmt::skip]
const KING: [usize; 32] = [
     0,  1,  2,  3,
     4,  5,  6,  7,
     8,  8,  9,  9,
    10, 10, 11, 11,
    12, 12, 13, 13,
    14, 14, 14, 14,
    15, 15, 15, 15,
    15, 15, 15, 15,
];

/// Feature indices of both perspectives (side to move first) and the output bucket.
fn features(r: &Rec, f: [&mut [i32]; 2]) -> usize {
    let mut list = [(0usize, 0usize, false); 32];
    let (mut n, mut occ) = (0, r.occ);
    let (mut king, mut material, mut queens) = ([0usize; 2], [0usize; 2], [0usize; 2]);
    while occ != 0 && n < 32 {
        let sq = occ.trailing_zeros() as usize;
        occ &= occ - 1;
        let p = (r.pieces[n / 2] >> (4 * (n & 1)) & 15) as usize;
        let (kind, black) = (p & 7, p >> 3 == 1);
        if kind == 5 {
            king[black as usize] = sq;
        }
        material[black as usize] += [0, 3, 3, 5, 9, 0][kind.min(5)];
        queens[black as usize] += (kind == 4) as usize;
        list[n] = (sq, kind, black);
        n += 1;
    }
    for (i, f) in f.into_iter().enumerate() {
        let me = (r.black_to_move == 1) != (i == 1); // this perspective is Black
        let turn = if me { 56 } else { 0 };
        let k = king[me as usize] ^ turn;
        let mirror = if k & 7 >= 4 { 7 } else { 0 };
        let faced = material[!me as usize];
        // kb16m-q4: two material bands without a faced queen, two with one.
        let band = if queens[!me as usize] == 0 { (faced >= 8) as usize } else { 2 + (faced >= 28) as usize };
        let k = k ^ mirror;
        let base = (band * 16 + KING[(k >> 3) * 4 + (k & 7)]) * 768;
        f.fill(-1);
        for (slot, &(sq, kind, black)) in f.iter_mut().zip(&list[..n]) {
            *slot = (base + if black == me { 0 } else { 384 } + kind * 64 + (sq ^ turn ^ mirror)) as i32;
        }
    }
    (n.saturating_sub(2) * OUT / 32).min(OUT - 1)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (warm, measure): (f64, f64) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let factorise = a.get(4).is_none_or(|x| x == "1");

    let inputs = ModelInputs::default()
        .add_sparse("stm", (BLOCKS * 768, 1), 32)
        .add_sparse("ntm", (BLOCKS * 768, 1), 32)
        .add_sparse("buckets", (OUT, 1), 1)
        .add_dense("target", (1, 1));

    let mapper = ModelInputsMapper::build(&inputs, move |r: &Rec, _, (((stm, ntm), bucket), target)| {
        bucket[0] = features(r, [&mut stm[..], &mut ntm[..]]) as i32;
        let black = r.black_to_move == 1;
        let score = f32::from(r.score) * if black { -1.0 } else { 1.0 };
        let result = f32::from(if black { 2 - r.result } else { r.result }) / 2.0;
        target[0] = 0.5 * result + 0.5 / (1.0 + (-score / 400.0).exp());
    });

    let defn = ModelDefinition::build(&inputs, |builder, (((stm, ntm), bucket), target)| {
        let mut l0 = builder.new_affine("l0", BLOCKS * 768, H);
        l0.init_with_effective_input_size(32);
        if factorise {
            let l0f = builder.new_weights("l0f", Shape::new(H, 768), InitSettings::Zeroed);
            l0.weights = l0.weights + l0f.repeat(BLOCKS);
        }
        let out = builder.new_affine("out", 2 * H, OUT);
        let l1 = builder.new_affine("l1", H, OUT * H1);
        let l2 = builder.new_affine("l2", H1, OUT * H2);
        let l3 = builder.new_affine("l3", H2, OUT);

        // The two halves apart, as its `4_multi_layer` example recommends for pairwise products.
        let (low, high) = (l0.slice(0, H / 2), l0.slice(H / 2, H));
        let us = (low.forward(stm), high.forward(stm));
        let them = (low.forward(ntm), high.forward(ntm));
        let all = us.0.concat(us.1).concat(them.0).concat(them.1);
        let linear = out.forward(all.screlu()).select(bucket);
        let pairs = (us.0.crelu() * us.1.crelu()).concat(them.0.crelu() * them.1.crelu());
        let h1 = l1.forward(pairs).select(bucket).screlu();
        let h2 = l2.forward(h1).select(bucket).screlu();
        let output = linear + l3.forward(h2).select(bucket);

        let loss = output.sigmoid().squared_error(target).reduce_sum_batch();
        (Some(loss), vec![("output".to_string(), output)])
    });

    let weights = ModelWeights::new(&defn, 1);
    let device = DefaultDevice::new(0).unwrap();
    let params = AdamWParams { decay: 0.0, beta1: 0.9, beta2: 0.999, min_weight: -1.98, max_weight: 1.98 };
    let mut optimiser = AdamW::new(defn, weights, device, params).unwrap();

    // The file many times over, in case the reader stops at its end.
    let reader = FixedSizeDataReader::<Rec>::new(&vec![a[1].as_str(); 200]);
    let loader = ReadMapLoader::new(reader, mapper, 8);
    let schedule = TrainingSchedule {
        steps: TrainingSteps { batch_size: BATCH, batches_per_superbatch: STEP, start_superbatch: 1, end_superbatch: 1_000_000 },
        log_rate: 1_000_000,
        lr_schedule: Box::new(|_| 0.0002),
        track_grad_norms: false,
    };

    println!("bullet-bench: H={H} blocks={BLOCKS} output buckets={OUT} head {H}->{H1}->{H2}->1 factoriser={factorise} batch={BATCH} f32");
    let t0 = Instant::now();
    let (mut steps, mut from, mut last) = (0u64, None, 0.0f64);
    train(&mut optimiser, schedule, loader, |_, _, _| {}, move |_, _| {
        // Called after every STEP batches.
        let t = t0.elapsed().as_secs_f64();
        steps += 1;
        if t < warm {
            return;
        }
        let Some((t1, s1)) = from else {
            (from, last) = (Some((t, steps)), t);
            return;
        };
        if t - last >= 5.0 || t - t1 >= measure {
            last = t;
            println!("bullet {:.3}M pos/s over {:.1} s", ((steps - s1) * STEP as u64 * BATCH as u64) as f64 / (t - t1) / 1e6, t - t1);
        }
        if t - t1 >= measure {
            println!("bullet-bench: done");
            std::process::exit(0);
        }
    })
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(pieces: &[(usize, u8)], black_to_move: u8) -> Rec {
        let mut r = Rec { black_to_move, ..Default::default() };
        for (n, &(sq, p)) in pieces.iter().enumerate() {
            r.occ |= 1 << sq;
            r.pieces[n / 2] |= p << (4 * (n & 1));
        }
        r
    }

    #[test]
    fn blocks_as_in_our_trainer() {
        assert_eq!(std::mem::size_of::<Rec>(), 32);
        // 4k3/r7/8/8/8/8/8/Q3K2R b: Black faces 14 with a queen (band 2), White 5 without (band 0); both kings on file e, rank 1.
        let r = rec(&[(0, 4), (4, 5), (7, 3), (48, 8 | 3), (60, 8 | 5)], 1);
        let (mut us, mut them) = ([0i32; 32], [0i32; 32]);
        assert_eq!(features(&r, [&mut us, &mut them]), 0);
        assert!(us[..5].iter().all(|&f| f as usize / 768 == 2 * 16 + 3));
        assert!(them[..5].iter().all(|&f| f as usize / 768 == 3));
        assert_eq!((us[5], them[5]), (-1, -1));
        // White's own rook on h1, seen by White, mirrored to a1.
        assert_eq!(them[2], (3 * 768 + 3 * 64) as i32);
    }
}
