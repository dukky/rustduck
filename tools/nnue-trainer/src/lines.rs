//! Whole lines (`--lines SPEC --lines-vocab FILE`, docs/lines-2027-01-01.md): one row for the pattern of men on each rank, file and
//! diagonal of three squares or more that holds a slider moving along it, as each perspective sees it: its first rank at the
//! bottom, its king on files a-d. Files and diagonals are read upwards, ranks from a to h; both directions of diagonals
//! are one kind.
//!
//! SPEC: an alphabet, `a5` (empty, own and other man, own and other slider along the line), `a7` (and the kings), `a9` (and pawns
//! apart from pieces) or `a13` (every kind), then `+seen` (only sliders and the first two men on each side of each of them,
//! the others read as empty), `+where` (which file, rank or diagonal it is), `+mix` (the control: the men on a line
//! put in another order, the same for both perspectives) or `+draw` (the better control, docs section 5: the pattern of some line of the same kind
//! and length with the same men on it, drawn as often as it is met: so from the same vocabulary, with the same counts).
//!
//! `+two`: not one row for a line but one for each pair of men on it: both digits and places, the length, the kind, and none, one or
//! more men between them; for a slider alone on its line one with itself. `--lines-plant D` moves the target's logit by D times a fixed sum of signs, one for each whole pattern.
//!
//! The rows are those of the patterns in the vocabulary (`lines-count` makes it), and row 0 for all others.
//! They feed the columns that relations leave, behind those of the pawn pairs; `--lines-cols N` only the first N there of each half.

use super::{batch::{par_units, Pool}, hot, rel, Rec, Sample};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Lines of a board: 8 files, 8 ranks, 11 diagonals of each direction.
pub const LINES: usize = 38;
/// Most rows of a position: with `+two`, more only where a board is full of men on lines with sliders.
pub const MOST: usize = 256;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Spec {
    pub alphabet: u8,
    pub seen: bool,
    pub place: bool,
    pub mix: bool,
    pub two: bool,
    pub draw: bool,
}
impl Spec {
    pub fn of(s: &str) -> Spec {
        let mut o = Spec::default();
        for w in s.split('+') {
            match w {
                "a5" | "a7" | "a9" | "a13" => o.alphabet = w[1..].parse().unwrap(),
                "seen" => o.seen = true,
                "where" => o.place = true,
                "mix" => o.mix = true,
                "two" => o.two = true,
                "draw" => o.draw = true,
                _ => panic!("--lines a5|a7|a9|a13[+seen][+where][+mix|+draw][+two]"),
            }
        }
        assert!(o.alphabet > 0, "--lines: no alphabet");
        o
    }
}

/// Its squares, as white sees the board, in reading order; kind (0 file, 1 rank, 2 diagonal) and number within the kind.
#[derive(Clone, Copy)]
struct Line {
    sq: [u8; 8],
    len: u8,
    kind: u8,
    nth: u8,
    mask: u64,
}
fn lines() -> &'static [Line; LINES] {
    static T: OnceLock<[Line; LINES]> = OnceLock::new();
    T.get_or_init(|| {
        let mut v = Vec::new();
        let mut put = |kind: u8, nth: usize, sq: Vec<usize>| {
            if sq.len() >= 3 {
                let mut l = Line { sq: [0; 8], len: sq.len() as u8, kind, nth: nth as u8, mask: 0 };
                for (i, s) in sq.into_iter().enumerate() {
                    l.sq[i] = s as u8;
                    l.mask |= 1 << s;
                }
                v.push(l);
            }
        };
        for f in 0..8 {
            put(0, f, (0..8).map(|r| r * 8 + f).collect());
        }
        for r in 0..8 {
            put(1, r, (0..8).map(|f| r * 8 + f).collect());
        }
        // f - r = d - 7, then f + r = d; the number is that of the diagonal's shape: where its low end stands.
        for d in 0..15usize {
            put(2, d, (0..8).filter(|r| (r + d).wrapping_sub(7) < 8).map(|r| r * 8 + r + d - 7).collect());
        }
        for d in 0..15usize {
            put(2, 15 + d, (0..8).filter(|&r| d.wrapping_sub(r) < 8).map(|r| r * 8 + d - r).collect());
        }
        v.try_into().ok().unwrap()
    })
}

/// Codes of men: 0 none, 1 to 6 the perspective's own pawn to king, 7 to 12 the other side's.
fn digit(alphabet: u8, along: bool, code: u8) -> u8 {
    if code == 0 {
        return 0;
    }
    let (other, kind) = ((code > 6) as u8, (code - 1) % 6);
    match alphabet {
        13 => code,
        _ if along => 3 + other,
        7 | 9 if kind == 5 => 5 + other,
        9 if kind == 0 => 7 + other,
        _ => 1 + other,
    }
}
fn along(kind: u8, code: u8) -> bool {
    let k = code.wrapping_sub(1) % 6;
    code > 0 && (k == 4 || k == if kind == 2 { 2 } else { 3 })
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 32;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^= x >> 32;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^ x >> 32
}

