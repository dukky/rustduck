//! A hierarchy over the board (`--tree GEOMETRY`, docs/table-tree-study-2027-01-02.md): the information ceiling of
//! docs/table-tree-2027-01-01.md, real-valued and generous, as a path beside the net. For each side, with the men as it sees them
//! (`hot::seen`, its king on files a-d), the 64 squares are cut into 16 leaves of four; every node has a code of C numbers in [-1, 1].
//!     glu(u) = clip(u[..C]) * clip01(1/2 + u[C..]),   u of 2C numbers: a learned product of two sums
//!     leaf:  e = glu(b + sum of the rows of its men),  code = glu(b' + L e)
//!     merge: code = glu(b + A (left child's code) + B (right child's code))
//! Every place has numbers of its own, so a code may mean something else at every node; both sides use the same numbers.
//! Codes of ALL nodes go into the net, `--tree-into both|head|cols`:
//!     head: times a matrix U of the output bucket and the side, added to the 16 sums of the head's first layer, like `dynamic.rs`;
//!     cols: times a matrix V, added to the side's own free columns (fed by no relation; `--tree-cols` of each half, default 64)
//!           before they are clipped and multiplied in pairs.
//! Both are sums over nodes, so an engine could carry them along: a changed node replaces its share.
//! Geometries: `tiles`: 2x2, then 2x4, 4x4, 4x8, the board. `lines`: two such trees, one from halves of ranks over whole ranks to pairs
//! of ranks and so on, one the same with files. `rand`, `rand2`, ...: as `tiles`, over squares dealt out at random (the same in every run).
//! `twins`: two such random trees, the control of `lines`. `lanes`: one node that sees all squares, its rows and glu only: ordinary columns and their product.
//! `--tree-attacks end|both|apart` (with `--rel full`): a leaf's first sum also gets a row for every relation of the net (`rel.rs`: who attacks or
//! defends whom, kinds and squares) that ends on one of its squares, `both`: and another for every one that starts there. Rows start at zero.
//! `apart`, the control of `both`: the second row goes to another leaf, five further on, so that what attacks a man and what he attacks never meet.
//! `--tree-levels N`: merges up to N only (default 4; 0: the leaves alone, a flat bag of codes). `--tree-width C` (default 16).
//! `--tree-rate R`: step of everything in the tree times the net's; U and V learn at the net's.
//!
//! `--tree2 GEOMETRY` with `--tree2-width`, `-levels`, `-into`, `-cols`, `-rate`: a second one beside the first, each as it would be alone.
//!
//! Start: all random (codes near 0.25 at every level, what goes into the net small), so that every part has a slope from the first batch.
//! Nothing is rounded: `<net>.tree` holds the 32-bit numbers, and `value` (validation, `eval`) computes what training did.
//! How it trains: `begin` computes for the batch what goes into the net, `finish` computes the codes again, a few samples at a time, and
//! goes back through them; so no codes are stored. Work is cut in a fixed number of parts: the same bits with any number of threads.

use super::allpairs::P;
use super::batch::{par_units, Pool};
use super::dynamic::{rms, Table, SEED};
use super::{attacks, rel, Rec, Rng, Sample, H1};
use std::cell::UnsafeCell;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

const MEN: usize = 768;
const BUCKETS: usize = 8;
const PARTS: usize = 8;
/// Samples computed at once.
const SOME: usize = 16;

/// The nodes: leaves first, tree by tree, then merges, children before parents.
struct Geo {
    /// For each tree the leaf of every square.
    leaf: Vec<[usize; 64]>,
    leaves: usize,
    /// Children of the merges; node = `leaves` + index.
    kids: Vec<[usize; 2]>,
    /// Level of every node (0 = leaf).
    level: Vec<usize>,
}
impl Geo {
    fn nodes(&self) -> usize {
        self.leaves + self.kids.len()
    }
    fn new(name: &str, levels: usize) -> Geo {
        if name == "lanes" {
            return Geo { leaf: vec![[0; 64]], leaves: 1, kids: vec![], level: vec![0] };
        }
        // Leaves numbered so that 2i and 2i + 1 merge, at every level.
        let each = |f: &dyn Fn(usize, usize) -> usize| std::array::from_fn::<usize, 64, _>(|s| f(s % 8, s / 8));
        let tile = |f: usize, r: usize| (f >> 1 & 1) | (r >> 1 & 1) << 1 | (f >> 2) << 2 | (r >> 2) << 3;
        let leaf = match name {
            "tiles" => vec![each(&tile)],
            "lines" => vec![each(&|f, r| r << 1 | f >> 2), each(&|f, r| 16 + (f << 1 | r >> 2))],
            _ => {
                let deal = |n: u64, first: usize| {
                    let mut s: Vec<usize> = (0..64).collect();
                    super::shuffle(&mut s, &mut Rng::new(0x7EEE_0000 + n));
                    each(&|f, r| first + s[r * 8 + f] / 4)
                };
                match name {
                    "twins" => vec![deal(1, 0), deal(2, 16)],
                    _ => vec![deal(name.strip_prefix("rand").and_then(|n| if n.is_empty() { Some(1) } else { n.parse().ok() }).expect("--tree tiles|lines|rand|randN|twins|lanes"), 0)],
                }
            }
        };
        let trees = leaf.len();
        let (mut kids, mut level) = (vec![], vec![0; 16 * trees]);
        let mut row: Vec<Vec<usize>> = (0..trees).map(|t| (16 * t..16 * t + 16).collect()).collect();
        for l in 1..=levels {
            for row in &mut row {
                *row = row.chunks_exact(2).map(|c| {
                    kids.push([c[0], c[1]]);
                    level.push(l);
                    level.len() - 1
                }).collect();
            }
        }
        Geo { leaf, leaves: 16 * trees, kids, level }
    }
}

mod expert;
struct Opt {
    expert: Option<expert::Readout>,
    geo: Geo,
    c: usize,
    /// Leaves have a layer of their own (all but `lanes`).
    deep: bool,
    head: bool,
    /// Free columns of each half, and the first of them.
    cols: usize,
    at: usize,
    rate: f32,
    /// Ends of a relation that bring it to a leaf: 0, 1 (the man attacked or defended) or 2.
    ends: usize,
    /// The leaf of the start is moved by five.
    apart: bool,
}
static OPT: OnceLock<Vec<Opt>> = OnceLock::new();
fn opts() -> &'static [Opt] {
    OPT.get().expect("--tree")
}
#[inline(always)]
pub fn on() -> bool {
    OPT.get().is_some()
}
/// Takes the switches out of the command line. `free`: first column of a half that relations do not feed.
pub fn take(rest: &mut Vec<String>, free: usize) {
    let all: Vec<Option<Opt>> = ["--tree", "--tree2"].iter().map(|n| one(n, rest, free)).collect();
    assert!(all[0].is_some() || all[1].is_none(), "--tree2 goes with --tree");
    if all[0].is_some() {
        let _ = OPT.set(all.into_iter().flatten().collect());
    }
}
fn one(tree: &str, rest: &mut Vec<String>, free: usize) -> Option<Opt> {
    let mut val = |name: &str| rest.iter().position(|a| *a == format!("{tree}{name}")).map(|i| rest.drain(i..i + 2).nth(1).unwrap());
    let (name, into) = (val(""), val("-into"));
    let ends = val("-attacks").map(|v| 1 + ["end", "both", "apart"].iter().position(|m| *m == v).expect("--tree-attacks end|both|apart"));
    let apart = ends == Some(3);
    assert!(!apart || name.as_deref() != Some("lanes"), "one leaf cannot be kept apart");
    assert!(ends.is_none() || rel::mode() == 2, "{tree}-attacks needs --rel full");
    let rate = val("-rate").map(|v| v.parse::<f32>().expect("--tree-rate"));
    let [c, levels, cols] = ["-width", "-levels", "-cols"].map(|n| val(n).map(|v| v.parse::<usize>().expect(n)));
    let Some(name) = name else {
        assert!(into.is_none() && ends.is_none() && rate.is_none() && c.is_none() && levels.is_none() && cols.is_none(), "the other {tree} switches go with {tree} GEOMETRY");
        return None;
    };
    let (c, levels, cols) = (c.unwrap_or(16), levels.unwrap_or(4), cols.unwrap_or(64));
    assert!(c > 0 && c % 4 == 0 && levels <= 4 && cols > 0 && cols % 4 == 0, "{tree}-width and -cols: multiples of 4; -levels 0..4");
    let (head, cols) = match into.as_deref().unwrap_or("both") {
        "both" => (true, cols),
        "head" => (true, 0),
        "cols" => (false, cols),
        _ => panic!("{tree}-into both|head|cols"),
    };
    let expert = expert::Readout::parse(&name);
    if expert.is_some() {
        assert!(head && cols == 0 && ends.is_none() && c == 16);
    }
    let name = if expert.is_some() { "lanes".to_owned() } else { name };
    Some(Opt { expert, geo: Geo::new(&name, levels), c, deep: name != "lanes", head, cols, at: free, rate: rate.unwrap_or(1.0), ends: ends.unwrap_or(0).min(2), apart })
}

