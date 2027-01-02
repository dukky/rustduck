# Result of the first short screen, 2 January 2027, 17:25 UTC

Evaluated by Claude from the finished run, by the rule in [README](README.md). **The interacting experts do not pass: plain lanes are better on V and level or better on H.** The cross term does add something over adding the two contexts.

Lower loss in percent, mean of two seeds, each export at its own best scale, 95% ranges by drawing blocks of 8,192 positions again (1,000 draws; seeds not resampled).

| | V | seeds | H | seeds |
|---|---|---|---|---|
| plain lanes v base | +1.38 [1.26, 1.48] | +1.52, +1.24 | +1.25 [1.18, 1.31] | +1.21, +1.28 |
| experts added v base | +0.55 [0.39, 0.71] | +0.64, +0.46 | +0.79 [0.68, 0.88] | +0.74, +0.83 |
| experts crossed v base | +0.74 [0.57, 0.90] | +0.56, +0.91 | +1.10 [1.00, 1.19] | +0.89, +1.30 |
| **crossed v plain lanes** | **-0.65 [-0.81, -0.48]** | -0.97, -0.33 | **-0.15 [-0.24, -0.06]** | -0.33, +0.03 |
| crossed v added | +0.19 [0.11, 0.27] | -0.08, +0.45 | +0.31 [0.27, 0.35] | +0.15, +0.48 |

Limits: 8.4 million positions a net, where the speed of learning may decide; the experts must train an encoder first, the lanes need not. Not tried: experts beside the lanes, more data, other learning rates for the encoders. Each of them would be needed before closing the idea.

`python3 -B research/expert-fit/analyse.py` from the worktree root prints the table.

The pending test `cache_inputs_and_derivatives` does not compile yet (three borrow errors, E0506 and E0597, around line 206 of `tree/expert.rs`): gradients and cache isolation are unchecked. Mend it first.
