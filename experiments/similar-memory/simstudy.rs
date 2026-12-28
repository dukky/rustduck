//! Offline study: does a memory of past positions, looked up by similarity,
//! predict the net's error? Modes: `simstudy run <out> <secs> <val> <files..>`,
//! `simstudy ana <out>`. Reads training data only.
use super::*;
use crate::{Board, Color, Piece, PieceType};
use nnue_trainer::packed::PackedFile;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

type Rec = [u8; 32];
const PD: usize = 64; // projection width
const DN: usize = 16 + 32 + PD + 10 + 1 + 8; // dense inputs
const NM: usize = 7;
const KW: usize = 28; // columns per key and exclusion
const C0: usize = 14 + 4 * NS;
const EMB: usize = 32;
const KEYS: [(&str, usize); 5] = [("h1", 16), ("h2", 32), ("proj", 64), ("board", 64), ("learned", 32)];
const KREG: [usize; 5] = [0, 1, 2, 4, 5];
const NS: usize = 6; // structural classes
const SNAME: [&str; NS] = ["position", "pawns+kings+mat", "pawns+mat", "pawns", "kings+mat", "mat"];
const K: usize = 128;
const KS: [usize; 5] = [1, 4, 16, 48, 128];
const THREADS: usize = 4;

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
fn sig(x: f32) -> f32 {
    1.0 / (1.0 + (-x / 400.0).exp())
}

#[derive(Clone)]
struct Pos {
    bb: PieceBBs, // white/black, real board
    black: bool,
    n: u32,
    r_s: f32,
    r_w: f32,
}
fn parse(r: &Rec) -> Pos {
    let mut occ = u64::from_le_bytes(r[..8].try_into().unwrap());
    let mut bb = [[0u64; 6]; 2];
    let mut n = 0usize;
    while occ != 0 {
        let sq = occ.trailing_zeros();
        occ &= occ - 1;
        let nib = r[8 + n / 2] >> (4 * (n & 1)) & 15;
        bb[(nib >> 3) as usize][(nib & 7) as usize] |= 1 << sq;
        n += 1;
    }
    let black = r[27] == 1;
    let (mut s, mut w) = (i16::from_le_bytes([r[24], r[25]]) as f32, r[26] as f32 / 2.0);
    if black {
        s = -s;
        w = 1.0 - w;
    }
    Pos { bb, black, n: n as u32, r_s: sig(s), r_w: w }
}

struct Ent {
    bb: PieceBBs,
    acc: Box<[i16; H]>,
}
struct Ev<'a> {
    net: &'a Network,
    ft: &'a [i16],
    cache: [HashMap<usize, Ent>; 2],
    sk: &'a [(u8, i16)], // count sketch of the 1,536 head inputs
    last: [usize; 2],
}
#[derive(Clone)]
struct Feat {
    dense: [f32; DN],
    sparse: [u16; 32],
    n: usize,
    b: usize,
    r: f32,
    res: f32,
    hs: [u64; NS],
    board: [i8; 64],
    eval: i32,
}
const KT: [PieceType; 6] = [PieceType::Pawn, PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen, PieceType::King];

impl<'a> Ev<'a> {
    fn feat(&mut self, p: &Pos) -> Feat {
        let cs = [Color::White, Color::Black];
        for pi in 0..2 {
            let ksq = p.bb[pi][5].trailing_zeros() as u8 & 63;
            let ctx = routed_ctx::<Active>(cs[pi], ksq, faced_npm::<Active>(&p.bb, cs[1 - pi]));
            let net = self.net;
            let e = self.cache[pi].entry(ctx.slot()).or_insert_with(|| Ent { bb: [[0; 6]; 2], acc: Box::new(net.ft_b) });
            for c in 0..2 {
                for k in 0..6 {
                    let (o, w) = (e.bb[c][k], p.bb[c][k]);
                    for (mut m, add) in [(w & !o, true), (o & !w, false)] {
                        while m != 0 {
                            let sq = m.trailing_zeros() as u8;
                            m &= m - 1;
                            let f = feature(cs[pi], Piece { color: cs[c], kind: KT[k] }, sq, ctx);
                            let row = &self.ft[f * H..f * H + H];
                            if add {
                                e.acc.iter_mut().zip(row).for_each(|(a, r)| *a = a.wrapping_add(*r));
                            } else {
                                e.acc.iter_mut().zip(row).for_each(|(a, r)| *a = a.wrapping_sub(*r));
                            }
                        }
                    }
                }
            }
            e.bb = p.bb;
            self.last[pi] = ctx.slot();
        }
        let me = p.black as usize;
        let (us, them) = (&self.cache[me][&self.last[me]].acc, &self.cache[1 - me][&self.last[1 - me]].acc);
        let b = bucket(p.n);
        let (z1, z2, x, out) = self.net.head.as_ref().unwrap().study(b, us, them);
        let eval = head::finish(self.net.out_b[b], self.net.out_scale[b], 0, out, EVAL_LIMIT);
        let mut f = Feat { dense: [0.0; DN], sparse: [0; 32], n: 0, b, r: 0.0, res: 0.0, hs: [0; NS], board: [0; 64], eval };
        for i in 0..15 {
            f.dense[i] = z1[i].clamp(0.0, 1.0);
        }
        f.dense[15] = z1[15];
        for i in 0..32 {
            f.dense[16 + i] = z2[i].clamp(0.0, 1.0);
        }
        let mut pr = [0i32; PD];
        for i in 0..H {
            if x[i] != 0 {
                let (d, s) = self.sk[i];
                pr[d as usize] += s as i32 * x[i] as i32;
            }
        }
        for i in 0..PD {
            f.dense[48 + i] = pr[i] as f32 / 64.0;
        }
        // Side-to-move view, own king on files a-d.
        let ok = p.bb[me][5].trailing_zeros() as u8 & 63;
        let flip = if p.black { 56 } else { 0 } ^ if ok & 7 >= 4 { 7 } else { 0 };
        let (mut hp, mut hk, mut hm, mut hall) = (0u64, 0u64, 0u64, 0u64);
        for c in 0..2 {
            for k in 0..6 {
                let mut m = p.bb[c ^ me][k];
                let cnt = m.count_ones();
                hm = mix(hm ^ cnt as u64);
                if k < 5 {
                    f.dense[48 + PD + c * 5 + k] = cnt as f32 / 4.0;
                }
                while m != 0 {
                    let sq = m.trailing_zeros() as u8 ^ flip;
                    m &= m - 1;
                    let idx = c * 384 + k * 64 + sq as usize;
                    f.sparse[f.n] = idx as u16;
                    f.n += 1;
                    let h = mix(idx as u64 + 1);
                    hall ^= h;
                    if k == 0 {
                        hp ^= h
                    }
                    if k == 5 {
                        hk ^= h
                    }
                    let g = mix(idx as u64 + 100_000);
                    f.board[(g & 63) as usize] += if g >> 63 == 0 { 1 } else { -1 };
                }
            }
        }
        let cx = |a: u64, t: u64| mix(a ^ t.wrapping_mul(0x1234_5678_9ABC_DEF1));
        f.hs = [cx(hall, 1), cx(hp ^ mix(hk) ^ mix(hm).rotate_left(7), 2), cx(hp ^ mix(hm).rotate_left(7), 3), cx(hp, 4), cx(hk ^ mix(hm), 5), cx(hm, 6)];
        let se = sig(eval as f32);
        f.dense[48 + PD + 10] = se - 0.5;
        f.dense[48 + PD + 11 + b] = 1.0;
        f.r = p.r_s - se;
        f.res = p.r_w - se;
        f
    }
}

