#!/usr/bin/env python3
"""An engine of another net size that plays the same moves as one of the size it is compared with, without training.

shape.py COLUMNS RELATIONS FIRST_LAYER DEEP FUNCTION   (from a scratch copy of the repository, with netsize.patch applied)

Writes net/nnue.bin (net and rows joined), empties net/rel.bin and sets the constants in src/. FUNCTION is the size whose
values every engine of a group computes, COLUMNS:RELATIONS:FIRST_LAYER, cut out of the shipped net (1024:512:16). Whatever
an engine has beyond it is work done and thrown away: a column too many is a copy of a real one (so as many of its products
are not zero, and the next layer does its work), with weights 0 behind it. Same values, same tree, honest cost.
Cuts go by groups of four pairs (what the first layer skips or not), every other group, not the first ones.
"""
import re
import struct
import subprocess
import sys
import zlib
from operator import itemgetter

W, C, L, DEEP = map(int, sys.argv[1:5])
FW, FC, FL = map(int, sys.argv[5].split(":"))
KB, INPUTS, BUCKETS, H2, ROWS, OH = 64, 768, 8, 32, 75040, 512


def git(path):
    return subprocess.run(["git", "show", "HEAD:" + path], stdout=subprocess.PIPE, check=True).stdout


b, r = git("net/nnue.bin"), git("net/rel.bin")
assert b[:4] == b"RDN8" and r[:4] == b"RDRL" and len(r) == 16 + ROWS * 512
order = [int(x) for x in re.search(r"ORDER: \[usize; \d+\] = \[(.*?)\];", git("src/nnue_layout.rs").decode(), re.S)[1].replace("\n", " ").split(",") if x.strip()]
near, far = [q for q in order if q < 256], [q for q in order if q >= 256]


def every_other(pairs, part):
    return [q for i, q in enumerate(pairs) if i // 4 % 2 == part]


def columns(w):
    return {512: near, 768: near + every_other(far, 0), 1024: near + far}[min(w, 1024)]


# the pairs of this engine in the order they lie in memory: those with relations first
have = columns(W)
with_rel = {256: every_other(near, 0), 512: near, 1024: near + far}[C]
rest = [q for q in have if q not in set(with_rel)]
place = [(q, True) for q in with_rel + rest]
while len(place) < W // 2:
    place.append((far[(len(place) - 512) % 256], False))
assert len(place) == W // 2
alive = set(columns(FW))
rel_alive = set({256: every_other(near, 0), 512: near}[FC])
used = [real and q in alive for q, real in place]

n = KB * INPUTS * 1024
pick = itemgetter(*[q + h * OH for h in (0, 1) for q, _ in place])
ft = b"".join(bytes(pick(b[8 + i * 1024 : 8 + (i + 1) * 1024])) for i in range(KB * INPUTS))
words = struct.unpack("<%dh" % ((len(b) - 8 - n) // 2), b[8 + n :])
bias, words = words[:1024], words[1024:]
out, out_b, head = words[: BUCKETS * 2048], words[BUCKETS * 2048 : BUCKETS * 2049], words[BUCKETS * 2049 :]
new = list(pick(bias))
for i in range(BUCKETS * 2):
    new += pick(out[i * 1024 : (i + 1) * 1024])
new += out_b
size = 16 * 1024 + 16 + H2 * 16 + H2 + H2 + 1
assert len(head) == BUCKETS * size
# first layer: neurons of the net kept, then copies that lead nowhere, last the one that goes straight to the output
kept = list(range(min(L, 16) - 1))
neurons = kept + [k % 15 for k in range(L - 1 - len(kept))] + [15]
leads = [i < len(kept) and k < FL - 1 for i, k in enumerate(neurons[:-1])] + [True]
for a in range(BUCKETS):
    h = head[a * size : (a + 1) * size]
    for k in neurons:
        row = pick(h[k * 1024 : (k + 1) * 1024])
        new += [x if used[i % (W // 2)] else 0 for i, x in enumerate(row)]
    at = 16 * 1024
    new += [h[at + k] for k in neurons]
    at += 16
    for m in range(H2):
        new += [h[at + m * 16 + k] if leads[i] else 0 for i, k in enumerate(neurons)]
    new += h[at + H2 * 16 :]
body = b[:8] + ft + struct.pack("<%dh" % len(new), *new)

zero = 512  # index of a zero byte put behind each row
src = [q if q < 256 and q in rel_alive else None for q, _ in place[: C // 2]]
from_ = itemgetter(*[zero if q is None else q + h * 256 for h in (0, 1) for q in src])
rows = b"".join(bytes(from_(r[16 + i * 512 : 16 + (i + 1) * 512] + b"\0")) for i in range(ROWS))
joined = body + r[:4] + struct.pack("<BBHI", 1, 0, C, ROWS) + struct.pack("<I", zlib.adler32(rows, zlib.adler32(body))) + rows
open("net/nnue.bin", "wb").write(joined)
open("net/rel.bin", "wb").close()


def sub(path, *pairs):
    s = open(path).read()
    for old, to in pairs:
        s, k = re.subn(old, to, s, flags=re.S)
        assert k == 1, (path, old, k)
    open(path, "w").write(s)


sub("src/nnue.rs", (r"const H: usize = \d+;", f"const H: usize = {W};"))
sub("src/nnue_head.rs", (r"const H1: usize = \d+;", f"const H1: usize = {L};"), (r"const DEEP: bool = \w+;", f"const DEEP: bool = {'true' if DEEP else 'false'};"))
sub("src/nnue_layout.rs", (r"ORDER: \[usize; \d+\] = \[.*?\];", f"ORDER: [usize; {W // 2}] = {list(range(W // 2))};"))
print("shape", W, C, L, DEEP, "values of", sys.argv[5], "dead columns", 2 * used.count(False))
