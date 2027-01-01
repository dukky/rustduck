//! Relation inputs (nets trained with `--rel full --rel-width N --rel-clip 127`, docs/net-inputs-1226.md on branch
//! net-inputs-1226): one feature per pair of pieces (A, V) where A's plain attack set (current occupancy, no x-rays, no
//! pins) holds V's square, by both colours, kinds and squares; V is no king. The rows go to the first `COLS / 2` neurons
//! of both halves of the accumulator, so into whole pair products. Squares and colours are seen from each perspective,
//! mirrored with its king; the king buckets do not apply.
//!
//! Their sums are kept apart from the accumulators (`Extra`) and added on the way to the activation: a change of king
//! bucket, which rebuilds an accumulator, leaves them alone. A position evaluated starts from the sums of the most
//! similar one of a few evaluated lately (`State::update`), above or below it or beside it in the tree, finds the
//! relations that went and came by comparing attack sets, square by square, and adds and subtracts their rows. If a
//! king is on the other half of the board there, its side starts instead from the last position that side rebuilt with
//! its king on this half (`State::entries`).
//!
//! The rows have a file of their own, `net/rel.bin` (empty for a net without relations; `scripts/net_pack.py` writes
//! it), all integers little-endian:
//!
//! - `RDRL`, a version byte (1), a byte for inputs on fewer columns (`EMBEDDED_NARROW`), the columns as u16 (256 or 512), the rows as u32 (`ROWS`), and the
//!   Adler-32 of its `nnue.bin` followed by the row bytes as u32: so no other net's rows are taken;
//! - `ROWS` rows of `COLS` signed bytes, -127 to 127, in the trainer's order; behind them, in this order, those the net
//!   was trained with: `--xray` (`xray`), `--pawn-pairs` (`pairs`), the facts of files (`hot`). Their number tells which
//!   (`kinds`).
//!
//! The joined form, `nnue.bin` directly followed by `rel.bin`, is what `EvalFile` and the Makefile's `EVALFILE=` take.
//! The embedded net decides about the build: without rows (`ON`) all of this compiles away, with rows their width is
//! `COLS`.

pub(crate) mod chosen;
pub(crate) mod direct;
pub(crate) mod pairs;
pub(crate) mod xray;

use crate::bitboard::{king_attacks, BoardBB};
#[cfg(not(target_feature = "avx2"))]
use crate::bitboard::{bishop_attacks, rook_attacks};
use crate::hugemem::HugeBuf;
use crate::movegen::ThreatMaps;
use crate::nnue::head::lane;
use crate::nnue::H;
use crate::Piece;

pub(crate) mod hot;

/// The embedded net's rows: `net/rel.bin`, or what follows the net in a joined `net/nnue.bin`; empty for none.
pub(crate) const EMBEDDED: &[u8] = {
    let own = include_bytes!("../net/rel.bin");
    match crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).1 {
        Some(tail) => {
            assert!(own.is_empty(), "net/nnue.bin holds relation rows and net/rel.bin is not empty");
            tail
        }
        None => own,
    }
};
/// Whether this build knows relations (tests always do).
pub(crate) const ON: bool = !EMBEDDED.is_empty() || cfg!(test);
/// The trainer's `--rel-width`: the embedded rows'.
pub(crate) const COLS: usize = if EMBEDDED.is_empty() { 512 } else { EMBEDDED[6] as usize | (EMBEDDED[7] as usize) << 8 };
const _: () = assert!(EMBEDDED.is_empty() || crate::nnue::HEAD && is_rows(EMBEDDED) && known_len(EMBEDDED.len(), COLS), "net/rel.bin: not relation rows, or cut short");
/// Header byte 5 of the embedded rows. Its low half: 0, or how many times 32 products the pawn pairs feed, if not all that
/// relations leave; with 8 more, the facts of files feed the columns behind them (`pairs::FACTS`), not the relations'. The
/// high half the same for the triples through a blocker, if not all that relations feed.
const EMBEDDED_NARROW: u8 = if EMBEDDED.is_empty() { 0 } else { EMBEDDED[5] };
const _: () = assert!((COLS == 256 || COLS == 512) && COLS <= H, "net/rel.bin: 256 or 512 columns");

const fn reach(kind: usize, s: usize) -> u64 {
    let (mut m, mut t) = (0u64, 0);
    let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    while t < 64 {
        let (df, dr) = ((t % 8) as i32 - f, (t / 8) as i32 - r);
        let (af, ar) = (df.abs(), dr.abs());
        let diag = af == ar && af > 0;
        let line = (af == 0) != (ar == 0);
        let on = match kind {
            0 => af == 1 && dr == 1 && r > 0 && r < 7,
            6 => af == 1 && dr == -1 && r > 0 && r < 7,
            1 => af * ar == 2,
            2 => diag,
            3 => line,
            4 => diag || line,
            _ => (diag || line) && af <= 1 && ar <= 1,
        };
        if on {
            m |= 1 << t;
        }
        t += 1;
    }
    m
}

/// (From, to) pairs of one colour's pieces on an empty board; there is a row for each of them, each colour and each of
/// the ten victims.
const PAIRS: usize = 3752;
pub(crate) const ROWS: usize = 2 * PAIRS * 10;
/// The rows of the embedded file: those and, in some nets, others behind them (pawn pairs, or the facts of files, `hot`).
const FILE_ROWS: usize = if EMBEDDED.len() < HEADER { ROWS } else { EMBEDDED[8] as usize | (EMBEDDED[9] as usize) << 8 | (EMBEDDED[10] as usize) << 16 };
/// Chosen pairs in the embedded file (`chosen`).
const CHOSEN: usize = 0;
/// What the embedded file holds.
const HAS: Kinds = match kinds(FILE_ROWS) {
    Some(k) => k,
    None => panic!("net/rel.bin: a number of rows that no set of inputs has"),
};
const MAGIC: [u8; 4] = *b"RDRL";
const HEADER: usize = 16;

/// Whether these bytes start as a file of rows does.
pub(crate) const fn is_rows(b: &[u8]) -> bool {
    b.len() >= HEADER && b[0] == MAGIC[0] && b[1] == MAGIC[1] && b[2] == MAGIC[2] && b[3] == MAGIC[3]
}

/// The kinds of rows in a file, in its order, the relations' first: through one blocker (`xray`), so many for pawn pairs
/// (`pairs`), the facts of files (`hot`).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Kinds {
    xray: bool,
    pairs: usize,
    files: bool,
}

/// What a file with this many rows holds: each combination has a number of its own.
const fn kinds(rows: usize) -> Option<Kinds> {
    let mut i = 0;
    while i < 12 {
        let k = Kinds { xray: i & 1 == 1, files: i & 2 == 2, pairs: [0, pairs::PAIRS[0], pairs::PAIRS[1]][i / 4] };
        if rows == ROWS + k.before_pairs() + k.pairs + if k.files { hot::FILES } else { 0 } {
            return Some(k);
        }
        i += 1;
    }
    None
}

impl Kinds {
    /// Rows between those of the relations and those of the pawn pairs.
    const fn before_pairs(self) -> usize {
        if self.xray { xray::ROWS } else { 0 }
    }
}

/// Whether a file of rows of `cols` columns can be this long: with any of `kinds`, or relations with pawn pairs for the
/// first layer (`direct`).
const fn known_len(bytes: usize, cols: usize) -> bool {
    if bytes == HEADER + ROWS * cols + direct::BYTES {
        return true;
    }
    if bytes < HEADER || (bytes - HEADER) % cols != 0 {
        return false;
    }
    match kinds((bytes - HEADER) / cols) {
        Some(k) => k.pairs == 0 || 2 * cols == H,
        None => false,
    }
}

/// Adler-32 (RFC 1950) of the parts one after the other.
fn adler32(parts: [&[u8]; 2]) -> u32 {
    const M: u32 = 65521;
    let (mut a, mut b) = (1u32, 0u32);
    for part in parts {
        // Blocks of 32 bytes, in 32 sums each, which compilers turn into vectors; the remainders are taken after 4 KB.
        let mut big = part.chunks_exact(4096);
        for block in &mut big {
            let (mut sum, mut before) = ([0u32; 32], [0u32; 32]);
            for x in block.chunks_exact(32) {
                for i in 0..32 {
                    before[i] += sum[i];
                    sum[i] += x[i] as u32;
                }
            }
            let mut to_b = 0u64;
            for i in 0..32 {
                to_b += 32 * before[i] as u64 + (32 - i as u64) * sum[i] as u64;
            }
            b = ((b as u64 + 4096 * a as u64 + to_b) % M as u64) as u32;
            a = (a + sum.iter().sum::<u32>()) % M;
        }
        for &x in big.remainder() {
            a = (a + x as u32) % M;
            b = (b + a) % M;
        }
    }
    b << 16 | a
}

/// Per attacker (`Codes`, colour 0 = the perspective's own) and its square: the squares it reaches on an empty board, and
/// the row of its first pair in the file, which has ten rows for each of these squares in turn (`VICTIM`).
#[derive(Clone, Copy)]
struct From {
    reach: u64,
    row: u32,
}
static FROM: [[From; 64]; 16] = {
    let mut t = [[From { reach: 0, row: 0 }; 64]; 16];
    let mut c = 0;
    while c < 2 {
        let (mut k, mut n) = (0, 0);
        while k < 6 {
            let mut s = 0;
            while s < 64 {
                let m = reach(if c == 1 && k == 0 { 6 } else { k }, s);
                t[c * 8 + k][s] = From { reach: m, row: ((c * PAIRS) as u32 + n) * 10 };
                n += m.count_ones();
                s += 1;
            }
            k += 1;
        }
        assert!(n as usize == PAIRS);
        c += 1;
    }
    t
};
/// Colour (0 = the perspective's own) * 5 + kind, by code.
const VICTIM: [u8; 16] = [0, 1, 2, 3, 4, 0, 0, 0, 5, 6, 7, 8, 9, 0, 0, 0];

/// The file's row of an attacker and a victim, seen from one perspective.
#[inline(always)]
pub(crate) fn file_row(code: usize, a: usize, victim: usize, v: usize) -> usize {
    let f = &FROM[code & 15][a & 63];
    f.row as usize + (f.reach & !(!0u64 << (v & 63))).count_ones() as usize * 10 + VICTIM[victim & 15] as usize
}

/// A part of an accumulator: what the relations add to one perspective. On x86 the lanes `0..COLS` (`lane`),
/// elsewhere the first `COLS / 2` lanes of both halves.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub(crate) struct Extra(pub(crate) [i16; COLS]);

impl Extra {
    pub(crate) const ZERO: Extra = Extra([0; COLS]);
    /// Lanes of the accumulator from the first on that the relations add to (x86; `Extra::at` for others).
    #[cfg(target_arch = "x86_64")]
    const LANES: usize = if ON { COLS } else { 0 };

    /// Where the lanes from `o` on lie in here, if they do.
    #[inline(always)]
    pub(crate) const fn at(o: usize) -> Option<usize> {
        if !ON {
            None
        } else if cfg!(target_arch = "x86_64") {
            if o < COLS { Some(o) } else { None }
        } else if o < COLS / 2 {
            Some(o)
        } else if o >= H / 2 && o < H / 2 + COLS / 2 {
            Some(o - H / 2 + COLS / 2)
        } else {
            None
        }
    }
}

/// What is added to one perspective's accumulator on the way to the activation: the sums of its relations, and on the
/// other lanes those of its pawn pairs (nets with them). `Copy`, and used only while both are alive: during one
/// evaluation (`NnueState::evaluate_board`), or in a test.
#[derive(Clone, Copy)]
pub(crate) struct Adds {
    pub(crate) rel: *const Extra,
    pub(crate) pairs: *const pairs::Part,
}

impl Adds {
    pub(crate) const ZERO: Adds = Adds { rel: &Extra::ZERO, pairs: &pairs::Part::ZERO };

    #[cfg(test)]
    pub(crate) fn of(rel: &Extra, pairs: &pairs::Part) -> Adds {
        Adds { rel, pairs }
    }

    /// What is added to the lanes from `o` on, if there is anything. `o` is a multiple of 16; a whole vector of 32 lanes
    /// lies in one part too if `o` is one of 32.
    #[inline(always)]
    pub(crate) fn at(self, o: usize) -> Option<*const i16> {
        if let Some(r) = Extra::at(o) {
            return Some((self.rel as *const i16).wrapping_add(r));
        }
        if !pairs::ON {
            return None;
        }
        pairs::Part::at(o).map(|r| (self.pairs as *const i16).wrapping_add(r))
    }

