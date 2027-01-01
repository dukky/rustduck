//! Records of `bitlog.rs`, turned so that the side to move goes up, and the literals. Attack code first written for bet 5 (bet-destinations-1231).
const A: u64 = 0x0101_0101_0101_0101;
const H: u64 = A << 7;
pub fn knight(b: u64) -> u64 {
    let (l1, l2, r1, r2) = ((b & !A) >> 1, (b & !(A | A << 1)) >> 2, (b & !H) << 1, (b & !(H | H >> 1)) << 2);
    let (h1, h2) = (l1 | r1, l2 | r2);
    h1 << 16 | h1 >> 16 | h2 << 8 | h2 >> 8
}
pub fn king(b: u64) -> u64 { let h = (b & !A) >> 1 | (b & !H) << 1; let r = h | b; h | r << 8 | r >> 8 }
fn ray(s: u32, occ: u64, df: i32, dr: i32) -> u64 {
    let (mut f, mut r, mut m) = ((s % 8) as i32 + df, (s / 8) as i32 + dr, 0);
    while (0..8).contains(&f) && (0..8).contains(&r) { let b = 1u64 << (r * 8 + f); m |= b; if occ & b != 0 { break } f += df; r += dr }
    m
}
const DI: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const OR: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
pub fn bishop(s: u32, o: u64) -> u64 { DI.iter().fold(0, |m, d| m | ray(s, o, d.0, d.1)) }
pub fn rook(s: u32, o: u64) -> u64 { OR.iter().fold(0, |m, d| m | ray(s, o, d.0, d.1)) }
fn up(mut b: u64) -> u64 { b |= b << 8; b |= b << 16; b | b << 32 }
fn down(mut b: u64) -> u64 { b |= b >> 8; b |= b >> 16; b | b >> 32 }
fn pu(p: u64) -> u64 { (p & !A) << 7 | (p & !H) << 9 }
fn pd(p: u64) -> u64 { (p & !A) >> 9 | (p & !H) >> 7 }
fn each(mut b: u64, mut f: impl FnMut(u32)) { while b != 0 { f(b.trailing_zeros()); b &= b - 1 } }
fn over(b: u64, f: impl Fn(u32) -> u64) -> u64 { let mut m = 0; each(b, |s| m |= f(s)); m }

pub const NAMES: &[&str] = &[
    "XP", "XN", "XB", "XR", "XQ", "XK", "Xmin", "Xall", "YP", "YN", "YB", "YR", "YQ", "YK", "Ymin", "Yall", // two families of eight: reach
    "Xp", "Xn", "Xb", "Xr", "Xq", "Xk", "Xpc", "Xmen", "Yp", "Yn", "Yb", "Yr", "Yq", "Yk", "Ypc", "Ymen",   // two families: men
    "X2", "Y2", "Empty", "Xspan", "Yspan", "Xpass", "Ypass", "XnoPF", "YnoPF", "Xpush", "Ypush", "Xover", "Yover",
    "Kp", "Kn", "Kb", "Kr", "Rays", "Qn", "Qb", "Qr", "Rn", "Rb", "Un", "Ub", "Ur", "PonPc", "xKn", "xKb", "xKr",
    "Xpin", "Ypin", "Xdisc", "XdiscQ", "Xhang", "Yhang", "Xloose", "Yloose", "Last", "LastHits", "LastNear", "LastFrom",
    "Kzone", "xKzone", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "cfiles", "edge", "mid", "light", "Kside", "XQgone", "YQgone", "Xpassed", "Ypassed", "N2K", "Xbat", "YN2K",
];
pub const L: usize = 95;
/// Pawn literals only (use 14).
pub const PAWNS: &[&str] = &["XP", "YP", "Xp", "Yp", "Xspan", "Yspan", "Xpass", "Ypass", "XnoPF", "YnoPF", "r2", "r3", "r4", "r5", "r6", "r7", "cfiles", "edge", "mid", "light", "Xpassed", "Ypassed", "Xk", "Yk", "Kzone", "xKzone", "Kside"];

