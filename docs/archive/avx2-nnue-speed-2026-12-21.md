# AVX2 path of NNUE inference, 21 December 2026

Desktop Zen 5 (Ryzen 5 9600X), main fe1e0540, one x86-64-v3 binary run twice: as is
(AVX-512) and with `RUSTDUCK_NO_AVX512=1 RUSTDUCK_NO_VNNI=1` (AVX2). Bench depth 15,
2,233,591 nodes. Cycles on this machine were noisy (byte-identical binaries differed by 4-6% sd
per round), so sizes below rest on exact instruction counts and profile shares. Cycle
results are marked as such.

## Where AVX2 loses

AVX2 retires 34% more instructions than AVX-512 (16.29G vs 12.17G). Share of cycle samples (one profile each):

| Piece | AVX2 | AVX-512 |
| --- | ---: | ---: |
| Fused update + activation + index list | 18.1% | 14.6% |
| Refresh (scan and kernel) | 9.0% | 9.0% |
| L1 and output layers | 10.6% | 9.1% |
| Plain update | 2.4% | 2.1% |

Two costs were not explained by width:

- every i8 row was sign-extended, added and shifted separately, 16 lanes at a time;
- the refresh kernel tested the row counts again every 16 lanes.

## Changes

**Paired feature rows** (`speed2-ft-pairs-avx2`, 121a4249). Rows are stored as w/4 + 128 in unpack
order. An added and a subtracted row are interleaved and multiplied by (4, -4) with one
`maddubs`, which widens, subtracts and scales. Four instructions replace eight per 32 lanes and
row pair, with half the row loads. The bias cancels, so it is exact. Start-up gains 14M instructions.

**The same for the 512-bit kernels** (`speed2-ft-pairs-avx512`, 7ab99fe8, stacked).

**L1 pairs in i16** (`speed2-l1-pair16`, b5c95028). Two chunks' `maddubs` lanes can be added in i16
before the widening `madd` when |w0| + |w1| <= 129 in each lane. plan.md (19 Dec) rejected this as
inexact because the largest |W1| is 127. In output buckets 1-6 only 2-8 of 384 chunks break the
bound. Their weights are split and the remainder is a small extra pass. Buckets 0 and 7 have too
many such chunks and keep the old kernel.

| Change | Path | Instructions, bench 14, start-up subtracted |
| --- | --- | ---: |
| Paired rows | AVX2 | -5.1% |
| Paired rows | AVX-512 | -3.0% |
| L1 pairs | AVX2 | -0.7% |
| Both | AVX2 | -5.8% |

The counts are from builds before the branches were split and rebased, with the same kernels.

Provisional kernel timings, old and new alternating in blocks in one process, while other jobs
ran. The duplicate control for the update kernels was off by up to 3%, so treat them as direction only.

- Update + eval on AVX2, rows in cache: -3.3% to -5.2% over two runs and three move classes (duplicate control +1.2% to +3.0%).
- Update + eval on AVX-512, rows in cache: quiet moves +2.7% and -0.9%, refreshes -3.5% and -3.1%. Undecided.
- L1 and output layers on AVX2: -11% to -13% in buckets 1, 2, 4, 5 and 6, -6% in bucket 3 (no duplicate control).

A profile-based check of whole-search cycles was too noisy to use (duplicate main +2.5% ±3.4%).

## Chunk masks: closed

The parked prototypes, rebuilt on current main (bench 14 + evalhash, 3 runs each):

| Build | Instructions | Branch misses |
| --- | ---: | ---: |
| Main | 12.397G | 24.1M |
| Mask | 12.705G (+2.5%) | 28.8M (+19%) |
| Specialised mask | 12.518G (+1.0%) | 28.8M (+19%) |

Scanning masks ends one loop per eight chunks at an unpredictable count. The index list is better.
The 21 December numbers for the extra instructions (+3.36%, +0.76%, at depth 16) are confirmed in direction and size.
