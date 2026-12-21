//! Diagnostic counters for NNUE work per node (not for merge). Single thread.
use std::cell::UnsafeCell;
type B = [[u64; 6]; 2];
pub(crate) const SITES: [&str; 10] = ["nm d1", "nm d2", "nm d3", "nm d4-6", "nm d7+", "qs handoff", "qs inner", "lmr peek d<=3", "lmr peek d4-6", "lmr peek d7+"];
#[derive(Clone, Copy)]
pub(crate) struct Meta { pub site: usize, pub eval: bool, pub uses: [u64; 2], pub any: u64, pub refr: [bool; 2], pub bb: B, pub pf: bool, pub chk: bool }
const M0: Meta = Meta { site: 9, eval: false, uses: [0; 2], any: 0, refr: [false; 2], bb: [[0; 6]; 2], pf: false, chk: false };
pub(crate) struct C {
    pub site: usize,
    pub node: [[u64; 6]; 10], // reach eval point: 0 total 1 in check 2 tt eval 3 cache hit 4 net 5 left before eval
    pub pend: [[u64; 6]; 10],
    pub evuse: [[u64; 5]; 10],
    pub evpersp: [u64; 3],
    pub inuse: [u64; 5],
    pub inpersp0: u64, pub inter: u64,
    pub refr: [[u64; 2]; 2], // [king/band][intermediate/eval]
    pub after_refresh: u64,
    pub rows: [u64; 33], pub nrows: [u64; 8], pub passes: [u64; 8],
    pub pf: [u64; 8],
    pub chunks: [u64; 4],
    pub meta: Vec<Meta>,
    pub ways: Vec<Vec<(B, u64)>>, // per policy, slot*ways
    pub t: u64,
    pub peek: [u64; 10], pub pk: (u64, bool, bool),
}
pub(crate) struct G(UnsafeCell<Option<Box<C>>>);
unsafe impl Sync for G {}
static GG: G = G(UnsafeCell::new(None));
#[allow(clippy::mut_from_ref)]
pub(crate) fn c() -> &'static mut C {
    // SAFETY: diagnostic, one search thread.
    unsafe { (*GG.0.get()).get_or_insert_with(|| Box::new(C { site: 0, node: [[0; 6]; 10], pend: [[0; 6]; 10], evuse: [[0; 5]; 10], evpersp: [0; 3], inuse: [0; 5], inpersp0: 0, inter: 0,
        refr: [[0; 2]; 2], after_refresh: 0, rows: [0; 33], nrows: [0; 8], passes: [0; 8], pf: [0; 8], chunks: [0; 4], meta: vec![M0; 512],
        ways: vec![vec![([[0; 6]; 2], 0); 4 * 256]; 4], t: 0, peek: [0; 10], pk: (0, false, false) })) }
}
pub(crate) fn diff(a: &B, b: &B) -> (u64, u64) {
    let (mut x, mut y) = (0, 0);
    for c in 0..2 { for t in 0..6 { x += (a[c][t] & !b[c][t]).count_ones() as u64; y += (b[c][t] & !a[c][t]).count_ones() as u64; } }
    (x, y)
}
fn ps(d: (u64, u64)) -> u64 { d.0.div_ceil(4).max(d.1.div_ceil(4)) }
/// Simulated refresh of table slot `s` for position `bb`: policy table index p,
/// `n` ways; source = nearest way, destination = nearest (inplace) or LRU way.
pub(crate) fn sim(p: usize, n: usize, inplace: bool, s: usize, bb: &B) -> (u64, u64) {
    let c = c(); c.t += 1; let t = c.t;
    let w = &mut c.ways[p][s * 4..s * 4 + n];
    let (i, d) = w.iter().enumerate().map(|(i, e)| (i, diff(bb, &e.0))).min_by_key(|x| x.1 .0 + x.1 .1).unwrap();
    let j = if inplace { i } else { w.iter().enumerate().min_by_key(|(_, e)| e.1).unwrap().0 };
    w[j] = (*bb, t); if !inplace && i != j { w[i].1 = t; }
    (d.0 + d.1, ps(d))
}
pub(crate) fn add_rows(i: usize, d: (u64, u64)) { let c = c(); c.nrows[i] += d.0 + d.1; c.passes[i] += ps(d); }
pub(crate) fn report(nodes: u64) {
    let c = c();
    let p = |x: u64| x as f64 / nodes as f64;
    eprintln!("CNT nodes {nodes}");
    for (i, s) in SITES.iter().enumerate() {
        let n = c.node[i];
        let u = c.evuse[i];
        let tot: u64 = u.iter().sum::<u64>().max(1);
        eprintln!("CNT {s:14} n {:9} left {:9} check {:8} tteval {:8} cache {:8} net {:8} ({:.3}/node) | pending {:?} | uses0 {:.3} 1 {:.3} 2 {:.3} 3+ {:.3}", n[0], n[5], n[1], n[2], n[3], n[4], p(n[4]), c.pend[i],
          u[0] as f64 / tot as f64, u[1] as f64 / tot as f64, u[2] as f64 / tot as f64, (u[3] + u[4]) as f64 / tot as f64);
    }
    eprintln!("CNT intermediate updates {} ({:.4}/node) uses {:?}; persp halves never read {}", c.inter, p(c.inter), c.inuse, c.inpersp0);
    eprintln!("CNT refresh king [inter,eval] {:?} band {:?}; persp updates after a refresh in same call {}", c.refr[0], c.refr[1], c.after_refresh);
    eprintln!("CNT rows hist {:?}", c.rows);
    let r: u64 = c.refr.iter().flatten().sum();
    for (i, s) in ["finny 1way", "2way nearest inplace", "2way LRU write", "4way LRU write", "ancestor(or finny)", "same-ctx ancestor exists"].iter().enumerate() {
        eprintln!("CNT refresh source {s:26} rows/ref {:.3} passes/ref {:.3}", c.nrows[i] as f64 / r as f64, c.passes[i] as f64 / r as f64);
    }
    eprintln!("CNT prefetch calls {} issued {} used {} popped-unused {} (of them child in check {}) rows {} persp-refresh-skipped {}", c.pf[0], c.pf[1], c.pf[2], c.pf[3], c.pf[4], c.pf[5], c.pf[6]);
    eprintln!("CNT peek net evals {} insensitive {} child-never-evaluates {} both {} child has tt eval {}", c.peek[0], c.peek[1], c.peek[2], c.peek[3], c.peek[4]);
    eprintln!("CNT chunks sampled {} nonzero {} changed-vs-parent {} (nonzero either)", c.chunks[0], c.chunks[1], c.chunks[2]);
}