/// Mean error by the net's value (20 bins) and output bucket; removed from every source, so that labels made
/// by different engine versions are on one footing.
struct Cal(Vec<[f64; 2]>);
impl Cal {
    fn at(f: &Feat) -> usize {
        ((sig(f.eval as f32) * 20.0) as usize).min(19) * BUCKETS + f.b
    }
    fn new() -> Self {
        Cal(vec![[50.0, 0.0]; 20 * BUCKETS])
    }
    fn add(&mut self, f: &Feat) {
        let c = &mut self.0[Self::at(f)];
        c[0] += 1.0;
        c[1] += f.r as f64;
    }
    fn fix(&self, f: &mut Feat) {
        let c = self.0[Self::at(f)];
        f.r -= (c[1] / c[0]) as f32;
    }
}

// ------------------------------------------------------------------ MLP
#[derive(Clone)]
struct Mlp {
    dims: Vec<usize>, // dense dims used
    sparse: u8,       // 0 none, 1 pawns and kings, 2 all
    h: usize,
    res: bool,
    p: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    t: i32,
}
impl Mlp {
    fn new(dims: Vec<usize>, sparse: u8, h: usize, seed: u64) -> Self {
        let rows = dims.len() + if sparse > 0 { 768 } else { 0 };
        let n = rows * h + h + h * EMB + EMB + EMB + 1;
        let mut p = vec![0.0; n];
        let mut s = seed;
        let mut u = |sc: f32| {
            s = mix(s);
            ((s >> 40) as f32 / (1u64 << 23) as f32 - 1.0) * sc
        };
        let a = (6.0 / (40.0 + h as f32)).sqrt();
        p[..rows * h].iter_mut().for_each(|x| *x = u(a));
        let o = rows * h + h;
        let a = (6.0 / (h + EMB) as f32).sqrt();
        p[o..o + h * EMB].iter_mut().for_each(|x| *x = u(a));
        let o = o + h * EMB + EMB;
        p[o..o + EMB].iter_mut().for_each(|x| *x = u(0.05));
        Self { dims, sparse, h, res: false, m: vec![0.0; n], v: vec![0.0; n], p, t: 0 }
    }
    fn rows<'b>(&'b self, f: &'b Feat, nrm: &'b [(f32, f32)]) -> impl Iterator<Item = (usize, f32)> + 'b {
        let nd = self.dims.len();
        let sp = self.sparse;
        self.dims.iter().enumerate().map(move |(i, &d)| (i, (f.dense[d] - nrm[d].0) * nrm[d].1)).chain(
            f.sparse[..f.n].iter().filter(move |&&s| sp == 2 || (sp == 1 && matches!(s as usize / 64 % 6, 0 | 5))).map(move |&s| (nd + s as usize, 1.0)),
        )
    }
    fn fwd(&self, f: &Feat, nrm: &[(f32, f32)], a1: &mut [f32], a2: &mut [f32; EMB]) -> f32 {
        let h = self.h;
        let rows = self.dims.len() + if self.sparse > 0 { 768 } else { 0 };
        let (w1, rest) = self.p.split_at(rows * h);
        let (b1, rest) = rest.split_at(h);
        let (w2, rest) = rest.split_at(h * EMB);
        let (b2, w3) = rest.split_at(EMB);
        a1.copy_from_slice(b1);
        for (i, x) in self.rows(f, nrm) {
            a1.iter_mut().zip(&w1[i * h..i * h + h]).for_each(|(a, w)| *a += x * w);
        }
        a2.copy_from_slice(b2);
        for i in 0..h {
            a1[i] = a1[i].max(0.0);
            let x = a1[i];
            if x > 0.0 {
                a2.iter_mut().zip(&w2[i * EMB..i * EMB + EMB]).for_each(|(a, w)| *a += x * w);
            }
        }
        let mut o = w3[EMB];
        for i in 0..EMB {
            a2[i] = a2[i].max(0.0);
            o += a2[i] * w3[i];
        }
        o
    }
    fn step(&mut self, batch: &[Feat], nrm: &[(f32, f32)], lr: f32, g: &mut Vec<f32>) {
        let h = self.h;
        let rows = self.dims.len() + if self.sparse > 0 { 768 } else { 0 };
        g.clear();
        g.resize(self.p.len(), 0.0);
        let (mut a1, mut a2, mut d1, mut d2) = (vec![0.0f32; h], [0.0f32; EMB], vec![0.0f32; h], [0.0f32; EMB]);
        let (o1, o2, o3, o4) = (rows * h, rows * h + h, rows * h + h + h * EMB, rows * h + h + h * EMB + EMB);
        for f in batch {
            let e = (self.fwd(f, nrm, &mut a1, &mut a2) - if self.res { f.res } else { f.r }) * 2.0 / batch.len() as f32;
            g[o4 + EMB] += e;
            for i in 0..EMB {
                g[o4 + i] += e * a2[i];
                d2[i] = if a2[i] > 0.0 { e * self.p[o4 + i] } else { 0.0 };
                g[o3 + i] += d2[i];
            }
            for i in 0..h {
                d1[i] = 0.0;
                if a1[i] > 0.0 {
                    let w = &self.p[o2 + i * EMB..o2 + i * EMB + EMB];
                    let mut l = [0.0f32; 16];
                    for q in 0..EMB / 16 {
                        for j in 0..16 {
                            l[j] += w[q * 16 + j] * d2[q * 16 + j];
                        }
                    }
                    d1[i] = l.iter().sum();
                    let x = a1[i];
                    g[o2 + i * EMB..o2 + i * EMB + EMB].iter_mut().zip(&d2).for_each(|(g, d)| *g += x * d);
                }
            }
            g[o1..o1 + h].iter_mut().zip(&d1).for_each(|(g, d)| *g += d);
            for (i, x) in self.rows(f, nrm) {
                g[i * h..i * h + h].iter_mut().zip(&d1).for_each(|(g, d)| *g += x * d);
            }
        }
        self.t += 1;
        let (c1, c2) = (1.0 - 0.9f32.powi(self.t), 1.0 - 0.999f32.powi(self.t));
        for (((p, m), v), g) in self.p.iter_mut().zip(&mut self.m).zip(&mut self.v).zip(g.iter()) {
            *m = 0.9 * *m + 0.1 * g;
            *v = 0.999 * *v + 0.001 * g * g;
            *p -= lr * (*m / c1) / ((*v / c2).sqrt() + 1e-8);
        }
    }
}

