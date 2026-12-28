#!/usr/bin/env python3
"""Every move any engine chose in section 5, as positions after the move, for the judges. make_after.py PICK.jsonl.gz DIR OUT.jsonl.gz"""
import glob, gzip, json, sys
pick = {}
for l in gzip.open(sys.argv[1], "rt"):
    x = json.loads(l); pick[x["id"]] = x
mv = {i: set() for i in pick}
for f in glob.glob(sys.argv[2] + "/**/pick.*.txt.gz", recursive=True):
    for l in gzip.open(f, "rt"):
        i, s, m, *_ = l.split("\t")
        if m not in ("-", "(none)", "0000"): mv[i].add(m)
n = 0
with gzip.open(sys.argv[3], "wt") as o:
    for i, s in mv.items():
        for m in sorted(s):
            o.write(json.dumps(dict(id=i + "|" + m, fen=pick[i]["fen"], mv=pick[i]["mv"] + [m])) + "\n"); n += 1
print(len(mv), "positions", n, "moves")
