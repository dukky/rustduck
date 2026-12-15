# Vast.ai GPU training spike

This directory is a **spike**: it wires the existing CUDA trainer to an
interruptible Vast.ai RTX 3090 and keeps the pieces that matter for a cheap
run:

- offer search with reliability/disk/CPU filters;
- one-shot `launch` and `watch`;
- the trainer's own streaming loader (`--data` manifest of `.rfp`/`.bin`
  files), so no shuffled pool is built on the GPU host;
- epoch checkpoints pulled back to the desktop, and `--resume` on a fresh
  instance after a preemption;
- per-run `max_usd` and `max_hours`, plus `destroy`/`reap` for leftovers.

It is **not** merged to `main` and has not been launched on a paid instance
by the author (no Vast account/API key is stored here). The search path and
the generated commands are exercised by tests; verify the first paid launch
with `plan` and `--dry-run`.

## Setup

```bash
export VAST_API_KEY=...        # Vast account API key; never put it in a job file
export VAST_SSH_KEY=~/.ssh/id_ed25519
```

Add the SSH public key to the Vast account first (Console → Keys). The
controller uses `root@<ssh_host>` on the instance's reported SSH port.

The first `launch` also expects the job's `val` file and data directory to
exist locally. On the node, `bootstrap.sh` installs Rust and builds
`tools/nnue-trainer-cuda` with `nvcc` from the CUDA image (unless `build =
false` and `trainer_bin` is supplied).

## Usage

```bash
# public offer search
python3 scripts/vast/vast.py search --gpu "RTX 3090" --disk 120 --max-price 0.25

# inspect the exact remote commands and cost envelope without creating anything
python3 scripts/vast/vast.py plan --job scripts/vast/jobs/example.toml

# create + upload + start; prints the instance and watch command
python3 scripts/vast/vast.py launch --job scripts/vast/jobs/example.toml

# pull checkpoints/logs, enforce caps, detect completion/preemption
python3 scripts/vast/vast.py watch --run example-h1536 --destroy-on-done

# after a preemption, start a fresh instance from the latest local checkpoint
python3 scripts/vast/vast.py launch --job scripts/vast/jobs/example.toml \
    --resume ~/.local/state/rustduck-vast/example-h1536/out/run.ckpt

# cleanup
python3 scripts/vast/vast.py destroy --run example-h1536
python3 scripts/vast/vast.py reap --dry-run
```

`watch` writes files under
`~/.local/state/rustduck-vast/<job-id>/out/`; the trainer's checkpoint is
`run.ckpt`, epoch nets are `run.eN.bin`, and the final net is `run.bin`.
`watch` does not stop the instance unless `--destroy-on-done` is passed;
preemption shows up as an ended instance.

## Data path

`launch` rsyncs the local data directory once to
`/workspace/<job-id>/data/`; `bootstrap.sh` writes a sorted manifest and
passes it as `--data`. The trainer's `stream.rs` then reads chunks in random
order with `--shuffle-buffer` and `--loader-threads`; only decoded chunks are
held, not a shuffled copy of the pool. `data_urls = [...]` in a job file is
an alternative for presigned R2/S3 objects: the node fetches them into the
same data directory before building the manifest.

This is **not** a network-streaming filesystem: the bytes land on the Vast
disk first. It avoids the large shuffled-pool copy and lets the existing
trainer do chunked reads; a true remote range-reader would need a new
`ChunkSource` implementation.

## Checkpoints and preemption

The trainer writes `run.ckpt` at **epoch boundaries only**. `watch` copies
it (and epoch nets/logs) locally every interval. A preemption in the middle
of an epoch loses that epoch; keep `--epoch-size` small enough that one
epoch is acceptable (or accept the loss). `--resume` restores the weights,
Adam moments and `seen`; the streaming loader is seeded from `seen`, so a
resumed run is a fresh shuffle of the remaining data rather than a
bit-identical continuation of the uninterrupted run. That is fine for
training, but do not call a resumed run bit-reproducible.

## Cost/safety

- `max_usd`/`max_hours` are checked on every `watch` poll; over budget the
  controller destroys the instance.
- A job's `price` is the interruptible bid. Omit it for an on-demand instance.
- `reap` destroys every instance whose label starts with `rustduck-`; use
  `--dry-run` first.
- Never put `VAST_API_KEY` or SSH private keys in a job file. The node only
  receives `job.env` (paths and train args), not the Vast token.

## Tests

```bash
python3 -m unittest scripts/vast/test_vast.py
python3 scripts/vast/vast.py search --gpu "RTX 3090" --disk 120 --limit 5
```
