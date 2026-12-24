# The second half of the 24 December net again, with the new data mix (prepared 24 Dec 2026, not started)

**Question:** does the material mix of `docs/net-mix-1224.md` help at full size, without paying for a net from scratch?

## Conditions and rules, fixed before the start

- **Starts only if** `mix-s1` and `mix-s2` pooled (about 8,000 games at 100k nodes) are at +3 Elo or better, **and the owner says yes** (asked on 24 Dec, no answer yet).
- **Arm:** from the end of the shipped run's main stage (`kb64a-both/full/main.e32.bin`, 68.3B positions, sha256 8e63cdb7...), the stages cont (34.2B) and qat (6.4B) with the
  shipped run's flags, seeds and rates, plus `--npm-skip 30:0.407,54:0,63:0.634`.
- **Comparison:** the shipped net (896a4da1), which has the same main stage and the old mix.
- **No loss gate.** Losses per band are reported. The run stops by itself only if the val-g13 loss is broken or 0.0004 above the shipped run's at half of cont.
- **Games:** 8,000 at 10+0.1, fixed length, against the net of 896a4da1 in the same engine build: only the net differs. Always that comparison, also if main has moved
  on by then, because only it isolates the mix.
- **Merge rule** (coordinator, 24 Dec, before the start): point estimate at +3 Elo or better = the usual GitHub gate for nets, and that gate alone decides the merge. Below +3 = closed.
- **What it can tell:** only what the mix does in the last 37% of the training. A net trained with it from the start may gain more or less.

## What was settled

- **The start is exact.** The shipped run began its second stage with `--init main.e32.bin`: only the 16-bit weights, with a fresh optimiser. So this run starts from the same state. Both
  later stages of the shipped run went through without a stop. With the option off the trainer must write the same net as the 24 December build; the go script checks that on
  the card (200 batches). That a GTX 1080 Ti and a 5090 write the same net was shown in the rented trial of 23 December; it was not repeated for this stage.
- **Reads of the pool (21.2B positions):** the shipped second half read 46.1B, 2.2 times the pool; with the option 74.1B, 3.5 times. With the main stage: 5.8 times against 7.2.
  Positions at 30-53 are all kept, so they repeat more often than before; the others less.
- **Stop and resume:** a checkpoint every 2.1B positions, about 40 minutes. A stop loses at most that. After a resume the weights, optimiser and rate go on exactly, but the data
  comes in a new random order, as in every earlier resume.
- **Lending the card:** `touch ~/agent-runs/kb64a-mix/PAUSE`; the card is free at the next checkpoint. Deleting the file lets the run go on by itself.
- **Time:** about 11 to 13 hours, not measured. Known rates on this card: 0.96M a second for the same shape in the 1/10 main stage, 0.89M for the wider arms with the option. The go script
  measures it first (3 minutes) and writes the forecast to `run.out`.
- **Disk:** at most about 4 GB more on `/` (checkpoint, its safe copy and a copy in the making 2.7 GB, nets and weights up to 1.5 GB). The launcher wants 25 GB free to start a stage;
  `/` had 26 GB on 24 Dec. If it is short at the start, tell the coordinator the file names: `~/agent-runs/kb64a-both/full/main.safe.ckpt`
  (0.9 GB) and `~/agent-runs/kb64a-both/full/cont.safe.ckpt` (0.9 GB) belong to a finished run. They stay where they are for now.

## Commands

On the desktop, in `~/agent-runs/kb64a-mix/src` (this branch, `net-mix-second-half`):

```bash
nohup setsid scripts/kb64a_second_half.sh --owner-ok > /dev/null 2>&1 < /dev/null &     # start, or go on after a reboot
tail ~/agent-runs/kb64a-mix/run.out ~/agent-runs/kb64a-mix/second/summary.log
```

Then, on the laptop, the net's branch (about 1 h of one thread; not tried with these settings):

```bash
SHAPE=both ROUTE=second RUN_DIR='~/agent-runs/kb64a-mix' W=~/rustduck-data/kb64a-mix NAME=kb64a-mix scripts/kb64a_full_after.sh <main checkout>
```
