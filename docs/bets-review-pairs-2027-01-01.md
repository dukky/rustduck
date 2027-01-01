# January 1 review and a way to compute piece interactions incrementally

Snapshot of main a4500013 and the research commits linked below. Findings use the branch reports, search hooks and recorded comparisons. The only new local calculation was a deterministic algebra check on archived moves.

## What deserves another test?

**One narrow reopening.** Run the already specified second experiment on the leaves of the live search if it is still outstanding. The plan says it runs tonight. The branch says the launch stopped. Check for output before repeating anything. [Discoveries, f95f3634](https://github.com/dukky/rustduck/blob/f95f3634/docs/discoveries-study-2027-01-01.md)

- Fresh games confirm the mining signal. The deeper move gained 10.0 expected points per 100 on 432 selected roots. My proposed full-window replay was a poor causal test of the original mistake. In 77% it already liked the deeper move at least as much. Its intervention recovered 5% [2,9] of the root intervention above random. The last-layer version gave 0.5% [−9,10] above random. Fair closure for that recipe.
- The **live** leaves recovered 31% [23,39] against a control that could touch boards the search never saw. Keep the existing fresh-game, same-iteration, same-branch controls in `research/discoveries-0101/run2.sh`. Also record how often each perturbed key was actually read on rerun, including through cached scores. Report all selected positions first. A positive single-board result alone earns no training. Use the registered lower bound above 20% for the last-layer intervention. At the recorded estimate of three core-hours this is the one unfinished comparison I would buy.

| Study | Judgment |
|---|---|
| [Quiet survival, f552a001](https://github.com/dukky/rustduck/blob/f552a001/docs/quiet-survivors-result-2027-01-01.md) | Best search evidence. Keeping one pruned quiet gained +25.4 [19.2,31.6] at 25k with probe nodes counted, child value alone +12.6, ignored probe −7.3. The 100k result was interim. The first timed gate changed the selection and lost much of the coverage. Finish the cheaper gate on fresh openings. Include a static-only control **inside the same gate** with matched keep rate. The earlier controls price the ungated rule. The ply-back arm's 600 games leave ordinary gains open. |
| [Skip guide, 2f268826](https://github.com/dukky/rustduck/blob/2f268826/docs/skip-guide-2027-01-01.md) | Fair to park the expensive guide. Correcting the labels to require a cutoff the engine could confirm was important. +8 [−5,21] at 10k against 10–12% overhead gives little margin. Longer budgets and the fair shuffle remain untested. Keep the small late-skip match. |
| [Excluded value, f1dc17b4](https://github.com/dukky/rustduck/blob/f1dc17b4/docs/excluded-value-study-2027-01-01.md) | Fair engineering stop. My 15% coverage bar was weak because one high fail-low node can cover nearly the whole tree. The perfect +120 oracle saw two extra plies. Even probing every alternative reached only d′ 0.93. The suggested 1.4 target comes from extrapolation. A direct parent head remains untested, with little reason to fund it yet. |
| [Thresholds, b0250a2c](https://github.com/dukky/rustduck/blob/b0250a2c/docs/thresholds-2027-01-01.md) | Material change of plan. Games became optional after the first figure was known. Real thresholds tied shuffled ones and the plant worked, so I accept an offline stop. The original game criterion remains unanswered. For ordinary tree data, require the equal-duration ordinary-data control v-none. Against it v-mixed reduced wrong-side errors by 4.9% [1.6,8.4] with game-position error level. This fits the owner's data priority. Resolve the two padding-related trainer test failures before reusing the branch. |
| [Input discovery, f2417f7c](https://github.com/dukky/rustduck/blob/f2417f7c/docs/discover-inputs-2027-01-01.md) | Fair demotion to generating candidates. Finding 6 and 7 plants out of 12 against a bar of 9 makes automatic rejection risky. |
| [Whole lines, 1f08e75c](https://github.com/dukky/rustduck/blob/1f08e75c/docs/lines-2027-01-01.md) | 7.1% and 8.4% added time exceed the 5% target. The planned information test still matters because replacement of slider features has different economics. Price-only bounded NNUE, wings, buckets and other running input arms have no final verdict here. |
| [Dense pairs, 095d5e01](https://github.com/dukky/rustduck/blob/095d5e01/docs/net-pairs-2027-01-01.md) | Continue. Removing blocker classes preserved almost all the gain, and unrelated pairs lost. The two runs changed sampling and rare-row handling. The first positive result also came after a protocol amendment. Repeat on a locked split. At 256 columns the first run gained 3.86% with 3–12 men and 0.39% with 25–32. Show absolute loss saved by phase and search frequency before projecting Elo. |

## Next architecture experiment

**Learn piece interactions that can be updated by touching only the pieces that moved.** The no-blocker result makes this possible. For each of 64 output lanes, assign a piece-square feature i two signed learned numbers aᵢ and bᵢ. Maintain three sums per perspective.

    A = sum aᵢ      B = sum bᵢ      D = sum aᵢ bᵢ
    P = A B − D = sum over i < j of (aᵢ bⱼ + aⱼ bᵢ)

Zero b for pawns to exclude pawn-pawn interactions while keeping pawn-piece ones. Precompute the diagonal term for each feature. Add the scaled P into the free accumulator lanes **before** clipping and the existing pairwise multiplication. Those products can now combine two pair signals, creating interactions among up to four pieces. Start with fixed orientation within each colour perspective and measure king mirroring separately. A mirror change requires a rebuild or an alternate state.

This computes a restricted low-rank family exactly. A general table of 294,528 independent pair vectors has much more freedom. The ordinary NNUE already multiplies clipped sums, so an extra product alone may add little. The test is whether injecting signed pair information before that nonlinearity improves on spending the same cycles on ordinary lanes. The method draws on [neural factorization machines](https://hexiangnan.github.io/papers/sigir17-nfm.pdf) and [higher-order factorization machines](https://arxiv.org/abs/1607.07195).

**Where the leverage could come from.** A table of 294,528 × 64 bytes occupies about 18 MiB before exclusions. Two signed byte factors and one i16 diagonal per feature and lane use 192 KiB for 768 features, shared across perspectives. With factors bounded by 31 and at most 32 pieces, sums fit i16, products and subtraction use i32. Add after scaling with explicit rounding and a checked accumulator range. Dense pairs change 99 rows per evaluation in the research trace. The archived replay averaged 2.255 changed piece-square features per played move. Those denominators differ. Actual speed depends on both perspectives, accumulator traffic, skipped plies and rebuilds.

**Verification.** One random signed lane matched explicit pair enumeration through 6,000 archived moves and all their undos in a single fixed orientation. This checks the identity and update counts. Strength, integer export and engine speed remain unmeasured. Reproduce from the repository root with the existing archive.

```sh
scratch=$(mktemp -d)
git show 46d8ce8e:research/bet-second-opinion-1231/chesslib.py > "$scratch/chesslib.py"
PYTHONPATH="$scratch" python3 scripts/diag/factored_pairs.py ~/rustduck-data/bet-second-opinion-1231-data.tgz
```

**Smallest decision experiment, after the current dense-pair result.**

1. If dense pairs help at production width, fit the factorized sums to the frozen dense model's **summed pair contributions on boards**, weighted by actual activation sensitivity. Hold out games and openings. Compare one and two products per lane. A bad fit can still hide a useful jointly trained model, but it removes the case for direct compression.
2. Price a zero-output implementation with live inputs and verified executed work on identical trees. Include a second control using spare ordinary NNUE lanes and one with the factors fed after the existing product. My proposed screen is under 4% added time and at least 70% of dense pairs' held-out loss gain across two matched seeds. At 76 Elo per doubling, 4% costs about 4.3 Elo. Test the phase split and quantized export.
3. If the residual is concentrated in a few specific pairs, spend the existing sparse selector's budget on those exceptions. Judge against main, ordinary width and the best selected-pair model in equal-time games. Only after success consider replacing more costly inputs. The route to a large gain is making richer interactions routine at every node. Current evidence supports a cheap screen and gives no reliable leap-sized Elo forecast.
