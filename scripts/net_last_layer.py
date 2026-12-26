#!/usr/bin/env python3
"""Read, replace or compare the last layer of a net file: the 32 weights and the bias of the head's
output in each of the 8 output buckets (264 numbers, `W3` and `b3` of src/nnue_head.rs).

  net_last_layer.py read  NET [OUT.layer]          one bucket a line, words of the file (8192 = 1.0)
  net_last_layer.py write NET IN.layer OUT.bin     NET with IN.layer in its place; nothing else changes
  net_last_layer.py diff  NET_A NET_B              where two net files differ

A layer file is what the tuner on the card reads and writes (engine-learning, cuda/rdlast.h).
Only nets of the shipped shape (H 1536, head 16-32-1), 8-bit or 16-bit feature rows.
"""
import struct
import sys

H, H1, H2, BUCKETS = 1536, 16, 32, 8
BUCKET_WORDS = H1 * H + H1 + H2 * H1 + H2 + H2 + 1
LAST = H2 + 1
FIXED_WORDS = H + BUCKETS * (2 * H + 1)


def check(net, name):
    """The feature rows fill whole king blocks of 768 rows, with 1 or 2 bytes a weight."""
    rest = 2 * (FIXED_WORDS + BUCKETS * BUCKET_WORDS)
    narrow, wide = len(net) - rest - 8, len(net) - rest
    if not (narrow > 0 and narrow % (768 * H) == 0) and not (wide > 0 and wide % (2 * 768 * H) == 0):
        sys.exit(f"{name}: not a net of the shipped shape ({len(net)} bytes)")


def places(net):
    """Byte offset of each bucket's last layer: it ends the bucket's block, and the blocks end the file."""
    return [len(net) - 2 * ((BUCKETS - b - 1) * BUCKET_WORDS + LAST) for b in range(BUCKETS)]


def read(net):
    return [list(struct.unpack_from(f"<{LAST}h", net, at)) for at in places(net)]


def load(path):
    with open(path, "rb") as f:
        net = f.read()
    check(net, path)
    return net


def main():
    a = sys.argv[1:]
    if a[:1] == ["read"] and len(a) in (2, 3):
        text = "".join(" ".join(map(str, row)) + "\n" for row in read(load(a[1])))
        if len(a) == 3:
            with open(a[2], "w") as f:
                f.write(text)
        else:
            sys.stdout.write(text)
    elif a[:1] == ["write"] and len(a) == 4:
        net = bytearray(load(a[1]))
        with open(a[2]) as f:
            words = [int(x) for x in f.read().split()]
        if len(words) != BUCKETS * LAST or not all(-32768 <= w <= 32767 for w in words):
            sys.exit(f"{a[2]}: {BUCKETS * LAST} whole numbers of 16 bits are needed, found {len(words)}")
        for b, at in enumerate(places(net)):
            struct.pack_into(f"<{LAST}h", net, at, *words[b * LAST:(b + 1) * LAST])
        with open(a[3], "wb") as f:
            f.write(net)
        changed = sum(x != y for x, y in zip(sum(read(load(a[1])), []), words))
        print(f"{a[3]}: {changed} of {len(words)} numbers changed")
    elif a[:1] == ["diff"] and len(a) == 3:
        x, y = load(a[1]), load(a[2])
        if len(x) != len(y):
            sys.exit("the files have different sizes")
        inside = set()
        for at in places(x):
            inside.update(range(at, at + 2 * LAST))
        others = 0 if x == y else sum(1 for i in range(len(x)) if x[i] != y[i] and i not in inside)
        same = sum(p == q for p, q in zip(sum(read(x), []), sum(read(y), [])))
        print(f"last layer: {BUCKETS * LAST - same} of {BUCKETS * LAST} numbers differ; elsewhere {others} bytes differ")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