    /// For the x86 kernels, which go through the lanes 64 or 128 at a time (so no part has fewer than 128): `p` such that what is added to each lane `l`
    /// of the step that starts at `o` is at `p.add(l)`, or null for nothing. So a step chooses once, not every vector.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    pub(crate) fn step(self, o: usize) -> *const i16 {
        if o < Extra::LANES {
            self.rel as *const i16
        } else if pairs::ON && o < pairs::RIGHT + pairs::Part::LANES {
            (self.pairs as *const i16).wrapping_sub(pairs::RIGHT)
        } else {
            std::ptr::null()
        }
    }

    /// Adds this to an accumulator, or takes it `out` again: a copy of all lanes would cost more.
    #[inline(always)]
    pub(crate) fn to(self, acc: &mut [i16; H], out: bool) {
        const N: usize = pairs::Part::LANES / 2;
        for (o, v) in acc.chunks_exact_mut(N).enumerate() {
            let Some(p) = self.at(o * N) else { continue };
            // SAFETY: `N` lanes of a part start at each of these lanes.
            let x = unsafe { std::slice::from_raw_parts(p, N) };
            for (v, &x) in v.iter_mut().zip(x) {
                *v = if out { v.wrapping_sub(x) } else { v.wrapping_add(x) };
            }
        }
    }

    /// The accumulator with this added.
    #[allow(dead_code)]
    pub(crate) fn plus(self, acc: &[i16; H]) -> [i16; H] {
        let mut v = *acc;
        self.to(&mut v, false);
        v
    }
}

/// With AVX2 a row's bytes are read as 16-bit words: value `o + j` of 64 is the low byte of word `j`, plus 128, and
/// value `o + 32 + j` the high byte. So one addition per vector sums `low + 256 * high`, a shift and another one the
/// high bytes, and the low ones are what is left: fewer steps than widening every byte.
const WORDS: bool = cfg!(all(target_arch = "x86_64", target_feature = "avx2"));
const fn place(c: usize) -> usize {
    if WORDS { c / 64 * 64 + c % 32 * 2 + c % 64 / 32 } else { c }
}

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Line([u8; 64]);

/// The rows of an update, as the bytes of `Rows::w` they start at.
#[derive(Clone, Copy)]
struct Found<'a> {
    subs: &'a [u32],
    adds: &'a [u32],
}

#[derive(Clone)]
pub(crate) struct Rows {
    /// In the order of `row`.
    w: HugeBuf<Line>,
    hot: Option<Box<hot::Table>>,
    /// The rows for triples through one blocker, if the net has them.
    xray: Option<xray::Triples>,
    /// Those of the pawn pairs, if the net has them.
    pub(crate) pairs: Option<pairs::Pairs>,
    /// Those that feed the first layer.
    pub(crate) direct: Option<Box<direct::Direct>>,
    /// Chosen pairs, if the net has them; for measuring several lists.
    pub(crate) chosen: Vec<chosen::Chosen>,
}

/// Whether the rows are in our own order (`fast::row`), whose numbers vector code works out; else in the file's.
#[cfg(target_arch = "x86_64")]
fn own_order() -> bool {
    fast::enabled()
}

/// The first of the hot rows in `Rows` (`hot::JOINED`).
fn first_hot() -> usize {
    #[cfg(target_arch = "x86_64")]
    if own_order() {
        return fast::ROWS;
    }
    ROWS
}

/// Where a relation's row is in `Rows`.
fn row(code: usize, a: usize, victim: usize, v: usize) -> usize {
    #[cfg(target_arch = "x86_64")]
    if own_order() {
        return fast::row(code, a, victim, v);
    }
    file_row(code, a, victim, v)
}

impl Rows {
    /// The list of chosen pairs in use.
    #[inline(always)]
    pub(crate) fn chosen(&self) -> Option<&chosen::Chosen> {
        if chosen::MEASURE {
            return self.chosen.get(crate::pairbench::list());
        }
        self.chosen.first()
    }

    /// From a file of rows, which must belong to `net`. `slot(q)`: the place of the file's pair `q` in the engine's order.
    pub(crate) fn from_bytes(b: &[u8], net: &[u8], slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        // Rows of a narrow build are not for a wide one, nor the reverse: a file with pawn pairs says so.
        let int = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        if !is_rows(b) || b[4] != 1 || [7, 8, 15 << 4].iter().any(|m| b[5] & m != 0 && b[5] & m != EMBEDDED_NARROW & m) {
            return Err("relation rows: bad header".into());
        }
        let (cols, rows) = ((int(4) >> 16) as usize, int(8) as usize);
        let direct = rows == ROWS && b.len() == HEADER + rows * cols + direct::BYTES;
        if rows < ROWS || !direct && b.len() != HEADER + rows * cols || !known_len(b.len(), cols) {
            return Err(format!("relation rows: {} bytes with {rows} rows of {cols}, not {ROWS} rows alone or with those of other inputs", b.len()));
        }
        let has = kinds(rows).unwrap();
        for (missing, what) in [(has.files && !hot::HAVE && !pairs::FACTS, "the facts of files"), (has.xray && !xray::ON, "inputs through one blocker")] {
            if missing {
                return Err(format!("this engine was built without {what}, which the net has: build it with this net (make EVALFILE=...)"));
            }
        }
        if has.xray && b[5] >> 4 != EMBEDDED_NARROW >> 4 {
            return Err("inputs through a blocker on another number of columns than this engine was built for: build it with this net (make EVALFILE=...)".into());
        }
        if has.pairs > 0 && pairs::ON && b[5] & 7 != EMBEDDED_NARROW & 7 || has.files && b[5] & 8 != EMBEDDED_NARROW & 8 {
            return Err("pawn pairs on another number of columns than this engine was built for: build it with this net (make EVALFILE=...)".into());
        }
        if !ON || cols != COLS {
            let has = if ON { format!("rows of {COLS}") } else { "no relation inputs".into() };
            return Err(format!("relation rows of {cols} columns, but this engine was built with {has}: build it with this net (make EVALFILE=...)"));
        }
        if adler32([net, &b[HEADER..]]) != int(12) {
            return Err("relation rows: the checksum is not that of this net and these rows".into());
        }
        let b = &b[HEADER..];
        let slot_ref = &slot;
        // Where each byte of a row comes from.
        let mut from = [0usize; COLS];
        for j in 0..COLS {
            let q = slot(j % (COLS / 2));
            match Extra::at(lane(j / (COLS / 2) * (H / 2) + q)) {
                Some(c) => from[place(c)] = j,
                None => return Err("the neuron order takes a relation column out of its half's first".into()),
            }
        }
        #[cfg(target_arch = "x86_64")]
        let rows = if own_order() { fast::ROWS } else { ROWS };
        #[cfg(not(target_arch = "x86_64"))]
        let rows = ROWS;
        // SAFETY: all-zero is valid.
        let more = if hot::JOINED { hot::ROWS } else { 0 };
        let first_xray = (has.xray && xray::JOINED).then_some(rows + more);
        let first_chosen = rows + more + if first_xray.is_some() { xray::ROWS } else { 0 };
        let lists = chosen::measured();
        let mut w = unsafe { crate::nnue::head::hot_table::<Line>((first_chosen + lists.iter().map(|l| if l.width == COLS { 2 * l.ids.len() } else { 0 }).sum::<usize>()) * COLS / 64) };
        // SAFETY (below): as many bytes were allocated.
        let mut least = 0i8;
        if hot::JOINED {
            let to = &mut w[rows * COLS / 64..(rows + more) * COLS / 64];
            hot::zero(to);
            if has.files && hot::HAVE {
                for (i, row) in b[(ROWS + has.before_pairs() + has.pairs) * COLS..].chunks_exact(COLS).enumerate() {
                    for (p, &j) in from.iter().enumerate() {
                        if row[j] as i8 == i8::MIN {
                            return Err("relation rows: a value beyond -127 to 127".into());
                        }
                        to[i * COLS / 64 + p / 64].0[p % 64] = row[j] ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
                    }
                }
            }
        }
        // Those through a blocker: in the file's order.
        if let Some(first) = first_xray {
            for (to, src) in w[first * COLS / 64..].chunks_exact_mut(COLS / 64).zip(b[ROWS * COLS..].chunks_exact(COLS)) {
                for (p, &j) in from.iter().enumerate() {
                    least = least.min(src[j] as i8);
                    to[p / 64].0[p % 64] = src[j] ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
                }
            }
        }
        let bytes = unsafe { std::slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u8, rows * COLS) };
        for (code, reaches) in FROM.iter().enumerate() {
            for (a, f) in reaches.iter().enumerate() {
                for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                    for victim in [0, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
                        let (r, file) = (row(code, a, victim, v), file_row(code, a, victim, v));
                        let to: &mut [u8; COLS] = (&mut bytes[r * COLS..][..COLS]).try_into().unwrap();
                        let src: &[u8; COLS] = b[file * COLS..][..COLS].try_into().unwrap();
                        for (p, (to, &j)) in to.iter_mut().zip(&from).enumerate() {
                            let x = src[j];
                            least = least.min(x as i8);
                            *to = x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
                        }
                    }
                }
            }
        }
        if least == i8::MIN {
            return Err("relation rows: a value beyond -127 to 127".into());
        }
        let xray = match first_xray {
            Some(first) => Some(xray::Triples::Joined(first)),
            None if has.xray => Some(xray::Triples::narrow(&b[ROWS * COLS..][..xray::ROWS * COLS], slot_ref)?),
            None => None,
        };
        let chosen = chosen::compile(lists, &mut w, first_chosen)?;
        let (b, more) = if direct { b.split_at(ROWS * COLS) } else { (b, &[][..]) };
        if direct && !direct::ON {
            return Err("this engine was built without pawn pairs for the first layer, which the net has: build it with this net (make EVALFILE=...)".into());
        }
        let direct = direct.then(|| Box::new(direct::Direct::from_bytes(more)));
        let pairs = if has.pairs == 0 {
            None
        } else if pairs::ON {
            Some(pairs::Pairs::from_bytes(&b[(ROWS + has.before_pairs()) * COLS..][..(has.pairs + if pairs::FACTS && has.files { hot::FILES } else { 0 }) * COLS], has.pairs, slot)?)
        } else {
            return Err("this engine was built without pawn pairs, which the net has: build it with this net (make EVALFILE=...)".into());
        };
        Ok(Rows { w, hot: hot::ON.then(|| Box::new(hot::Table::zero())), xray, pairs, direct, chosen })
    }

    /// `dst = src - Σ subs + Σ adds` (wrapping).
    ///
    /// # Safety
    /// Both must be valid; they may be the same.
    #[inline(always)]
    unsafe fn sum(&self, src: *const Extra, dst: *mut Extra, l: Found) {
        let (w, src, dst) = (self.w.as_ptr() as *const u8, src as *const i16, dst as *mut i16);
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        if in_steps() && crate::nnue::head::kernels::pw512() == 0 {
            // SAFETY: as below.
            return unsafe { sum256::<COLS, true>(w, src, dst, l) };
        }
        // SAFETY: the rows are `COLS` bytes each (`Lists`).
        unsafe { sum::<COLS>(w, src, dst, l) }
    }
}

/// `dst = src - Σ subs + Σ adds` (wrapping) in `C` lanes, the rows at `w`.
///
/// # Safety
/// Both must be valid, and `C` bytes at each place of `l`; they may be the same.
#[inline(always)]
unsafe fn sum<const C: usize>(w: *const u8, src: *const i16, dst: *mut i16, l: Found) {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    // SAFETY: per the caller, and the CPU features are checked or the build's.
    unsafe {
        if crate::nnue::head::kernels::pw512() != 0 {
            sum512::<C>(w, src, dst, l)
        } else {
            sum256::<C, false>(w, src, dst, l)
        }
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: per the caller; NEON is baseline.
    unsafe {
        sum_neon::<C>(w, src, dst, l)
    }
    #[cfg(not(any(target_arch = "aarch64", all(target_arch = "x86_64", target_feature = "avx2"))))]
    // SAFETY: per the caller.
    unsafe {
        sum_plain::<C>(w, src, dst, l)
    }
}

/// `Rows::sum`, portable (tests: the reference).
#[allow(dead_code)]
unsafe fn sum_plain<const C: usize>(w: *const u8, src: *const i16, dst: *mut i16, l: Found) {
    // SAFETY: per the caller.
    let dst = unsafe {
        std::ptr::copy(src, dst, C);
        std::slice::from_raw_parts_mut(dst, C)
    };
    for (rows, sign) in [(l.adds, 1i16), (l.subs, -1)] {
        for &r in rows {
            // SAFETY: a row is `C` bytes.
            let r = unsafe { std::slice::from_raw_parts(w.add(r as usize), C) };
            for (c, d) in dst.iter_mut().enumerate() {
                let p = place(c);
                *d = d.wrapping_add(sign * (r[p] ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 }) as i8 as i16);
            }
        }
    }
}

/// Lines of a row in each walk of `sum256` over the rows.
const STEP: usize = if COLS == 512 { 3 } else { 2 };

/// Whether only the lines of the first walk over the new rows are requested while the relations are numbered, and each
/// walk requests those of the next (`sum256`). Whole rows are more lines than a Broadwell core can wait for at once, and
/// held up the numbers that follow: time a node -1.1 to -1.4%. On Zen 5 whole rows are better (+1.9% in steps).
/// Not with the AVX-512 lists: they request whole rows themselves.
#[inline(always)]
fn in_steps() -> bool {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    return crate::nnue::head::kernels::fewer_lines() && !fast::enabled();
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    false
}

/// Every row of a list. The pointer's origin is hidden, so the loop is not unrolled behind a branch on its length.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
macro_rules! each {
    ($w:ident, $rows:expr, $r:ident, $body:block) => {
        let (mut p, end) = ($rows.as_ptr(), $rows.as_ptr().add($rows.len()));
        while p != end {
            let $r = $w.add(*p as usize);
            $body
            p = p.add(1);
            std::arch::asm!("/* {0} */", inout(reg) p, options(pure, nomem, nostack, preserves_flags));
        }
    };
}