// ------------------------------------------------------------------ kNN
#[derive(Clone, Copy, Default)]
struct E {
    d: i32,
    v: [i16; 3],
}
struct Heap {
    e: Vec<E>,
}
impl Heap {
    fn thr(&self) -> i32 {
        if self.e.len() < K { i32::MAX } else { self.e[0].d }
    }
    fn push(&mut self, x: E) {
        let e = &mut self.e;
        if e.len() < K {
            e.push(x);
            let mut i = e.len() - 1;
            while i > 0 && e[(i - 1) / 2].d < e[i].d {
                e.swap(i, (i - 1) / 2);
                i = (i - 1) / 2;
            }
        } else if x.d < e[0].d {
            e[0] = x;
            let mut i = 0;
            loop {
                let mut m = i;
                for c in [2 * i + 1, 2 * i + 2] {
                    if c < K && e[c].d > e[m].d {
                        m = c;
                    }
                }
                if m == i {
                    break;
                }
                e.swap(i, m);
                i = m;
            }
        }
    }
}
struct QBlock {
    ids: Vec<usize>,
    key: Vec<[u8; 64]>,
    pawn: Vec<u64>,
    heaps: Vec<[Heap; 2]>,
}
/// Memory of one chunk, one bucket, one key: groups of 16, 4-byte interleaved.
#[derive(Default)]
struct Mem {
    data: Vec<u8>,
    n: usize,
}
fn dist16(q: &[u8; 64], g: &[u8], dims: usize) -> [i32; 16] {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx512vnni", target_feature = "avx512bw"))]
    unsafe {
        use std::arch::x86_64::*;
        let mut s = _mm512_setzero_si512();
        for i in 0..dims / 4 {
            let a = _mm512_set1_epi32((q.as_ptr().add(4 * i) as *const i32).read_unaligned());
            let b = _mm512_loadu_si512(g.as_ptr().add(64 * i) as *const _);
            let d = _mm512_abs_epi8(_mm512_sub_epi8(a, b));
            s = _mm512_dpbusd_epi32(s, d, d);
        }
        return std::mem::transmute(s);
    }
    #[allow(unreachable_code)]
    {
        let mut s = [0i32; 16];
        for i in 0..dims / 4 {
            for j in 0..16 {
                for t in 0..4 {
                    let d = q[4 * i + t] as i32 - g[64 * i + 4 * j + t] as i32;
                    s[j] += d * d;
                }
            }
        }
        s
    }
}
struct Quant {
    nrm: Vec<(f32, f32)>,
    pstd: f32,
    estd: f32,
}
fn keys_of(f: &Feat, emb: &[f32; EMB], q: &Quant) -> [[u8; 64]; 5] {
    let mut k = [[0u8; 64]; 5];
    for i in 0..15 {
        k[0][i] = (f.dense[i] * 127.0) as u8;
    }
    k[0][15] = (64.0 + f.dense[15] * 64.0).clamp(0.0, 127.0) as u8;
    for i in 0..32 {
        k[1][i] = (f.dense[16 + i] * 127.0) as u8;
        k[4][i] = (emb[i] * 30.0 / q.estd).clamp(0.0, 127.0) as u8;
    }
    for i in 0..64 {
        k[2][i] = (64.0 + (f.dense[48 + i] - q.nrm[48 + i].0) * 22.0 / q.pstd).clamp(0.0, 127.0) as u8;
        k[3][i] = (64 + 12 * f.board[i] as i32).clamp(0, 127) as u8;
    }
    k
}

/// Per-thread structural sums: one vote per game.
struct Struc {
    g: Vec<f64>,        // games
    s: Vec<[f64; 3]>,   // sums of per-game means
    cg: Vec<u64>,       // current game
    cs: Vec<[f32; 3]>,
    cn: Vec<f32>,
}
impl Struc {
    fn new(n: usize) -> Self {
        Self { g: vec![0.0; n], s: vec![[0.0; 3]; n], cg: vec![0; n], cs: vec![[0.0; 3]; n], cn: vec![0.0; n] }
    }
    fn flush(&mut self, i: usize) {
        if self.cn[i] > 0.0 {
            self.g[i] += 1.0;
            for t in 0..3 {
                self.s[i][t] += (self.cs[i][t] / self.cn[i]) as f64;
            }
            self.cn[i] = 0.0;
            self.cs[i] = [0.0; 3];
        }
    }
    fn add(&mut self, i: usize, gid: u64, v: [f32; 3]) {
        if self.cg[i] != gid {
            self.flush(i);
            self.cg[i] = gid;
        }
        for t in 0..3 {
            self.cs[i][t] += v[t];
        }
        self.cn[i] += 1.0;
    }
}

fn new_game(prev: &Rec, r: &Rec) -> bool {
    let n = |r: &Rec| u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones();
    n(r) > n(prev) || r[26] != prev[26]
}