/// The patterns of a record's lines with a slider along them: `f(number of the line, [for the side to move, for the other])`.
/// 4 bits for each square, from the lowest on, then length, kind and place.
pub fn each(spec: Spec, r: &Rec, mut f: impl FnMut(usize, [u64; 2])) {
    let bb = hot::seen(r, 0);
    // As the side to move sees the board, its king on files a-d; the other perspective: turned, and mirrored with its king.
    let mut men = [0u8; 64];
    for c in 0..2 {
        for k in 0..6 {
            let mut x = bb[c][k];
            while x != 0 {
                men[x.trailing_zeros() as usize] = (c * 6 + k + 1) as u8;
                x &= x - 1;
            }
        }
    }
    let q = bb[0][4] | bb[1][4];
    let sliders = [bb[0][3] | bb[1][3] | q, bb[0][2] | bb[1][2] | q];
    let right = bb[1][5] & 0xF0F0_F0F0_F0F0_F0F0 != 0;
    let salt = if spec.mix { bb.iter().flatten().fold(0, |h, &b| mix(h ^ b)) } else { 0 };
    let (mut pairs, mut count) = ([[0u64; 28]; 2], 0);
    for (i, l) in lines().iter().enumerate() {
        if sliders[(l.kind == 2) as usize] & l.mask == 0 {
            continue;
        }
        let n = l.len as usize;
        let mut c = [0u8; 8];
        for j in 0..n {
            c[j] = men[l.sq[j] as usize];
        }
        if spec.mix {
            let mut h = mix(salt ^ i as u64);
            for j in (1..n).rev() {
                c.swap(j, (h % (j as u64 + 1)) as usize);
                h = mix(h ^ j as u64);
            }
        }
        let on = |j: usize| along(l.kind, c[j]);
        if spec.seen {
            let mut keep = 0u32;
            for j in (0..n).filter(|&j| on(j)) {
                keep |= 1 << j;
                let mut two = |it: &mut dyn Iterator<Item = usize>| it.filter(|&x| c[x] > 0).take(2).for_each(|x| keep |= 1 << x);
                two(&mut (j + 1..n));
                two(&mut (0..j).rev());
            }
            (0..n).filter(|j| keep >> j & 1 == 0).for_each(|j| c[j] = 0);
        }
        let mut key = [0u64; 2];
        for j in 0..n {
            let (a, me) = (along(l.kind, c[j]), c[j]);
            let other = if me == 0 { 0 } else if me > 6 { me - 6 } else { me + 6 };
            key[0] |= (digit(spec.alphabet, a, me) as u64) << (4 * j);
            // Turned upside down: files and diagonals from the other end; mirrored: ranks too. (A diagonal's mirror image is a diagonal read upwards.)
            let back = if l.kind == 1 { right } else { true };
            key[1] |= (digit(spec.alphabet, a, other) as u64) << (4 * if back { n - 1 - j } else { j });
        }
        if let Some(d) = draws().filter(|_| spec.draw) {
            let full = key[0] | (n as u64) << 32 | (l.kind as u64) << 36;
            let k = d.other(full, mix(bb.iter().flatten().fold(i as u64, |h, &b| mix(h ^ b))));
            key[0] = k & 0xFFFF_FFFF;
            // The other side's view of that pattern: colours exchanged, and read from the other end as above.
            key[1] = 0;
            for j in 0..n {
                let a = key[0] >> (4 * j) & 15;
                let back = if l.kind == 1 { right } else { true };
                key[1] |= (if a == 0 { 0 } else { (a - 1 ^ 1) + 1 }) << (4 * if back { n - 1 - j } else { j });
            }
        }
        let head = (n as u64) << 32 | (l.kind as u64) << 36;
        let mut of = [0u64; 2];
        if spec.place {
            of = match l.kind {
                0 => [l.nth as u64, if right { 7 - l.nth } else { l.nth } as u64],
                1 => [l.nth as u64, 7 - l.nth as u64],
                // The low end's square says which: as seen by each.
                _ => {
                    let low = l.sq[0] as u64;
                    let high = l.sq[n - 1] as u64 ^ 56 ^ if right { 7 } else { 0 };
                    let rising = |a: u64, b: u64| (b & 7 > a & 7) as u64;
                    [low | rising(low, l.sq[n - 1] as u64) << 6, high | rising(high, l.sq[0] as u64 ^ 56 ^ if right { 7 } else { 0 }) << 6]
                }
            };
        }
        if !spec.two {
            f(i, [0, 1].map(|p| key[p] | head | of[p] << 40));
            continue;
        }
        // The same pairs in both views, if not in the same order.
        for p in 0..2 {
            let at = |j: usize| key[p] >> (4 * j) & 15;
            count = 0;
            for a in (0..n).filter(|&a| at(a) > 0) {
                // A slider alone on its line.
                if (0..n).filter(|&b| at(b) > 0).count() == 1 {
                    pairs[p][count] = at(a) << (4 * a) | head | of[p] << 40;
                    count += 1;
                }
                let mut between = 0;
                for b in (a + 1..n).filter(|&b| at(b) > 0) {
                    pairs[p][count] = at(a) << (4 * a) | at(b) << (4 * b) | head | of[p] << 40 | between.min(2) << 56;
                    between += 1;
                    count += 1;
                }
            }
        }
        for m in 0..count {
            f(i, [pairs[0][m], pairs[1][m]]);
        }
    }
}

// ---------------------------------------------------------------- rows

pub struct Vocab {
    pub keys: Vec<u64>,
    /// Open addressing: key + 1, row.
    slots: Vec<(u64, u32)>,
}
impl Vocab {
    pub fn new(keys: Vec<u64>) -> Self {
        let n = (keys.len() * 4).next_power_of_two().max(4);
        let mut v = Vocab { slots: vec![(0, 0); n], keys: Vec::new() };
        for (i, &k) in keys.iter().enumerate() {
            let mut at = mix(k) as usize & (n - 1);
            while v.slots[at].0 != 0 {
                assert!(v.slots[at].0 != k + 1, "a pattern twice");
                at = (at + 1) & (n - 1);
            }
            v.slots[at] = (k + 1, i as u32 + 1);
        }
        v.keys = keys;
        v
    }
    fn read(path: &str) -> Self {
        let b = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        Self::new(b.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect())
    }
    /// 0 for patterns that are not in it.
    #[inline]
    pub fn row(&self, key: u64) -> usize {
        let n = self.slots.len();
        let mut at = mix(key) as usize & (n - 1);
        loop {
            let (k, r) = self.slots[at];
            if k == key + 1 || k == 0 {
                return r as usize;
            }
            at = (at + 1) & (n - 1);
        }
    }
}

/// The patterns of the vocabulary by length, kind and men, with how often each was met, added up (`+draw`).
pub struct Draws(HashMap<(u64, u64), Vec<(f64, u64)>>);
static DRAWS: OnceLock<Option<Draws>> = OnceLock::new();
fn draws() -> Option<&'static Draws> {
    DRAWS.get().and_then(|d| d.as_ref())
}
/// Length and kind, and the men in order of their digits.
fn men_of(k: u64) -> (u64, u64) {
    let mut d: [u64; 8] = std::array::from_fn(|j| k >> (4 * j) & 15);
    d.sort_unstable();
    (k >> 32, d.iter().fold(0, |x, d| x << 4 | d))
}
impl Draws {
    /// `keys` and, in the same order, how often each was met.
    fn new(keys: &[u64], met: &[u64]) -> Self {
        assert!(keys.len() <= met.len());
        let mut m: HashMap<_, Vec<(f64, u64)>> = HashMap::new();
        for (&k, &c) in keys.iter().zip(met) {
            let v = m.entry(men_of(k)).or_default();
            let sum = v.last().map_or(0.0, |x| x.0);
            v.push((sum + c as f64, k));
        }
        Draws(m)
    }
    /// A pattern with the men of `k`, by the random number `h`; `k` itself if the vocabulary has none.
    fn other(&self, k: u64, h: u64) -> u64 {
        let Some(v) = self.0.get(&men_of(k)) else { return k };
        let at = (h >> 11) as f64 / (1u64 << 53) as f64 * v.last().unwrap().0;
        v[v.partition_point(|x| x.0 <= at).min(v.len() - 1)].1
    }
}

