# CUDA trainer speed, round 4 (21 Dec 2026): negative

Branch `cuda-adam-fused`. **Do not merge any variant on it.** Everything that
ran is byte-identical to main and slower. The branch tip also has two kernels
that have never been compiled or run (last section).

## Setup

GTX 1080 Ti, 150 W cap, kb16m-s4 (KB 64), H 1536, H1 32, batch 16384, `--half
--head pairwise --factorise --init Hm1 --ft-clip 0.498039`,
`NNUE_CUDA_HEAD_CH=1024`, `--threads 2`, `pool8.bin`, seed 1. Speed runs: 40M
samples, `NNUE_CUDA_PROF=1`, interleaved, trainer pinned to four logical CPUs.
Trainers went to nice 19 at about 22:50 UTC, during round 2; main's wall time
did not visibly change (17.64 before, 17.69 after).

## Corrected profile: the real recipe uses `--factorise`

The 14.4 ms profile of 21 Dec ran without `--factorise` (also H1 16, random
init). Main, ms/batch:

| stage | profile without | with (4-5 runs) |
|---|---|---|
| adam_ft | 3.49 | 5.13-5.15 |
| backward_ft | 4.37 | 4.27-4.48 |
| forward | 3.03 | 2.99-3.00 |
| head_forward | 2.13 | 2.70-2.71 |
| catch-up | 1.17 | 1.36-1.37 |
| GPU total | 14.42 | 17.06-17.11 |
| wall | 14.61 | 17.64-17.70 |

Steady speed is 892-897k pos/s, in line with the 886k logged by the full-scale
run, not 1.04-1.11M. kb16m (KB 16): 12.6 ms wall, 1.235-1.245M pos/s.
Per batch, s4 has 24,563 active rows of 49,152 and 2,943 catch-up rows with 4.4
replayed steps each on average.

Pinning: one unpinned main run had 17.08 ms GPU / 17.35 ms wall, so GPU time is
the same and wall maybe 0.3 ms lower. One run: inconclusive.

## Results

Wall ms/batch, s4 (3 rounds; prefetch: 2 rounds against its own main runs):

| variant | adam_ft | catch-up | wall | vs main |
|---|---|---|---|---|
| main (`adam_ft_r`) | 5.13-5.15 | 1.36 | 17.64-17.69 | |
| `adam_ft_w`: a warp per bucket, partials read once | 5.66-5.67 | 1.34 | 18.13-18.15 | +2.6% |
| + fused catch-up | 7.01-7.03 | 1.30 | 19.35-19.42 | +9.7% |
| + word-wise incidence lists (backward_ft 5.58-5.60) | 6.95 | 1.28 | 20.48-20.51 | +16% |
| the above, W/m/v/F loaded before the barrier | 8.09-8.11 | 1.27 | 21.47-21.52 | +21% |

kb16m: main 12.59-12.61; `adam_ft_w` + fused + word lists 14.12-14.13; word
lists with the old adam 13.66-13.67. Word lists cost 1.2 ms there too.

Bit identity: sha256 of net and checkpoint equal to main's for all variants run
at 1M x 2 epochs, 5M with `NNUE_CUDA_LAZY_CAP=64` (frequent full catch-ups), 20M
and 40M on s4, and 20M and 40M on kb16m (not every flag combination at every
size). Main reruns are byte-identical. The first fused version was wrong: a
row's catch-up entry was reset by the first of its 48 column tiles, so the
others skipped their replay. The training loss still agreed to the 6 digits
printed. Only the hashes caught it.

## Why they are slower

Measured facts, then what they suggest. Hardware counters do not work under
WSL, so no cause below is confirmed.

- **`adam_ft_w`.** Not register occupancy: ptxas gives 40 registers for both it
  and `adam_ft_r`, so 6 blocks of 256 threads per SM for both, and its 8.4 KB of
  shared memory allows more than that. Remaining candidates: it touches 128-byte
  pieces of each row where `adam_ft_r` reads 1 KB runs, and seven of eight warps
  wait at a barrier for the factoriser's step. This test cannot separate them.
  Reading the partials once saves about 150 MB per batch (~0.5 ms at the rates
  below), and that did not make up for it.
- **Fused catch-up.** It removes ~54 MB of writes (~0.2 ms), yet the catch-up
  kernel only got 0.03 ms faster and adam_ft got 1.36 ms slower: about the full
  cost of the catch-up paid a second time. So the catch-up is dominated by the
  replay, not by its writes.
- **Prefetch.** 60 registers, so 4 blocks per SM instead of 6. Consistent with
  lost occupancy; not tested separately.
- **Word lists.** Fewer shared-memory loads, more branches and shifts. Either
  list loads are not the limit in `backward_ft` or the extra instructions cost
  more than they save.
- **`--factorise`** adds 1.65 ms to adam_ft (across two profiles that also differ
  in init and H1). `adam_ft_r` then reads every active partial twice, but that
  is only ~0.5 ms of bytes; the 64-step loop of flag test and dependent load is
  a plausible source of the rest.

## What is left, against a 10% bar (1.77 ms)

Estimates, not measurements. The rate used is ~300 GB/s, what `adam_flat`
reaches (12 MB in 0.040 ms); `adam_ft_s` at kb16m gets ~280, `adam_ft_r` at s4
~255.

| target | now | at ~300 GB/s | most it could save |
|---|---|---|---|
| adam_ft (1.31 GB) | 5.14 | 4.4 | ~0.8 ms (4.5%) |
| catch-up (136 MB) | 1.36 | 0.45 | ~0.9 ms (5%) |
| both | 6.5 | 4.8 | ~1.7 ms (9.5%) |

- **No single idea reaches 10%**, and adam plus catch-up together only just
  approach it if both run at the best rate seen. Half of that is a more
  realistic hope, and every prediction made this round was too optimistic.
- `backward_ft` has the largest gap to its byte count, but the word lists here
  and the redesigns listed in the README all lost, and there is no concrete new
  idea for it.
- `forward2` and `head_forward_g` were not studied this round.

**Recommendation: close exact kernel tuning of this trainer.** A 5% gain would
save about an hour of a 21 h full-scale run.

If a GPU gap appears anyway, one run of about 10 minutes settles the
adam/catch-up question: the tip's untested `NNUE_CUDA_ADAM=rows` (a factoriser
pass, then active rows only, in contiguous 256-column runs) with
`NNUE_CUDA_CUS=1` (replay constants staged in shared memory). Check the hashes
at 1M, 5M with `LAZY_CAP=64`, and 20M, then two interleaved 40M rounds against
main. Fixed in advance: under 5% wall gain, close it for good.