pub fn main(args: &[String]) {
    if args[0] == "ana" {
        return ana(&args[1]);
    }
    if args[0] == "pairs" {
        return pairs(&args[1]);
    }
    if args[0] == "files" {
        return files_diag(&args[1..]);
    }
    let out = args[1].clone();
    let limit: f64 = args[2].parse().unwrap();
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let keep = env("KEEP", 3);
    let tkeep = env("TKEEP", 16);
    let t0 = Instant::now();
    let net = Network::embedded();
    let ft = net.ft_i16().into_owned();
    let sk: Vec<(u8, i16)> = (0..H).map(|i| mix(i as u64 + 777)).map(|h| ((h % PD as u64) as u8, if h >> 63 == 0 { 1 } else { -1 })).collect();
    let mk = || Ev { net: &net, ft: &ft, cache: [HashMap::new(), HashMap::new()], sk: &sk, last: [0; 2] };
    // ---- queries
    let mut raw = Vec::new();
    File::open(&args[3]).unwrap().read_to_end(&mut raw).unwrap();
    let recs: Vec<Rec> = raw.chunks_exact(32).map(|c| c.try_into().unwrap()).collect();
    let mut starts = vec![0];
    for i in 1..recs.len() {
        if new_game(&recs[i - 1], &recs[i]) {
            starts.push(i);
        }
    }
    starts.push(recs.len());
    let mut ev = mk();
    let mut vcal = Cal::new();
    for r in recs.iter().step_by(2) {
        vcal.add(&ev.feat(&parse(r)));
    }
    let mut raw_r = Vec::new();
    let (mut qs, mut qmeta, mut fens) = (Vec::new(), Vec::new(), Vec::new());
    for g in 0..starts.len() - 1 {
        let (a, b) = (starts[g], starts[g + 1]);
        if b - a < 12 {
            continue;
        }
        for j in 0..3u64 {
            let i = a + (mix(g as u64 * 3 + j) % (b - a) as u64) as usize;
            let mut loc = [0.0f32; 3];
            // Same-game, earlier positions only: an upper-side stand-in for in-game correction tables.
            let lo = a.max(i.saturating_sub(8));
            for t in lo..i {
                // Records two apart have the same side to move; flip the sign for the other side.
                let p = parse(&recs[t]);
                let mut f = ev.feat(&p);
                vcal.fix(&mut f);
                let s = if (recs[t][27] == 1) == (recs[i][27] == 1) { 1.0 } else { -1.0 };
                loc[1] += s * f.r / (i - lo) as f32;
                loc[0] = s * f.r;
            }
            loc[2] = (i - lo) as f32 / 8.0;
            let p = parse(&recs[i]);
            let mut f = ev.feat(&p);
            raw_r.push(f.r);
            vcal.fix(&mut f);
            let fen = fen(&p);
            if fens.len() < 300 {
                let mut bd = Board::new();
                bd.set_fen(&fen);
                let acc = Accumulator::refresh_with::<Active>(&net, &bd);
                let e = evaluate_acc(&net, &acc, if p.black { Color::Black } else { Color::White }, p.n);
                assert_eq!(e, f.eval, "eval mismatch {fen}");
            }
            fens.push(fen);
            qmeta.push((g, loc));
            qs.push(f);
        }
    }
    let nq = qs.len();
    std::fs::write(format!("{out}/deep.txt.eval"), qs.iter().enumerate().map(|(i, f)| format!("{i} {}\n", f.eval)).collect::<String>()).unwrap();
    std::fs::write(format!("{out}/fens.txt"), fens.join("\n")).unwrap();
    let var = |it: &mut dyn Iterator<Item = f32>| {
        let (mut n, mut s, mut q) = (0f64, 0f64, 0f64);
        for x in it {
            n += 1.0;
            s += x as f64;
            q += (x * x) as f64;
        }
        q / n - (s / n) * (s / n)
    };
    println!("queries {nq} from {} games; var r raw {:.6}, calibrated {:.6}; evals verified", starts.len() - 1, var(&mut raw_r.iter().copied()), var(&mut qs.iter().map(|f| f.r)));
    // ---- memory chunk list
    let files: Vec<PackedFile> = args[4..].iter().map(|p| PackedFile::open(std::path::Path::new(p)).unwrap()).collect();
    let hands: Vec<File> = args[4..].iter().map(|p| File::open(p).unwrap()).collect();
    let mut ch: Vec<(usize, usize)> = files.iter().enumerate().flat_map(|(i, f)| (0..f.chunks.len()).map(move |c| (i, c))).collect();
    // The first NFIRST files (labels of the queries' own engine generation) go first.
    let nfirst = env("NFIRST", 11) as usize;
    ch.sort_by_key(|&(a, b)| (a >= nfirst, mix((a as u64) << 32 | b as u64)));
    println!("memory files {} positions {} chunks {}", files.len(), files.iter().map(|f| f.positions).sum::<u64>(), ch.len());
    let nxc = AtomicUsize::new(0);
    let cals: Vec<Mutex<Cal>> = files.iter().map(|_| Mutex::new(Cal::new())).collect();
    std::thread::scope(|s| {
        for _ in 0..THREADS {
            s.spawn(|| {
                let mut ev = mk();
                loop {
                    let i = nxc.fetch_add(1, Relaxed);
                    if i >= files.len() {
                        break;
                    }
                    let (mut buf, mut rs, m) = (Vec::new(), Vec::new(), files[i].chunks.len());
                    (0..6).for_each(|c| files[i].read_chunk(&hands[i], c * m / 6, &mut buf, &mut rs).unwrap());
                    let mut c = cals[i].lock().unwrap();
                    rs.iter().step_by(3).for_each(|r| c.add(&ev.feat(&parse(r))));
                }
            });
        }
    });
    let cals: Vec<Cal> = cals.into_iter().map(|c| c.into_inner().unwrap()).collect();
    // Decode a chunk; every record gets a game id; keep one in `keep`.
    let read = |ci: usize, keep: u64, ev: &mut Ev, f: &mut dyn FnMut(u64, Feat)| {
        let (a, b) = ch[ci];
        let (mut buf, mut rs) = (Vec::new(), Vec::new());
        files[a].read_chunk(&hands[a], b, &mut buf, &mut rs).unwrap();
        let mut gid = (ci as u64) << 20 | 1;
        for i in 0..rs.len() {
            if i > 0 && new_game(&rs[i - 1], &rs[i]) {
                gid += 1;
            }
            if mix((ci as u64) << 32 | i as u64) % keep == 0 {
                let p = parse(&rs[i]);
                let mut x = ev.feat(&p);
                cals[a].fix(&mut x);
                f(gid, x);
            }
        }
    };
    // ---- regressions without memory
    let d = |v: &[(usize, usize)]| v.iter().flat_map(|&(a, b)| a..b).collect::<Vec<_>>();
    let eb = (48 + PD + 10, DN);
    let mats = (48 + PD, 48 + PD + 10);
    let mut nets = vec![
        Mlp::new(d(&[(0, 16), eb]), 0, 128, 1),
        Mlp::new(d(&[(16, 48), eb]), 0, 128, 2),
        Mlp::new(d(&[(48, 48 + PD), eb]), 0, 128, 3),
        Mlp::new(d(&[mats, eb]), 1, 128, 4),
        Mlp::new(d(&[mats, eb]), 2, 128, 5),
        Mlp::new(d(&[(0, DN)]), 2, 256, 6),
        Mlp { res: true, ..Mlp::new(d(&[(0, DN)]), 2, 256, 7) },
    ];
    let (rounds, per) = (env("ROUNDS", 100) as usize, 192usize); // chunks per round
    let mut nrm: Vec<(f32, f32)> = Vec::new();
    let mut fvar: HashMap<usize, (f64, f64)> = HashMap::new();
    for rd in 0..rounds {
        let buf = Mutex::new(Vec::new());
        let nx = AtomicUsize::new(rd * per);
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                s.spawn(|| {
                    let mut ev = mk();
                    loop {
                        let c = nx.fetch_add(1, Relaxed);
                        if c >= (rd + 1) * per {
                            break;
                        }
                        let mut v = Vec::new();
                        read(c, tkeep, &mut ev, &mut |_, f| v.push(f));
                        buf.lock().unwrap().push((ch[c].0, v));
                    }
                });
            }
        });
        let mut all: Vec<Feat> = Vec::new();
        for (fi, v) in buf.into_inner().unwrap() {
            let e = fvar.entry(fi).or_default();
            e.0 += v.iter().map(|f| (f.r * f.r) as f64).sum::<f64>();
            e.1 += v.len() as f64;
            all.extend(v);
        }
        for i in (1..all.len()).rev() {
            all.swap(i, (mix(i as u64 ^ (rd as u64) << 40) % (i as u64 + 1)) as usize);
        }
        if rd == 0 {
            nrm = (0..DN)
                .map(|d| {
                    let m = all.iter().map(|f| f.dense[d] as f64).sum::<f64>() / all.len() as f64;
                    let sd = var(&mut all.iter().map(|f| f.dense[d])).max(1e-6).sqrt();
                    (m as f32, 1.0 / sd as f32)
                })
                .collect();
        }
        let nxn = AtomicUsize::new(0);
        let cells: Vec<Mutex<&mut Mlp>> = nets.iter_mut().map(Mutex::new).collect();
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                s.spawn(|| loop {
                    let i = NM.wrapping_sub(1).wrapping_sub(nxn.fetch_add(1, Relaxed));
                    if i >= NM {
                        break;
                    }
                    let mut n = cells[i].lock().unwrap();
                    let mut g = Vec::new();
                    let nb = all.len() / 512;
                    for (b, bt) in all.chunks_exact(512).enumerate() {
                        let x = (rd as f32 + b as f32 / nb as f32) / rounds as f32;
                        n.step(bt, &nrm, 1e-3 * (0.01 + 0.99 * 0.5 * (1.0 + (std::f32::consts::PI * x).cos())), &mut g);
                    }
                });
            }
        });
        if matches!(rd, 0 | 2 | 9 | 29 | 59) || rd + 1 == rounds {
            let vr = var(&mut qs.iter().map(|f| f.r));
            print!("reg after {:.0}M ({:.0}s) held-out R2%:", (rd + 1) as f64 * all.len() as f64 / 1e6, t0.elapsed().as_secs_f64());
            for n in &nets {
                let (mut a1, mut a2) = (vec![0.0; n.h], [0.0; EMB]);
                let t = |f: &Feat| if n.res { f.res } else { f.r };
                let vv = var(&mut qs.iter().map(|f| t(f) - n.fwd(f, &nrm, &mut a1, &mut a2)));
                let vr = if n.res { var(&mut qs.iter().map(t)) } else { vr };
                print!(" {:.2}", 100.0 * (1.0 - vv / vr));
            }
            println!();
        }
    }
    let mut fv: Vec<_> = fvar.iter().map(|(k, v)| (args[4 + k].rsplit('/').next().unwrap(), v.0 / v.1)).collect();
    fv.sort_by(|a, b| a.0.cmp(b.0));
    println!("mean r^2 per file: {}", fv.iter().map(|(n, v)| format!("{n} {v:.6}")).collect::<Vec<_>>().join(", "));
    let m5 = &nets[5];
    // ---- quantisation and query blocks
    let (mut es, mut a1, mut a2) = (Vec::new(), vec![0.0; m5.h], [0.0; EMB]);
    let mut mp = vec![[0.0f32; NM]; nq];
    for (i, f) in qs.iter().enumerate() {
        for (j, n) in nets.iter().enumerate() {
            let mut a1 = vec![0.0; n.h];
            mp[i][j] = n.fwd(f, &nrm, &mut a1, &mut a2);
        }
        m5.fwd(f, &nrm, &mut a1, &mut a2);
        es.push(a2);
    }
    let q = Quant {
        pstd: (48..48 + PD).map(|d| 1.0 / nrm[d].1).sum::<f32>() / PD as f32,
        estd: ((0..EMB).map(|i| var(&mut es.iter().map(|e| e[i]))).sum::<f64>() / EMB as f64).sqrt() as f32,
        nrm: nrm.clone(),
    };
    let mut blocks: Vec<(usize, usize, Mutex<QBlock>)> = Vec::new();
    for b in 0..BUCKETS {
        let ids: Vec<usize> = (0..nq).filter(|&i| qs[i].b == b).collect();
        for c in ids.chunks(512) {
            for k in 0..5 {
                blocks.push((
                    b,
                    k,
                    Mutex::new(QBlock {
                        ids: c.to_vec(),
                        key: c.iter().map(|&i| keys_of(&qs[i], &es[i], &q)[k]).collect(),
                        pawn: c.iter().map(|&i| qs[i].hs[3]).collect(),
                        heaps: c.iter().map(|_| [Heap { e: Vec::new() }, Heap { e: Vec::new() }]).collect(),
                    }),
                ));
            }
        }
    }
    let mut slots: HashMap<u64, u32> = HashMap::new();
    let qslot: Vec<[u32; NS]> = qs
        .iter()
        .map(|f| {
            std::array::from_fn(|c| {
                let n = slots.len() as u32;
                *slots.entry(f.hs[c]).or_insert(n)
            })
        })
        .collect();
    let ns = slots.len();
    // Small prefilter in front of the map.
    let mut bloom = vec![0u64; 1 << 16];
    slots.keys().for_each(|h| bloom[(h >> 48) as usize] |= 1 << (h & 63));
    let (mut tg, mut ts) = (vec![0f64; ns], vec![[0f64; 3]; ns]);
    let done = AtomicU64::new(0);
    let nx = AtomicUsize::new(rounds * per);
    // ---- the memory, level by level
    let mut level = 100_000u64;
    let tt = Instant::now();
    loop {
        let stop = level.min(u64::MAX);
        let parts = Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for ti in 0..THREADS {
                let (ch, parts, blocks, bloom, slots, done, nx, q, nrm, read, mk) = (&ch, &parts, &blocks, &bloom, &slots, &done, &nx, &q, &nrm, &read, &mk);
                let nch = ch.len();
                s.spawn(move || {
                    let mut ev = mk();
                    let mut st = Struc::new(ns);
                    let (mut a1, mut a2) = (vec![0.0; m5.h], [0.0; EMB]);
                    while done.load(Relaxed) < stop && t0.elapsed().as_secs_f64() < limit {
                        let c = nx.fetch_add(1, Relaxed);
                        if c >= nch {
                            break;
                        }
                        let mut mem: Vec<[Mem; 5]> = (0..BUCKETS).map(|_| Default::default()).collect();
                        let mut val: Vec<Vec<(u64, [i16; 3])>> = vec![Vec::new(); BUCKETS];
                        let mut n = 0;
                        // At the smallest level thin the chunk so 100k comes from many games.
                        read(c, if stop <= 100_000 { 40 } else if ch[c].0 < nfirst { 1 } else { keep }, &mut ev, &mut |gid, f| {
                            n += 1;
                            let l = f.r - m5.fwd(&f, nrm, &mut a1, &mut a2);
                            let v = [f.r, f.res, l];
                            for h in f.hs {
                                if bloom[(h >> 48) as usize] >> (h & 63) & 1 != 0 {
                                    if let Some(&i) = slots.get(&h) {
                                        st.add(i as usize, gid, v);
                                    }
                                }
                            }
                            let ks = keys_of(&f, &a2, q);
                            for (k, m) in mem[f.b].iter_mut().enumerate() {
                                let dm = KEYS[k].1;
                                if m.n % 16 == 0 {
                                    let l = m.data.len();
                                    m.data.resize(l + 16 * dm, 0);
                                }
                                let base = m.n / 16 * 16 * dm;
                                for i in 0..dm {
                                    m.data[base + i / 4 * 64 + m.n % 16 * 4 + i % 4] = ks[k][i];
                                }
                                m.n += 1;
                            }
                            val[f.b].push((f.hs[3], v.map(|x| (x * 32000.0).clamp(-32000.0, 32000.0) as i16)));
                        });
                        for bi in 0..blocks.len() {
                            let (b, k, bl) = &blocks[(bi + ti * blocks.len() / THREADS) % blocks.len()];
                            let (m, dm, val) = (&mem[*b][*k], KEYS[*k].1, &val[*b]);
                            let bl = &mut *bl.lock().unwrap();
                            for i in 0..bl.ids.len() {
                                let mut thr = bl.heaps[i][1].thr();
                                for g in 0..m.n.div_ceil(16) {
                                    let ds = dist16(&bl.key[i], &m.data[g * 16 * dm..(g + 1) * 16 * dm], dm);
                                    let mut mask = 0u32;
                                    for j in 0..16 {
                                        mask |= ((ds[j] < thr) as u32) << j;
                                    }
                                    while mask != 0 {
                                        let j = mask.trailing_zeros() as usize;
                                        mask &= mask - 1;
                                        let w = g * 16 + j;
                                        if w >= m.n {
                                            break;
                                        }
                                        let e = E { d: ds[j], v: val[w].1 };
                                        bl.heaps[i][0].push(e);
                                        if val[w].0 != bl.pawn[i] {
                                            bl.heaps[i][1].push(e);
                                            thr = bl.heaps[i][1].thr();
                                        }
                                    }
                                }
                            }
                        }
                        done.fetch_add(n, Relaxed);
                    }
                    (0..ns).for_each(|i| st.flush(i));
                    parts.lock().unwrap().push((st.g, st.s));
                });
            }
        });
        for (g, s) in parts.into_inner().unwrap() {
            for i in 0..ns {
                tg[i] += g[i];
                (0..3).for_each(|t| ts[i][t] += s[i][t]);
            }
        }
        let n = done.load(Relaxed);
        // columns: r res game bucket local3 mlp6 | struct: per class games, 3 sums | knn: key, excl, 3 values, 5 ks | nearest distance
        let mut m = vec![Vec::<f32>::new(); nq];
        for i in 0..nq {
            m[i].extend([qs[i].r, qs[i].res, qmeta[i].0 as f32, qs[i].b as f32]);
            m[i].extend(qmeta[i].1);
            m[i].extend(mp[i]);
            for c in 0..NS {
                let s = qslot[i][c] as usize;
                m[i].extend([tg[s] as f32, ts[s][0] as f32, ts[s][1] as f32, ts[s][2] as f32]);
            }
        }
        let base = m[0].len();
        for v in &mut m {
            v.resize(base + 5 * 2 * KW, 0.0);
        }
        for (_, k, bl) in &blocks {
            let bl = bl.lock().unwrap();
            for (j, &i) in bl.ids.iter().enumerate() {
                for x in 0..2 {
                    let mut e = bl.heaps[j][x].e.clone();
                    e.sort_unstable_by_key(|e| e.d);
                    let o = base + (k * 2 + x) * KW;
                    for (ki, &kk) in KS.iter().enumerate() {
                        let l = kk.min(e.len());
                        for t in 0..3 {
                            m[i][o + t * 5 + ki] = e[..l].iter().map(|e| e.v[t] as f32 / 32000.0).sum::<f32>() / l.max(1) as f32;
                        }
                    }
                    // Distance-weighted means, shrunk to 0 where nothing is near.
                    for (wi, sg) in [3.0f32, 8.0, 20.0, 50.0].into_iter().enumerate() {
                        let (mut sw, mut sv) = (1.0f32, [0.0f32; 3]);
                        for e in &e {
                            let w = (-(e.d as f32) / (2.0 * sg * sg)).exp();
                            sw += w;
                            (0..3).for_each(|t| sv[t] += w * e.v[t] as f32 / 32000.0);
                        }
                        (0..3).for_each(|t| m[i][o + 16 + t * 4 + wi] = sv[t] / sw);
                    }
                    m[i][o + 15] = e.first().map_or(0.0, |e| (e.d as f32).sqrt());
                }
            }
        }
        let w = m[0].len();
        let mut f = std::io::BufWriter::new(File::create(format!("{out}/level-{n:012}.f32")).unwrap());
        f.write_all(&(w as u32).to_le_bytes()).unwrap();
        m.iter().flatten().for_each(|x| f.write_all(&x.to_le_bytes()).unwrap());
        f.flush().unwrap();
        println!("level {n} written, {:.0}s total, {:.0}s memory", t0.elapsed().as_secs_f64(), tt.elapsed().as_secs_f64());
        if t0.elapsed().as_secs_f64() >= limit || nx.load(Relaxed) >= ch.len() {
            break;
        }
        level = if level < 100_000_000 { level * 10 } else { level * 3 };
    }
}

