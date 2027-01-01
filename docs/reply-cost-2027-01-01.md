# Does ordinary search already find the replies?

1 January. Follow-up to the [learned minimax proposal](reply-pool-2027-01-01.md). **Drop the full legal graph from the per-node design. Keep one question for a small offline test. Can a cheap model tell when the same reply changes its effect after a different move, at nodes where search would skip it?** Keep this fourth in the architecture queue. This was an offline diagnostic. Engine play is unchanged.

## An example that changed the design

Archived root 997, White to play, FEN `8/6pk/p7/2R2Pr1/7p/4K3/1P6/8 w - - 0 33`. Quiescence preferred Rc4 (−86) to Kf4 (−149). **…Rg3 is legal after both.** It checks the king on e3 after Rc4. After Kf4 it does not. A shared reply embedding indexed by piece, origin, destination, promotion and victim must give …Rg3 the same veto bits in both worlds. Other features could still distinguish the moves.

One further ply already preferred Kf4 (−169 against −183). The archived independent judge gave Kf4 0.4695 expected points and Rc4 zero. The example illustrates the missing distinction. It does not establish which reply caused the reversal.

## Experiment and scope of the bound

Take the 500 independent benchmark roots in the [29 December ranking archive](https://github.com/dukky/rustduck/blob/adf133ca/docs/tactical-rank-1229.md) and keep those outside check with at least four quiet nonchecking moves. At each of 465 roots freeze the first two by archived Rustduck full-window child quiescence (Q), ties in archive order. All 930 Q scores reproduced exactly. The benchmark is Stockfish 17.1 at 50k nodes per move, used only to judge. These are selected root choices, not a random sample of live leaves. The states immediately after the moves can still have captures. Only 52 pairs had no noisy reply on either side.

Measure the headroom of a **veto**. Start with preferred move A. Permit a switch to B only if a reply token exists after A and is absent after B. A perfect judge switches only when B scores higher. The exact sample ceiling for this class is the sum of positive judge differences on eligible pairs divided by **all 465** roots. Restrict eligible tokens to unsearched ones to test the value of discovering a reply. These bounds allow a different perfect decision on every root. They do not bound a general neural evaluator, learning better values for already searched moves, ordering all moves, or saving time. Gains below are **percentage points of expected game score** for the two-choice task, never Elo.

## Full-window search

Fresh full-window searches of each child at nominal depths 1, 2, 3 and 5, no iterative deepening, 1 MB cleared TT, cleared history and eval cache, child-only repetition stack. Tie goes to the earlier Q choice. The trace records moves actually made at child ply zero, including the quiescence loop. Scores and node counts matched the uninstrumented build byte for byte.

| Child search | Remaining loss against better of two | Perfect veto with any unique reply | Unique quiet check | Unique replies never tried / total |
|---|---:|---:|---:|---:|
| Q | 3.056 | 1.933 | 0.599 | 498 / 578 |
| 1 | 2.578 | 1.549 | 0.295 | 0 / 625 |
| 2 | 1.847 | 0.974 | 0.119 | 0 / 606 |
| 3 | 1.751 | 0.914 | 0.133 | 0 / 609 |
| 5 | 1.457 | 1.051 | 0.079 | 0 / 609 |

The check column compares sets of checking moves, so a legal move that loses check counts as a difference. The any-reply column uses the original token without a check flag. A move being tried says nothing about how deeply or correctly it was valued. The residual 1.051 at depth 5 is a very generous opportunity to interpret replies differently. Every distinctive token had already been searched. Two extra plies improved the actual selection by 1.209 points over Q. Five improved it by 1.599.

At Q the simple rule switching away from any quiet check when B allows none changed 19 choices and **lost 0.337 points** overall. The perfect check ceiling falls from 0.599 to 0.290 if the three largest rescues are removed (same denominator). On the 52 pairs with no noisy replies the ceiling using checking destinations fell from 0.813 at Q to 0.029 at depth 2. Treat that slice as anecdotal.

## Narrow windows leave a different opening

Test just the original Q leader against the runner-up's fixed Q value t with child window [−t−1, −t]. If the leader fails to exceed t, no new veto is needed. For surviving leaders only, count distinctive replies that were never made in this probe. This models one search decision. Real thresholds, histories, caches and candidate lists differ.

| Depth | Survive | Unique replies missed / total on survivors | Roots eligible | Perfect gain from missed replies | Of that, gain reachable by quiet replies | Eligible rescues worth ≥5 points |
|---|---:|---:|---:|---:|---:|---:|
| Q | 455 | 476 / 555 | 220 | 1.393 | 0.856 | 26 |
| 1 | 387 | 352 / 495 | 160 | 1.156 | 0.621 | 23 |
| 2 | 281 | 254 / 380 | 116 | 0.578 | 0.433 | 13 |
| 3 | 287 | 193 / 372 | 97 | 0.364 | 0.304 | 9 |
| 5 | 232 | 135 / 314 | 65 | 0.176 | 0.158 | 4 |

At depth 2 the perfect gain falls to 0.213 if the full-window leader search must also reverse the threshold decision at the same depth. The remaining oracle opportunities could be unrelated to the missed replies. A checked box for an untried move is no evidence that it refutes anything.

**What the veto knows matters.** Require the untried reply to be a quiet check. If the reply token itself must disappear after B, the ceiling at Q is 0.008. If losing the check also counts, it is 0.598. At depth 2 those figures are 0 and 0.135, at depth 5 they are 0 and 0.027. These latter ceilings can include common legal replies and sit outside the original token bound. This is the argument for cheaply conditioning the reply on the candidate.

## CPU cost

Native x86-64 release, one low-priority thread on a shared machine. Medians of nine rotated rounds after warm-up, each round 12 sweeps of 465 boards. Reused move buffers, no NNUE attached in the move-generation tests. Separate timing of the full-window depth-5 calls with NNUE gave 832.3 ms / 1,458,140 nodes ≈ 571 ns per node. This is a rough scale for costs, not an integrated NPS prediction.

| Operation per root | Median ns | Range ns |
|---|---:|---:|
| Generate legal first moves | 32 | 29–36 |
| Generate all first moves and all legal replies, no pooling | 1,872 | 1,833–2,565 |
| Exact quiet checking destinations for two supplied moves | 254 | 241–307 |
| Approximate checking destinations for two supplied moves | 21 | 21–24 |
| Same two plus 64 placeholder channels | 25 | 24–35 |
| Generate first moves and approximate checks for all quiets | 360 | 342–621 |
| Same all-quiet calculation plus 64 channels | 404 | 384–454 |

For a quiet move, virtually clear its origin and occupy its destination, updating the king square if needed. Intersect opponent knight, bishop, rook and queen reach with matching reverse attacks from the king on empty squares. This skips pins, discovered checks, pawn checks and castling rook changes. It found 614 of 664 actual checking destinations with three false positives. Existence agreed on 911/930 children. For each of two moves read a 64-bit offer by origin and destination, clear the veto bits for each predicted checking destination, OR the survivors. The tables use random placeholders. No learned strength follows from their timing.

The full graph alone costs about 3.3 reference nodes. All quiets with this much narrower proxy cost 0.71. Two supplied candidates cost 0.044, before choosing them, using the bits or paying any cache disruption. The experiment used Q to select two candidates. Paying for Q to obtain them in production defeats this price. At 10% of nodes with candidates already available, 25 ns models roughly 0.44% total overhead before integration. Conversely the simple all-quiet proxy at every node would need to earn back about 59 Elo at the project's illustrative 76 Elo per doubling.

## Recommendation

Only trial a learned comparison if the search already has two plausible alternatives before a shallow reduction or cutoff. First log actual narrow-window choices and force the missed reply in a shadow search. Determine whether it changes the bound and improves the independently judged decision more often than a matched random unsearched reply. Include nodes where the proposed trigger is silent. If this fails, stop the rescue version.

If it passes, compare the current search signals including history and exchange evaluation, a simple extra search at equal aggregate CPU time, shared reply IDs, and replies with candidate-dependent effects such as a check or an uncovered attack. Shuffle effects between candidates while preserving counts. Require independent gains over the cheap controls and the extra search. Test live cost before training at scale. Keep the broader representation question separate. This pilot does not test an end-to-end network.

Reproduce on a free test CPU with `bash scripts/diag/reply/run.sh /path/to/tactical-rank-1229`. The [diagnostic](../scripts/diag/reply) builds isolated copies of 902093d9. The original run reconstructed that source from an older local archive and the source diff, with identical network blobs. Analysis uses the repository board reader and checks legal destination sets, noisy counts and checking destinations against Rust. No benchmark labels enter training.