// ---------------------------------------------------------------- weights

/// Tables of `State::t`, and what they are: rows of 2C for every man (by tree); the leaves' b; the matrices, by column: the leaves' L, then A, B
/// of every merge; the nodes' b; U by bucket, side, node, code; V by node, code;
/// rows of 2C for every relation (by tree, then end).
const ROWS: usize = 0;
const LEAF: usize = 1;
const MATS: usize = 2;
const BIAS: usize = 3;
const INTO: usize = 4;
const COLS: usize = 5;
const ATT: usize = 6;
const N: usize = 7;
const NAMES: [&str; N] = ["men", "leaf b", "matrices", "b", "U", "V", "attacks"];

/// Rows and width of every table.
fn shape(o: &Opt) -> [(usize, usize); N] {
    if o.expert.is_some() { return expert::shape(); }
    let (c, g, n) = (o.c, &o.geo, o.geo.nodes());
    let (layers, mats) = if o.deep { (n, g.leaves + 2 * g.kids.len()) } else { (0, 0) };
    [(MEN * g.leaf.len(), 2 * c), (g.leaves, 2 * c), (mats * c, 2 * c), (layers, 2 * c), (if o.head { BUCKETS * 2 * n * c } else { 0 }, H1), (if o.cols > 0 { n * c } else { 0 }, (2 * o.cols).max(1)), (rel::FULL * g.leaf.len() * o.ends, 2 * c)]
}

