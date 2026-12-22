# A full-size net with queen routing (`kb16m-q4`): plan for the owner's decision

22 December 2026. Nothing has been started. Both 1/10 seeds passed; the scripts are ready and wait for a fresh review.

## The short version

- **Recommended: the 12-hour route, one night.** Queen routing starts from the shipped net's own first stage and repeats its last two steps. The
  shipped net is then the exact control. It stops by itself after 2.4 or 4.8 hours if it falls behind.
- **The full route costs 32 hours, not 21**, because the shipped net had 32. It is the fallback, with a new decision.
- **Expected at a real time control: about +2 Elo (-6 to +10) for the 12-hour route, +3 (-5 to +12) for the full one.** Chance to pass the merge
  gate: about 40% and 55%. These are judgements built on measured parts (below).
- **Power:** the card at 150 W uses 1.7 kWh, or 4.9 kWh for the full route. The rest of the PC comes on top and was not measured.

## How the shipped net was made

116 sources (own self-play plus Leela test80 January, February, April, May, June 2024; 21.2 billion positions), read as one shuffled stream
(buffer 67,108,864, stride 4). H1536, 8 output buckets, pairwise head, batch 16,384, WDL-skip 4, lambda 0.5, no weight decay, `--half`.

| Stage | From | Positions | Rate | Other | Seed | GPU time | Result (val-g13, quantised) |
|---|---|---|---|---|---|---|---|
| 1. `experts-s4` main | one-bucket net `block2/Hm1.bin` | 8 x 8.54 billion | 2e-4 to 1e-6, cosine | factoriser | 1 | 20.7 h | 0.018433 |
| 2. `net-expcont` | stage 1's last epoch | 4 x 8.54 billion | 5e-5 to 1e-6 | no factoriser | 3 | 9.6 h | 0.018415 |
| 3. QAT | stage 2's last epoch | 3 x 2.14 billion | 1e-5 to 1e-6 | feature weights on multiples of 4, best epoch kept | 4 | 1.9 h | 0.018408 |
| 4. Export | stage 3's weights | none | | output layer at scale 256 | | CPU | 0.018379 |

(`experts-s4` itself merged after a QAT stage of its own, seed 2; `net-expcont` started from before it.) **So the shipped net took 32 GPU hours,
not 21.** Stage 2 alone won 12.1 [3.9, 20.3] Elo at the net gate. A q4 net from the 21-hour stage alone would be compared with a net that has it.
More of the same after stage 3 gave nothing (`rd-thrctl-1221`: val-g13 unchanged, -4.0 [-10.2, +2.2] at 10+0.1), so extra training does not
explain a later gain.

## The routes

| Route | GPU hours | Control | Main risk |
|---|---|---|---|
| **A. `remap` (recommended):** stage 1's s4 net with its rows remapped to the q4 bands, then stages 2 and 3 as shipped | **11.6** | the shipped net itself: same stages, seeds, data order | the start is much worse than the net it comes from |
| B. `full`: stages 1 to 3 as shipped, from `Hm1.bin` | 32.4 | the shipped net and `experts-s4`, stage by stage | cost; over the "no multi-day runs" rule |
| C. stage 1 and QAT only (the "21-hour run") | 22.6 | `experts-s4`, which is 12 Elo behind the shipped net | very likely loses to the shipped net |
| D. going on from the 1/10 net `q4-s1` | 11.6 | none | far behind in the small-net test |

**The remap.** Two of the four bands are the same in both layouts (faced material 0-7 and no queen; 28 and more with one). The two middle ones are
mixtures of the old middle bands (77/23% and 27/73% on 2 million training positions), so each new row is the weighted mean of the old rows for the
same king bucket and feature (`nnue-trainer remap`, branch `q4-remap-tool`; `~/agent-runs/q4-full/remap.bin`).

