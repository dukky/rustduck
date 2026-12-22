//! Raw outputs of pairwise-head nets on packed 32-byte records, for scripts/net_screen.py. One file, std only:
//!     rustc -O -C target-cpu=native tools/net-screen/dump.rs -o dump
//!     ./dump <net.bin> <layout> <h1: 16|32> <out prefix> <records.bin>...
//! Writes <out prefix>.<records stem>.f32: the net's output (x400 = centipawns), side to move's view, one per record.
//! Same arithmetic as `nnue-trainer eval`; all our king layouts of Nov-Dec 2026 in one binary.
use std::io::Write;

const PW_QX: f32 = 65025.0 / 512.0;
const H2: usize = 32;
const BUCKETS: usize = 8;

fn half(name: &str) -> [u8; 32] {
    let kb16 = [0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 14, 14, 15, 15, 15, 15, 15, 15, 15, 15];
    match name {
        "kb8m" => [0, 1, 2, 3, 4, 4, 5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7],
        "kb32m" => std::array::from_fn(|i| i as u8),
        _ => kb16,
    }
}

const L5: [[u8; 32]; 5] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 14, 14, 15, 15, 15, 15, 15, 15, 15, 15],
    [16, 17, 18, 19, 20, 21, 22, 23, 24, 24, 25, 25, 26, 26, 27, 27, 28, 28, 29, 29, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
    [31, 32, 33, 34, 35, 36, 37, 38, 39, 39, 40, 40, 41, 41, 42, 42, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43, 43],
    [44, 45, 46, 47, 48, 49, 50, 51, 52, 52, 53, 53, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54],
    [55, 56, 57, 58, 59, 60, 61, 62, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63],
];

fn hidx(sq: usize) -> usize {
    let (r, f) = (sq / 8, sq % 8);
    r * 4 + if f >= 4 { 7 - f } else { f }
}

/// Feature block of a perspective: own king square (relative), pieces on the board, faced non-pawn material, faced queen.
fn block(layout: &str, k: usize, pieces: usize, faced: usize, queen: bool) -> usize {
    let b = half(layout)[hidx(k)] as usize;
    match layout {
        "kb8m" | "kb16m" | "kb32m" => b,
        "kb16m-e4" => ((pieces - 2) * 4 / 32).min(3) * 16 + b,
        "kb16m-e2" => ((pieces - 2) * 2 / 32).min(1) * 16 + b,
        "kb16m-s4" => [7, 16, 28].iter().filter(|&&e| faced >= e).count() * 16 + b,
        "kb16m-q4" => (2 * queen as usize + (faced >= if queen { 28 } else { 8 }) as usize) * 16 + b,
        "kb64-l5" => {
            let band = match faced { 0..=4 => 0, 5..=6 => 1, 7..=9 => 2, 10..=15 => 3, _ => 4 };
            L5[band][hidx(k)] as usize
        }
        _ => panic!("layout {layout}"),
    }
}

fn kb(layout: &str) -> usize {
    match layout { "kb8m" => 8, "kb16m" => 16, "kb32m" | "kb16m-e2" => 32, _ => 64 }
}

struct Net { h: usize, h1: usize, ft: Vec<i16>, fb: Vec<i16>, ow: Vec<f32>, ob: Vec<f32>, w1: Vec<f32>, b1: Vec<f32>, w2: Vec<f32>, b2: Vec<f32>, w3: Vec<f32>, b3: Vec<f32> }

fn load(path: &str, layout: &str, h1: usize) -> Net {
    let b = std::fs::read(path).unwrap();
    let w: Vec<i16> = b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    let fixed = BUCKETS * (1 + h1 + H2 * h1 + 2 * H2 + 1);
    let per = kb(layout) * 768 + 1 + 2 * BUCKETS + BUCKETS * h1;
    let h = (w.len() - fixed) / per;
    assert_eq!(h * per + fixed, w.len(), "{path}: not a {layout} pairwise net with H1 {h1}");
    let mut at = 0;
    let mut take = |n: usize| { let s = &w[at..at + n]; at += n; s.to_vec() };
    let f = |v: Vec<i16>, q: f32| v.into_iter().map(|x| x as f32 / q).collect::<Vec<f32>>();
    let (ft, fb) = (take(kb(layout) * 768 * h), take(h));
    let (ow, ob) = (f(take(BUCKETS * 2 * h), 64.0), f(take(BUCKETS), 255.0 * 64.0));
    let mut n = Net { h, h1, ft, fb, ow, ob, w1: vec![0.0; BUCKETS * h * h1], b1: vec![], w2: vec![], b2: vec![], w3: vec![], b3: vec![] };
    for bk in 0..BUCKETS {
        let w1 = f(take(h1 * h), 8192.0);
        for k in 0..h1 { for i in 0..h { n.w1[(bk * h + i) * h1 + k] = (w1[k * h + i] * 64.0).round().clamp(-127.0, 127.0) / 64.0; } }
        n.b1.extend(f(take(h1), 8192.0));
        n.w2.extend(f(take(H2 * h1), 8192.0));
        n.b2.extend(f(take(H2), 8192.0));
        n.w3.extend(f(take(H2), 8192.0));
        n.b3.extend(f(take(1), 8192.0));
    }
    n
}

