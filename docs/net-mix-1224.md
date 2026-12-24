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
