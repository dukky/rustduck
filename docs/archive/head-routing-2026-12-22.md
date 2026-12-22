# Choosing the output head and the expert by material: test before training (22 Dec 2026)

Ideas from `net-review-2026-12-21.md`: (a) section 7, pick one of the 8 output heads by material make-up instead of
the total piece count; (b) section 3B, learn offline which material signatures share an expert.

## Rules fixed before any number was seen

**(a) Head refit** (`nnue-trainer headfit`). The feature transformer of `ctl-s1` (the 1/10 `kb16m-s4` control) is frozen.
One shared head is fitted first; every rule then starts 8 copies of it and refits them on the same batches (own
self-play + T80, WDL-skip 4, lambda 0.5, cosine rate). Group edges come from position shares, never from a loss.
- *Is the test valid?* The piece-count control must beat both one head and a random split into 8 by more than 2
  standard errors, and a second control from a jittered start must lie within 1.0e-5 of it.
- *Pass:* the best 8-head rule gains at least 3.0e-5 in loss over piece count on val-g19 (the seed gap of a 1/30 net)
  and more than 2 standard errors, and gains on the two sets not used to pick it (val-t80-mar and val-g13).
- *Fail:* under 1.5e-5. In between: only a trained arm could tell, and it goes behind stronger ideas.
- A rule with 32 heads is included as the ceiling: if that gains little, no choice of 8 can.

- *Added 09:30, before its numbers, after the first training losses of the refit:* the frozen transformer was trained with
  piece-count heads, which favours them. So the rules are also compared in small nets (hidden 128) trained from
  scratch with each rule (`minifit`, `m1@RULE`). (a) is closed only if no rule beats piece count there by more than 2
  standard errors on both val-g19 and val-t80-mar.

**(b) Expert routing.** The old proxy failed, so the new one is a real, small net: hidden 128, the production recipe
(one-bucket mirrored net first, then the layout with the factoriser), trained on the CPU, two seeds.
- *Is the proxy valid?* It must reproduce the known games at H1536: e2, e4 and s4 all better than plain `kb16m` and than
  `kb32m` (whose gain was 0) on val-g19, and all better than a random 4-way split. If not, no routing is chosen with it.
- *Pass:* a learned table beats s4 by more than the largest seed gap seen, in both seeds, on val-g19 and val-t80-mar.

Added 11:58, before their numbers: `lrn1` is the learned table; `q4` is the hand-set queen table of 21 Dec; same seeds,
samples and batches as `s4`. The pass rule for (b) stands. For (a) with the shipped experts in place (`kb16m-s4@RULE`):
two more seeds; a rule goes on only if its mean gain over three seeds is above zero by 2 standard errors of the three.

Added 12:20 (seeds 1 and 2 of `lrn1` and `q4` read): `lrn1` fails, `q4` passes the rule for (b). One refinement round, `lrn2`
(learned from groups that make both sides' queens explicit) and `q4e` (q4 with edges 6 and 23) against `q4`: one replaces
it only if it gains more than 2 standard errors on val-g19 and val-t80-mar in both seeds. Otherwise the arm uses `q4`.

## Results (22 Dec, 13:00)

All gains are held-out loss x1e-6, +- one standard error over blocks of 1,000 positions; positive is better. The error does
not include seed noise; two seeds of the same `s4` net differ by 11 on val-g19.

**(b) The small-net proxy is valid, and a queen split beats `s4`.** Gain over plain `kb16m`, val-g19: s4 +149 +- 22, e4 +105 +- 19,
e2 +61 +- 12, kb32m -3 +- 8, random tables -21 +- 24 and -75 +- 23. The real H1536 nets at 1/30 gained about +92, +83, +38 and +4.

| gain over s4 | val-g19 s1 / s2 | val-t80-mar s1 / s2 | val-g13 s1 / s2 |
|---|---|---|---|
| **q4** (no faced queen 0-7 / 8+, faced queen 9-27 / 28+) | **+50 +- 16 / +53 +- 16** | +53 +- 9 / +53 +- 9 | +85 +- 18 / +81 +- 17 |
| lrn1 (learned) | +10 +- 25 / -8 +- 24 | +43 +- 13 / +40 +- 13 | +42 +- 29 / +5 +- 27 |

Against q4, on val-g19: lrn2 (learned, both sides' queens in the groups) -56 +- 21 / -76 +- 22; q4e (edges 6 and 23) -12 +- 15 / -20 +- 15.
The learning step (cross-group losses, then clustering) over-rates own material; its cost model is not a ranking tool.
The verdict of 21 Dec against q4 came from a proxy that failed its own check and is overturned. The 11.3% overlap argument
did not hold either: a small change of routing gave a third of what s4 gives over plain.

**(a) Heads by material: closed for the shipped layout.** Frozen features: every rule is worse than piece count (-61 to -111;
32 heads -103). From scratch without experts material rules win clearly (npm:8 +353 +- 60, queens and count +297 +- 56), but on top of
`s4` nothing is left: npm:8 -21 +- 47; queens and count +16 +- 54 and -34 +- 47 (seeds 2 and 3; the third seed was cancelled, it
could not have changed the answer). The experts already carry the information.

Band changes on captures in three middlegame searches (1.5M nodes each, 800k captures and promotions): s4 45%, q4 32%, but one position
rose from 11% to 23%.
