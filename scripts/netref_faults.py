#!/usr/bin/env python3
"""Does scripts/netref.py notice faults?

  netref_faults.py rows NET COLUMNS OUT             made-up relation rows for a net without any, the same each time
  netref_faults.py desc DESC NET POINTS [--every N]  plants one fault after another in the description; each must be found,
                                                    by the positions or by what the weights show (`check`)
"""
import random
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

REF, ROWS = Path(__file__).with_name("netref.py"), 75040


def rows(net, columns, out):
    """Mostly small values, some up to 127 either way."""
    r = random.Random(columns)
    table = bytes((v % 13 - 6 if v < 247 else r.choice([-1, 1]) * r.randint(20, 127)) & 255 for v in range(255)) + b"\x7f"
    body = r.randbytes(ROWS * columns).translate(table)
    net = Path(net).read_bytes()
    head = b"RDRL\1\0" + columns.to_bytes(2, "little") + ROWS.to_bytes(4, "little")
    Path(out).write_bytes(head + zlib.adler32(body, zlib.adler32(net)).to_bytes(4, "little") + body)


FAULTS = [
    ("map: kb16m-s4 instead", "map kb64-a.map", "map kb16m-s4.map"),
    ("map: kb16m-q4 instead", "map kb64-a.map", "map kb16m-q4.map"),
    ("map: kb64-l5 instead", "map kb64-a.map", "map kb64-l5.map"),
    ("one king square in another block", "\n   6 10 13 13\n", "\n   6 10 13 12\n"),
    ("a band starts a point later", "band queen yes from 28", "band queen yes from 29"),
    ("a map that does not fold the files", "fold yes", "fold no"),
    ("piece rows: kinds before sides", "order side kind square", "order kind side square"),
    ("product rounded down", "add 256", "add 255"),
    ("clamp one lower", "clamp      0 255", "clamp      0 254"),
    ("last neuron not straight / taken straight", ("straight   last", "straight   none"), ("straight   none", "straight   last")),
    ("linear output forgotten / added", ("linear     no", "linear     yes"), ("linear     yes", "linear     no")),
    ("relations: rook and queen swapped as victims", "victims PNBRQ", "victims PNBQR"),
    ("relations: victim's side before its kind reversed", "victim_side victim victims", "victim victim_side victims"),
    ("relations: to before from", "kind from to", "kind to from"),
    ("relations: second half's columns one off", ("768-1023", "769-1024"), ("768-895", "769-896")),
]


def desc(path, net, points, every):
    path = Path(path)
    missed = 0
    files = {p.name: p.read_text() for p in path.parent.glob("[!.]*.map")} | {path.name: path.read_text()}

    def run(name, changed, *what):
        with tempfile.TemporaryDirectory() as t:
            for f, text in changed.items():
                Path(t, f).write_text(text)
            p = subprocess.run([sys.executable, REF, what[0], f"{t}/{path.name}", net, *what[1:]], capture_output=True, text=True)
        last = (p.stdout + p.stderr).strip().splitlines()
        return p.returncode, last

    code, out = run("none", files, "compare", points, "--every", every)
    print(f"no fault: {out[-1]}")
    missed += code != 0
    for name, *change in FAULTS:
        if isinstance(change[0], str):
            change = [change]
        changed = next(({f: t.replace(a, b, 1) for f, t in files.items()} for a, b in change if any(a in files[f] for f in (path.name, "kb64-a.map"))), None)
        if not changed:
            continue
        code, out = run(name, changed, "compare", points, "--every", every)
        code2, out2 = run(name, changed, "check")
        fit = "; ".join(x for x in out2 if "NOT FIT" in x) or "nothing"
        print(f"{'found ' if code or code2 else 'MISSED'} {name}: {out[-1][:140]} | from the weights alone: {fit if code2 else 'nothing'}")
        missed += code == 0 and code2 == 0
    return missed


if __name__ == "__main__":
    if sys.argv[1:2] == ["rows"]:
        rows(sys.argv[2], int(sys.argv[3]), sys.argv[4])
    elif sys.argv[1:2] == ["desc"]:
        sys.exit(1 if desc(*sys.argv[2:5], (sys.argv + ["1"])[6] if "--every" in sys.argv else "1") else 0)
    else:
        sys.exit(__doc__)
