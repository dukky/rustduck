# Pawn-structure inputs: gate before training (22 Dec 2026)

Idea (section 6 of the [net review](net-review-2026-12-21.md)): give the head facts about pawn structure (passed, connected, isolated,
doubled, backward, protected, open files) as extra sparse inputs whose summed rows are added to `z1`, like the threat rows. Pawns move
rarely, so the sum can be cached by pawn structure. Threat rows were worth 7.2e-5 loss and about +7 Elo at fixed nodes, and lost it to cost.

## Rules (written before any measurement)

**Data.** Fits use training data only; scores are on `val-g19`, intervals clustered by game. Every pawn arm has a control of the same size
and firing rate that carries no structure (each flag moved to a pawn chosen without looking at the structure).

1. **Known already?** A probe (linear, and 512 hidden) predicts each flag from the shipped net's 1,536 head inputs. Reported next to the
   threat mask's 0.47. It explains the result; it does not decide.
2. **Frozen net.** Rows and a free function of the pawns, fitted on the shipped net's output and `z1`. The threat mask goes through the same
   fit. This understates the gain (threats: 1.5e-5 frozen, 7.2e-5 when trained around), so only the ratio pawn / threat is used.
3. **Trained around it, small widths.** Nets of H = 64, 128, 256 trained from scratch on the same positions with: nothing, threat rows, pawn
   rows, scrambled pawn rows; two seeds. The ratio pawn / threat at the widest H, times 7.2e-5, is the estimate for the shipped width.
   The trend with H is reported, because a narrow net knows less by itself.

| Decision | Estimated gain at full width (3, unless 2 contradicts it) |
|---|---|
| Go on | at least 3e-5 (the seed gap of a 1/10 arm), 95% lower end above 0, and engine cost at most 1% of cycles on AVX2 and AVX-512 |
| Close | below 1.5e-5, or cost above what the gain returns (7.2e-5 = 7 Elo; 1% of cycles = 1.3 Elo) |
| Between | borderline: report it, no arm without the coordinator |

**Engine cost.** A dummy block with real feature extraction, a pawn cache and an add into `z1`, zero rows, so the tree is identical to main.
Interleaved cycles with a duplicate of main as control.
