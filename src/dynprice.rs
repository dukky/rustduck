//! Measurement only, never to be merged: what position-dependent layers through the relations' sums would cost (docs/dynamic-layers-study-2027-01-01.md
//! on dynamic-layers-0101). `RUSTDUCK_DYNPRICE`: 0 nothing; QR: Q questions a side, R reads (21 = two questions, one read). The numbers are random but for the
//! last matrix, which is zero, so that every evaluation and so the tree stay the same. One program for all, so the code lies in the same place.
//! 1QR: the lean form: every read multiplies by the same B + S, B being part of where the sums start (and taken off the men's), with its own factor for
//! each row and each column: nothing to build, two multiplications more a read.
//! Parts of the lean form (256-bit kernel only): 2QR without the men's lanes; 3QR without the last matrix; 4QR without both; 5QR nothing but the call and the key;
//! 6QR with lanes as they would be inside the accumulators (two rows from a table of 32 bytes a row) and the last matrix in bytes, as the head's own inputs;
//! 7QR: 6 without lanes: they lie in the accumulators and are read there.
//! Work at an evaluation, each side: the lanes of the men (the ply below's, a row out, a row in, stored again), W_r = B_r + A_r * S for each read, the reads,
//! and both sides' results times the bucket's matrix into 16 sums.
#![cfg(target_arch = "x86_64")]
use crate::rel::Extra;
use std::arch::x86_64::*;
use std::sync::OnceLock;

#[repr(C, align(64))]
struct Data {
    a: [[i16; 256]; 4],
    b: [[i16; 256]; 4],
    men: [[i16; 64]; 768],
    u: [[i16; 32 * 64]; 8],
    lanes: [[[i16; 64]; 2]; 256],
    small: [[i16; 16]; 768],
    bytes: [[i8; 128 * 16]; 8],
}
struct Place(*mut Data, usize, usize, bool, usize);
unsafe impl Send for Place {}
unsafe impl Sync for Place {}
static AT: OnceLock<Place> = OnceLock::new();

fn place() -> &'static Place {
    AT.get_or_init(|| {
        let n: usize = crate::env_var("DYNPRICE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        // SAFETY: all numbers; zero is one.
        let mut d: Box<Data> = unsafe { Box::new_zeroed().assume_init() };
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |most: i16| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % (2 * most as u64 + 1)) as i16 - most
        };
        d.a.iter_mut().flatten().for_each(|v| *v = next(8000));
        d.b.iter_mut().flatten().for_each(|v| *v = next(100));
        d.men.iter_mut().flatten().for_each(|v| *v = next(400));
        d.small.iter_mut().flatten().for_each(|v| *v = next(400));
        let wide = is_x86_feature_detected!("avx512bw") && is_x86_feature_detected!("avx512vnni") && crate::env_var("DYNPRICE_256").is_err();
        Place(Box::into_raw(d), n / 10 % 10, n % 10, wide && n < 200, n / 100)
    })
}

/// Zero, after the work.
#[inline(always)]
pub(crate) fn run(top: usize, bucket: usize, key: usize, rel: &[Extra; 2]) -> i32 {
    let p = place();
    if p.1 == 0 {
        return 0;
    }
    // SAFETY: one search thread while measuring; the features are checked.
    unsafe {
        match (p.3, p.4) {
            (true, 0) => wide(p, top, bucket, key, rel),
            (false, 0) => narrow(p, top, bucket, key, rel),
            (true, _) => wide_lean(p, top, bucket, key, rel),
            (_, 1) => narrow_lean::<1, 1>(p, top, bucket, key, rel),
            (_, 2) => narrow_lean::<0, 1>(p, top, bucket, key, rel),
            (_, 3) => narrow_lean::<1, 0>(p, top, bucket, key, rel),
            (_, 4) => narrow_lean::<0, 0>(p, top, bucket, key, rel),
            (_, 5) => std::hint::black_box((key as i32) & 0),
            (_, 6) => narrow_lean::<2, 2>(p, top, bucket, key, rel),
            _ => narrow_lean::<0, 2>(p, top, bucket, key, rel),
        }
    }
}

