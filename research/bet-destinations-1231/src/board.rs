//! Boards, plain attack sets and the literals, seen from one side with that side moving up.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Pos { pub bb: [[u64; 6]; 2], pub stm: u8 }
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
pub fn bishop(s: u32, o: u64) -> u64 { ray(s, o, 1, 1) | ray(s, o, 1, -1) | ray(s, o, -1, 1) | ray(s, o, -1, -1) }
pub fn rook(s: u32, o: u64) -> u64 { ray(s, o, 1, 0) | ray(s, o, -1, 0) | ray(s, o, 0, 1) | ray(s, o, 0, -1) }
fn up(mut b: u64) -> u64 { b |= b << 8; b |= b << 16; b | b << 32 }
fn down(mut b: u64) -> u64 { b |= b >> 8; b |= b >> 16; b | b >> 32 }
fn pawns_up(p: u64) -> u64 { (p & !A) << 7 | (p & !H) << 9 }
fn pawns_down(p: u64) -> u64 { (p & !A) >> 9 | (p & !H) >> 7 }

pub const NAMES: [&str; 46] = ["XP", "XN", "XB", "XR", "XQ", "XK", "Xmin", "Xall", "X2", "YP", "YN", "YB", "YR", "YQ", "YK", "Ymin", "Yall", "Y2", "E", "Xocc", "Yocc", "Xp", "Yp", "Xspan", "Yspan", "Kn", "Kb", "Kr", "Rays", "Xpass", "Ypass", "XnoPF", "YnoPF", "Xpush", "Ypush", "Xover", "Yover",
    // Not offered to the choice: men by kind, for the arm `rel`.
    "Ypn", "Yn", "Yb", "Yr", "Yq", "Xn", "Xb", "Xr", "Xq"];
pub const LITS: usize = 37;
pub const ALL: usize = 46;
pub const REG: usize = 6;