#[derive(Clone, Copy)]
pub struct Pos { pub b: [[u64; 6]; 2], pub last: Option<(u32, u32)> }
struct Side { fam: [u64; 6], all: u64, two: u64, each: Vec<u64> }
fn side(p: &[u64; 6], occ: u64, upw: bool) -> Side {
    let mut s = Side { fam: [0; 6], all: 0, two: 0, each: vec![] };
    let (l, r) = if upw { ((p[0] & !A) << 7, (p[0] & !H) << 9) } else { ((p[0] & !A) >> 9, (p[0] & !H) >> 7) };
    let mut add = |s: &mut Side, k: usize, m: u64| { s.two |= s.all & m; s.all |= m; s.fam[k] |= m };
    add(&mut s, 0, l); add(&mut s, 0, r);
    for k in 1..6 { each(p[k], |q| {
        let m = match k { 1 => knight(1 << q), 2 => bishop(q, occ), 3 => rook(q, occ), 4 => bishop(q, occ) | rook(q, occ), _ => king(1 << q) };
        add(&mut s, k, m); s.each.push(m);
    }) }
    s
}
/// Men (of `own`) standing alone between `t` and one of the line pieces given.
fn between(t: u32, own: u64, occ: u64, diag: u64, orth: u64) -> u64 {
    let mut m = 0;
    for (dirs, sl) in [(DI, diag), (OR, orth)] { for d in dirs {
        let a = ray(t, occ, d.0, d.1) & own;
        if a != 0 && ray(t, occ ^ a, d.0, d.1) & sl & !a != 0 { m |= a }
    } }
    m
}
impl Pos {
    /// The board seen by the other side.
    pub fn turned(&self) -> Pos {
        let t = |s: [u64; 6]| s.map(|m| m.swap_bytes());
        Pos { b: [t(self.b[1]), t(self.b[0])], last: self.last.map(|(f, t)| (f ^ 56, t ^ 56)) }
    }
    pub fn men(&self) -> u32 { self.b.iter().flatten().map(|m| m.count_ones()).sum() }
    pub fn literals(&self) -> [u64; L] {
        let (a, b) = (&self.b[0], &self.b[1]);
        let (oa, ob) = (a.iter().fold(0, |m, v| m | v), b.iter().fold(0, |m, v| m | v));
        let occ = oa | ob;
        let (s, o) = (side(a, occ, true), side(b, occ, false));
        let (ka, kb) = (a[5].trailing_zeros() & 63, b[5].trailing_zeros() & 63);
        let passed = |m: u64, t: u64, u: bool| { let f = if u { down(t) >> 8 } else { up(t) << 8 }; m & !(f | (f & !A) >> 1 | (f & !H) << 1) };
        let (xp, yp) = (passed(a[0], b[0], true), passed(b[0], a[0], false));
        let files = |p: u64| up(down(p));
        let ovl = |s: &Side, o: &Side, men: u64, k: u64| { let once = s.all & !s.two; let duty = once & o.all & (men & !k | king(k)); s.each.iter().fold(0, |m, a| if (a & duty).count_ones() > 1 { m | a & once } else { m }) };
        let near = |k: u32| { let r = king(1 << k) | 1 << k; king(r) | r };
        let (xh, yh) = (((a[1] | a[2]) & o.fam[0]) | (a[3] & (o.fam[0] | o.fam[1] | o.fam[2])) | (a[4] & (o.fam[0] | o.fam[1] | o.fam[2] | o.fam[3])),
                        ((b[1] | b[2]) & s.fam[0]) | (b[3] & (s.fam[0] | s.fam[1] | s.fam[2])) | (b[4] & (s.fam[0] | s.fam[1] | s.fam[2] | s.fam[3])));
        let (xl, yl) = (oa & !s.all & !a[5], ob & !o.all & !b[5]);
        let yu = yl & !b[0];
        let (mut last, mut lh, mut ln, mut lf) = (0, 0, 0, 0);
        if let Some((f, t)) = self.last {
            last = 1u64 << t; ln = king(last); lf = 1 << f;
            lh = match (0..6).find(|&k| b[k] & last != 0) { Some(0) => pd(last), Some(1) => knight(last), Some(2) => bishop(t, occ), Some(3) => rook(t, occ), Some(4) => bishop(t, occ) | rook(t, occ), Some(5) => king(last), _ => 0 };
        }
        let q = |m: u64, f: &dyn Fn(u32) -> u64| over(m, f);
        let bi = |s: u32| bishop(s, occ); let ro = |s: u32| rook(s, occ); let kn = |s: u32| knight(1 << s);
        let kf = kb % 8; let kside = (0..8).filter(|f| (*f as i32 - kf as i32).abs() <= 1).fold(0, |m, f| m | A << f);
        let xdq = over(b[4], |t| between(t, oa, occ, a[2] | a[4], a[3] | a[4]));
        let rk = |r: u32| 0xffu64 << (8 * r);
        [
            s.fam[0], s.fam[1], s.fam[2], s.fam[3], s.fam[4], s.fam[5], s.fam[1] | s.fam[2], s.all,
            o.fam[0], o.fam[1], o.fam[2], o.fam[3], o.fam[4], o.fam[5], o.fam[1] | o.fam[2], o.all,
            a[0], a[1], a[2], a[3], a[4], a[5], a[1] | a[2] | a[3] | a[4], oa,
            b[0], b[1], b[2], b[3], b[4], b[5], b[1] | b[2] | b[3] | b[4], ob,
            s.two, o.two, !occ, up(pu(a[0])), down(pd(b[0])), up(xp) << 8, down(yp) >> 8, !files(a[0]), !files(b[0]),
            pu(a[0] << 8 & !occ), pd(b[0] >> 8 & !occ), ovl(&s, &o, oa, a[5]), ovl(&o, &s, ob, b[5]),
            pd(1 << kb), knight(1 << kb), bishop(kb, occ), rook(kb, occ), bishop(kb, 0) | rook(kb, 0),
            q(b[4], &kn), q(b[4], &bi), q(b[4], &ro), q(b[3], &kn), q(b[3], &bi), q(yu, &kn), q(yu, &bi), q(yu, &ro), pd(b[1] | b[2] | b[3] | b[4]),
            knight(1 << ka), bishop(ka, occ), rook(ka, occ),
            between(ka, oa, occ, b[2] | b[4], b[3] | b[4]), between(kb, ob, occ, a[2] | a[4], a[3] | a[4]), between(kb, oa, occ, a[2] | a[4], a[3] | a[4]), xdq,
            xh, yh, xl, yl, last, lh, ln, lf, near(kb), near(ka),
            rk(0), rk(1), rk(2), rk(3), rk(4), rk(5), rk(6), A << 2 | A << 3 | A << 4 | A << 5, A | H, 0x0000_3c3c_3c3c_0000, 0x55aa_55aa_55aa_55aa, kside,
            if a[4] == 0 { !0 } else { 0 }, if b[4] == 0 { !0 } else { 0 }, xp, yp, knight(knight(1 << kb)), over(a[3] | a[4], |s| rook(s, occ)) & over(a[3] | a[4] | a[2], |s| rook(s, occ & !(a[3] | a[4]))), knight(knight(1 << ka)),
        ]
    }
}
pub const STEPS: [&str; 6] = ["", "U", "D", "S", "K", "N"];
pub fn step(t: u8, m: u64) -> u64 { match t { 0 => m, 1 => m << 8, 2 => m >> 8, 3 => (m & !A) >> 1 | (m & !H) << 1, 4 => king(m), _ => knight(m) } }