/// Same game, same side to move: likeness of the errors by records apart and by board distance (units of `board`).
fn pairs(path: &str) {
    let net = Network::embedded();
    let ft = net.ft_i16().into_owned();
    let sk = vec![(0u8, 1i16); H];
    let mut raw = Vec::new();
    File::open(path).unwrap().read_to_end(&mut raw).unwrap();
    let recs: Vec<Rec> = raw.chunks_exact(32).map(|c| c.try_into().unwrap()).collect();
    let mut ev = Ev { net: &net, ft: &ft, cache: [HashMap::new(), HashMap::new()], sk: &sk, last: [0; 2] };
    // (r, board sketch) only: a full Feat each would take a gigabyte.
    let mut cal = Cal::new();
    recs.iter().for_each(|r| cal.add(&ev.feat(&parse(r))));
    let fs: Vec<(f32, [i8; 64])> = recs
        .iter()
        .map(|r| {
            let mut f = ev.feat(&parse(r));
            cal.fix(&mut f);
            (f.r, f.board)
        })
        .collect();
    let mut g = vec![0usize; recs.len()];
    for i in 1..recs.len() {
        g[i] = g[i - 1] + new_game(&recs[i - 1], &recs[i]) as usize;
    }
    let mut by_d = vec![[0f64; 4]; 16];
    for lag in [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48] {
        let mut a = [0f64; 4];
        for i in lag..recs.len() {
            if g[i] != g[i - lag] || recs[i][27] != recs[i - lag][27] {
                continue;
            }
            let (x, y) = (&fs[i], &fs[i - lag]);
            let d = x.1.iter().zip(&y.1).map(|(a, b)| ((a - b) as f64).powi(2)).sum::<f64>().sqrt() * 12.0;
            let v = [(x.0 * y.0) as f64, (x.0 * x.0) as f64, (y.0 * y.0) as f64, 1.0];
            (0..4).for_each(|t| a[t] += v[t]);
            // Only pairs at least 12 records apart: mostly beyond what one's search sees of the other.
            if lag >= 12 {
                (0..4).for_each(|t| by_d[(d / 10.0).min(15.0) as usize][t] += v[t]);
            }
        }
        println!("same game, {lag} records apart: correlation {:.3} (n {:.0})", a[0] / (a[1] * a[2]).sqrt(), a[3]);
    }
    for (i, a) in by_d.iter().enumerate().filter(|a| a.1[3] > 200.0) {
        println!("same game, >= 12 records apart, board distance {}-{}: correlation {:.3} (n {:.0})", i * 10, i * 10 + 10, a[0] / (a[1] * a[2]).sqrt(), a[3]);
    }
}