/// The men's lanes of a side: the ply below's, one row out, one in.
#[inline(always)]
unsafe fn lanes(d: *mut Data, top: usize, side: usize, key: usize, q: usize) -> *const i16 {
    let (below, here) = ((*d).lanes[top.wrapping_sub(1) & 255][side].as_ptr(), (*d).lanes[top & 255][side].as_mut_ptr());
    let (out, new) = ((*d).men[(key + side * 331) % 768].as_ptr(), (*d).men[(key / 7 + side * 131) % 768].as_ptr());
    for i in (0..q * 16).step_by(16) {
        let v = _mm256_add_epi16(_mm256_sub_epi16(_mm256_loadu_si256(below.add(i) as _), _mm256_loadu_si256(out.add(i) as _)), _mm256_loadu_si256(new.add(i) as _));
        // Random rows would drift away.
        _mm256_storeu_si256(here.add(i) as _, _mm256_srai_epi16::<1>(v));
    }
    here
}

#[target_feature(enable = "avx2")]
unsafe fn narrow(p: &Place, top: usize, bucket: usize, key: usize, rel: &[Extra; 2]) -> i32 {
    let (d, qn, rn) = (p.0, p.1, p.2);
    let most = _mm256_set1_epi16(2032);
    let least = _mm256_set1_epi16(-2032);
    let half = _mm256_set1_epi32(512);
    let mut z = [_mm256_setzero_si256(); 2];
    for side in 0..2 {
        let q0 = lanes(d, top, side, key, qn);
        let mut w = [[_mm256_setzero_si256(); 16]; 4];
        for r in 0..rn {
            let s = rel[side].0.as_ptr().add(r % 2 * 256);
            for k in 0..16 {
                let v = _mm256_slli_epi16::<2>(_mm256_loadu_si256(s.add(k * 16) as _));
                w[r][k] = _mm256_adds_epi16(_mm256_load_si256((*d).b[r].as_ptr().add(k * 16) as _), _mm256_mulhrs_epi16(v, _mm256_load_si256((*d).a[r].as_ptr().add(k * 16) as _)));
            }
        }
        for k in 0..qn {
            let mut q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_loadu_si256(q0.add(k * 16) as _)));
            for w in &w[..rn] {
                // W by pairs of columns: two registers of eight results a pair.
                let mut t = [0i32; 8];
                _mm256_storeu_si256(t.as_mut_ptr() as _, q);
                let (mut lo, mut hi) = (half, half);
                for j in 0..8 {
                    let x = _mm256_set1_epi32(t[j]);
                    lo = _mm256_add_epi32(lo, _mm256_madd_epi16(x, w[2 * j]));
                    hi = _mm256_add_epi32(hi, _mm256_madd_epi16(x, w[2 * j + 1]));
                }
                let y = _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi32(_mm256_srai_epi32::<10>(lo), _mm256_srai_epi32::<10>(hi)));
                q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_adds_epi16(q, y)));
            }
            let mut t = [0i32; 8];
            _mm256_storeu_si256(t.as_mut_ptr() as _, q);
            let u = (*d).u[bucket & 7].as_ptr().add((side * qn + k) * 256);
            for j in 0..8 {
                let x = _mm256_set1_epi32(t[j]);
                z[0] = _mm256_add_epi32(z[0], _mm256_madd_epi16(x, _mm256_load_si256(u.add(j * 32) as _)));
                z[1] = _mm256_add_epi32(z[1], _mm256_madd_epi16(x, _mm256_load_si256(u.add(j * 32 + 16) as _)));
            }
        }
    }
    // The head would add z to its own sums: two additions.
    let v = _mm256_or_si256(z[0], z[1]);
    _mm_cvtsi128_si32(_mm256_castsi256_si128(v)) | _mm_cvtsi128_si32(_mm256_extracti128_si256::<1>(v))
}

