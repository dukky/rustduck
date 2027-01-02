#!/usr/bin/env python3
"""kb64a_full_run.py with three small training files and seven short epochs, for the rehearsal on a rented machine (vast_trial/full.py).
The same commands; the checks of the real files, the smoke test, checkpoints, resume, the 8-bit stage and the export are the real ones.
With KB64A_BOX (rel_rehearsal.sh) without a rented machine: both machines' folders lie in that box.
"""
import hashlib
import os
from pathlib import Path
import sys

import kb64a_full_run as q

if "KB64A_BOX" in os.environ:       # no rented machine: this one plays both, with the same three files
    q.AGENTS = q.RENTED / "home"
    q.MACHINES["desktop"] |= {"manifest": q.MACHINES["rented"]["manifest"], "lock": q.RENTED / "gpu2.lock"}
    q.SOURCE_LIST, q.DATA = q.MACHINES["rented"]["manifest"], q.MACHINES["rented"]["manifest"].parent      # shapes with pawn pairs read these at home
    for m in q.MACHINES.values():
        m["prefix"] = ["nice", "-n", "19", "taskset", "-c", os.environ["KB64A_CPUS"]]
        m["threads"] = int(os.environ.get("KB64A_THREADS", 4))
        m["libraries"] = q.MACHINES["desktop"]["libraries"]
        m["smi"] = os.environ.get("KB64A_SMI") or q.MACHINES["desktop"]["smi"]
    if os.environ.get("KB64A_STANDIN"):     # and the CPU trainer plays the card
        q.REL_NARROW["gpu"] = q.REL_NARROW["cpu"]
        q.PAIR_NARROW["gpu"] = q.PAIR_NARROW["cpu"]
        if b := os.environ.get("KB64A_BINS"):       # on another computer than the desktop: a trainer built there from the same source
            q.PAIR_NARROW = {k: (Path(b) / "nnue-trainer", q.sha256(Path(b) / "nnue-trainer")) for k in ("cpu", "gpu")}
        q.right_kernels = lambda text, key: True
        q.kernels_agree = lambda text: True         # the processor has nothing to compare itself with

listed = [q.MACHINES["rented"]["manifest"].parent / x for x in q.MACHINES["rented"]["manifest"].read_text().split()]
assert len(listed) == 3
q.CHECKSUMS["sources"] = hashlib.sha256("".join(f"{p.resolve().name} {p.stat().st_size}\n" for p in listed).encode()).hexdigest()
q.__file__ = str(Path(__file__).resolve())
q.SUB = int(os.environ.get("KB64A_REHEARSAL_SUB", 1 << 26))      # smaller without a rented machine
assert q.SUB % q.BATCH == 0
q.POLL = 5              # an epoch may last 30 s; the launcher must see each one before the next overwrites its checkpoint
q.MIN_FREE = 8 * 1024 ** 3
for name, epochs in (("main", 3), ("cont", 2), ("qat", 2)):
    q.STAGES[name].update(epochs=epochs, ref={}, stop={}, limit=q.D("0.03"))
for x in q.PAIR_REF.values():      # no lead to speak of after a few batches
    x.update({k: "0.02" for k in x})
q.LEAD_AT = ()
q.SHIPPED = {"val-g13": q.SHIPPED["val-g13"]}
real = q.command


def command(*a, **k):
    c = real(*a, **k)
    c[c.index("--shuffle-buffer") + 1] = "1048576"      # by name: SUB is the same number as the real buffer
    return c


q.command = command
sys.exit(q.main())
