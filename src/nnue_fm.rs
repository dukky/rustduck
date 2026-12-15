//! Low-rank piece-pair (factorization-machine) interaction term for NNUE.
//!
//! Research prototype (2026-12-15). Off by default: `nnue::FM_R` is 0 unless
//! the `fm16` cargo feature is enabled. With `FM_R == 0` this module is never
//! reached and the old net format, inference and eval hashes are unchanged.
//!
//! For each perspective p (0 = side to move, 1 = other), over the same active
//! feature indices `X_p` the feature transformer uses:
//!
//! ```text
//! s_p[k] = sum_{f in X_p} U[f][k]      (i32, exact)
//! t_p[k] = sum_{f in X_p} V[f][k]      (i32, exact)
//! y_FM   = sum_k w[b][0][k] * s_stm[k] * t_stm[k]
//!        + sum_k w[b][1][k] * s_them[k] * t_them[k]
//! ```
//!
//! `U`, `V` are `[KB * 768][r]` i16 at a fixed scale `QF = 1024`; `w` is
//! `[BUCKETS][2][r]` i16 at `QW = 1024`. The readout is evaluated in f32 in a
//! fixed order (no FMA): `(w * s) * t`, stm terms first, then them, scaled by
//! `1 / (QW * QF * QF)`. It is added to the evaluation output (units of
//! `eval / SCALE`) before the final centipawn rounding.
//!
//! Net file layout (appended after the existing head words, little-endian
//! i16): `U` words, `V` words, then `w` words. `words(kb, r)` is the exact
//! number of extra words; `Network::decode` fails closed on a wrong length.
//!
//! There is deliberately no SIMD kernel in this prototype: the scalar path is
//! the reference and therefore trivially bit-identical everywhere.

use super::{BUCKETS, INPUTS};

/// Fixed export scales for the FM block (must match `FM_QF` / `FM_QW` in
/// `tools/nnue-trainer/src/lib.rs`).
pub(crate) const QF: i32 = 1024;
pub(crate) const QW: i32 = 1024;
/// `1 / (QW * QF * QF)` in f32; every factor is a power of two, so exact.
pub(crate) const INV_SCALE: f32 = 1.0 / ((QW as f32) * (QF as f32) * (QF as f32));

/// Extra i16 words a net file carries for FM rank `r` and `kb` king buckets.
pub(crate) const fn words(kb: usize, r: usize) -> usize {
    (2 * kb * INPUTS + 2 * BUCKETS) * r
}

/// FM state of both perspectives (0 = side to move, 1 = other) for rank `R`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct FmState<const R: usize> {
    pub(crate) s: [[i32; R]; 2],
    pub(crate) t: [[i32; R]; 2],
}

impl<const R: usize> FmState<R> {
    pub(crate) const EMPTY: Self = Self { s: [[0; R]; 2], t: [[0; R]; 2] };
}

/// The FM factor tables, stored feature-major:
/// `u[f*R + k]`, `v[f*R + k]`, and `w[(b*2 + half)*R + k]`.
#[derive(Clone)]
pub(crate) struct FmNet<const R: usize> {
    kb: usize,
    u: Vec<i16>,
    v: Vec<i16>,
    w: Vec<i16>,
}

impl<const R: usize> FmNet<R> {
    pub(crate) fn from_words(raw: &[i16], kb: usize) -> Result<Self, String> {
        if raw.len() != words(kb, R) {
            return Err(format!(
                "FM block has {} i16 words, expected {} (r={R}, {kb} king bucket(s))",
                raw.len(),
                words(kb, R)
            ));
        }
        let nf = kb * INPUTS * R;
        Ok(Self {
            kb,
            u: raw[..nf].to_vec(),
            v: raw[nf..2 * nf].to_vec(),
            w: raw[2 * nf..].to_vec(),
        })
    }