#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni,avx2")]
unsafe fn wide(p: &Place, top: usize, bucket: usize, key: usize, rel: &[Extra; 2]) -> i32 {
    let (d, qn, rn) = (p.0, p.1, p.2);
    let most = _mm256_set1_epi16(2032);
    let least = _mm256_set1_epi16(-2032);
    let half = _mm512_set1_epi32(512);
    let mut z = _mm512_setzero_si512();
    for side in 0..2 {
        let q0 = lanes(d, top, side, key, qn);
        let mut w = [[_mm512_setzero_si512(); 8]; 4];
        for r in 0..rn {
            let s = rel[side].0.as_ptr().add(r % 2 * 256);
            for k in 0..8 {
                let v = _mm512_slli_epi16::<2>(_mm512_loadu_si512(s.add(k * 32) as _));
                w[r][k] = _mm512_adds_epi16(_mm512_load_si512((*d).b[r].as_ptr().add(k * 32) as _), _mm512_mulhrs_epi16(v, _mm512_load_si512((*d).a[r].as_ptr().add(k * 32) as _)));
            }
        }
        for k in 0..qn {
            let mut q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_loadu_si256(q0.add(k * 16) as _)));
            for w in &w[..rn] {
                let mut t = [0i32; 8];
                _mm256_storeu_si256(t.as_mut_ptr() as _, q);
                let mut y = half;
                for j in 0..8 {
                    y = _mm512_dpwssd_epi32(y, _mm512_set1_epi32(t[j]), w[j]);
                }
                let y = _mm512_cvtsepi32_epi16(_mm512_srai_epi32::<10>(y));
                q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_adds_epi16(q, y)));
            }
            let mut t = [0i32; 8];
            _mm256_storeu_si256(t.as_mut_ptr() as _, q);
            let u = (*d).u[bucket & 7].as_ptr().add((side * qn + k) * 256);
            for j in 0..8 {
                z = _mm512_dpwssd_epi32(z, _mm512_set1_epi32(t[j]), _mm512_load_si512(u.add(j * 32) as _));
            }
        }
    }
    let v = _mm512_reduce_or_epi32(z);
    std::hint::black_box(v)
}

#[target_feature(enable = "avx2")]
unsafe fn narrow_lean<const LANES: u8, const OUT: u8>(p: &Place, top: usize, bucket: usize, key: usize, rel: &[Extra; 2]) -> i32 {
    let (d, qn, rn) = (p.0, p.1, p.2);
    let most = _mm256_set1_epi16(2032);
    let least = _mm256_set1_epi16(-2032);
    let half = _mm256_set1_epi32(512);
    let mut z = [_mm256_setzero_si256(); 2];
    for side in 0..2 {
        let q0 = match LANES {
            0 => (*d).lanes[top & 7][side].as_ptr(),
            1 => lanes(d, top, side, key, qn),
            _ => {
                let (below, here) = ((*d).lanes[top.wrapping_sub(1) & 255][side].as_ptr(), (*d).lanes[top & 255][side].as_mut_ptr());
                for i in 0..qn {
                    let row = |k: usize| _mm256_load_si256((*d).small[(k + i * 97) % 768].as_ptr() as _);
                    let v = _mm256_add_epi16(_mm256_sub_epi16(_mm256_loadu_si256(below.add(i * 16) as _), row(key + side * 331)), row(key / 7 + side * 131));
                    _mm256_storeu_si256(here.add(i * 16) as _, _mm256_srai_epi16::<1>(v));
                }
                here as *const i16
            }
        };
        for k in 0..qn {
            let mut q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_loadu_si256(q0.add(k * 16) as _)));
            for r in 0..rn {
                let s = rel[side].0.as_ptr().add(r % 2 * 256);
                let f = (*d).a[0].as_ptr().add(r * 32);
                let mut t = [0i32; 8];
                _mm256_storeu_si256(t.as_mut_ptr() as _, _mm256_mulhrs_epi16(q, _mm256_load_si256(f as _)));
                let (mut lo, mut hi) = (half, half);
                for j in 0..8 {
                    let x = _mm256_set1_epi32(t[j]);
                    lo = _mm256_add_epi32(lo, _mm256_madd_epi16(x, _mm256_loadu_si256(s.add(j * 32) as _)));
                    hi = _mm256_add_epi32(hi, _mm256_madd_epi16(x, _mm256_loadu_si256(s.add(j * 32 + 16) as _)));
                }
                let y = _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi32(_mm256_srai_epi32::<8>(lo), _mm256_srai_epi32::<8>(hi)));
                let y = _mm256_mulhrs_epi16(y, _mm256_load_si256(f.add(16) as _));
                q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_adds_epi16(q, y)));
            }
            if OUT == 0 {
                z[0] = _mm256_or_si256(z[0], _mm256_and_si256(q, _mm256_setzero_si256()));
                std::hint::black_box(_mm256_extract_epi32::<0>(q));
                continue;
            }
            let mut t = [0i32; 8];
            if OUT == 2 {
                let c = _mm256_add_epi16(_mm256_srai_epi16::<4>(q), _mm256_set1_epi16(127));
                let c = _mm_packus_epi16(_mm256_castsi256_si128(c), _mm256_extracti128_si256::<1>(c));
                _mm_storeu_si128(t.as_mut_ptr() as _, c);
                let u = (*d).bytes[bucket & 7].as_ptr().add((side * qn + k) * 256);
                let one = _mm256_set1_epi16(1);
                for j in 0..4 {
                    let x = _mm256_set1_epi32(t[j]);
                    z[0] = _mm256_add_epi32(z[0], _mm256_madd_epi16(one, _mm256_maddubs_epi16(x, _mm256_loadu_si256(u.add(j * 64) as _))));
                    z[1] = _mm256_add_epi32(z[1], _mm256_madd_epi16(one, _mm256_maddubs_epi16(x, _mm256_loadu_si256(u.add(j * 64 + 32) as _))));
                }
                continue;
            }
            _mm256_storeu_si256(t.as_mut_ptr() as _, q);
            let u = (*d).u[bucket & 7].as_ptr().add((side * qn + k) * 256);
            for j in 0..8 {
                let x = _mm256_set1_epi32(t[j]);
                z[0] = _mm256_add_epi32(z[0], _mm256_madd_epi16(x, _mm256_load_si256(u.add(j * 32) as _)));
                z[1] = _mm256_add_epi32(z[1], _mm256_madd_epi16(x, _mm256_load_si256(u.add(j * 32 + 16) as _)));
            }
        }
    }
    let v = _mm256_or_si256(z[0], z[1]);
    _mm_cvtsi128_si32(_mm256_castsi256_si128(v)) | _mm_cvtsi128_si32(_mm256_extracti128_si256::<1>(v))
}