/// Per file: how the stored score differs from the net's value, by the net's value.
fn files_diag(paths: &[String]) {
    let net = Network::embedded();
    let ft = net.ft_i16().into_owned();
    let sk = vec![(0u8, 1i16); H];
    for p in paths {
        let path = std::path::Path::new(p);
        let mut rs: Vec<Rec> = Vec::new();
        let tot;
        if nnue_trainer::packed::is_packed(path) {
            let f = PackedFile::open(path).unwrap();
            tot = f.positions;
            for i in 0..4 {
                let mut b = Vec::new();
                let c = f.chunks.len() / 5 * (i + 1);
                f.read_chunk(&File::open(path).unwrap(), c, &mut b, &mut rs).unwrap();
            }
        } else {
            let mut raw = Vec::new();
            File::open(path).unwrap().read_to_end(&mut raw).unwrap();
            tot = raw.len() as u64 / 32;
            rs = raw.chunks_exact(32).step_by(3).map(|c| c.try_into().unwrap()).collect();
        }
        let mut ev = Ev { net: &net, ft: &ft, cache: [HashMap::new(), HashMap::new()], sk: &sk, last: [0; 2] };
        let (mut a, mut n, mut rr) = ([[0f64; 2]; 10], 0f64, 0f64);
        for r in &rs {
            let f = ev.feat(&parse(r));
            let b = ((sig(f.eval as f32) * 10.0) as usize).min(9);
            a[b][0] += 1.0;
            a[b][1] += f.r as f64;
            n += 1.0;
            rr += (f.r * f.r) as f64;
        }
        println!("{} {:.1}M r2 {:.5} mean r x1000 by eval decile: {}", p.rsplit('/').next().unwrap(), tot as f64 / 1e6, rr / n, a.iter().map(|x| format!("{:.0}", 1000.0 * x[1] / x[0])).collect::<Vec<_>>().join(" "));
    }
}

