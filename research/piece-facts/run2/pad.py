"""pad.py JOINED OUT: a joined net with pawn pairs on 64 columns and facts of files (76,018 rows) as one with 392 rows of zeros for the facts of pieces on 32 columns: the same evaluations, in the build of the arm's shape."""
import struct, sys, zlib
b = open(sys.argv[1], "rb").read(); n = len(b) - 16 - 76018 * 512
assert struct.unpack_from("<4sBBHI", b, n) == (b"RDRL", 1, 10, 512, 76018) and zlib.adler32(b[n + 16:], zlib.adler32(b[:n])) == struct.unpack_from("<I", b, n + 12)[0]
body = b[n + 16:] + bytes(392 * 512)
open(sys.argv[2], "wb").write(b[:n] + struct.pack("<4sBBHII", b"RDRL", 1, 26, 512, 76410, zlib.adler32(body, zlib.adler32(b[:n]))) + body)
