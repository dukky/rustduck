#!/usr/bin/env python3
"""Checks of net_pack.py for nets with pawn pairs and the facts of files: what must be packed comes back the same, what must be refused is. Run from anywhere."""
import array, os, random, struct, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
import net_pack as P

rng, net, C = random.Random(3), b"any net", 512
def block(n, cols):  # n rows with values on `cols` of each half only
    return array.array("h", (rng.choice((-127, -3, 1, 127)) if c % 256 in cols else 0 for _ in range(n) for c in range(C)))
rel = array.array("h", bytes(2 * P.REL_ROWS * C)); rel[5] = 7
pairs, wide = block(906, range(64)), block(906, range(256))
right, left, both = block(72, range(64, 256)), block(72, range(256)), block(72, range(63, 256))
def pack(*parts, **k): return P.rows_to_engine(b"".join(p.tobytes() for p in parts), net, **k)
def refused(what, *parts, **k):
    try: pack(*parts, **k)
    except ValueError as e: print(f"refused, {what}: {e}"); return
    sys.exit(f"NOT refused: {what}")
for name, parts, k, mark in (("files right", (rel, pairs, right), dict(pair_cols=64, files="right"), 2 | 8), ("files left", (rel, pairs, left), dict(pair_cols=64, files="left"), 2),
                             ("files left, pairs on all", (rel, wide, left), dict(files="left"), 0), ("files alone", (rel, left), {}, 0), ("pairs alone", (rel, pairs), dict(pair_cols=64), 2), ("relations alone", (rel,), {}, 0)):
    out = pack(*parts, **k); raw = b"".join(p.tobytes() for p in parts)
    assert out[5] == mark and struct.unpack_from("<I", out, 8)[0] == len(raw) // 1024, name
    assert P.rows_to_trainer(out, net) == raw and P.split_joined(net * 9 + out) == (net * 9, out), name
    print(f"packed and back, {name}: {len(raw) // 1024} rows, mark {mark}")
refused("side not said", rel, pairs, right, pair_cols=64)
refused("right rows called left", rel, pairs, right, pair_cols=64, files="left")
refused("left rows called right", rel, pairs, left, pair_cols=64, files="right")
refused("one column too many", rel, pairs, both, pair_cols=64, files="right")
refused("right without narrow pairs", rel, wide, right, files="right")
refused("pairs wider than said", rel, wide, right, pair_cols=64, files="right")
refused("right without pairs", rel, right, files="right")
bad = bytearray(pack(rel, pairs, right, pair_cols=64, files="right")); bad[-1] ^= 1
try: P.rows_to_trainer(bytes(bad), net); sys.exit("NOT refused: a changed byte")
except ValueError as e: print("refused, a changed byte:", e)