fn fen(p: &Pos) -> String {
    let mut s = String::new();
    for r in (0..8).rev() {
        let mut e = 0;
        for f in 0..8 {
            let sq = r * 8 + f;
            let mut c = None;
            for col in 0..2 {
                for k in 0..6 {
                    if p.bb[col][k] >> sq & 1 != 0 {
                        c = Some(if col == 0 { b"PNBRQK"[k] } else { b"pnbrqk"[k] } as char);
                    }
                }
            }
            match c {
                Some(c) => {
                    if e > 0 {
                        s += &e.to_string();
                        e = 0;
                    }
                    s.push(c);
                }
                None => e += 1,
            }
        }
        if e > 0 {
            s += &e.to_string();
        }
        if r > 0 {
            s.push('/');
        }
    }
    let has = |c: usize, k: usize, sq: u32| p.bb[c][k] >> sq & 1 != 0;
    let mut cr = String::new();
    for (c, o, n) in [(0, 0, ["K", "Q"]), (1, 56, ["k", "q"])] {
        if has(c, 5, 4 + o) {
            if has(c, 3, 7 + o) {
                cr += n[0]
            }
            if has(c, 3, o) {
                cr += n[1]
            }
        }
    }
    if cr.is_empty() {
        cr.push('-');
    }
    format!("{s} {} {cr} - 0 1", if p.black { 'b' } else { 'w' })
}