struct Side { fam: [u64; 6], all: u64, two: u64, each: [u64; 16], n: usize }
fn side(p: &[u64; 6], occ: u64, white: bool) -> Side {
    let mut s = Side { fam: [0; 6], all: 0, two: 0, each: [0; 16], n: 0 };
    let (mut each, mut n) = ([0; 16], 0);
    let mut add = |k: usize, m: u64| { s.two |= s.all & m; s.all |= m; s.fam[k] |= m };
    if white { add(0, (p[0] & !A) << 7); add(0, (p[0] & !H) << 9) } else { add(0, (p[0] & !A) >> 9); add(0, (p[0] & !H) >> 7) }
    for k in 1..6 {
        let mut x = p[k];
        while x != 0 {
            let q = x.trailing_zeros(); x &= x - 1;
            let m = match k { 1 => knight(1 << q), 2 => bishop(q, occ), 3 => rook(q, occ), 4 => bishop(q, occ) | rook(q, occ), _ => king(1 << q) };
            add(k, m); if n < 16 { each[n] = m; n += 1 }
        }
    }
    (s.each, s.n) = (each, n);
    s
}
/// Squares held only by one overloaded piece (no pawn): it alone guards two or more squares that the other side attacks and that hold a man or lie by the king.
fn over(s: &Side, o: &Side, occ: u64, king_: u64) -> u64 {
    let once = s.all & !s.two; let duty = once & o.all & (occ & !king_ | king(king_));
    s.each[..s.n].iter().fold(0, |m, a| if (a & duty).count_ones() > 1 { m | a & once } else { m })
}
/// The transforms of a mask: up, down, sideways, king step, knight step.
pub const STEPS: [&str; 5] = ["U", "D", "S", "K", "N"];
pub fn step(t: u8, m: u64) -> u64 { match t { 0 => m << 8, 1 => m >> 8, 2 => (m & !A) >> 1 | (m & !H) << 1, 3 => king(m), _ => knight(m) } }
/// The literals and regions of side X (0 = to move, 1 = the other), board turned so that X moves up.
pub fn literals(p: &Pos, x: usize) -> ([u64; ALL], [u64; REG]) {
    let me = p.stm as usize ^ x;
    let t = |b: u64| if me == 1 { b.swap_bytes() } else { b };
    let (a, b) = (p.bb[me].map(t), p.bb[me ^ 1].map(t));
    let (oa, ob) = (a.iter().fold(0, |m, v| m | v), b.iter().fold(0, |m, v| m | v));
    let occ = oa | ob;
    let (s, o) = (side(&a, occ, true), side(&b, occ, false));
    let (ka, kb) = (a[5].trailing_zeros() & 63, b[5].trailing_zeros() & 63);
    let passed = |mine: u64, theirs: u64, upw: bool| { // pawns with no enemy pawn before them on three files
        let front = if upw { down(theirs) >> 8 } else { up(theirs) << 8 };
        mine & !(front | (front & !A) >> 1 | (front & !H) << 1)
    };
    let files = |p: u64| up(down(p));
    let l = [
        s.fam[0], s.fam[1], s.fam[2], s.fam[3], s.fam[4], s.fam[5], s.fam[1] | s.fam[2], s.all, s.two,
        o.fam[0], o.fam[1], o.fam[2], o.fam[3], o.fam[4], o.fam[5], o.fam[1] | o.fam[2], o.all, o.two,
        !occ, oa, ob, a[0], b[0], up(pawns_up(a[0])), down(pawns_down(b[0])),
        knight(1 << kb), bishop(kb, occ), rook(kb, occ), bishop(kb, 0) | rook(kb, 0),
        up(passed(a[0], b[0], true)) << 8, down(passed(b[0], a[0], false)) >> 8, !files(a[0]), !files(b[0]),
        pawns_up(a[0] << 8 & !occ), pawns_down(b[0] >> 8 & !occ), over(&s, &o, oa, a[5]), over(&o, &s, ob, b[5]),
        b[0], b[1], b[2], b[3], b[4], a[1], a[2], a[3], a[4]];
    let near = |k: u32| { let r = king(1 << k) | 1 << k; king(r) | r };
    let centre = A << 2 | A << 3 | A << 4 | A << 5;
    let (zy, zx) = (near(kb), near(ka) & !near(kb));
    let rest = !(zy | zx);
    let far = !0u64 << 32;
    (l, [zy, zx, rest & far & centre, rest & far & !centre, rest & !far & centre, rest & !far & !centre])
}
pub fn hash(p: &Pos) -> u64 {
    let mut h = p.stm as u64;
    for x in p.bb.iter().flatten() { h = mix(h ^ x) }
    h
}
pub fn mix(mut z: u64) -> u64 { z = z.wrapping_add(0x9E37_79B9_7F4A_7C15); z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB); z ^ z >> 31 }
/// So many of the region's squares at random as there are in `l`, region by region.
pub fn scatter(l: u64, reg: &[u64; REG], seed: &mut u64) -> u64 {
    let mut out = 0;
    for &r in reg {
        let (mut need, mut left, mut x) = ((l & r).count_ones() as u64, r.count_ones() as u64, r);
        while need > 0 {
            *seed = mix(*seed);
            let b = x & x.wrapping_neg(); x ^= b;
            if ((*seed >> 32) * left) >> 32 < need { out |= b; need -= 1 }
            left -= 1;
        }
    }
    out
}
pub fn from_fen(f: &str) -> Pos {
    let mut p = Pos::default(); let mut w = f.split_whitespace();
    let (mut r, mut c) = (7i32, 0i32);
    for ch in w.next().unwrap().chars() {
        match ch { '/' => { r -= 1; c = 0 } '1'..='8' => c += ch as i32 - 48, _ => { let k = "pnbrqk".find(ch.to_ascii_lowercase()).unwrap(); p.bb[ch.is_ascii_lowercase() as usize][k] |= 1 << (r * 8 + c); c += 1 } }
    }
    p.stm = (w.next() == Some("b")) as u8; p
}
pub fn to_fen(p: &Pos) -> String {
    let mut s = String::new();
    for r in (0..8).rev() {
        let mut n = 0;
        for f in 0..8 {
            let b = 1u64 << (r * 8 + f);
            match (0..12).find(|i| p.bb[i / 6][i % 6] & b != 0) { None => n += 1, Some(i) => { if n > 0 { s += &n.to_string(); n = 0 } let c = "pnbrqk".as_bytes()[i % 6] as char; s.push(if i < 6 { c.to_ascii_uppercase() } else { c }) } }
        }
        if n > 0 { s += &n.to_string() }
        if r > 0 { s.push('/') }
    }
    s + if p.stm == 0 { " w - - 0 1" } else { " b - - 0 1" }
}
/// In check, and whether the side to move can win something at once: a hanging man, or a dearer one attacked by a cheaper.
pub fn tactical(p: &Pos) -> (bool, bool) {
    let (l, _) = literals(p, 0);
    let (me, you) = (p.stm as usize, p.stm as usize ^ 1);
    let t = |b: u64| if me == 1 { b.swap_bytes() } else { b };
    let b = p.bb[you].map(t); let men = l[20] & !b[5];
    let minor = l[1] | l[2];
    let win = l[7] & men & !l[16] | l[0] & (b[1] | b[2] | b[3] | b[4]) | minor & (b[3] | b[4]) | l[3] & b[4];
    (t(p.bb[me][5]) & l[16] != 0, win != 0)
}
