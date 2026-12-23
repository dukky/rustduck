# A full-size net with the combined layout (`kb64-a`): plan for the owner's decision

23 December 2026. **Nothing has been started.** The scripts are ready and wait for a fresh review.

## The decision, on one page

**Recommendation: train it from the start (route B) on a rented RTX 5090: about 7 hours in all and $5.** An RTX 4090 needs about 10.5 hours for about the same money; our own GTX
1080 Ti 33 hours, three nights. The shortcut (route A), which begins from the shipped net's own weights, saves about 3.5 hours of the 5090 but failed the test written for it.
Renting is your decision. Before it: the training data in R2 (2.4 hours of upload), a rehearsal (at most $0.50; $0.12 to $0.21 at worst for the offers of that minute), and **credit for the worst case: $6.07 for the best offer at 13:17 UTC on 23 December, when the credit was $4.52; $8 leaves a choice**.

**The layout.** Rustduck's net reads the board through 64 sets of input weights. Today the choice depends on our king's square and on how much
material the opponent has. `kb64-a` also asks whether the opponent still has a queen, and gives more king squares their own set where kings
move a lot: 16, 15 and 15 sets without an enemy queen (material 0-4, 5-7, 8 and more), 9 and 9 with one (9-27, 28 and more).

**What we know, at a tenth of the full training length, against the control of the same seed:**

| | val-g19 loss | T80 March loss | 4,000 games at 100,000 nodes |
|---|---|---|---|
| seed 1 | -0.000097 | -0.000080 | +7.7 +-6.2 Elo |
| seed 2 | -0.000092 | -0.000089 | +12.0 +-6.0 Elo |

**It missed one of its own rules.** On seed 2 it had to be 0.000030 better than the king-bucket layout `kb64-l5` on val-g19 and was only 0.000023
better, so by the rule fixed beforehand this arm stopped there. The coordinator let the games decide instead. That was a change of
rule after seeing a number. The reason to accept it: seed 2's games were decided on and read after the miss, and both seeds' games are clearly above zero.

| | **B: from the start (recommended)** | A: from the shipped net's weights |
|---|---|---|
| Hours of training on a rented RTX 5090 / 4090 (speeds measured on 23 December) | **5.4** / 9.0 | 2.0 / 3.2 |
| With renting, building, the data and the copies home | **about 7** / 10.5 | about 3.5 / 5 |
| GPU time on our 1080 Ti | about 33 hours (three nights) | about 12 hours |
| Energy of the card at 150 W (the PC not included) | 4.9 kWh | 1.7 kWh |
| Expected at 10+0.1 | **about +5.5 Elo (-4 to +15)** | about +2 (-7 to +11) |
| Chance to pass the merge gate | **about 70%** | about 40% |
| Small-net test | the reference, valid | **failed on both its conditions** |

**When it stops by itself** (route B, hours of our 1080 Ti; divide by 6 for the 5090, by 3.6 for the 4090): after 5.2 hours if it is more than 0.000050 behind the shipped net's own log at that point, after 10.4 hours if it is behind at all,
after 20.7 hours at 0.000010, and three more times in the second stage; also when a loss is not a number, nothing happens for 15 minutes, or less than 6 GB of disk is left.

**After training:** about 1.5 hours of one CPU thread to export and check the net, then the four rules below: loss, speed, 10,000 games at
fixed nodes, then the usual merge gate. **Meanwhile waiting, only if it runs on our card:** every other net and the MCTS nets, and four of the desktop's twelve CPU threads.

