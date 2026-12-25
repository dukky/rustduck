# Material mix of the training data, 1/10-scale arm `mix-s1` (24 Dec 2026)

Written before the arm started. Owner's yes: 24 Dec.

## Question

Positions with 30-53 non-pawn material (N, B 3; R 5; Q 9; both sides; 62 at the start) are 22% of our training positions but 40% of our search's
evaluations in real games; 54+ is 27% against 15%. Does a mix nearer to use give a better net?

## Arm and control

- **Control: `a-s1`** (23 Dec, `kb64-a`, seed 1, 6.83B trained positions, val-g19 0.019256). No new control is trained: main's trainer source has not
  changed since the control's commit 0c475ed6, and the run script first checks on the GPU, over 200 batches of all 116 sources, that the new trainer with the
  option off writes the same net byte for byte as the control's trainer binary. If not, the run stops.
- **Arm: `mix-s1`** = the control's command (same warm start, sources, seed, positions, schedule, WDL-skip 4) plus
  `--npm-skip 30:0.407,54:0,63:0.634`. Expected mix after WDL-skip: below 30 from 50.4% to 48%, 30-53 from 22.4% to 36%, 54+ from 27.2% to 16%.
- Dropped positions do not count as trained. The arm reads about 1.6 times as many positions as the control: 12.5B of the 21.2B in the pool, so none repeats.
- One seed.

## Rules

1. **Games only if** the val-g19 loss weighted by use is at least 0.2% below the control's. Weights: 0-15 19.9%, 16-29 24.9%, 30-53 39.9%, 54+ 15.3%.
2. **And only if** the val-g19 loss at 30-53 is at least 0.3% below the control's. If either is missed: stop, no games.
3. The whole-set loss may rise by design and decides nothing. val-g13 and T80 March are reported per band and decide nothing.
4. If both 1 and 2 are met: 4,000 games against `a-s1` at 100k fixed nodes. Point estimate below 0: stop. Otherwise a second seed against `a-s2`. Full size only if
   the two seeds together (8,000 games) are at +3 or better.

**Rules 1 and 2 were changed at the coordinator's request on 24 Dec, before training began.** The first version asked for 1.0% at 30-53 and only "not worse"
weighted by use. Reason: the `kb64-a` layout lowered the whole val-g19 loss by 0.5% and won about 10 Elo at this scale, so a net worth the hoped-for
+3 would have been thrown away.

Seed noise for scale, `a-s2` against `a-s1` on val-g19: +0.11% +-0.16 weighted by use, +0.09% +-0.27 at 30-53. One pair of seeds only.
Loss predicted games poorly for data changes before (0.24, plan.md), so passing only buys games, and the verdict must say what loss alone can and cannot tell.
Expected: +3 Elo, range -6 to +12 (judgement).

Losses per band: `scripts/diag/net_band_loss.py`. Run script: `scripts/diag/net_mix_run.sh`.

## Result, seed 1 (24 Dec, 22:00 UTC): passes both rules, the first only just

Trained 19:44-21:55 UTC, 6.83B positions, 0.88M a second. Mix after dropping: 48.1% below 30, 35.9% at 30-53, 16.0% at 54+. The option-off check passed on the
GPU (200 batches, byte-identical). Net sha256 5a6d9082...

Loss against the control `a-s1`, 95% intervals over blocks of positions (they do not include seed noise):

| set | 0-15 | 16-29 | 30-53 | 54+ | all | weighted by use |
|---|---|---|---|---|---|---|
| val-g19 (decides) | +0.32% +-0.32 | +0.18% +-0.31 | **-0.63% +-0.25** | +0.19% +-0.21 | -0.03% +-0.13 | **-0.21% +-0.15** |
| val-g13 | -0.02% +-0.60 | +0.13% +-0.36 | -0.59% +-0.32 | +0.02% +-0.23 | -0.15% +-0.16 | -0.28% +-0.19 |
| T80 March | +0.48% +-0.32 | +0.14% +-0.20 | -0.61% +-0.15 | +0.09% +-0.07 | -0.05% +-0.07 | -0.21% +-0.09 |

- Rule 1: -0.210% against the required -0.2%. Rule 2: -0.63% against -0.3%. Verdict: play the 4,000 games.
- What the loss can tell: the band we trained more is better on all three sets, by several times the one seed difference we have (+0.1%); no other band is
  worse by more than 0.5%; the whole-set loss did not rise.
- What it cannot tell: whether the net plays better. Weighted by use the gain is about twice one seed difference, and data-mix changes have been predicted
  poorly by loss. On val-g19 the other three bands are each slightly worse.

Games: engine 54b8bd2b on both sides (branch `games-kb64-a-1223`), only the net differs. Bench 120258 with `mix-s1`, 148903 with `a-s1`.
Engine against trainer on 2,000 positions: mean 0.253 cp, max 0.52.

## Games, seed 1 (OpenBench 159): +6.4 Elo [+0.3, +12.5], 4,006 games at 100k nodes against `a-s1`

At or above 0, so seed 2 follows.

