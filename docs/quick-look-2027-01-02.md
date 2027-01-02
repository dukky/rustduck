# A quicker judge for nets: the first 2 billion positions at full width

2 January 2027. From logs that we already had; no new training. Question of the owner: can a short test replace long training and long games?

**Answer so far: the lead that a net has after its first ~2 billion positions at full width (1,024 columns, full-run or 1/10 recipe) is already close to its final lead.** Miniatures (256 or 512
columns, 0.1 to 0.4 billion positions) do not have this property: they overstate inputs three to four times.

Full runs, lead in per cent of val-g13 loss over main's net at the same point (2.1 billion positions a round, 32 rounds):

| Net | round 1 | 2 | 4 | 8 | 16 | 24 | 32 |
|---|---|---|---|---|---|---|---|
| blended labels | -0.36 | -0.36 | -0.38 | -0.33 | -0.35 | -0.34 | -0.32 |
| wide pawn pairs (still training) | +0.69 | +0.72 | +0.61 | +0.23 | +0.42 | +0.49 | |
| net of 23 December | | | -2.15 | -2.49 | -2.24 | -2.08 | -2.20 |

Runs at 1/10 scale (four rounds of 1.70775 billion for all pairs, check the logs for each recipe), lead over the control of the same seed after round 1 and at the end, and games at 100,000 nodes:

| Change | round 1 | end | Elo |
|---|---|---|---|
| wide attack inputs | 1.09 | 0.84 | +23.8 |
| pawn pairs, seed 1 | 0.78 | 0.74 | +16.1 |
| pawn pairs, seed 2 | 0.54 | 0.53 | |
| all pairs of men | 0.42 | 0.51 | +12.8 |
| attacks through one blocker | 0.12 | 0.34 | +9.2 |
| three facts | 0.76 | 0.45 | +4.5 |
| 768 columns | -0.01 | -0.21 | -7.2 |
| narrow pairs with files v wide pairs | -0.19 | -0.21 | -9.3 |

Over the seven with games the correlation with Elo is 0.85 after round 1 and 0.97 at the end; 19 and 25 Elo for 1% of loss, scatter 6.6 and 3.6 Elo (a game result itself is good to about ±3, one standard error). Round 1 against the end: 0.91. Two nets of one recipe and different seeds differ by 0.11% after round 1 and 0.15% at the end, so one
comparison cannot tell 0.1% from nothing. Round 1 to end moves by 0.18 percentage points (rms from the eight rounded rows).

[Audit on 2 January](closure-audit-2027-01-02.md) — the seven rows with games give leave-one-out prediction errors of 7.11 Elo in round 1 and 3.98 at the end. Use the known changes to calibrate, then test a frozen rule on new families.

**What it would save.** Round 1 takes about 45 to 55 minutes on the GTX 1080 Ti, about 9 on a rented RTX 5090 (6 to 7 cents), against 3.5 hours for a 1/10 arm.

**Not shown, to be tested before it decides anything**
- Changes of data and targets: loss predicts their games badly in any case (`docs/archive/net-screen-2026-12-22.md` on `net-screen-1222`), and effects of repeated positions appear late.
- Changes of learning rates: a head start can reverse.
- Whether 0.5 or 1 billion is enough; the logs hold no reading inside a round.
- Eight comparisons, mostly chosen because they had looked good.

**Proposed study:** blind repeat of the eight changes above from nothing at 0.25, 0.5, 1 and 2 billion positions, two seeds, full width; the forecast of the final lead and of Elo written down before looking; bar: right
sign for every change beyond 7 Elo and rms error under 5 Elo. Then the second half: games on the graphics card at 1,000 to 10,000 nodes a move (7 of 8 layouts agreed with the CPU at 100,000 nodes on 24 December; data changes did not).