pub struct Opt {
    pub spec: Spec,
    pub vocab: Vocab,
    pub cols: usize,
    /// `--lines-into s`: the rows add to the head's first layer, as the side to move sees the lines.
    pub small: bool,
    /// `--lines-encoder only|both`: 1 rows worked out by a small net from the patterns, 2 that plus free rows.
    pub encoder: u8,
}
static PLANT: OnceLock<f32> = OnceLock::new();
/// What `--lines-plant` adds to the logit of the side to move's target. Odd under a change of sides.
pub fn planted(r: &Rec) -> f32 {
    let d = PLANT.get().copied().unwrap_or(0.0);
    if d == 0.0 {
        return 0.0;
    }
    let mut t = 0i32;
    each(Spec { alphabet: 7, seen: true, ..Spec::default() }, r, |_, k| {
        let sign = |k: u64| (mix(k ^ 0x51) & 1) as i32;
        t += sign(k[0]) - sign(k[1]);
    });
    d * t as f32
}
static OPT: OnceLock<Option<Opt>> = OnceLock::new();
pub fn opt() -> Option<&'static Opt> {
    OPT.get().and_then(|o| o.as_ref())
}
pub fn take(mut val: impl FnMut(&str) -> Option<String>) {
    if let Some(d) = val("--lines-plant") {
        let _ = PLANT.set(d.parse().expect("--lines-plant"));
    }
    let [spec, vocab, cols, into, enc] = ["--lines", "--lines-vocab", "--lines-cols", "--lines-into", "--lines-encoder"].map(&mut val);
    let _ = OPT.set(spec.map(|s| {
        let small = into.is_some_and(|i| i == "s" || i != "m" && panic!("--lines-into m|s"));
        let file = vocab.expect("--lines needs --lines-vocab");
        let mut vocab = Vocab::read(&file);
        let _ = DRAWS.set(Spec::of(&s).draw.then(|| {
            // `lines-count` writes it beside the vocabulary.
            let b = std::fs::read(format!("{file}.met")).unwrap_or_else(|e| panic!("{file}.met: {e}"));
            Draws::new(&vocab.keys, &b.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>())
        }));
        if small && vocab.keys.len() >= super::wide::FEATURES {
            // No more rows there; the first are those met most.
            vocab = Vocab::new(vocab.keys[..super::wide::FEATURES - 1].to_vec());
        }
        let encoder = enc.map_or(0, |e| 1 + ["only", "both"].iter().position(|x| *x == e).expect("--lines-encoder only|both") as u8);
        assert!(!small || encoder == 0);
        Opt { spec: Spec::of(&s), vocab, cols: cols.map_or(0, |c| c.parse().expect("--lines-cols")), small, encoder }
    }));
}
pub fn small() -> bool {
    opt().is_some_and(|o| o.small)
}
pub fn encoded() -> bool {
    opt().is_some_and(|o| o.encoder > 0)
}
pub fn rows() -> usize {
    opt().map_or(0, |o| if o.small { 0 } else { o.vocab.keys.len() + 1 })
}
/// Of `free` columns in each half, how many the rows feed.
pub fn cols(free: usize) -> usize {
    match opt() {
        Some(o) if o.cols > 0 => o.cols.min(free),
        _ => free,
    }
}
pub fn fill(s: &Sample, base: usize, out: &mut [&mut [u32]; 2]) -> usize {
    let Some(o) = opt() else { return 0 };
    let mut n = 0;
    each(o.spec, &s.rec, |_, k| {
        if n < MOST {
            for p in 0..2 {
                out[p][n] = (base + o.vocab.row(k[p])) as u32;
            }
            n += 1;
        }
    });
    n
}
/// `--lines-into s`: appends to `s.t`.
pub(crate) fn push(r: &Rec, s: &mut Sample) {
    let Some(o) = opt().filter(|o| o.small) else { return };
    each(o.spec, r, |_, k| {
        if s.nt < super::MAX_THREATS {
            s.t[s.nt] = (super::WIDE_BASE + o.vocab.row(k[0])) as u16;
            s.nt += 1;
        }
    });
}

// ---------------------------------------------------------------- encoder

/// Inputs: a square's digit, 13 for each of 8; the length; the kind; the place.
const IN: usize = 8 * 13 + 6 + 3 + 16 + 128;
const E1: usize = 128;
const E2: usize = 64;

/// The inputs that are on, up to 11.
fn on(key: u64) -> ([u16; 11], usize) {
    let (n, kind, place) = ((key >> 32 & 15) as usize, (key >> 36 & 3) as usize, (key >> 40) as usize);
    let (mut f, mut m) = ([0u16; 11], 0);
    for j in 0..n {
        f[m] = (j * 13 + (key >> (4 * j) & 15) as usize) as u16;
        m += 1;
    }
    f[m] = (104 + n - 3) as u16;
    f[m + 1] = (110 + kind) as u16;
    f[m + 2] = (113 + if kind < 2 { kind * 8 + place } else { 16 + place }) as u16;
    (f, m + 3)
}

/// Pattern to row: two hidden layers, leaky. Everything in units of the rows.
struct Encoder {
    /// Columns fed: in row order, `a..a + k` and `half + a..half + a + k`.
    a: usize,
    k: usize,
    /// In, second and out weights with their biases, one after the other.
    w: Vec<f32>,
    /// `both`: free rows, 2k each.
    free: Vec<f32>,
    m: [Vec<f32>; 2],
    v: [Vec<f32>; 2],
    step: i32,
}
static ENC: std::sync::Mutex<Option<Encoder>> = std::sync::Mutex::new(None);
const W2: usize = (IN + 1) * E1;
const OUT: usize = W2 + (E1 + 1) * E2;
const LEAK: f32 = 0.05;
/// Parts of the work, always as many, so that sums do not depend on the threads.
const PARTS: usize = 16;

#[derive(Clone, Copy)]
struct Ptr(*mut f32);
unsafe impl Send for Ptr {}
unsafe impl Sync for Ptr {}
impl Ptr {
    fn at(self, i: usize) -> *mut f32 {
        self.0.wrapping_add(i)
    }
}

impl Encoder {
    fn forward(&self, key: u64, x1: &mut [f32; E1], x2: &mut [f32; E2], out: &mut [f32]) {
        let w = &self.w;
        x1.copy_from_slice(&w[IN * E1..W2]);
        let (f, n) = on(key);
        for &f in &f[..n] {
            x1.iter_mut().zip(&w[f as usize * E1..]).for_each(|(x, w)| *x += w);
        }
        x1.iter_mut().for_each(|x| *x = if *x < 0.0 { LEAK * *x } else { *x });
        x2.copy_from_slice(&w[W2 + E1 * E2..OUT]);
        for (i, &x) in x1.iter().enumerate() {
            x2.iter_mut().zip(&w[W2 + i * E2..]).for_each(|(y, w)| *y += x * w);
        }
        x2.iter_mut().for_each(|x| *x = if *x < 0.0 { LEAK * *x } else { *x });
        let c = out.len();
        out.copy_from_slice(&w[OUT + E2 * c..]);
        for (i, &x) in x2.iter().enumerate() {
            out.iter_mut().zip(&w[OUT + i * c..]).for_each(|(y, w)| *y += x * w);
        }
    }
    /// Adds the gradient of the weights, given that of the output.
    fn backward(&self, key: u64, x1: &[f32; E1], x2: &[f32; E2], d: &[f32], g: &mut [f32]) {
        let (w, c) = (&self.w, d.len());
        let mut d2 = [0f32; E2];
        for i in 0..E2 {
            let (w, g) = (&w[OUT + i * c..][..c], &mut g[OUT + i * c..][..c]);
            let mut s = [0f32; 8];
            for (w, d) in w.chunks(8).zip(d.chunks(8)) {
                w.iter().zip(d).zip(&mut s).for_each(|((w, d), s)| *s += w * d);
            }
            d2[i] = s.iter().sum::<f32>() * if x2[i] < 0.0 { LEAK } else { 1.0 };
            g.iter_mut().zip(d).for_each(|(g, d)| *g += x2[i] * d);
        }
        g[OUT + E2 * c..].iter_mut().zip(d).for_each(|(g, d)| *g += d);
        let mut d1 = [0f32; E1];
        for i in 0..E1 {
            let (w, g) = (&w[W2 + i * E2..][..E2], &mut g[W2 + i * E2..][..E2]);
            let mut s = [0f32; 8];
            for (w, d) in w.chunks(8).zip(d2.chunks(8)) {
                w.iter().zip(d).zip(&mut s).for_each(|((w, d), s)| *s += w * d);
            }
            d1[i] = s.iter().sum::<f32>() * if x1[i] < 0.0 { LEAK } else { 1.0 };
            g.iter_mut().zip(&d2).for_each(|(g, d)| *g += x1[i] * d);
        }
        g[W2 + E1 * E2..OUT].iter_mut().zip(&d2).for_each(|(g, d)| *g += d);
        let (f, n) = on(key);
        for f in f[..n].iter().map(|&f| f as usize).chain([IN]) {
            g[f * E1..][..E1].iter_mut().zip(&d1).for_each(|(g, d)| *g += d);
        }
    }

