"""The compact net SRC with its block B copied into all 64: it evaluates the same under every 64-block layout, so every layout searches the same tree.
usage: rep.py SRC DST B"""
import sys
b = open(sys.argv[1], "rb").read()
k, n = int(sys.argv[3]), 768 * 1536
assert b[:4] == b"RDN8"
open(sys.argv[2], "wb").write(b[:8] + b[8 + k * n:8 + (k + 1) * n] * 64 + b[8 + 64 * n:])
