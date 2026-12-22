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
