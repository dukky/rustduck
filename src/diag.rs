//! Study build only (cheap-counts-1230): counts changed relation rows by kind and logs every evaluation of the net with
//! the decision it was made for (docs/cheap-net-2026-12-30.md). One thread. Never to be merged.
#![allow(static_mut_refs)]
use crate::{Board, Move, PieceType};
use std::io::Write;

pub(crate) const NONE: i32 = i32::MAX;
pub(crate) const FIELDS: usize = 24;

#[derive(Clone, Copy, Default)]
pub(crate) struct Step {
    pub kind: u8,
    pub cap: u8,
    pub to_rel: u8,
    pub side: u8,
    pub from_to: u16,
    pub known: bool,
}
impl Step {
    pub(crate) fn new(b: &Board, mv: Move) -> Self {
        let p = b.squares[mv.from() as usize].unwrap();
        let cap = b.squares[mv.to() as usize].map_or(0, |q| q.kind as u8 + 1);
        let side = p.color as u8;
        Step {
            kind: p.kind as u8,
            cap: if mv.promotion().is_some() { 7 } else { cap },
            to_rel: if side == 0 { mv.to() } else { mv.to() ^ 56 },
            side,
            from_to: mv.from() as u16 * 64 + mv.to() as u16,
            known: true,
        }
    }
}

pub(crate) struct Diag {
    /// [gone, came, active][attacker kind][victim kind][same colour][twin that could be left out]
    pub rows: [[[[[u64; 2]; 2]; 6]; 6]; 3],
    pub updates: u64,
    pub rebuilds: u64,
    pub empty: u64,
    pub evals: u64,
    pub known: u64,
    /// The net's evaluation just made: raw, with stale relation sums, without relations, changed rows.
    pub last: Option<[i32; 4]>,
    pub changed: i32,
    pub steps: [Step; 256],
    pub raws: [i32; 256],
    pub rest: [(i32, i32); 256],
    pub step: [[[i16; 64]; 8]; 8],
    pub from_to: [[i16; 4096]; 2],
    pub out: Option<std::io::BufWriter<std::fs::File>>,
    pub every: u64,
    pub pending: Option<(u64, [i32; FIELDS])>,
    pub logged: u64,
    pub ablate: bool,
    pub sampled: u64,
    pub abl: [[f64; 3]; 64],
}
pub(crate) static mut D: Diag = Diag {
    rows: [[[[[0; 2]; 2]; 6]; 6]; 3],
    updates: 0,
    rebuilds: 0,
    empty: 0,
    evals: 0,
    known: 0,
    last: None,
    changed: 0,
    steps: [Step { kind: 0, cap: 0, to_rel: 0, side: 0, from_to: 0, known: false }; 256],
    raws: [NONE; 256],
    rest: [(0, 0); 256],
    step: [[[0; 64]; 8]; 8],
    from_to: [[0; 4096]; 2],
    out: None,
    every: 1,
    pending: None,
    logged: 0,
    ablate: false,
    sampled: 0,
    abl: [[0.0; 3]; 64],
};
pub(crate) fn d() -> &'static mut Diag {
    unsafe { &mut D }
}

