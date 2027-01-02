"""Check the table-tree section K gate from raw loss sums.

Usage: python3 scripts/diag/lanes_gate.py BLOCK_DIR H8.bin val-g13.bin
Exit 0 for pass, 1 for a valid miss, 2 for missing or invalid data.
"""
from math import isfinite
from pathlib import Path
from random import Random
from struct import iter_unpack
import sys


def read_blocks(path, records):
    size = records.stat().st_size
    if not size or size % 32 or path.stat().st_size != 8 * ((size // 32 + 511) // 512):
        raise ValueError(f"invalid length for {path} against {records}")
    values = [x for x, in iter_unpack("<d", path.read_bytes())]
    if not all(isfinite(x) and 0 <= x <= 512 for x in values):
        raise ValueError(f"invalid loss sums in {path}")
    return [sum(values[j:j+16]) for j in range(0, len(values), 16)]


def evaluate(x, y):
    if len(x) != len(y) or not x or min(x) <= 0:
        raise ValueError("invalid reference or unmatched blocks")
    rng = Random(1)
    draws = []
    for _ in range(1000):
        draw = [rng.randrange(len(x)) for _ in x]
        draws.append(100 * (1 - sum(y[i] for i in draw) / sum(x[i] for i in draw)))
    draws.sort()
    gain = 100 * (1 - sum(y) / sum(x))
    return gain, draws[25], draws[974], gain >= 0.4 and draws[25] > 0


def main(folder, h8, val):
    passed = True
    for suffix, records in [('H8', h8), ('V', val)]:
        base, arm = (read_blocks(folder / f"{name}+h512+s8-s1-400.{suffix}", records)
                     for name in ("base", "lanes128x3h"))
        gain, lo, hi, ok = evaluate(base, arm)
        print(f"{suffix} {gain:+.8f}% [{lo:+.8f}, {hi:+.8f}]")
        passed &= ok
    print("GOES ON" if passed else "STOPS HERE")
    return 0 if passed else 1


if __name__ == "__main__":
    try:
        sys.exit(main(*map(Path, sys.argv[1:])))
    except (OSError, ValueError, TypeError) as error:
        print(f"INVALID: {error}", file=sys.stderr)
        sys.exit(2)
