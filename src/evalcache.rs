//! Direct-mapped memo of `eval_for_side`, keyed by the full zobrist key.
//!
//! `eval_for_side` is a pure function of the position (pieces, side to move;
//! castling/ep are also in the key, which only makes it stricter), so a hit
//! returns exactly the value a fresh evaluation would. The full 64-bit key is
//! stored and compared, so this never changes search behavior beyond the
//! zobrist-collision risk the TT already carries.

use crate::eval::{eval_for_side_cached, nnue_for_side, PawnTable};
use crate::Board;

const EVAL_CACHE_BITS: u32 = 22;
const EVAL_CACHE_SIZE: usize = 1 << EVAL_CACHE_BITS;

/// One slot in 8 bytes: bit 63 = occupied, then the key's high
/// 64 - EVAL_CACHE_BITS bits (the low bits are the slot index, so index and
/// tag together are the whole key: a hit is still a full 64-bit key match),
/// then the eval as i16 in the low 16 bits. Evals outside i16 are not cached.
#[derive(Clone, Copy)]
struct Entry(u64);
const _: () = assert!(Entry::EMPTY.0 == 0);

const VALID: u64 = 1 << 63;
const _: () = assert!(64 - EVAL_CACHE_BITS + 16 + 1 <= 64);

impl Entry {
    const EMPTY: Self = Entry(0);

    #[inline(always)]
    fn tag(key: u64) -> u64 {
        VALID | ((key >> EVAL_CACHE_BITS) << 16)
    }

    #[inline(always)]
    fn get(self, key: u64) -> Option<i32> {
        (self.0 & !0xFFFF == Self::tag(key)).then_some(self.0 as u16 as i16 as i32)
    }
}

pub(crate) struct EvalCache {
    /// 32 MB (4M entries), probed at random: on 2 MB pages where the OS
    /// allows it (see `hugemem`), so a probe (and its prefetch) does not also
    /// miss the TLB. At 8 MB, 8.4% of NNUE evals in 12M-node searches
    /// recomputed a position evicted earlier in the same search; at 32 MB
    /// 3.6% (docs/research-2026-12-12-eval-less.md).
    entries: [crate::hugemem::HashTable<Entry>; 2],
    /// (new - old, position) of the positions seen last, for the control `Stranger`.
    strangers: Vec<(u64, i32)>,
    /// Pawn-structure memo consulted on eval-cache misses (exact; see eval.rs).
    pawns: PawnTable,
}

/// The old net's eval for the side to move, in engine units.
#[inline(always)]
fn old_for_side(board: &Board) -> i32 {
    let st = board.onnue.as_deref().expect("the old net is attached");
    st.evaluate(board.side_to_move, board.bb.occ_all().count_ones()) / crate::eval::NNUE_EVAL_DIV
}

impl EvalCache {
    pub(crate) fn new() -> Self {
        // SAFETY: the all-zero `Entry` is `Entry::EMPTY`.
        Self { entries: [0; 2].map(|_| unsafe { crate::hugemem::HashTable::zeroed(EVAL_CACHE_SIZE) }), strangers: vec![(0, 0); 1024], pawns: PawnTable::new() }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.iter_mut().for_each(|e| e.all_mut().fill(Entry::EMPTY));
        self.strangers.fill((0, 0));
        self.pawns.clear();
    }

    /// Start loading `key`'s slot (issued with the TT prefetch when a child
    /// is made, so the child's probe does not stall). A pure hint.
    #[inline(always)]
    pub(crate) fn prefetch(&self, key: u64) {
        let ptr = self.entries[1].at(key) as *const Entry;
        #[cfg(target_arch = "aarch64")]
        // SAFETY: PRFM is a hint; it never faults or writes memory.
        unsafe {
            std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) ptr, options(nostack, readonly, preserves_flags));
        }
        #[cfg(target_arch = "x86_64")]
        // SAFETY: PREFETCHT0 is a hint (SSE, part of the x86-64 baseline).
        unsafe {
            std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(ptr as *const i8);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _ = ptr;
    }

    /// `key` must be the zobrist key of `board` (as maintained by search).
    #[inline(always)]
    pub(crate) fn eval(&mut self, board: &Board, key: u64, net: usize) -> i32 {
        match self.entries[net].at(key).get(key) {
            Some(eval) => eval,
            None => self.miss(board, key, net),
        }
    }

    /// Evaluate and store. Out of line, so a hit runs without the
    /// evaluator's stack frame and register saves.
    #[inline(never)]
    fn miss(&mut self, board: &Board, key: u64, net: usize) -> i32 {
        // NNUE evals are a pure function of piece placement and side to move
        // too, so they are memoised the same way (the cache is cleared
        // whenever the evaluator changes). The search consumes side-to-move
        // evals, which is what the net gives.
        let mut eval = if net == 0 {
            old_for_side(board)
        } else {
            match &board.nnue {
                Some(st) => nnue_for_side(board, st),
                None => eval_for_side_cached(board, &mut self.pawns),
            }
        };
        if net == 1 && crate::twonets::STRANGER.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            let old = self.eval(board, key, 0);
            let slot = &mut self.strangers[(key >> 40) as usize & 1023];
            let other = std::mem::replace(slot, (key, eval - old)).1;
            eval = old + other;
        }
        // Control: a change of nothing. -1, 0 or +1 by position; how many moves does that change, and at what cost?
        static JITTER: std::sync::LazyLock<u64> = std::sync::LazyLock::new(|| crate::env_var("JITTER").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
        if *JITTER != 0 {
            eval += ((key ^ *JITTER).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as i32 % 3 - 1;
        }
        if let Ok(e) = i16::try_from(eval) {
            *self.entries[net].at_mut(key) = Entry(Entry::tag(key) | e as u16 as u64);
        }
        eval
    }
}
