# A $2 trial of rented GPUs for net training

23 December 2026. Prepared and tested offline; **nothing has been rented yet**. Vast's rules and prices below are from its public
documentation on that day ([billing](https://docs.vast.ai/guides/reference/billing.md),
[API keys](https://docs.vast.ai/guides/reference/api-keys.md), [API](https://docs.vast.ai/api-reference/instances/create-instance.md)).

The trial rents one RTX 4090 and then, if the limit allows, one RTX 5090, for about 25 minutes each, and answers:

1. Does our trainer build and run there, with the same results as at home?
2. How many positions per second at full size (H1536, `kb16m-q4` and `kb64-a`), and what limits it: GPU, CPU or data reading?
3. So how many hours and dollars for the 12-hour and the 32-hour route ([plan](https://github.com/dukky/rustduck/blob/q4-full-prep/docs/archive/q4-full-run.md))?
4. Does a stopped machine go on from its checkpoint?

## The owner's steps (about 10 minutes)

1. Make an account at vast.ai, confirm the email address, switch on two-factor login (Settings).
2. Billing: "Add Credits", **$5** once (the smallest amount). Leave **autobilling off**.
3. Vast has no spending limit setting that we could find. The $5 is the limit, with one gap: **if a card stays saved, Vast charges it when the
   credit falls below zero**. So remove the saved card after paying, if the page lets you.
4. Keys page, "API Keys", "+New": name `trial`; permissions only for instances (read and write), user (read) and "misc" (search). Not billing.
   The key is shown once.
5. On the desktop, in the Ubuntu window, run this, paste the key, press Enter, then Ctrl-D:
   `mkdir -p ~/.config/rustduck; (umask 077; cat > ~/.config/rustduck/vast-key)`

No SSH key is needed: the script makes one for each run. Afterwards the key can be deleted on the same page.

## Running it (on the desktop)

```bash
cd ~/agent-runs/vast-trial/repo
python3 scripts/vast_trial/trial.py run          # rents nothing: shows the offers, the files and the worst cost
python3 scripts/vast_trial/trial.py run --rent   # the trial
python3 scripts/vast_trial/trial.py cleanup      # any time: destroys everything this script ever rented
```

The report is printed at the end and kept with all logs in `~/agent-runs/vast-trial/results/`. Exit code 3 means a machine is not
confirmed destroyed: look at https://cloud.vast.ai/instances/ at once.

Before it, once, while the GPU at home is free (about 3 minutes): `trial.py reference` runs the check on the 1080 Ti. Without it the
rented GPU is compared with our CPU trainer only (`reference-CPU-trainer.json`), which is the check the real runs use.

`prepare.py` builds the upload folder; it is done already and only needs repeating after a change to the trainers.

## Money and safety

- **Limit $2 for all runs together**, kept in `ledger.json`. Before renting, the worst case (highest hourly price, full time plus 5 minutes, all
  traffic) is booked; if it does not fit, nothing is rented. After the machine is gone the real time replaces it.
- Price caps with disk: $0.60/h for a 4090 and 50 minutes, $0.90/h for a 5090 and 40 minutes. Together at most about $1.45.
- Only verified on-demand machines with one GPU, 8 CPU threads, 24 GB memory, 98% reliability and traffic at $0.03/GB or less.
- **A machine is destroyed by four independent things:** the script, when it ends for any reason (error, Ctrl-C, timeout); a watchdog process on the
  desktop; a timer on the machine, which must prove that it can reach Vast before any work starts; and Vast, when the credit is gone. The trial
  lets the timer do the final destruction once, to see that it works.
- The one gap: while the machine is stopped for question 4, its own timer is not running. If the desktop died in those minutes, a stopped machine
  would cost its disk only (about a cent an hour) until the $5 is gone or `cleanup` is run.

## What leaves the house

| File | Size | What |
|---|---|---|
| `sample.rfp` | 151 MB | 25 million training positions: the same share of every source of the real nets (own self-play and Lc0 test80) |
| `check.bin` | 2 MB | 65,536 other positions from the same sources, for comparing losses |
| `init.bin` | 3 MB | the small net of our own that full-size training starts from |
| `src.tar` | 0.6 MB | the two trainers, the licence and `remote.sh`, all public already |
| `NOTICE.txt` | | the Open Database License notice for the Lc0 part |

The script refuses to run if the folder holds anything else. No held-out set is sent, no key, no name, no log. The machine's
owner could read these files; there is nothing secret in them.

**Why 25 million positions are enough for a speed figure.** The GPU's work per batch depends on the kind of positions, not on how
many different ones there are, and the sample has the mix of the full data. The shuffle buffer is as big as in a real run
(67 million positions, 2 GB) and is filled by reading the sample several times. What a small sample cannot show is the disk, because it stays in memory. So the
disk is measured on its own and compared with what the full data needs (about 27 bytes per position trained: 6 bytes each, and every
chunk is read four times).

## The check

The trainer runs 8 and 64 batches from `init.bin` for both layouts. Its losses must match those of our CPU trainer, and of the 1080 Ti if
`reference` was run. Allowed differences, in millionths (start loss, the same quantised, training, held-out, the same quantised):

- 8 batches: 1, 1, 100, 30, 30. These are the limits the real runs use; on the desktop the CPU and the GPU differed by 0, 0, 0, 2, 1.
- 64 batches: 1, 1, 100, 60, 60. @@TOL@@

Byte-identical nets are reported too. They are a bonus, not required: another GPU's compiler may order some sums differently.

For question 4: the checkpoint must be the same file after the stop, the start loss after resuming must equal the last loss before it (to one
millionth), and the end must be within 200 millionths of a run without the stop (the data order changes at a resume, as at home).

## Forecast

Hours = positions of each stage / measured speed. The interval adds 10% for what the trial cannot see: another machine of the same kind,
heat after hours, the end of epochs. That 10% is a judgement. Dollars use the cheapest, middle and dearest suitable offer of the moment.

## What a full run would add

- **A Cloudflare R2 account** (needs a card) with one bucket, and a second key that may only read that bucket for the rented machine.
- **Uploading the 128 GB once:** 14.2 hours at 20 Mbit/s, 5.7 at 50, 2.8 at 100 (upload speed, line fully used).
- **Storage:** 10 GB are free, the other 118 cost **$1.77 a month**, and $2.18 after Cloudflare's price rise on 1 January 2027 (15 March for
  accounts whose subscription starts before it). Downloads are free at Cloudflare; the rented machine's own traffic can cost: 128 GB at $0.01 is $1.28.
  ([prices](https://developers.cloudflare.com/r2/pricing/))
- A disk of about 200 GB on the machine, and checkpoints copied home every 30 to 40 minutes.
- The launcher of the full run (`q4_full_run.py`) expects our desktop's paths and its 150 W limit, so it needs a version for rented machines.

## Tests

`python3 scripts/vast_trial/test_trial.py`: a pretend Vast and a pretend machine; failures and hangs in each step, signals, lost
answers, a machine that never starts or does not come back, destroy requests that fail, the spending limit, the dry run. @@REHEARSAL@@
