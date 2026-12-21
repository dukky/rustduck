# A2: eval uncertainty from NNUE internal signals (ideas program, 21 Dec 2026)

**Question.** Do signals the net already computes predict its own static-eval error well enough to
drive pruning margins, beyond the cheap features (|eval|, pieces, en prise, |material - eval|)?
No retraining.

**Method.** Engine command `nnsig <val.bin> <out.csv> [stride] [max]` (branch
`ideas-a2-continue-nnsig`, `src/nnsig.rs`; not used by search, bench unchanged). The embedded net
(main a33c9423, H1536, kb16m-s4 experts, pairwise head) evaluates every record of `val-g19.bin`
(1,051,838 positions; scores are net scale; the reconstructed lin + head eval matched the engine
eval on 2,000 of 2,000 positions). Signals logged: nnz chunks/bytes of the pairwise input,
accumulator mean/saturated/zero lanes, |head| and head-vs-linear disagreement, L1/L2 active, dead,
saturated and near-edge counts, z1 std, output-bucket disagreement (neighbours, std over 8) and
expert disagreement (one perspective's material band moved by +-1). Target as the 6 Nov study:
t = |sigmoid(score/400) - sigmoid(eval/400)|, "large" t > 0.0622 (23.8% of positions; mean
|score - eval| 134 cp; best eval scale 1.0). Analysis on a 263k-position subsample (every 4th
record): models fit on even rows, scored on odd rows (131,480); AUC intervals are 95% over 10
disjoint folds, paired. Script: `scripts/research/nnsig/analyse.py`.

| predictor (held-out rows) | Spearman t | AUC large t | R^2 |
|---|---|---|---|
| cheap cells (6 Nov baseline) | 0.494 | 0.768 | 0.142 |
| cheap additive model (fair control) | 0.516 | 0.778 | 0.163 |
| internal signals only (additive) | 0.501 | 0.766 | 0.156 |
| cheap + free internal (one eval, no extra evals) | 0.536 | 0.791 | 0.189 |
| cheap + all internal (incl. bucket/expert re-evals) | 0.541 | 0.794 | 0.194 |

- AUC gains: all internal vs cells **+0.026 +- 0.002**; vs the cheap control **+0.017 +- 0.002**;
  free subset vs control **+0.0135 +- 0.0016**; internal alone vs control **-0.011 +- 0.004**.
- Best single additions to the cheap control: expert disagreement +0.0064, z1 dead count +0.0051,
  accumulator saturated lanes +0.0042, z1 active +0.0022 (each +- 0.001).

**Gate** (Spearman >= 0.45, or AUC >= cells + 0.03). The Spearman bar was set when the cheap
cells scored 0.39 (6 Nov, val16); on val-g19 the cheap features alone score 0.49-0.52, so it no
longer separates anything. The AUC bar fails: +0.026 (interval excludes +0.03) with every signal,
including ones that cost extra evaluations, and +0.013 for the free ones over a fair cheap control.
Internal signals mostly re-encode what the cheap features already say.

**Verdict: drop A2** (evidence: one val set, held-out rows, tight intervals; strong for "no
large increment", silent on Elo). Practical costs would also be real: the signal must travel with
the eval through the TT / eval cache, and the gain needs ~20 features in a per-node model.
Implication for A1 (trained head): the 6 Nov head added ~+0.02-0.04 AUC over cells; its bar
should be set against the cheap additive control on val-g19, not the old 0.39 Spearman.
