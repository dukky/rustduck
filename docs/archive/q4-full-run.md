# A full-size net with queen routing (`kb16m-q4`): plan for the owner's decision

22 December 2026. Nothing has been started. @STATUS@

## The short version

@SHORT@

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

@ROUTES@

## Running it

`scripts/q4_full_run.py`, on the desktop in `~/agent-runs/q4-full`. After the review, once:

```bash
cd ~/agent-runs/q4-full     # with the reviewed q4_full_run.py in it
python3 q4_full_run.py prepare --route @ROUTE@ > pin.json; sha256sum pin.json    # checks every input, trains nothing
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
It needs the engine side of the layout on main (`layouts-main`, 70b0f337, in review). @REHEARSAL@

**Rules, fixed now:**

1. *Loss.* val-g19 with the finer output layer at most 0.018973 (the shipped net), or T80 March below 0.023322. If neither: no games, closed.
2. *Speed.* Cycles per node against main in interleaved pairs on AVX-512 and AVX2. More than 2% slower on both: the owner decides before any game.
3. *Fixed nodes.* 6,000 games against main, 100,000 nodes, Hash 256, OpenBench (about +-5 Elo). Upper bound below 0, or a score below 0: closed.
   0 to +3: 6,000 more, once, and the pooled score must reach +3. From +3: rule 4.
4. *Merge gate.* `stc`: 10+0.1, SPRT 0 to +5 on GitHub, as for `experts-s4`, because the layout can change the speed. One run, its verdict stands.

## Cost, gain and what waits

@COST@
