//! Singular-extension cost accounting and forked counterfactual replays (diagnostic branch only).
//! `SEDIAG_LOG=<file>`: append one line per singular verification and per-search totals.
//! `SEDIAG_FORK=<per-mille>`: at that share of outermost events, fork the process once per arm in
//! `SEDIAG_ARMS` and let each copy finish the same `go` from the identical state (TT, histories, board).
//! Single-threaded search only.
#![allow(static_mut_refs)]
use std::fs::File;
use std::io::Write;

extern "C" {
    fn fork() -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn _exit(code: i32) -> !;
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Arm { None, Dup, Shallow, Skip, NoExt, Random }

pub(crate) struct Diag {
    pub(crate) on: bool,
    log: Option<File>,
    permille: u64,
    arms: Vec<(Arm, &'static str)>,
    /// Nesting of verification searches at the current node.
    pub(crate) in_verify: u32,
    /// Exclusive node counts: [verification, normal by singular extensions on the path (0..=15)].
    pub(crate) verify_nodes: u64,
    pub(crate) ext_nodes: [u64; 16],
    pub(crate) child: bool,
    /// Pending one-ply LMR change (the random control).
    pub(crate) random_pending: bool,
    tag: String,
    event: u64,
    pub(crate) pos: u64,
    pub(crate) skipped_budget: u64,
}

pub(crate) static mut D: Diag = Diag {
    on: false, log: None, permille: 0, arms: Vec::new(), in_verify: 0, verify_nodes: 0, ext_nodes: [0; 16],
    child: false, random_pending: false, tag: String::new(), event: 0, pos: 0, skipped_budget: 0,
};

#[inline(always)]
pub(crate) fn d() -> &'static mut Diag { unsafe { &mut D } }

pub(crate) fn begin() {
    let d = d();
    if !d.on {
        if let Ok(p) = std::env::var("SEDIAG_LOG") {
            d.log = Some(std::fs::OpenOptions::new().append(true).create(true).open(p).unwrap());
            d.on = true;
            d.permille = std::env::var("SEDIAG_FORK").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            for a in std::env::var("SEDIAG_ARMS").unwrap_or_default().split(',') {
                match a {
                    "dup" => d.arms.push((Arm::Dup, "dup")),
                    "shallow" => d.arms.push((Arm::Shallow, "shallow")),
                    "skip" => d.arms.push((Arm::Skip, "skip")),
                    "noext" => d.arms.push((Arm::NoExt, "noext")),
                    "random" => d.arms.push((Arm::Random, "random")),
                    _ => {}
                }
            }
        }
    }
    d.verify_nodes = 0;
    d.ext_nodes = [0; 16];
    d.in_verify = 0;
    d.event = 0;
    d.skipped_budget = 0;
    d.pos += 1;
}

pub(crate) fn line(s: String) {
    if let Some(f) = &mut d().log {
        let _ = f.write_all(s.as_bytes());
    }
}

/// Called at an outermost verification event; in a forked copy returns that copy's arm.
pub(crate) fn maybe_fork(key: u64, nodes: u64, depth: i32, desc: &str) -> Arm {
    let d = d();
    d.event += 1;
    if d.child || d.permille == 0 {
        return Arm::None;
    }
    let mut s = key ^ nodes.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    if crate::tt::splitmix64(&mut s) % 1000 >= d.permille * (match depth { ..=8 => 1, 9..=10 => 4, _ => 12 }) {
        return Arm::None;
    }
    let id = format!("{}.{}", d.pos, d.event);
    line(format!("F {} {} {}\n", id, nodes, desc));
    for i in 0..d.arms.len() {
        let (arm, name) = d.arms[i];
        let pid = unsafe { fork() };
        if pid == 0 {
            d.child = true;
            d.tag = format!("{} {}", id, name);
            d.random_pending = arm == Arm::Random;
            crate::search::QUIET_SEARCH.with(|q| q.set(true));
            return arm;
        }
        let mut st = 0;
        unsafe { waitpid(pid, &mut st, 0) };
        if st != 0 {
            line(format!("X {} {} status {}\n", id, name, st));
        }
    }
    Arm::None
}

/// End of `go`: a forked copy reports its result and exits; the parent logs the totals.
pub(crate) fn end(best: Option<String>, score: i32, depth: i32, nodes: u64) {
    let d = d();
    if !d.on { return; }
    let b = best.unwrap_or_default();
    if d.child {
        line(format!("C {} {} {} {} {}\n", d.tag, b, score, depth, nodes));
        unsafe { _exit(0) }
    }
    line(format!("R {} {} {} {} {} v {} budget {} ext {}\n", d.pos, b, score, depth, nodes, d.verify_nodes, d.skipped_budget,
        d.ext_nodes.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" ")));
}

/// Local result of the changed node in a forked copy.
pub(crate) fn local(s: String) {
    line(format!("L {} {}\n", d().tag, s));
}
