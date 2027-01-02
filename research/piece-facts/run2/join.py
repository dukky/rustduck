"""join.py NET OUT: the trainer's net and its .rel as the one file that the engine takes: relations, pawn pairs on 64 columns (2 x 32), and the facts of files behind them (8) and of pieces on the first 32 of those (16)."""
import array, struct, sys, zlib
net, v = open(sys.argv[1], "rb").read(), array.array("h")
v.frombytes(open(sys.argv[1] + ".rel", "rb").read())
REL, PAIRS = 75040, 906
FILES = len(v) // 512 - REL - PAIRS
if FILES not in (72, 72 + 392) or len(v) % 512 or min(v) < -127 or max(v) > 127:
    sys.exit("join: not these rows, or beyond a byte")
p, f = v[REL * 512 : (REL + PAIRS) * 512], v[(REL + PAIRS) * 512 :]
q = f[72 * 512 :]
if any(any(q[i + 96 : i + 256]) for i in range(0, len(q), 256)):
    sys.exit("join: facts of pieces beyond their 32 columns")
if any(any(p[i + 64 : i + 256]) for i in range(0, len(p), 256)) or any(any(f[i : i + 64]) for i in range(0, len(f), 256)):
    sys.exit("join: values where the rows feed nothing")
body = array.array("b", v).tobytes()
open(sys.argv[2], "wb").write(net + struct.pack("<4sBBHII", b"RDRL", 1, 2 | 8 | (16 if FILES > 72 else 0), 512, REL + PAIRS + FILES, zlib.adler32(body, zlib.adler32(net))) + body)