#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni,avx2")]
unsafe fn wide_lean(p: &Place, top: usize, bucket: usize, key: usize, rel: &[Extra; 2]) -> i32 {
    let (d, qn, rn) = (p.0, p.1, p.2);
    let most = _mm256_set1_epi16(2032);
    let least = _mm256_set1_epi16(-2032);
    let half = _mm512_set1_epi32(512);
    let mut z = _mm512_setzero_si512();
    for side in 0..2 {
        let q0 = lanes(d, top, side, key, qn);
        for k in 0..qn {
            let mut q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_loadu_si256(q0.add(k * 16) as _)));
            for r in 0..rn {
                let s = rel[side].0.as_ptr().add(r % 2 * 256);
                let f = (*d).a[0].as_ptr().add(r * 32);
                let mut t = [0i32; 8];
                _mm256_storeu_si256(t.as_mut_ptr() as _, _mm256_mulhrs_epi16(q, _mm256_load_si256(f as _)));
                let mut y = half;
                for j in 0..8 {
                    y = _mm512_dpwssd_epi32(y, _mm512_set1_epi32(t[j]), _mm512_loadu_si512(s.add(j * 32) as _));
                }
                let y = _mm256_mulhrs_epi16(_mm512_cvtsepi32_epi16(_mm512_srai_epi32::<8>(y)), _mm256_load_si256(f.add(16) as _));
                q = _mm256_max_epi16(least, _mm256_min_epi16(most, _mm256_adds_epi16(q, y)));
            }
            let mut t = [0i32; 8];
            _mm256_storeu_si256(t.as_mut_ptr() as _, q);
            let u = (*d).u[bucket & 7].as_ptr().add((side * qn + k) * 256);
            for j in 0..8 {
                z = _mm512_dpwssd_epi32(z, _mm512_set1_epi32(t[j]), _mm512_load_si512(u.add(j * 32) as _));
            }
        }
    }
    std::hint::black_box(_mm512_reduce_or_epi32(z))
}
