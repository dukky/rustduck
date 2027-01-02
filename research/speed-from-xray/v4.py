import sys; sys.path.insert(0,'WORKDIR'); from var import *
S6=open('WORKDIR/v3.py').read().split("variant('s5')")[0]; exec(S6)
def t1(d):
    p=d+'/src/bitboard.rs'
    rep(p,'''#[inline(always)]
pub(crate) fn knight_attacks(''','''#[inline(always)]
pub(crate) fn step_attacks(sq: usize, code: usize) -> u64 {
    const FIELD: [u8; 16] = [7, 4, 0, 0, 0, 5, 0, 0, 6, 4, 0, 0, 0, 5, 0, 0];
    let field = FIELD[code & 15] as usize;
    let words = unsafe { &*(&SQUARES[sq] as *const Square as *const [u64; 8]) };
    words[field & 7] & ((field != 0) as u64).wrapping_neg()
}

#[inline(always)]
pub(crate) fn knight_attacks(''')
    rep(d+'/src/rel.rs',"new.att[s] = far | STEPS[code][s];","new.att[s] = far | crate::bitboard::step_attacks(s, code);")
def t3(d): # one more copy and test of the sets for each update, as cold as the real one
    rep(d+'/src/rel.rs',"    let _ = b;\n    #[cfg(target_feature = \"avx2\")]\n    // SAFETY: AVX2 is enabled for the whole build; 16","""    let _ = b;
    #[cfg(target_feature = "avx2")]
    {
        #[repr(align(64))]
        struct A([[u64; 64]; 64]);
        static mut MORE: A = A([[0; 64]; 64]);
        static mut K: usize = 0;
        #[allow(static_mut_refs)]
        unsafe {
            use std::arch::x86_64::*;
            K = (K + 1) % 64;
            let (from, to, a) = (old.att.as_ptr() as *const __m256i, MORE.0[K].as_mut_ptr() as *mut __m256i, _mm256_set1_epi64x(at as i64));
            let mut m = 0u64;
            for i in 0..8 {
                let none = |i: usize| {
                    let v = _mm256_load_si256(from.add(i));
                    _mm256_store_si256(to.add(i), v);
                    _mm256_castsi256_ps(_mm256_cmpeq_epi64(_mm256_and_si256(v, a), _mm256_setzero_si256()))
                };
                m = (m | _mm256_movemask_ps(_mm256_shuffle_ps::<0b10_00_10_00>(none(2 * i), none(2 * i + 1))) as u32 as u64).rotate_right(8);
            }
            std::hint::black_box(m);
        }
    }
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; 16""")
variant('t3',t3)