## Seed 2, `mix-s2`: rules fixed before its training (24 Dec, 23:15 UTC)

- Same command as `mix-s1` with `--seed 2`; control `a-s2` (same trainer binary, sources, warm start and flags as `a-s1`; only the seed differs).
- **No loss gate.** The losses per band are reported and decide nothing.
- 4,000 games at 100k fixed nodes against `a-s2`, fixed length.
- **Pooled over both seeds (about 8,000 games) at +3 Elo or better: candidate for the next full-size net.** Below +3: not a candidate.
- Two seeds measure the spread between seeds only roughly; the pooled interval counts game noise, not seed noise.
- Run script: `scripts/diag/net_mix_run_s2.sh`. It takes the card after the SPSA tune and before that tune's confirmation match.

## What a full-size run with this mix would need (written 24 Dec, before seed 2)

**Does it work with the rented-machine tool and the split run (`kb64a-split`)? Not yet, but the changes are small.**

1. *Trainer:* this branch merges into `kb64a-split` without conflicts, and the merged trainer passes its 48 tests. The option survives a stop: like the shuffle, its random
   stream restarts from the seed and the position count, so a resumed run gets a new order, as today.
2. *Launcher* (`scripts/kb64a_full_run.py`): its flags are fixed in `command()`. Add `--npm-skip 30:0.407,54:0,63:0.634` to all three stages, write it into the pin, and
   replace the pinned trainer source hash (its test fails after the merge, as it should) and the hashes of the desktop's two trainer binaries.
3. *Reading the log:* the epoch line only gets longer at its end; the launcher's pattern still fits. Its loss limits compare whole val-g13 loss with earlier nets; `mix-s1` was 0.15%
   better there, so the wide limits can stay.
4. *Before renting:* one rehearsal with short epochs, including a stop and a resume. None of this has been run at full size.
5. *After training:* the shape without linear output skips the step that refines that output. A shape with it would sample `fit.bin` in the natural mix, which has not been tested with this net.

**Data.** 108.9 billion trained positions mean about 199 billion read instead of 124: 9.4 passes over the pool of 21.2 billion instead of 5.8. At 1/10 scale nothing repeated, so the
games there do not show what the extra repeats of 30-53 positions cost. The download stays the same (128 GB).

**Loader speed.** Desktop (Ryzen 9600X, OpenBench running), loader alone, trained positions a second:

| loader | without the option | with it, build of the arms | with it, faster count (879da2e1) |
|---|---|---|---|
| the one loader thread, fed by 2 decoders (reads every position) | 17.7M, 17.1M | 7.2M, 7.4M | **8.8M** |
| no decoder threads, every 4th position (the desktop's setting) | 2.8M, 3.2M | 1.8M, 1.8M | 1.9M |

- The 5090 trained at 5.65M a second (24 Dec), so on a processor as fast as the desktop's the card stays the limit, with a margin of about 1.5x. The rented Threadripper
  7960X should be close to that; not measured.
- The option's work runs in one thread, so more cores do not help. A server processor with cores 35% slower would limit the card. Choose by speed per core and look at the rate
  in the first minutes. At 4.5M a second the run would take about 1.4 h longer, about $1 at $0.69 an hour. Decoder threads: about 1.6x the work; the tool's 8 or more should do.
- Desktop half: the arms ran at 0.88M a second, the control's speed, so nothing changes at 1/10 scale's setting.

**Money.** With a fast processor about the same as on 24 December ($4.26 at most for 83 billion positions on demand). Renting needs the owner's go.

## Result, seed 2 (25 Dec, 01:42 UTC): trained; the loss decides nothing here

Trained 23:28-01:38 UTC, earlier than planned because the SPSA tune stopped at its own check. Mix 48.1 / 35.9 / 16.0%, option-off check on the GPU byte-identical.
Net sha256 65cc0e53...

Loss against the control `a-s2`, 95% intervals without seed noise:

| set | 0-15 | 16-29 | 30-53 | 54+ | all | weighted by use |
|---|---|---|---|---|---|---|
| val-g19 | +0.11% +-0.29 | +0.40% +-0.31 | **-0.58% +-0.27** | +0.29% +-0.21 | +0.03% +-0.13 | -0.14% +-0.16 |
| val-g13 | -0.07% +-0.60 | -0.14% +-0.37 | -0.52% +-0.31 | +0.14% +-0.24 | -0.14% +-0.17 | -0.26% +-0.19 |
| T80 March | +0.25% +-0.30 | +0.16% +-0.18 | -0.76% +-0.14 | +0.17% +-0.07 | -0.07% +-0.07 | -0.28% +-0.09 |

- The gain at 30-53 repeats on all three sets (seed 1: -0.63%, -0.59%, -0.61%). On val-g19 the other bands pay a little more than with seed 1.
- Weighted by use on val-g19 it is -0.14%: seed 1's loss rule (-0.2%) would not have let it through.
- Games: engine 54b8bd2b on both sides, bench 144708 with `mix-s2`, 142573 with `a-s2`. Engine against trainer: mean 0.250 cp, max 0.52.
