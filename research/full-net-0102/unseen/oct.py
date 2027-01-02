"""oct.py OUT: the last 32 chunks of October 2023 (drive E, only read), as a packed file.

March's yardstick was streamed through a pipe and is exactly 2,000,000 positions, so it is the START of that month's file, next to February. Its mirror
image is the END of October, next to November. If the files are not in order of date, both are ordinary parts of their month, and that is as good."""
import os, struct, sys, zlib
f = os.open("/mnt/e/rustfish-t80/t80-2023-10-oct.rfp", os.O_RDONLY)
end = os.fstat(f).st_size
b = os.pread(f, 16 << 20, end - (16 << 20))


def chain(at):
    """The chunks from `at` to the end of the file, or None if that is no chunk's start."""
    out = []
    while at < len(b):
        if b[at:at + 4] != b"RFCK" or at + 20 > len(b):
            return None
        n, l, crc = struct.unpack_from("<III", b, at + 4)
        if zlib.crc32(b[at + 20:at + 20 + l]) != crc:
            return None
        out.append((at, 20 + l, n)); at += 20 + l
    return out if at == len(b) else None


at = b.find(b"RFCK")
while (ch := chain(at)) is None:
    at = b.find(b"RFCK", at + 1); assert at >= 0
assert len(ch) >= 32; ch = ch[-32:]
with open(sys.argv[1], "wb") as o:
    o.write(b"RFPACK1\0" + b"".join(b[a:a + l] for a, l, _ in ch))
print(sum(c[2] for c in ch), "positions, the last 32 chunks, from byte", end - len(b) + ch[0][0])
