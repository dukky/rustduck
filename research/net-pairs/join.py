"""join.py NET OUT COLUMNS [LIST]: the trainer's net, its .rel (relations, pawn pairs on 64 columns of each half, facts of files behind them)
and its .ap (all pairs, COLUMNS of each half from the first free one on; LIST: their ids if not all) as the one file for `make EVALFILE=`."""
import array, struct, sys, zlib
net, v = open(sys.argv[1], "rb").read(), array.array("h")
v.frombytes(open(sys.argv[1] + ".rel", "rb").read())
REL, PAIRS, FILES, IDS = 75040, 906, 72, 883584
if len(v) != (REL + PAIRS + FILES) * 512 or min(v) < -127 or max(v) > 127: sys.exit("join: not these rows, or beyond a byte")
p, f = v[REL * 512 : (REL + PAIRS) * 512], v[(REL + PAIRS) * 512 :]
if any(any(p[i + 64 : i + 256]) for i in range(0, len(p), 256)) or any(any(f[i : i + 64]) for i in range(0, len(f), 256)): sys.exit("join: values where the rows feed nothing")
body = array.array("b", v).tobytes(); check = zlib.adler32(body, zlib.adler32(net))
c, ap = int(sys.argv[3]), open(sys.argv[1] + ".ap", "rb").read()
ids = open(sys.argv[4], "rb").read() if len(sys.argv) > 4 else b""
rows = len(ids) // 4 or IDS
if len(ap) != rows * 2 * c: sys.exit(f"join: {len(ap)} bytes of all pairs, not {rows} x {2 * c}")
open(sys.argv[2], "wb").write(net + struct.pack("<4sBBHII", b"RDRL", 1, 2 | 8, 512, REL + PAIRS + FILES, check) + body + struct.pack("<4sHHII", b"RDAP", c, 256, rows, check) + ids + ap)