    pub(crate) fn zero(kb: usize) -> Self {
        let nf = kb * INPUTS * R;
        Self { kb, u: vec![0; nf], v: vec![0; nf], w: vec![0; 2 * BUCKETS * R] }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn to_words(&self) -> Vec<i16> {
        let mut out = Vec::with_capacity(words(self.kb, R));
        out.extend_from_slice(&self.u);
        out.extend_from_slice(&self.v);
        out.extend_from_slice(&self.w);
        out
    }

    #[cfg(test)]
    pub(crate) fn random(kb: usize, seed: u64, range: i16) -> Self {
        let mut s = seed | 1;
        let mut next = move || -> i16 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let span = 2 * range as i64 + 1;
            ((s % span as u64) as i64 - range as i64) as i16
        };
        let nf = kb * INPUTS * R;
        Self {
            kb,
            u: (0..nf).map(|_| next()).collect(),
            v: (0..nf).map(|_| next()).collect(),
            w: (0..2 * BUCKETS * R).map(|_| next()).collect(),
        }
    }

    /// Add (`sign = +1`) or remove (`-1`) feature `f` in perspective `pi`.
    /// The sums are exact in i32 (at most 32 i16 terms per perspective).
    #[inline(always)]
    pub(crate) fn add_feature(&self, st: &mut FmState<R>, pi: usize, f: usize, sign: i32) {
        if R == 0 {
            return;
        }
        debug_assert!(f < self.kb * INPUTS, "FM feature index {f} out of range");
        let o = f * R;
        for k in 0..R {
            st.s[pi][k] += sign * self.u[o + k] as i32;
            st.t[pi][k] += sign * self.v[o + k] as i32;
        }
    }

    /// Clear one perspective before a refresh from the board pieces.
    #[inline(always)]
    pub(crate) fn clear_perspective(&self, st: &mut FmState<R>, pi: usize) {
        for k in 0..R {
            st.s[pi][k] = 0;
            st.t[pi][k] = 0;
        }
    }

    /// `y_FM` in units of `eval / SCALE`, for output bucket `b`, with
    /// `stm_idx` = 0 for White and 1 for Black. Fixed f32 order: side to move
    /// first, then the other perspective; `k` ascending; no FMA.
    #[inline(always)]
    pub(crate) fn y(&self, b: usize, stm_idx: usize, st: &FmState<R>) -> f32 {
        if R == 0 {
            return 0.0;
        }
        let wb = b * 2 * R;
        let mut acc = 0.0f32;
        for (half, pi) in [(0usize, stm_idx), (1usize, 1 - stm_idx)] {
            let wr = &self.w[wb + half * R..wb + (half + 1) * R];
            for k in 0..R {
                acc += (wr[k] as f32 * st.s[pi][k] as f32) * st.t[pi][k] as f32;
            }
        }
        acc * INV_SCALE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words_from(seed: u64, kb: usize, range: i16) -> Vec<i16> {
        let mut s = seed | 1;
        let mut next = move || -> i16 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let span = 2 * range as i64 + 1;
            ((s % span as u64) as i64 - range as i64) as i16
        };
        (0..words(kb, 16)).map(|_| next()).collect()
    }

    /// Factor-sum form equals the dense bilinear form (the FM identity), with
    /// small integers so the f32 accumulation is exact.
    #[test]
    fn fm_factor_sum_matches_dense_bilinear() {
        const R: usize = 16;
        let kb = 2;
        let w = words_from(3, kb, 3);
        let net = FmNet::<R>::from_words(&w, kb).unwrap();
        // Two active features per perspective; feature 0 is in bucket 0.
        let persp = [[0usize, 5usize], [1usize, 9usize]];
        let mut st = FmState::<R>::EMPTY;
        for pi in 0..2 {
            net.clear_perspective(&mut st, pi);
            for &f in &persp[pi] {
                net.add_feature(&mut st, pi, f, 1);
            }
        }
        let b = 3;
        let stm_idx = 1;
        let y = net.y(b, stm_idx, &st);
        let nf = kb * INPUTS * R;
        let woff = 2 * nf + b * 2 * R;
        let mut dense: i64 = 0;
        for (half, pi) in [(0usize, stm_idx), (1usize, 1 - stm_idx)] {
            for &f in &persp[pi] {
                for &g in &persp[pi] {
                    for k in 0..R {
                        dense += w[woff + half * R + k] as i64
                            * w[f * R + k] as i64
                            * w[nf + g * R + k] as i64;
                    }
                }
            }
        }
        let got = (y * ((QW * QF * QF) as f32)) as i64;
        assert_eq!(got, dense);
    }

