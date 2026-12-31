#!/usr/bin/env python3
"""Positions of the 28 December study with its judges' values. Writes pos/{lc0,games}.{fen,tsv}: game, value by PlentyChess 8, by Obsidian 16 (cp, side to move), kind (Q quiet, T a good capture is there).
lc0: 11,163 quiet positions of the held-out Lc0 month, 1M nodes. games: match games, 300k nodes, not in check, without the Incipit matches, 2 of 5."""
import glob, gzip, os, subprocess, zlib
J = ["plentychess-8.0.0", "obsidian-16.0"]
def lab(kind):
    r = [{}, {}]
    for j in (0, 1):
        for f in glob.glob(f"jud/{kind}/**/{kind}.{J[j]}.*.txt.gz", recursive=True):
            for l in gzip.open(f, "rt"):
                i, s, *_ = l.split("\t")
                if s != "None": r[j][i] = int(s)
    return r
os.makedirs("pos", exist_ok=True)
def write(name, rows):
    open(f"pos/{name}.fen", "w").write("\n".join(r[0] for r in rows) + "\n")
    o = subprocess.run(["eng/rd"], input=f"evalfens pos/{name}.fen\nquit\n", capture_output=True, text=True).stdout
    q = [l.split() for l in o.splitlines() if len(l.split()) == 3 and l.lstrip("-").replace(" ", "").isdigit()]
    assert len(q) == len(rows), (len(q), len(rows))
    keep = [(r, x) for r, x in zip(rows, q) if x[1] == "0"]
    open(f"pos/{name}.fen", "w").write("\n".join(r[0] for r, _ in keep) + "\n")
    open(f"pos/{name}.tsv", "w").write("".join(f"{r[1]}\t{r[2]}\t{r[3]}\t{'QT'[int(x[2])]}\n" for r, x in keep)); print(name, len(keep), sum(x[2] == "1" for _, x in keep), "tactical")
t = [l.split("\t") for l in gzip.open("jud/t80.tsv.gz", "rt").read().splitlines()]; a = lab("t80j")
write("lc0", [(t[int(i)][1], t[int(i)][0], a[0][i], a[1][i]) for i in sorted(set(a[0]) & set(a[1]), key=int)])
a = lab("scan"); s = [l.split("\t") for l in gzip.open("jud/scanfen.tsv.gz", "rt").read().splitlines()]
write("games", [(f, i.rsplit("|", 1)[0], a[0][i], a[1][i]) for i, f in s if i in a[0] and i in a[1] and "incipit" not in i and zlib.crc32(i.encode()) % 5 < 2])