/// 256 columns (or 512) a walk over the rows.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[target_feature(enable = "avx512f,avx512bw")]
unsafe fn sum512<const C: usize>(w: *const u8, src: *const i16, dst: *mut i16, l: Found) {
    use std::arch::x86_64::*;
    // SAFETY: AVX-512BW is enabled; offsets stay below `C`.
    unsafe {
        let bias = _mm512_set1_epi16(((l.adds.len() as i32 - l.subs.len() as i32) * 128) as i16);
        for o in (0..C).step_by(64 * 8) {
            let mut all = [_mm512_setzero_si512(); 8];
            let mut hi = all;
            macro_rules! row {
                ($r:expr, $op:ident) => {
                    for q in 0..const { if C >= 512 { 8 } else { C / 64 } } {
                        let v = _mm512_load_si512($r.add(o + 64 * q) as *const __m512i);
                        all[q] = $op(all[q], v);
                        hi[q] = $op(hi[q], _mm512_srai_epi16::<8>(v));
                    }
                };
            }
            each!(w, l.adds, r, { row!(r, _mm512_add_epi16) });
            each!(w, l.subs, r, { row!(r, _mm512_sub_epi16) });
            for q in 0..const { if C >= 512 { 8 } else { C / 64 } } {
                let lo = _mm512_sub_epi16(_mm512_sub_epi16(all[q], _mm512_slli_epi16::<8>(hi[q])), bias);
                for (k, v) in [lo, hi[q]].into_iter().enumerate() {
                    let at = o + 64 * q + 32 * k;
                    let v = _mm512_add_epi16(v, _mm512_load_si512(src.add(at) as *const __m512i));
                    _mm512_store_si512(dst.add(at) as *mut __m512i, v);
                }
            }
        }
    }
}

/// As wide walks over the rows as there are registers for: 16 vectors in three walks.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[inline(never)]
unsafe fn sum256<const C: usize, const STEPS: bool>(w: *const u8, src: *const i16, dst: *mut i16, l: Found) {
    // SAFETY: per the caller; together the walks cover the columns.
    unsafe {
        if C == 512 {
            walk256::<0, 6, STEPS>(w, src, dst, l);
            walk256::<6, 5, STEPS>(w, src, dst, l);
            walk256::<11, 5, STEPS>(w, src, dst, l);
        } else {
            if C == 64 {
                walk256::<0, 2, STEPS>(w, src, dst, l);
            } else {
                walk256::<0, 4, STEPS>(w, src, dst, l);
            }
            if C == 256 {
                walk256::<4, 4, STEPS>(w, src, dst, l);
            }
        }
    }
}

/// Bytes `32 * FROM` to `32 * (FROM + N)` of the rows.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[inline(always)]
unsafe fn walk256<const FROM: usize, const N: usize, const STEPS: bool>(w: *const u8, src: *const i16, dst: *mut i16, l: Found) {
    use std::arch::x86_64::*;
    // SAFETY: AVX2 is enabled for the whole build; offsets stay in the row.
    unsafe {
        let bias = _mm256_set1_epi16(((l.adds.len() as i32 - l.subs.len() as i32) * 128) as i16);
        let mut all = [_mm256_setzero_si256(); N];
        let mut hi = all;
        macro_rules! row {
            ($r:expr, $op:ident) => {
                for q in 0..N {
                    let v = _mm256_load_si256($r.add(32 * (FROM + q)) as *const __m256i);
                    all[q] = $op(all[q], v);
                    hi[q] = $op(hi[q], _mm256_srai_epi16::<8>(v));
                }
            };
        }
        each!(w, l.adds, r, {
            if STEPS && FROM == 0 {
                prefetch::<STEP, { 2 * STEP }>(r);
            } else if STEPS && FROM + N < COLS / 32 {
                prefetch::<{ 2 * STEP }, { COLS / 64 }>(r);
            }
            row!(r, _mm256_add_epi16)
        });
        each!(w, l.subs, r, { row!(r, _mm256_sub_epi16) });
        for q in 0..N {
            let lo = _mm256_sub_epi16(_mm256_sub_epi16(all[q], _mm256_slli_epi16::<8>(hi[q])), bias);
            for (k, v) in [lo, hi[q]].into_iter().enumerate() {
                let at = (FROM + q) / 2 * 64 + (FROM + q) % 2 * 16 + 32 * k;
                let v = _mm256_add_epi16(v, _mm256_load_si256(src.add(at) as *const __m256i));
                _mm256_store_si256(dst.add(at) as *mut __m256i, v);
            }
        }
    }
}

/// 128 columns a walk over the rows, or 64.
#[cfg(target_arch = "aarch64")]
unsafe fn sum_neon<const C: usize>(w: *const u8, src: *const i16, dst: *mut i16, l: Found) {
    use std::arch::aarch64::*;
    // SAFETY: NEON is baseline; offsets stay below `C`.
    unsafe {
        for o in (0..C).step_by(const { if C >= 128 { 128 } else { 64 } }) {
            let mut v: [int16x8_t; 16] = std::array::from_fn(|q| if o + 8 * q < C { vld1q_s16(src.add(o + 8 * q)) } else { vdupq_n_s16(0) });
            for &r in l.adds {
                let r = w.add(r as usize);
                for q in 0..const { if C >= 128 { 8 } else { C / 16 } } {
                    let b = vld1q_s8(r.add(o + 16 * q) as *const i8);
                    v[2 * q] = vaddw_s8(v[2 * q], vget_low_s8(b));
                    v[2 * q + 1] = vaddw_high_s8(v[2 * q + 1], b);
                }
            }
            for &r in l.subs {
                let r = w.add(r as usize);
                for q in 0..const { if C >= 128 { 8 } else { C / 16 } } {
                    let b = vld1q_s8(r.add(o + 16 * q) as *const i8);
                    v[2 * q] = vsubw_s8(v[2 * q], vget_low_s8(b));
                    v[2 * q + 1] = vsubw_high_s8(v[2 * q + 1], b);
                }
            }
            for (q, v) in v.into_iter().enumerate().filter(|(q, _)| o + 8 * q < C) {
                vst1q_s16(dst.add(o + 8 * q), v);
            }
        }
    }
}

/// Start loading the lines `FROM` to `TO` of a row (elsewhere than on x86 always the whole row). A hint.
#[inline(always)]
fn prefetch<const FROM: usize, const TO: usize>(p: *const u8) {
    #[cfg(target_arch = "x86_64")]
    for i in FROM..TO {
        // SAFETY: a hint.
        unsafe { std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p.wrapping_add(64 * i) as *const i8) };
    }
    #[cfg(target_arch = "aarch64")]
    for i in 0..COLS / 128 {
        // SAFETY: PRFM is a hint; it never faults or writes memory.
        unsafe { std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) p.wrapping_add(128 * i), options(nostack, readonly, preserves_flags)) };
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    let _ = p;
}

/// By square: colour * 8 + kind; anything where there is no piece.
type Codes = [u8; 64];
const _: () = assert!(std::mem::size_of::<Option<Piece>>() == 2 && std::mem::offset_of!(Piece, color) == 0 && std::mem::offset_of!(Piece, kind) == 1);

#[inline(always)]
fn codes(b: &BoardBB, squares: &[Option<Piece>; 64], out: &mut Codes) {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        return unsafe { fast::codes(b, out) };
    }
    let _ = b;
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; a square is two bytes, colour and kind (asserted above).
    unsafe {
        use std::arch::x86_64::*;
        let k = _mm256_set1_epi16(i16::from_le_bytes([8, 1]));
        let two = |i: usize| _mm256_maddubs_epi16(_mm256_loadu_si256((squares.as_ptr() as *const __m256i).add(i)), k);
        for i in 0..2 {
            let v = _mm256_permute4x64_epi64::<0b11_01_10_00>(_mm256_packus_epi16(two(2 * i), two(2 * i + 1)));
            _mm256_storeu_si256((out.as_mut_ptr() as *mut __m256i).add(i), v);
        }
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: NEON is baseline; a square is two bytes, colour and kind (asserted above).
    unsafe {
        use std::arch::aarch64::*;
        for i in 0..4 {
            let v = vld2q_u8((squares.as_ptr() as *const u8).add(32 * i));
            vst1q_u8(out.as_mut_ptr().add(16 * i), vmlaq_u8(v.1, v.0, vdupq_n_u8(8)));
        }
    }
    #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
    for (c, p) in out.iter_mut().zip(squares) {
        *c = p.map_or(0, |p| p.color as u8 * 8 + p.kind as u8);
    }
}

/// A position evaluated, as far as the next update needs it.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Seen {
    /// Attack sets of the pieces by square. Empty squares hold anything.
    att: [u64; 64],
    /// For nets with rows through a blocker (`xray`): what each slider reaches without its first blockers.
    ext: xray::Reach,
    codes: Codes,
    occ: u64,
    /// What a relation can point at: all but the kings.
    victims: u64,
    /// Whether each perspective's king is on files e-h.
    mirror: [bool; 2],
    hot: hot::Facts,
    /// Bishops, rooks and queens, for the same nets.
    sliders: u64,
    /// For nets with chosen pairs: the men by code.
    boards: chosen::Boards,
}

// The facts of files fit where there was padding; builds without inputs through a blocker do not pay for them.
const _: () = assert!(hot::SETS > 1 || std::mem::size_of::<Seen>() == if xray::ON { 1152 } else { 640 } + if chosen::ON { 128 } else { 0 });

impl Seen {
    const EMPTY: Seen = Seen { att: [0; 64], ext: xray::NONE, codes: [0; 64], occ: 0, victims: 0, mirror: [false; 2], hot: hot::Facts::EMPTY, sliders: 0, boards: chosen::NONE };
}

/// The last two positions evaluated on a ply, and the sums of the later one, `seen[last]`.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Ply {
    sum: [Extra; 2],
    seen: [Seen; 2],
    last: usize,
}

impl Ply {
    const EMPTY: Ply = Ply { sum: [Extra::ZERO; 2], seen: [Seen::EMPTY; 2], last: 0 };

    #[inline(always)]
    fn last(&self) -> &Seen {
        &self.seen[self.last & 1]
    }
}

/// Rows to subtract and to add, as the bytes they start at: a position has at most 8 relations for each of 64 squares,
/// and as many triples through a blocker.
struct Lists {
    /// Per perspective: `gone` rows to subtract, then up to `n` those to add.
    row: [Side; 2],
    gone: usize,
    n: usize,
    /// The first of those to subtract (`ONCE`).
    first: usize,
    /// How many of chosen pairs go before them, and come after them (<< 32), per perspective.
    more: [u64; 2],
    work: chosen::Work,
    /// Those of triples that feed fewer columns, as the bytes in their own table.
    through: xray::Narrow,
}
/// One perspective's list, with room for chosen pairs on either side of the others, so that one pass takes them all, and
/// for those with a pass of their own behind.
#[repr(C)]
struct Side {
    before: [u32; MORE],
    row: [u32; ROOM],
    behind: [u32; 3 * MORE],
}
/// All pairs of 64 men, and one.
const MORE: usize = if chosen::ON { 2017 } else { 0 };

impl std::ops::Deref for Side {
    type Target = [u32; ROOM];
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.row
    }
}
impl std::ops::DerefMut for Side {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.row
    }
}

const LIST: usize = 8 * 64;
const ROOM: usize = if xray::ON { 4 } else { 2 } * LIST + 32;

impl Lists {
    fn new() -> HugeBuf<Self> {
        // SAFETY: all-zero is valid, and is an empty list.
        unsafe { if chosen::ON { crate::nnue::head::hot_table(1) } else { HugeBuf::zeroed(1) } }
    }
}

/// The relation sums of an `NnueState`, and what sides start from whose king crossed the middle.
pub(crate) struct State {
    /// One per ply of its stack.
    plies: HugeBuf<Ply>,
    /// `[perspective][king on files e-h]`: the last position the side was rebuilt for, and its sums.
    entries: Box<[[(Extra, Seen); 2]; 2]>,
    /// One. In a huge page, as it lies on many small ones.
    lists: HugeBuf<Lists>,
}

impl Clone for State {
    fn clone(&self) -> Self {
        State { plies: self.plies.clone(), entries: self.entries.clone(), lists: Lists::new() }
    }
}

impl State {
    /// `used`: whether the net has relations.
    pub(crate) fn new(used: bool) -> Self {
        let mut s = State {
            // SAFETY: no elements.
            plies: unsafe { HugeBuf::zeroed(0) },
            entries: Box::new([[(Extra::ZERO, Seen::EMPTY); 2]; 2]),
            lists: Lists::new(),
        };
        if used {
            s.grow(8);
        }
        s
    }

    #[cold]
    fn grow(&mut self, n: usize) {
        // SAFETY: all-zero is a valid `Ply` (squares hold pieces), and the new ones are overwritten.
        let mut more = unsafe { HugeBuf::<Ply>::zeroed(n) };
        more[..self.plies.len()].copy_from_slice(&self.plies);
        more[self.plies.len()..].fill(Ply::EMPTY);
        self.plies = more;
    }