// ------------------------------------------------------------------ analysis
fn ols(x: &[Vec<f32>], y: &[f32], rows: &[usize]) -> Vec<f64> {
    let d = x[0].len() + 1;
    let mut a = vec![vec![0f64; d + 1]; d];
    let mut r = vec![1f64; d + 1];
    for &i in rows {
        for j in 0..d - 1 {
            r[j] = x[i][j] as f64;
        }
        r[d] = y[i] as f64;
        for j in 0..d {
            for k in j..=d {
                a[j][k] += r[j] * r[k];
            }
        }
    }
    for j in 0..d {
        for k in 0..j {
            a[j][k] = a[k][j];
        }
        a[j][j] = a[j][j] * if j + 1 < d { 1.02 } else { 1.0 } + 1e-9;
    }
    for j in 0..d {
        let p = a[j][j];
        for k in j..=d {
            a[j][k] /= p;
        }
        for i in 0..d {
            if i != j {
                let f = a[i][j];
                for k in j..=d {
                    a[i][k] -= f * a[j][k];
                }
            }
        }
    }
    a.iter().map(|r| r[d]).collect()
}
struct Fit {
    sq: Vec<f64>, // squared error per row
    mae: f64,
}
/// Two-fold, folds by game.
fn fit(x: &[Vec<f32>], y: &[f32], game: &[usize]) -> Fit {
    let mut sq = vec![0f64; y.len()];
    let mut mae = 0.0;
    for h in 0..2 {
        let tr: Vec<usize> = (0..y.len()).filter(|&i| game[i] % 2 != h).collect();
        let w = ols(x, y, &tr);
        for i in (0..y.len()).filter(|&i| game[i] % 2 == h) {
            let p = x[i].iter().zip(&w).map(|(a, b)| *a as f64 * b).sum::<f64>() + w[w.len() - 1];
            let e = y[i] as f64 - p;
            sq[i] = e * e;
            mae += e.abs() / y.len() as f64;
        }
    }
    Fit { sq, mae }
}
fn ana(dir: &str) {
    let mut lv: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(".f32")).collect();
    lv.sort();
    // deep.txt: per line "index s5k sdeep" (cp, side to move), same order as fens.txt
    let deep: Vec<(usize, f32, f32)> = std::fs::read_to_string(format!("{dir}/deep.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let v: Vec<f32> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            (v.len() == 4).then(|| (v[0] as usize, sig(v[2]) - sig(v[1]), sig(v[3]) - sig(v[1])))
        })
        .collect();
    for (li, l) in lv.iter().enumerate() {
        let mut raw = Vec::new();
        File::open(l).unwrap().read_to_end(&mut raw).unwrap();
        let w = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
        let v: Vec<f32> = raw[4..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let full: Vec<&[f32]> = v.chunks_exact(w).collect();
        println!("\n=== {}", l.rsplit('/').next().unwrap());
        for (tname, kind) in [("score error (5k nodes)", 0), ("game result error", 1), ("deep score error", 2)] {
            let (m, y): (Vec<&[f32]>, Vec<f32>) = match kind {
                0 => (full.clone(), full.iter().map(|r| r[0]).collect()),
                1 => (full.clone(), full.iter().map(|r| r[1]).collect()),
                _ => deep.iter().map(|d| (full[d.0], d.2)).unzip(),
            };
            if y.is_empty() {
                continue;
            }
            let game: Vec<usize> = m.iter().map(|r| r[2] as usize).collect();
            let my = y.iter().sum::<f32>() / y.len() as f32;
            let sst: Vec<f64> = y.iter().map(|a| ((a - my) as f64).powi(2)).collect();
            let tot = sst.iter().sum::<f64>();
            println!("-- {tname}: n {} rms {:.4} MAE {:.4}", y.len(), (tot / y.len() as f64).sqrt(), y.iter().map(|a| a.abs()).sum::<f32>() / y.len() as f32);
            if kind == 2 && li == 0 {
                // Repeatability of the labels on the same positions.
                let c = |f: &dyn Fn(usize) -> (f32, f32)| {
                    let (mut a, mut b, mut ab, mut aa, mut bb) = (0f64, 0f64, 0f64, 0f64, 0f64);
                    let n = deep.len() as f64;
                    for i in 0..deep.len() {
                        let (x, y) = f(i);
                        let (x, y) = (x as f64, y as f64);
                        a += x / n;
                        b += y / n;
                        ab += x * y / n;
                        aa += x * x / n;
                        bb += y * y / n;
                    }
                    (ab - a * b) / ((aa - a * a) * (bb - b * b)).sqrt()
                };
                println!(
                    "   correlations of the error: stored 5k ~ fresh 5k {:.3}; stored 5k ~ deep {:.3}; fresh 5k ~ deep {:.3}",
                    c(&|i| (full[deep[i].0][0], deep[i].1)),
                    c(&|i| (full[deep[i].0][0], deep[i].2)),
                    c(&|i| (deep[i].1, deep[i].2))
                );
            }
            let vt = if kind == 1 { 1 } else { 0 };
            let col = |cs: Vec<usize>| -> Vec<Vec<f32>> { m.iter().map(|r| cs.iter().map(|&c| r[c]).collect()).collect() };
            let knn = |k: usize, x: usize, t: usize| (0..5).map(|i| C0 + (k * 2 + x) * KW + t * 5 + i).chain((0..4).map(|i| C0 + (k * 2 + x) * KW + 16 + t * 4 + i)).collect::<Vec<_>>();
            // structural: shrunk means
            let stru = |cl: std::ops::Range<usize>, t: usize| -> Vec<Vec<f32>> {
                m.iter()
                    .map(|r| {
                        cl.clone().flat_map(|c| { let o = 14 + 4 * c; [2.0, 20.0, 200.0].map(|l| r[o + 1 + t] / (r[o] + l)) }).collect()
                    })
                    .collect()
            };
            let cat = |v: Vec<Vec<Vec<f32>>>| -> Vec<Vec<f32>> { (0..m.len()).map(|i| v.iter().flat_map(|a| a[i].iter().copied()).collect()).collect() };
            // Shuffled among queries of the same bucket.
            let shuf = |x: Vec<Vec<f32>>| -> Vec<Vec<f32>> {
                let mut o = x.clone();
                for b in 0..BUCKETS {
                    let ids: Vec<usize> = (0..m.len()).filter(|&i| m[i][3] as usize == b).collect();
                    for (j, &i) in ids.iter().enumerate() {
                        o[i] = x[ids[(j + ids.len() / 2) % ids.len()]].clone();
                    }
                }
                o
            };
            let ng = game.iter().max().unwrap() + 1;
            let gsum = |s: &[f64]| {
                let mut g = vec![0f64; ng];
                s.iter().zip(&game).for_each(|(s, &i)| g[i] += s);
                g
            };
            let gt = gsum(&sst);
            // R2 of `a` and difference to `b`, intervals by resampling games.
            let rep = |name: &str, a: &Fit, b: Option<&Fit>| {
                let (ga, gb) = (gsum(&a.sq), b.map(|b| gsum(&b.sq)));
                let (mut ra, mut rd) = (Vec::new(), Vec::new());
                for t in 0..400u64 {
                    let (mut sa, mut sb, mut st) = (0.0, 0.0, 0.0);
                    for g in 0..ng as u64 {
                        let i = (mix(t << 32 | g) % ng as u64) as usize;
                        sa += ga[i];
                        st += gt[i];
                        if let Some(gb) = &gb {
                            sb += gb[i];
                        }
                    }
                    ra.push(100.0 * (1.0 - sa / st));
                    rd.push(100.0 * (sb - sa) / st);
                }
                ra.sort_by(f64::total_cmp);
                rd.sort_by(f64::total_cmp);
                let r = |f: &Fit| 100.0 * (1.0 - f.sq.iter().sum::<f64>() / tot);
                print!("{name:<44} {:6.2} [{:.2}, {:.2}] MAE {:.4}", r(a), ra[10], ra[389], a.mae);
                if let Some(b) = b {
                    print!("   minus regression {:+.2} [{:+.2}, {:+.2}]", r(a) - r(b), rd[10], rd[389]);
                }
                println!();
            };
            let f = |x: Vec<Vec<f32>>| fit(&x, &y, &game);
            let r5 = f(col(vec![if kind == 1 { 13 } else { 12 }]));
            let loc = f(col(vec![4, 5, 6]));
            let loc5 = f(col(vec![4, 5, 6, 12]));
            if li == 0 {
                for (i, n) in ["h1", "h2", "proj", "struct", "board", "all", "all, on results"].iter().enumerate() {
                    rep(&format!("regression {n}"), &f(col(vec![7 + i])), None);
                }
                rep("previous positions of the same game", &loc, None);
                rep("  + regression all", &loc5, None);
            }
            for (k, (n, _)) in KEYS.iter().enumerate() {
                let rk = f(col(vec![if kind == 1 { 13 } else { 7 + KREG[k] }]));
                rep(&format!("memory {n}"), &f(col(knn(k, 0, vt))), Some(&rk));
                rep(&format!("memory {n}, other pawns"), &f(col(knn(k, 1, vt))), Some(&rk));
                if kind != 1 {
                    let nd = m.iter().map(|r| r[C0 + k * 2 * KW + 15] as f64).sum::<f64>() / m.len() as f64;
                    rep(&format!("  regression {n} + memory (nearest {nd:.1})"), &f(cat(vec![col(vec![7 + KREG[k]]), col(knn(k, 0, 0)), col(knn(k, 0, 2))])), Some(&rk));
                    rep(&format!("  regression all + memory {n}"), &f(cat(vec![col(vec![12]), col(knn(k, 0, 2))])), Some(&r5));
                    rep(&format!("  regression all + memory {n}, other pawns"), &f(cat(vec![col(vec![12]), col(knn(k, 1, 2))])), Some(&r5));
                }
            }
            let rs = f(col(vec![if kind == 1 { 13 } else { 10 }]));
            rep("memory structure (6 tables)", &f(stru(0..6, vt)), Some(&rs));
            rep("memory structure, no pawn tables", &f(stru(4..6, vt)), Some(&rs));
            if kind == 1 {
                let mm = |x: usize| cat((0..5).map(|k| col(knn(k, x, 1))).chain([stru(if x == 0 { 0..6 } else { 4..6 }, 1), col(vec![13])]).collect());
                rep("regression on results + ALL memories", &f(mm(0)), Some(&r5));
                rep("regression on results + ALL memories, other pawns", &f(mm(1)), Some(&r5));
                let loc = f(col(vec![4, 5, 6, 13]));
                rep("same game + regression + ALL memories", &f(cat(vec![mm(0), col(vec![4, 5, 6])])), Some(&loc));
            }
            if kind == 0 {
                // How alike are the errors of a query and its nearest stored position, by their distance?
                for (k, (n, _)) in KEYS.iter().enumerate() {
                    let o = C0 + k * 2 * KW;
                    let mut l: Vec<(f32, f32, f32)> = m.iter().map(|r| (r[o + 15], r[0], r[o])).collect();
                    l.sort_by(|a, b| a.0.total_cmp(&b.0));
                    print!("nearest {n}: distance:correlation of errors");
                    for c in l.chunks(l.len().div_ceil(10)) {
                        let (ab, aa, bb) = c.iter().fold((0f32, 0f32, 0f32), |s, c| (s.0 + c.1 * c.2, s.1 + c.1 * c.1, s.2 + c.2 * c.2));
                        print!(" {:.0}:{:.2}", c[c.len() / 2].0, ab / (aa * bb).sqrt());
                    }
                    println!();
                }
                let e: Vec<_> = m.iter().filter(|r| r[14] > 0.0).map(|r| (r[0], r[15] / r[14])).collect();
                let c = e.iter().fold((0f32, 0f32, 0f32), |s, c| (s.0 + c.0 * c.1, s.1 + c.0 * c.0, s.2 + c.1 * c.1));
                println!("exact position stored: n {} correlation of errors {:.2}", e.len(), c.0 / (c.1 * c.2).sqrt());
            }
            if kind != 1 {
                rep("  regression struct + memory structure", &f(cat(vec![col(vec![10]), stru(0..6, 0), stru(0..6, 2)])), Some(&rs));
                rep("  regression all + memory structure", &f(cat(vec![col(vec![12]), stru(0..6, 2)])), Some(&r5));
                for c in 0..NS {
                    let cov = m.iter().filter(|r| r[14 + 4 * c] > 0.0).count() as f64 / m.len() as f64;
                    let mut gs: Vec<f32> = m.iter().map(|r| r[14 + 4 * c]).collect();
                    gs.sort_by(f32::total_cmp);
                    rep(&format!("  all + {} (hit {:.0}%, median {})", SNAME[c], 100.0 * cov, gs[gs.len() / 2]), &f(cat(vec![col(vec![12]), stru(c..c + 1, 2)])), Some(&r5));
                }
                let allm = || cat((0..5).map(|k| col(knn(k, 0, 2))).chain([stru(0..6, 2)]).collect());
                let allx = || cat((0..5).map(|k| col(knn(k, 1, 2))).chain([stru(4..6, 2)]).collect());
                rep("regression all + ALL memories", &f(cat(vec![col(vec![12]), allm()])), Some(&r5));
                rep("regression all + ALL memories, other pawns", &f(cat(vec![col(vec![12]), allx()])), Some(&r5));
                rep("CONTROL regression all + shuffled memories", &f(cat(vec![col(vec![12]), shuf(allm())])), Some(&r5));
                rep("CONTROL shuffled memory h2 alone", &f(shuf(col(knn(1, 0, 0)))), None);
                rep("same game + regression all + ALL memories", &f(cat(vec![col(vec![4, 5, 6, 12]), allm()])), Some(&loc5));
            }
        }
    }
}