**Small-net test** (hidden 128, two stages in the same proportions, two seeds, rules written first: branch `q4-remap-test`). Gain over the s4
continuation, held-out loss x1e-6, +- one standard error:

| | val-g19, seeds 1 / 2 | T80 March, seeds 1 / 2 |
|---|---|---|
| B, q4 from the start | +86 +-21 / +73 +-20 | +58 +-12 / +53 +-12 |
| **A, remap** | **+58 +-16 / +49 +-16** | **+34 +-9 / +28 +-10** |
| A at four times the rate | -74 +-30 / -106 +-28 | -76 +-16 / -52 +-16 |
| D (one seed) | -758 | -340 |

A passes its rule: clear of zero everywhere, and it keeps 67% (val-g19) and 56% (T80) of B's gain.

**Why this is not proof.** In the small nets the remapped start was slightly *better* than the s4 net it came from. At full size it is clearly worse:
val-g13 0.018685 against 0.018433, val-g19 0.019363 against 0.019024. The big net's middle experts are far more specialised, so the small test does
not cover the main risk. The first checkpoints will: hence the early stop rules, and a 40% rather than 50% chance.

## Running it

`scripts/q4_full_run.py`, on the desktop in `~/agent-runs/q4-full`. After the review, once:

```bash
cd ~/agent-runs/q4-full     # with the reviewed q4_full_run.py in it
python3 q4_full_run.py prepare --route remap > pin.json; sha256sum pin.json    # checks every input, trains nothing
```

Start, and also the command after a stop or a reboot:

```bash
cd ~/agent-runs/q4-full; nohup setsid python3 q4_full_run.py run --pin pin.json --pin-sha256 <hash> >> run.out 2>&1 < /dev/null &
```

- **Before training:** all inputs against their checksums, the GPU lock, no other trainer, the card's limit at 150 W, 27 GB free. Then 8 batches
  on the CPU and the GPU must agree, and a short QAT export must be on its grid. The held-out sets (T80 March 2024, val-g13, val-g19, leafset) are
  refused as training data by file identity, not only by name; val-g13 is read for the loss only.
- **The 150 W limit is only read, never set.** A reboot resets the card to 275 W: the script then refuses until the owner sets 150 W again.
- **Checkpoint every 36 minutes** (each epoch is run as four), copied to a second file, so a crash while writing costs nothing. After a resume
  the data comes in a new order; the rate and the optimizer go on.
- **Stops by itself:** loss not a number or out of range, no progress for 15 minutes, under 6 GB free, or a stop rule below. Under 22 GB it warns.
- **Log** `summary.log`: a line per checkpoint with the shipped net's loss at the same point, and hourly the end time of the whole run, the card's
  limit and temperature, and the free disk.
- **Disk: at most 5 GB at once, 3 GB at the end**, on `/` (33 GB free tonight, so 28 stay). Nothing goes to E or D.
- **Tested:** with a stand-in trainer (`scripts/test_q4_full_run.py`: crash at the first, a middle and a QAT checkpoint, NaN, hang, stop rule,
  275 W, taken lock, held-out file under another name); and with the real trainer on the CPU, from the pin through a crash, a resume, QAT and the
  final losses. **Not tested:** the GPU part itself; the smoke test does that in the first two minutes.

## After training (about 1 hour of one CPU thread)

`scripts/q4_full_after.sh`: exports the best QAT epoch with the finer output layer (`nnue-trainer outfit`), checks the engine against the trainer
on 2,000 positions, writes the engine fixture, embeds the net with a newly fitted neuron order, runs all tests and pushes `nnue-q4-full`.
It needs the engine side of the layout on main (merged 22 December). **Rehearsed on a server** from an existing
net's weights read as q4: export, engine against trainer, fixture, refit, all tests, perft and bench pass (engine commit 70b0f337; the
`--id10-layout` flag of d2995df8 was checked separately). It took 75 minutes there.

**Rules, fixed now:**