    /// Both perspectives' sums of ply `top`, once `update` has worked them out.
    #[inline(always)]
    pub(crate) fn sums(&self, top: usize) -> &[Extra; 2] {
        &self.plies[top].sum
    }

    /// `movegen::threat_maps` for colour `by` of ply `top`, whose board is `b`, once `update` has worked it out.
    #[inline(always)]
    pub(crate) fn maps(&self, b: &BoardBB, top: usize, by: usize) -> ThreatMaps {
        let (att, p) = (&self.plies[top].last().att, &b.pieces[by]);
        let union = |mut x: u64| {
            let mut m = 0;
            while x != 0 {
                m |= att[x.trailing_zeros() as usize];
                x &= x - 1;
            }
            m
        };
        let pawn = if by == 0 { (p[0] << 7) & NOT_H | (p[0] << 9) & NOT_A } else { (p[0] >> 9) & NOT_H | (p[0] >> 7) & NOT_A };
        let king = if p[5] == 0 { 0 } else { king_attacks(p[5].trailing_zeros() as usize) };
        let minor = pawn | union(p[1] | p[2]);
        let rook = minor | union(p[3]);
        ThreatMaps { pawn, minor, rook, all: rook | union(p[4]) | king }
    }

    /// Works out ply `top`, whose board is `b`. `known`: the last ply below it whose sums are those of its board, if
    /// any. `mirror`: whether each perspective's king is on files e-h.
    #[inline(never)]
    pub(crate) fn update(&mut self, rows: &Rows, b: &BoardBB, squares: &[Option<Piece>; 64], top: usize, known: Option<usize>, mirror: [bool; 2]) {
        // One more than there are plies: `base` looks at the one above, too.
        if top + 1 >= self.plies.len() {
            self.grow(2 * (top + 2));
        }
        let plies = self.plies.as_mut_ptr();
        // SAFETY (this and the uses below): `top`, `top + 1` and `known` are plies of the stack; nothing else refers to
        // them, and what is written, `new` and the sums of `top`, is read only as `Rows::sum` allows.
        let ply = unsafe { plies.add(top) };
        let new = unsafe { &mut (*ply).seen[((*ply).last & 1) ^ 1] };
        new.occ = b.occ[0] | b.occ[1];
        new.victims = new.occ & !(b.pieces[0][5] | b.pieces[1][5]);
        codes(b, squares, &mut new.codes);
        new.mirror = mirror;
        // Start from the position with fewer squares changed: the last one known below, or the last one on this ply.
        let (mut from, mut old) = unsafe { (ply as *const Ply, &(*ply).seen[(*ply).last & 1]) };
        let mut at = changed(old, new);
        if let Some(k) = known {
            let below = &self.plies[k];
            let than = changed(below.last(), new);
            if than.count_ones() < at.count_ones() {
                (from, old, at) = (below, below.last(), than);
            }
        }
        let flip = [0, 1].map(|p| if mirror[p] { 7 } else { 0 } ^ if p == 1 { 56 } else { 0 });
        let l = &mut self.lists[0];
        let pairs = if chosen::ON { rows.chosen() } else { None };
        let alone = pairs.is_some_and(|c| c.alone);
        if let Some(c) = pairs {
            chosen::boards(b, &mut new.boards);
            c.prepare(old, new, at, [0, 1].map(|p| old.mirror[p] == mirror[p]), mirror, &mut l.work);
        }
        if alone {
            find::<false>(b, old, at, new, flip, l, rows);
            (l.gone, l.n) = (0, 0);
        } else {
            find::<true>(b, old, at, new, flip, l, rows);
        }
        if let (true, Some(x)) = (xray::ON, &rows.xray) {
            xray::sliders(b, new);
            xray::diff(rows, x, old, new, at, flip, l);
        }
        if hot::ON {
            hot::facts(b, new);
            if hot::JOINED {
                hot::join(old, new, l);
            }
        }
        let same = [0, 1].map(|p| old.mirror[p] == mirror[p]);
        if same != [false; 2] {
            if let Some(c) = pairs {
                c.diff(rows.w.as_ptr() as *const u8, l);
            }
            for p in 0..2 {
                if same[p] {
                    unsafe { l.apply(rows, p, &raw const (*from).sum[p], &raw mut (*ply).sum[p]) };
                    if let (true, Some(h)) = (hot::ON, &rows.hot) {
                        unsafe { h.step(old, new, p, &raw mut (*ply).sum[p]) };
                    }
                }
            }
            // After the relations' for both sides: these rows are on their way from memory meanwhile.
            if let Some(c) = pairs.filter(|c| !c.joined()) {
                for p in 0..2 {
                    if same[p] {
                        unsafe { c.apply(l, p, &raw mut (*ply).sum[p]) };
                    }
                }
            }
        }
        for p in 0..2 {
            if !same[p] {
                crate::cold_path();
                let (sum, seen) = &mut self.entries[p][mirror[p] as usize];
                if alone {
                    (l.gone, l.n) = (0, 0);
                } else {
                    differences(seen, new, flip, l, rows);
                }
                if let Some(c) = pairs {
                    c.prepare(seen, new, changed(seen, new), [p == 0, p == 1], mirror, &mut l.work);
                    c.diff(rows.w.as_ptr() as *const u8, l);
                }
                if let (true, Some(x)) = (xray::ON, &rows.xray) {
                    xray::diff(rows, x, seen, new, changed(seen, new), flip, l);
                }
                if hot::JOINED {
                    hot::join(seen, new, l);
                }
                unsafe {
                    l.apply(rows, p, sum, sum);
                    if let Some(c) = pairs.filter(|c| !c.joined()) {
                        c.apply(l, p, sum);
                    }
                    if let (true, Some(h)) = (hot::ON, &rows.hot) {
                        h.step(seen, new, p, sum);
                    }
                    (*ply).sum[p] = *sum;
                }
                *seen = *new;
            }
        }
        unsafe { (*ply).last ^= 1 };
    }
}

impl Lists {
    /// `to = from` with this list's changes, for perspective `p`. Safe as `Rows::sum`.
    #[inline(always)]
    unsafe fn apply(&self, rows: &Rows, p: usize, from: *const Extra, to: *mut Extra) {
        if crate::pairbench::COUNTING {
            // SAFETY: one thread.
            unsafe { crate::pairbench::RELATIONS += (self.n - self.first) as u64 };
        }
        let (subs, adds) = self.row[p][..self.n].split_at(self.gone);
        let subs = if once() { &subs[self.first..] } else { subs };
        let c = if chosen::ON { rows.chosen() } else { None };
        let (mut subs, mut adds) = (subs, adds);
        if let Some(c) = c.filter(|c| c.joined()) {
            let [gone, came] = [self.more[p] as u32 as usize, (self.more[p] >> 32) as usize];
            assert!(gone <= MORE && came <= MORE);
            let row = &raw const self.row[p] as *const u32;
            // SAFETY: both lie in `Side`, and `diff` wrote them.
            unsafe {
                subs = std::slice::from_raw_parts(row.add(MORE - gone), gone + self.gone);
                adds = std::slice::from_raw_parts(row.add(MORE + self.gone), self.n - self.gone + came);
            }
        }
        // SAFETY: per the caller.
        unsafe { rows.sum(from, to, Found { subs, adds }) };

        if let (true, false, Some(x)) = (xray::ON, xray::JOINED, &rows.xray) {
            // SAFETY: as above.
            unsafe { self.through.apply(x, p, to) };
        }
    }

    /// Once the vector code has found the rows: starts loading those to add. Those to subtract were added not long ago:
    /// 98% of them are among the last 512 rows used, against 70% of the others.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn listed(&mut self, rows: &Rows) {
        assert!(self.gone <= self.n && self.n <= 2 * LIST);
        let w = rows.w.as_ptr() as *const u8;
        for row in &self.row {
            row.row[self.gone..self.n].iter().for_each(|&at| prefetch::<0, { COLS / 64 }>(w.wrapping_add(at as usize)));
        }
    }
}

const NOT_A: u64 = !0x0101_0101_0101_0101;
const NOT_H: u64 = !0x8080_8080_8080_8080;

/// The relations of `old` that `new` lacks and the reverse, into `l`, with the rows to add on their way from memory;
/// `at`: where the two boards differ. A relation whose victim or attacker was replaced by another piece is in both.
/// Fills `new.att` (see there) on the way: a set can only have changed if it held a square that did, so the others are
/// copied, and their pieces have the same relations.
#[inline(always)]
fn find<const LIST: bool>(b: &BoardBB, old: &Seen, at: u64, new: &mut Seen, flip: [usize; 2], l: &mut Lists, rows: &Rows) {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        unsafe { fast::find::<LIST>(b, old, at, new, flip, l) };
        if LIST {
            l.listed(rows);
        }
        return;
    }
    let _ = b;
    let untouched = copy_untouched(&old.att, &mut new.att, at);
    differences_plain::<true, LIST>(old, new, at, old.occ & !untouched | at, flip, l, rows);
}

/// `new = old`, sets by square, both 32-byte aligned; returns the squares whose set holds none of `at`.
#[inline(always)]
#[allow(clippy::needless_return)]
fn copy_untouched(old: &[u64; 64], new: &mut [u64; 64], at: u64) -> u64 {
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; 16 vectors are the 64 sets.
    return unsafe {
        use std::arch::x86_64::*;
        let (from, to) = (old.as_ptr() as *const __m256i, new.as_mut_ptr() as *mut __m256i);
        let (at, mut m) = (_mm256_set1_epi64x(at as i64), 0u64);
        let none = |i: usize| {
            let v = _mm256_load_si256(from.add(i));
            _mm256_store_si256(to.add(i), v);
            _mm256_castsi256_ps(_mm256_cmpeq_epi64(_mm256_and_si256(v, at), _mm256_setzero_si256()))
        };
        for i in 0..8 {
            // Sets 0 1 4 5 2 3 6 7 of a rank.
            let rank = _mm256_movemask_ps(_mm256_shuffle_ps::<0b10_00_10_00>(none(2 * i), none(2 * i + 1)));
            // Turned, not shifted into place: one instruction for any place.
            m = (m | rank as u32 as u64).rotate_right(8);
        }
        let swap = (m >> 2 ^ m) & 0x0C0C_0C0C_0C0C_0C0C;
        m ^= swap ^ swap << 2;
        m
    };
    #[cfg(target_arch = "aarch64")]
    // SAFETY: NEON is baseline; 32 vectors are the 64 sets.
    return unsafe {
        use std::arch::aarch64::*;
        let (from, to) = (old.as_ptr(), new.as_mut_ptr());
        let at = vdupq_n_u64(at);
        let sixteen = |i: usize| {
            let one = |j: usize| {
                let v = vld1q_u64(from.add(i + 2 * j));
                vst1q_u64(to.add(i + 2 * j), v);
                vmovn_u64(vtstq_u64(v, at))
            };
            let four = |j: usize| vmovn_u32(vcombine_u32(one(j), one(j + 1)));
            let eight = |j: usize| vmovn_u16(vcombine_u16(four(j), four(j + 2)));
            vcombine_u8(eight(0), eight(4))
        };
        !bits([sixteen(0), sixteen(16), sixteen(32), sixteen(48)])
    };
    #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
    return {
        *new = *old;
        (0..64).fold(0, |m, s| m | ((old[s] & at == 0) as u64) << s)
    };
}

/// `find` for two boards whose attack sets are both known.
fn differences(old: &Seen, new: &mut Seen, flip: [usize; 2], l: &mut Lists, rows: &Rows) {
    let at = changed(old, new);
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        unsafe { fast::differences(old, new, at, flip, l) };
        return l.listed(rows);
    }
    differences_plain::<false, true>(old, new, at, old.occ | new.occ, flip, l, rows);
}

/// One bit for each of 64 bytes that are all ones or all zeros.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn bits(v: [std::arch::aarch64::uint8x16_t; 4]) -> u64 {
    use std::arch::aarch64::*;
    // SAFETY: NEON is baseline.
    unsafe {
        let w = vld1q_u8([1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128].as_ptr());
        let a = vpaddq_u8(vandq_u8(v[0], w), vandq_u8(v[1], w));
        let b = vpaddq_u8(vandq_u8(v[2], w), vandq_u8(v[3], w));
        let c = vpaddq_u8(a, b);
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(c, c)))
    }
}

/// The squares whose piece changed.
#[inline(always)]
fn changed(old: &Seen, new: &Seen) -> u64 {
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build.
    let m = unsafe {
        use std::arch::x86_64::*;
        let half = |i: usize| {
            let p = |s: &Codes| _mm256_loadu_si256((s.as_ptr() as *const __m256i).add(i));
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(p(&old.codes), p(&new.codes))) as u32 as u64
        };
        !(half(0) | half(1) << 32)
    };
    #[cfg(target_arch = "aarch64")]
    // SAFETY: NEON is baseline.
    let m = unsafe {
        use std::arch::aarch64::*;
        let q = |i: usize| vceqq_u8(vld1q_u8(old.codes.as_ptr().add(16 * i)), vld1q_u8(new.codes.as_ptr().add(16 * i)));
        !bits([q(0), q(1), q(2), q(3)])
    };
    #[cfg(not(any(target_feature = "avx2", target_arch = "aarch64")))]
    let m = (0..64).fold(0, |m, s| m | ((old.codes[s] != new.codes[s]) as u64) << s);
    // The byte of an empty square means nothing.
    m & (old.occ & new.occ) | (old.occ ^ new.occ)
}

