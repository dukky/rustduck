"""rf.py OUT [MOST]: pairs on 64 columns, facts of files on the other free ones and of pieces on the first 32 of these, rows of zeros or random; needs no change to net_pack.py"""
import array, random, struct, sys, zlib
sys.path.insert(0, "scripts"); import net_pack
net = open("net/nnue.bin", "rb").read(); most = int(sys.argv[2]) if len(sys.argv) > 2 else 0
rel = open("net/rel.bin", "rb").read()[16:][:75040 * 512]; rng = random.Random(5)
part = lambda n, lo, hi: bytes((rng.randint(-most, most) & 255) if lo <= i % 256 < hi else 0 for i in range(n * 512))
body = rel + part(906, 0, 64) + part(72, 64, 256) + part(392, 64, 96)
rows = net_pack.REL_HEADER.pack(b"RDRL", 1, 2 | 8 | 16, 512, 76410, zlib.adler32(body, zlib.adler32(net))) + body
open(sys.argv[1], "wb").write(net + rows); open(sys.argv[1] + ".rows", "wb").write(rows)