fn sq01(z: f32) -> f32 { let c = z.clamp(0.0, 1.0); c * c }

fn eval(n: &Net, layout: &str, r: &[u8], acc: &mut [Vec<i16>; 2]) -> f32 {
    let mut occ = u64::from_le_bytes(r[..8].try_into().unwrap());
    let stm = r[27] as usize;
    let (mut p, mut c, mut npm, mut q, mut ks) = ([(0usize, 0usize, 0usize); 32], 0, [0usize; 2], [false; 2], [0usize; 2]);
    while occ != 0 {
        let sq = occ.trailing_zeros() as usize;
        occ &= occ - 1;
        let nib = (r[8 + c / 2] >> (4 * (c & 1)) & 15) as usize;
        let (col, kind) = (nib >> 3, nib & 7);
        p[c] = (sq, col, kind);
        c += 1;
        npm[col] += [0, 3, 3, 5, 9, 0][kind];
        q[col] |= kind == 4;
        if kind == 5 { ks[col] = sq; }
    }
    let h = n.h;
    for i in 0..2 {
        let me = stm ^ i;
        let k = if me == 1 { ks[me] ^ 56 } else { ks[me] };
        let base = block(layout, k, c, npm[me ^ 1], q[me ^ 1]) * 768;
        let flip = if k & 7 >= 4 { 7 } else { 0 };
        let a = &mut acc[i][..h];
        a.copy_from_slice(&n.fb);
        for &(sq, col, kind) in &p[..c] {
            let rel = if me == 1 { sq ^ 56 } else { sq };
            let f = base + if col == me { 0 } else { 384 } + kind * 64 + (rel ^ flip);
            for (x, w) in a.iter_mut().zip(&n.ft[f * h..f * h + h]) { *x = x.wrapping_add(*w); }
        }
        for x in a.iter_mut() { *x = (*x).clamp(0, 255); }
    }
    let b = ((c - 2) * BUCKETS / 32).min(BUCKETS - 1);
    let mut lin = [0.0f32; 8];
    for i in 0..2 {
        let w = &n.ow[(2 * b + i) * h..(2 * b + i + 1) * h];
        for (x, w) in acc[i][..h].chunks_exact(8).zip(w.chunks_exact(8)) {
            for j in 0..8 { let v = x[j] as f32; lin[j] += v * v * w[j]; }
        }
    }
    let mut out = n.ob[b] + lin.iter().sum::<f32>() / 65025.0;
    let h1 = n.h1;
    let mut z = [0.0f32; 32];
    z[..h1].copy_from_slice(&n.b1[b * h1..(b + 1) * h1]);
    for i in 0..2 {
        for j in 0..h / 2 {
            let x = (acc[i][j] as i32 * acc[i][j + h / 2] as i32 + 256) >> 9;
            if x != 0 {
                let v = x as f32 / PW_QX;
                let row = &n.w1[(b * h + i * h / 2 + j) * h1..][..h1];
                for (z, w) in z[..h1].iter_mut().zip(row) { *z += v * w; }
            }
        }
    }
    out += n.b3[b];
    for m in 0..H2 {
        let mut s = n.b2[b * H2 + m];
        for k in 0..h1 { s += sq01(z[k]) * n.w2[(b * H2 + m) * h1 + k]; }
        out += sq01(s) * n.w3[b * H2 + m];
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = load(&a[0], &a[1], a[2].parse().unwrap());
    let mut acc = [vec![0i16; n.h], vec![0i16; n.h]];
    for f in &a[4..] {
        let d = std::fs::read(f).unwrap();
        let stem = std::path::Path::new(f).file_stem().unwrap().to_str().unwrap();
        let mut o = std::io::BufWriter::new(std::fs::File::create(format!("{}.{stem}.f32", a[3])).unwrap());
        for r in d.chunks_exact(32) { o.write_all(&eval(&n, &a[1], r, &mut acc).to_le_bytes()).unwrap(); }
    }
}