    /// Zero rows/readout are an exact no-op.
    #[test]
    fn zero_fm_is_exact_noop() {
        const R: usize = 16;
        let kb = 4;
        let zero = FmNet::<R>::zero(kb);
        let mut st = FmState::<R>::EMPTY;
        for f in [0usize, 1, 7, 100, 767, 768 + 5] {
            zero.add_feature(&mut st, 0, f, 1);
            zero.add_feature(&mut st, 1, f, 1);
        }
        assert_eq!(st, FmState::<R>::EMPTY);
        for b in 0..BUCKETS {
            assert_eq!(zero.y(b, 0, &st), 0.0);
            assert_eq!(zero.y(b, 1, &st), 0.0);
        }
        // Nonzero factors with a zero readout are also a no-op.
        let mut w = zero.to_words();
        let nf = kb * INPUTS * R;
        for (i, x) in w[..2 * nf].iter_mut().enumerate() {
            *x = (i % 200) as i16 - 100;
        }
        let net_w0 = FmNet::<R>::from_words(&w, kb).unwrap();
        let mut st = FmState::<R>::EMPTY;
        net_w0.add_feature(&mut st, 0, 3, 1);
        assert_eq!(net_w0.y(5, 0, &st), 0.0);
    }

    /// Incremental add/sub equals a fresh sum after an arbitrary sequence.
    #[test]
    fn incremental_equals_fresh_sum() {
        const R: usize = 16;
        let kb = 3;
        let net = FmNet::<R>::from_words(&words_from(11, kb, 300), kb).unwrap();
        let mut active = vec![Vec::<usize>::new(); 2];
        let mut inc = FmState::<R>::EMPTY;
        let mut seed = 12345u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let fresh = |active: &[Vec<usize>], pi: usize| {
            let mut st = FmState::<R>::EMPTY;
            for &f in &active[pi] {
                net.add_feature(&mut st, pi, f, 1);
            }
            st
        };
        for step in 0..200 {
            let pi = (next() % 2) as usize;
            if active[pi].len() > 5 && next() % 3 == 0 {
                let i = (next() as usize) % active[pi].len();
                let f = active[pi].swap_remove(i);
                net.add_feature(&mut inc, pi, f, -1);
            } else if active[pi].len() < 24 {
                let f = (next() as usize) % (kb * INPUTS);
                if !active[pi].contains(&f) {
                    active[pi].push(f);
                    net.add_feature(&mut inc, pi, f, 1);
                }
            }
            if step % 7 == 0 {
                for pi in 0..2 {
                    let f = fresh(&active, pi);
                    assert_eq!((inc.s[pi], inc.t[pi]), (f.s[pi], f.t[pi]));
                }
            }
        }
        for pi in 0..2 {
            let f = fresh(&active, pi);
            assert_eq!((inc.s[pi], inc.t[pi]), (f.s[pi], f.t[pi]));
        }
    }

    /// Serialisation round trip, expected block size, and fail-closed lengths.
    #[test]
    fn fm_export_load_roundtrip_and_sizes() {
        const R: usize = 16;
        let kb = 16;
        assert_eq!(words(kb, R), 393_472);
        assert_eq!(words(kb, R) * 2, 786_944);
        let w = words_from(77, kb, 1000);
        let net = FmNet::<R>::from_words(&w, kb).unwrap();
        assert_eq!(net.to_words(), w);
        assert_eq!(net.u.len(), kb * INPUTS * R);
        assert_eq!(net.v.len(), kb * INPUTS * R);
        assert_eq!(net.w.len(), 2 * BUCKETS * R);
        assert!(FmNet::<R>::from_words(&w[..w.len() - 1], kb).is_err());
        let mut long = w.clone();
        long.push(1);
        assert!(FmNet::<R>::from_words(&long, kb).is_err());
        assert!(FmNet::<R>::from_words(&w, kb - 1).is_err());
    }
}