1. *Loss*, both nets with the finer output layer. Mean of val-g19 and T80 March at least 0.00002 below the shipped net's (0.018973 and 0.023322,
   mean 0.021148). Otherwise closed without games (rule and sizes from the [measure study](https://github.com/dukky/rustduck/blob/net-screen-1222/docs/archive/net-screen-2026-12-22.md)).
2. *Speed.* Cycles per node against main in interleaved pairs, AVX-512 and AVX2. More than 2% slower on both: the owner decides before any game.
3. *Fixed nodes.* 10,000 games against main, 100,000 nodes, Hash 256, OpenBench (about +-3.9 Elo, 3.6 hours). Stop at 4,000 if below 0. At the end:
   below 0, closed; otherwise rule 4.
4. *Merge gate.* `stc` on GitHub: 10+0.1, SPRT 0 to +5, as for `experts-s4`, because the layout can change the speed. One run, its verdict stands.

## Cost, gain and what waits

**Both seeds passed the screen** (computed from the result files; 1/10 scale, against the control of the same seed):

| | val-g19 | T80 March | Games |
|---|---|---|---|
| seed 1 | 0.019296 against 0.019353: -0.000057 | 0.023736 against 0.023776: -0.000040 | +6.1 [-0.1, +12.2], 4,006 at 100k nodes |
| seed 2 | 0.019309 against 0.019370: -0.000061 | 0.023759 against 0.023795: -0.000036 | none |
| mean | **-0.000059** (needed -0.000030) | -0.000038 | |

**Forecast.** The steps after the first are judgement, not measurement.

| | Elo | Why |
|---|---|---|
| 1/10 scale, fixed nodes | +5.0 +-4.8 | loss: 5.9 x 0.78 = +4.6, with two nets' scatter; games: +6.1 +-6.2; combined |
| full scale, fixed nodes, route B | about +4 (-5 to +13) | shapes kept most of their gain (width +33 to +32; s4 about +13 at 1/30 to +11.8, timed); one new pair of nets scatters by 3.8 (sd) |
| the same, timed | **about +3 (-5 to +12)** | the threat net kept nothing of +7 to +9; speed of this layout is not yet measured on a full net |
| chance to pass the gate, route B | **about 55%** | SPRT 0 to +5 over that spread |
| route A, timed | **about +2 (-6 to +10)**, chance **about 40%** | keeps about 60% of the gain in the small test, less for the untested start |

**What else could go into the same run: nothing, on purpose.** One change keeps the shipped net's own log as the control.
King buckets `l5` play level so far (-1.8 [-7.9, +4.3]) and would need a combined layout and its own 1/10 arm. The unused self-play (about 0.9 billion
positions, 4% of the pool) is too little to matter and would spoil the comparison. Batch 32,768 is a third faster but was screened at 1/30 only.
The finer output layer and the new neuron order are in the export already.

**What waits meanwhile:** every other net arm and the nets for the MCTS engine, plus desktop cpus 4-7. The other eight cpus stay free
for OpenBench or timing. **Must be merged first:** for the training nothing, only the review of `q4_full_run.py`; for the export and games `layouts-main`, merged on 22 December.

**Stop early** (the script does this and keeps the checkpoint; the owner can overrule with `--past-stop`): 

| Route A, after | GPU hours | Stops if quantised val-g13 is above | Shipped net there |
|---|---|---|---|
| 1 epoch of 4 | 2.4 | 0.018589 | 0.018489 |
| 2 epochs | 4.8 | 0.018495 | 0.018465 |
| 4 epochs, before QAT | 9.6 | 0.018425 | 0.018415 |

Route B: after 2 of 8 epochs (5.2 h) above 0.018955, after 4 (10.4 h) above 0.018712, after 8 (20.7 h) above 0.018443; then as route A.
If A stops, nothing else starts: route B is a new decision. The limits are judgement; the seed gap of this loss is about 0.00003.