/// Measuring: relations of two men that attack each other count once.
#[inline(always)]
fn once() -> bool {
    chosen::MEASURE && crate::pairbench::once()
}

/// `look`: the squares of all pieces whose relations may differ. `SETS`: works out their attack sets first.
#[inline(always)]
fn differences_plain<const SETS: bool, const LIST: bool>(old: &Seen, new: &mut Seen, at: u64, look: u64, flip: [usize; 2], l: &mut Lists, rows: &Rows) {
    // What went and what came, by attacker. Branches on whether something did, or on the kind of a piece, are hard to
    // predict: appended always and counted if so, and one way for all kinds.
    let (mut gone, mut came, mut lost) = (Changes::new(), Changes::new(), 0);
    let mut x = look;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let on = |board: u64| (board >> s & 1).wrapping_neg();
        if SETS {
            let code = new.codes[s] as usize & 15;
            let slides = SLIDES[code] as usize;
            #[cfg(target_feature = "avx2")]
            let far = crate::bitboard::slider_attacks(s, slides, new.occ);
            #[cfg(not(target_feature = "avx2"))]
            let far = if slides & 1 != 0 { bishop_attacks(s, new.occ) } else { 0 } | if slides & 2 != 0 { rook_attacks(s, new.occ) } else { 0 };
            new.att[s] = far | STEPS[code][s];
        }
        if !LIST {
            continue;
        }
        let was = old.att[s] & old.victims & on(old.occ);
        let is = new.att[s] & new.victims & on(new.occ);
        let stays = was & is & !at & on(!at);
        gone.add(was ^ stays, old.codes[s], s);
        lost += (was ^ stays).count_ones() as usize;
        came.add(is ^ stays, new.codes[s], s);
    }
    if !LIST {
        return;
    }
    // What came first: its rows load while the numbers of the others are worked out.
    if once() {
        l.n = if in_steps() { came.rows::<STEP, true, false>(new, flip, l, lost, rows) } else { came.rows::<{ COLS / 64 }, true, false>(new, flip, l, lost, rows) };
        l.first = gone.rows::<0, true, true>(old, flip, l, lost, rows);
    } else {
        l.n = if in_steps() { came.rows::<STEP, false, false>(new, flip, l, lost, rows) } else { came.rows::<{ COLS / 64 }, false, false>(new, flip, l, lost, rows) };
        gone.rows::<0, false, false>(old, flip, l, 0, rows);
    }
    l.gone = lost;
}

/// Attack sets of pawns, knights and kings by code and square, none for the others.
static STEPS: [[u64; 64]; 16] = {
    let mut t = [[0; 64]; 16];
    let mut s = 0;
    while s < 64 {
        // `reach` has no pawns on the first and last rank.
        t[0][s] = reach(0, s);
        t[8][s] = reach(6, s);
        (t[1][s], t[9][s]) = (reach(1, s), reach(1, s));
        (t[5][s], t[13][s]) = (reach(5, s), reach(5, s));
        s += 1;
    }
    t
};
/// By code: 1 for bishops, 2 rooks, 3 queens.
const SLIDES: [u8; 16] = [0, 0, 1, 2, 3, 0, 0, 0, 0, 0, 1, 2, 3, 0, 0, 0];

/// What an attacker lost or gained.
#[repr(C)]
#[derive(Clone, Copy)]
struct Change {
    victims: u64,
    /// Its place in `FROM_BYTE`, as white sees it.
    from: u32,
}

struct Changes {
    of: [std::mem::MaybeUninit<Change>; 65],
    n: usize,
}

/// By code and perspective: what the victim adds to the byte a row starts at.
const BY_VICTIM: [[u32; 2]; 16] = {
    let mut t = [[0; 2]; 16];
    let mut i = 0;
    while i < 16 {
        t[i] = [VICTIM[i] as u32 * COLS as u32, VICTIM[i ^ 8] as u32 * COLS as u32];
        i += 1;
    }
    t
};

/// `FROM` with the byte its first row starts at.
static FROM_BYTE: [From; 16 * 64] = {
    let mut t = [From { reach: 0, row: 0 }; 16 * 64];
    let mut i = 0;
    while i < 16 * 64 {
        let f = FROM[i / 64][i % 64];
        t[i] = From { reach: f.reach, row: f.row * COLS as u32 };
        i += 1;
    }
    t
};

impl Changes {
    #[inline(always)]
    fn new() -> Self {
        Changes { of: [const { std::mem::MaybeUninit::uninit() }; 65], n: 0 }
    }

    #[inline(always)]
    fn add(&mut self, victims: u64, code: u8, s: usize) {
        let from = (code as u32 & 15) << 6 | s as u32;
        // SAFETY: `differences_plain` adds at most one entry for each of 64 squares.
        unsafe { self.of.get_unchecked_mut(self.n) }.write(Change { victims, from });
        self.n += (victims != 0) as usize;
    }

    /// The rows (`file_row`) of all of them, from place `n` of the lists on; returns the place after them. `LOAD`: starts
    /// loading so many lines of each (elsewhere than on x86 whole rows, if any). A number at a time: vectors would have to
    /// wait for what is written here piece by piece.
    #[inline(always)]
    fn rows<const LOAD: usize, const ONCE: bool, const DOWN: bool>(&mut self, seen_: &Seen, flip: [usize; 2], l: &mut Lists, mut n: usize, rows: &Rows) -> usize {
        assert!(n <= LIST);
        let codes = &seen_.codes;
        // Black sees the other colour, and the board turned.
        let seen = [flip[0], flip[1] | 8 << 6];
        let w = rows.w.as_ptr() as *const u8;
        // SAFETY: the first `self.n` entries were written, and entry `self.n` is written here, `self.n` being at most 64. A
        // set in them is not empty, and has at most 8 squares, so there is room in the lists.
        unsafe {
            self.of.get_unchecked_mut(self.n).write(Change { victims: 0, from: 0 });
            let mut e = self.of.as_ptr() as *const Change;
            let mut left = (*e).victims;
            while left != 0 {
                let v = left.trailing_zeros() as usize;
                let victim = &BY_VICTIM[codes[v] as usize & 15];
                let n_now = if DOWN { n.wrapping_sub(1) } else { n };
                for p in 0..2 {
                    let f = &FROM_BYTE[((*e).from as usize ^ seen[p]) & (16 * 64 - 1)];
                    let nth = (f.reach & !(!0u64 << (v ^ flip[p] & 63))).count_ones();
                    let at = f.row + nth * 10 * COLS as u32 + victim[p];
                    *l.row.get_unchecked_mut(p).get_unchecked_mut(n_now) = at;
                    if LOAD != 0 {
                        prefetch::<0, LOAD>(w.wrapping_add(at as usize));
                    }
                }
                // Two that attack each other count once, from the lower square. A king is attacked by none here.
                let a = (*e).from as usize;
                let twice = ONCE && (v < (a & 63)) & (seen_.att[v] >> (a & 63) & 1 == 1) & (a >> 6 & 7 != 5);
                if DOWN {
                    n -= !twice as usize;
                } else {
                    n += !twice as usize;
                }
                left &= left - 1;
                // On to the next attacker, without a branch.
                e = e.add((left == 0) as usize);
                left |= (*e).victims & ((left == 0) as u64).wrapping_neg();
            }
        }
        n
    }
}

#[cfg(target_arch = "x86_64")]
mod fast {
    use super::*;
    use std::arch::x86_64::*;

    /// Ice Lake, Zen 4 and later. `RUSTDUCK_NO_AVX512` turns it off with the other AVX-512 kernels.
    #[inline(always)]
    pub(super) fn enabled() -> bool {
        static HAVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *HAVE.get_or_init(|| {
            crate::nnue::avx512::enabled()
                && is_x86_feature_detected!("avx512bw")
                && is_x86_feature_detected!("avx512vl")
                && is_x86_feature_detected!("avx512vbmi")
                && is_x86_feature_detected!("avx512vbmi2")
                && is_x86_feature_detected!("gfni")
                && is_x86_feature_detected!("bmi2")
                && is_x86_feature_detected!("popcnt")
                && crate::env_var("REL_PLAIN").is_err()
        })
    }

