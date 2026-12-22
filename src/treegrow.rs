//! Diagnostic only (branch diag-treegrow): where the tree's nodes go, by the
//! mechanisms on the path from the root. Never merge.
pub(crate) const FIRST: u8 = 0;
pub(crate) const FIRST_EXT: u8 = 1;
pub(crate) const NULL: u8 = 2;
pub(crate) const VERIF: u8 = 3;
pub(crate) const PROBCUT: u8 = 4;
pub(crate) const RE_ZW: u8 = 5;
pub(crate) const RE_PV: u8 = 6;
pub(crate) const REDUCED: u8 = 7;
pub(crate) const LATE: u8 = 8;
pub(crate) const QS: u8 = 9;
/// Mask bits: kinds 1..=8 use bit kind-1; bit 8 = a check extension on the path.
pub(crate) const CHECK_BIT: u16 = 1 << 8;

pub(crate) struct Diag {
    pub next: u8,
    pub mask: u16,
    pub last: u8,
    pub ext: u8,
    /// nodes by path mask, [quiescence]
    pub by_mask: Vec<[u64; 2]>,
    /// main-search nodes by entry kind, node type (pv/cut/all), remaining depth
    pub by_kind: Vec<u64>,
    /// nodes by the innermost special step, [quiescence]
    pub by_last: [[u64; 2]; 10],
    /// nodes by singular extensions on the path
    pub by_ext: [u64; 16],
    /// negamax TT status by remaining depth: none, shallower, deep-but-unusable, cutoff
    pub tt: [[u64; 4]; 32],
    /// nodes spent in aspiration windows that failed
    pub asp_fail: u64,
    pub handoff: u64,
    /// last outcome of a speculative search at (key, kind): (succeeded, depth, tries)
    pub memo: std::collections::HashMap<(u64, u8), (u8, i32, u32)>,
    /// (kind, nested, depth, outcome, previous outcome, cut node, margin bucket, tt bucket) -> (tries, nodes)
    pub spec: std::collections::BTreeMap<(u8, u8, i32, u8, u8, u8, i32, u8), (u64, u64)>,
}
impl Diag {
    pub fn new() -> Box<Self> {
        Box::new(Diag { next: 0, mask: 0, last: 0, ext: 0, by_mask: vec![[0; 2]; 512], by_kind: vec![0; 10 * 3 * 32],
            by_last: [[0; 2]; 10], by_ext: [0; 16], tt: [[0; 4]; 32], asp_fail: 0, handoff: 0, memo: Default::default(), spec: Default::default() })
    }
    #[inline]
    pub fn enter(&mut self, q: bool, pv: bool, cut: bool, depth: i32) -> (u16, u8, u8) {
        let saved = (self.mask, self.last, self.ext);
        let k = self.next;
        self.next = if q { QS } else { FIRST };
        if (1..=8).contains(&k) {
            self.mask |= 1 << (k - 1);
            self.last = k;
            if k == FIRST_EXT { self.ext += 1; }
        }
        self.by_mask[self.mask as usize][q as usize] += 1;
        self.by_last[self.last as usize][q as usize] += 1;
        self.by_ext[(self.ext as usize).min(15)] += 1;
        if !q {
            let t = if pv { 0 } else if cut { 1 } else { 2 };
            self.by_kind[(k as usize * 3 + t) * 32 + depth.clamp(0, 31) as usize] += 1;
        }
        saved
    }
    #[inline]
    pub fn leave(&mut self, s: (u16, u8, u8)) { (self.mask, self.last, self.ext) = s; }
    /// Call after a speculative search from this node; `outcome` 1 = paid off, 0 = did not.
    #[allow(clippy::too_many_arguments)]
    pub fn spec(&mut self, kind: u8, key: u64, depth: i32, outcome: u8, cut: bool, margin: i32, tt: u8, nodes: u64) {
        let nested = (self.mask & ((1 << (NULL - 1)) | (1 << (VERIF - 1)) | (1 << (PROBCUT - 1))) != 0) as u8;
        // previous: 0 never, 1 paid, 2 failed once, 3 failed more than once in a row
        let e = self.memo.entry((key, kind)).or_insert((0, 0, 0));
        let prev = match *e { (_, _, 0) => 0, (1, _, _) => 1, (_, _, 1) => 2, _ => 3 };
        *e = if outcome == 1 { (1, depth, 1) } else if e.0 == 1 { (0, depth, 1) } else { (0, depth, e.2 + 1) };
        let m = if margin < 0 { -1 } else if margin < 25 { 0 } else if margin < 50 { 1 } else if margin < 100 { 2 } else if margin < 200 { 3 } else { 4 };
        let s = self.spec.entry((kind, nested, depth, outcome, prev, cut as u8, m, tt)).or_insert((0, 0));
        s.0 += 1;
        s.1 += nodes;
    }
    pub fn print(&self, d: i32) {
        let m: Vec<String> = self.by_mask.iter().enumerate().filter(|(_, v)| v[0] + v[1] > 0)
            .map(|(i, v)| format!("[{i},{},{}]", v[0], v[1])).collect();
        println!("info string dg {{\"d\":{d},\"mask\":[{}],\"kind\":{:?},\"last\":{:?},\"ext\":{:?},\"tt\":{:?},\"asp\":{},\"handoff\":{},\"spec\":[{}]}}",
            m.join(","), self.by_kind, self.by_last, self.by_ext, self.tt, self.asp_fail, self.handoff,
            self.spec.iter().map(|(k, v)| format!("[{},{},{},{},{},{},{},{},{},{}]", k.0, k.1, k.2, k.3, k.4, k.5, k.6, k.7, v.0, v.1)).collect::<Vec<_>>().join(","));
    }
}
