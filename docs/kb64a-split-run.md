# A full-size net from one rented card and our own: runbook

24 December 2026. The recipe is that of 23 December (`docs/archive/kb64a-full-run.md`): layout `kb64-a`, the same data, order, seeds, rates and stages. Only the head
changes. A rented card trains as far as the money goes (`--cap`, $5.60 at most since the owner's top-up); the desktop's GTX 1080 Ti goes on from the last checkpoint that came home.

| Shape | `--head` | first layer | net |
|---|---|---|---|
| `skip` | pairwise-skip | 32 | 151,851,552 bytes |
| `h16` | pairwise | 16 | 151,449,888 |
| `both` | pairwise-skip | 16 | 151,449,888 |

Stages: main 68.3, cont 34.2, qat 6.4 billion positions, 108.9 in all.

## Commands (on the desktop, in a clean checkout under `~/agent-runs/kb64a-split` of this branch)

```bash
F="python3 -u scripts/vast_trial/trial.py full"
$F split --shape skip --cap 2.70                        # dry run: offers, bids, worst cost, positions; rents nothing
$F split --shape skip --cap 2.70 --machine ID           # dry run for one machine
nohup setsid $F split --shape skip --cap 2.70 --machine ID --machines 1 --rent > ~/agent-runs/vast-trial/split.log 2>&1 < /dev/null &
$F shape both                                           # another shape on the same machine, at any time
nohup setsid $F attach >> ~/agent-runs/vast-trial/split.log 2>&1 < /dev/null &        # the script or the desktop stopped
$F cleanup                                              # destroys everything this tool ever rented
```

- `--shape later`: rent, build and download first; name the shape with `$F shape NAME`. Without a name within 40 minutes the machine is destroyed.
- A shape whose warm start is still being trained may be named: the machine waits for it after the download, 40 minutes at most.
- `--stages main` ends after the first stage. The default goes on as far as the money lasts.
- `--machines 1`: a lost or refused machine is not replaced. Without it up to five orders follow one another, within the same cap.
- A lost run goes on with `split ... --go-on --rent` on another machine, from the checkpoint at home.
- `--arm`: first the 1/10-scale net with both changes (seed 1, about 25 minutes, about $0.24); it lands in `~/agent-runs/kb64a-split/arm-both-s1/`.
- `--on-demand`: machines nobody can take away; about half the positions for the money.

**To another machine** (24 December, from a bid to on demand). Look at the dry run first; once the old machine is gone there is no way back:

```bash
kill -INT <pid of "trial.py full split">               # wait for LEFT RUNNING in the log
$F end                                                  # newest checkpoint home if it runs now, then destroys it and books the real cost
nohup setsid $F split --shape both --go-on --on-demand --cap 5.60 --machine ID --machines 1 --rent > ~/agent-runs/vast-trial/split2.log 2>&1 < /dev/null &
```

**More time after a top-up**, while it trains (from a checkout with `extend`; the machine's own code does not matter):

```bash
$F extend --cap 3.65                                    # shows the new deadline and cost; changes nothing
kill -INT <pid of "trial.py full split">                # the script leaves; the machine trains on, all old timers stay
nohup setsid $F extend --cap 3.65 --go >> ~/agent-runs/vast-trial/split.log 2>&1 < /dev/null &        # moves the four times and goes on watching
```

It books the new worst case, starts a second timer on the machine and stops the first only when the second runs and reaches Vast, then the same for the watchdog, then the script's own
deadline. If a step fails the old, earlier times stay and `attach` goes on. The cap can be $4 at most, and the real credit must cover the rest of the run.

**The desktop's half**, after the log says that the machine is destroyed:

```bash
nohup setsid scripts/kb64a_split_home.sh skip > /dev/null 2>&1 < /dev/null &      # log: ~/agent-runs/kb64a-skip/run.out and full/summary.log
```

It checks what came home, waits for `nets-gpu.lock` and other GPU trainers, tests 8 batches on the CPU and the GPU, and trains to the end. The same command goes on after a
stop. It refuses a card limit above 150 W and a start with less than 25 GB free. Do not change the checkout meanwhile: its launcher is part of the checked inputs.

## Money

- The cap covers everything this mode rents (`ledger-split.json`), $5.60 at most. Usable is the smaller of what is left of it and the real credit minus $0.06, asked before each order.
- The deadline is where that money ends, worst case: the hourly price with 170 GB of disk, 140 GB down and 26 GB up. 128 GB of that are the training data, so it is a real cost and not a reserve.
- **We bid; Vast's pages do not say plainly what is charged.** The tool expects our own bid plus the disk, compares it with the price Vast reports for the machine, and destroys the machine if that is more than 2% dearer.
- The bid is the highest between 1.1 and 2 times the minimum that still pays for everything asked, or else costs at most 5% of the positions.
- Outbid, or displaced by an on-demand customer: the machine is stopped and only its disk is charged (170 GB at $0.20 a month per GB: $0.05 an hour). The tool waits 25 minutes, then destroys it. A machine
  that nobody can reach is treated the same.
- A checkpoint arises every 7 to 8 minutes on a 5090 and comes home every 20, and once more 5 to 15 minutes before the deadline. So at most about 30 minutes of training are lost.
- Four things end the machine: this script, a watchdog on the desktop, a timer on the machine, and Vast when the credit is gone. While a machine is stopped its own timer does not run.

## Forecast

Hours on the rented card = 0.25 set-up + data (0.3 at 1 Gbit/s) + training + 0.15 for the last copy. Rates with epoch ends, from 23 December: 5090 4.79M/s in main and 5.0M/s later; the
4090's 2.9 and 3.05M/s are scaled from the trial. The whole recipe on a 5090 takes about 6.9 hours, so $2.70 buys it only below about $0.30 an hour with disk and traffic near $0.60.

The desktop, at 0.885M/s in main, about 0.99 in cont and 0.94 in qat (estimates for these shapes; the 16-wide ones were 7% faster at 1/10 scale):

| What came home | left | hours |
|---|---|---|
| nothing after main | cont, qat | about 11.5 |
| 76B (the best offer at 08:00 UTC on 24 December) | 26B of cont, qat | about 9.3 |
| 57B | 11B of main, cont, qat | about 15 |

## What changes at a resume

Weights, optimizer and learning rate go on exactly. The data does not: the trainer mixes the position count into the seed, so it starts a new random order over all sources. Some positions
are seen once more and some once less than without the stop. The same happened at every resume so far. The numbers of threads change neither the order of the data nor the net.

## What can go wrong

- **The machine is taken away early.** Set-up and data are paid again on the next one: about a quarter of the money.
- **Limits.** The stop rules against the shipped net are replaced by wide ones against the net of 23 December (0.0004 to 0.0005): a narrower head may be a little worse, and games decide. The checks for broken losses stay.
- **Stop with a rule (code 3):** the run is copied home and the machine destroyed; `--past-stop` goes on at home.
- **Shape changed during training:** what the first shape reached stays in its own folder and can be finished at home. Each shape can be started once per folder.
- **After the net:** `SHAPE=both scripts/kb64a_full_after.sh <main checkout>`. `skip` and `both` have no linear output, so the plain 8-bit export is embedded and the step that
  refines the linear output is left out. Not yet run from end to end for these shapes.

## The run of 24 December

- `both`, Maryland, bid $0.473, $0.504 an hour with disk, traffic free; trains since 08:48:48 UTC at about 4.8M positions/s with epoch ends; ends at 13:31 UTC. Forecast: about 78 of 108.9 billion positions.
- An Alberta machine before it was stopped by Vast about a minute after it came up. The tool now asks for such a machine again during the set-up.
- Maryland was stopped three times (09:36, 10:22, 10:43 UTC; 3 to 5 minutes each) and given back at 10:55 with 25.6 billion positions at home, for $1.30.
- Croatia, on demand, $0.687 an hour: trains since 11:07:32 UTC at 5.8M positions/s. Order to training took 12 minutes; the data came at 261 MB/s with 8 processes, against 88 MB/s with one.
- The first checkpoint came home at 09:09. On the desktop's CPU trainer it resumes with exactly the loss the rented card had logged (0.019069).

## Tested

Offline with a pretend Vast and machine: 47 + 12 tests. With the real CPU trainer and very short epochs: `skip`, `both` and `h16` from a cut-off main through the copy home, the take-over, the resume and
the 8-bit stage to the final losses. The engine evaluates the plain export of the `both` test net as the trainer does (1,500 positions, at most 0.50 centipawns apart).
**Not tested:** a resume on the GTX 1080 Ti itself, `extend` on a real machine, `--arm`, a change of shape on a real machine, the refined export of `h16`.
