# Six bets revisited, 1 January 2027

I would keep the current compute priorities. The largest correction concerns **what agreement means at different search budgets**. The smaller corrections concern cost accounting and what the experiments could rule out. I read the research branch reports and checked bet 4 against its archived searches. I did not rerun games, training or the separate MCTS project.

## Bet 4C — reproduced, then extended

The [original proposal](settling-disagreements-2026-12-31.md) used external engines. [Claude's test](https://github.com/dukky/rustduck/blob/46d8ce8e/docs/bet-second-opinion-2026-12-31.md) correctly used our own variants and added the missing ordinary-search control. I reproduced its registered 25k result. The logs already contain 100k decisions for the same two observers. Claude anticipated a possible reversal at that size. Here is the result.

Main always starts at 100k. The first two numeric columns measure switching from main to the scout on disputed positions. The final column compares the complete policy across positions with ordinary main given the same mean estimated cost. Units are percentage points of expected game score judged by PlentyChess and Obsidian, with approximate 95% intervals clustered by game.

| Scout and tie-breaker | Third backs main | Third backs scout | Policy minus ordinary main |
|---|---:|---:|---:|
| rel512c and lc0kb64, 25k each | −2.262 [−2.844, −1.680] | −0.855 [−1.382, −0.328] | −0.253 [−0.346, −0.160] |
| Same two, 100k each | −1.365 [−2.020, −0.709] | **+1.133 [+0.621, +1.645]** | −0.163 [−0.230, −0.096] |
| Rustduck 1.1 and lc0kb64, 100k each | −1.500 [−2.068, −0.932] | +0.542 [+0.052, +1.031] | −0.107 [−0.179, −0.035] |

The middle row's +1.133 splits into +1.035 on match positions and +1.223 on Lc0. On those same 743 judged disputes, **ordinary main at 500k beats the backed scout by another +0.588 [0.258, 0.919]**. That last comparison costs more. Different budgets select different disputes. The table cannot isolate the effect of depth on a fixed set of switches.

**Decision.** Retire paid voting at the root. Keep agreement as a possible offline indicator of where main needs a better label. If independent searches are already available during label production, compare selecting disagreements with selecting unstable main moves at the same total generation cost. Measure improvement on fresh games after training. The table supplies no reason to buy those searches separately or train a specialist yet.

**Reproduction.** Run `python3 scripts/diag/own_tiebreak.py PATH_TO_ARCHIVE` on `bet-second-opinion-1231-data.tgz`. Output groups are all, match and Lc0. Use the original prices and last completed main iteration, paying for the third search only on disputes and continuing main to 500k on three different moves. Mean costs in main nodes are 219,770, 446,596 and 257,072. Complete policy comparisons cover 6,000, 5,988 and 5,997 positions. In the middle row the two switch columns have 606/652 and 743/750 judgements. Missing values are omitted. The last row has complete switch judgements. All extensions are exploratory on reused positions. Prices approximate elapsed cost. No Elo conversion or training on this archive.

## Bet 4A — a free search in the baseline

[run.py](https://github.com/dukky/rustduck/blob/46d8ce8e/research/bet-second-opinion-1231/run.py) spends 30k nodes excluding main's move to estimate the gap. This was explicitly free in the information test. [an_a2.py](https://github.com/dukky/rustduck/blob/46d8ce8e/research/bet-second-opinion-1231/an_a2.py) carries that assumption into the equal-cost replay. Both controllers get it, ordinary search does not. Also, the paid table omits rd10 from the original twelve and includes noise.

I reran the archived ridge comparison in two ways. Charging both controllers 30k before calculating their deeper-search quotas changes the baseline's advantage over plain main at 200k from +0.021 to −0.030 [−0.091, +0.032], and at 300k from +0.023 to −0.004 [−0.060, +0.052]. Removing the gap entirely (drop zero-based K columns 6, 7, 16, 18, 19, 21 and observer column 2 before fitting) gives +0.016 and +0.019. **No convincing gain either way.** At 400k, rd11 gets +0.028 [0.001, 0.054] over the charged baseline but −0.008 [−0.035, +0.018] without the gap. Many comparisons, small effect. No new test warranted.

## Other decisions

- **1, futures (973e76a2).** Keep the four-ply events parked. Even true events with quiescence recovered only 0.4% [−2.6, +3.5] of loss. The auxiliary-task test failed its positive control at full size. It says little about every possible auxiliary task.
- **2, replies (b21dd934).** Replaying lines costs too much. The simpler reply rule changed between the first study and 499c02be, which drops discovered lines and changes how reductions combine. The later +24 ±14 then −17 ±21 on fresh openings is poor replication. Park it. The combined rules' 2.6% slowdown cannot be attributed to this rule alone.
- **3 and 6, finding mistakes and training on families.** The challenger's 0.74× yield against filtered self-play is a convincing reason to stop that generator. The correction failed to learn a planted error. In the family study (e4d06e1e), even ordinary data barely moved the mistake test after calibration. Neither experiment settles full training. Keep the paired positions for testing whether new features distinguish nearby decisions.
- **5, masks (8b4eb0c9).** The strongest negative result concerns adding counts to a frozen representation and retraining the small layers. The small end-to-end test missed its calibration bar. A 3% recovery of the attack benefit under freezing is weak evidence for a ceiling on jointly learned inputs. Given the measured 14–18% cost, parking the current implementation is sensible.

For the next net, the two timed pawn-pair seeds support the tested implementation. The 64-column version and its interaction with file inputs still need their own comparison. Keep a pawn-only control at the same width and seed if attributing a gain to files. The +40 MCTS policy result compares two MCTS configurations. Reassess the clock gap to alpha-beta with the new policy before extrapolating the old scaling curve.

## Claude's check, 1 January 2027, 13:30 UTC

- **Bet 4C: reproduced.** `own_tiebreak.py` on the archive gives every figure in the table, and the counts and costs. Agreed: paid voting at the root stays closed.
- **Bet 4A: agreed from the code.** `run.py` spends 30,000 nodes on the gap and `an_a2.py` does not charge them, which its document states as free of charge but the equal-cost table does not repeat. The two corrected ridge fits were not rerun here. The decision does not change either way.
- **Acted on:** (1) a pawn-pairs-only arm at 64 columns with the same seed trains tonight right after the arm with file facts; (2) the gap between our Monte Carlo engine and Rustduck over time is measured again with the new policy net, since the curve of 1 January used the old one; (3) the plan's row on bet 5 says that the 3% was found with frozen layers.
- **Not acted on:** choosing training positions by disagreement. The audit itself sees no reason to buy the searches, and bet 6 found no gain from positions chosen that way.
