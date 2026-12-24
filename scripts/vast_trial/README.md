# A $2 trial of rented GPUs for net training

23 December 2026. Prepared and tested offline; **nothing has been rented yet**. Vast's rules and prices below are from its public
documentation on that day ([billing](https://docs.vast.ai/guides/reference/billing.md),
[API keys](https://docs.vast.ai/guides/reference/api-keys.md), [API](https://docs.vast.ai/api-reference/instances/create-instance.md)).

The trial rents one RTX 4090 and then, if the limit allows, one RTX 5090, for about 35 to 40 minutes each, and answers:

1. Does our trainer build and run there, with the same results as at home?
2. How many positions per second at full size (H1536, `kb16m-q4` and `kb64-a`), and what limits it: GPU, CPU or data reading?
3. So how many hours and dollars for the 12-hour and the 32-hour route ([plan](https://github.com/dukky/rustduck/blob/q4-full-prep/docs/archive/q4-full-run.md))?
4. Does a stopped machine go on from its checkpoint?
5. How does our trainer's speed compare with Bullet's, the public NNUE trainer, on a modern card?

## The owner's steps (about 10 minutes)

1. Make an account at vast.ai, confirm the email address, switch on two-factor login (Settings).
2. Billing: "Add Credits", **$5** once (the smallest amount). Leave **autobilling off**.
3. Vast has no spending limit setting that we could find. The $5 is the limit, with one gap: **if a card stays saved, Vast charges it when the
   credit falls below zero**. So remove the saved card after paying, if the page lets you.
4. Keys page, "API Keys", "+New": name `trial`; permissions only for instances (read and write), user (read) and "misc" (search). Not billing.
   The key is shown once.
5. On the desktop, in the Ubuntu window, put the key on one line in `~/.config/rustduck/vast.key` (the file is there, private and empty).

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

The rented GPU is compared with our CPU trainer and with our own 1080 Ti (`reference-*.json`, made by `trial.py reference` on 23 December).

`prepare.py` builds the upload folder; it is done already and only needs repeating after a change to the trainers.

The full-size run has its own mode with its own limits: `trial.py full --help` and `docs/archive/kb64a-full-run.md`.
Another shape, split between interruptible machines and our own card: `docs/kb64a-split-run.md`.

## Money and safety

- **Limit $2 for all runs together**, kept in `ledger.json`. Before renting, the worst case (highest hourly price, full time plus 5 minutes, all
  traffic) is booked; if it does not fit, nothing is rented. After the machine is gone the real time replaces it.
- Price caps with disk: $0.60/h for a 4090 and 50 minutes, $0.90/h for a 5090 and 48 minutes. Together at most about $1.68.
- Only verified on-demand machines with one GPU, 12 CPU threads, 24 GB memory, a disk of 500 MB/s, 98% reliability and traffic at $0.03/GB or less.
- **A machine is destroyed by four independent things:** the script, when it ends for any reason (error, Ctrl-C, timeout); a watchdog process on the
  desktop; a timer on the machine, which must prove that it can reach Vast before any work starts; and Vast, when the credit is gone. The trial
  lets the timer do the final destruction once, to see that it works.
- The one gap: while the machine is stopped for question 4, its own timer is not running. If the desktop died in those minutes, a stopped machine
  would cost its disk only (about a cent an hour) until the $5 is gone or `cleanup` is run.

## What leaves the house

| File | Size | What |
|---|---|---|
| `speed.rfp` | 602 MB | 100 million training positions for the speeds: the same share of every source of the real nets (own self-play and Lc0 test80) |
| `sample.rfp` | 151 MB | 25 million more, drawn the same way, for the check, the resume test and the from-memory run |
| `check.bin` | 2 MB | 65,536 other positions from the same sources, for comparing losses |
| `init.bin` | 3 MB | the small net of our own that full-size training starts from |
| `src.tar` | 0.6 MB | the two trainers, the Bullet benchmark program, the licence and `remote.sh`, all public already |
| `NOTICE.txt` | | the Open Database License notice for the Lc0 part |

The script refuses to run if the folder holds anything else. No held-out set is sent, no key, no name, no log. The machine's
owner could read these files; there is nothing secret in them.

**Is that enough to keep a 5090 busy?** The sample is read in a loop, so it never runs out. Each layout trains for 1.5 to 3 minutes after the
buffer is full and 15 more seconds have passed. The 67-million-position shuffle buffer (2 GB) is always filled completely, whatever the size of the
sample, so its cost is the real one. With 25 million positions it would hold each position about three times. That is why the speeds use 100 million:
more than the buffer, and more bytes than most servers' caches. The chunks come from all 116 sources in the real proportions, so unpacking
and the features touched match the real mix (6.0 bytes per position in both).

**Checked on our GTX 1080 Ti** (23 December, 150 W): `kb64-a` with the sample 0.897M +- 0.003 positions/s over 120 s; the real `kb64-a` runs on the full
data 0.90M in their first minutes, so 0.3% apart (3% was allowed). Batches from memory: 0.900M, so at home the data side costs nothing. The figure
of 1.11M from 21 December is no yardstick: that build had a head of 16 instead of 32. The same net shape as now, without the factoriser, gave
1.02M with the sample; the real second stage averaged 0.99M over 9.6 hours, epoch ends included. No GPU faster than ours has been tried, so whether the CPU side
keeps up with a 5090 is exactly what the from-memory run will show.

What the sample cannot show is the disk, because it stays in memory. The disk is measured on its own and compared with what the full data
needs: about 27 bytes per position trained (6 bytes each, and every chunk is read four times), so 110 MB/s at 4 million positions per second.

**What limits the speed** is reported from: the same training with ready batches from memory (no unpacking, no shuffle buffer); the time per batch
that the CPU prepares, waits for the GPU and waits for data; the desktop's thread settings against more threads; and a log of GPU use, power,
memory clock and CPU load.

## The check

The trainer runs 8 and 64 batches from `init.bin` for both layouts. Its losses must match those of our CPU trainer and of our 1080 Ti.
Allowed differences, in millionths (start loss, the same quantised, training, held-out, the same quantised): 1, 1, 10, 10, 10. On the desktop the CPU and the GPU differed by at most 2, here and in six starts of real nets, and the CPU with `--half` by 0. For
scale: a learning rate 1% too high moves the losses by 1 or 2, the other layout by up to 8. So the check catches a wrong kernel or a broken build, not a
very small fault; a match with the 1080 Ti, ideally byte for byte, is the stronger evidence.

Byte-identical nets are reported too. They are a bonus, not required: another GPU's compiler may order some sums differently.

For question 4: the checkpoint must be the same file after the stop, the start loss after resuming must equal the last loss before it (to one
millionth), and the end must be within 200 millionths of a run without the stop (the data order changes at a resume, as at home).

## Ours against Bullet

[Bullet](https://github.com/jw1912/bullet) (MIT) is used unmodified at commit d8a6bee (27 November 2026), through its public API as its examples show
it. `bullet-bench/` is our own small program around it; the machine downloads Bullet itself. Speed only, no claim about the quality of nets.

- **The same for both:** H1536, the 64 blocks of `kb16m-q4`, 8 output buckets, linear output plus pairwise head (1536 -> 32 -> 32 -> 1), batch 16,384, AdamW,
  the same ready-shuffled 32-byte records from memory, no positions skipped.
- **Runs:** ours with and without `--half`; Bullet in f32 with and without the shared (factoriser) block. Bullet's documentation and examples show no
  half-precision option, so it has no such run.
- It comes last, after all our own measurements, and is skipped if fewer than 12 minutes are left.
- If ours is slower, the report repeats what limits ours.

**On our GTX 1080 Ti** (23 December, 150 W, 30 to 42 s each, GPU busy 99-100% for both): ours 0.92M positions/s with `--half` and 0.82M in f32; Bullet 0.284M with
the shared block and 0.312M without. So ours is 2.9 times as fast in f32 and 3.2 times with `--half`. On 12 December it was 1.6 to 1.9 times with
plainer layouts. This says little about a modern card: Bullet is made for those, and our way of writing the net in Bullet may not be its fastest.
Only the paid run can answer that.

## Forecast

Hours = positions of each stage / measured speed. The interval adds 10% for what the trial cannot see: another machine of the same kind,
heat after hours, the end of epochs. That 10% is a judgement. Dollars use the cheapest, middle and dearest suitable offer of the moment.

## What a full run would add: the data in R2 (`r2.py`)

The trial does not need this. `r2.py` is one Python file without dependencies (no rclone, no boto3): it signs its own requests to the private
bucket `rustduck-training` and works in 64 MB parts.

```bash
cd ~/agent-runs/vast-trial/repo; N=~/agent-runs/net-night
PINS="--pin $N/q4-s1/pin.json --pin $N/q4-s2/pin.json --pin $N/a-s1/pin.json --pin $N/a-s2/pin.json"
python3 scripts/vast_trial/r2.py plan $PINS      # the list; no network
python3 scripts/vast_trial/r2.py check           # the write key writes, the read key only reads (one tiny object)
nohup setsid python3 scripts/vast_trial/r2.py upload $PINS > ~/agent-runs/vast-trial/upload.log 2>&1 < /dev/null &
```

- **Size:** 116 files, 127.8 GB: **2.4 hours at the 120 Mbit/s cap** (`--mbit`), lowest priority, cpus 4-7. After any stop, the same command goes
  on; only the parts under way are sent again.
- **What is sent:** exactly the files in the launchers' pins; all pins must agree and the files must be unchanged. A held-out set is refused by
  name, by identity on disk and by content, T80 March 2024 by name. `t80/NOTICE.txt` carries the ODbL notice.
- **Checksums:** SHA-256 for every file and every part. R2 checks each part on arrival. `MANIFEST.json` is sent last, so an unfinished upload
  cannot be used.
- **On the rented machine** (needs only `python3`): `r2.py read-env | ssh ... 'umask 077; cat > r2.env'` sends the read key alone, then
  `python3 r2.py download --env-file r2.env --out data` fetches and checks everything and can also be repeated. It refuses a file that holds
  the write key. Train with `--data data/sources.list`: the same files in the same order as at home.
- **Private bucket:** leave "Public Development URL" and custom domains off in Cloudflare. The script cannot see that setting.
- **Cost:** 10 GB are free, the other 118 are **$1.77 a month**, and $2.18 after the price rise of 1 January 2027 (15 March for subscriptions that
  started before it). Downloads are free at Cloudflare; the rented machine's own traffic can cost: 128 GB at $0.01 is $1.28.
  ([prices](https://developers.cloudflare.com/r2/pricing/))
- Upload time on other lines: 14.2 hours at 20 Mbit/s, 5.7 at 50, 2.8 at 100.

Also needed: a disk of about 200 GB on the machine, checkpoints copied home every 30 to 40 minutes, and a version of the full run's launcher
(`q4_full_run.py`) without our desktop's paths and 150 W limit.

## Tests

`python3 scripts/vast_trial/test_trial.py`: a pretend Vast and a pretend machine; failures and hangs in each step, signals, lost
answers, a machine that never starts or does not come back, destroy requests that fail, the spending limit, the dry run.

`python3 scripts/vast_trial/test_r2.py`: a pretend R2 that checks every signature, with curl's own signing as the independent check; stops and
restarts both ways, damaged and cut answers, held-out files under other names, the rights of the two keys.

**Rehearsed on one of our servers (23 December)** in the real container image, over real ssh, against the pretend Vast: the start script, the timer, the whole
build (70 s), the check, stop and start, and the machine destroying itself all worked. The CPU trainer stood in for the GPU there. The trainer
commands and the reading of their logs were tried on the 1080 Ti.

**Not tested:** Vast itself (its answers are taken from its documentation), a GPU newer than the 1080 Ti, and downloading from the real R2.
