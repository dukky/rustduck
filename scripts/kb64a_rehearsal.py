#!/usr/bin/env python3
"""kb64a_full_run.py with three small training files and seven short epochs, for the rehearsal on a rented machine (vast_trial/full.py).
The same commands; the checks of the real files, the smoke test, checkpoints, resume, the 8-bit stage and the export are the real ones."""
import hashlib
from pathlib import Path
import sys

import kb64a_full_run as q

listed = [q.MACHINES["rented"]["manifest"].parent / x for x in q.MACHINES["rented"]["manifest"].read_text().split()]
assert len(listed) == 3
q.CHECKSUMS["sources"] = hashlib.sha256("".join(f"{p.resolve().name} {p.stat().st_size}\n" for p in listed).encode()).hexdigest()
q.__file__ = str(Path(__file__).resolve())
q.SUB = 1 << 26
q.MIN_FREE = 8 * 1024 ** 3
for name, epochs in (("main", 3), ("cont", 2), ("qat", 2)):
    q.STAGES[name].update(epochs=epochs, ref={}, stop={}, limit=q.D("0.03"))
q.SHIPPED = {"val-g13": q.SHIPPED["val-g13"]}
real = q.command
q.command = lambda *a, **k: ["1048576" if x == "67108864" else x for x in real(*a, **k)]
sys.exit(q.main())