    /// All rows but row 0, into the block of `wd` wide rows that starts with the relations'.
    fn write(&self, pool: &Pool, p: &mut [f32], wd: usize) {
        let (keys, base, c) = (&opt().unwrap().vocab.keys, rel::line_base() + 1, rel::clip());
        let to = Ptr(p.as_mut_ptr());
        assert!((base + keys.len()) * wd == p.len());
        par_units(pool, PARTS, &|u| {
            let (mut x1, mut x2, mut out) = ([0f32; E1], [0f32; E2], vec![0f32; 2 * self.k]);
            for i in keys.len() * u / PARTS..keys.len() * (u + 1) / PARTS {
                self.forward(keys[i], &mut x1, &mut x2, &mut out);
                if !self.free.is_empty() {
                    out.iter_mut().zip(&self.free[i * 2 * self.k..]).for_each(|(x, f)| *x += f);
                }
                // SAFETY: each row belongs to one part.
                let row = unsafe { std::slice::from_raw_parts_mut(to.at((base + i) * wd), wd) };
                for (half, out) in out.chunks(self.k).enumerate() {
                    row[half * wd / 2 + self.a..][..self.k].iter_mut().zip(out).for_each(|(r, x)| *r = x.clamp(-c, c));
                }
            }
        });
    }
}

fn adam(w: &mut [f32], m: &mut [f32], v: &mut [f32], g: impl Fn(usize) -> f32, lr: f32, step: i32) {
    let (c1, c2) = (1.0 - 0.9f32.powi(step), 1.0 - 0.999f32.powi(step));
    for i in 0..w.len() {
        let g = g(i);
        m[i] = 0.9 * m[i] + 0.1 * g;
        v[i] = 0.999 * v[i] + 0.001 * g * g;
        w[i] -= lr * (m[i] / c1) / ((v[i] / c2).sqrt() + 1e-8);
    }
}

/// Before the first batch: makes the encoder, whose rows are zero at first, as free rows are.
pub(crate) fn start(pool: &Pool, p: &mut [f32], wd: usize) {
    let mut e = ENC.lock().unwrap();
    if e.is_some() {
        return;
    }
    let cols = rel::fed(rel::line_base(), wd / 2);
    let (a, k) = (cols.start, cols.len());
    let mut rng = super::Rng::new(0x11E5);
    let mut w = vec![0f32; OUT + (E2 + 1) * 2 * k];
    w[..IN * E1].iter_mut().for_each(|x| *x = rng.uniform(0.5));
    w[IN * E1..W2].iter_mut().for_each(|x| *x = rng.uniform(1.0));
    w[W2..W2 + E1 * E2].iter_mut().for_each(|x| *x = rng.uniform(0.15));
    let free = vec![0f32; if opt().unwrap().encoder == 2 { opt().unwrap().vocab.keys.len() * 2 * k } else { 0 }];
    let zero = [vec![0f32; w.len()], vec![0f32; free.len()]];
    let new = Encoder { a, k, w, free, m: zero.clone(), v: zero, step: 0 };
    new.write(pool, p, wd);
    *e = Some(new);
}

/// After a batch: takes the gradient of the rows (and clears it), steps the encoder and works out its rows again. Row 0, for
/// patterns outside the vocabulary, stays a row of its own.
pub(crate) fn learn(pool: &Pool, p: &mut [f32], g: &mut [f32], wd: usize, lr: f32, inv: f32) {
    let mut e = ENC.lock().unwrap();
    let e = e.as_mut().unwrap();
    let keys = &opt().unwrap().vocab.keys;
    let (base, k, a) = (rel::line_base() + 1, e.k, e.a);
    let mut parts = vec![0f32; PARTS * e.w.len()];
    let (gp, pp) = (Ptr(g.as_mut_ptr()), Ptr(parts.as_mut_ptr()));
    let mut rows = vec![0f32; if e.free.is_empty() { 0 } else { e.free.len() }];
    let rp = Ptr(rows.as_mut_ptr());
    let (len, both) = (e.w.len(), !e.free.is_empty());
    {
        let e = &*e;
        par_units(pool, PARTS, &|u| {
            // SAFETY: a part has its own sums and its own rows.
            let sum = unsafe { std::slice::from_raw_parts_mut(pp.at(u * len), len) };
            let (mut x1, mut x2, mut out, mut d) = ([0f32; E1], [0f32; E2], vec![0f32; 2 * k], vec![0f32; 2 * k]);
            for i in keys.len() * u / PARTS..keys.len() * (u + 1) / PARTS {
                let row = unsafe { std::slice::from_raw_parts_mut(gp.at((base + i) * wd), wd) };
                for half in 0..2 {
                    let r = &mut row[half * wd / 2 + a..][..k];
                    d[half * k..][..k].iter_mut().zip(r.iter_mut()).for_each(|(d, r)| (*d, *r) = (*r * inv, 0.0));
                }
                if d.iter().all(|&x| x == 0.0) {
                    continue;
                }
                e.forward(keys[i], &mut x1, &mut x2, &mut out);
                e.backward(keys[i], &x1, &x2, &d, sum);
                if both {
                    unsafe { std::slice::from_raw_parts_mut(rp.at(i * 2 * k), 2 * k) }.copy_from_slice(&d);
                }
            }
        });
    }
    let (first, rest) = parts.split_at_mut(len);
    rest.chunks(len).for_each(|r| first.iter_mut().zip(r).for_each(|(a, b)| *a += b));
    e.step += 1;
    let Encoder { w, free, m: [m0, m1], v: [v0, v1], step, .. } = e;
    adam(w, m0, v0, |i| first[i], lr, *step);
    let n = free.len();
    let (fp, mp, vp, step) = (Ptr(free.as_mut_ptr()), Ptr(m1.as_mut_ptr()), Ptr(v1.as_mut_ptr()), *step);
    par_units(pool, if n > 0 { PARTS } else { 0 }, &|u| {
        let (a, b) = (n * u / PARTS, n * (u + 1) / PARTS);
        // SAFETY: the parts do not overlap.
        let [f, m, v] = [fp, mp, vp].map(|x| unsafe { std::slice::from_raw_parts_mut(x.at(a), b - a) });
        adam(f, m, v, |i| rows[a + i], lr, step);
    });
    e.write(pool, p, wd);
}

