//! Diagnostics (not for merge): the same search tree for two nets. `EVALREC=f` writes every net
//! evaluation of a `bench`, in order; `EVALPLAY=f` computes them all but returns the recorded ones.
//! One thread only. `ROWTRACE=f` (builds with DIAG=1) writes every feature row and refresh.
use std::hint::black_box;
pub(crate) const DIAG_ON: bool = option_env!("DIAG").is_some();
pub(crate) struct State { mode: u8, i: usize, v: Vec<i16>, pub(crate) trace: Vec<u32>, pub(crate) nnz: u64, pub(crate) evals: u64 }
pub(crate) static mut S: State = State { mode: 0, i: 0, v: Vec::new(), trace: Vec::new(), nnz: 0, evals: 0 };
#[allow(static_mut_refs)]
#[inline(always)]
pub(crate) fn st() -> &'static mut State { unsafe { &mut S } }
#[inline(always)]
pub(crate) fn eval(v: i32) -> i32 {
    let s = st();
    match s.mode {
        0 => v,
        1 => { s.v.push(v as i16); v }
        _ => { black_box(v); let r = s.v.get(s.i).copied().unwrap_or(0); s.i += 1; r as i32 }
    }
}
pub(crate) fn begin() {
    let s = st();
    s.i = 0; s.trace.clear(); s.nnz = 0; s.evals = 0;
    if std::env::var_os("EVALREC").is_some() { s.mode = 1; s.v.clear(); }
    if let Some(f) = std::env::var_os("EVALPLAY") {
        if s.mode != 2 {
            s.v = std::fs::read(f).unwrap().chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        }
        s.mode = 2;
    }
}
pub(crate) fn end(nodes: u64) {
    let s = st();
    match s.mode {
        1 => std::fs::write(std::env::var_os("EVALREC").unwrap(), s.v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap(),
        2 => println!("REPLAY {} of {} nodes {}", s.i, s.v.len(), nodes),
        _ => {}
    }
    s.mode = 0;
    if DIAG_ON {
        println!("DIAG evals {} nnz {}", s.evals, s.nnz);
        if let Some(f) = std::env::var_os("ROWTRACE") {
            std::fs::write(f, s.trace.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        }
    }
}
/// The positions `bench` searches: `FENS=file` or its own.
pub(crate) fn fens(own: &[&str]) -> Vec<String> {
    match std::env::var_os("FENS") {
        Some(f) => std::fs::read_to_string(f).unwrap().lines().map(str::to_string).collect(),
        None => own.iter().map(|s| s.to_string()).collect(),
    }
}