const ONE: i32 = 16;
impl Diag {
    pub(crate) fn open(&mut self) {
        if let (None, Ok(p)) = (&self.out, std::env::var("DIAG_OUT")) {
            self.out = Some(std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(p).unwrap()));
        }
        self.ablate = std::env::var("DIAG_ABL").is_ok();
        if let Ok(e) = std::env::var("DIAG_EVERY") {
            self.every = e.parse().unwrap();
        }
    }
    pub(crate) fn predict(&self, ply: usize) -> i32 {
        if ply == 0 {
            return NONE;
        }
        let (s, parent) = (self.steps[ply & 255], self.raws[(ply - 1) & 255]);
        if !s.known || parent == NONE {
            return NONE;
        }
        let a = self.step[s.kind as usize][s.cap as usize][s.to_rel as usize] as i32;
        let b = self.from_to[s.side as usize][s.from_to as usize] as i32;
        let (sum, n) = self.rest[(ply - 1) & 255];
        -parent - (a * 54 + b * 38 + sum / (n + 1) * 48) / (64 * ONE)
    }
    pub(crate) fn note(&mut self, ply: usize, raw: i32) {
        self.raws[ply & 255] = raw;
        self.rest[ply & 255] = (0, 0);
        if ply == 0 || raw == NONE {
            return;
        }
        let (s, parent) = (self.steps[ply & 255], self.raws[(ply - 1) & 255]);
        if !s.known || parent == NONE {
            return;
        }
        let g = (-raw - parent).clamp(-600, 600) * ONE;
        let t = &mut self.step[s.kind as usize][s.cap as usize][s.to_rel as usize];
        let rest = g - *t as i32;
        *t += (rest / 32) as i16;
        let f = &mut self.from_to[s.side as usize][s.from_to as usize];
        *f += ((rest - *f as i32) / 16) as i16;
        let r = &mut self.rest[(ply - 1) & 255];
        *r = (r.0 + rest, r.1 + 1);
    }
    /// A node has its value. kind: 0 quiescence, 1 pruning allowed, 2 other full node; at `v >= hi` the node ends, at
    /// `v <= lo` only the bound is used (quiescence) or it goes there (razoring).
    pub(crate) fn node(&mut self, key: u64, ply: usize, kind: i32, depth: i32, lo: i32, hi: i32, v: i32, raw: i32) {
        if let Some((k, mut r)) = self.pending.take() {
            if k == key {
                r[18] = kind;
                r[19] = lo;
                r[20] = hi;
                r[21] = v;
            }
            self.write(&r);
        }
        if let Some(e) = self.last.take() {
            let r = self.record(ply, kind, depth, lo, hi, v, e, self.predict(ply));
            self.write(&r);
        } else {
            self.known += 1;
        }
        self.note(ply, raw);
    }
    fn record(&self, ply: usize, kind: i32, depth: i32, lo: i32, hi: i32, v: i32, e: [i32; 4], pred: i32) -> [i32; FIELDS] {
        let s = self.steps[ply & 255];
        let parent = if ply == 0 { NONE } else { self.raws[(ply - 1) & 255] };
        [kind, depth, lo, hi, v, e[0], e[1], e[2], pred, parent, e[3], s.cap as i32, s.kind as i32, ply as i32, 0, 0, 0, 0, -1, 0, 0, 0, 0, 0]
    }
    /// The look at a child before its search: the reduction is trimmed if `raw < t`.
    pub(crate) fn child(&mut self, key: u64, ply: usize, depth: i32, t: i32) {
        if let Some((_, r)) = self.pending.take() {
            self.write(&r);
        }
        if let Some(e) = self.last.take() {
            let r = self.record(ply, 3, depth, t - 1, t, e[0], e, self.predict(ply));
            self.pending = Some((key, r));
        }
    }
    fn write(&mut self, r: &[i32; FIELDS]) {
        self.logged += 1;
        if self.logged % self.every != 0 {
            return;
        }
        if let Some(o) = &mut self.out {
            let b: &[u8] = unsafe { std::slice::from_raw_parts(r.as_ptr() as *const u8, FIELDS * 4) };
            o.write_all(b).unwrap();
        }
    }
    pub(crate) fn finish(&mut self, nodes: u64) {
        if let Some(o) = &mut self.out {
            o.flush().unwrap();
        }
        eprintln!("DIAG nodes {nodes} evals {} updates {} rebuilds {} logged {} known {}", self.evals, self.updates, self.rebuilds, self.logged, self.known);
        for (g, t) in self.abl.iter().enumerate().filter(|(_, t)| t[0] > 0.0) {
            let n = self.sampled as f64;
            let name = match g {
                0..=59 => format!("{}>{}{}", b"PNBRQK"[g / 10] as char, b"PNBRQ"[g % 10 / 2] as char, ["x", "+"][g % 2]),
                60 => "guardRQ".into(),
                61 => "Nguard".into(),
                62 => "both".into(),
                _ => "K+".into(),
            };
            eprintln!("ABL {name} present {:.3} mean {:.1} sd {:.1}", t[0] / n, t[1] / n, (t[2] / n - (t[1] / n).powi(2)).sqrt());
        }
        for (w, name) in ["gone", "came", "active"].iter().enumerate() {
            for a in 0..6 {
                for v in 0..6 {
                    for c in 0..2 {
                        for t in 0..2 {
                            let n = self.rows[w][a][v][c][t];
                            if n > 0 {
                                eprintln!("ROW {name} {} {} {} {t} {n}", b"PNBRQK"[a] as char, b"PNBRQK"[v] as char, ["enemy", "own"][c]);
                            }
                        }
                    }
                }
            }
        }
    }
    /// One relation: codes and squares of attacker and victim.
    pub(crate) fn row(&mut self, what: usize, a: u8, s: usize, v: u8, t: usize) {
        let reach = |c: u8, from: usize, to: usize| crate::rel::reach(if c & 15 == 8 { 6 } else { (c & 7) as usize }, from) >> to & 1 == 1;
        let twin = a & 7 != PieceType::King as u8 && reach(v, t, s) && s > t;
        self.rows[what][(a & 7) as usize][(v & 7) as usize][((a ^ v) & 8 == 0) as usize][twin as usize] += 1;
    }
}
