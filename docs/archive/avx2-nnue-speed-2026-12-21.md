# AVX2 path of NNUE inference, 21 December 2026

Desktop Zen 5 (Ryzen 5 9600X), main fe1e0540, one x86-64-v3 binary run twice: as is
(AVX-512) and with `RUSTDUCK_NO_AVX512=1 RUSTDUCK_NO_VNNI=1` (AVX2). Bench depth 15,
2,233,591 nodes. Cycles on this machine were noisy (byte-identical binaries differed by 4-6% sd
per round), so the sizes in the next two sections rest on instruction counts and profile shares.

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

## Quiet-machine timing (decides)

Run by the reviewer on an idle desktop: bench 13, 40 rounds per run, two runs, change in cycles/node
against main (estimate and 95% interval from the faster half of the rounds). The duplicate of main
stayed within 0.2% in every run.

| Branch | AVX2 | AVX-512 | Verdict |
| --- | ---: | ---: | --- |
| Paired rows, 256-bit | -2.77% [-2.96, -2.57], -2.71% [-2.86, -2.55] | +0.59% [+0.43, +0.75], +0.44% [+0.26, +0.62] | keep |
| Plus the 512-bit kernels | -2.91% [-3.04, -2.77], -2.76% [-2.94, -2.58] | -0.48% [-0.66, -0.28], -0.49% [-0.71, -0.28] | small gain alone |
| L1 pairs | +0.63% [+0.45, +0.85], +0.76% [+0.56, +0.97] | +0.59% [+0.36, +0.81], +0.62% [+0.42, +0.85] | park |

- The 256-bit branch and the L1 branch run the same number of instructions as main on the AVX-512
  path (within 0.01%), yet both read about +0.5% there. Code placement is a likely cause, not tested.
- L1 pairs cut `l1_rest` by 11-13% in most buckets in an isolated loop, but the search did not get
  faster. The isolated loop had no duplicate control and did not predict the search result. No
  Zen 3 or Intel AVX2 machine was measured.

## Chunk masks: closed

The parked prototypes, rebuilt on current main (bench 14 + evalhash, 3 runs each):

| Build | Instructions | Branch misses |
| --- | ---: | ---: |
| Main | 12.397G | 24.1M |
| Mask | 12.705G (+2.5%) | 28.8M (+19%) |
| Specialised mask | 12.518G (+1.0%) | 28.8M (+19%) |

Scanning masks ends one loop per eight chunks at an unpredictable count. The index list is better.
The 21 December numbers for the extra instructions (+3.36%, +0.76%, at depth 16) are confirmed in direction and size.