/// `lines-rank SPEC VOCAB RECORDS OUT`: for each position the largest row number among its patterns (u32; the vocabulary is in
/// order of frequency), `u32::MAX` if one is not in it.
pub(crate) fn cmd_rank(a: &[String]) {
    let (spec, v, mut out) = (Spec::of(&a[0]), Vocab::read(&a[1]), Vec::new());
    for r in super::read_recs(std::path::Path::new(&a[2])) {
        let mut worst = 0u32;
        each(spec, &r, |_, k| k.iter().for_each(|&k| worst = worst.max((v.row(k) as u32).wrapping_sub(1))));
        out.extend_from_slice(&worst.to_le_bytes());
    }
    std::fs::write(&a[3], out).unwrap();
}

// ---------------------------------------------------------------- counts

/// `lines-count SPEC N OUT EVERY FILE... --held FILE...`: the patterns of every EVERYth position of the first files, the N met
/// most into OUT (how often into OUT.met); what share of those in the held files they cover, and how many lines change with a move there.
pub(crate) fn cmd_count(a: &[String]) {
    let (spec, n, out, every) = (Spec::of(&a[0]), a[1].parse::<usize>().unwrap(), &a[2], a[3].parse::<usize>().unwrap());
    let cut = a.iter().position(|x| x == "--held").unwrap_or(a.len());
    let mut count: HashMap<u64, u64> = HashMap::new();
    let (mut i, mut used, mut all) = (0usize, 0u64, 0u64);
    for p in &a[4..cut] {
        crate::packed::for_each_record(p, |r| {
            i += 1;
            if i % every == 0 {
                used += 1;
                each(spec, r, |_, k| {
                    for k in k {
                        *count.entry(k).or_default() += 1;
                        all += 1;
                    }
                });
            }
        });
    }
    let mut v: Vec<(u64, u64)> = count.into_iter().map(|(k, c)| (c, k)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    println!("{}: {used} positions, {:.2} lines each, {} patterns, {} met once", a[0], all as f64 / used as f64 / 2.0, v.len(), v.iter().filter(|x| x.0 == 1).count());
    let keys: Vec<u64> = v.iter().take(n).map(|x| x.1).collect();
    std::fs::write(out, keys.iter().flat_map(|k| k.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    std::fs::write(format!("{out}.met"), v.iter().take(n).flat_map(|x| x.0.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    let rank: HashMap<u64, usize> = v.iter().enumerate().map(|(i, x)| (x.1, i)).collect();
    for p in a.iter().skip(cut + 1) {
        let sizes = [1 << 10, 1 << 11, 1 << 12, 1 << 13, 1 << 14, 1 << 15, 1 << 16, 1 << 17, 1 << 18, usize::MAX];
        let (mut hit, mut total, mut clean, mut pos) = ([0u64; 10], 0u64, [0u64; 10], 0u64);
        let mut was: Option<([u64; LINES], Rec)> = None;
        let (mut moves, mut gone, mut came, mut geo) = (0u64, 0u64, 0u64, 0u64);
        crate::packed::for_each_record(p, |r| {
            let (mut worst, mut now) = (0, [0u64; LINES]);
            each(spec, r, |i, k| {
                for (p, k) in k.into_iter().enumerate() {
                    let at = rank.get(&k).copied().unwrap_or(usize::MAX - 1);
                    worst = worst.max(at);
                    total += 1;
                    sizes.iter().zip(&mut hit).for_each(|(s, h)| *h += (at < *s) as u64 - (at == usize::MAX - 1 && *s == usize::MAX) as u64);
                    // Line numbers are the mover's: compared for white.
                    if p == (r[27] == 1) as usize {
                        now[i] = if spec.two { now[i].wrapping_add(mix(k)) } else { k };
                    }
                }
            });
            // White's view of the lines by its own numbers: turned if black is to move.
            let mut mine = [0u64; LINES];
            let (flip, ls) = (view(r), lines());
            for (i, l) in ls.iter().enumerate() {
                let m = (0..l.len as usize).fold(0u64, |m, j| m | 1 << (l.sq[j] as usize ^ flip));
                mine[ls.iter().position(|x| x.mask == m).unwrap()] = now[i];
            }
            pos += 1;
            sizes.iter().zip(&mut clean).for_each(|(s, h)| *h += (worst < *s && worst != usize::MAX - 1) as u64);
            if let Some((old, o)) = &was {
                let at = changed(o, r);
                if (2..=4).contains(&at.count_ones()) {
                    moves += 1;
                    geo += ls.iter().filter(|l| l.mask & at != 0).count() as u64;
                    for (a, b) in old.iter().zip(&mine) {
                        gone += (a != b && *a != 0) as u64;
                        came += (a != b && *b != 0) as u64;
                    }
                }
            }
            was = Some((mine, *r));
        });
        let pc = |x: u64, n: u64| 100.0 * x as f64 / n as f64;
        println!("  {p}: {pos} positions");
        for (i, s) in sizes.iter().enumerate() {
            println!("    top {:>8}: {:6.2}% of lines, {:6.2}% of positions whole", if *s == usize::MAX { "all".into() } else { s.to_string() }, pc(hit[i], total), pc(clean[i], pos));
        }
        println!("    a move ({moves}): {:.2} lines touched, {:.2} rows out, {:.2} in, a side", geo as f64 / moves as f64, gone as f64 / moves as f64, came as f64 / moves as f64);
    }
}
/// The square flip from the board to the view of `hot::seen(r, 0)`.
fn view(r: &Rec) -> usize {
    let bb = super::attacks::boards(r);
    let black = (r[27] == 1) as usize;
    (if black == 1 { 56 } else { 0 }) ^ if bb[black][5] & 0xF0F0_F0F0_F0F0_F0F0 != 0 { 7 } else { 0 }
}
/// Squares on which two records differ.
fn changed(a: &Rec, b: &Rec) -> u64 {
    let (x, y) = (super::attacks::boards(a), super::attacks::boards(b));
    (0..2).flat_map(|c| (0..6).map(move |k| (c, k))).fold(0, |m, (c, k)| m | x[c][k] ^ y[c][k])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(men: &[(usize, u8)], black: bool) -> Rec {
        let mut m = men.to_vec();
        m.sort_unstable();
        let mut r = [0u8; 32];
        let mut occ = 0u64;
        for (i, &(s, c)) in m.iter().enumerate() {
            occ |= 1 << s;
            r[8 + i / 2] |= c << (4 * (i & 1));
        }
        r[..8].copy_from_slice(&occ.to_le_bytes());
        r[27] = black as u8;
        r
    }
    fn random(rng: &mut crate::Rng) -> Vec<(usize, u8)> {
        let mut sq: Vec<usize> = (0..64).collect();
        crate::shuffle(&mut sq, rng);
        let n = 2 + rng.below(26);
        (0..n).map(|i| (sq[i], if i == 0 { 5 } else if i == 1 { 13 } else { [0, 1, 2, 3, 4, 8, 9, 10, 11, 12][rng.below(10)] })).collect()
    }
    fn all(spec: &str, r: &Rec) -> [Vec<u64>; 2] {
        let mut v = [Vec::new(), Vec::new()];
        each(Spec::of(spec), r, |_, k| (0..2).for_each(|p| v[p].push(k[p])));
        v.iter_mut().for_each(|v| v.sort_unstable());
        v
    }

    /// Patterns written out by hand: rook a1, own pawn a3, other queen a8, own king e1.
    #[test]
    fn a_known_board() {
        let r = rec(&[(0, 3), (4, 5), (16, 0), (56, 12), (63, 13)], false);
        // King e1 is mirrored: the rook stands on h1, the king on d1.
        let v = all("a7", &r);
        // The file upwards: own rook, empty, own man, 4 empty, other queen.
        let file = 3 | 1 << 8 | 4 << 28 | 8u64 << 32;
        // Rank 1: king on d (5), rook on h (3). Rank 8: other king a8, queen h8.
        let low = 5 << 12 | 3 << 28 | 8u64 << 32 | 1 << 36;
        let high = 6 | 4 << 28 | 8u64 << 32 | 1 << 36;
        // The long diagonal from h8 down to a1, read up from a1: the queen on h8; the rook is an ordinary man elsewhere.
        assert!(v[0].contains(&file) && v[0].contains(&low) && v[0].contains(&high), "{v:x?}");
        // The queen on h8 looks along the long diagonal, empty but for her: a1 to h8.
        assert!(v[0].contains(&(4 << 28 | 8u64 << 32 | 2 << 36)));
        assert_eq!(v[0].len(), 4);
        // The other side sees the file upside down with colours exchanged.
        let file = 3 | 2 << 20 | 4 << 28 | 8u64 << 32;
        assert!(v[1].contains(&file), "{v:x?}");
        // `where`: the file is h for the side to move; for the other its king h8 is mirrored, so the a-file is h too.
        assert!(all("a7+where", &r)[0].iter().any(|k| k >> 36 == 7 << 4 && k & 0xF == 3));
        assert!(all("a7+where", &r)[1].iter().any(|k| k >> 36 & 3 == 0 && k >> 40 == 7));
        // `seen`: with one more man behind the second, it is not seen from the rook.
        let r = rec(&[(0, 3), (4, 5), (16, 0), (24, 1), (32, 2), (63, 13)], false);
        assert!(all("a5+seen", &r)[0].contains(&(3 | 1 << 8 | 1 << 12 | 8 << 32)));
        assert!(all("a5", &r)[0].contains(&(3 | 1 << 8 | 1 << 12 | 1 << 16 | 8 << 32)));
    }

    /// What one side sees as the mover the other sees with colours exchanged and the board turned; a mirrored board is the same.
    #[test]
    fn symmetries() {
        let mut rng = crate::Rng::new(7);
        for i in 0..3000 {
            let men = random(&mut rng);
            for spec in ["a5", "a13+where", "a9+seen", "a7+seen+where"] {
                let v = all(spec, &rec(&men, i % 2 == 1));
                let [b, a] = all(spec, &rec(&men, i % 2 == 0));
                assert_eq!(v, [a, b], "other side to move");
                let turned: Vec<_> = men.iter().map(|&(s, c)| (s ^ 56, c ^ 8)).collect();
                assert_eq!(v, all(spec, &rec(&turned, i % 2 == 0)), "colours exchanged");
                let mirrored: Vec<_> = men.iter().map(|&(s, c)| (s ^ 7, c)).collect();
                assert_eq!(v, all(spec, &rec(&mirrored, i % 2 == 1)), "mirrored");
            }
            let v = all("a7+seen+two", &rec(&men, false));
            let [b, a] = all("a7+seen+two", &rec(&men, true));
            assert_eq!(v, [a, b], "pairs, other side to move");
            assert_eq!(planted(&rec(&men, false)), 0.0);
            // The control keeps the men of each line.
            let (a, b) = (rec(&men, false), Spec::of("a5+mix"));
            let (mut x, mut y) = (Vec::new(), Vec::new());
            let sorted = |k: u64| { let mut d: Vec<u64> = (0..8).map(|j| k >> (4 * j) & 15).collect(); d.sort_unstable(); (d, k >> 32) };
            each(Spec::of("a5"), &a, |i, k| x.push((i, k.map(sorted))));
            each(b, &a, |i, k| y.push((i, k.map(sorted))));
            assert_eq!(x, y);
        }
    }

    #[test]
    fn pairs_of_a_line() {
        // Rook a1 alone on its rank and with pawn a3 and queen a8 on the file; the queen alone on rank 8 and the long diagonal.
        let v = all("a7+seen+two", &rec(&[(0, 3), (11, 5), (16, 0), (56, 12), (29, 13)], false));
        let (file, rank) = (8u64 << 32, 8u64 << 32 | 1 << 36);
        // As the side to move sees it: king d2, so nothing is mirrored.
        let want = [3 | 1 << 8 | file, 3 | 4 << 28 | file | 1 << 56, 1 << 8 | 4 << 28 | file, 3 | rank, 4 | rank];
        for w in &want {
            assert!(v[0].contains(w), "{w:x} not in {:x?}", v[0]);
        }
        assert_eq!(v[0].len(), v[1].len());
    }

    /// The drawn control keeps kind, length and men of each line, draws from the vocabulary with the frequencies given, and both sides see the same.
    #[test]
    fn drawn_control() {
        apart("lines::tests::draw_child");
    }
    #[test]
    #[ignore = "run by drawn_control"]
    fn draw_child() {
        if std::env::var("NNUE_LINES_CHILD").is_err() {
            return;
        }
        let mut rng = crate::Rng::new(21);
        let recs: Vec<Rec> = (0..20_000).map(|i| rec(&random(&mut rng), i % 2 == 1)).collect();
        let mut met: HashMap<u64, u64> = HashMap::new();
        let real = Spec::of("a7+seen");
        recs.iter().for_each(|r| each(real, r, |_, k| k.iter().for_each(|k| *met.entry(*k).or_default() += 1)));
        let (keys, counts): (Vec<u64>, Vec<u64>) = met.iter().map(|(k, c)| (*k, *c)).unzip();
        let _ = DRAWS.set(Some(Draws::new(&keys, &counts)));
        let (mut drawn, mut same, mut all_of) = (HashMap::<u64, u64>::new(), 0, 0);
        for r in &recs {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            each(real, r, |i, k| a.push((i, k)));
            each(Spec::of("a7+seen+draw"), r, |i, k| b.push((i, k)));
            assert_eq!(a.len(), b.len());
            for ((i, x), (j, y)) in a.iter().zip(&b) {
                assert!(i == j && (0..2).all(|p| men_of(x[p]) == men_of(y[p])), "{x:x?} {y:x?}");
                assert!(met.contains_key(&y[0]));
                *drawn.entry(y[0]).or_default() += 1;
                *drawn.entry(y[1]).or_default() += 1;
                same += (x == y) as usize;
                all_of += 1;
            }
        }
        assert!(same * 2 < all_of, "{same} of {all_of} unchanged");
        // The commonest patterns come as often as they did.
        let mut by: Vec<_> = met.iter().collect();
        by.sort_by_key(|x| std::cmp::Reverse(*x.1));
        for (k, c) in by.iter().take(40) {
            let d = drawn.get(*k).copied().unwrap_or(0) as f64;
            assert!((d - **c as f64).abs() < 6.0 * (**c as f64).sqrt() + 0.02 * **c as f64, "{k:x}: {c} became {d}");
        }
    }

    #[test]
    fn encoder_gradient() {
        let mut rng = crate::Rng::new(3);
        let k = 3;
        let mut w = vec![0f32; OUT + (E2 + 1) * 2 * k];
        w.iter_mut().for_each(|x| *x = rng.uniform(0.3));
        let mut e = Encoder { a: 0, k, w, free: vec![], m: [vec![], vec![]], v: [vec![], vec![]], step: 0 };
        let key = 3 | 1 << 8 | 4 << 28 | 8u64 << 32 | 1 << 36 | 5 << 40;
        let d = [0.3, -0.7, 0.2, 0.9, -0.1, 0.4];
        let loss = |e: &Encoder| {
            let (mut x1, mut x2, mut o) = ([0f32; E1], [0f32; E2], vec![0f32; 2 * k]);
            e.forward(key, &mut x1, &mut x2, &mut o);
            (o.iter().zip(&d).map(|(a, b)| (a * b) as f64).sum::<f64>(), x1, x2)
        };
        let (_, x1, x2) = loss(&e);
        let mut g = vec![0f32; e.w.len()];
        e.backward(key, &x1, &x2, &d, &mut g);
        let (f, n) = on(key);
        let some = (0..n).map(|i| f[i] as usize * E1 + 5).chain([IN * E1 + 9, W2 + 77, W2 + E1 * E2 + 4, OUT + 50, OUT + E2 * 2 * k + 1]).chain((0..40).map(|_| rng.below(g.len())));
        for i in some {
            let was = e.w[i];
            e.w[i] = was + 0.01;
            let up = loss(&e).0;
            e.w[i] = was - 0.01;
            let down = loss(&e).0;
            e.w[i] = was;
            let want = (up - down) / 0.02;
            assert!((want - g[i] as f64).abs() < 0.02 * want.abs().max(0.5), "{i}: {want} {}", g[i]);
        }
    }

    /// Options are process-wide, so these two run in processes of their own.
    fn apart(name: &str) {
        let o = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--ignored", "--test-threads", "1"])
            .env("NNUE_LINES_CHILD", "1")
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && log.contains("1 passed"), "{log}");
    }

    /// A batch with the encoder: its slopes and those of the free rows are those of the batch's loss, its step writes the rows that the new
    /// encoder gives, and every other weight moves as without it.
    #[test]
    fn encoder_in_a_batch() {
        apart("lines::tests::encoder_child");
    }
    #[test]
    #[ignore = "run by encoder_in_a_batch"]
    fn encoder_child() {
        use crate::{batch::BatchTrainer, AVec, Adam, KingLayout, Shape};
        if std::env::var("NNUE_LINES_CHILD").is_err() {
            return;
        }
        // A panic inside the pool would leave its other threads waiting.
        std::panic::set_hook(Box::new(|i| {
            eprintln!("{i}");
            std::process::exit(101);
        }));
        let (recs, mirror) = crate::tests::test_recs(96);
        let mut keys = std::collections::BTreeSet::new();
        recs.iter().for_each(|r| each(Spec::of("a7+seen"), r, |_, k| keys.extend(k)));
        // Half of them known, and some patterns that no position has.
        let mut keys: Vec<u64> = keys.into_iter().step_by(2).collect();
        let known = keys.len();
        keys.extend((1..20).map(|i| 3 << (4 * (i % 8)) | 8u64 << 32 | 1 << 36 | i << 8 & 0x700));
        keys.sort_unstable();
        keys.dedup();
        let f = std::env::temp_dir().join(format!("lines-enc-{}.voc", std::process::id()));
        std::fs::write(&f, keys.iter().flat_map(|k| k.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        take(|n| match n {
            "--lines" => Some("a7+seen".into()),
            "--lines-vocab" => Some(f.display().to_string()),
            "--lines-encoder" => Some("both".into()),
            "--lines-cols" => Some("5".into()),
            _ => None,
        });
        std::fs::remove_file(f).unwrap();
        rel::set(2, 32);
        crate::pairs::set(1);
        crate::pairs::set_cols(8);
        let kl = KingLayout::by_name("kb8m");
        let sh = Shape { h: 64, buckets: 8, kb: kl.kb(), hd: 2 };
        let (wd, ro, n) = (rel::width(64), sh.rel_off(), sh.len());
        let mut rng = crate::Rng::new(5);
        let mut p = crate::init_params(sh, &mut rng);
        p[sh.ft_b()..sh.out_w()].fill(0.2);
        p[ro..ro + rel::line_base() * wd].iter_mut().for_each(|x| *x = rng.uniform(0.05));
        let row = |r: usize| ro + (rel::line_base() + r) * wd;
        crate::batch::Pool::with(3, |pool| {
            // Row 0 is its own; the others come from an encoder with weights in all layers.
            start(pool, &mut p[ro..n], wd);
            p[row(0)..row(1)].iter_mut().enumerate().for_each(|(i, x)| *x = if (8..13).contains(&(i % 16)) { 0.01 } else { 0.0 });
            {
                let mut e = ENC.lock().unwrap();
                let e = e.as_mut().unwrap();
                assert_eq!((e.a, e.k, e.free.len()), (8, 5, keys.len() * 10));
                e.w[OUT..].iter_mut().for_each(|x| *x = rng.uniform(0.02));
                e.free.iter_mut().for_each(|x| *x = rng.uniform(0.01));
                e.write(pool, &mut p[ro..n], wd);
            }
            let count = recs.len() as f64;
            let zero = || Adam { m: AVec::zeros(n), v: AVec::zeros(n), step: 0 };
            let copy = |p: &[f32]| AVec::from(p.to_vec());
            let loss = |p: &[f32]| {
                let mut bt = BatchTrainer::new(sh, 32, true, 0, false);
                bt.batch(pool, p, &recs, &mirror, 0.5, kl) / count
            };
            // The same step without the encoder.
            let (mut plain, mut popt) = (copy(&p), zero());
            let mut bt = BatchTrainer::new(sh, 32, true, 0, false);
            bt.batch(pool, &plain, &recs, &mirror, 0.5, kl);
            let slopes = bt.gradient();
            bt.adam(pool, &mut plain, &mut popt, 1e-3, 0.0, 1.0 / recs.len() as f32);

            let (mut q, mut opt) = (copy(&p), zero());
            let mut bt = BatchTrainer::new(sh, 32, true, 0, false);
            bt.step(pool, &mut q, &mut opt, &recs, &mirror, 0.5, kl, 1e-3, 0.0);
            bt.export(&mut q, &mut opt);
            assert!(bt.gradient()[ro..].iter().all(|g| *g == 0.0), "slopes left over");
            // Everything but the encoder's rows as in the plain step, row 0 among it.
            assert!((0..row(1)).all(|i| q[i].to_bits() == plain[i].to_bits()), "another weight moved otherwise");
            let (mut e, moved) = {
                let e = ENC.lock().unwrap().take().unwrap();
                let moved = e.w.clone();
                (e, moved)
            };
            let mut want = copy(&q);
            want[row(1)..].fill(0.0);
            e.write(pool, &mut want[ro..n], wd);
            assert!((row(1)..n).all(|i| q[i] == want[i]), "rows are not those of the encoder");
            assert!((row(1)..n).any(|i| q[i] != p[i]));
            // Slopes: the first moment after one step is a tenth of them. Free rows: those of the batch itself.
            let free = |i: usize, j: usize| row(i + 1) + j / 5 * wd / 2 + 8 + j % 5;
            let mut some = 0;
            for i in 0..keys.len() {
                for j in 0..10 {
                    let g = slopes[free(i, j)] / recs.len() as f32;
                    assert!((e.m[1][i * 10 + j] * 10.0 - g).abs() <= 1e-6 * g.abs().max(1e-4), "{i} {j}");
                    some += (g != 0.0) as usize;
                }
            }
            assert!(some > known * 5, "{some} of {known} patterns' slopes");
            // The encoder's: finite differences of the loss of the whole batch, from before the step.
            let g: Vec<f32> = e.m[0].iter().map(|m| m * 10.0).collect();
            e.w.iter_mut().zip(&moved).zip(&g).for_each(|((w, m), g)| *w = m + if *g == 0.0 { 0.0 } else { 1e-3 * g.signum() * (g.abs() / (g.abs() + 1e-8)) });
            e.free.iter_mut().zip(&e.m[1]).for_each(|(w, m)| *w += if *m == 0.0 { 0.0 } else { 1e-3 * m.signum() * (m.abs() * 10.0 / (m.abs() * 10.0 + 1e-8)) });
            let mut back = copy(&p);
            e.write(pool, &mut back[ro..n], wd);
            assert!((ro..n).all(|i| (back[i] - p[i]).abs() < 1e-4), "not back at the start");
            let mut checked = 0;
            for (from, to) in [(0, W2), (W2, OUT), (OUT, g.len())] {
                let mut at: Vec<usize> = (from..to).collect();
                at.sort_by(|a, b| g[*b].abs().total_cmp(&g[*a].abs()));
                for &i in &at[..8] {
                    let was = e.w[i];
                    let mut of = |by: f32| {
                        e.w[i] = was + by;
                        e.write(pool, &mut back[ro..n], wd);
                        loss(&back)
                    };
                    let num = (of(4e-3) - of(-4e-3)) / 8e-3;
                    e.w[i] = was;
                    assert!((num - g[i] as f64).abs() < 0.06 * num.abs() + 2e-6, "weight {i}: {num} against {}", g[i]);
                    checked += (num.abs() > 1e-5) as usize;
                }
            }
            assert!(checked >= 20, "only {checked} slopes large enough to say anything");
        });
    }

    /// `--rel-drop`: exactly the relations of sliders, of the others, or all go; the rows behind them stay as they are.
    #[test]
    fn dropped_relations() {
        apart("lines::tests::drop_child");
    }
    #[test]
    #[ignore = "run by dropped_relations"]
    fn drop_child() {
        if std::env::var("NNUE_LINES_CHILD").is_err() {
            return;
        }
        // A panic inside the pool would leave its other threads waiting.
        std::panic::set_hook(Box::new(|i| {
            eprintln!("{i}");
            std::process::exit(101);
        }));
        rel::set(2, 32);
        crate::pairs::set(1);
        crate::pairs::set_cols(8);
        // Rows of sliders, from the numbering itself.
        let mut slides = std::collections::HashSet::new();
        for (ca, ka) in [(0, 2), (0, 3), (0, 4), (1, 2), (1, 3), (1, 4)] {
            for a in 0..64 {
                for v in (0..64).filter(|&v| crate::attacks::attacks(ka, a, 0) >> v & 1 == 1) {
                    (0..10).for_each(|x| { slides.insert(rel::index(true, ca, ka, a, x / 5, x % 5, v) as u32); });
                }
            }
        }
        let mut rng = crate::Rng::new(9);
        let mut recs: Vec<Rec> = (0..500).map(|i| rec(&random(&mut rng), i % 2 == 1)).collect();
        // No pawns on the last ranks, which have no rows.
        recs.retain(|r| { let b = crate::attacks::boards(r); (b[0][0] | b[1][0]) & 0xFF00_0000_0000_00FF == 0 });
        recs.extend(crate::tests::test_recs(30).0);
        let lists = || -> Vec<(Vec<Vec<u32>>, Vec<Vec<u32>>)> {
            recs.iter().map(|r| {
                let mut x = rel::Rels::NONE;
                rel::fill(&crate::decode(r, 0.5, 8, false, crate::KingLayout::by_name("kb8m")), &mut x);
                ((0..2).map(|p| x.f[p][..x.tri].to_vec()).collect(), (0..2).map(|p| x.f[p][x.cut..x.n].to_vec()).collect())
            }).collect()
        };
        let full = lists();
        let sliding = |f: &u32| slides.contains(f);
        assert!(full.iter().any(|x| x.0[0].iter().any(sliding)) && full.iter().any(|x| x.0[0].iter().any(|f| !sliding(f))) && full.iter().any(|x| !x.1[0].is_empty()));
        for what in ["sliders", "leapers", "all"] {
            rel::set_drop(what);
            for (got, was) in lists().iter().zip(&full) {
                for p in 0..2 {
                    let want: Vec<u32> = was.0[p].iter().copied().filter(|f| match what { "sliders" => !sliding(f), "leapers" => sliding(f), _ => false }).collect();
                    assert_eq!(got.0[p], want, "{what}");
                    assert_eq!(got.1[p], was.1[p], "{what}: rows behind");
                }
            }
        }
    }
}