pub struct Rec { pub kind: u8, pub root: u32, pub p: Pos, pub x: [i32; 24], pub items: Vec<[i16; 12]> }
/// `dense`: 0 or 1 = only records with that mark (V), 2 = all.
pub fn read(path: &str, want: u8, max: usize, dense: i32) -> Vec<Rec> {
    use std::io::Read;
    let mut f = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(path).unwrap());
    let mut out = vec![]; let mut h = [0u8; 8 + 96 + 4 + 48]; let mut it = [0u8; 24];
    while out.len() < max && f.read_exact(&mut h).is_ok() {
        let i16_ = |i: usize| i16::from_le_bytes([h[i], h[i + 1]]);
        let stm = h[1] as usize;
        let mut b = [[0u64; 6]; 2];
        for i in 0..12 { let m = u64::from_le_bytes(h[8 + i * 8..16 + i * 8].try_into().unwrap()); b[(i / 6) ^ stm][i % 6] = if stm == 1 { m.swap_bytes() } else { m } }
        let flip = if stm == 1 { 56 } else { 0 };
        let pm = i16_(104) as u16;
        let last = (pm != 0).then(|| ((pm & 63) as u32 ^ flip, (pm >> 6 & 63) as u32 ^ flip));
        let mut x = [0i32; 24]; for i in 0..24 { x[i] = i16_(108 + 2 * i) as i32 }
        let mut items = vec![];
        for _ in 0..h[2] { if f.read_exact(&mut it).is_err() { return out } let mut y = [0i16; 12]; for i in 0..12 { y[i] = i16::from_le_bytes([it[2 * i], it[2 * i + 1]]) }
            let m = y[0] as u16; let (fr, to) = ((m & 63) ^ flip as u16, (m >> 6 & 63) ^ flip as u16); y[0] = (fr | to << 6 | m & 0x7000) as i16; items.push(y) }
        if h[0] == want && (dense == 2 || x[16] == dense) { out.push(Rec { kind: h[0], root: u32::from_le_bytes(h[4..8].try_into().unwrap()), p: Pos { b, last }, x, items }) }
    }
    out
}
