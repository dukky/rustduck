"""A net that evaluates the same under every 64-block layout: block 17 of a net copied into all 64."""
import sys
b = open(sys.argv[1], "rb").read()
n = 768 * 1536 * 2
open(sys.argv[2], "wb").write(b[17 * n:18 * n] * 64 + b[64 * n:])
