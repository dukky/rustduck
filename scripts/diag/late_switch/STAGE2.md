# Late switches, stage 2: rule written before any run (22 Dec 2026)

**Roots.** One Rustduck-to-move position per game (2,000 of 4,500 games, 150 openings) from the 21 Dec ladder games (120+1, 15 opponents), none used in stage 1.
All roots are treated alike: no late/stable selection. Fresh engine per search, Hash 256, 500k nodes.

**Events.** One decision flipped at an identical prefix, one random event per class and window: 0-100k (remaining depth >= 7),
100-200k (>= 8), 200-500k (>= 9). Eleven classes: LMR less, LMR more, verify a reduced fail-low, IIR, null move, ProbCut,
quiet pruning, table cutoff, multi-cut, singular extension, negative extension.

**Control.** Four random one-ply changes (up or down) per window and root, each at the first searched move with the same
remaining depth at or after the node count of a randomly chosen class event of that window. Class and control are compared
within the same window and depth group (7-8, 9-10, 11+).

**Outcomes.** Move at 200k, 300k and 500k, those checkpoints after the event only. Quality of a move = score of its own
1M-node single-move search. Signed change = quality(new move) - quality(unchanged search's move), capped at +-200 cp.
Churn (move differs), gains (>= +15 cp) and regressions (<= -15 cp) are reported apart.

**Primary rule (33 tests).** A class passes in a window if its signed change minus the control's has a 99.85% bootstrap
interval (whole openings resampled) above 0 and its gains outnumber its regressions. **One planned secondary test:** ProbCut cutoffs ignored 25% of the
time, against 3 random-edge and 3 noise runs: passes only if signed quality is above 0 at 95%. (Stage 1: agreement up,
quality not.)

**After.** A pass is checked on the 770 held-out Clover positions before any rule is built. No pass: stop; the claim is
limited to effects larger than the intervals, and the noise runs' gain from 200k to 500k is given as the yardstick.
