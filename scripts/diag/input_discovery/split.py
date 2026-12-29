"""split.py LINES > games.txt: `game;group;final`. LINES from `discover lines`. Games whose book positions have the
same pawns are one group (repeated lines and close relatives stay together); a quarter of the groups is set aside."""
import sys, hashlib
for l in open(sys.argv[1]):
    g, fen = l.rstrip("\n").split(";")[:2]
    k = "/".join("".join(c if c in "pP" else "." * (int(c) if c.isdigit() else 1) for c in r) for r in fen.split()[0].split("/"))
    h = int(hashlib.sha256(b"final 1229 " + k.encode()).hexdigest(), 16)
    print(f"{g};{h % 2**31};{int((h >> 40) % 4 == 0)}")
