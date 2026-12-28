# The full-size net with relation inputs: runbook

27 December 2026. Recipe, data, seeds and rates of the net of 24 December (`both`: layout `kb64-a`, 16-wide first layer, no linear output; `docs/kb64a-split-run.md`), plus
relation inputs into 256 or 512 columns, kept within a byte: shapes `rel256` and `rel512`. A rented RTX 5090 trains as far as the money on the account goes, $2.41 with
traffic; the desktop's GTX 1080 Ti goes on from the last checkpoint that came home. There is no top-up and no other mode.

Stages: main 68.3, cont 34.2, qat 6.4 billion positions.

## Commands (on the desktop, clean checkout of this branch in `~/agent-runs/rel-full/src`)

```bash
cd ~/agent-runs/rel-full/src; F="python3 -u scripts/vast_trial/trial.py full"
$F split --shape rel256 --cap 2.41                       # offers, bids, worst cost, positions; rents nothing
nohup setsid $F split --shape rel256 --cap 2.41 --machine ID --machines 1 --rent > ~/agent-runs/vast-trial/rel.log 2>&1 < /dev/null &      # only on the owner's word
nohup setsid $F attach >> ~/agent-runs/vast-trial/rel.log 2>&1 < /dev/null &        # the script or the desktop stopped
$F end                                                   # newest checkpoint home, machine destroyed

# After "machine destroyed": the rest of main, cont and qat on the 1080 Ti, in one turn. The same line goes on after a stop.
cd ~/agent-runs/rel-full; nohup setsid ~/agent-runs/gpu-search/turn.sh rel-full now bash src/scripts/kb64a_split_home.sh rel256 > home.out 2>&1 < /dev/null &
```

Everything at home without a rented machine: the desktop part alone, from the start (`adopt` is skipped because the pin is there already):

```bash
S=rel256; D=~/agent-runs/kb64a-$S; mkdir -p $D; cd ~/agent-runs/rel-full/src/scripts
python3 kb64a_full_run.py prepare --machine desktop --route full --shape $S > $D/pin.part && mv $D/pin.part $D/pin.json      # then the turn.sh line above
```

Logs: `~/agent-runs/kb64a-SHAPE/run.out`, `full/summary.log`; at the end `full/done.json` with the checksums of net and rows.

## What differs from an unbroken run

- Weights, optimizer state, learning rate and position count go on exactly. The learning rate depends on the position count, so the schedule is that of one run.
- The order of the data is another one after every resume: the trainer mixes the position count into the seed and starts a new random order over all files. Some positions come once more, some once less.
- What was trained after the last checkpoint is repeated: at most one trainer epoch (2.1 billion positions) and the time of the last copy.
- The kernels give the same bits on both cards (checked for nets without relations, 23 December), so nothing else differs. It is not the same net bit for bit, but the same schedule.

## Files

`NET.bin` as before; beside it `NET.bin.rel`: 75,040 rows of 256 or 512 little-endian i16, within +-127, no header, the trainer's order of rows and columns. Both come home with every net
and stand in the receipts with their checksums; a net without its rows stops the run. `scripts/net_pack.py` (engine branch) makes the engine's files of them.

## Guards

- `REL_CAP` $2.41, own ledger (`ledger-rel.json`); usable is what is left of it and of the account, minus $0.06. The deadline is where that ends in the worst case, all traffic and five minutes included.
- A checkpoint (1.15 or 1.38 GB) comes home every 30 minutes and once more 5 to 15 minutes before the deadline; script, watchdog, the machine's own timer and Vast's credit limit each end the machine.
- Machines with fewer than 16 processor threads are left out: a batch needs about 17 ms of one fast thread, a 5090 wants one every 3.5 to 5 ms.
- The smoke test compares eight batches on processor and card on each machine before it trains.

## Tests

Offline: `scripts/test_kb64a_full_run.py`, `scripts/vast_trial/test_full.py`. `rel_rehearsal.sh SHAPE BOX [cpu]` plays the whole run on the desktop: warm start, pin, smoke test, a killed trainer,
the money's end inside main, the copy home, take-over, the rest of main, cont, qat, final losses. `rel_card.sh`: the same with the card, after byte and speed tests of the relation kernels.

28 December, on the GTX 1080 Ti (`rel_card.sh`, 9.4 minutes): relations off gives the control trainer's bytes; the rehearsal of `rel512` passed. `NNUE_CUDA_REL=f,a` (columns in tiles;
only the batch's rows stepped, the others replayed when next needed) gives the plain kernels' bytes after 400 batches at both widths, also with every row replayed every 8 steps.
Time a batch: 512 columns 26.0 to 23.8 ms, 256 columns 21.2 to 20.3 ms. Tried and dropped, same bytes but slower: row gradients in two or four passes over the batch (27.0 and 28.3 ms).
