//! Diagnostic only: exclusive cycles per node, split by phase, node kind and how the node ended.
#![allow(static_mut_refs, dead_code)]
pub const P: usize = 24;
pub const NAMES: [&str; P] = ["entry", "ttprobe", "evcache", "net", "corr", "pre", "gen", "next", "prune", "make", "chk", "lmr", "undo", "tail", "bufs", "maps", "capsee", "scoreq", "seeq", "mkpush", "mkpref", "delta", "retain", "-"];
pub const ENTRY: usize = 0; pub const TTP: usize = 1; pub const EVC: usize = 2; pub const NET: usize = 3; pub const CORR: usize = 4;
pub const PRE: usize = 5; pub const GEN: usize = 6; pub const NEXT: usize = 7; pub const PRUNE: usize = 8; pub const MAKE: usize = 9;
pub const CHK: usize = 10; pub const LMR: usize = 11; pub const UNDO: usize = 12; pub const TAIL: usize = 13; pub const BUFS: usize = 14; pub const MAPS: usize = 15; pub const CAPSEE: usize = 16; pub const SCOREQ: usize = 17; pub const SEEQ: usize = 18; pub const MKPUSH: usize = 19; pub const MKPREF: usize = 20; pub const RETAIN: usize = 22;
pub const K: usize = 9;
pub const KN: [&str; K] = ["qs", "qs-chk", "razor-qs", "d1", "d2", "d3", "d4-6", "d7+", "pv"];
pub const X: usize = 12;
pub const XN: [&str; X] = ["draw", "tt", "standpat/rfp", "nomoves", "cut-1st", "cut-later", "faillow-0made", "faillow-1+", "exact", "nmp", "probcut", "se/other"];
#[derive(Clone, Copy)]
struct F { a: [u64; P], c: [u32; P], u: [u32; 6], ph: usize, kind: usize, exit: usize, made: u32, nets: u32, sw: u32 }
const F0: F = F { a: [0; P], c: [0; P], u: [0; 6], ph: 0, kind: 0, exit: 11, made: 0, nets: 0, sw: 0 };
static mut S: [F; 1024] = [F0; 1024];
static mut T: usize = 0;
static mut LAST: u64 = 0;
#[derive(Clone, Copy)]
struct A { a: [u64; P], c: [u64; P], u: [u64; 6], n: u64, made: u64, nets: u64, sw: u64 }
static mut ACC: [[A; X]; K] = [[A { a: [0; P], c: [0; P], u: [0; 6], n: 0, made: 0, nets: 0, sw: 0 }; X]; K];
#[inline(always)]
pub fn now() -> u64 {
    #[cfg(target_arch = "x86_64")]
    unsafe { core::arch::x86_64::_rdtsc() }
    #[cfg(not(target_arch = "x86_64"))]
    0
}
#[inline(always)]
fn tick() { unsafe { let t = now(); let f = &mut S[T & 1023]; f.a[f.ph] += t - LAST; f.sw += 1; f.c[f.ph] += 1; LAST = t; } }
#[inline(always)]
pub fn ph(p: usize) { tick(); unsafe { S[T & 1023].ph = p } }
#[inline(always)]
pub fn enter() { tick(); unsafe { T += 1; S[T & 1023] = F0; } }
#[inline(always)]
pub fn kind(k: usize) { unsafe { S[T & 1023].kind = k } }
#[inline(always)]
pub fn exit(x: usize) { unsafe { S[T & 1023].exit = x } }
#[inline(always)]
pub fn made() { unsafe { S[T & 1023].made += 1 } }
#[inline(always)]
pub fn net_in() { tick(); unsafe { let f = &mut S[T & 1023]; f.nets += 1; f.a[23] = f.ph as u64; f.ph = NET; } }
#[inline(always)]
pub fn net_out() { tick(); unsafe { let f = &mut S[T & 1023]; f.ph = f.a[23] as usize; f.a[23] = 0; } }
#[inline(always)]
pub fn leave() {
    tick();
    unsafe {
        let f = &S[T & 1023];
        let a = &mut ACC[f.kind][f.exit];
        for i in 0..P - 1 { a.a[i] += f.a[i]; a.c[i] += f.c[i] as u64; } for i in 0..6 { a.u[i] += f.u[i] as u64; }
        a.n += 1; a.made += f.made as u64; a.nets += f.nets as u64; a.sw += f.sw as u64;
        T -= 1;
    }
}
pub fn reset() { unsafe { T = 0; LAST = now(); S[0] = F0; } }
pub fn report() {
    // cost of one switch, measured in place
    let t0 = now(); reset(); for _ in 0..1_000_000 { ph(0); } let c = (now() - t0) as f64 / 1e6;
    println!("prof switch {:.1}", c);
    print!("prof kind exit n made nets sw"); for i in 0..P - 1 { print!(" {}", NAMES[i]); } println!();
    unsafe { for k in 0..K { for x in 0..X { let a = &ACC[k][x]; if a.n == 0 { continue; }
        print!("prof {} {} {} {} {} {}", KN[k], XN[x], a.n, a.made, a.nets, a.sw);
        for i in 0..P - 1 { print!(" {}", a.a[i]); } for i in 0..P - 1 { print!(" {}", a.c[i]); } for i in 0..6 { print!(" {}", a.u[i]); } println!(); } } }
}

/// 0 captures listed, 1 quiets listed, 2 quiets scored, 3 quiets picked, 4 quiets searched, 5 captures picked
#[inline(always)]
pub fn cnt(i: usize, n: usize) { unsafe { S[T & 1023].u[i] += n as u32 } }
#[inline(always)]
pub fn swap(p: usize) -> usize { unsafe { let o = S[T & 1023].ph; ph(p); o } }