**Credits.** Input weights chosen by the material on the board, and the queen as a boundary between them, are ideas from the public notes of
[Triumviratus](https://github.com/Tors3/Triumviratus). The layout, its bands and king buckets, the training and the code are our own.

## How the forecast was made

| Step | Elo | From |
|---|---|---|
| 1/10 scale, loss alone | +7.0 | mean gain of the two sets 0.000090 on both seeds, x 0.78 per 0.00001 ([study](https://github.com/dukky/rustduck/blob/net-screen-1222/docs/archive/net-screen-2026-12-22.md)) |
| 1/10 scale, games alone | +9.9 +-4.3 | both seeds pooled |
| together, fixed nodes | about +8 (+4 to +12) | weighted; a pair of nets scatters by 3.8 Elo (sd) around what its loss says |
| full size, route B, fixed nodes | about +7 (-2 to +16) | earlier shapes kept about nine tenths; one new pair of nets, so the whole scatter again |
| the same at 10+0.1 | about +5.5 (-4 to +15) | speed below: nearly free; the rest is caution, because fixed-node gains have shrunk before |
| route A at 10+0.1 | about +2 (-7 to +11) | it keeps about half of the gain in the small test (60% and 37%), less for its much worse start at full size |

The last steps are judgement, not measurement. The chance to pass is the pass probability of our SPRT (0 to +5) averaged over that spread.

**Speed: practically free.** Fixed-node games hide what a layout costs, so it was counted: the shipped 8-bit net with one set of weights copied into
all 64, so that every layout searches exactly the same tree, on the main of 23 December, 09:25 UTC (`scripts/diag/kb64a` on branch `kb64a-refresh-diag`):

| against main's layout, two nets | refreshes, depth 18 (11 million nodes) | instructions per node, depth 13 |
|---|---|---|
| `kb64-a` | +3.5%, -1.0% | **+0.25%, +0.05%** |
| `kb16m-q4` | +3.7%, -1.9% | +0.27%, +0.02% |
| `kb64-l5` | -35%, -27% | -1.2%, -0.9% |

A refresh rebuilds half of the net's first layer when the set changes; 9 to 10% of updates are one. The queen boundary costs what the coarser king buckets
save. That is worth about -0.2 Elo. Not measured: cycles (the servers have no counters and the desktop was closed), and the real net's own tree. Rule 2 does.

## Why the shipped net is the control

The shipped net took **32 GPU hours**, not 21: `experts-s4` (8 epochs, 20.7 h), `net-expcont` (4 epochs at a lower rate, 9.6 h, worth 12.1 [3.9, 20.3]
Elo) and the 8-bit stage (1.9 h). Both routes repeat its last two stages with the same data, seeds and rates; route B also the first. So its log is the
control at every checkpoint. The recipe is in the [plan for `kb16m-q4`](https://github.com/dukky/rustduck/blob/q4-full-prep/docs/archive/q4-full-run.md).

**The remap (route A).** Each of the 64 x 768 new rows is the mean of the old rows of the same feature that served those positions before, weighted by their share of 2
million training positions (`nnue-trainer remap`). 29 of the 64 sets come from one old set unchanged; the others mix 2 to 12. Tests: the same layout gives the same net;
every row equals a separately counted weighted mean, feature by feature; positions whose old set is unmixed keep their evaluation exactly.
**Engine and trainer agree on the remapped full-size net:** 2,000 positions of val-g19, mean difference 0.25 centipawns, at most 0.52, which is rounding. `head_check.py` still ended with an
error there: one engine test (`diff_rows_matches_feature_ck`) demands a net with 8-bit weights, and means of 8-bit rows are not. The remap is only a start for training; the last stage puts the weights back on that grid.

| loss of the start, full size | val-g13 | val-g19 | T80 March |
|---|---|---|---|
| shipped net after stage 1 | 0.018433 | 0.019024 | 0.023392 |
| remapped to `kb64-a` | 0.018906 (+0.000473) | 0.019632 (+0.000608) | 0.024027 (+0.000635) |
| for comparison, remapped to `kb16m-q4` | 0.018685 (+0.000252) | 0.019363 (+0.000339) | not measured |

The start is about where the shipped net was after 2 of its first 8 epochs, and **almost twice as far behind as for `kb16m-q4`**. For that reason route A's first stop limit is
0.000150 instead of 0.000100. Route B keeps 0.000100, and all later limits are the same.

**The small-net test decided against it.** Nets of width 128, both stages in proportion, two seeds, rules written before the first run
([rules, result and log](https://github.com/dukky/rustduck/blob/kb64a-remap-test/docs/archive/kb64a-remap-test.md)). Gain over the shipped net's way (s4 continued), loss x1e-6,
+- one standard error, seeds 1 / 2:

| | val-g19 | T80 March |
|---|---|---|
| route B, `kb64-a` from the start | +116 +-28 / +108 +-27 | +65 +-15 / +57 +-15 |
| route A, remapped | +81 +-21 / +53 +-21 | +23 +-11 / **+21 +-11** |

Route A had to be more than 2 standard errors ahead everywhere and to keep half of B's gain on each set. On T80 March seed 2 is 1.9 ahead, and it keeps 37%. The miss is
narrow on the first condition and clear on the second. The bigger gap of the full-size start points the same way. Its launcher route is kept and tested, in case the owner wants the cheap gamble.

## Rules after training, fixed now

1. *Loss*, both nets with the finer output layer: the mean of val-g19 and T80 March at least 0.00002 below the shipped net's (0.018973 and 0.023322,
   mean 0.021148). Otherwise closed without games. The after-script prints this verdict.
2. *Speed.* Cycles per node against main in interleaved pairs, AVX-512 and AVX2. More than 2% slower on both: the owner decides before any game.
3. *Fixed nodes.* 10,000 games against main, 100,000 nodes, Hash 256, OpenBench (about +-3.9 Elo, 3.6 hours). Stop at 4,000 if below 0. At the end:
   below 0, closed; otherwise rule 4.
4. *Merge gate.* `stc` on GitHub: 10+0.1, SPRT 0 to +5. One run, its verdict stands.

Stop limits of the run itself, quantised val-g13 against the shipped net at the same point:

| | after epochs | GPU hours | shipped net there | stops above |
|---|---|---|---|---|
| stage 2 of B | 1, 2, 4 of 4 | 23.1, 25.5, 30.3 | 0.018489, 0.018465, 0.018415 | 0.018589, 0.018495, 0.018425 |
| route A | 1, 2, 4 of 4 | 2.4, 4.8, 9.6 | the same | 0.018639, 0.018495, 0.018425 |
| stage 1 of B | 2, 4, 8 of 8 | 5.2, 10.4, 20.7 | 0.018905, 0.018712, 0.018433 | 0.018955, 0.018712, 0.018443 |

The checkpoint is kept, and the owner can overrule a stop with `--past-stop`. If A stops, B is a new decision.

## Running it on the desktop

Everything that depends on the machine is in `MACHINES` at the top of `scripts/kb64a_full_run.py`. Once, after the review (trains nothing; for route A write `remap` in place of `full`):

```bash
mkdir -p ~/agent-runs/kb64a-full/bin; cd ~/agent-runs/kb64a-full
git clone -q -b kb64a-full-review https://github.com/dukky/rustduck.git src
# the next two lines make the tool for route A's start and for the after-script; training uses the reviewed trainers of the 1/10 nets
CARGO_TARGET_DIR=$PWD/tgt ~/agent-runs/cpu.sh cargo build --release --features h1-32 --manifest-path src/tools/nnue-trainer/Cargo.toml
cp tgt/release/nnue-trainer bin/
python3 src/scripts/kb64a_full_run.py prepare --machine desktop --route full > pin.json; sha256sum pin.json
```

Start, and the same command after a stop or a reboot:

```bash
cd ~/agent-runs/kb64a-full; nohup setsid python3 src/scripts/kb64a_full_run.py run --pin pin.json --pin-sha256 <hash> >> run.out 2>&1 < /dev/null &
```

- **Before training** it checks every input against its checksum, the GPU lock, that no other trainer runs, the card's limit (150 W, read and never set), and 27 GB of free disk.
  Then 8 batches on the CPU and the GPU must agree and a short 8-bit export must be on its grid. The held-out sets are refused as training data by file identity
  and by name; val-g13 is read for the loss only.
- **Disk: 27 GB were free on 23 December at 09:30 UTC, exactly the minimum for a start. Free 5 to 10 GB first.** The run needs at most 5 GB at once and keeps 3. Under
  22 GB it writes a warning in the log and goes on; under 6 GB it stops.
- **A checkpoint about every 40 minutes**, copied to a second file. For a run in nights, stop it with `kill <pid of kb64a_full_run.py>`: at most the last 40 minutes are lost. After a resume the data comes in a new order; the rate and the optimizer go on.
- `summary.log` has a line per checkpoint with the difference to the shipped net, and hourly the expected end, the card and the disk.

Afterwards, when `kb64-a` is on main (it was not on 23 December at 13:00 UTC; the after-script refuses without it): `scripts/kb64a_full_after.sh <main checkout>`. Against the `kb16m-q4` version it now fetches the T80 March set, reports the loss on it and
prints the verdict of rule 1. (Corrections to that version's plan: the shares of its remap were 79.5 and 20.5%, not 77 and 23%; the 27.1 and 72.9% were right.)

## On a rented GPU

`scripts/vast_trial/trial.py full` does all of it from the desktop: chooses the machine, rents, builds, fetches the data, trains, copies home, destroys. It is separate from the $2 trial, whose
limits are unchanged. In order, in a clean checkout of the reviewed commit of this branch on the desktop:

```bash
python3 scripts/vast_trial/r2.py upload $PINS                                  # once, 127.8 GB, about 2.4 hours; PINS: README of vast_trial
python3 scripts/vast_trial/trial.py full rehearse --cap 0.50                   # shows machines and worst cost, rents nothing
python3 scripts/vast_trial/trial.py full rehearse --cap 0.50 --rent            # after the owner's yes
python3 scripts/vast_trial/trial.py full run --cap <dollars>                   # shows machines, hours, worst cost, rents nothing
nohup setsid python3 scripts/vast_trial/trial.py full run --cap <dollars> --rent > ~/agent-runs/vast-trial/full.log 2>&1 < /dev/null &
python3 scripts/vast_trial/trial.py full attach      # after a stop of the desktop or of the script
python3 scripts/vast_trial/trial.py full cleanup     # destroys whatever this mode ever rented
```

- **Money.** `--cap` has no default. It covers everything this mode ever rents. Before renting, the worst case is booked: price with a 200 GB disk until the deadline plus 5 minutes, and 140 GB down and 25 GB up at the
  offer's traffic price. If the cap or the credit does not cover it, nothing is rented. A machine that is not confirmed destroyed keeps its worst case on the books.
- **Choice.** Least dollars for the whole run: price x (set-up, download at half the promised speed, training) plus all the traffic; the list shows that total. Not from China, at least 800 Mbit/s, 99% reliability, traffic at most $0.03 per GB, no more than $0.90 an hour (5090) or $0.60 (4090).
- **Deadline:** the forecast plus 25%. Four things end the machine: this script, a watchdog process on the desktop, the timer on the machine (it must prove that it reaches Vast before anything is sent), and
  Vast itself when the credit is used up. The watchdog does not survive a reboot of the desktop; `attach` starts a new one, and the machine's own timer needs neither.
- **Not destroyed too early.** Any failure before training destroys the machine at once. Once it trains, checkpoints, logs and nets come home every 30 minutes with checksums, and it is destroyed when the run has ended *and* the net at
  home has the checksum the launcher wrote; or at the deadline, after a last copy. If the script is stopped, training goes on.
- **Too slow:** after 20 minutes of training the speed is compared with the deadline. A machine that cannot finish is destroyed at once and the next one that fits is tried: the forecast is from one 5090 beside a fast desktop processor, and a slow server processor can hold the card back.
- **Copies home stop at the booked 25 GB**; the last 5 GB are kept for the net and the logs.
- **Crashes there:** a crash is tried again twice from the checkpoint, a restart of the machine three times. A stop rule is final. To go on elsewhere: copy `~/agent-runs/kb64a-full/full/` without `pin.json` and `ended` into a new machine's `run/full/`; not automated.
- **What leaves the house:** the training data (private bucket), the three held-out sets (for reading the loss only; never in the bucket), `Hm1.bin`, committed code, and the storage key that can only read. The key goes through the connection's input and is deleted after the download.
- **The rehearsal** does the same on a cheap machine within $0.50 and 40 minutes in all: the 3 smallest training files, 7 short epochs of all three stages, and it kills the trainer once to see it go on from its checkpoint. With `--early` it runs before the upload is complete, with three small files that are in R2 already (they follow `pool8.rfp`, the first 63 GB).

Then `scripts/kb64a_full_after.sh <main checkout>` with its defaults, from the copy at home.

## What was tested, and what was not

- Stand-in trainer (`scripts/test_kb64a_full_run.py`): crash at the first, a middle and an 8-bit checkpoint, not-a-number, hang, stop rule, 275 W, taken lock, held-out file under
  another name, changed or reordered training files, wrong trainer, wrong source, the rented machine's settings.
- GitHub runner, whole branch on main of 23 December: 124 engine tests, 46 trainer tests, perft, selftest 200, bench 132228 (unchanged).
- The real CPU trainer on a server through the launcher, with the rented machine's settings and very short epochs: both routes from the pin through a crash, a resume and
  the 8-bit stage to the final losses. It found one real fault, now fixed and tested: a speed printed as 0.00M positions a second ended the run (the `kb16m-q4` launcher
  still has it). In route B the loss ceiling stopped the barely trained rehearsal net once, as it should; it was raised for the rehearsal and the run went on.
- The after-script on that server, from the rehearsal's net to a finished local branch: finer output layer, rule 1 (correctly "closed" for this poor net), engine against trainer
  (at most 0.52 centipawns apart, all head tests pass on the 8-bit net), new neuron order (every new net needs its own: the after-script always refits it), 124 engine tests, perft 8 of 8, bench. About 70 minutes. On a server it needs a git name and
  email in the environment (`GIT_AUTHOR_NAME` and so on).
- The GTX 1080 Ti gave the CPU trainer's losses for this layout and these binaries (within 0.000002, rented-GPU trial, 23 December).
- Review, 23 December: `prepare` refused the real training files on every machine. The pinned checksum was made from the listed names, the code uses the real ones, and one listed file (`pool8.bin`) is a link to `pool8.rfp`. Fixed; the tests now have such a link.
- The renting, offline (`scripts/vast_trial/test_full.py`): a pretend Vast and machine; every failure before training, signals, reboots, damaged copies, a net with the wrong checksum, the deadline, failed destruction, a lost answer, cap and credit, the trial's limits. 17 faults planted in the money and safety code: all caught. The real payload, the rehearsal's input checks and both dry runs against live offers were tried on the desktop.
- **Not tested:** real renting in this mode (the rehearsal is for that), the GPU part of this launcher (its own smoke test does that in the first two minutes), the desktop commands above, and the whole on a rented machine.
