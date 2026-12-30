//! Research only (net-gain-1229): which net answers which use of the value.
//! 0 = the net before (main 6294d947), 1 = today's net (main 2bfc4f3d).
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};

/// Stand pat and leaf scores in quiescence (and the value returned at the ply limit).
pub(crate) const QS: usize = 0;
/// Reverse futility and razoring, and the value reverse futility returns.
pub(crate) const RFP: usize = 1;
/// Entry to the null move.
pub(crate) const NULL: usize = 2;
/// Futility of quiets, move by move and for the whole node (and the bound it leaves).
pub(crate) const FUT: usize = 3;
/// `improving` and the reduction's look at the child's value.
pub(crate) const RED: usize = 4;
/// ProbCut's exchange threshold.
pub(crate) const PROB: usize = 5;

static USE: [AtomicU8; 6] = [const { AtomicU8::new(1) }; 6];
/// Correction history: 0 each net with the table that learnt its own error; 1 off;
/// 2 crossed (each net with the table of the other: the trap, as a control).
static CORR: AtomicU8 = AtomicU8::new(0);
/// Control: the new net's value is the old one plus (new - old) of another position of the tree.
pub(crate) static STRANGER: AtomicU8 = AtomicU8::new(0);
/// Keep both nets running whatever the uses say (samples need both values).
static BOTH: AtomicU8 = AtomicU8::new(0);
/// Sample one node in this many (0 = none) to RUSTDUCK_DUMP.
static DUMP: AtomicU32 = AtomicU32::new(0);

#[inline(always)]
pub(crate) fn net(u: usize) -> usize {
    USE[u].load(Relaxed) as usize
}

#[inline(always)]
pub(crate) fn corr_mode() -> u8 {
    CORR.load(Relaxed)
}

/// Which nets any use reads. The other one is not run at all.
pub(crate) fn active() -> [bool; 2] {
    if BOTH.load(Relaxed) != 0 || STRANGER.load(Relaxed) != 0 || DUMP.load(Relaxed) != 0 {
        return [true, true];
    }
    let new = USE.iter().filter(|u| u.load(Relaxed) == 1).count();
    [new < USE.len(), new > 0]
}

/// `Uses` takes six digits in the order above, e.g. 100000 = only quiescence on the new net.
pub(crate) fn set_option(name: &str, value: &str) -> bool {
    let v = value.trim();
    match name {
        "uses" => {
            assert!(v.len() == USE.len() && v.bytes().all(|b| b == b'0' || b == b'1'), "Uses: {v}");
            for (u, b) in USE.iter().zip(v.bytes()) {
                u.store(b - b'0', Relaxed);
            }
        }
        "corrmode" => CORR.store(v.parse().expect("CorrMode"), Relaxed),
        "stranger" => STRANGER.store(v.parse().expect("Stranger"), Relaxed),
        "bothnets" => BOTH.store(v.parse().expect("BothNets"), Relaxed),
        "dump" => DUMP.store(v.parse().expect("Dump"), Relaxed),
        _ => return false,
    }
    true
}

/// One sampled node: kind, depth, ply, alpha, beta, raw values, corrected, with the hash bound (old, new each), FEN.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn dump(kind: char, key: u64, depth: i32, ply: usize, alpha: i32, beta: i32, raw: [i32; 2], ce: [i32; 2], se: [i32; 2], board: &crate::Board) {
    use std::io::Write;
    if !sampled(key) {
        return;
    }
    let _ = writeln!(
        out().lock().unwrap(),
        "{kind} {depth} {ply} {alpha} {beta} {} {} {} {} {} {} {}",
        raw[0], raw[1], ce[0], ce[1], se[0], se[1],
        crate::tune::board_to_fen(board)
    );
}

/// One rule's real decision at a sampled node, written where the search takes it. The rule fires when the value it reads
/// is at or over `thr` (`over`) or at or under it. Lines: `= rule depth ply alpha beta over thr old new net acted | FEN`.
/// Rules: Z razoring, V reverse futility, U null move entry, F futility of the node's quiets (eligible, threshold),
/// f the first quiet that futility really took away there, S stand pat. `depth` is the depth the rule saw.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(crate) fn rule(name: char, key: u64, depth: i32, ply: usize, alpha: i32, beta: i32, over: bool, thr: i32, se: Option<[i32; 2]>, u: usize, acted: bool, board: &crate::Board) {
    use std::io::Write;
    let Some(se) = se else { return };
    if !sampled(key) {
        return;
    }
    let _ = writeln!(
        out().lock().unwrap(),
        "= {name} {depth} {ply} {alpha} {beta} {} {thr} {} {} {} {} | {}",
        over as u8, se[0], se[1], net(u), acted as u8,
        crate::tune::board_to_fen(board)
    );
}

fn sampled(key: u64) -> bool {
    let n = DUMP.load(Relaxed) as u64;
    n != 0 && (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) % n == 0
}

fn out() -> &'static std::sync::Mutex<std::fs::File> {
    static OUT: std::sync::OnceLock<std::sync::Mutex<std::fs::File>> = std::sync::OnceLock::new();
    OUT.get_or_init(|| {
        let path = crate::env_var("DUMP").expect("RUSTDUCK_DUMP");
        std::sync::Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(path).expect("open the sample file"))
    })
}

#[inline(always)]
pub(crate) fn dumping() -> bool {
    DUMP.load(Relaxed) != 0
}