    #[repr(C, align(64))]
    pub(super) struct A<T>(pub(super) T);
    static SQ: A<[u8; 64]> = {
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = i as u8;
            i += 1;
        }
        A(t)
    };
    /// Reverses the bytes of each quadword (the ranks of a board).
    static RANKS: A<[u8; 64]> = {
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = (i % 16 ^ 7) as u8;
            i += 1;
        }
        A(t)
    };
    /// The diagonal with `rank - file` = index mod 16, and the antidiagonal with `rank + file` = index.
    static DIAG: A<[[u64; 16]; 2]> = {
        let mut t = [[0; 16]; 2];
        let mut s = 0;
        while s < 64 {
            let (f, r) = (s % 8, s / 8);
            t[0][(16 + r - f) % 16] |= 1 << s;
            t[1][r + f] |= 1 << s;
            s += 1;
        }
        A(t)
    };
    /// `super::codes`, from the bitboards: loads of many squares would wait for the stores of a move just made.
    #[target_feature(enable = "avx512f,avx512bw")]
    #[inline]
    pub(super) unsafe fn codes(b: &BoardBB, out: &mut Codes) {
        let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
        let set = |x: i8| _mm512_set1_epi8(x);
        let (n, r, q, k) = (both(1), both(3), both(4), both(5));
        let v = _mm512_maskz_mov_epi8(n | r | k, set(1));
        let v = unsafe { plus(v, both(2) | r, 2) };
        let v = unsafe { plus(v, q | k, 4) };
        let v = unsafe { plus(v, b.occ[1], 8) };
        // SAFETY (all): the features are enabled; `out` is 64 bytes.
        unsafe { _mm512_storeu_si512(out.as_mut_ptr() as *mut __m512i, v) };
    }

    /// `v`, plus `x` in the bytes `m`.
    #[target_feature(enable = "avx512f,avx512bw")]
    #[inline]
    unsafe fn plus(v: __m512i, m: u64, x: i8) -> __m512i {
        _mm512_mask_add_epi8(v, m, v, _mm512_set1_epi8(x))
    }

    /// `super::find`, eight pieces at a time.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,avx512vbmi2,gfni,bmi1,bmi2,popcnt,lzcnt")]
    pub(super) unsafe fn find<const LIST: bool>(b: &BoardBB, old: &Seen, at: u64, new: &mut Seen, flip: [usize; 2], l: &mut Lists) {
        // SAFETY: the features are enabled; the tables and the sets are 64-byte aligned, squares are below 64.
        unsafe {
            let load = |p: *const u8| _mm512_load_si512(p as *const __m512i);
            let set = |x: u64| _mm512_set1_epi64(x as i64);
            let mut touched = 0u64;
            for r in 0..8 {
                let v = _mm512_load_si512(old.att.as_ptr().add(8 * r) as *const __m512i);
                _mm512_store_si512(new.att.as_mut_ptr().add(8 * r) as *mut __m512i, v);
                // Turned, not shifted into place: the compiler would collect eight masks in a vector.
                touched = (touched | _mm512_test_epi64_mask(v, set(at)) as u64).rotate_right(8);
            }
            // The squares to look at, and by those in order: which hold what.
            let look = touched & old.occ | at;
            let n = look.count_ones();
            let of = |m: u64| _pext_u64(m, look);
            let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
            let (white, black, knights, kings) = (of(b.pieces[0][0]), of(b.pieces[1][0]), of(both(1)), of(both(5)));
            let (diag, ortho) = (of(both(2) | both(4)), of(both(3) | both(4)));
            let (before, after, still) = (of(old.occ), of(new.occ), of(!at));
            let mut squares = _mm512_maskz_compress_epi8(look, load(SQ.0.as_ptr()));
            let mut sets = std::mem::MaybeUninit::<Sets>::uninit();
            let sets = &mut *sets.as_mut_ptr();
            _mm512_store_si512(sets.squares.as_mut_ptr() as *mut __m512i, squares);
            let ranks = load(RANKS.0.as_ptr());
            // Mirrors every rank: bit i of each byte to bit 7 - i.
            let mirror = |v| _mm512_gf2p8affine_epi64_epi8::<0>(v, set(0x8040_2010_0804_0201));
            let turn = |v| _mm512_shuffle_epi8(v, ranks);
            let line = |t: &[u64; 16], i| {
                let p = t.as_ptr() as *const u8;
                _mm512_permutex2var_epi64(load(p), i, load(p.add(64)))
            };
            let mut any = [0u64; 2];
            let mut i = 0;
            loop {
                let of = |m: u64| (m >> i) as u8;
                let sq = _mm512_cvtepu8_epi64(_mm512_castsi512_si128(squares));
                let (f, r) = (_mm512_and_si512(sq, set(7)), _mm512_srli_epi64::<3>(sq));
                let bit = _mm512_sllv_epi64(set(1), sq);
                let free = _mm512_andnot_si512(bit, set(new.occ));
                // As `bitboard::along`: taking the piece's bit from the blockers changes the squares up to the first
                // one; with the squares of the line in reverse order the same finds those below.
                macro_rules! along {
                    ($line:expr, $rev:expr) => {{
                        let line = $line;
                        let x = _mm512_and_si512(free, line);
                        let up = _mm512_sub_epi64(x, bit);
                        let down = $rev(_mm512_sub_epi64($rev(x), $rev(bit)));
                        // (up ^ down) & line
                        _mm512_ternarylogic_epi64::<0b0010_1000>(up, down, line)
                    }};
                }
                let a0 = along!(line(&DIAG.0[0], _mm512_sub_epi64(r, f)), turn);
                let a1 = along!(line(&DIAG.0[1], _mm512_add_epi64(r, f)), turn);
                let a2 = along!(_mm512_sllv_epi64(set(!NOT_A), f), turn);
                let a3 = along!(_mm512_sllv_epi64(set(0xff), _mm512_andnot_si512(set(7), sq)), mirror);
                // The squares other pieces reach from c3, moved; the two files none of them reaches hold what wrapped.
                let jumps = set(0x0000_000A_1100_110A);
                let jumps = _mm512_mask_mov_epi64(jumps, of(white), set(0x0A00_0000));
                let jumps = _mm512_mask_mov_epi64(jumps, of(black), set(0x0A00));
                let jumps = _mm512_mask_mov_epi64(jumps, of(kings), set(0x0E0A_0E00));
                let from = set(18);
                let near = _mm512_mask_blend_epi64(_mm512_test_epi64_mask(sq, set(4)), set(0x3F3F_3F3F_3F3F_3F3F), set(0xFCFC_FCFC_FCFC_FCFC));
                let (up, down) = (_mm512_sllv_epi64(jumps, _mm512_sub_epi64(sq, from)), _mm512_srlv_epi64(jumps, _mm512_sub_epi64(from, sq)));
                // (up | down) & near
                let mut a = _mm512_maskz_ternarylogic_epi64::<0b1010_1000>(of(knights | white | black | kings), up, down, near);
                a = _mm512_mask_ternarylogic_epi64::<0b1111_1110>(a, of(diag), a0, a1);
                a = _mm512_mask_ternarylogic_epi64::<0b1111_1110>(a, of(ortho), a2, a3);
                _mm512_mask_i64scatter_epi64::<8>(new.att.as_mut_ptr() as *mut _, of(after), sq, a);
                let was = _mm512_mask_i64gather_epi64::<8>(_mm512_setzero_si512(), of(before), sq, old.att.as_ptr() as *const _);
                let (was, is) = (_mm512_and_si512(was, set(old.victims)), _mm512_and_si512(a, set(new.victims)));
                sets.put(i, was, is, of(still), at, &mut any);
                i += 8;
                if i >= n as usize {
                    break;
                }
                crate::cold_path();
                squares = _mm512_alignr_epi64::<1>(squares, squares);
            }
            if LIST {
                list(sets, any, old, new, flip, l);
            }
        }
    }

    /// Attackers by number: their squares, and what each lost and gained.
    #[repr(C, align(64))]
    struct Sets {
        of: [[u64; 64]; 2],
        squares: [u8; 64],
    }

    impl Sets {
        /// Attackers `i` to `i + 7`: the victims they had and have, and which of them `still` stand there.
        #[target_feature(enable = "avx512f,avx512dq")]
        #[inline]
        unsafe fn put(&mut self, i: usize, was: __m512i, is: __m512i, still: u8, at: u64, any: &mut [u64; 2]) {
            // was & is & !at.
            let stays = _mm512_maskz_ternarylogic_epi64::<0b0100_0000>(still, was, is, _mm512_set1_epi64(at as i64));
            for (k, v) in [was, is].into_iter().enumerate() {
                let v = _mm512_andnot_si512(stays, v);
                // SAFETY: `i` is at most 56.
                unsafe { _mm512_store_si512(self.of[k].as_mut_ptr().add(i) as *mut __m512i, v) };
                any[k] |= (_mm512_test_epi64_mask(v, v) as u64) << i;
            }
        }
    }

    /// Our own order of the rows: a row's number from sums and small tables. By code: the first pair of an attacker, the
    /// logarithm of the places for each square it can stand on, and which bits of the victim's direction and distance
    /// make up the place; bit 15 for the pieces that make single steps (`STEP`), the others have `slide`.
    pub(super) const FIRST: A<[u16; 32]> = A({
        let mut t = [0; 32];
        let (mut i, mut n) = (0, 0);
        while i < 16 {
            t[i] = n;
            if i % 8 < 6 {
                n += 64 << LOG.0[i];
            }
            i += 1;
        }
        t
    });
    pub(super) const ROWS: usize = (FIRST.0[13] as usize + (64 << LOG.0[13])) * 10;
    pub(super) const LOG: A<[u16; 32]> = A([1, 3, 4, 4, 5, 3, 0, 0, 1, 3, 4, 4, 5, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub(super) const BITS: A<[u16; 32]> = A({
        let mut t = [0; 32];
        let mut i = 0;
        while i < 16 {
            t[i] = (1 << LOG.0[i]) - 1 | if matches!(i % 8, 0 | 1 | 5) { 1 << 15 } else { 0 };
            i += 1;
        }
        t
    });
    const VICTIMS: A<[u16; 32]> = A({
        let mut t = [0; 32];
        let mut i = 0;
        while i < 16 {
            t[i] = VICTIM[i] as u16;
            i += 1;
        }
        t
    });
    /// Two bits for a difference of files or ranks (& 7): different for those of a king's step, and for those of a
    /// knight's jump.
    pub(super) const PART: [u8; 16] = [2, 1, 2, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    /// By `PART` of the files | `PART` of the ranks << 2: a number below 8, different for all steps of a king and for all
    /// of a knight; odd for those of a pawn to the right.
    pub(super) const STEPS_BY_PARTS: [u8; 16] = [4, 5, 0, 4, 6, 7, 1, 5, 2, 3, 0, 0, 6, 7, 0, 0];
    /// The same by `ranks up & 7 | files right & 7`, 3 bits each.
    const STEP: A<[u8; 64]> = A({
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = STEPS_BY_PARTS[(PART[i % 8] | PART[i / 8] << 2) as usize];
            i += 1;
        }
        t
    });

    /// What `numbers` works out for one relation and one perspective.
    pub(super) fn row(code: usize, a: usize, victim: usize, v: usize) -> usize {
        let (df, dr) = ((v % 8).wrapping_sub(a % 8), (v / 8).wrapping_sub(a / 8));
        let place = if BITS.0[code] >> 15 != 0 {
            STEP.0[(dr & 7) * 8 | df & 7] as usize
        } else if dr == 0 {
            v % 8
        } else {
            v / 8 + if df == 0 { 8 } else if df == dr { 16 } else { 24 }
        };
        (FIRST.0[code] as usize + (a << LOG.0[code]) + (place & (BITS.0[code] & 31) as usize)) * 10 + VICTIM[victim] as usize
    }

    /// The rows of `n` relations of attackers on the squares `a` with victims on `v` (their first 64), the first `gone` of
    /// them on the old board; to entry `to` on of the lists.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,bmi1,bmi2,popcnt,lzcnt")]
    #[inline]
    #[allow(clippy::too_many_arguments)]
    unsafe fn numbers(a: __m512i, v: __m512i, n: usize, gone: usize, old: &Codes, new: &Codes, flip: [usize; 2], l: &mut Lists, to: usize) {
        assert!(n <= 64 && to + n <= 2 * LIST);
        let halves = [(_mm512_castsi512_si256(a), _mm512_castsi512_si256(v)), (_mm512_extracti64x4_epi64::<1>(a), _mm512_extracti64x4_epi64::<1>(v))];
        // SAFETY: the features are enabled; the lists have room for `n` entries rounded up to 32.
        unsafe {
            const LOW: u64 = 0x5555_5555_5555_5555;
            let load = |p: *const u8| _mm512_loadu_si512(p as *const __m512i);
            let word = |t: &A<[u16; 32]>, i| _mm512_permutexvar_epi16(i, _mm512_load_si512(t.0.as_ptr() as *const __m512i));
            let set = |x: u16| _mm512_set1_epi16(x as i16);
            let (old, new) = (load(old.as_ptr()), load(new.as_ptr()));
            for (i, (a, v)) in halves.into_iter().enumerate() {
                let i = 32 * i;
                if i >= n {
                    break;
                }
                let (a, v) = (_mm512_cvtepu8_epi16(a), _mm512_cvtepu8_epi16(v));
                let was = _bzhi_u64(LOW, 2 * gone.saturating_sub(i).min(32) as u32);
                let code = |s| _mm512_mask_permutexvar_epi8(_mm512_maskz_permutexvar_epi8(LOW, s, new), was, s, old);
                let (attacker, victim) = (code(a), code(v));
                for p in 0..2 {
                    let turn = |s| _mm512_xor_si512(s, set(flip[p] as u16));
                    let (a, v) = (turn(a), turn(v));
                    let seen = |c| _mm512_xor_si512(c, set(8 * p as u16));
                    let (attacker, victim) = (seen(attacker), seen(victim));
                    let file = |s| _mm512_and_si512(s, set(7));
                    let (vf, vr) = (file(v), _mm512_srli_epi16::<3>(v));
                    let (df, dr) = (_mm512_sub_epi16(vf, file(a)), _mm512_sub_epi16(vr, _mm512_srli_epi16::<3>(a)));
                    let step = _mm512_or_si512(_mm512_slli_epi16::<3>(file(dr)), file(df));
                    let step = _mm512_maskz_permutexvar_epi8(LOW, step, _mm512_load_si512(STEP.0.as_ptr() as *const __m512i));
                    let place = _mm512_mask_mov_epi16(set(24), _mm512_cmpeq_epi16_mask(df, dr), set(16));
                    let place = _mm512_mask_mov_epi16(place, _mm512_testn_epi16_mask(df, df), set(8));
                    let place = _mm512_mask_mov_epi16(_mm512_or_si512(place, vr), _mm512_testn_epi16_mask(dr, dr), vf);
                    let bits = word(&BITS, attacker);
                    let place = _mm512_and_si512(_mm512_mask_mov_epi16(place, _mm512_movepi16_mask(bits), step), bits);
                    let pair = _mm512_add_epi16(_mm512_add_epi16(word(&FIRST, attacker), _mm512_sllv_epi16(a, word(&LOG, attacker))), place);
                    let victim = word(&VICTIMS, victim);
                    for (h, (pair, victim)) in [
                        (_mm512_castsi512_si256(pair), _mm512_castsi512_si256(victim)),
                        (_mm512_extracti64x4_epi64::<1>(pair), _mm512_extracti64x4_epi64::<1>(victim)),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        // pair * 10 + victim.
                        let both = _mm512_or_si512(_mm512_cvtepu16_epi32(pair), _mm512_slli_epi32::<16>(_mm512_cvtepu16_epi32(victim)));
                        let row = _mm512_madd_epi16(both, _mm512_set1_epi32(1 << 16 | 10));
                        let at = l.row[p].as_mut_ptr().add(to + i + 16 * h);
                        _mm512_storeu_si512(at as *mut __m512i, _mm512_slli_epi32::<{ COLS.trailing_zeros() }>(row));
                    }
                }
            }
        }
    }

    /// `super::differences`, a rank at a time.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,avx512vbmi2,bmi1,bmi2,popcnt,lzcnt")]
    pub(super) unsafe fn differences(old: &Seen, new: &Seen, at: u64, flip: [usize; 2], l: &mut Lists) {
        // SAFETY: the features are enabled; all loads are of whole arrays' eighths.
        unsafe {
            let mut sets = std::mem::MaybeUninit::<Sets>::uninit();
            let sets = &mut *sets.as_mut_ptr();
            sets.squares = SQ.0;
            let mut any = [0u64; 2];
            for r in 0..8 {
                let get = |p: &Seen| {
                    let v = _mm512_load_si512(p.att.as_ptr().add(8 * r) as *const __m512i);
                    _mm512_maskz_and_epi64((p.occ >> (8 * r)) as u8, v, _mm512_set1_epi64(p.victims as i64))
                };
                sets.put(8 * r, get(old), get(new), (!at >> (8 * r)) as u8, at, &mut any);
            }
            list(sets, any, old, new, flip, l);
        }
    }

    /// The rows of all pairs in `sets`, into `l`; `any`: which of the sets are not empty.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,avx512vbmi2,bmi1,bmi2,popcnt,lzcnt")]
    #[inline]
    unsafe fn list(sets: &Sets, any: [u64; 2], old: &Seen, new: &Seen, flip: [usize; 2], l: &mut Lists) {
        // SAFETY: the features are enabled.
        unsafe {
            // The pairs of squares, those of the old board first, put together in registers: loads that straddle fresh
            // stores would wait for all of them to leave the store queue.
            let squares = _mm512_load_si512(SQ.0.as_ptr() as *const __m512i);
            let zero = _mm512_setzero_si512();
            let (mut a, mut v) = (zero, zero);
            // Of those: listed already, how many since, and how many of these are gone.
            let (mut to, mut n, mut gone) = (0, 0, 0);
            l.gone = 0;
            for k in 0..2 {
                let mut x = any[k];
                while x != 0 {
                    let s = x.trailing_zeros() as usize & 63;
                    x &= x - 1;
                    let set = sets.of[k][s];
                    // At most eight: a piece attacks no more occupied squares.
                    let m = set.count_ones() as usize;
                    if n + m > 64 {
                        crate::cold_path();
                        numbers(a, v, n, if k == 0 { n } else { gone }, &old.codes, &new.codes, flip, l, to);
                        (to, n, gone) = (to + n, 0, 0);
                    }
                    let places = _bzhi_u64(!0, m as u32) << n;
                    v = _mm512_mask_expand_epi8(v, places, _mm512_maskz_compress_epi8(set, squares));
                    a = _mm512_mask_mov_epi8(a, places, _mm512_set1_epi8(sets.squares[s] as i8));
                    n += m;
                }
                if k == 0 {
                    gone = n;
                    l.gone = to + n;
                }
            }
            numbers(a, v, n, gone, &old.codes, &new.codes, flip, l, to);
            l.n = to + n;
        }
    }
}

#[cfg(test)]
/// Both perspectives' sums of a board, from nothing and from the definition of the rows.
pub(crate) fn from_scratch(rows: &Rows, b: &crate::Board) -> [Extra; 2] {
    let at = |s: usize| b.squares[s].map(|p| (p.color as usize, p.kind as usize));
    let mut out = [Extra::ZERO; 2];
    for (p, out) in out.iter_mut().enumerate() {
        let king = b.bb.pieces[p][5].trailing_zeros() as usize;
        let flip = if p == 1 { 56 } else { 0 } ^ if king & 7 >= 4 { 7 } else { 0 };
        if hot::JOINED {
            assert!(hot::SETS == 1, "only the facts of files are defined here");
            for i in tests::files_by_walking(b, p) {
                let src = *out;
                let one = Found { subs: &[], adds: &[((first_hot() + i) * COLS) as u32] };
                // SAFETY: two valid sums.
                unsafe { sum_plain::<COLS>(rows.w.as_ptr() as *const u8, src.0.as_ptr(), out.0.as_mut_ptr(), one) };
            }
        }
        if let Some(x) = &rows.xray {
            x.add_by_walking(rows, b, p, out);
        }
        if let Some(c) = rows.chosen() {
            c.add_by_walking(rows.w.as_ptr() as *const u8, b, p, out);
            if c.alone {
                continue;
            }
        }
        for a in 0..64 {
            let Some((c, k)) = at(a) else { continue };
            // By walking.
            let (steps, far): (&[(i32, i32)], bool) = match k {
                0 => (if c == 0 { &[(-1, 1), (1, 1)] } else { &[(-1, -1), (1, -1)] }, false),
                1 => (&[(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)], false),
                2 => (&[(1, 1), (1, -1), (-1, 1), (-1, -1)], true),
                3 => (&[(1, 0), (0, 1), (-1, 0), (0, -1)], true),
                _ => (&[(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (0, 1), (-1, 0), (0, -1)], k == 4),
            };
            for (df, dr) in steps {
                let (mut f, mut r) = ((a % 8) as i32, (a / 8) as i32);
                loop {
                    (f, r) = (f + df, r + dr);
                    if !(0..8).contains(&f) || !(0..8).contains(&r) {
                        break;
                    }
                    let v = (8 * r + f) as usize;
                    if let Some((cv, kv)) = at(v) {
                        if kv != 5 {
                            let own = |c: usize, k: usize| (c != p) as usize * 8 + k;
                            let row = row(own(c, k), a ^ flip, own(cv, kv), v ^ flip);
                            let src = *out;
                            let one = Found { subs: &[], adds: &[(row * COLS) as u32] };
                            // SAFETY: two valid sums.
                            unsafe { sum_plain::<COLS>(rows.w.as_ptr() as *const u8, src.0.as_ptr(), out.0.as_mut_ptr(), one) };
                        }
                        break;
                    }
                    if !far {
                        break;
                    }
                }
            }
        }
    }
    out
}


#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::nnue::{evaluate_acc, Active, Network, NnueState};
    use crate::tt::splitmix64;
    use crate::{Board, Color, PieceType};
    use std::sync::{Arc, OnceLock};

    /// A file of rows for the net `net`, from a value for each row and column.
    fn file(net: &[u8], value: impl Fn(usize, usize) -> i8) -> Vec<u8> {
        file_of(ROWS + hot::TAIL, net, value)
    }

    fn file_of(rows: usize, net: &[u8], value: impl Fn(usize, usize) -> i8) -> Vec<u8> {
        let mut b = MAGIC.to_vec();
        let through = kinds(rows).is_some_and(|k| k.xray);
        // As many columns as this build has for triples through a blocker.
        b.extend([1, if through { EMBEDDED_NARROW & 15 << 4 } else { 0 }]);
        let none = |r: usize, c: usize| through && (ROWS..ROWS + xray::ROWS).contains(&r) && c % (COLS / 2) >= xray::NEURONS;
        b.extend((COLS as u16).to_le_bytes());
        b.extend((rows as u32).to_le_bytes());
        b.extend([0; 4]);
        for r in 0..rows {
            b.extend((0..COLS).map(|c| if none(r, c) { 0 } else { value(r, c) as u8 }));
        }
        seal(&mut b, net);
        b
    }

    pub(super) fn seal(b: &mut [u8], net: &[u8]) {
        let sum = adler32([net, &b[HEADER..]]);
        b[12..16].copy_from_slice(&sum.to_le_bytes());
    }

    /// Rows of values up to `most` for the net `net`.
    pub(super) fn random_file(net: &[u8], most: i64, through: bool) -> Vec<u8> {
        file_of(ROWS + if through { xray::ROWS } else { 0 }, net, |r, c| value(r, c, most))
    }

    /// The facts of files of `b` for perspective `p`, by looking at every square: their rows.
    pub(crate) fn files_by_walking(b: &Board, p: usize) -> Vec<usize> {
        let king = b.bb.pieces[p][5].trailing_zeros() as usize;
        let flip = if p == 1 { 56 } else { 0 } ^ if king & 7 >= 4 { 7 } else { 0 };
        let at = |s: usize| b.squares[s].map(|p| (p.color as usize, p.kind as usize));
        let is = |own: bool, f: i32, r: i32| (0..8).contains(&f) && (0..8).contains(&r) && at((r * 8 + f) as usize ^ flip) == Some((if own { p } else { 1 - p }, 0));
        let mut out = Vec::new();
        for f in 0..8 {
            let some = |own: bool, f: i32| (0..8).filter(|&r| is(own, f, r)).count();
            let passed = |own: bool, d: i32| (0..8).any(|r| is(own, f, r) && !(0..8).any(|q| (q - r) * d > 0 && (-1..2).any(|g| is(!own, f + g, q))));
            let alone = |own: bool| some(own, f) > 0 && some(own, f - 1) + some(own, f + 1) == 0;
            let facts = [passed(true, 1), passed(false, -1), alone(true), alone(false), some(true, f) > 1, some(false, f) > 1, some(true, f) == 0, some(false, f) == 0,
                (0..7).any(|r| is(true, f, r) && is(false, f, r + 1))];
            out.extend(facts.iter().enumerate().filter(|x| *x.1).map(|(i, _)| i * 8 + f as usize));
        }
        out
    }

    /// A value in -most..=most that looks random.
    fn value(r: usize, c: usize, most: i64) -> i8 {
        let mut x = (r * COLS + c) as u64;
        ((splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i8
    }

    fn embedded_file() -> &'static [u8] {
        crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0
    }

    /// The embedded net with rows of values up to 9, which leave its evaluations below the limit; and, as a joined file,
    /// with rows of up to 127.
    /// The third has rows through a blocker too.
    fn nets() -> [Arc<Network>; 3] {
        static NETS: OnceLock<[Arc<Network>; 3]> = OnceLock::new();
        NETS.get_or_init(|| {
            [(0, 9), (0, 127), (xray::ROWS, 127)].map(|(more, most)| {
                let rows = file_of(ROWS + more + hot::TAIL, embedded_file(), |r, c| value(r, c, most));
                Arc::new(Network::from_bytes(&[embedded_file(), &rows].concat()).unwrap())
            })
        })
        .clone()
    }

    #[test]
    fn adler32_is_the_standard_one() {
        assert_eq!(adler32([b"Wiki", b"pedia"]), 0x11E6_0398);
        let long: Vec<u8> = (0..20_011u32).map(|i| if i < 9000 { 255 } else { (i * i >> 7) as u8 }).collect();
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &long {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        for cut in [0, 1, 4096, 5000, 8192, 20_011] {
            assert_eq!(adler32([&long[..cut], &long[cut..]]), b << 16 | a);
        }
    }

    #[test]
    fn rows_go_where_they_belong() {
        let net = b"some net";
        let rows = Rows::from_bytes(&file(net, |r, c| value(r, c, 127)), net, |q| q).unwrap();
        for (code, from) in FROM.iter().enumerate() {
            for (a, f) in from.iter().enumerate() {
                for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                    let victim = [0, 1, 2, 3, 4, 8, 9, 10, 11, 12][(a + v) % 10];
                    let mut got = Extra::ZERO;
                    let one = Found { subs: &[], adds: &[(row(code, a, victim, v) * COLS) as u32] };
                    // SAFETY: two valid sums, a row of the net.
                    unsafe { sum_plain::<COLS>(rows.w.as_ptr() as *const u8, Extra::ZERO.0.as_ptr(), got.0.as_mut_ptr(), one) };
                    let r = file_row(code, a, victim, v);
                    for c in 0..COLS {
                        let to = Extra::at(lane(c / (COLS / 2) * (H / 2) + c % (COLS / 2))).unwrap();
                        assert_eq!(got.0[to], value(r, c, 127) as i16);
                    }
                }
            }
        }
    }

    #[test]
    fn files_that_do_not_fit_are_refused() {
        let net = b"some net";
        let good = file(net, |r, c| value(r, c, 127));
        let error = |change: &dyn Fn(&mut Vec<u8>)| {
            let mut b = good.clone();
            change(&mut b);
            Rows::from_bytes(&b, net, |q| q).err().unwrap()
        };
        assert!(Rows::from_bytes(&good, net, |q| q).is_ok());
        assert!(Rows::from_bytes(&good, b"some nut", |q| q).err().unwrap().contains("checksum"));
        assert!(error(&|b| b[99] ^= 1).contains("checksum"));
        assert!(error(&|b| b[0] = 0).contains("header"));
        assert!(error(&|b| b[4] = 2).contains("header"));
        assert!(error(&|b| b.truncate(5)).contains("header"));
        assert!(error(&|b| b.push(0)).contains("bytes"));
        assert!(error(&|b| b.truncate(b.len() - 1)).contains("bytes"));
        assert!(error(&|b| b[8] ^= 1).contains("bytes"));
        assert!(error(&|b| {
            b[HEADER + 12_345] = 0x80;
            seal(b, net);
        })
        .contains("value"));
        let other = if COLS == 512 { 256 } else { 512 };
        assert!(error(&|b| {
            b.resize(HEADER + (ROWS + hot::TAIL) * other, 0);
            b[6..8].copy_from_slice(&(other as u16).to_le_bytes());
        })
        .contains("columns"));
        // A place outside the first block.
        assert!(Rows::from_bytes(&good, net, |q| H / 2 - 1 - q).is_err());
    }

    #[test]
    fn every_relation_has_its_own_row() {
        let mut seen = std::collections::HashSet::new();
        for (code, from) in FROM.iter().enumerate() {
            for (a, f) in from.iter().enumerate() {
                for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                    for victim in [0, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
                        assert!(seen.insert(row(code, a, victim, v)), "{code} {a} {victim} {v}");
                    }
                }
            }
        }
        assert_eq!(seen.len(), ROWS);
    }

    /// Updates from anywhere to anywhere give the sums of the definition: random boards (up to 64 pieces, any number of
    /// queens, pawns on the last ranks left out) and walks that jump between plies.
    #[test]
    fn updates_match_the_definition() {
        for more in [0, xray::ROWS] {
            updates(ROWS + more + hot::TAIL);
        }
    }

    pub(super) fn updates(n: usize) {
        let rows = Rows::from_bytes(&file_of(n, b"", |r, c| value(r, c, 127)), b"", |q| q).unwrap();
        let mut state = State::new(true);
        let mut x = 11u64;
        let mut known = vec![None; 40];
        let mut b = Board::new();
        for i in 0..3000 {
            let mut rnd = |n: u64| splitmix64(&mut x) % n;
            if i % 7 == 0 {
                b = Board::new();
                let most = [8, 20, 31, 62][rnd(4) as usize];
                for color in [Color::White, Color::Black] {
                    while !b.squares.contains(&Some(Piece { color, kind: PieceType::King })) {
                        let s = rnd(64) as usize;
                        if b.squares[s].is_none() {
                            b.squares[s] = Some(Piece { color, kind: PieceType::King });
                        }
                    }
                }
                for _ in 0..most {
                    change(&mut b, &mut rnd);
                }
            }
            for _ in 0..rnd(5) {
                change(&mut b, &mut rnd);
            }
            b.bb = BoardBB::default();
            for s in 0..64 {
                if let Some(p) = b.squares[s] {
                    b.bb.pieces[p.color as usize][p.kind as usize] |= 1 << s;
                    b.bb.occ[p.color as usize] |= 1 << s;
                }
            }
            let top = rnd(38) as usize;
            known[top + 1..].fill(None);
            let below = (0..top).rev().find_map(|k| known[k]);
            let mirror = [0, 1].map(|p| b.bb.pieces[p][5].trailing_zeros() & 7 >= 4);
            state.update(&rows, &b.bb, &b.squares, top, below, mirror);
            known[top] = Some(top);
            let want = from_scratch(&rows, &b);
            for p in 0..2 {
                assert!(state.sums(top)[p].0 == want[p].0, "position {i}, side {p}");
            }
            for c in [Color::White, Color::Black] {
                assert_eq!(state.maps(&b.bb, top, c as usize), crate::movegen::fresh_threat_maps(&b, c));
            }
        }
    }

    /// Puts something else on a random square, but leaves the kings.
    fn change(b: &mut Board, rnd: &mut impl FnMut(u64) -> u64) {
        use crate::PieceType::*;
        let s = rnd(64) as usize;
        if b.squares[s].is_some_and(|p| p.kind == King) {
            return;
        }
        let kind = [Pawn, Knight, Bishop, Rook, Queen, Queen][rnd(6) as usize];
        let color = [Color::White, Color::Black][rnd(2) as usize];
        b.squares[s] = (rnd(8) > 0 && (kind != Pawn || (8..56).contains(&s))).then_some(Piece { color, kind });
    }

    /// Evaluates the board as it stands and compares with a fresh state's and with the sums from the definition.
    pub(super) fn check(net: &Arc<Network>, board: &Board) -> i32 {
        let e = board.nnue.as_ref().unwrap().evaluate_board(board);
        assert_eq!(e, NnueState::<Active>::new(net.clone(), board).evaluate_board(board));
        let all = net.refresh_with_relations(board);
        assert_eq!(e, evaluate_acc(net, &all, board.side_to_move, board.bb.occ_all().count_ones()));
        for c in [Color::White, Color::Black] {
            assert_eq!(crate::movegen::threat_maps(board, c), crate::movegen::fresh_threat_maps(board, c));
        }
        e
    }

    /// Random walks through real moves that evaluate at random plies (so by updates over several plies), before and
    /// after passing the turn, and children that are taken back at once (whose accumulators are not stored).
    #[test]
    fn walks_match_the_definition() {
        let mut seed = 77u64;
        let mut starts: Vec<&str> = crate::uci::BENCH_FENS.iter().copied().step_by(3).collect();
        starts.extend([
            "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1",
            "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 b - - 0 1",
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
            "8/2k5/8/8/3K4/8/8/8 b - - 0 1",
            "k7/8/8/3pP3/8/8/8/7K w - d6 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ w - - 0 1",
            "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ b - - 0 1",
            "rnbqkb1r/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
            "4k3/P7/8/8/8/8/p7/4K3 w - - 0 1",
            "nnnnk3/nnnn4/8/8/8/8/4NNNN/3KNNNN w - - 0 1",
            "k1rrrrrr/1rrr4/8/8/8/8/4RRR1/RRRRRR1K w - - 0 1",
            "r3k2r/pppqbppp/2npbn2/4p3/4P3/2NPBN2/PPPQBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
            "3k4/8/2pp4/8/3K4/8/4PP2/8 w - - 0 1",
        ]);
        let (mut moves, mut evals) = (Vec::new(), std::collections::HashSet::new());
        // Positions, those in check, turns passed; promotions, en passant, castling, kings across the middle.
        let mut seen = [0u32; 7];
        for (i, fen) in starts.iter().flat_map(|f| [f; 4]).enumerate() {
            let net = &nets()[(i / 4 + i) % 3];
            let mut rnd = |n: u64| splitmix64(&mut seed) % n;
            let mut board = Board::new();
            board.set_fen(fen);
            board.attach_nnue(Some(net.clone()));
            let mut undo = Vec::new();
            for ply in 0..200 {
                let in_check = board.is_in_check(board.side_to_move);
                if ply == 0 || rnd(3) == 0 {
                    if (i / 4 + i) % 3 == 0 {
                        evals.insert(check(net, &board));
                    } else {
                        check(net, &board);
                    }
                    seen[0] += 1;
                    seen[1] += in_check as u32;
                }
                if !in_check && rnd(4) == 0 {
                    // What the search does for a null move, as far as evaluations go.
                    board.side_to_move = board.side_to_move.opposite();
                    check(net, &board);
                    board.side_to_move = board.side_to_move.opposite();
                    seen[2] += 1;
                }
                if !undo.is_empty() && rnd(7) == 0 {
                    let (m, u) = undo.pop().unwrap();
                    board.undo_move(m, u);
                    continue;
                }
                board.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                for _ in 0..rnd(4) {
                    let mv = moves[rnd(moves.len() as u64) as usize];
                    let u = board.make_move(mv);
                    check(net, &board);
                    board.undo_move(mv, u);
                }
                let mut mv = moves[rnd(moves.len() as u64) as usize];
                if rnd(2) == 0 {
                    // Else hardly any are met.
                    mv = moves.iter().copied().find(|m| m.is_en_passant() || m.is_castle()).unwrap_or(mv);
                }
                let king = board.squares[mv.from() as usize].unwrap().kind == PieceType::King;
                for (n, is) in [mv.promotion().is_some(), mv.is_en_passant(), mv.is_castle(), king && (mv.from() & 7 >= 4) != (mv.to() & 7 >= 4)].into_iter().enumerate() {
                    seen[3 + n] += is as u32;
                }
                let u = board.make_move(mv);
                undo.push((mv, u));
            }
        }
        eprintln!("walks: positions, in check, turns passed, promotions, en passant, castling, kings across the middle: {seen:?}; {} different evaluations", evals.len());
        assert!(seen.iter().all(|&n| n > 0) && evals.len() > 1000);
    }

    /// No position can take an accumulator with the embedded rows beyond 16 bits: a bound per lane from what one piece
    /// on each of 32 squares can add at most, alone and by all it could attack; and, if that is not enough, from the
    /// pieces a side can have in a game: king, queen, two rooks, bishops and knights, and eight more, each a pawn or
    /// what it became. The second bound lets pieces of different kinds share a square, so it is still never too low.
    #[test]
    fn embedded_sums_fit_their_lanes() {
        if EMBEDDED.is_empty() {
            return;
        }
        let net = Network::embedded_as_file();
        let (rows, ft) = (&EMBEDDED[HEADER..], net.ft_i16());
        // By half of the columns, that of the relations first.
        let (mut most, mut loose) = ([0; 2], [0; 2]);
        // The columns that relations feed; with pawn pairs the others too.
        let paired = HAS.pairs > 0;
        let (at_pairs, at_files) = (ROWS + HAS.before_pairs(), ROWS + HAS.before_pairs() + HAS.pairs);
        for (sign, right) in [(1i32, false), (-1, false), (1, true), (-1, true)].into_iter().take(if paired { 4 } else { 2 }) {
            // The most a triple can add, by slider (colour * 3 + kind - 2) and the blocker's square: any blocker and target.
            let through: Vec<[i32; COLS]> = if !HAS.xray || right { Vec::new() } else {
                let mut top = vec![[0i32; COLS]; 6 * 64];
                for (i, row) in rows[ROWS * COLS..at_pairs * COLS].chunks_exact(COLS).enumerate() {
                    let m = &mut top[i / (64 * 144) * 64 + i % 64];
                    m.iter_mut().zip(row).for_each(|(m, &x)| *m = (*m).max(sign * x as i8 as i32));
                }
                top
            };
            let neuron = |c: usize| c / (COLS / 2) * (H / 2) + c % (COLS / 2) + if right { COLS / 2 } else { 0 };
            // What a piece adds by all it could attack, by code (the colour, 0 or 8, plus pawn, knight, bishop, rook,
            // queen, king), square and column.
            let mut attacks = vec![vec![[0i32; COLS]; 64]; 16];
            for (code, from) in FROM.iter().enumerate().filter(|(c, _)| c % 8 < 6 && !right) {
                for (a, f) in from.iter().enumerate() {
                    // A ray holds one victim at most, and so does each other square.
                    let mut rays = std::collections::BTreeMap::<(i32, i32), [i32; COLS]>::new();
                    // And a ray one triple.
                    let mut behind = std::collections::BTreeMap::<(i32, i32), [i32; COLS]>::new();
                    for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                        let (df, dr) = ((v % 8) as i32 - (a % 8) as i32, (v / 8) as i32 - (a / 8) as i32);
                        let far = matches!(code % 8, 2..=4);
                        let ray = rays.entry(if far { (df.signum(), dr.signum()) } else { (df, dr) }).or_insert([0; COLS]);
                        for victim in [0, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
                            let r = file_row(code, a, victim, v) * COLS;
                            ray.iter_mut().zip(&rows[r..r + COLS]).for_each(|(m, &x)| *m = (*m).max(sign * x as i8 as i32));
                        }
                        if far && !through.is_empty() {
                            let slider = (code >> 3) * 3 + (code & 7) - 2;
                            let ray = behind.entry((df.signum(), dr.signum())).or_insert([0; COLS]);
                            ray.iter_mut().zip(&through[slider * 64 + v]).for_each(|(m, &x)| *m = (*m).max(x));
                        }
                    }
                    for ray in rays.values().chain(behind.values()) {
                        attacks[code][a].iter_mut().zip(ray).for_each(|(s, x)| *s += x);
                    }
                }
            }
            // Half of what each of its pairs adds goes to a pawn: 15 at most, one on a square.
            if right {
                for (code, a, near) in pairs::tests::by_pawn(HAS.pairs) {
                    for (c, s) in attacks[code][a].iter_mut().enumerate() {
                        let most = |square: &Vec<usize>| square.iter().map(|&r| sign * rows[(at_pairs + r) * COLS + c] as i8 as i32).max().unwrap().max(0);
                        let mut v: Vec<i32> = near.iter().map(most).collect();
                        v.sort_unstable_by_key(|&x| -x);
                        *s += (v.iter().take(15).sum::<i32>() + 1) / 2;
                    }
                }
            }
            // The perspective's own king is in one bucket, for all pieces.
            for kb in 0..net.king_buckets() {
                let mut by_piece = attacks.clone();
                for code in (0..16).filter(|c| c % 8 < 6) {
                    for a in 0..64 {
                        let own = net.most_of_piece(&ft, kb, code, a, sign);
                        for (c, x) in by_piece[code][a].iter_mut().enumerate() {
                            *x += own[neuron(c)];
                        }
                    }
                }
                for c in 0..COLS {
                    let bias = sign * net.bias(neuron(c)) as i32;
                    let mut by_square: Vec<i32> = (0..64)
                        .map(|a| (0..16).filter(|p| p % 8 < 6).map(|p| by_piece[p][a][c]).max().unwrap())
                        .collect();
                    by_square.sort_unstable_by_key(|&x| -x);
                    // Facts of files: on each, of either side no pawn or the facts that need one; the blocked pair needs both.
                    let facts: i32 = if !HAS.files || right != pairs::FACTS { 0 } else { (0..8).map(|f| {
                        let w = |i: usize| sign * rows[(at_files + i * 8 + f) * COLS + c] as i8 as i32;
                        let up = |i: &[usize]| i.iter().map(|&i| w(i).max(0)).sum::<i32>();
                        let (own, foe) = (up(&[0, 2, 4]), up(&[1, 3, 5]));
                        (w(6) + w(7)).max(w(6) + foe).max(own + w(7)).max(own + foe + up(&[8]))
                    }).sum() };
                    let any = by_square[..32].iter().sum::<i32>() + facts;
                    let mut game = facts;
                    for colour in [0, 8] {
                        let mut more = Vec::new();
                        for (kind, first) in [(0, 0), (1, 2), (2, 2), (3, 2), (4, 1), (5, 1)] {
                            let mut v: Vec<i32> = by_piece[colour + kind].iter().map(|b| b[c]).collect();
                            v.sort_unstable_by_key(|&x| -x);
                            // The king is always there, the others may be gone.
                            game += v[..first].iter().map(|&x| if kind == 5 { x } else { x.max(0) }).sum::<i32>();
                            if kind != 5 {
                                more.extend_from_slice(&v[first..first + 8]);
                            }
                        }
                        more.sort_unstable_by_key(|&x| -x);
                        game += more[..8].iter().map(|&x| x.max(0)).sum::<i32>();
                    }
                    loose[right as usize] = loose[right as usize].max(bias + any);
                    most[right as usize] = most[right as usize].max(bias + any.min(game));
                }
            }
        }
        eprintln!("no lane can go beyond {} of 32767 ({} with any 32 pieces); with pawn pairs, the other columns: {} ({})", most[0], loose[0], most[1], loose[1]);
        assert!(most.iter().all(|&m| m <= 32767), "an accumulator lane could overflow ({most:?})");
    }
}