struct State {
    t: [Table; N],
    n: usize,
    some: Vec<Rec>,
    steps: u32,
    size: [f64; N],
    men: Vec<[[u16; 32]; 2]>,
    nm: Vec<u8>,
    /// With `--tree-attacks`: both sides' relations.
    rel: Vec<[[u32; rel::MOST]; 2]>,
    nr: Vec<u8>,
    /// Of every sample: what goes into the head, and into each side's free columns; the slopes of both.
    z: Vec<f32>,
    f: Vec<f32>,
    dz: Vec<f32>,
    df: Vec<f32>,
}
struct Cell(UnsafeCell<Option<Vec<State>>>);
// SAFETY: see `state`.
unsafe impl Sync for Cell {}
static STATE: Cell = Cell(UnsafeCell::new(None));
/// What the workers of the net's own pass may touch between `begin` and `finish` (as in `dynamic.rs`).
#[derive(Clone, Copy)]
struct View {
    nm: *const u8,
    z: *const f32,
    f: *const f32,
    dz: *mut f32,
    df: *mut f32,
}
struct ViewCell(UnsafeCell<[Option<View>; 2]>);
// SAFETY: written by `begin` alone, read by the workers after it.
unsafe impl Sync for ViewCell {}
static VIEW: ViewCell = ViewCell(UnsafeCell::new([None; 2]));
/// SAFETY: between `begin` and `finish`.
unsafe fn view(k: usize) -> View {
    (*VIEW.0.get())[k].expect("begin")
}
/// SAFETY of all uses: one trainer a process; `begin`, `finish`, `export` and `load` are called by its main thread, never at once.
#[allow(clippy::mut_from_ref)]
unsafe fn state() -> &'static mut [State] {
    (*STATE.0.get()).get_or_insert_with(|| opts().iter().map(|o| {
        // A stream of its own, which depends on the run's `--seed`; the same for both, so that each starts as it would alone.
        let mut rng = Rng::new(0x7EEE_0101 ^ SEED.load(std::sync::atomic::Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let s = shape(o);
        let side = (o.geo.nodes() * o.c) as f32;
        // Sums u near 0.5: of about two men a leaf (thirty for `lanes`); of C codes near 0.25, of 2C near 0.3.
        let (men, mat) = (if o.deep { 0.6 } else { 0.15 }, 0.5 * 3f32.sqrt() / (0.25 * (o.c as f32).sqrt()));
        // Into the head near 0.06 in all, into a column near 0.04.
        let size = [men, 0.3, mat, 0.3, 0.06 * 3f32.sqrt() / (0.25 * (2.0 * side).sqrt()), 0.04 * 3f32.sqrt() / (0.25 * side.sqrt()), 0.0];
        let mut t: [Table; N] = std::array::from_fn(|i| Table::new(s[i].0, s[i].1, 8.0).random(&mut rng, size[i]));
        if o.expert.is_none() { t[MATS].w.iter_mut().skip(o.geo.leaves * 2 * o.c * o.c).for_each(|x| *x *= 0.25 / 0.3 / 2f32.sqrt()); }
        State { t, n: 0, some: vec![], steps: 0, size: [0.0; N], men: vec![], nm: vec![], rel: vec![], nr: vec![], z: vec![], f: vec![], dz: vec![], df: vec![] }
    }).collect())
}

// ---------------------------------------------------------------- arithmetic

#[inline(always)]
fn fma(a: f32, b: f32, c: f32) -> f32 {
    if cfg!(any(target_arch = "aarch64", target_feature = "fma")) { a.mul_add(b, c) } else { a * b + c }
}
#[inline(always)]
fn clip(x: f32) -> f32 {
    x.clamp(-1.0, 1.0)
}
/// y += M x, M by columns as long as y (a multiple of 8).
fn mul(m: &[f32], x: &[f32], y: &mut [f32]) {
    #[inline(always)]
    fn block<const B: usize>(m: &[f32], x: &[f32], y: &mut [f32], n: usize, i: usize) {
        let mut a: [f32; B] = y[i..i + B].try_into().unwrap();
        for (x, m) in x.iter().zip(m.chunks_exact(n)) {
            let m: &[f32; B] = m[i..i + B].try_into().unwrap();
            for k in 0..B {
                a[k] = fma(m[k], *x, a[k]);
            }
        }
        y[i..i + B].copy_from_slice(&a);
    }
    let (n, mut i) = (y.len(), 0);
    assert!(n % 8 == 0 && m.len() == n * x.len());
    while i < n {
        match n - i {
            64.. => { block::<64>(m, x, y, n, i); i += 64 }
            32.. => { block::<32>(m, x, y, n, i); i += 32 }
            16.. => { block::<16>(m, x, y, n, i); i += 16 }
            _ => { block::<8>(m, x, y, n, i); i += 8 }
        }
    }
}
/// x += M' d.
fn mul_t(m: &[f32], d: &[f32], x: &mut [f32]) {
    #[inline(always)]
    fn by<const B: usize>(m: &[f32], d: &[f32], x: &mut [f32]) {
        for (x, m) in x.iter_mut().zip(m.chunks_exact(d.len())) {
            let mut s = [0.0f32; B];
            for (m, d) in m.chunks_exact(B).zip(d.chunks_exact(B)) {
                let (m, d): (&[f32; B], &[f32; B]) = (m.try_into().unwrap(), d.try_into().unwrap());
                for k in 0..B {
                    s[k] = fma(m[k], d[k], s[k]);
                }
            }
            let mut w = B / 2;
            while w > 0 {
                for k in 0..w {
                    s[k] += s[k + w];
                }
                w /= 2;
            }
            *x += s[0];
        }
    }
    let n = d.len();
    assert!(n % 8 == 0 && m.len() == n * x.len());
    if n % 32 == 0 { by::<32>(m, d, x) } else if n % 16 == 0 { by::<16>(m, d, x) } else { by::<8>(m, d, x) }
}
/// The slope of M over several samples: g += sum of d x', `d` and `x` sample by sample, x of `c` numbers.
fn outer(g: &mut [f32], d: &[f32], x: &[f32], c: usize) {
    let n = g.len() / c;
    assert!(d.len() / n == x.len() / c);
    // All samples while a piece of a row stays in registers.
    #[inline(always)]
    fn piece<const B: usize>(g: &mut [f32], d: &[f32], x: &[f32], n: usize, c: usize, j: usize, i: usize) {
        let mut a: [f32; B] = g[i..i + B].try_into().unwrap();
        for (d, x) in d.chunks_exact(n).zip(x.chunks_exact(c)) {
            let (d, x): (&[f32; B], f32) = (d[i..i + B].try_into().unwrap(), x[j]);
            for k in 0..B {
                a[k] = fma(d[k], x, a[k]);
            }
        }
        g[i..i + B].copy_from_slice(&a);
    }
    assert!(n % 8 == 0);
    for (j, g) in g.chunks_exact_mut(n).enumerate() {
        let mut i = 0;
        while i < n {
            match n - i {
                32.. => { piece::<32>(g, d, x, n, c, j, i); i += 32 }
                16.. => { piece::<16>(g, d, x, n, c, j, i); i += 16 }
                _ => { piece::<8>(g, d, x, n, c, j, i); i += 8 }
            }
        }
    }
}
/// Codes from sums, sample by sample.
fn glu(u: &[f32], c: &mut [f32], w: usize) {
    for (u, c) in u.chunks_exact(2 * w).zip(c.chunks_exact_mut(w)) {
        let (a, g) = u.split_at(w);
        for ((c, a), g) in c.iter_mut().zip(a).zip(g) {
            *c = clip(*a) * (0.5 + *g).clamp(0.0, 1.0);
        }
    }
}
/// The slopes of the sums from those of the codes.
fn glu_back(u: &[f32], dc: &[f32], du: &mut [f32], w: usize) {
    for ((u, dc), du) in u.chunks_exact(2 * w).zip(dc.chunks_exact(w)).zip(du.chunks_exact_mut(2 * w)) {
        let ((a, g), (da, dg)) = (u.split_at(w), du.split_at_mut(w));
        for i in 0..w {
            let h = (0.5 + g[i]).clamp(0.0, 1.0);
            da[i] = if a[i].abs() < 1.0 { dc[i] * h } else { 0.0 };
            dg[i] = if h > 0.0 && h < 1.0 { dc[i] * clip(a[i]) } else { 0.0 };
        }
    }
}
fn part(n: usize, k: usize) -> usize {
    n * k / PARTS
}

/// The men of both sides (as `hot::seen`: colour, kind, square), and how many.
fn men(r: &Rec, out: &mut [[u16; 32]; 2]) -> usize {
    let mut n = 0;
    for (p, out) in out.iter_mut().enumerate() {
        n = 0;
        for (c, kinds) in super::hot::seen(r, p).iter().enumerate() {
            for (k, &b) in kinds.iter().enumerate() {
                let mut b = b;
                while b != 0 && n < 32 {
                    out[n] = (c * 384 + k * 64 + b.trailing_zeros() as usize) as u16;
                    b &= b - 1;
                    n += 1;
                }
            }
        }
    }
    n
}

/// The relations of both sides, `rel::relations` with each side's own king on files a-d; how many.
fn relations(r: &Rec, x: &mut rel::Rels, out: &mut [[u32; rel::MOST]; 2]) -> usize {
    let kings = attacks::boards(r).map(|b| b[5]);
    let stm = (r[27] == 1) as usize;
    let kflip = [kings[stm], kings[1 - stm]].map(|k| if k & 0xF0F0_F0F0_F0F0_F0F0 != 0 { 7 } else { 0 });
    (x.n, x.tri) = (0, 0);
    rel::relations(&Sample { rec: *r, kflip, ..Sample::BLANK }, x);
    (0..2).for_each(|p| out[p][..x.tri].copy_from_slice(&x.f[p][..x.tri]));
    x.tri
}
/// Of every relation row the square where it ends, and where it starts.
fn squares() -> &'static [[u8; 2]] {
    static S: OnceLock<Vec<[u8; 2]>> = OnceLock::new();
    S.get_or_init(|| {
        let mut s = vec![[0; 2]; rel::FULL];
        for (c, k, a) in (0..2).flat_map(|c| (0..6).flat_map(move |k| (0..64).map(move |a| (c, k, a)))) {
            let to = if k == 0 { attacks::pawn_attacks(1 << a, c == 1) } else { attacks::attacks(k, a, 0) };
            for v in (0..64).filter(|v| to >> v & 1 == 1) {
                (0..10).for_each(|x| s[rel::index(true, c, k, a, x / 5, x % 5, v)] = [v as u8, a as u8]);
            }
        }
        s
    })
}
/// What is known of some samples.
#[derive(Clone, Copy)]
struct Facts<'a> {
    men: &'a [[[u16; 32]; 2]],
    nm: &'a [u8],
    rel: &'a [[[u32; rel::MOST]; 2]],
    nr: &'a [u8],
}
impl Facts<'_> {
    /// `f(table, row, leaf, sample and side)` for every row that goes into a leaf.
    #[inline(always)]
    fn each(&self, o: &Opt, mut f: impl FnMut(usize, usize, usize, usize)) {
        for (i, (men, &n)) in self.men.iter().zip(self.nm).enumerate() {
            for (p, men) in men.iter().enumerate() {
                for &m in &men[..n as usize] {
                    for (tree, leaf) in o.geo.leaf.iter().enumerate() {
                        f(ROWS, tree * MEN + m as usize, leaf[m as usize % 64], 2 * i + p);
                    }
                }
            }
        }
        if o.ends == 0 {
            return;
        }
        let at = squares();
        for (i, (rel, &n)) in self.rel.iter().zip(self.nr).enumerate() {
            for (p, rel) in rel.iter().enumerate() {
                for &x in &rel[..n as usize] {
                    for (tree, leaf) in o.geo.leaf.iter().enumerate() {
                        for e in 0..o.ends {
                            let mut v = leaf[at[x as usize][e] as usize];
                            if o.apart && e == 1 {
                                v = v / 16 * 16 + (v + 5) % 16;
                            }
                            f(ATT, (tree * o.ends + e) * rel::FULL + x as usize, v, 2 * i + p);
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- forward and back, a few samples at a time

/// By node, then sample and side: sums and codes of the leaves' first step (u0, e), sums and codes of every node; slopes.
#[derive(Default)]
struct Scratch {
    u0: Vec<f32>,
    e: Vec<f32>,
    u: Vec<f32>,
    c: Vec<f32>,
    dc: Vec<f32>,
    de: Vec<f32>,
    du: Vec<f32>,
}
/// The codes of the samples' both sides, `s.c`.
fn codes(o: &Opt, t: &[&[f32]; N], x: Facts, s: &mut Scratch) {
    if let Some(r) = o.expert { return expert::forward(r, t, x, s); }
    let (g, c) = (&o.geo, o.c);
    let (q, w) = (2 * x.men.len(), 2 * c);
    s.u0.resize(g.leaves * q * w, 0.0);
    s.e.resize(g.leaves * q * c, 0.0);
    s.u.resize(g.nodes() * q * w, 0.0);
    s.c.resize(g.nodes() * q * c, 0.0);
    for (u, b) in s.u0.chunks_exact_mut(q * w).zip(t[LEAF].chunks_exact(w)) {
        u.chunks_exact_mut(w).for_each(|u| u.copy_from_slice(b));
    }
    x.each(o, |tab, row, leaf, u| {
        let at = (leaf * q + u) * w;
        s.u0[at..at + w].iter_mut().zip(&t[tab][row * w..]).for_each(|(u, r)| *u += *r);
    });
    if !o.deep {
        return glu(&s.u0, &mut s.c, c);
    }
    glu(&s.u0, &mut s.e, c);
    let mat = |k: usize| &t[MATS][k * c * w..(k + 1) * c * w];
    for v in 0..g.nodes() {
        let (low, c_v) = s.c.split_at_mut(v * q * c);
        let u = &mut s.u[v * q * w..(v + 1) * q * w];
        u.chunks_exact_mut(w).for_each(|u| u.copy_from_slice(&t[BIAS][v * w..(v + 1) * w]));
        let mut add = |k: usize, x: &[f32]| u.chunks_exact_mut(w).zip(x.chunks_exact(c)).for_each(|(u, x)| mul(mat(k), x, u));
        if v < g.leaves {
            add(v, &s.e[v * q * c..(v + 1) * q * c]);
        } else {
            let m = v - g.leaves;
            for (h, &kid) in g.kids[m].iter().enumerate() {
                add(g.leaves + 2 * m + h, &low[kid * q * c..(kid + 1) * q * c]);
            }
        }
        glu(u, &mut c_v[..q * c], c);
    }
}
/// The part of U or V that node `v` uses.
fn into<'a>(o: &Opt, t: &'a [f32], b: usize, p: usize, v: usize) -> &'a [f32] {
    let n = o.c * H1;
    &t[((b * 2 + p) * o.geo.nodes() + v) * n..][..n]
}
fn onto<'a>(o: &Opt, t: &'a [f32], v: usize) -> &'a [f32] {
    let n = o.c * 2 * o.cols;
    &t[v * n..][..n]
}
fn bucket(nm: u8) -> usize {
    super::out_bucket(nm as usize, BUCKETS)
}
/// After `codes`: what nodes of the levels in `from` send into the net, added to z and f.
fn send(o: &Opt, t: &[&[f32]; N], nm: &[u8], s: &Scratch, from: std::ops::Range<usize>, z: &mut [f32], f: &mut [f32]) {
    let (c, q) = (o.c, 2 * nm.len());
    for (v, code) in s.c.chunks_exact(q * c).enumerate().filter(|v| from.contains(&o.geo.level[v.0])) {
        for (i, code) in code.chunks_exact(c).enumerate() {
            if o.head {
                mul(into(o, t[INTO], bucket(nm[i / 2]), i % 2, v), code, &mut z[i / 2 * H1..][..H1]);
            }
            if o.cols > 0 {
                mul(onto(o, t[COLS], v), code, &mut f[i * 2 * o.cols..][..2 * o.cols]);
            }
        }
    }
}
/// After `codes`: adds the slopes of all tables to `g`.
#[allow(clippy::too_many_arguments)]
fn back(o: &Opt, t: &[&[f32]; N], x: Facts, dz: &[f32], df: &[f32], s: &mut Scratch, g: &mut [Vec<f32>; N]) {
    let (geo, c) = (&o.geo, o.c);
    let (q, w, nodes, cols, nm) = (2 * x.men.len(), 2 * c, geo.nodes(), 2 * o.cols, x.nm);
    s.dc.clear();
    s.dc.resize(nodes * q * c, 0.0);
    s.de.clear();
    s.de.resize(geo.leaves * q * c, 0.0);
    s.du.resize(q * w, 0.0);
    for v in 0..nodes {
        let (code, dc) = (&s.c[v * q * c..(v + 1) * q * c], &mut s.dc[v * q * c..(v + 1) * q * c]);
        if o.cols > 0 {
            dc.chunks_exact_mut(c).zip(df.chunks_exact(cols)).for_each(|(dc, df)| mul_t(onto(o, t[COLS], v), df, dc));
            outer(&mut g[COLS][v * c * cols..(v + 1) * c * cols], df, code, c);
        }
        if o.head {
            for (i, (code, dc)) in code.chunks_exact(c).zip(dc.chunks_exact_mut(c)).enumerate() {
                let (b, d) = (bucket(nm[i / 2]), &dz[i / 2 * H1..][..H1]);
                mul_t(into(o, t[INTO], b, i % 2, v), d, dc);
                outer(&mut g[INTO][((b * 2 + i % 2) * nodes + v) * c * H1..][..c * H1], d, code, c);
            }
        }
    }
    if let Some(r) = o.expert { return expert::backward(r, t, x, s, g); }
    if o.deep {
        for v in (0..nodes).rev() {
            let (low, dc) = s.dc.split_at_mut(v * q * c);
            glu_back(&s.u[v * q * w..(v + 1) * q * w], &dc[..q * c], &mut s.du, c);
            for du in s.du.chunks_exact(w) {
                g[BIAS][v * w..].iter_mut().zip(du).for_each(|(g, d)| *g += *d);
            }
            let mut layer = |k: usize, x: &[f32], dx: &mut [f32]| {
                let at = k * c * w..(k + 1) * c * w;
                outer(&mut g[MATS][at.clone()], &s.du, x, c);
                dx.chunks_exact_mut(c).zip(s.du.chunks_exact(w)).for_each(|(dx, du)| mul_t(&t[MATS][at.clone()], du, dx));
            };
            if v < geo.leaves {
                let at = v * q * c..(v + 1) * q * c;
                layer(v, &s.e[at.clone()], &mut s.de[at]);
            } else {
                let m = v - geo.leaves;
                for (h, &kid) in geo.kids[m].iter().enumerate() {
                    let at = kid * q * c..(kid + 1) * q * c;
                    layer(geo.leaves + 2 * m + h, &s.c[at.clone()], &mut low[at]);
                }
            }
        }
    }
    // The leaves' first step: its slopes in the place of `u0`'s sums of the men.
    let de = if o.deep { &s.de } else { &s.dc };
    let mut du0 = vec![0.0; geo.leaves * q * w];
    glu_back(&s.u0, de, &mut du0, c);
    for (v, d) in du0.chunks_exact(q * w).enumerate() {
        for d in d.chunks_exact(w) {
            g[LEAF][v * w..].iter_mut().zip(d).for_each(|(g, d)| *g += *d);
        }
    }
    x.each(o, |tab, row, leaf, u| {
        let at = (leaf * q + u) * w;
        g[tab][row * w..].iter_mut().zip(&du0[at..at + w]).for_each(|(g, d)| *g += *d);
    });
}
/// The samples of part `k`, a few at a time.
fn blocks(n: usize, k: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    let end = part(n, k + 1);
    (part(n, k)..end).step_by(SOME).map(move |a| a..(a + SOME).min(end))
}

/// What goes into the net, for the whole batch.
pub fn begin(pool: &Pool, recs: &[Rec]) {
    // SAFETY: see `state`.
    for (k, (o, st)) in opts().iter().zip(unsafe { state() }).enumerate() {
        let v = begin_one(pool, recs, o, st);
        // SAFETY: no worker runs.
        unsafe { (*VIEW.0.get())[k] = Some(v) };
    }
}
fn begin_one(pool: &Pool, recs: &[Rec], o: &Opt, st: &mut State) -> View {
    let n = recs.len();
    let cols = 4 * o.cols;
    st.n = n;
    st.some = recs[..n.min(1024)].to_vec();
    st.men.resize(n, [[0; 32]; 2]);
    st.nm.resize(n, 0);
    let m = if o.ends > 0 { n } else { 0 };
    st.rel.resize(m, [[0; rel::MOST]; 2]);
    st.nr.resize(m, 0);
    for (v, w) in [(&mut st.z, H1), (&mut st.dz, H1), (&mut st.f, cols), (&mut st.df, cols)] {
        v.clear();
        v.resize(n * w, 0.0);
    }
    let (rp, rn) = (P(st.rel.as_mut_ptr()), P(st.nr.as_mut_ptr()));
    let (mp, np, zp, fp) = (P(st.men.as_mut_ptr()), P(st.nm.as_mut_ptr()), P(st.z.as_mut_ptr()), P(st.f.as_mut_ptr()));
    let t = std::array::from_fn(|i| &st.t[i].w[..]);
    par_units(pool, PARTS, &|k| {
        let (mut s, mut rels) = (Scratch::default(), Box::new(rel::Rels::NONE));
        for at in blocks(n, k) {
            let (a, m) = (at.start, at.len());
            let r = if o.ends > 0 { m } else { 0 };
            // SAFETY: each sample once.
            let (rl, nr) = unsafe { (rp.s(a * (r > 0) as usize, r), rn.s(a * (r > 0) as usize, r)) };
            (0..r).for_each(|i| nr[i] = relations(&recs[a + i], &mut rels, &mut rl[i]) as u8);
            // SAFETY: each sample once.
            let (men_, nm, z, f) = unsafe { (mp.s(a, m), np.s(a, m), zp.s(a * H1, m * H1), fp.s(a * cols, m * cols)) };
            for i in 0..m {
                nm[i] = men(&recs[a + i], &mut men_[i]) as u8;
            }
            codes(o, &t, Facts { men: men_, nm, rel: rl, nr }, &mut s);
            send(o, &t, nm, &s, 0..9, z, f);
        }
    });
    View { nm: st.nm.as_ptr(), z: st.z.as_ptr(), f: st.f.as_ptr(), dz: st.dz.as_mut_ptr(), df: st.df.as_mut_ptr() }
}
/// Adds a side's share `f` to its free columns.
#[inline]
fn spread(o: &Opt, f: &[f32], h: usize, acc: &mut [f32]) {
    let half = h / 2;
    for (k, f) in f.chunks_exact(o.cols.max(1)).enumerate() {
        acc[k * half + o.at..][..f.len()].iter_mut().zip(f).for_each(|(a, f)| *a += *f);
    }
}
/// Adds sample `i`'s share to its accumulators.
#[inline]
pub fn add(i: usize, h: usize, acc: &mut [f32]) {
    for (k, o) in opts().iter().enumerate() {
        let n = 4 * o.cols;
        // SAFETY: see `View`; nothing writes this before `finish`.
        unsafe { spread(o, std::slice::from_raw_parts(view(k).f.add(i * n), n), h, acc) }
    }
}
/// What sample `i` adds to the 16 sums of the head's first layer, on top of `more`.
#[inline]
pub fn add_head(i: usize, b: usize, more: Option<[f32; H1]>) -> [f32; H1] {
    let mut z = more.unwrap_or([0.0; H1]);
    for k in 0..opts().len() {
        // SAFETY: as in `add`.
        let (nm, s) = unsafe { (*view(k).nm.add(i), std::slice::from_raw_parts(view(k).z.add(i * H1), H1)) };
        assert_eq!(b, bucket(nm), "--tree goes with eight heads by men");
        z.iter_mut().zip(s).for_each(|(z, s)| *z += *s);
    }
    z
}
/// Keeps the slopes of these sums and of the accumulators.
#[inline]
pub fn keep(i: usize, h: usize, dz: &[f32], dacc: &[f32]) {
    let half = h / 2;
    for (k, o) in opts().iter().enumerate() {
        // SAFETY: see `View`; this sample's own places, `begin` made room.
        unsafe {
            std::slice::from_raw_parts_mut(view(k).dz.add(i * H1), H1).copy_from_slice(&dz[..H1]);
            let f = std::slice::from_raw_parts_mut(view(k).df.add(i * 4 * o.cols), 4 * o.cols);
            for (k, f) in f.chunks_exact_mut(o.cols.max(1)).enumerate() {
                f.copy_from_slice(&dacc[k * half + o.at..][..f.len()]);
            }
        }
    }
}
/// The slopes of the batch's summed loss in all tables.
fn slopes(pool: &Pool, o: &Opt, st: &State) -> [Vec<f32>; N] {
    let cols = 4 * o.cols;
    let t = std::array::from_fn(|i| &st.t[i].w[..]);
    let mut all: Vec<[Vec<f32>; N]> = (0..PARTS).map(|_| std::array::from_fn(|i| vec![0.0; st.t[i].w.len()])).collect();
    let to = P(all.as_mut_ptr());
    par_units(pool, PARTS, &|k| {
        let mut s = Scratch::default();
        for at in blocks(st.n, k) {
            let rl = if o.ends > 0 { at.clone() } else { 0..0 };
            let x = Facts { men: &st.men[at.clone()], nm: &st.nm[at.clone()], rel: &st.rel[rl.clone()], nr: &st.nr[rl] };
            codes(o, &t, x, &mut s);
            // SAFETY: each part its own tables.
            back(o, &t, x, &st.dz[at.start * H1..at.end * H1], &st.df[at.start * cols..at.end * cols], &mut s, unsafe { &mut *to.at(k) });
        }
    });
    let mut sum = all.remove(0);
    for p in &all {
        sum.iter_mut().flatten().zip(p.iter().flatten()).for_each(|(a, b)| *a += *b);
    }
    sum
}
/// An Adam step of everything, as the other weights'.
pub fn finish(pool: &Pool, n: usize, lr: f32) {
    // SAFETY: see `state`.
    opts().iter().zip(unsafe { state() }).for_each(|(o, st)| finish_one(pool, n, lr, o, st));
}
fn finish_one(pool: &Pool, n: usize, lr: f32, o: &Opt, st: &mut State) {
    assert_eq!(st.n, n);
    st.steps += 1;
    for (i, mut g) in slopes(pool, o, st).into_iter().enumerate() {
        st.size[i] += rms(&mut g.iter().copied());
        g.iter_mut().for_each(|g| *g /= n as f32);
        let (wid, open) = (st.t[i].wid, st.t[i].open());
        let lr = lr * if i == INTO || i == COLS { 1.0 } else { o.rate };
        for (f, g) in g.chunks_exact(wid).enumerate() {
            if g.iter().any(|g| *g != 0.0) {
                // SAFETY: one thread.
                unsafe { open.step(f, g, lr) };
            }
        }
    }
}

// ---------------------------------------------------------------- files and values

/// The numbers that `value` reads.
static TABLES: RwLock<Vec<Vec<Vec<f32>>>> = RwLock::new(Vec::new());

fn path(net: &Path, k: usize) -> std::path::PathBuf {
    let mut s = net.as_os_str().to_owned();
    s.push([".tree", ".tree2"][k]);
    s.into()
}
/// Keeps the numbers for `value`, and writes `<net>.tree` if a name is given. Says what the nodes of the last batch did.
pub fn export(net: Option<&Path>) {
    if !on() {
        return;
    }
    // SAFETY: see `state`.
    let t = opts().iter().zip(unsafe { state() }).enumerate().map(|(k, (o, st))| export_one(net.map(|n| path(n, k)), o, st)).collect();
    *TABLES.write().unwrap() = t;
    check();
}
fn export_one(file: Option<std::path::PathBuf>, o: &Opt, st: &State) -> Vec<Vec<f32>> {
    let t: Vec<Vec<f32>> = st.t.iter().map(|t| t.w.clone()).collect();
    if let Some(n) = file {
        std::fs::write(n, t.iter().flatten().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    }
    print!("tree: {} nodes, {} numbers; slopes, rms:", o.geo.nodes(), t.iter().map(Vec::len).sum::<usize>());
    (0..N).filter(|&i| !t[i].is_empty()).for_each(|i| print!(" {} {:.2e}", NAMES[i], st.size[i] / st.steps.max(1) as f64));
    println!();
    if o.expert.is_none() && !st.some.is_empty() {
        let (c, r) = (o.c, &st.t.each_ref().map(|t| &t.w[..]));
        let mut m = vec![[[0; 32]; 2]; st.some.len()];
        let nm: Vec<u8> = st.some.iter().zip(&mut m).map(|(r, m)| men(r, m) as u8).collect();
        let (mut s, mut rels) = (Scratch::default(), Box::new(rel::Rels::NONE));
        let mut rl = vec![[[0; rel::MOST]; 2]; if o.ends > 0 { nm.len() } else { 0 }];
        let nr: Vec<u8> = rl.iter_mut().zip(&st.some).map(|(x, r)| relations(r, &mut rels, x) as u8).collect();
        codes(o, r, Facts { men: &m, nm: &nm, rel: &rl, nr: &nr }, &mut s);
        let u = if o.deep { &s.u } else { &s.u0 };
        for l in 0..=*o.geo.level.iter().max().unwrap() {
            // Of the level: size of a code, sums past the clip, gates shut or wide open, and what it sends.
            let q = 2 * nm.len() * c;
            let (mut codes, mut past, mut gate, mut all) = (0.0, 0, 0, 0);
            for v in (0..o.geo.nodes()).filter(|&v| o.geo.level[v] == l) {
                codes += s.c[v * q..(v + 1) * q].iter().map(|x| (x * x) as f64).sum::<f64>();
                for u in u[v * 2 * q..(v + 1) * 2 * q].chunks_exact(2 * c) {
                    past += u[..c].iter().filter(|x| x.abs() >= 1.0).count();
                    gate += u[c..].iter().filter(|x| x.abs() >= 0.5).count();
                }
                all += q;
            }
            let (mut z, mut f) = (vec![0.0; nm.len() * H1], vec![0.0; nm.len() * 4 * o.cols]);
            send(o, r, &nm, &s, l..l + 1, &mut z, &mut f);
            let pc = |n: usize| 100.0 * n as f64 / all as f64;
            println!("tree: level {l}: code {:.3}, {:.1}% past the clip, {:.1}% gates at an end; into the head {:.3}, a column {:.4}", (codes / all as f64).sqrt(), pc(past), pc(gate), rms(&mut z.iter().copied()), rms(&mut f.iter().copied()));
        }
    }
    t
}
/// Some records as training sees them (many at a time, in parts) and as `value` does: the same?
fn check() {
    // SAFETY: see `state`.
    let recs = std::mem::take(&mut unsafe { state() }[0].some);
    if recs.is_empty() {
        return;
    }
    Pool::with(1, |pool| begin(pool, &recs));
    let (h, mut worst) = (2 * opts().iter().map(|o| o.at + o.cols).max().unwrap(), 0.0f32);
    for (i, r) in recs.iter().enumerate() {
        let (mut a, mut b) = (vec![0.0; 2 * h], vec![0.0; 2 * h]);
        add(i, h, &mut a);
        a.extend(add_head(i, bucket(men(r, &mut [[0; 32]; 2]) as u8), None));
        let z = value(r, h, &mut b);
        b.extend(z);
        worst = a.iter().zip(&b).fold(worst, |m, (a, b)| m.max((a - b).abs()));
    }
    println!("tree: what goes into the net, in training and in validation: at most {worst:.1e} apart");
    assert!(worst < 1e-3, "training and validation disagree");
}
/// Reads `<net>.tree`, for `value` and, with `start`, as the start of a training.
pub fn load(net: &Path, start: bool) {
    if !on() {
        return;
    }
    let all = opts().iter().enumerate().map(|(k, o)| {
        let p = path(net, k);
        let Ok(b) = std::fs::read(&p) else {
            assert!(start, "--tree: no {}", p.display());
            println!("tree: no {}, its own start", p.display());
            // SAFETY: see `state`.
            return unsafe { state() }[k].t.iter().map(|t| t.w.clone()).collect();
        };
        let len = shape(o).map(|(n, w)| n * w);
        assert_eq!(b.len(), 4 * len.iter().sum::<usize>(), "{}: size", p.display());
        let mut x = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()));
        let t: Vec<Vec<f32>> = len.iter().map(|&n| x.by_ref().take(n).collect()).collect();
        if start {
            // SAFETY: see `state`.
            let st = unsafe { &mut state()[k] };
            st.t.iter_mut().zip(&t).for_each(|(a, b)| a.w.copy_from_slice(b));
        }
        t
    }).collect();
    *TABLES.write().unwrap() = all;
}
/// A record's share: adds it to the accumulators, and gives what goes into the head's 16 sums.
pub fn value(r: &Rec, h: usize, acc: &mut [f32]) -> [f32; H1] {
    #[cfg(test)]
    if tests::NAIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return tests::naive(r, h, acc);
    }
    let (mut z, mut m) = ([0.0f32; H1], [[[0; 32]; 2]]);
    let nm = [men(r, &mut m[0]) as u8];
    let (mut rl, mut nr) = ([[[0; rel::MOST]; 2]], [0]);
    if opts().iter().any(|o| o.ends > 0) {
        nr[0] = relations(r, &mut Box::new(rel::Rels::NONE), &mut rl[0]) as u8;
    }
    for (o, t) in opts().iter().zip(TABLES.read().unwrap().iter()) {
        let (t, mut f) = (std::array::from_fn(|i| &t[i][..]), vec![0.0; 4 * o.cols]);
        thread_local!(static S: std::cell::RefCell<Scratch> = std::cell::RefCell::default());
        S.with_borrow_mut(|s| {
            codes(o, &t, Facts { men: &m, nm: &nm, rel: &rl, nr: &nr }, s);
            send(o, &t, &nm, s, 0..9, &mut z, &mut f);
        });
        spread(o, &f, h, acc);
    }
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    /// `value` from the numbers being trained, worked out plainly: a board of characters, recursion over sets of squares.
    pub(super) static NAIVE: AtomicBool = AtomicBool::new(false);
    pub(super) fn naive(r: &Rec, h: usize, acc: &mut [f32]) -> [f32; H1] {
        // SAFETY: nothing else runs.
        let st = unsafe { (*STATE.0.get()).as_ref().unwrap() };
        opts().iter().zip(st).fold([0.0; H1], |z, (o, st)| {
            let one = naive_one(r, h, acc, o, st);
            std::array::from_fn(|k| z[k] + one[k])
        })
    }
    fn naive_one(r: &Rec, h: usize, acc: &mut [f32], o: &Opt, st: &State) -> [f32; H1] {
        let (c, g, nodes) = (o.c, &o.geo, o.geo.nodes());
        let w = |t: usize, row: usize, i: usize| st.t[t].w[row * st.t[t].wid + i] as f64;
        let glu = |u: &[f64]| (0..c).map(|i| u[i].clamp(-1.0, 1.0) * (0.5 + u[c + i]).clamp(0.0, 1.0)).collect::<Vec<f64>>();
        let bb = super::super::attacks::boards(r);
        let stm = (r[27] == 1) as usize;
        let mut z = [0.0f64; H1];
        for p in 0..2 {
            let me = stm ^ p;
            let king = bb[me][5].trailing_zeros() as usize;
            let mut board = [None; 64];
            for (col, kinds) in bb.iter().enumerate() {
                for (k, b) in kinds.iter().enumerate() {
                    for s in (0..64).filter(|s| b >> s & 1 == 1) {
                        board[s ^ if me == 1 { 56 } else { 0 } ^ if king % 8 > 3 { 7 } else { 0 }] = Some((col ^ me) * 6 + k);
                    }
                }
            }
            // Leaf and row of every relation at each end, from the squares themselves.
            let occ = (0..64).filter(|&s| board[s].is_some()).fold(0u64, |o, s| o | 1 << s);
            let mut rels = vec![];
            for (a, v) in (0..64).flat_map(|a| (0..64).map(move |v| (a, v))) {
                let (Some(x), Some(y)) = (board[a], board[v]) else { continue };
                let hits = if x % 6 == 0 { attacks::pawn_attacks(1 << a, x == 6) } else { attacks::attacks(x % 6, a, occ) };
                if y % 6 < 5 && hits >> v & 1 == 1 {
                    let row = rel::index(true, x / 6, x % 6, a, y / 6, y % 6, v);
                    for (t, e) in (0..g.leaf.len()).flat_map(|t| (0..o.ends).map(move |e| (t, e))) {
                        let l = g.leaf[t][[v, a][e]] - 16 * t;
                        rels.push((16 * t + if o.apart && e == 1 && l < 11 { l + 5 } else if o.apart && e == 1 { l - 11 } else { l }, (t * o.ends + e) * rel::FULL + row));
                    }
                }
            }
            fn code(v: usize, g: &Geo, leaf: &dyn Fn(usize) -> Vec<f64>, join: &dyn Fn(usize, &[usize], &[Vec<f64>]) -> Vec<f64>) -> Vec<f64> {
                if v < g.leaves {
                    return leaf(v);
                }
                let m = v - g.leaves;
                let kids: Vec<Vec<f64>> = g.kids[m].iter().map(|&k| code(k, g, leaf, join)).collect();
                join(v, &[g.leaves + 2 * m, g.leaves + 2 * m + 1], &kids)
            }
            let join = |v: usize, mats: &[usize], x: &[Vec<f64>]| glu(&(0..2 * c).map(|i| w(BIAS, v, i) + mats.iter().zip(x).map(|(m, x)| (0..c).map(|j| w(MATS, m * c + j, i) * x[j]).sum::<f64>()).sum::<f64>()).collect::<Vec<_>>());
            let leaf = |v: usize| {
                let (t, e) = (v / 16, (0..64).filter(|&s| g.leaf[v / 16][s] == v));
                let men: Vec<usize> = e.filter_map(|s| board[s].map(|k| t * MEN + k * 64 + s)).collect();
                let e = glu(&(0..2 * c).map(|i| w(LEAF, v, i) + men.iter().map(|&m| w(ROWS, m, i)).sum::<f64>() + rels.iter().filter(|x| x.0 == v).map(|x| w(ATT, x.1, i)).sum::<f64>()).collect::<Vec<_>>());
                if o.deep { join(v, &[v], &[e]) } else { e }
            };
            let b = super::super::out_bucket(board.iter().flatten().count(), 8);
            for v in 0..nodes {
                let x = code(v, g, &leaf, &join);
                for j in 0..c {
                    for k in 0..if o.head { H1 } else { 0 } {
                        z[k] += x[j] * w(INTO, ((b * 2 + p) * nodes + v) * c + j, k);
                    }
                    for k in 0..2 * o.cols {
                        acc[p * h + k / o.cols * h / 2 + o.at + k % o.cols] += (x[j] * w(COLS, v * c + j, k)) as f32;
                    }
                }
            }
        }
        z.map(|z| z as f32)
    }

    #[test]
    #[ignore = "speed of the three loops"]
    fn speed() {
        for (c, n) in [(16, 32), (16, 128), (64, 128)] {
            let (mut m, mut x, mut y) = (vec![0.01f32; c * n], vec![0.5f32; 32 * c], vec![0.0f32; 32 * n]);
            let reps = 200_000_000 / (32 * c * n);
            for k in 0..3 {
                let t = std::time::Instant::now();
                for _ in 0..reps {
                    match k {
                        0 => y.chunks_exact_mut(n).zip(x.chunks_exact(c)).for_each(|(y, x)| mul(&m, x, y)),
                        1 => x.chunks_exact_mut(c).zip(y.chunks_exact(n)).for_each(|(x, y)| mul_t(&m, y, x)),
                        _ => outer(&mut m, &y, &x, c),
                    }
                    std::hint::black_box((&mut m, &mut x, &mut y));
                }
                print!("{c} x {n} {} {:.1} G/s; ", ["mul", "mul_t", "outer"][k], (reps * 32 * c * n) as f64 / t.elapsed().as_secs_f64() / 1e9);
            }
            println!();
        }
    }

    #[test]
    fn geometry() {
        for (name, levels, nodes) in [("tiles", 4, 31), ("tiles", 0, 16), ("tiles", 2, 28), ("lines", 4, 62), ("rand", 4, 31), ("twins", 4, 62), ("lanes", 4, 1)] {
            let g = Geo::new(name, levels);
            assert_eq!(g.nodes(), nodes);
            let mut set = vec![0u64; nodes];
            for l in &g.leaf {
                (0..64).for_each(|s| set[l[s]] |= 1 << s);
            }
            for (m, k) in g.kids.iter().enumerate() {
                assert!(set[k[0]] & set[k[1]] == 0 && k[0] < g.leaves + m && k[1] < g.leaves + m);
                set[g.leaves + m] = set[k[0]] | set[k[1]];
            }
            for (v, s) in set.iter().enumerate() {
                assert_eq!(s.count_ones() as usize, if name == "lanes" { 64 } else { 4 << g.level[v] });
            }
            let has = |s: u64| set.contains(&s);
            match (name, levels) {
                ("tiles", 4) => assert!(has(0x0303) && has(0x0F0F) && has(0x0F0F_0F0F) && has(0xFFFF_FFFF) && has(!0)),
                ("lines", 4) => assert!(has(0x0F) && has(0xFF) && has(0xFFFF) && has(0x0101_0101) && has(0x0101_0101_0101_0101) && has(0x0303_0303_0303_0303)),
                _ => {}
            }
        }
    }

    /// Process-wide state, so each case runs in a child.
    #[test]
    fn tree() {
        for mode in ["tiles", "tiles --tree-width 64", "lines --tree-width 12", "rand", "tiles --tree-levels 0 --tree-width 32", "tiles --tree-levels 2", "lanes --tree-width 64", "tiles --tree-into head", "tiles --tree-into cols", "tiles --tree-cols 20 norel", "lines --tree-width 12 --tree2 lanes --tree2-width 16 --tree2-rate 2 --tree2-cols 16", "lanes --tree-width 16 --tree2 lines --tree2-width 12 --tree2-cols 16", "tiles --tree-attacks end", "lines --tree-width 12 --tree-attacks both", "lanes --tree-width 24 --tree-attacks end", "lines --tree-width 12 --tree-attacks apart"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "tree::tests::child", "--ignored", "--nocapture", "--test-threads", "1"]).env("NNUE_TREE_CHILD", mode).output().unwrap();
            let t = String::from_utf8_lossy(&o.stdout);
            assert!(o.status.success() && t.contains("CHILD DONE"), "{mode}: {t}{}", String::from_utf8_lossy(&o.stderr));
            println!("== --tree {mode}: {t}");
        }
    }

    #[test]
    #[ignore = "run by `tree` in a child process"]
    fn child() {
        use crate::{batch::BatchTrainer, rel, *};
        let Ok(mode) = std::env::var("NNUE_TREE_CHILD") else { return };
        // Once without rows for relations: then `decode` has another reason to keep the record.
        let with = !mode.ends_with(" norel");
        rel::set(if with { 2 } else { 0 }, 32);
        let mode = mode.trim_end_matches(" norel");
        let mut a: Vec<String> = format!("--tree {mode} --tree-rate 3{}", if with { " --tree-cols 16" } else { "" }).split(' ').map(String::from).collect();
        take(&mut a, if with { 16 } else { 0 });
        assert!(a.is_empty());
        let kl = KingLayout::by_name("kb8m");
        let sh = Shape { h: 64, buckets: 8, kb: kl.kb(), hd: 3 };
        let mut rng = Rng::new(7);
        let mut p = init_params(sh, &mut rng);
        p[sh.ft_b()..sh.out_w()].fill(0.3);
        let (recs, mirror) = crate::tests::test_recs(130);
        NO_QAT.with(|c| c.set(true));
        // The part whose numbers are looked at: the last one.
        let k = opts().len() - 1;
        let (o, st) = (&opts()[k], &mut unsafe { state() }[k]);
        // The whole batch's loss by `forward`, a record at a time.
        let fwd = |p: &[f32], naive: bool| {
            NAIVE.store(naive, Relaxed);
            recs.iter().zip(&mirror).map(|(r, &m)| {
                let s = decode(r, 0.5, 8, m, kl);
                let e = sigmoid(forward(p, sh, &s, &mut vec![0.0; 128])) - s.target;
                (e * e) as f64
            }).sum::<f64>()
        };
        // One thread: `NO_QAT` holds for this thread only.
        batch::Pool::with(1, |pool| {
            let mut bt = BatchTrainer::new(sh, 64, true, 0, false);
            let mut loss = |p: &[f32]| {
                begin(pool, &recs);
                bt.batch(pool, p, &recs, &mirror, 0.5, kl)
            };
            let size = |g: &[f32]| (g.iter().map(|x| (x * x) as f64).sum::<f64>()).sqrt();
            // At the start every part, and every node, has a slope.
            loss(&p);
            let g = slopes(pool, o, st);
            print!("slopes at the start:");
            for (i, g) in g.iter().enumerate().filter(|g| !g.1.is_empty()) {
                print!(" {} {:.2e}", NAMES[i], size(g));
                assert!(size(g) > 0.0, "{}", NAMES[i]);
            }
            println!();
            assert!(g[BIAS].chunks(2 * o.c).chain(g[LEAF].chunks(2 * o.c)).all(|g| size(g) > 0.0));
            // Then with a part that matters more, and attacks that count.
            st.t[ATT].w.iter_mut().for_each(|x| *x += rng.uniform(0.1));
            for i in [INTO, COLS] {
                let a = if o.head { 3.0 } else { 15.0 };
                st.t[i].w.iter_mut().for_each(|x| *x *= a);
            }
            let base = loss(&p);
            let f = fwd(&p, true);
            assert!((base - f).abs() < 1e-5 * base, "{base} {f}");
            // Every level's codes reach the loss.
            let mut by = vec![];
            for l in 0..=*o.geo.level.iter().max().unwrap() {
                let keep: Vec<Vec<f32>> = [INTO, COLS].map(|i| st.t[i].w.clone()).into();
                let n = o.geo.nodes();
                for (i, per) in [(INTO, o.c * H1), (COLS, o.c * 2 * o.cols)] {
                    st.t[i].w.chunks_exact_mut(per.max(1)).enumerate().filter(|v| o.geo.level[v.0 % n] == l).for_each(|v| v.1.fill(0.0));
                }
                let x = loss(&p);
                assert!((x - base).abs() > 1e-5 * base, "level {l}: {x} {base}");
                by.push(x);
                for (i, k) in [INTO, COLS].into_iter().zip(keep) {
                    st.t[i].w = k;
                }
            }
            loss(&p);
            let g = slopes(pool, o, st);
            // Slopes against differences, in every table: the largest, and some at random.
            let mut worst = [0.0f64; N];
            for t in 0..N {
                let mut at: Vec<usize> = (0..g[t].len()).filter(|&i| g[t][i] != 0.0).collect();
                if at.is_empty() {
                    continue;
                }
                at.sort_by(|&a, &b| g[t][b].abs().total_cmp(&g[t][a].abs()));
                let some: Vec<usize> = (0..25).map(|_| at[rng.below(at.len().div_ceil(2))]).collect();
                let mut off = vec![];
                for &at in at[..25.min(at.len())].iter().chain(&some) {
                    // The better of two steps: the long one may cross a clip, the short one drowns in the rounding of the loss.
                    off.push([1e-3, 2e-4].map(|e: f32| {
                        let l = [e, -e].map(|e| {
                            let old = st.t[t].w[at];
                            st.t[t].w[at] += e;
                            let l = loss(&p);
                            st.t[t].w[at] = old;
                            l
                        });
                        let num = (l[0] - l[1]) / (2.0 * e as f64);
                        (num - g[t][at] as f64).abs() / (num.abs() + 3e-3)
                    }).into_iter().fold(f64::MAX, f64::min));
                }
                off.sort_by(f64::total_cmp);
                // A number whose step crosses a clip is off; most are not.
                assert!(off[off.len() * 9 / 10] < 0.05, "{}: {off:?}", NAMES[t]);
                worst[t] = off[off.len() * 9 / 10];
            }
            println!("loss {base:.6}, plainly {f:.6}, without each level's codes {by:.6?}; nine in ten slopes at most this far off: {worst:.4?}");
            // Written and read again: the same numbers, and the loss of training.
            let file = std::env::temp_dir().join(format!("tree-test-{}.bin", std::process::id()));
            export(Some(&file));
            let q = fwd(&p, false);
            assert!((q - base).abs() < 1e-5 * base, "{q} {base}");
            TABLES.write().unwrap().clear();
            assert!(fwd(&p, false) != q, "nothing was taken away");
            load(&file, false);
            assert_eq!(q, fwd(&p, false));
            st.t.iter_mut().for_each(|t| t.w.fill(0.0));
            load(&file, true);
            assert_eq!(base, loss(&p));
            (0..=k).for_each(|k| std::fs::remove_file(path(&file, k)).unwrap());
            // Steps lower the loss.
            let first = loss(&p);
            for _ in 0..5 {
                finish(pool, recs.len(), 1e-4);
                loss(&p);
            }
            let after = loss(&p);
            assert!(after < first, "{after} {first}");
            println!("five steps: {first:.6} -> {after:.6}");
        });
        // The same numbers with one thread and with four, through whole steps of the trainer: many output units at once.
        NO_QAT.with(|c| c.set(false)); // it holds for this thread only
        let many: Vec<Rec> = recs.iter().cycle().take(3000).copied().collect();
        let flags: Vec<bool> = (0..many.len()).map(|i| i % 3 == 0).collect();
        let w: Vec<Vec<u32>> = [1, 4].iter().map(|&n| {
            unsafe { *STATE.0.get() = None };
            let (mut p, mut bt) = (p.clone(), BatchTrainer::new(sh, 64, false, 0, false));
            let mut ad = Adam { m: AVec::zeros(p.len()), v: AVec::zeros(p.len()), step: 0 };
            batch::Pool::with(n, |pool| (0..4).for_each(|_| { bt.step(pool, &mut p, &mut ad, &many, &flags, 0.5, kl, 1e-3, 0.0); }));
            bt.export(&mut p, &mut ad);
            // As training computes the loss, rounding of the head included, and as validation does.
            export(None);
            NAIVE.store(false, Relaxed);
            let plain: f64 = many.iter().zip(&flags).map(|(r, &m)| {
                let s = decode(r, 0.5, 8, m, kl);
                let e = sigmoid(forward(&p, sh, &s, &mut vec![0.0; 128])) - s.target;
                (e * e) as f64
            }).sum();
            let train = batch::Pool::with(n, |pool| {
                begin(pool, &many);
                BatchTrainer::new(sh, 64, false, 0, false).batch(pool, &p, &many, &flags, 0.5, kl)
            });
            println!("3000 positions, trained a little: loss {train:.5} in training, {plain:.5} in validation");
            assert!((train - plain).abs() < 1e-4 * plain);
            unsafe { state() }.iter().flat_map(|s| &s.t).flat_map(|t| t.w.iter().chain(&t.m).chain(&t.v)).chain(&p).map(|x| x.to_bits()).collect()
        }).collect();
        assert!(w[0] == w[1], "threads");
        println!("CHILD DONE");
    }
}
